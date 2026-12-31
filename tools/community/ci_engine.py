"""Generate the engine crates and connect them to Cargo in a disposable CI checkout."""
from pathlib import Path
import sys
import os

root = Path(__file__).resolve().parents[2]
os.chdir(root)
sys.path.insert(0, str(root / 'decomp/scripts/port'))
import shards

shards.generate()
folder = Path(shards.OUT)
for crate in ('port_core', 'hots_play'):
    (folder / crate / 'build.rs').write_text(
        'fn main() { println!("cargo:rustc-cfg=direct"); }\n', encoding='utf8')
app = Path('native/hots-native-app/Cargo.toml')
# Only the desktop binary is needed, not the Android cdylib from the same source.
manifest = app.read_text(encoding="utf8")
app.write_text(manifest[:manifest.index("[lib]")] + manifest[manifest.index("[[bin]]"):], encoding="utf8")
with app.open('a', encoding='utf8') as file:
    file.write('\n[dependencies.hots_play]\npath = "../../.codex-local/port/shards/hots_play"\n')
