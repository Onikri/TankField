from pathlib import Path
import hashlib,sys
def digest(b):return hashlib.sha256(b).hexdigest()

if len(sys.argv) != 2:
    sys.exit('Usage: python tools/community/prepare.py <Alpha 7.1 TankField.exe>')
data = Path(sys.argv[1]).read_bytes()
if digest(data) != 'f3c3069007344dbb41d916ca9ecfe1d53ec4d1b41e27a30f9a8265649c8dd100':
    sys.exit('Expected the standalone TankField.exe from Alpha 7.1')

root = Path(__file__).resolve().parents[2]
catalogs = root / 'site/lab/game-assets/tactical-map/replay-engine'
# Offsets and byte counts are specific to the verified standalone release.
for out, offset, size in [
    (root / '.codex-local/standalone/image.pack', 140073423, 4492214),
    (catalogs / 'heroes-97605/plan-hero-catalog.json', 135279812, 506843),
    (catalogs / 'talents-97039/manifest.json', 135787120, 3160025),
]:
    payload = data[offset:offset + size]
    if out.exists() and out.read_bytes() != payload:
        # A previous prepare.py wrote the Alpha 1 engine image to the same cache.
        if out.suffix != '.pack' or digest(out.read_bytes()) != 'ee84723f677b6c3831f50ed3ee66d6853585c17191867afb5ff7595bdac0548f':
            sys.exit(f'Refusing to overwrite a different local file: {out}')
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_bytes(payload)
    print('Prepared', out.relative_to(root))

# SPDX-License-Identifier: CPAL-1.0
# The contents of this file are subject to the Common Public Attribution License Version 1.0 (the
# "License"); you may not use this file except in compliance with the License. You may obtain a
# copy of the License at https://github.com/Onikri/TankField/blob/main/LICENSE. The License is
# based on the Mozilla Public License Version 1.1 but Sections 14 and 15 have been added to cover
# use of software over a computer network and provide for limited attribution for the Original
# Developer. In addition, Exhibit A has been modified to be consistent with Exhibit B.
# Software distributed under the License is distributed on an "AS IS" basis, WITHOUT WARRANTY OF
# ANY KIND, either express or implied. See the License for the specific language governing rights
# and limitations under the License.
# The Original Code is Tank Field (the original project code by Onikri).
# The Initial Developer of the Original Code is Onikri.
# All portions of the code written by Onikri are Copyright (c) 2026-2027 Onikri.
# All Rights Reserved.
