"""Builds all ports as many small crates side by side (they call one another only by RVA), so that a change rebuilds one of them.

    python -B decomp/scripts/port/shards.py check [--jobs N]    the offline checker  -> .codex-local/port/port-check.exe
    python -B decomp/scripts/port/shards.py live  [--jobs N]    the library for attach.py's ports() -> .codex-local/port/ports.dll
    python -B decomp/scripts/port/shards.py play  [--jobs N]    the player without a game process -> .codex-local/port/play.exe
    python -B decomp/scripts/port/shards.py engine [--jobs N]   the same as a library the client is linked with (docs/handover/client_engine.cmd)
                                                                -> .codex-local/port/target-live/release/libhots_play.rlib
"""
import bisect
import json, os, re, shutil, subprocess, sys, time
ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
SRC = os.path.join(ROOT, "engine", "hots-engine", "src")
PORT = os.path.join(ROOT, ".codex-local", "port")
OUT = os.path.join(PORT, os.environ.get("PLAY_SHARDS", "shards"))  # another folder for a build beside somebody else's
COUNT = 32
RAW_COUNT = 200
TYPED = os.environ.get("PLAY_TYPED") == "1"  # calls between the ports by registers (play/typed.rs)
ALLOW = "#![allow(warnings, arithmetic_overflow, unconditional_panic, clippy::all)]\n"

def write(path, text):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    if not os.path.exists(path) or open(path, encoding="utf8").read() != text:
        with open(path, "w", encoding="utf8", newline="\n") as f:
            f.write(text)

def at(*parts):
    return os.path.join(SRC, *parts).replace("\\", "/")

def crate(name, body, deps="", extra=""):
    write(os.path.join(OUT, name, "Cargo.toml"), '[package]\nname = "%s"\nversion = "0.1.0"\nedition = "2021"\n%s[dependencies]\n%s' % (name, extra, deps))
    write(os.path.join(OUT, name, "src", "lib.rs"), ALLOW + body)

STAGE = os.path.join(PORT, "ported_stage")  # the built copies; NAME.rs.good = the last that compiled (others write these files meanwhile)

def hand_written():
    """ported/mod.rs: every port! item of every file beside it. The build takes copies."""
    os.makedirs(STAGE, exist_ok=True)
    for f in os.listdir(STAGE):
        if f.endswith(".rs"):
            os.remove(os.path.join(STAGE, f))
    for f in os.listdir(at("ported")):
        if f.endswith(".rs") and f != "mod.rs":
            shutil.copyfile(at("ported", f), os.path.join(STAGE, f))
    staged()

def staged():
    files = sorted(f[:-3] for f in os.listdir(STAGE) if f.endswith(".rs") and f != "mod.rs")
    items = []
    for m in files:
        with open(os.path.join(STAGE, m + ".rs"), encoding="utf8") as f:
            items += ["&%s::%s::PORT" % (m, n) for n in re.findall(r"(?m)^port!\(0x\w+,\s*(\w+)", f.read())]
    for place in (at("ported", "mod.rs"), os.path.join(STAGE, "mod.rs")):
        write(place, "//! Functions written by hand; they win over the converted ones of the same RVA. Generated list (shards.py).\n"
          + "".join("pub mod %s;\n" % m for m in files) + "pub static PORTS: &[&crate::rt::Port] = &[%s];\n" % ", ".join(items))


def split(kind, files, count):
    """The modules of each crate. The borders stay (borders_KIND.txt: every crate's last module) until a crate is twice
    its share, so a few new functions rebuild a few crates."""
    size = {m: os.path.getsize(at(kind, m + ".rs")) for m in files}
    total, place = sum(size.values()), os.path.join(OUT, "borders_%s.txt" % kind)
    borders = open(place).read().split() if os.path.exists(place) else []
    for _ in range(2):
        shards = [[] for _ in range(count)]
        for m in files:
            shards[bisect.bisect_left(borders, m) if borders else 0].append(m)
        if len(borders) == count - 1 and max(sum(size[m] for m in s) for s in shards) <= 2 * total / count + max(size.values()):
            break
        borders, had = [], 0
        for m in files:
            had += size[m]
            while len(borders) < count - 1 and had >= (len(borders) + 1) * total / count:
                borders.append(m)
        write(place, "\n".join(borders))
    return shards

PLACES = {"raw": {}, "ported": {}, "auto": {}}  # number -> the port's place, for typed()

def raw_crates(core, use):
    """the ports raw.py makes from machine code: (their crates, the RVAs that win over the other kinds)"""
    if not os.path.exists(at("raw", "mod.rs")):
        return [], []
    listed = {}
    with open(at("raw", "mod.rs"), encoding="utf8") as f:
        for m, name in re.findall(r"&(\w+)::(f_\w+)::PORT", f.read()):
            listed.setdefault(m, []).append(name)
    files = sorted(listed)
    shards = split("raw", files, RAW_COUNT)
    names = []
    for i, mods in enumerate(shards):
        if mods:
            names.append("raw%03d" % i)
            if TYPED:
                PLACES["raw"].update((r, names[-1] + "::" + p) for r, p in ports_named(at("raw"), mods))
            crate(names[-1], use + "".join('#[path = "%s"] pub mod %s;\n' % (at("raw", m + ".rs"), m) for m in mods)
                  + "pub static PORTS: &[&rt::Port] = &[%s];\n" % ", ".join("&%s::%s::PORT" % (m, f) for m in mods for f in listed[m]), core)
    with open(at("raw", "prefer.txt")) as f:
        prefer = sorted(int(x, 16) for x in f.read().split())
    return names, prefer


def called(files):
    """every RVA a port calls by its number, kept by file (called.json) as long as the file stays the same"""
    place, met = os.path.join(OUT, "direct", "called.json"), set()
    old = json.load(open(place)) if os.path.exists(place) else {}
    now = {}
    for f in files:
        s = os.stat(f)
        key = [s.st_mtime_ns, s.st_size]
        if f in old and old[f][0] == key:
            now[f] = old[f]
        else:
            with open(f, encoding="utf8") as t:
                now[f] = [key, sorted(set(x for y in re.findall(r"\bcall!\(\s*(?:[^;,()]*(?:\(\))?\s*;\s*)?(0x[0-9a-f]+)\s*[,)]|\btail!\([^;]*;\s*(0x[0-9a-f]+)\s*[,)]", t.read()) for x in y if x))]
        met.update(now[f][1])
    write(place, json.dumps(now))
    return met

CALL = re.compile(r"\bcall!\(\s*(?:[^;,()]*(?:\(\))?\s*;\s*)?(0x[0-9a-f]+)\s*([,)])")
SIGN = re.compile(r"[(\[{]|[)\]}]|,")
MOST = 8  # so many arguments go by registers (rt.rs, typed!)

def given(files):
    """(number, how many arguments) of every call of a port by its number, kept by file (typed/given.json)"""
    place, met = os.path.join(OUT, "typed", "given.json"), set()
    old = json.load(open(place)) if os.path.exists(place) else {}
    now = {}
    for f in files:
        s = os.stat(f)
        key = [s.st_mtime_ns, s.st_size]
        if f in old and old[f][0] == key:
            now[f] = old[f]
        else:
            with open(f, encoding="utf8") as t:
                text, here = t.read(), set()
            for m in CALL.finditer(text):
                many, last, depth = 0, m.end(), 0
                if m[2] == ",":
                    many = 1
                    for x in SIGN.finditer(text, m.end()):
                        if x[0] in "([{":
                            depth += 1
                        elif x[0] == ",":
                            if not depth:
                                many, last = many + 1, x.end()
                        elif depth:
                            depth -= 1
                        else:
                            break
                    many -= not text[last:x.start()].strip()  # a comma behind the last one
                here.add((m[1], many))
            now[f] = [key, sorted(here)]
        met.update(tuple(x) for x in now[f][1])
    write(place, json.dumps(now))
    return met

def typed(files, hot, places):
    """play/typed.rs: the functions for the numbers called most, and a few bytes for every other number and count of arguments"""
    own = [h for h in hot if h in places]
    k = {h: i for i, h in enumerate(own)}
    calls = sorted((r, n) for r, n in given(files) if n <= MOST)
    text = "crate::hots_typed! { ports\n%s\ncalls\n%s\n}\n" % ("\n".join("%s %s;" % (h, places[h]) for h in own), "\n".join(
        '%d %s "hots%d_%s" (%s) %s;' % (k[r], r, n, r, " ".join("abcdefgh"[:n]), places[r]) for r, n in calls if r in k))
    write(os.path.join(OUT, "typed", "own.rs"), text)
    # the four registers have their places on the stack right before the fifth argument: together they are the list
    spill = (".globl hots_spill\nhots_spill:\nmov [rsp+8], rcx\nmov [rsp+16], rdx\nmov [rsp+24], r8\nmov [rsp+32], r9\nsub rsp, 40\nlea rcx, [rsp+48]\n"
             "mov edx, r10d\nmov r8d, eax\ncall hots_by_number\nadd rsp, 40\nret\n")
    write(os.path.join(OUT, "typed", "rest.s"), spill + "".join(".globl hots%d_%s\nhots%d_%s:\nmov eax, %s\nmov r10d, %d\njmp hots_spill\n" % (n, r, n, r, r, n) for r, n in calls if r not in k))
    place = os.path.join(OUT, "typed").replace("\\", "/")
    return '#[cfg(typed)] include!("%s/own.rs");\n#[cfg(typed)] core::arch::global_asm!(include_str!("%s/rest.s"));\n' % (place, place)

def ports_named(folder, modules):
    """number -> name of its port in these files"""
    for m in modules:
        with open(os.path.join(folder, m + ".rs"), encoding="utf8") as f:
            for rva, name in re.findall(r"(?m)^\s*port!\((0x[0-9a-f]+),\s*(\w+)", f.read()):
                yield "0x%x" % int(rva, 16), "%s::%s" % (m, name)

def direct(files):
    """play/direct.rs: the entries of their own (hot.txt, the most called first) and the few bytes for every other number"""
    with open(at("play", "hot.txt"), encoding="utf8") as f:
        hot = ["0x" + x for x in f.read().split() if not x.startswith("#")][:8192]
    write(os.path.join(OUT, "direct", "own.rs"), "crate::hots_own! {\n%s\n}\n" % "\n".join("%d %s" % x for x in enumerate(hot)))
    rest = sorted(called(files) - set(hot))
    write(os.path.join(OUT, "direct", "rest.s"), "".join(".globl hots_%s\nhots_%s:\nmov r8d, %s\njmp hots_by_number\n" % (r, r, r) for r in rest))
    place = os.path.join(OUT, "direct").replace("\\", "/")
    return '#[cfg(direct)] include!("%s/own.rs");\n#[cfg(direct)] core::arch::global_asm!(include_str!("%s/rest.s"));\n#[cfg(not(direct))] pub static HOTS_OWN: &[u32] = &[];\n' % (place, place)

def generate(kind="play"):
    hand_written()
    listed = {}
    with open(at("auto", "mod.rs"), encoding="utf8") as f:
        for m, name in re.findall(r"&(\w+)::(f_\w+)::PORT", f.read()):
            listed.setdefault(m, []).append(name)
    # neighbours in the image stay together; the borders depend on names only as far as sizes allow
    files = sorted(listed)
    shards = split("auto", files, COUNT)
    core = 'port_core = { path = "../port_core" }\n'
    crate("port_core", '#[path = "%s"] pub mod rt;\n#[path = "%s"] pub mod helpers;\n#[path = "%s"] pub mod check;\n' % (at("rt.rs"), at("helpers.rs"), at("check.rs")))
    names = []
    use = "pub use port_core::{rt, helpers, call, callp, port, tail};\n"
    for i, mods in enumerate(shards):
        if mods:
            name = "auto%02d" % i
            names.append(name)
            if TYPED:
                PLACES["auto"].update((r, name + "::" + p) for r, p in ports_named(at("auto"), mods))
            crate(name, use + "".join('#[path = "%s"] pub mod %s;\n' % (at("auto", m + ".rs"), m) for m in mods)
                  + "pub static PORTS: &[&rt::Port] = &[%s];\n" % ", ".join("&%s::%s::PORT" % (m, f) for m in mods for f in listed[m]), core)
    crate("ported", use + '#[path = "%s"] pub mod ported;\npub use ported::PORTS;\n' % os.path.join(STAGE, "mod.rs").replace("\\", "/"), core)
    raw_names, prefer = raw_crates(core, use)
    deps = core + "".join('%s = { path = "../%s" }\n' % (n, n) for n in ["ported"] + names + raw_names)
    # by RVA the first wins: raw ports listed in raw/prefer.txt, then by hand, then converted, then the rest of raw
    ports = ("pub fn ports() -> impl Iterator<Item = &'static port_core::rt::Port> {\n    let mut met = std::collections::HashSet::new();\n"
             "    const PREFER: &[u32] = &[%s];\n"
             "    let raw: Vec<&[&'static port_core::rt::Port]> = vec![%s];\n"
             "    let first: Vec<_> = raw.iter().flat_map(|s| s.iter().copied()).filter(|p| PREFER.binary_search(&p.rva).is_ok()).collect();\n"
             "    let all: Vec<&[&'static port_core::rt::Port]> = vec![ported::PORTS, %s];\n"
             "    first.into_iter().chain(all.into_iter().chain(raw).flatten().copied()).filter(move |p| met.insert(p.rva))\n}\n" % (
                 ", ".join("0x%x" % r for r in prefer), ", ".join(n + "::PORTS" for n in raw_names), ", ".join(n + "::PORTS" for n in names)))
    crate("live", use + '#[path = "%s"] pub mod host;\n' % at("host.rs") + ports, deps, '[lib]\ncrate-type = ["cdylib"]\n')
    write(os.path.join(OUT, "check", "Cargo.toml"), '[package]\nname = "port-check"\nversion = "0.1.0"\nedition = "2021"\n[dependencies]\n' + deps)
    write(os.path.join(OUT, "check", "src", "main.rs"), ports + "fn main() { let p: Vec<_> = ports().collect(); std::process::exit(!port_core::check::main(&p) as i32) }\n")
    write(os.path.join(OUT, "play", "Cargo.toml"), '[package]\nname = "play"\nversion = "0.1.0"\nedition = "2021"\n[dependencies]\n' + deps)
    # at a fixed place no saved match uses: wherever the system would put it, it may stand on the game's own addresses
    write(os.path.join(OUT, "play", "build.rs"), 'fn main() { for x in ["/DYNAMICBASE:NO", "/FIXED", "/BASE:0x140000000"] { println!("cargo:rustc-link-arg-bins={x}") } println!("cargo:rerun-if-changed=build.rs") }\n')
    files = [os.path.join(folder, f) for kind in ("raw", "auto", "play") for folder, _, names_ in os.walk(at(kind)) for f in names_ if f.endswith(".rs")]
    sources = sorted(files + [os.path.join(STAGE, f) for f in os.listdir(STAGE) if f.endswith(".rs")] + [at("helpers.rs")])
    numbers = direct(sources)
    if TYPED:
        for r, p in ports_named(STAGE, sorted(f[:-3] for f in os.listdir(STAGE) if f.endswith(".rs") and f != "mod.rs")):
            PLACES["ported"].setdefault(r, "ported::ported::" + p)
        first = {"0x%x" % r for r in prefer}
        places = {**PLACES["raw"], **PLACES["auto"], **PLACES["ported"], **{r: p for r, p in PLACES["raw"].items() if r in first}}
        hot = []
        for name in ("hot.txt", "hot_match.txt") + (("hot_picture.txt",) if kind == "engine" else ()):  # only the client draws
            with open(at("play", name), encoding="utf8") as f:
                hot += ["0x" + x for l in f if not l.startswith("#") for x in l.split()]
        numbers += typed(sources, list(dict.fromkeys(hot)), places)
    write(os.path.join(OUT, "play", "src", "main.rs"), ALLOW + use + '#[path = "%s"] pub mod play;\n' % at("play", "mod.rs") + ports + numbers
          + "fn main() { std::process::exit(play::main(|| Box::new(ports()))) }\n")
    crate("hots_play", use + '#[path = "%s"] pub mod play;\n' % at("play", "mod.rs") + ports + numbers, deps)
    write(os.path.join(OUT, "Cargo.toml"), '[workspace]\nresolver = "2"\nmembers = [%s]\n[profile.dev]\nopt-level = 1\ndebug = 0\noverflow-checks = false\ndebug-assertions = false\ncodegen-units = 8\n'
          '[profile.release]\nopt-level = 3\npanic = "abort"\ncodegen-units = 4\n' % ", ".join('"%s"' % n for n in ["port_core", "ported", "live", "check", "play", "hots_play"] + names + raw_names))
    return names

def build(kind, jobs):
    generate(kind)
    env = dict(os.environ, CARGO_NET_OFFLINE="true", CARGO_TARGET_DIR=os.path.join(PORT, "target-" + ("shards" if kind == "check" else os.environ.get("PLAY_TARGET", "live"))))
    env["RUSTFLAGS"] = "-A warnings" + (" -C link-args=/DYNAMICBASE:NO -C link-args=/FIXED -C link-args=/BASE:0x10000000 -C link-args=/STACK:0x2000000" if kind == "check" else "")
    if kind != "check":  # the places of panics lie in the program: they are to begin with "src", not with this computer's folder (it has a space, so not in RUSTFLAGS)
        del env["RUSTFLAGS"]
        env["CARGO_ENCODED_RUSTFLAGS"] = "\x1f".join(["-A", "warnings", "--remap-path-prefix=%s=src" % ROOT] + (["--cfg", "direct"] if kind in ("play", "engine") else []) + (["--cfg", "typed"] if TYPED and kind in ("play", "engine") else []) + [x for x in os.environ.get("PLAY_RUSTC", "").split(";") if x])  # PLAY_RUSTC: more for the compiler, "-Cprofile-use=FILE"
    args = ["cargo", "build", "-q", "--jobs", str(jobs)] + (["-p", "port-check"] if kind == "check" else ["-p", {"engine": "hots_play"}.get(kind, kind), "--release"])
    began = time.time()
    for _ in range(8):
        r = subprocess.run(args, cwd=OUT, env=env, capture_output=True, text=True, encoding="utf8", errors="replace")
        bad = sorted(set(re.findall(r"--> \S*ported_stage[\\/](\w+\.rs)", r.stderr))) if r.returncode else []
        if not bad:
            break
        for f in bad:  # being written at this moment: the last state that compiled
            path = os.path.join(STAGE, f)
            old = path + ".good"
            print("%s does not compile now, %s" % (f, "its last good state is used" if os.path.exists(old) else "left out"))
            os.remove(path)
            if os.path.exists(old):
                shutil.copyfile(old, path)
        staged()
    if not r.returncode:
        for f in os.listdir(STAGE):
            if f.endswith(".rs"):
                shutil.copyfile(os.path.join(STAGE, f), os.path.join(STAGE, f + ".good"))
    if r.returncode:
        print(r.stderr[:6000])
        return r.returncode
    if kind == "engine":
        print("the engine for the client built in %.0f s" % (time.time() - began))
        return 0
    made, name = {"check": ("debug/port-check.exe", "port-check.exe"), "live": ("release/live.dll", os.environ.get("PORTS_DLL", "ports.dll")), "play": ("release/play.exe", os.environ.get("PLAY_EXE", "play.exe"))}[kind]
    shutil.copy2(os.path.join(env["CARGO_TARGET_DIR"], made), os.path.join(PORT, name))
    print("%s built in %.0f s" % (name, time.time() - began))
    return 0

if __name__ == "__main__":
    sys.exit(build(sys.argv[1], int(sys.argv[sys.argv.index("--jobs") + 1]) if "--jobs" in sys.argv else 6))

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
