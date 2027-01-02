//! Starts the client from its program: no memory of a process is needed. The image (decomp/scripts/port/boot_image.py: the
//! program's constants, its data as before the first instruction) is put where the ports expect it, then the program's own
//! entry runs - the static initialisers, the main function, the client's start - with threads and waits from kernel.rs and
//! what the process asks about itself answered here. When the client calls its frame, the replay is opened (mod.rs).
use super::{call, disk, kernel, state, stop, system::{machine, Machine}};
use crate::rt::*;

pub const IMAGE_SIZE: usize = 0x45a_e000;
/// The program's entry behind its first check: 0x1a2219c makes the stack cookie and goes on into the C runtime's start.
const ENTRY: u32 = 0x1a2219c;
/// IMAGE_TLS_DIRECTORY of the program.
const TLS_DIRECTORY: u64 = 0x2c03cd8;
const MODULES: u64 = 0x6e00_0000_0000;
/// The addresses of the system's functions: the import cells' (boot_image.py), then those handed out by name.
const SYSTEM: u64 = 0x6f00_0000_0000;
/// What the game's launcher hands to the client: a named piece of memory, offset -> value. 0x1157d70 takes it over (0x20 has to be 4) into
/// 0x3a22740; the seven copies of a running client hold the same there after every start: 7 at 0, -1 at 0x1c and 0x24 (0x30 before each here).
pub const STARTER: (&str, [(u64, u32); 4]) = ("Heroes of the Storm IPC Mem", [(0x20, 4), (0x30, 7), (0x4c, u32::MAX), (0x54, u32::MAX)]);
const WINDOW: u64 = 0x5_0000;
static mut KEPT_BY_WINDOWS: Vec<(u64, u32, u64)> = Vec::new();
static mut TIMERS: Vec<(u64, u64, u32)> = Vec::new();
static mut ENDED: Option<u64> = None;
/// Where the random bytes stand.
pub static mut SEED: u64 = 0x9e37_79b9_7f4a_7c15;
/// While a step of the start is being watched (memo.rs): the calls into the system's libraries (the drawing, ICU).
pub static mut CALLED: Option<Vec<Called>> = None;
/// A call of a method of Direct3D's that can be made again: which one (`METHODS`; 0: another call, which cannot), its words, what the words lead
/// to, the object it made, its result.
#[derive(Clone, Default, PartialEq)]
pub struct Called { pub method: u64, pub words: [u64; 7], pub data: Vec<u8>, pub made: u64, pub result: u64 }
/// By their places in the tables: IUnknown::Release; ID3D11Device::CreateTexture2D, CreateShaderResourceView; ID3D11DeviceContext::UpdateSubresource.
pub const METHODS: [u64; 4] = [2, 5, 7, 48];
unsafe fn about(m: &Machine, a: &[u64; 16]) -> Called {
    let ([device, context, _], none) = (super::screen::device(), Called::default());
    if device == 0 || a[0] < 0x10000 { return none }
    let is = |k: u64| r64(r64(a[0]) + 8 * k) == m.target;
    let mut words = [0; 7];
    words.copy_from_slice(&a[..7]);
    let bytes = |at: u64, n: u64| if at == 0 { Vec::new() } else { std::slice::from_raw_parts(at as *const u8, n as usize).to_vec() };
    if a[0] == device && is(5) && a[2] == 0 { words[4..].fill(0); return Called { method: 5, words, data: bytes(a[1], 44), ..none } } // no first contents
    if a[0] == device && is(7) { words[4..].fill(0); return Called { method: 7, words, data: bytes(a[2], 24), ..none } }
    if a[0] == context && is(48) && a[3] == 0 { // the whole of a level: its rows by the texture's own description
        (words[2], words[5], words[6]) = (a[2] as u32 as u64, a[5] as u32 as u64, a[6] as u32 as u64);
        let (mut kind, mut d) = (0u32, [0u32; 11]);
        native(r64(r64(a[1]) + 8 * 7), &[a[1], &mut kind as *mut u32 as u64, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0], std::ptr::addr_of_mut!(XMM) as *mut [u128; 6]); // GetType
        if kind != 3 { return none }
        native(r64(r64(a[1]) + 8 * 10), &[a[1], d.as_mut_ptr() as u64, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0], std::ptr::addr_of_mut!(XMM) as *mut [u128; 6]); // GetDesc: width, height, levels, layers, format
        let (tall, blocks) = ((d[1] >> (a[2] as u32 % d[2].max(1))).max(1), matches!(d[4], 70..=84 | 94..=99));
        return Called { method: 48, words, data: bytes(a[4], words[5] * if blocks { (tall + 3) / 4 } else { tall } as u64), ..none }
    }
    if is(2) { words[1..].fill(0); return Called { method: 2, words, ..none } }
    none
}
/// Makes such a call again: its objects are in `words` already.
pub unsafe fn calls(c: &Called) -> (u64, u64) {
    let (mut made, mut w) = (0u64, [0u64; 16]);
    w[..7].copy_from_slice(&c.words);
    let data = if c.data.is_empty() { 0 } else { c.data.as_ptr() as u64 };
    match c.method { 5 => (w[1], w[3]) = (data, &mut made as *mut u64 as u64), 7 => (w[2], w[3]) = (data, &mut made as *mut u64 as u64), 48 => w[4] = data, _ => {} }
    let r = native(r64(r64(w[0]) + 8 * c.method), &w, &mut [0u128; 6]);
    (r, made)
}
/// What is kept here of the client's state (memo.rs).
pub unsafe fn told() -> Vec<(&'static str, String)> {
    vec![("windows", format!("{KEPT_BY_WINDOWS:x?}")), ("timers", format!("{TIMERS:x?} {ENDED:?}")), ("seed", format!("{SEED:x}")), ("libraries", format!("{LIBRARIES:?}")), ("locales", format!("{} {}", KINDS.len(), LOCALES.len()))]
}
const HANDED_OUT: u64 = SYSTEM + 0x1_0000;

/// The program image instead of a saved state?
pub fn is_image(path: &str) -> bool { !std::path::Path::new(&format!("{path}.heap")).exists() }
/// The functions of the program's self-protection, scrambled so that they are not read: nobody looked into them, they are not run here
/// (0 for the caller). How often each was asked for.
pub static mut PROTECTED: std::collections::BTreeMap<u32, u64> = std::collections::BTreeMap::new();
pub unsafe fn report() {
    let asked: Vec<String> = (*std::ptr::addr_of!(PROTECTED)).iter().filter(|x| *x.1 > 0).map(|(r, n)| format!("{r:x} x{n}")).collect();
    if !asked.is_empty() { println!("of the program's self-protection, not run: {}", asked.join(", ")) }
}
/// The place of the image (row "base" of boot_image.tsv), taken before anything of this process can lie there.
const PLACE: u64 = 0x7ff6_d69a_0000;
static mut HELD: u64 = 0;
pub fn hold() -> bool { unsafe { if HELD == 0 { HELD = state::VirtualAlloc(PLACE, IMAGE_SIZE, 0x2000, 4) } HELD == PLACE } }
/// The image as the client carries it inside itself (decomp/scripts/port/pack_image.py), unpacked, and the build it is to be. Set before
/// `reserved`; without it the image is read from files.
pub struct Carried { pub pack: Vec<u8>, pub build: u32 }
pub static mut CARRIED: Option<Carried> = None;
/// The builds the engine's code is right for, the one it was taken from first (docs/handover/two-versions.md): a whole match of each has the
/// sums the game wrote into its replay.
pub const BUILDS: [u32; 4] = [98785, 98858, 98746, 98348];
/// Where the image names its build: as a text, and as a number.
const NAMED: ([u64; 3], [u64; 2]) = ([0x2990ff9, 0x2991019, 0x4501ee6], [0x4501f54, 0x4501f5c]);
unsafe fn renumber(build: u32) {
    let (old, new) = (BUILDS[0].to_string(), build.to_string());
    for at in NAMED.0 {
        if std::slice::from_raw_parts(img(at) as *const u8, old.len()) != old.as_bytes() { panic!("the image does not name its build at {at:x}") }
        std::ptr::copy_nonoverlapping(new.as_ptr(), img(at) as *mut u8, new.len());
    }
    for at in NAMED.1 {
        if r32(img(at)) != BUILDS[0] { panic!("the image does not name its build at {at:x}") }
        w32(img(at), build);
    }
}
/// Puts the image at its place; false when something of this process lies there.
pub unsafe fn reserved(path: &str) -> bool {
    let carried = (*std::ptr::addr_of_mut!(CARRIED)).take();
    let word = |p: &[u8], k: usize| u32::from_le_bytes(p[k..k + 4].try_into().unwrap()) as usize;
    let list = carried.as_ref().map(|c| { let from = 16 + 8 * word(&c.pack, 8); from..from + word(&c.pack, 12) });
    let facts = match (&carried, &list) {
        (Some(c), Some(list)) => String::from_utf8_lossy(&c.pack[list.clone()]).into_owned(),
        _ => std::fs::read_to_string(format!("{path}.tsv")).unwrap_or_else(|e| panic!("{path}.tsv: {e}")),
    };
    let m = machine();
    let mut libraries = Vec::new();
    for row in facts.lines() {
        let n: Vec<&str> = row.split('\t').collect();
        let at = u64::from_str_radix(n[1], 16).expect("a number of the image's list");
        match n[0] { "base" => { assert!(!cfg!(typed) || at == crate::rt::FIXED, "the image is to lie at {:x} (rt.rs, img)", crate::rt::FIXED); BASE = at } "system" => { m.names.insert(at, n[2].to_string()); } "protected" => { PROTECTED.insert(at as u32, 0); } "library" => libraries.push(n[2].to_string()), _ => {} }
    }
    if let (Some(c), Some(list)) = (&carried, list) {
        if HELD != BASE && state::VirtualAlloc(BASE, IMAGE_SIZE, 0x2000, 4) != BASE { return false }
        // the program's code is not there: only the pages with tables the ports read are opened, a look at any other ends the engine
        if state::VirtualAlloc(BASE + CODE_ENDS, IMAGE_SIZE - CODE_ENDS as usize, 0x1000, 4) == 0 { return false }
        let mut from = list.end;
        for k in 0..word(&c.pack, 8) {
            let (at, size) = (word(&c.pack, 16 + 8 * k), word(&c.pack, 20 + 8 * k));
            if at as u64 + size as u64 > IMAGE_SIZE as u64 || (at as u64) < CODE_ENDS && state::VirtualAlloc(BASE + at as u64, size, 0x1000, 4) == 0 { return false }
            std::ptr::copy_nonoverlapping(c.pack[from..from + size].as_ptr(), (BASE + at as u64) as *mut u8, size);
            from += size;
        }
        if c.build != BUILDS[0] { renumber(c.build) }
    } else {
        if state::VirtualAlloc(BASE, IMAGE_SIZE, if HELD == BASE { 0x1000 } else { 0x3000 }, 4) != BASE { return false }
        let image = std::fs::read(format!("{path}.bin")).expect("the image");
        std::ptr::copy_nonoverlapping(image.as_ptr(), BASE as *mut u8, image.len().min(IMAGE_SIZE));
        // PLAY_BUILD=NUMBER: the image of 98785 as another build (with PLAY_OLDER, below, tries whether the code is right for it)
        if let Some(build) = std::env::var("PLAY_BUILD").ok().and_then(|b| b.parse().ok()) { renumber(build) }
    }
    // the game's own libraries lie in its folder; the list only says where they lay on the computer it was made on
    let beside = super::live::data().ok().map(|data| data.join("Support64"));
    let libraries: Vec<std::path::PathBuf> = libraries.iter().map(|path| {
        let there = beside.as_ref().map(|folder| folder.join(path.rsplit('\\').next().unwrap())).filter(|file| file.is_file());
        there.unwrap_or_else(|| path.into())
    }).collect();
    let Some(folder) = libraries.first().and_then(|l| l.parent()) else { return true };
    BESIDE = folder.display().to_string();
    // the copies that lie at the same place in every start (settled.rs), if all of them can
    let names: Vec<String> = libraries.iter().filter(|l| l.parent() == Some(folder)).map(|l| l.file_name().unwrap().to_string_lossy().into_owned()).collect();
    let copies = if names.len() == libraries.len() { super::settled::open(path, folder, &names) } else { None };
    for file in &libraries { open_library(m, &copies.as_ref().map_or(file.clone(), |to| to.join(file.file_name().unwrap().to_ascii_lowercase())).display().to_string()) }
    true
}
/// Where the program's constants begin, behind its code.
const CODE_ENDS: u64 = 0x262_d000;
/// The game's open libraries (ICU) are what they are for the client: its import cells lead to their functions, their objects' methods
/// are called as they stand.
static mut OPEN: Vec<(u64, u64)> = Vec::new();
unsafe fn open_library(m: &mut Machine, path: &str) {
    let module = LoadLibraryExW(state::wide(path).as_ptr(), 0, 8); // with the libraries beside it
    if module == 0 { panic!("{path} cannot be loaded") }
    let size = r32(module + r32(module + 0x3c) as u64 + 0x50) as u64;
    OPEN.push((module, module + size));
    let start = path.rsplit('\\').next().unwrap().to_lowercase() + "!";
    for (at, name) in m.names.clone() {
        let Some(short) = name.strip_prefix(&start) else { continue };
        let real = GetProcAddress(module, format!("{short}\0").as_ptr());
        if real == 0 { panic!("{path} has no {short}") }
        m.names.insert(real, name.clone());
        // the client would hand the library its own allocator: the library keeps the one it has
        if short != "u_setMemoryFunctions_52" { w64(img(0x262_e000 + (at - SYSTEM) / 2), real); }
    }
}
/// A library of the system's, for the client that draws (screen.rs): all its functions and the methods of its objects.
pub unsafe fn opened(module: u64) { OPEN.push((module, module + r32(module + r32(module + 0x3c) as u64 + 0x50) as u64)) }
pub unsafe fn opened_at(at: u64) { if !is_open(at) { let mut i = [0u64; 6]; if state::VirtualQuery(at, i.as_mut_ptr(), 48) != 0 { opened(i[1]) } } }
pub unsafe fn beside_the_game(library: &str) -> String { format!("{}\\{library}", BESIDE) }
static mut BESIDE: String = String::new();
pub unsafe fn is_open(a: u64) -> bool { (*std::ptr::addr_of!(OPEN)).iter().any(|(lo, hi)| (*lo..*hi).contains(&a)) }
/// Calls machine code with everything a call hands over: four registers, twelve words on the stack, xmm0 to xmm5; xmm0 comes back too.
#[unsafe(naked)]
unsafe extern "C" fn native(at: u64, words: *const [u64; 16], floats: *mut [u128; 6]) -> u64 {
    core::arch::naked_asm!("push rbx", "push rsi", "push rdi", "sub rsp,0x80", "mov rax,rcx", "mov rsi,rdx", "mov rbx,r8", "xor edi,edi",
        "2:", "mov r10,[rsi+rdi*8+32]", "mov [rsp+rdi*8+32],r10", "inc rdi", "cmp rdi,12", "jne 2b",
        "movups xmm0,[rbx]", "movups xmm1,[rbx+16]", "movups xmm2,[rbx+32]", "movups xmm3,[rbx+48]", "movups xmm4,[rbx+64]", "movups xmm5,[rbx+80]",
        "mov rcx,[rsi]", "mov rdx,[rsi+8]", "mov r8,[rsi+16]", "mov r9,[rsi+24]", "call rax", "movups [rbx],xmm0",
        "add rsp,0x80", "pop rdi", "pop rsi", "pop rbx", "ret")
}
pub unsafe fn as_it_is(m: &mut Machine, a: &[u64; 16]) -> u64 {
    let watched = (*std::ptr::addr_of!(CALLED)).is_some();
    let mut called = if watched { about(m, a) } else { Called::default() };
    let result = native(m.target, a, std::ptr::addr_of_mut!(XMM) as *mut [u128; 6]);
    if watched {
        called.result = if called.method == 48 || called.method == 2 { 0 } else { result as u32 as u64 };
        if matches!(called.method, 5 | 7) { called.made = r64(a[3]); called.words[3] = 0; if called.result != 0 { called.method = 0 } }
        match called.method { 5 => called.words[1] = 0, 7 => called.words[2] = 0, 48 => called.words[4] = 0, _ => {} }
        if let Some(all) = &mut *std::ptr::addr_of_mut!(CALLED) { all.push(called) }
    }
    result
}

/// A thread's table of thread-local blocks with the program's own block in it.
pub unsafe fn thread_blocks() -> Vec<u64> {
    let d = img(TLS_DIRECTORY);
    let (from, to, zeros) = (r64(d), r64(d + 8), r32(d + 0x20) as u64);
    let block = state::room((to - from + zeros + 0x1000) as usize, 0x3000, 4);
    std::ptr::copy_nonoverlapping(from as *const u8, block as *mut u8, (to - from) as usize);
    w32(r64(d + 0x10), 0);
    let mut blocks = vec![0; 1088];
    blocks[0] = block;
    blocks
}
/// The thread's block as the C runtime reads it: itself, its stack, its id, the thread-local blocks, the process's block.
pub unsafe fn thread_block(id: u32, low: u64, top: u64) -> u64 {
    static mut PROCESS: u64 = 0;
    if PROCESS == 0 {
        PROCESS = state::room(0x2000, 0x3000, 4);
        w64(PROCESS + 0x10, BASE); w64(PROCESS + 0x20, PROCESS + 0x1000); // the process's parameters: none
    }
    let t = state::room(0x2000, 0x3000, 4);
    w64(t + 8, top); w64(t + 0x10, low); w64(t + 0x30, t); w64(t + 0x40, 0x2000); w64(t + 0x48, id as u64); w64(t + 0x60, PROCESS);
    t
}
pub unsafe fn thread_callbacks(reason: u64) {
    let mut at = r64(img(TLS_DIRECTORY) + 0x18);
    while r64(at) != 0 {
        // those of the program's self-protection have no port and are not run: the image is as they leave it
        if super::find((r64(at) - BASE) as u32).is_some() { call(Target::Address(r64(at)), &[BASE, reason, 0]); }
        at += 8;
    }
}

/// The number of the game's build. The image has it as a text ("B98785", what 0x1eeeb40 gives) and once more inside the code of two
/// functions; here both follow the text, so that the same code opens the data of the build its image was made for.
pub static BUILD: [Port; 2] = [
    Port { rva: 0x1eeeb20, name: "build", args: &[], result: 8, floats: 0, float_result: false, run: build },
    Port { rva: 0x1eeeb60, name: "build of the data", args: &[], result: 8, floats: 0, float_result: false, run: build },
];
unsafe fn build(_: &[u64]) -> u64 {
    let text = img(0x2990ff8);
    (1..).map(|k| r8(text + k)).take_while(u8::is_ascii_digit).fold(0, |n, d| n * 10 + (d - b'0') as u64)
}

pub static mut HOME: String = String::new();
static mut INSTALL: String = String::new();
pub unsafe fn start(folder: &std::path::Path) -> ! {
    state::watch_faults();
    let m = machine();
    m.heap.room(4 << 30);
    m.crt.room(64 << 30);
    m.filetime = 0x1dd_9269_7e97_e576;
    m.tick = 100_000;
    HOME = folder.display().to_string();
    INSTALL = std::env::var("PLAY_DATA").map(std::path::PathBuf::from).or_else(|_| super::live::data()).expect("the game's data").display().to_string();
    disk::lay_over(&INSTALL, folder.join("Install"));
    // PLAY_OLDER=FOLDER: what hots-game-data's older.rs has made for the version, laid over the installed game (PLAY_DATA)
    if let Some(folder) = std::env::var_os("PLAY_OLDER") { disk::OLDER = Some(folder.into()) }
    // looked through first; the folders the client has named stay behind them
    if let Some(maps) = std::env::var_os("PLAY_MAPS") { disk::MAPS = std::env::split_paths(&maps).chain(std::mem::take(&mut *std::ptr::addr_of_mut!(disk::MAPS))).collect() }
    let documents = folder.join("Documents").join("Heroes of the Storm");
    std::fs::create_dir_all(&documents).expect("the folder for the client's documents");
    // the languages the data of this installation are in, as the starter sets them: "ruRU speech?", "ruRU text?" among the tags
    let about = std::fs::read_to_string(format!("{INSTALL}\\.build.info")).unwrap_or_default();
    let language = |what: &str| about.find(what).and_then(|k| about.get(k.checked_sub(4)?..k)).map(String::from);
    let mut variables = if super::screen::ON { super::screen::variables() } else { String::from("headlessNoRender=true\r\nheadlessReduceMemory=true\r\nsound=false\r\n") };
    for (name, what) in [("localeidassets", " speech?"), ("localeiddata", " text?"), ("localeidinstall", " text?")] {
        if let Some(l) = language(what) { variables += &format!("{name}={l}\r\n") }
    }
    // PLAY_OPTIONS=NAME=VALUE;...: more of the client's own options
    for o in std::env::var("PLAY_OPTIONS").iter().flat_map(|o| o.split(';')) { variables += &format!("{o}\r\n") }
    std::fs::write(documents.join("Variables.txt"), &variables).expect("the client's variables");
    super::borrowed::gates(SYSTEM, 0x2000);
    // PLAY_PROFILE=SECONDS: looks a thousand times a second where the client is; at the end how much of it each function was in
    // (itself and all it calls), and how much it was at the top; PLAY_LATER=SECONDS: begins that much later,
    // PLAY_LATER=open: when the replay is being opened
    let at_open = std::env::var("PLAY_LATER").as_deref() == Ok("open");
    let later = std::time::Duration::from_secs_f64(std::env::var("PLAY_LATER").ok().and_then(|x| x.parse().ok()).unwrap_or(0.0));
    if let Some(s) = std::env::var("PLAY_PROFILE").ok().and_then(|x| x.parse::<f64>().ok()) {
        std::thread::spawn(move || {
            std::thread::sleep(later);
            while at_open && !std::ptr::read_volatile(std::ptr::addr_of!(super::open::OPENING)) { std::thread::sleep(std::time::Duration::from_millis(5)) }
            let (mut within, mut top, mut looks) = (std::collections::HashMap::<u32, u32>::new(), std::collections::HashMap::<u32, u32>::new(), 0u32);
            let began = std::time::Instant::now();
            while began.elapsed().as_secs_f64() < s {
                std::thread::sleep(std::time::Duration::from_millis(1));
                let depth = std::ptr::read_volatile(std::ptr::addr_of!(super::DEPTH)).min(4096);
                let mut seen: Vec<u32> = (0..depth).map(|k| std::ptr::read_volatile(std::ptr::addr_of!(super::CHAIN[k]))).collect();
                looks += 1;
                if let Some(r) = seen.last() { *top.entry(*r).or_default() += 1 }
                seen.sort_unstable();
                seen.dedup();
                for r in seen { *within.entry(r).or_default() += 1 }
            }
            for (what, counted) in [("within", within), ("at the top", top)] {
                let mut rows: Vec<(u32, u32)> = counted.into_iter().collect();
                rows.sort_by_key(|x| std::cmp::Reverse(x.1));
                println!("{looks} looks in {s} s, {what}: {}", rows.iter().take(60).map(|(r, n)| format!("{r:x} {:.1}%", *n as f64 * 100.0 / looks as f64)).collect::<Vec<_>>().join(", "));
            }
        });
    }
    // PLAY_PLACES=FILE: the processor's own place in this program (u64 each, a thousand times a second for PLAY_PROFILE seconds, else 60),
    // the first word being where the program lies: what a call costs shows only there (places.py names them)
    if let Ok(file) = std::env::var("PLAY_PLACES") {
        #[link(name = "kernel32")] extern "system" {
            fn GetCurrentThreadId() -> u32; fn OpenThread(access: u32, inherit: i32, id: u32) -> isize; fn SuspendThread(t: isize) -> u32;
            fn ResumeThread(t: isize) -> u32; fn GetThreadContext(t: isize, c: *mut u8) -> i32; fn GetModuleHandleW(name: *const u16) -> u64;
        }
        let thread = OpenThread(0xa, 0, GetCurrentThreadId());
        let seconds = std::env::var("PLAY_PROFILE").ok().and_then(|x| x.parse::<f64>().ok()).unwrap_or(60.0);
        std::thread::spawn(move || {
            #[repr(align(16))] struct Context([u8; 1232]);
            std::thread::sleep(later);
            while at_open && !std::ptr::read_volatile(std::ptr::addr_of!(super::open::OPENING)) { std::thread::sleep(std::time::Duration::from_millis(5)) }
            let (mut c, mut places, began) = (Box::new(Context([0; 1232])), vec![GetModuleHandleW(std::ptr::null())], std::time::Instant::now());
            places.reserve(1 << 20); // nothing may be allocated while the thread stands still
            while began.elapsed().as_secs_f64() < seconds && places.len() < 1 << 20 {
                std::thread::sleep(std::time::Duration::from_millis(1));
                w32(c.0.as_ptr() as u64 + 0x30, 0x10_0001);
                if SuspendThread(thread) == u32::MAX { break }
                let known = GetThreadContext(thread, c.0.as_mut_ptr());
                ResumeThread(thread);
                if known != 0 { places.push(r64(c.0.as_ptr() as u64 + 0xf8)) }
            }
            let _ = std::fs::write(&file, places.iter().flat_map(|p| p.to_le_bytes()).collect::<Vec<u8>>());
            println!("{} places kept", places.len() - 1);
        });
    }
    // PLAY_CHAINS=FILE: the whole chain of running functions, a thousand times a second to the end of PLAY_PROFILE seconds (else 60): microseconds
    // since the start, the processor's place, the depth, the functions from the outermost on (tree.py reads it)
    if let Ok(file) = std::env::var("PLAY_CHAINS") {
        #[link(name = "kernel32")] extern "system" {
            fn GetCurrentThreadId() -> u32; fn OpenThread(access: u32, inherit: i32, id: u32) -> isize; fn SuspendThread(t: isize) -> u32;
            fn ResumeThread(t: isize) -> u32; fn GetThreadContext(t: isize, c: *mut u8) -> i32; fn GetModuleHandleW(name: *const u16) -> u64;
        }
        let thread = OpenThread(0xa, 0, GetCurrentThreadId());
        let seconds = std::env::var("PLAY_PROFILE").ok().and_then(|x| x.parse::<f64>().ok()).unwrap_or(60.0);
        std::thread::spawn(move || {
            #[repr(align(16))] struct Context([u8; 1232]);
            let (mut c, mut kept, began) = (Box::new(Context([0; 1232])), Vec::<u32>::with_capacity(64 << 20), std::time::Instant::now());
            kept.push(GetModuleHandleW(std::ptr::null()) as u32);
            let mut to = std::io::BufWriter::new(std::fs::File::create(&file).expect("PLAY_CHAINS=FILE"));
            while began.elapsed().as_secs_f64() < seconds {
                std::thread::sleep(std::time::Duration::from_millis(1));
                w32(c.0.as_ptr() as u64 + 0x30, 0x10_0001);
                if SuspendThread(thread) == u32::MAX { break }
                GetThreadContext(thread, c.0.as_mut_ptr());
                let depth = std::ptr::read_volatile(std::ptr::addr_of!(super::DEPTH)).min(4096);
                let place = r64(c.0.as_ptr() as u64 + 0xf8);
                if kept.len() + depth + 4 < kept.capacity() {
                    kept.extend_from_slice(&[began.elapsed().as_micros() as u32, place as u32, (place >> 32) as u32, depth as u32]);
                    for k in 0..depth { kept.push(std::ptr::read_volatile(std::ptr::addr_of!(super::CHAIN[k]))) }
                }
                ResumeThread(thread);
                use std::io::Write;
                for w in kept.drain(..) { let _ = to.write_all(&w.to_le_bytes()); }
                let _ = to.flush();
            }
        });
    }
    // PLAY_LIMIT=SECONDS: then it says where the client is (a few looks, a tenth of a second apart) and ends
    if let Some(s) = std::env::var("PLAY_LIMIT").ok().and_then(|x| x.parse().ok()) {
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(s));
            for _ in 0..12 {
                let d = (*std::ptr::addr_of!(super::DEPTH)).min(4096);
                println!("now in {}", (0..d).rev().take(16).map(|k| format!("{:x}", super::CHAIN[k])).collect::<Vec<_>>().join(" < "));
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            println!("clock {}{}", machine().tick, kernel::standing());
            use std::io::Write;
            let _ = std::io::stdout().flush();
            super::TerminateProcess(-1, 4);
        });
    }
    super::memo::begins(&super::RUN.as_ref().map_or(String::new(), |r| r.0[0].clone()), &HOME, &variables, &INSTALL);
    kernel::start(0x20_0000);
    thread_callbacks(1);
    call(Target::Rva(ENTRY), &[]);
    stop("the client ended")
}

unsafe fn text_out(at: u64, room: u64, text: &str) -> u64 { // characters without the zero; room in characters
    let w = state::wide(text);
    if at == 0 || (room as usize) < w.len() { return w.len() as u64 }
    std::ptr::copy_nonoverlapping(w.as_ptr(), at as *mut u16, w.len());
    w.len() as u64 - 1
}
unsafe fn keep(text: &[u8]) -> u64 { let at = machine().crt.take(text.len() as u64 + 16, 16); std::ptr::copy_nonoverlapping(text.as_ptr(), at as *mut u8, text.len()); at }
unsafe fn keep_wide(text: &str) -> u64 { let w = state::wide(text); keep(std::slice::from_raw_parts(w.as_ptr() as *const u8, w.len() * 2)) }
unsafe fn program() -> String { format!("{}\\Versions\\Base98785\\HeroesOfTheStorm_x64.exe", INSTALL) }

/// Libraries the program asks for by name: a handle for those whose functions are answered here.
static mut LIBRARIES: Vec<String> = Vec::new();
unsafe fn library(m: &mut Machine, name: &str) -> u64 {
    let short = name.rsplit(['\\', '/']).next().unwrap().to_lowercase();
    let short = if short.contains('.') { short } else { short + ".dll" };
    if short == "heroesofthestorm_x64.exe" { return BASE }
    if let Some(h) = super::screen::library(&short) { m.error = 0; return h }
    if !["kernel32.dll", "ntdll.dll", "user32.dll", "advapi32.dll", "kernelbase.dll", "ws2_32.dll", "winmm.dll", "shell32.dll", "ole32.dll", "shlwapi.dll", "mpr.dll", "netapi32.dll"].contains(&short.as_str()) {
        super::system::note(m, &format!("the library {short} is not given"));
        m.error = 126;
        return 0;
    }
    let k = LIBRARIES.iter().position(|l| *l == short).unwrap_or_else(|| { LIBRARIES.push(short); LIBRARIES.len() - 1 });
    m.error = 0;
    MODULES + (((k + 1) as u64) << 20)
}
unsafe fn function(m: &mut Machine, module: u64, name: &str) -> u64 {
    if let Some(at) = super::screen::function(m, module, name) { return at }
    let Some(library) = module.checked_sub(MODULES + (1 << 20)).and_then(|k| LIBRARIES.get((k >> 20) as usize)) else { m.error = 127; return 0 };
    if !super::system::answered(name) { super::system::note(m, &format!("{library} has no function {name}")); m.error = 127; return 0 }
    let full = format!("{library}!{name}");
    if let Some((at, _)) = m.names.iter().find(|(at, n)| **n == full && **at >= HANDED_OUT) { return *at }
    let at = HANDED_OUT + 16 * m.names.len() as u64;
    m.names.insert(at, full);
    at
}

#[link(name = "kernel32")]
extern "system" { fn LoadLibraryExW(name: *const u16, file: u64, flags: u32) -> u64; fn GetProcAddress(module: u64, name: *const u8) -> u64;
    fn EnumSystemLocalesW(each: unsafe extern "system" fn(*const u16) -> i32, flags: u32) -> i32;
    fn EnumSystemLocalesEx(each: unsafe extern "system" fn(*const u16, u32, i64) -> i32, flags: u32, with: i64, reserved: u64) -> i32; }
unsafe extern "system" fn named_locale(name: *const u16, flags: u32, _: i64) -> i32 { KINDS.push(flags); locale(name) }
static mut KINDS: Vec<u32> = Vec::new();
static mut LOCALES: Vec<Vec<u16>> = Vec::new();
unsafe extern "system" fn locale(name: *const u16) -> i32 {
    let mut n = 0;
    while *name.add(n) != 0 { n += 1 }
    LOCALES.push(std::slice::from_raw_parts(name, n + 1).to_vec());
    1
}

type Answer = unsafe fn(&mut Machine, &[u64; 16]) -> u64;
pub fn answer(name: &str) -> Option<Answer> {
    #[allow(unused_unsafe)]
    Some(unsafe { match name {
        "u_setMemoryFunctions_52" => |_, a| { if a[4] != 0 { w32(a[4], 0) } 0 },
        "GetModuleHandleW" => |m, a| if a[0] == 0 { BASE } else { library(m, &disk::wide_text(a[0])) },
        "GetModuleHandleA" => |m, a| if a[0] == 0 { BASE } else { library(m, &disk::plain_text(a[0])) },
        "GetModuleHandleExW" => |m, a| { let h = if a[0] & 4 != 0 { if a[1].wrapping_sub(BASE) < IMAGE_SIZE as u64 { BASE } else { 0 } } else if a[1] == 0 { BASE } else { library(m, &disk::wide_text(a[1])) }; w64(a[2], h); (h != 0) as u64 },
        "LoadLibraryW" | "LoadLibraryExW" => |m, a| library(m, &disk::wide_text(a[0])),
        "LoadLibraryA" | "LoadLibraryExA" => |m, a| library(m, &disk::plain_text(a[0])),
        "FreeLibrary" => |_, _| 1,
        "GetProcAddress" => |m, a| if a[1] < 0x10000 { m.error = 127; 0 } else { function(m, a[0], &disk::plain_text(a[1])) },
        "GetModuleFileNameW" => |m, a| { m.error = 0; if a[0] != 0 && a[0] != BASE { m.error = 126; return 0 } text_out(a[1], a[2] as u32 as u64, &program()) },
        "GetCommandLineW" => |_, _| { static mut IT: u64 = 0; if IT == 0 { IT = keep_wide(&format!("\"{}\"", program())) } IT },
        "GetCommandLineA" => |_, _| { static mut IT: u64 = 0; if IT == 0 { IT = keep(format!("\"{}\"\0", program()).as_bytes()) } IT },
        "GetEnvironmentStringsW" => |_, _| keep_wide("SystemRoot=C:\\Windows\0"),
        "FreeEnvironmentStringsW" => |_, _| 1,
        "GetEnvironmentVariableW" | "GetEnvironmentVariableA" => |m, _| { m.error = 203; 0 },
        "SetEnvironmentVariableW" | "SetCurrentDirectoryW" => |_, _| 1,
        "GetCurrentDirectoryW" => |_, a| text_out(a[1], a[0] as u32 as u64, &INSTALL),
        "GetStartupInfoW" => |_, a| { std::ptr::write_bytes(a[0] as *mut u8, 0, 0x68); w32(a[0], 0x68); 0 },
        "GetStdHandle" | "GetConsoleWindow" => |_, _| 0,
        "GetConsoleMode" | "GetConsoleCP" | "SetConsoleCtrlHandler" => |_, _| 0,
        "SetStdHandle" => |_, _| 1,
        "OutputDebugStringA" => |m, a| { let t = disk::plain_text(a[0]); if disk::FILES { println!("says: {}", t.trim_end()) } m.error = 0; 0 },
        "OutputDebugStringW" => |m, a| { let t = disk::wide_text(a[0]); if disk::FILES { println!("says: {}", t.trim_end()) } m.error = 0; 0 },
        "IsDebuggerPresent" => |_, _| 0,
        "SetUnhandledExceptionFilter" => |_, _| 0,
        "RtlEncodePointer" | "RtlDecodePointer" | "EncodePointer" | "DecodePointer" => |_, a| a[0],
        "GetProcessHeap" => |_, _| 0x123_0000,
        "HeapCreate" => |_, _| 0x124_0000,
        "HeapLock" | "HeapUnlock" | "HeapSetInformation" | "HeapDestroy" => |_, _| 1,
        "LocalAlloc" | "GlobalAlloc" => |m, a| m.crt.take(a[1], 16),
        "LocalFree" | "GlobalFree" => |m, a| { m.crt.give(a[0], 16); 0 },
        "InitializeCriticalSectionAndSpinCount" | "InitializeCriticalSectionEx" => |_, a| { std::ptr::write_bytes(a[0] as *mut u8, 0, 0x28); w64(a[0], u64::MAX); w32(a[0] + 8, u32::MAX); 1 },
        "VirtualAlloc" => |m, a| { let protect = if a[3] as u32 & 0xf0 != 0 { 4 } else { a[3] as u32 }; let r = if a[0] == 0 { state::side_by_side(a[1] as usize, a[2] as u32, protect) } else { state::there(a[0], a[1] as usize, a[2] as u32, protect) }; m.error = if r == 0 { 8 } else { 0 }; r },
        "VirtualFree" => |_, a| state::free_part(a[0], a[1], a[2] as u32),
        "VirtualQuery" => |_, a| state::VirtualQuery(a[0], a[1] as *mut u64, a[2] as usize) as u64,
        "FlushInstructionCache" => |_, _| 1,
        "ExitProcess" | "TerminateProcess" => |_, a| stop(&format!("the client ends itself, code {:x}", a[0].min(a[1]))),
        "RaiseException" => |m, a| {
            if a[0] as u32 == 0x406D_1388 { return 0 } // a thread's name for a debugger
            let shown: Vec<String> = (0..(a[2] as u32).min(4) as u64).map(|k| format!("{:x}", r64(a[3] + 8 * k))).collect();
            stop(&format!("the client raises {:x} ({}), {}", a[0] as u32, shown.join(", "), m.error))
        },
        "MessageBoxW" => |_, a| stop(&format!("the client shows a message: {} / {}", disk::wide_text(a[2]), disk::wide_text(a[1]))),
        // no key of the user's registry is read
        "RegOpenKeyExW" | "RegOpenKeyExA" | "RegOpenKeyA" | "RegQueryValueExW" | "RegQueryValueExA" | "RegEnumKeyExW" | "RegEnumValueW" | "RegCreateKeyExW" | "RegSetValueExW" | "RegDeleteKeyW" | "RegDeleteValueW" => |_, _| 2,
        "RegCloseKey" | "RegFlushKey" => |_, _| 0,
        "SHGetFolderPathW" => |_, a| { // the client's own folders: CSIDL_PERSONAL and the like
            let name = match a[1] as u32 & 0xff { 0x05 => "Documents", 0x23 => return { text_out(a[4], 260, &std::env::var("ProgramData").unwrap_or_default()); 0 }, 0x1c | 0x1a => "AppData", 0x24 => return { text_out(a[4], 260, "C:\\Windows"); 0 }, 0x25 => return { text_out(a[4], 260, "C:\\Windows\\System32"); 0 }, _ => "Other" };
            let at = format!("{}\\{name}", HOME);
            let _ = std::fs::create_dir_all(&at);
            text_out(a[4], 260, &at); 0
        },
        "GetTempPathW" => |_, a| { let at = format!("{}\\Temp\\", HOME); let _ = std::fs::create_dir_all(&at); text_out(a[1], a[0] as u32 as u64, &at) },
        "GetUserNameW" | "GetComputerNameW" => |_, a| { let n = text_out(a[0], r32(a[1]) as u64, "player"); w32(a[1], n as u32 + 1); 1 },
        "GetSystemDirectoryW" => |_, a| text_out(a[0], a[1] as u32 as u64, "C:\\Windows\\System32"),
        "GetSystemWindowsDirectoryW" | "GetWindowsDirectoryW" => |_, a| text_out(a[0], a[1] as u32 as u64, "C:\\Windows"),
        "GetSystemInfo" | "GetNativeSystemInfo" => |_, a| { // the same computer for every start: two processors
            std::ptr::write_bytes(a[0] as *mut u8, 0, 0x30);
            w16(a[0], 9); w32(a[0] + 4, 0x1000); w64(a[0] + 8, 0x10000); w64(a[0] + 0x10, 0x7fff_fffe_ffff); w64(a[0] + 0x18, 3); w32(a[0] + 0x20, 2); w32(a[0] + 0x24, 8664); w32(a[0] + 0x28, 0x10000); w16(a[0] + 0x2c, 6); 0
        },
        "GetProcessAffinityMask" => |_, a| { w64(a[1], 3); w64(a[2], 3); 1 },
        "IsWow64Process" => |_, a| { w32(a[1], 0); 1 },
        "CoInitialize" | "CoInitializeEx" | "CoInitializeSecurity" | "CoUninitialize" => |_, _| 0,
        "CoCreateInstance" => |_, a| { if a[4] != 0 { w64(a[4], 0) } 0x8004_0154 }, // the class is not registered
        "WSAStartup" => |_, a| { std::ptr::write_bytes(a[1] as *mut u8, 0, 0x198); w32(a[1], 0x0202_0202); 0 },
        "WSACleanup" => |_, _| 0,
        "gethostbyname" | "FreeAddrInfoW" => |_, _| 0,
        // what a computer without a screen, sound, voice chat and network has to say
        "waveOutGetNumDevs" | "waveInGetNumDevs" => |_, _| 0,
        "GetAdaptersInfo" | "GetIfTable" => |_, _| 232, // no data
        "PdhOpenQuery" | "PdhAddCounterA" | "PdhCloseQuery" | "CallNtPowerInformation" => |_, _| 0xc000_00bb, // not supported
        "WinHttpOpen" | "WinHttpGetIEProxyConfigForCurrentUser" | "WinHttpGetDefaultProxyConfiguration" | "InternetOpenA"
            | "OpenClipboard" | "CreateProcessW" | "AllocConsole" | "SetWindowsHookExW" | "IsHungAppWindow" | "LoadKeyboardLayoutW" | "EnumDisplayMonitors" | "EnumThreadWindows"
            | "K32GetMappedFileNameW" | "K32EnumProcessModules" | "K32GetModuleInformation" | "Process32FirstW" | "Thread32First" | "WriteProcessMemory" | "GetFileTime" => |m, _| { m.error = 50; 0 },
        // random bytes: the same ones at every start
        "CryptAcquireContextW" | "CryptAcquireContextA" => |_, a| { w64(a[0], 0x125_0000); 1 },
        "CryptReleaseContext" => |_, _| 1,
        "CryptGenRandom" => |_, a| {
            for k in 0..a[1] as u32 as u64 { SEED ^= SEED << 13; SEED ^= SEED >> 7; SEED ^= SEED << 17; w8(a[2] + k, (SEED >> 32) as u8) }
            1
        },
        "CryptCreateHash" | "CryptImportKey" | "CryptEncrypt" | "CryptHashData" | "CryptGetHashParam" | "CryptDestroyHash" | "CryptDestroyKey" => |m, _| { m.error = 50; 0 },
        // no certificates, no connections
        "CertOpenStore" | "CertFindCertificateInStore" | "CertEnumCertificatesInStore" | "CertCreateCertificateContext" | "CertAddCRLContextToStore" | "CertCreateCertificateChainEngine"
            | "CertGetCertificateChain" | "CertGetIssuerCertificateFromStore" | "CertFindExtension" | "CertCloseStore" | "CryptQueryObject" | "CryptProtectData" | "CryptUnprotectData"
            | "InternetConnectA" | "HttpOpenRequestA" | "HttpSendRequestA" | "InternetSetOptionA" | "InternetCloseHandle" | "WinHttpCrackUrl" | "WinHttpGetProxyForUrl" | "WinHttpCloseHandle"
            | "GetLogicalDriveStringsW" | "QueryDosDeviceW" | "GetProcessHeaps" | "HeapWalk" | "Process32NextW" | "Thread32Next" | "K32GetModuleBaseNameW" | "K32GetProcessImageFileNameW"
            | "RegEnumKeyA" | "RegQueryInfoKeyW" | "GetClipboardData" | "IsClipboardFormatAvailable" | "CreatePipe" | "PeekNamedPipe" | "DebugActiveProcess" => |m, _| { m.error = 50; 0 },
        "InternetSetStatusCallback" | "CertFreeCertificateChain" | "CertFreeCertificateChainEngine" | "CertFreeCRLContext" => |_, _| 0,
        "CoTaskMemFree" => |_, _| 0,
        "IsBadReadPtr" | "IsBadStringPtrA" => |_, a| !state::readable(a[0]) as u64,
        "RtlAddFunctionTable" | "RtlDeleteFunctionTable" => |_, _| 1,
        "RtlPcToFileHeader" => |_, a| { let at = if a[0].wrapping_sub(BASE) < IMAGE_SIZE as u64 { BASE } else { 0 }; w64(a[1], at); at },
        "GlobalMemoryStatus" => |_, a| { std::ptr::write_bytes(a[0] as *mut u8, 0, 0x38); w32(a[0], 0x38); w32(a[0] + 4, 50); w64(a[0] + 8, 16 << 30); w64(a[0] + 0x10, 8 << 30); w64(a[0] + 0x18, 32 << 30); w64(a[0] + 0x20, 24 << 30); w64(a[0] + 0x28, 1 << 47); w64(a[0] + 0x30, 1 << 46); 0 },
        "GetSystemDirectoryA" => |_, a| { let t = b"C:\\Windows\\System32\0"; if (a[1] as usize) < t.len() { return t.len() as u64 } std::ptr::copy_nonoverlapping(t.as_ptr(), a[0] as *mut u8, t.len()); t.len() as u64 - 1 },
        "SetConsoleTitleW" | "SetConsoleTextAttribute" | "GetConsoleScreenBufferInfo" | "WriteConsoleW" | "ReadConsoleW" => |m, _| { m.error = 6; 0 },
        "PeekMessageW" => |_, _| { kernel::polled(); 0 }, // no message ever comes
        // the client's one window exists as a number: nothing is shown, no message comes, it is never in front
        "RegisterClassExW" => |_, _| 0xc001,
        "CreateWindowExW" => |m, _| { m.error = 0; WINDOW },
        "GetDesktopWindow" => |_, _| WINDOW + 0x10,
        "LoadCursorW" | "LoadCursorA" | "LoadImageW" | "CreateIconIndirect" => |_, _| WINDOW + 0x20,
        "GetDC" | "MonitorFromWindow" | "GetStockObject" => |_, _| WINDOW + 0x30,
        "InitCommonControlsEx" | "DestroyWindow" | "UnregisterClassW" | "SetWindowPos" | "MoveWindow" | "SetWindowTextW" | "ReleaseDC" | "EnableWindow" | "PostMessageW" | "DestroyCursor" | "DeleteObject" => |_, _| 1,
        "GetWindowLongW" | "GetWindowLongPtrW" => |_, a| KEPT_BY_WINDOWS.iter().find(|k| k.0 == a[0] && k.1 == a[1] as u32).map_or(0, |k| k.2),
        "SetWindowLongW" | "SetWindowLongPtrW" => |_, a| match KEPT_BY_WINDOWS.iter_mut().find(|k| k.0 == a[0] && k.1 == a[1] as u32) {
            Some(k) => std::mem::replace(&mut k.2, a[2]),
            None => { KEPT_BY_WINDOWS.push((a[0], a[1] as u32, a[2])); 0 }
        },
        // a dialog of the client's (it waits for something and shows how far it is): its function gets the messages it lives on, the first one
        // and its timers', until it ends the dialog itself
        "DialogBoxParamW" => |_, a| {
            let (window, function) = (WINDOW + 0x40, Target::Address(a[3]));
            ENDED = None;
            call(function, &[window, 0x110, 0, a[4]]);
            while ENDED.is_none() {
                let timer = TIMERS.iter().find(|t| t.0 == window).copied();
                kernel::sleep(timer.map_or(50, |t| t.2.max(1)));
                call(function, &[window, 0x113, timer.map_or(0, |t| t.1), 0]);
            }
            ENDED.take().unwrap()
        },
        "EndDialog" => |_, a| { ENDED = Some(a[1]); 1 },
        "SetTimer" => |_, a| { TIMERS.retain(|t| (t.0, t.1) != (a[0], a[1])); TIMERS.push((a[0], a[1], a[2] as u32)); a[1].max(1) },
        "WNetGetUniversalNameW" => |_, _| 2250, // the drive is this computer's own
        "KillTimer" => |_, a| { TIMERS.retain(|t| (t.0, t.1) != (a[0], a[1])); 1 },
        "ShowWindow" | "SetForegroundWindow" | "SetActiveWindow" | "SetFocus" | "SystemParametersInfoW" | "GetDlgItem" | "SetDlgItemTextW" | "SendDlgItemMessageW"
            | "GetWindowPlacement" | "GetWindowInfo" | "GetParent" | "GetWindow" | "IsWindowEnabled" | "ShowCursor" | "GetCursor" | "FlashWindowEx" | "SendMessageW" | "TranslateMessage" | "DispatchMessageW"
            | "GetMessageTime" | "UnhookWindowsHookEx" | "CallNextHookEx" | "SHAppBarMessage" | "NtdllDefWindowProc_W"
            | "ImmIsUIMessageW" | "ImmGetProperty" | "ImmAssociateContext" | "ImmGetCompositionStringW" | "ImmGetCandidateListW" | "ImmGetConversionStatus" | "ImmSetConversionStatus"
            | "ImmNotifyIME" | "ImmGetVirtualKey" | "ImmGetIMEFileNameW" => |_, _| 0,
        "SetPriorityClass" | "SetFileTime" | "LocalUnlock" | "GlobalUnWire" => |_, _| 1,
        "EnumSystemLocalesW" => |_, a| { // the system's list; the function that looks at it is the engine's
            LOCALES.clear();
            EnumSystemLocalesW(locale, a[1] as u32);
            let text = machine().crt.take(0x100, 16);
            for l in LOCALES.clone() {
                std::ptr::copy_nonoverlapping(l.as_ptr(), text as *mut u16, l.len());
                if call(Target::Address(a[0]), &[text]) as u32 == 0 { break }
            }
            1
        },
        "EnumSystemLocalesEx" => |_, a| {
            LOCALES.clear(); KINDS.clear();
            EnumSystemLocalesEx(named_locale, a[1] as u32, 0, 0);
            let text = machine().crt.take(0x200, 16);
            for (l, kind) in LOCALES.clone().into_iter().zip(KINDS.clone()) {
                std::ptr::copy_nonoverlapping(l.as_ptr(), text as *mut u16, l.len());
                if call(Target::Address(a[0]), &[text, kind as u64, a[2]]) as u32 == 0 { break }
            }
            1
        },
        // who may use a shared object: nobody else is here
        "ConvertStringSecurityDescriptorToSecurityDescriptorW" => |_, a| { let mut d = [0u8; 0x28]; d[0] = 1; w64(a[2], keep(&d)); if a[3] != 0 { w32(a[3], 0x28) } 1 },
        // the voice chat's library: none, the client goes on without (0x18a3270)
        "vx_get_sdk_version_info" | "vx_get_error_string" => |_, _| { static mut NONE: u64 = 0; if NONE == 0 { NONE = keep(&[0; 8]) } NONE },
        "vx_get_default_config3" | "vx_initialize3" | "vx_issue_request3" => |_, _| 1,
        "vx_is_initialized" | "vx_uninitialize" | "vx_get_message" => |_, _| 0,
        "InitializeSecurityDescriptor" => |_, a| { std::ptr::write_bytes(a[0] as *mut u8, 0, 0x28); w8(a[0], 1); 1 },
        "SetSecurityDescriptorDacl" | "InitializeAcl" => |_, _| 1,
        "SetEntriesInAclW" | "GetNamedSecurityInfoW" | "SetNamedSecurityInfoW" => |_, _| 5, // access denied
        "BuildExplicitAccessWithNameA" => |_, _| 0,
        // the client writes down who called it (for its error reports): the ports have no machine stack to walk, so the walk ends at once
        "RtlCaptureContext" => |_, a| { std::ptr::write_bytes(a[0] as *mut u8, 0, 0x4d0); w64(a[0] + 0x98, SP); 0 },
        "RtlLookupFunctionEntry" | "RtlVirtualUnwind" => |_, _| 0,
        "LocalLock" | "GlobalLock" => |_, a| a[0],
        "getaddrinfo" => |_, a| { if a[3] != 0 { w64(a[3], 0) } 11001 },
        "gethostname" => |_, a| { std::ptr::copy_nonoverlapping(b"player\0".as_ptr(), a[0] as *mut u8, 7); 0 },
        _ => return None,
    } })
}

// SPDX-License-Identifier: CPAL-1.0
// The contents of this file are subject to the Common Public Attribution License Version 1.0 (the
// "License"); you may not use this file except in compliance with the License. You may obtain a
// copy of the License at https://github.com/Onikri/TankField/blob/main/LICENSE. The License is
// based on the Mozilla Public License Version 1.1 but Sections 14 and 15 have been added to cover
// use of software over a computer network and provide for limited attribution for the Original
// Developer. In addition, Exhibit A has been modified to be consistent with Exhibit B.
// Software distributed under the License is distributed on an "AS IS" basis, WITHOUT WARRANTY OF
// ANY KIND, either express or implied. See the License for the specific language governing rights
// and limitations under the License.
// The Original Code is Tank Field (the original project code by Onikri).
// The Initial Developer of the Original Code is Onikri.
// All portions of the code written by Onikri are Copyright (c) 2026-2027 Onikri.
// All Rights Reserved.
