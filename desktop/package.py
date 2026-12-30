"""Package the release and optionally register a per-user Linux launcher."""
import argparse
import os
from pathlib import Path
import platform
import shutil
import subprocess
import tarfile
from tempfile import TemporaryDirectory

parser = argparse.ArgumentParser()
parser.add_argument('--install', action='store_true', help='Install in the current Linux account')
options = parser.parse_args()
root = Path(__file__).resolve().parent.parent
build = root / 'target/desktop'
version = subprocess.check_output([build / 'docgit', '--version'], text=True).split()[-1]
archive = root / 'target' / f'DocGit-{version}-linux-{platform.machine()}.tar.gz'
files = [build / s for s in ['DocGit', 'docgit', 'docgit.rcc', 'LICENSES.txt']]
files.extend([root / 'desktop/docgit.svg', root / 'desktop/README.md'])
with tarfile.open(archive, 'w:gz') as out:
    for file in files:
        out.add(file, arcname='DocGit/' + file.name)
print(archive)

if options.install:
    install = Path.home() / '.local/lib/docgit'
    menu = Path(os.environ.get('XDG_DATA_HOME', Path.home() / '.local/share')) / 'applications/docgit.desktop'
    marker = '# DocGit desktop build'
    if menu.exists() and marker not in menu.read_text():
        raise SystemExit(f'An unrelated application uses {menu}')
    if install.exists() and not (install / '.docgit-install').exists():
        raise SystemExit(f'Unmanaged installation at {install}')
    install.mkdir(parents=True, exist_ok=True)
    menu.parent.mkdir(parents=True, exist_ok=True)
    with TemporaryDirectory(dir=install) as temp:
        for file in files:
            staged = Path(temp) / file.name
            shutil.copy2(file, staged)
            staged.replace(install / file.name)
    (install / '.docgit-install').write_text(version + '\n')
    menu.write_text(f'''[Desktop Entry]
{marker}
Type=Application
Name=DocGit
Comment=Review Word documents and restore local revisions
Exec="{install / 'DocGit'}"
Icon={install / 'docgit.svg'}
Categories=Office;
Terminal=false
StartupNotify=true
''')
    if shutil.which('desktop-file-validate'):
        subprocess.run(['desktop-file-validate', menu], check=True)
    print(menu)
