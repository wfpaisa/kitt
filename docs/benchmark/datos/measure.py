#!/usr/bin/env python3
"""Mide arranque, RAM, VRAM y CPU (reposo y durante autoscroll) de cada variante.

Uso: python3 measure.py [variante ...]   (por defecto las cuatro)
Resultados: results/measure.json y una tabla por stdout.
"""
import json, os, re, select, statistics, subprocess, sys, time
import xml.etree.ElementTree as ET

ROOT = os.path.dirname(os.path.abspath(__file__))
# etiqueta -> (binario, variables de entorno extra)
APPS = {
    "egui": ("bench-egui", {}),
    "gpui (GPU por defecto)": ("bench-gpui", {}),
    "gpui (forzado a NVIDIA)": ("bench-gpui", {"GPUI_DEVICE_ID": "0x2c05"}),
    "dioxus-desktop": ("bench-dioxus-desktop", {}),
    "dioxus-native": ("bench-dioxus-native", {}),
}
RUNS = 3
SETTLE_S = 5
IDLE_WINDOW_S = 10
CLK = os.sysconf("SC_CLK_TCK")
PAGE = os.sysconf("SC_PAGE_SIZE")


def descendants(pid):
    kids = {}
    for d in os.listdir("/proc"):
        if not d.isdigit():
            continue
        try:
            with open(f"/proc/{d}/stat") as f:
                s = f.read()
            ppid = int(s[s.rfind(")") + 2:].split()[1])
            kids.setdefault(ppid, []).append(int(d))
        except (OSError, ValueError, IndexError):
            pass
    out, stack = [], [pid]
    while stack:
        p = stack.pop()
        out.append(p)
        stack.extend(kids.get(p, []))
    return out


def cpu_ticks(pids):
    t = 0
    for p in pids:
        try:
            with open(f"/proc/{p}/stat") as f:
                s = f.read()
            fields = s[s.rfind(")") + 2:].split()
            t += int(fields[11]) + int(fields[12])  # utime + stime
        except (OSError, IndexError):
            pass
    return t


def mem_kb(pids):
    rss = pss = 0
    for p in pids:
        try:
            with open(f"/proc/{p}/smaps_rollup") as f:
                for line in f:
                    if line.startswith("Rss:"):
                        rss += int(line.split()[1])
                    elif line.startswith("Pss:"):
                        pss += int(line.split()[1])
        except OSError:
            pass
    return rss, pss


def vram_mib(pids):
    """VRAM de NVIDIA por proceso (gráficos y cómputo), más fdinfo DRM como respaldo."""
    total = 0.0
    try:
        x = subprocess.run(["nvidia-smi", "-q", "-x"], capture_output=True, text=True, timeout=10).stdout
        root = ET.fromstring(x)
        for proc in root.iter("process_info"):
            pid = int(proc.findtext("pid", "0"))
            if pid in pids:
                m = re.match(r"(\d+)", proc.findtext("used_memory", "0") or "0")
                total += float(m.group(1)) if m else 0
    except Exception:
        pass
    if total == 0:  # GPU Intel u otra con fdinfo
        seen = set()
        for p in pids:
            d = f"/proc/{p}/fdinfo"
            try:
                for fd in os.listdir(d):
                    try:
                        txt = open(f"{d}/{fd}").read()
                    except OSError:
                        continue
                    cid = re.search(r"drm-client-id:\s+(\d+)", txt)
                    if not cid or cid.group(1) in seen:
                        continue
                    seen.add(cid.group(1))
                    for k, v, unit in re.findall(r"drm-(?:total|resident)-\S+:\s+(\d+)\s*(KiB|MiB)?", txt) and [] or []:
                        pass
                    for m in re.finditer(r"drm-total-[^:]+:\s+(\d+)\s*(KiB|MiB)?", txt):
                        val = int(m.group(1))
                        total += val / 1024 if m.group(2) == "KiB" else val
            except OSError:
                pass
    return round(total, 1)


def read_first_frame(proc, deadline):
    buf = b""
    fd = proc.stdout.fileno()
    while time.time() < deadline:
        r, _, _ = select.select([fd], [], [], 0.05)
        if r:
            chunk = os.read(fd, 4096)
            if not chunk:
                return None
            buf += chunk
            m = re.search(rb"FIRST_FRAME (\d+)", buf)
            if m:
                return int(m.group(1))
    return None


def drain(proc):
    fd = proc.stdout.fileno()
    while select.select([fd], [], [], 0)[0]:
        if not os.read(fd, 65536):
            break


def kill_tree(proc):
    for p in reversed(descendants(proc.pid)):
        try:
            os.kill(p, 15)
        except OSError:
            pass
    try:
        proc.wait(timeout=5)
    except subprocess.TimeoutExpired:
        for p in descendants(proc.pid):
            try:
                os.kill(p, 9)
            except OSError:
                pass


def run_idle(app, extra):
    exe = os.path.join(ROOT, "target", "release", app)
    t0 = time.time() * 1000
    proc = subprocess.Popen([exe], stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, cwd=ROOT,
                            env=dict(os.environ, **extra))
    ff = read_first_frame(proc, time.time() + 30)
    startup = round(ff - t0) if ff else None
    time.sleep(SETTLE_S)
    drain(proc)
    pids = descendants(proc.pid)
    c0, w0 = cpu_ticks(pids), time.time()
    rss_peak = pss_peak = 0
    end = w0 + IDLE_WINDOW_S
    while time.time() < end:
        pids = descendants(proc.pid)
        rss, pss = mem_kb(pids)
        rss_peak, pss_peak = max(rss_peak, rss), max(pss_peak, pss)
        time.sleep(1)
        drain(proc)
    pids = descendants(proc.pid)
    cpu = (cpu_ticks(pids) - c0) / CLK / (time.time() - w0) * 100
    rss, pss = mem_kb(pids)
    vram = vram_mib(set(pids))
    nproc = len(pids)
    kill_tree(proc)
    return dict(startup_ms=startup, rss_mb=round(rss / 1024, 1), pss_mb=round(pss / 1024, 1),
                vram_mib=vram, cpu_idle_pct=round(cpu, 2), processes=nproc)


def run_scroll(app, extra):
    exe = os.path.join(ROOT, "target", "release", app)
    report = os.path.join(ROOT, "results", f"scroll-{app.removeprefix('bench-')}.json")
    alt = os.path.join(ROOT, "results", f"scroll-{app}.json")
    for r in (report, alt):
        if os.path.exists(r):
            os.remove(r)
    env = dict(os.environ, BENCH_AUTOSCROLL="1", **extra)
    proc = subprocess.Popen([exe], stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, cwd=ROOT, env=env)
    read_first_frame(proc, time.time() + 30)
    c0, w0 = None, None
    rss_peak = vram_peak = 0
    cpu_samples = []
    deadline = time.time() + 45
    while proc.poll() is None and time.time() < deadline:
        pids = descendants(proc.pid)
        ticks = cpu_ticks(pids)
        now = time.time()
        if c0 is not None:
            cpu_samples.append((ticks - c0) / CLK / (now - w0) * 100)
        c0, w0 = ticks, now
        rss, _ = mem_kb(pids)
        rss_peak = max(rss_peak, rss)
        vram_peak = max(vram_peak, vram_mib(set(pids)))
        drain(proc)
        time.sleep(0.5)
    timed_out = proc.poll() is None
    if timed_out:
        kill_tree(proc)
    data = None
    for r in (report, alt):
        if os.path.exists(r):
            data = json.load(open(r))
    # descarta los 3 primeros segundos (espera inicial) al promediar CPU
    busy = sorted(cpu_samples)[len(cpu_samples) // 4:] if cpu_samples else []
    return dict(scroll_report=data, timed_out=timed_out, rss_peak_mb=round(rss_peak / 1024, 1),
                vram_peak_mib=vram_peak,
                cpu_scroll_pct=round(statistics.mean(busy), 1) if busy else None)


def med(vals):
    vals = [v for v in vals if isinstance(v, (int, float))]
    return round(statistics.median(vals), 2) if vals else None


def main():
    labels = sys.argv[1:] or list(APPS)
    out = {}
    for label in labels:
        app, extra = APPS[label]
        if not os.path.exists(os.path.join(ROOT, "target", "release", app)):
            print(f"!! {app}: no hay binario release, salto")
            continue
        size = os.path.getsize(os.path.join(ROOT, "target", "release", app))
        idle = [run_idle(app, extra) for _ in range(RUNS)]
        scroll = [run_scroll(app, extra) for _ in range(RUNS)]
        res = {"binary_mb": round(size / 2**20, 1)}
        for k in idle[0]:
            res[k] = med([r[k] for r in idle])
        for k in ("rss_peak_mb", "vram_peak_mib", "cpu_scroll_pct"):
            res[k] = med([r[k] for r in scroll])
        reps = [r["scroll_report"] for r in scroll if r["scroll_report"]]
        res["scroll_runs_ok"] = len(reps)
        if reps:
            for k in reps[0]:
                if isinstance(reps[0][k], (int, float)) and not isinstance(reps[0][k], bool):
                    res["scroll_" + k] = med([r.get(k) for r in reps])
                elif k == "unsupported":
                    res["scroll_unsupported"] = reps[0][k]
        res["raw"] = {"idle": idle, "scroll": scroll}
        out[label] = res
        print(label, json.dumps({k: v for k, v in res.items() if k != "raw"}, ensure_ascii=False))
    os.makedirs(os.path.join(ROOT, "results"), exist_ok=True)
    json.dump(out, open(os.path.join(ROOT, "results", "measure.json"), "w"), indent=2, ensure_ascii=False)


if __name__ == "__main__":
    main()
