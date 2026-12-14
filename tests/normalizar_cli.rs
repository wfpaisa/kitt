use std::{
    io::Write,
    process::{Command, Stdio},
};

#[test]
fn normalizar_sin_servicio_ni_modelo() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let data = dir.path().join("kitt");
    std::fs::create_dir_all(&data)?;
    std::fs::write(
        data.join("settings.json"),
        r#"{"normalizer":"ninguno","model_dir":"/modelo/inexistente","normalize_rules":{"horas":false}}"#,
    )?;
    let command = || {
        let mut command = Command::new(env!("CARGO_BIN_EXE_kitt"));
        command.env("XDG_DATA_HOME", dir.path());
        command
    };
    for (args, expected) in [
        (vec!["normalizar", "$12.500"], "$12.500\n"),
        (
            vec!["normalizar", "$12.500", "--con", "plane"],
            "doce mil quinientos pesos\n",
        ),
        (vec!["normalizar", "10:30", "--con", "plane"], "10:30\n"),
        (vec!["normalizar", "hola", "--con", "ptts"], "hola\n"),
        (
            vec!["normalizar", "-42", "--con", "plane"],
            "menos cuarenta y dos\n",
        ),
        (
            vec!["normalizar", "$12.500", "--con", "ninguno"],
            "$12.500\n",
        ),
    ] {
        let output = command().args(args).output()?;
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(String::from_utf8(output.stdout)?, expected);
    }
    let mut child = command()
        .args(["normalizar", "--con", "plane"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    child
        .stdin
        .take()
        .ok_or_else(|| anyhow::anyhow!("Falta stdin"))?
        .write_all("3/4".as_bytes())?;
    let output = child.wait_with_output()?;
    assert!(output.status.success());
    assert_eq!(String::from_utf8(output.stdout)?, "tres de cuatro\n");
    assert!(
        !command()
            .args(["normalizar", "--con", "otro"])
            .output()?
            .status
            .success()
    );
    Ok(())
}
