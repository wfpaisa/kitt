use std::process::Command;

#[test]
fn traducir_sin_servicio_y_sin_descargar() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let command = || {
        let mut command = Command::new(env!("CARGO_BIN_EXE_kitt"));
        command.env("XDG_DATA_HOME", dir.path());
        command.env("XDG_RUNTIME_DIR", dir.path());
        command
    };
    let output = command()
        .args(["traducir", "Hola, ¿cómo estás?"])
        .output()?;
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout)?;
    assert!(text.contains("Hola, ¿cómo estás?"));
    assert!(text.contains("Milisegundos:"));
    let output = command()
        .args([
            "traducir",
            "The weather is beautiful today and we are going to the park.",
            "--a",
            "es",
        ])
        .output()?;
    assert!(!output.status.success());
    assert!(String::from_utf8(output.stdout)?.contains("Idioma detectado: en"));
    assert!(String::from_utf8(output.stderr)?.contains("Falta descargar el traductor de en a es"));
    assert!(!dir.path().join("kitt/traductor").exists());
    assert!(
        !command()
            .args(["traducir", "Hola", "--a", "xx"])
            .output()?
            .status
            .success()
    );
    Ok(())
}
