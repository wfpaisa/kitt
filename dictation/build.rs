use std::{env, fs, path::PathBuf};

fn main() {
    // Las bibliotecas de GGML también dependen unas de otras. DT_RPATH
    // alcanza las dependencias indirectas sin modificar LD_LIBRARY_PATH.
    println!("cargo:rustc-link-arg=-Wl,--disable-new-dtags,-rpath,$ORIGIN/transcribe");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=KITT_RUNTIME_MANIFEST");
    if let Some(file) = env::var_os("KITT_RUNTIME_MANIFEST") {
        let runtime = env::var("DEP_TRANSCRIBE_CPP_RUNTIME_DIR").unwrap();
        let modules = env::var("DEP_TRANSCRIBE_CPP_MODULE_DIR").unwrap();
        let file = PathBuf::from(file);
        fs::write(&file, format!("{runtime}\n{modules}\n")).unwrap();
        println!("cargo:rerun-if-changed={}", file.display());
    }
}
