from pathlib import Path
import hashlib,sys
def digest(b):return hashlib.sha256(b).hexdigest()
data=Path(sys.argv[1]).read_bytes()
if digest(data)!='d43f75a37330cfe75f3cb74481140df0b2744ccfd04592f9ca1839ad29e53e7e':
    sys.exit('Expected the standalone TankField.exe from Alpha 1')
out=Path('.codex-local/standalone/image.pack')
out.parent.mkdir(parents=True,exist_ok=True)
out.write_bytes(data[146510288:146510288+4491822])
print('Saved the embedded engine data:',out)

# These include_str! dependencies are also embedded in the verified Alpha 1.
import json
base = Path('site/lab/game-assets/tactical-map/replay-engine')
for relative, start, end in [
    ('heroes-97605/plan-hero-catalog.json', 142499169, 143006007),
    ('talents-97039/manifest.json', 143006120, 146166143),
]:
    path = base / relative
    if not path.exists():
        payload = data[start:end]
        json.loads(payload)
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(payload)
        print('Restored UI catalog:', path)
