"""Prueba el empaquetado con destinos temporales y sin arrancar la interfaz."""
import fcntl
import os
from pathlib import Path
import subprocess
import shutil
import tempfile
import threading
import time

ROOT = Path(__file__).resolve().parents[1]
APP_ID = 'dev.kitt.Kitt'


def run(script, *args, input_text=None, success=True):
    result = subprocess.run(
        ['sh', str(ROOT / script), *args], env=env, cwd='/tmp',
        input=input_text, text=True, capture_output=True, check=False,
    )
    assert (result.returncode == 0) == success, result.stdout + result.stderr
    return result


with tempfile.TemporaryDirectory(prefix='kitt-empaquetado-') as directory:
    base = Path(directory)
    prefix = base / 'local con espacios % $'
    data = base / 'datos'
    config = base / 'config'
    runtime = base / 'runtime'
    runtime.mkdir()
    env = dict(os.environ, XDG_CURRENT_DESKTOP='test', PREFIX=str(prefix), XDG_DATA_HOME=str(data),
               XDG_CONFIG_HOME=str(config), XDG_RUNTIME_DIR=str(runtime), KITT_DICTATION='0')
    binary = prefix / 'bin/kitt'
    desktop = data / f'applications/{APP_ID}.desktop'
    theme = data / 'icons/hicolor'
    autostart = config / 'autostart/kitt.desktop'
    user_data = data / 'kitt/audios/conservar.wav'
    user_data.parent.mkdir(parents=True)
    user_data.write_bytes(b'Audio del usuario')
    user_config = config / 'kitt/ajustes'
    user_config.parent.mkdir(parents=True)
    user_config.write_text('Conservar')
    prefs = config / APP_ID / 'prefs.json'
    prefs.parent.mkdir()
    prefs.write_text('{}')
    other = prefs.parent / 'otro'
    other.touch()

    run('install.sh', '--no-start')
    assert binary.is_file() and os.access(binary, os.X_OK)
    entry = desktop.read_text()
    if shutil.which('desktop-file-validate'):
        subprocess.run(['desktop-file-validate', str(desktop)], check=True, capture_output=True)
    assert 'Name=Kitt' in entry.splitlines()
    assert f'StartupWMClass={APP_ID}' in entry.splitlines()
    assert next(line for line in entry.splitlines() if line.startswith('Exec=')).endswith('/bin/kitt" app')
    assert 'NoDisplay=true' not in entry
    assert 'X-Kitt-Installed=true' in entry
    assert f'Icon={theme}/512x512/apps/{APP_ID}.png' in entry
    assert 'local con espacios %% \\\\$' in entry
    assert subprocess.check_output([str(binary), '--version'], env=env, text=True).strip() == 'kitt 0.1.0'
    assert not (runtime / 'kitt.sock').exists()
    assert (theme / f'512x512/apps/{APP_ID}.png').read_bytes().startswith(b'\x89PNG')
    for size in (16, 24, 32, 48, 64, 128, 256):
        if subprocess.run(['sh', '-c', 'command -v magick'], capture_output=True).returncode == 0:
            assert (theme / f'{size}x{size}/apps/{APP_ID}.png').read_bytes().startswith(b'\x89PNG')

    # El sandbox impide abrir sockets: la copia instalada simula la orden de cierre.
    lock = (runtime / 'kitt.lock').open('w')
    fcntl.flock(lock, fcntl.LOCK_EX)
    marker = runtime / 'cerrar'
    binary.write_text('#!/bin/sh\n[ "$1" = salir ] || exit 1\n: > "$XDG_RUNTIME_DIR/cerrar"\n')
    binary.chmod(0o755)

    def release():
        deadline = time.monotonic() + 10
        while not marker.exists() and time.monotonic() < deadline:
            time.sleep(0.02)
        if marker.exists():
            time.sleep(0.3)
            fcntl.flock(lock, fcntl.LOCK_UN)

    thread = threading.Thread(target=release)
    thread.start()
    run('install.sh', '--no-start')
    thread.join(timeout=5)
    assert marker.exists() and not thread.is_alive()
    lock.close()
    assert desktop.read_text() == entry

    # Un proceso que no libera el candado impide sustituir el binario.
    with (runtime / 'kitt.lock').open('w') as held:
        fcntl.flock(held, fcntl.LOCK_EX)
        before = binary.read_bytes()
        result = run('install.sh', '--no-start', success=False)
        assert 'sigue activo' in result.stderr
        assert binary.read_bytes() == before

    # El dictado se instala en libexec; lo que no cambió se enlaza desde la copia anterior.
    source = base / 'dictado'
    files = ['kitt-cohere', 'kitt-dictation', 'arrow-down-a-z.svg', 'arrow-down-one-0.svg', 'copy-01.svg',
             'fonts/Inter-Regular.ttf', 'fonts/Inter-SemiBold.ttf', 'fonts/OFL.txt',
             'lib/libtorch_cpu.so', 'lib/libc10.so', 'lib/libgomp-98b21ff3.so.1']
    files += ['cohere/' + line.split()[1] for line in (ROOT / 'dictation/nano.sha256').read_text().splitlines()]
    for name in files:
        (source / name).parent.mkdir(parents=True, exist_ok=True)
        (source / name).write_text(name)
    libexec = prefix / 'libexec/kitt'
    python = base / 'venv/bin/python'
    python.parent.mkdir(parents=True)
    python.touch()
    env.update(KITT_DICTATION='1', KITT_DICTATION_FROM=str(source), KITT_CUDA_PYTHON=str(python))
    result = run('install.sh', '--no-start')
    assert f'Dictado: {libexec}' in result.stdout
    assert sorted(str(p.relative_to(libexec)) for p in libexec.rglob('*') if p.is_file() and not p.is_symlink()) == sorted(files)
    assert os.readlink(libexec / 'cuda-python') == str(python)
    (source / 'kitt-cohere').write_text('nuevo')
    inode = (libexec / 'cohere/model.safetensors').stat().st_ino
    run('install.sh', '--no-start')
    assert (libexec / 'kitt-cohere').read_text() == 'nuevo'
    assert (libexec / 'cohere/model.safetensors').stat().st_ino == inode
    assert [p.name for p in libexec.parent.iterdir()] == ['kitt']
    env.update(KITT_DICTATION='0', KITT_CUDA_PYTHON='')
    del env['KITT_DICTATION_FROM']

    autostart.parent.mkdir(parents=True)
    foreign = '[Desktop Entry]\nType=Application\nExec=/otra/app\n'
    autostart.write_text(foreign)
    run('uninstall.sh')
    assert autostart.read_text() == foreign
    assert prefs.exists() and user_data.exists() and user_config.exists()
    assert not binary.exists() and not desktop.exists() and not libexec.exists()
    assert not list(theme.rglob(f'{APP_ID}.*'))

    # Un lanzador ajeno con la misma identidad se conserva.
    desktop.write_text(foreign)
    run('uninstall.sh')
    assert desktop.read_text() == foreign
    # También se reconocen las identidades generadas antes de instalar.
    old = ('[Desktop Entry]\nType=Application\nName=Kitt\n'
           'Comment=Lee en voz alta el texto seleccionado\nExec="/desarrollo/voz" app\n'
           'Terminal=false\nNoDisplay=true\nStartupWMClass=dev.kitt.Kitt\n')
    desktop.write_text(old)
    run('uninstall.sh')
    assert not desktop.exists()
    desktop.write_text(old + 'X-Usuario=true\n')
    run('uninstall.sh')
    assert desktop.exists()
    desktop.write_text('[Desktop Entry]\nX-Kitt-Identity=true\n')
    autostart.write_text('[Desktop Entry]\nX-Kitt-Managed=true\n')
    run('uninstall.sh', '--purge', input_text='no\n', success=False)
    assert prefs.exists() and user_data.exists() and autostart.exists()
    run('uninstall.sh', '--purge', input_text='BORRAR\n')
    assert not user_data.parent.parent.exists() and not user_config.parent.exists()
    assert not desktop.exists() and not autostart.exists()
    assert not prefs.exists() and other.exists()

    # Sin ImageMagick solo se instala el icono de 512x512; Cargo conserva su entorno de herramientas.
    tools = base / 'herramientas'
    tools.mkdir()
    for name in ('sh', 'true', 'cat', 'dirname', 'sed', 'mkdir', 'mktemp', 'rm', 'cp', 'chmod', 'mv', 'grep', 'flock', 'awk'):
        os.symlink(shutil.which(name), tools / name)
    cache_marker = base / 'cache-actualizada'
    updater = tools / 'gtk-update-icon-cache'
    updater.write_text('#!/bin/sh\n: > "$PLANE_TEST_CACHE"\n')
    updater.chmod(0o755)
    env['PLANE_TEST_CACHE'] = str(cache_marker)
    cargo = tools / 'cargo'
    cargo.write_text('#!/bin/sh\nPATH="$PLANE_TEST_PATH" exec "$PLANE_TEST_CARGO" "$@"\n')
    cargo.chmod(0o755)
    env.update(PLANE_TEST_PATH=os.environ['PATH'], PLANE_TEST_CARGO=shutil.which('cargo'), PATH=str(tools))
    env['XDG_CURRENT_DESKTOP'] = 'GNOME'
    result = run('install.sh', '--no-start')
    assert 'Falta Shell Bridge' in result.stderr and 'AppIndicator' in result.stderr
    assert '512x512' in result.stderr
    assert [p.relative_to(theme).as_posix() for p in theme.rglob('*.png')] == [f'512x512/apps/{APP_ID}.png']
    assert not cache_marker.exists()
    extensions = tools / 'gnome-extensions'
    extensions.write_text('#!/bin/sh\n[ "$1" = list ] && echo "$EXTENSION"\n')
    extensions.chmod(0o755)
    env['EXTENSION'] = 'appindicatorsupport@rgcjonas.gmail.com'
    result = run('install.sh', '--no-start')
    assert 'Falta Shell Bridge' in result.stderr and 'AppIndicator' not in result.stderr
    env['EXTENSION'] = 'shell-bridge@wfelipe.com'
    (theme / 'icon-theme.cache').touch()
    result = run('install.sh', '--no-start')
    assert 'Shell Bridge' not in result.stderr and 'AppIndicator' not in result.stderr
    assert cache_marker.exists()
    run('uninstall.sh')

print('Instalación, reinstalación, candado, desinstalación y purga: correctos en rutas temporales.')
