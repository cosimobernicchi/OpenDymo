#!/usr/bin/env python3
"""Build a self-contained user installer and a source snapshot."""
import hashlib
from pathlib import Path
import shutil
import subprocess
import tarfile
import tempfile
import tomllib

root = Path(__file__).resolve().parent
version = tomllib.loads((root / 'Cargo.toml').read_text())['package']['version']
name = f'opendymo-{version}-linux-x86_64'
subprocess.run(['cargo', 'build', '--release', '--locked'], cwd=root, check=True)
binary = root / 'target/release/opendymo'
with tempfile.TemporaryDirectory(prefix='opendymo-public-package-') as tmp:
    dest = Path(tmp) / name
    (dest / 'bin').mkdir(parents=True)
    shutil.copy2(binary, dest / 'bin/opendymo')
    for src, dst in [('scripts/install.sh', 'install.sh'), ('scripts/uninstall.sh', 'uninstall.sh'), ('scripts/language.sh', 'language.sh'), ('scripts/ensure_drivers.sh', 'ensure-drivers.sh'), ('scripts/setup_printers.sh', 'setup-printers.sh'), ('assets/opendymo.svg', 'assets/opendymo.svg'), ('assets/DejaVu-LICENSE.txt', 'assets/DejaVu-LICENSE.txt'), ('INSTALLAZIONE.md', 'INSTALLAZIONE.md'), ('DRIVERS.md', 'DRIVERS.md'), ('LICENSE', 'LICENSE'), ('THIRD_PARTY.md', 'THIRD_PARTY.md')]:
        target = dest / dst
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(root / src, target)
    shutil.copytree(root / 'third-party', dest / 'third-party')
    source = dest / 'source'
    source.mkdir()
    for item in ['Cargo.toml', 'Cargo.lock', 'README.md', 'INSTALLAZIONE.md', 'DRIVERS.md', 'LICENSE', 'THIRD_PARTY.md', 'build-package.py', 'src', 'scripts', 'assets', 'locales', 'third-party']:
        src = root / item
        if src.is_dir(): shutil.copytree(src, source / item)
        else: shutil.copy2(src, source / item)
    entries = sorted(p for p in dest.rglob('*') if p.is_file())
    (dest / 'SHA256SUMS').write_text(''.join(f'{hashlib.sha256(p.read_bytes()).hexdigest()}  {p.relative_to(dest)}\n' for p in entries))
    release = root / 'releases'
    release.mkdir(exist_ok=True)
    archive = release / f'{name}.tar.gz'
    with tarfile.open(archive, 'w:gz') as tar: tar.add(dest, arcname=name)
    (release / f'{name}.tar.gz.sha256').write_text(f'{hashlib.sha256(archive.read_bytes()).hexdigest()}  {archive.name}\n')
    print(archive)
