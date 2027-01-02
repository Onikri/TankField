"""python -B decomp/scripts/port/pack_image.py [OUT]: the engine's program image as the client carries it inside itself.

Out of .codex-local/port/boot_image.bin go the program's constants and data. Of its code goes nothing but what the ports read there: the tables
of their switches. Which these are, the ports themselves say: every address inside a read of theirs that lies in the code. A table ends where the
next one or the next function begins, one of code addresses also where a word is none. The rest of the code is not there at all, and its pages
stay closed (boot.rs), so a table that is missing here stops the engine at once.

OUT (.codex-local/standalone/image.pack), zlib: "TFIMAGE1", number of parts, length of the list, (place, length) of each part, the list
(boot_image.tsv without the folder of the libraries), the parts' bytes."""
import bisect, glob, os, re, struct, sys, zlib
from concurrent.futures import ProcessPoolExecutor
ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "../../.."))
SRC, PORT = os.path.join(ROOT, "engine/hots-engine/src"), os.path.join(ROOT, ".codex-local/port")
CODE = (0x1000, 0x262d000)
READ = re.compile(r"\b(r8|r16|r32|r64|rx|f32r|f64r|rf32|rf64|rd::<\w+>)\(")
NUMBER = re.compile(r"0x([0-9a-f]{4,7})\b")

def reads(path):
    """(address, bytes of a value) of every constant in the code's range that stands inside a read"""
    text, found = open(path, encoding="utf8").read(), set()
    for m in READ.finditer(text):
        at = m.end(); depth = 1; end = at
        while depth and end < len(text) and end - at < 2000:
            depth += {"(": 1, ")": -1}.get(text[end], 0); end += 1
        inner = text[at:end]
        for n in NUMBER.finditer(inner):
            a = int(n[1], 16)
            if CODE[0] <= a < CODE[1]: found.add((a, m[1]))
    return found

def main():
    image = open(os.path.join(PORT, "boot_image.bin"), "rb").read()
    files = [f for k in ("raw", "auto", "ported") for f in glob.glob(os.path.join(SRC, k, "*.rs"))] + glob.glob(os.path.join(SRC, "play", "*.rs"))
    with ProcessPoolExecutor(6) as pool: found = set().union(*pool.map(reads, files, chunksize=8))
    # the functions' first bytes, by the program's table of exception data
    head = struct.unpack_from("<I", image, 0x3c)[0] + 24 + 112 + 8 * 3
    at, size = struct.unpack_from("<II", image, head)
    starts = sorted({struct.unpack_from("<I", image, k)[0] for k in range(at, at + size, 12)} - {0})
    wide = {}
    for a, how in found: wide.setdefault(a, set()).add(how)
    borders = sorted(wide)
    def after(a, l): k = bisect.bisect_right(l, a); return l[k] if k < len(l) else CODE[1]
    parts, kinds = [], {"code addresses": 0, "others": 0}
    for a in borders:
        end = min(after(a, borders), after(a, starts), CODE[1])
        if wide[a] <= {"r32", "rd::<u32>", "rd::<i32>"}:
            n = 0
            while a + 4 * n + 4 <= end and CODE[0] <= struct.unpack_from("<I", image, a + 4 * n)[0] < CODE[1]: n += 1
            if n: parts.append((a, a + 4 * n)); kinds["code addresses"] += 1; continue
        parts.append((a, min(end, a + 0x1000))); kinds["others"] += 1
    whole = [(0, CODE[0])] + parts
    # what follows the code: all of it but the long empty stretches
    at = CODE[1]
    while at < len(image):
        end = min(at + 0x10000, len(image))
        if any(image[at:end]): whole.append((at, end))
        at = end
    joined = []
    for lo, hi in sorted(whole):
        if joined and lo <= joined[-1][1] + 8: joined[-1][1] = max(hi, joined[-1][1])
        else: joined.append([lo, hi])
    facts = []
    for row in open(os.path.join(PORT, "boot_image.tsv")).read().splitlines():
        n = row.split("\t")
        if n[0] == "library": n[2] = n[2].rsplit("\\", 1)[-1]
        facts.append("\t".join(n))
    facts = "\n".join(facts).encode()
    plain = b"TFIMAGE1" + struct.pack("<II", len(joined), len(facts)) + b"".join(struct.pack("<II", lo, hi - lo) for lo, hi in joined) + facts + b"".join(image[lo:hi] for lo, hi in joined)
    out = sys.argv[1] if len(sys.argv) > 1 else os.path.join(ROOT, ".codex-local/standalone/image.pack")
    os.makedirs(os.path.dirname(out), exist_ok=True); packed = zlib.compress(plain, 9); open(out, "wb").write(packed)
    kept = sum(hi - lo for lo, hi in joined if hi <= CODE[1])
    print(f"{len(borders)} tables ({kinds}), {kept - 0x1000} bytes of the code's {CODE[1] - CODE[0]}; {len(plain) / 1e6:.1f} MB, packed {len(packed) / 1e6:.2f} MB -> {out}")
if __name__ == "__main__": main()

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
