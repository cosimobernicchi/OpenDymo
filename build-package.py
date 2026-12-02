#!/usr/bin/env python3
"""Build a self-contained user installer and a source snapshot."""
import hashlib
import os
import shlex
from pathlib import Path
import shutil
import subprocess
import tarfile
import tempfile
import tomllib

root = Path(__file__).resolve().parent
version = tomllib.loads((root / 'Cargo.toml').read_text())['package']['version']
name = f'opendymo-{version}-linux-x86_64'
env = os.environ.copy()
existing = env.get('CARGO_ENCODED_RUSTFLAGS')
flags = existing.split('\x1f') if existing else shlex.split(env.get('RUSTFLAGS', ''))
private_paths = {str(root.resolve()), str(Path.home()), env.get('CARGO_HOME', ''), env.get('RUSTUP_HOME', '')}
flags.extend(f'--remap-path-prefix={path}=/redacted' for path in sorted(private_paths) if path and path != '/')
env['CARGO_ENCODED_RUSTFLAGS'] = '\x1f'.join(flags)
subprocess.run(['cargo', 'build', '--release', '--locked'], cwd=root, env=env, check=True)
binary = root / 'target/release/opendymo'
data = binary.read_bytes()
if any(path.encode() in data for path in private_paths if path and path != '/'):
    raise SystemExit('Build contains a local path; package not created')
with tempfile.TemporaryDirectory(prefix='opendymo-public-package-') as tmp:
    dest = Path(tmp) / name
    (dest / 'bin').mkdir(parents=True)
    shutil.copy2(binary, dest / 'bin/opendymo')
    for src, dst in [('scripts/install.sh', 'install.sh'), ('scripts/uninstall.sh', 'uninstall.sh'), ('scripts/language.sh', 'language.sh'), ('scripts/ensure_drivers.sh', 'ensure-drivers.sh'), ('scripts/setup_printers.sh', 'setup-printers.sh'), ('assets/opendymo.svg', 'assets/opendymo.svg'), ('assets/DejaVu-LICENSE.txt', 'assets/DejaVu-LICENSE.txt'), ('INSTALLAZIONE.md', 'INSTALLAZIONE.md'), ('DRIVERS.md', 'DRIVERS.md'), ('CHANGELOG.md', 'CHANGELOG.md'), ('LICENSE', 'LICENSE'), ('COPYRIGHT', 'COPYRIGHT'), ('THIRD_PARTY.md', 'THIRD_PARTY.md')]:
        target = dest / dst
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(root / src, target)
    shutil.copytree(root / 'third-party', dest / 'third-party')
    source = dest / 'source'
    source.mkdir()
    for item in ['Cargo.toml', 'Cargo.lock', 'README.md', 'INSTALLAZIONE.md', 'DRIVERS.md', 'CHANGELOG.md', 'LICENSE', 'COPYRIGHT', 'THIRD_PARTY.md', 'build-package.py', 'src', 'scripts', 'assets', 'locales', 'third-party']:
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
