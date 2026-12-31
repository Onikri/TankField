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
