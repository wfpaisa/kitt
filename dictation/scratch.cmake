# Solo en la copia privada de transcribe.cpp 0.6.0 empaquetada con Kitt.
# Generar dos fuentes en el árbol de compilación sin tocar el registro Cargo.
if(NOT CMAKE_CURRENT_SOURCE_DIR STREQUAL CMAKE_SOURCE_DIR)
    return()
endif()
function(kitt_replace target file before after)
    get_target_property(dir ${target} SOURCE_DIR)
    get_target_property(files ${target} SOURCES)
    file(READ "${dir}/${file}" original)
    string(REPLACE "${before}" "${after}" patched "${original}")
    if(patched STREQUAL original OR NOT file IN_LIST files)
        message(FATAL_ERROR "Revisar la reserva de Kitt en ${file}")
    endif()
    set(out "${CMAKE_BINARY_DIR}/kitt-${file}")
    file(CONFIGURE OUTPUT "${out}" CONTENT "${patched}" @ONLY)
    list(REMOVE_ITEM files "${file}")
    set_property(TARGET ${target} PROPERTY SOURCES "${files};${out}")
    target_include_directories(${target} PRIVATE "${dir}")
endfunction()

function(kitt_scratch)
    # La sesión del proceso de dictado solo recibe bloques de hasta 12,03 s.
    # Mantener el planificador entre predicciones correctas. El destructor y
    # las rutas de error siguen liberándolo, también si se lanza una excepción.
    kitt_replace(transcribe transcribe-asr.cpp
        [[return run_one_inner(session, pcm, n_samples, params, &scratch_release.armed);]]
        [[const auto status = run_one_inner(session, pcm, n_samples, params, &scratch_release.armed);
    if (status == TRANSCRIBE_OK && n_samples <= 192480) {
        scratch_release.armed = false;
    }
    return status;]])
    # 81,6 MB para el codificador Nano Q8 a 12 s. La reserva virtual de CPU
    # se toca bajo demanda. No inflar VRAM ni buffers auxiliares pequeños.
    kitt_replace(ggml-base ggml-alloc.c
        [[buf->chunks[n] = ggml_backend_buft_alloc_buffer(buft, chunk_size);]]
        [[if (usage == GGML_BACKEND_BUFFER_USAGE_COMPUTE && n == 0 &&
            chunk_size >= 1024*1024 && chunk_size < 80*1024*1024 &&
            strcmp(ggml_backend_buft_name(buft), "CPU") == 0) {
            buf->chunks[n] = ggml_backend_buft_alloc_buffer(buft, 80*1024*1024);
        }
        if (!buf->chunks[n]) {
            buf->chunks[n] = ggml_backend_buft_alloc_buffer(buft, chunk_size);
        }]])
endfunction()
cmake_language(DEFER CALL kitt_scratch)
