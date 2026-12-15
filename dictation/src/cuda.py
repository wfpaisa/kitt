"""Inferencia CUDA local. Rust conserva la captura y la confirmación de palabras."""
import ctypes
import os
import signal
import json
import struct
import sys

# Linux: cancelar también la carga si Kitt termina el proceso Rust.
parent = os.getppid()
ctypes.CDLL(None).prctl(1, signal.SIGTERM, 0, 0, 0)
if parent != os.getppid() or parent == 1:
    sys.exit(1)

import numpy as np
import torch
from transformers import AutoModelForSpeechSeq2Seq, AutoProcessor

path, language = sys.argv[1:]
if language == "auto":
    language = None
if not torch.cuda.is_available():
    raise RuntimeError("CUDA no disponible")

processor = AutoProcessor.from_pretrained(path, local_files_only=True)
model = AutoModelForSpeechSeq2Seq.from_pretrained(
    path, device_map="cuda:0", dtype="auto", local_files_only=True
).eval()


@torch.inference_mode()
def transcribe(audio, split):
    inputs = processor.apply_transcription_request(
        audio, language=language, transcript_mode="verbatim"
    ).to(model.device, dtype=model.dtype)
    chunks = inputs["audio_chunk_index"]
    out = model.generate(**inputs, return_alignment_logits=True) if split else model.generate(**inputs)
    text = processor.decode(
        out.sequences if split else out, skip_special_tokens=True, audio_chunk_index=chunks
    )[0]
    if split:
        aligned = processor.align_word_timestamps(
            [text], out.alignment_logits, inputs["attention_mask"],
            language=language, audio_chunk_index=chunks,
        )[0]["chunks"]
        for i in range(len(aligned) - 1, 0, -1):
            end = aligned[i - 1]["timestamp"][1]
            start = aligned[i]["timestamp"][0]
            if end is None or start is None:
                continue
            cut = int((end + start) * 8000)
            if 16000 <= cut <= len(audio) - 16000:
                return [" ".join(w["text"] for w in aligned[:i]), cut]
    return [text, None]


transcribe(np.zeros(16000, dtype=np.float32), False)
print("ready", flush=True)
stream = sys.stdin.buffer
while header := stream.read(5):
    count, split = struct.unpack("<I?", header)
    samples = stream.read(count * 4)
    if len(samples) != count * 4:
        break
    audio = np.frombuffer(samples, dtype="<f4").copy()
    print(json.dumps(transcribe(audio, split)), flush=True)
