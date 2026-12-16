"""Compile the external RC8 modules in a host-only frame server."""
from pathlib import Path
import subprocess, sys
src = Path(sys.argv[1]).resolve() / 'src'
assert 'version = "1.0.0-rc.8"' in (src.parent/'Cargo.toml').read_text()
mods = ''.join(f'#[path=r"{src / (m+".rs")}"] mod {m};\n'
               for m in ('agent','digest','lease','tcp','wire'))
Path('target').mkdir(exist_ok=True)
lib = (src/'lib.rs').read_text()
checksum = lib[lib.index('fn checksum('):lib.index('impl Node')]
Path('target/server.rs').write_text(mods + checksum + Path('tests/rc8.rs').read_text())
subprocess.run(['rustc','--edition=2021','-Adead_code','target/server.rs',
                '-o','target/rc8.exe'],check=True)
