//! What the engine asks of the system, answered by name (STATE.tsv says which address had which name): memory, locks,
//! thread-local slots, clocks, the archives, texts. One thread; the clocks move by the frame, so every run is the same.
//! The names without an answer here stop the player with the name.
use super::{breaks, call as engine, disk::{self, File}, state, stop, text};
use crate::rt::*;
use std::collections::{HashMap, HashSet, VecDeque};

#[link(name = "kernel32")]
extern "system" {
    fn MultiByteToWideChar(page: u32, flags: u32, from: u64, n: i32, to: u64, room: i32) -> i32;
    fn WideCharToMultiByte(page: u32, flags: u32, from: u64, n: i32, to: u64, room: i32, missing: u64, used: u64) -> i32;
    fn FileTimeToSystemTime(time: *const u64, out: u64) -> i32;
    fn FileTimeToLocalFileTime(time: *const u64, out: *mut u64) -> i32;
    fn LoadLibraryW(name: *const u16) -> u64;
    fn GetProcAddress(module: u64, name: *const u8) -> usize;
    fn GetLastError() -> u32;
}

/// Maps by address: the system's own hashing guards against chosen keys, which costs more than the answers here do.
#[derive(Default, Clone, Copy)]
pub struct Spread(u64);
impl std::hash::Hasher for Spread {
    #[inline(always)] fn finish(&self) -> u64 { self.0 ^ (self.0 >> 32) }
    #[inline(always)] fn write(&mut self, bytes: &[u8]) { for b in bytes { self.write_u64(*b as u64) } }
    #[inline(always)] fn write_u32(&mut self, v: u32) { self.write_u64(v as u64) }
    #[inline(always)] fn write_u64(&mut self, v: u64) { self.0 = (self.0.rotate_left(23) ^ v).wrapping_mul(0x9E37_79B9_7F4A_7C15) }
}
pub type Map<K, V> = HashMap<K, V, std::hash::BuildHasherDefault<Spread>>;
pub fn sorted(m: &Map<u32, u64>) -> Vec<(u32, u64)> { let mut v: Vec<_> = m.iter().map(|(k, v)| (*k, *v)).collect(); v.sort(); v }

/// The size of every block by its address. Blocks of the arena itself have a word for each 16 bytes of it (address space the
/// system fills only where it is used), the ones of a saved match are in the map.
#[derive(Default)]
pub struct Sizes { from: u64, to: u64, words: u64, others: Map<u64, u64> }
impl Sizes {
    unsafe fn cover(&mut self, from: u64, to: u64) {
        self.words = state::room(((to - from) / 4) as usize, 0x2000, 1);
        if self.words == 0 { stop("no address space for the sizes of the engine's memory") }
        (self.from, self.to) = (from, to);
    }
    #[inline(always)] fn word(&self, at: u64) -> Option<u64> { (at >= self.from && at < self.to && at & 15 == 0).then(|| self.words + (at - self.from) / 4) }
    #[inline(always)] pub fn get(&self, at: &u64) -> Option<&u64> { self.others.get(at) }
    #[inline(always)] pub fn of(&self, at: u64) -> Option<u64> {
        match self.word(at) { Some(w) => match unsafe { r32(w) } { 0 => None, u32::MAX => self.get(&at).copied(), n => Some(n as u64 - 1) }, None => self.get(&at).copied() }
    }
    #[inline(always)] pub fn insert(&mut self, at: u64, size: u64) {
        match self.word(at) {
            Some(w) if size < u32::MAX as u64 - 1 => unsafe { w32(w, size as u32 + 1) },
            Some(w) => { unsafe { w32(w, u32::MAX) }; self.others.insert(at, size); }
            None => { self.others.insert(at, size); }
        }
    }
    #[inline(always)] pub fn remove(&mut self, at: u64) -> Option<u64> {
        let size = self.of(at)?;
        if let Some(w) = self.word(at) { unsafe { if r32(w) == u32::MAX { self.others.remove(&at); } w32(w, 0) } } else { self.others.remove(&at); }
        Some(size)
    }
}

/// Free blocks below 64 KB lie by their size.
const SMALL: u64 = 0x1000;
/// Blocks of memory. A freed one waits eight frames before it is handed out again: the engine still reads some shortly after.
#[derive(Default)]
pub struct Arena { at: u64, end: u64, committed: u64, pub sizes: Sizes, pub free: Map<(u64, u64), Vec<u64>>, small: Vec<Vec<u64>>, waiting: VecDeque<(u64, (u64, u64), u64)>, epoch: u64 }
impl Arena {
    pub unsafe fn room(&mut self, size: u64) {
        self.at = state::room(size as usize, 0x2000, 1);
        if self.at == 0 { stop("no address space for the engine's memory") }
        (self.end, self.committed) = (self.at + size, self.at);
        self.sizes.cover(self.at, self.end);
        self.small = vec![Vec::new(); SMALL as usize];
        for ((room, align), kept) in std::mem::take(&mut self.free) { // what a saved match had free
            if align == 16 && room >> 4 < SMALL { self.small[room as usize >> 4] = kept } else { self.free.insert((room, align), kept); }
        }
    }
    pub unsafe fn take(&mut self, size: u64, align: u64) -> u64 {
        let (size, align) = (size.max(1), align.max(16));
        let room = (size + 15) & !15;
        let kept = if align == 16 && room >> 4 < SMALL { self.small.get_mut(room as usize >> 4) } else { self.free.get_mut(&(room, align)) };
        if let Some(at) = kept.and_then(Vec::pop) {
            self.sizes.insert(at, size);
            std::ptr::write_bytes(at as *mut u8, 0, room as usize);
            return at;
        }
        let at = (self.at + align - 1) & !(align - 1);
        if at + room > self.end { stop(&format!("no room for {size} bytes")) }
        while at + room > self.committed {
            if state::there(self.committed, 64 << 20, 0x1000, 4) == 0 { stop("the system has no memory left") }
            if state::there(self.sizes.words + (self.committed - self.sizes.from) / 4, 16 << 20, 0x1000, 4) == 0 { stop("the system has no memory left") }
            self.committed += 64 << 20;
        }
        self.at = at + room;
        self.sizes.insert(at, size);
        at
    }
    pub fn give(&mut self, at: u64, align: u64) {
        if let Some(size) = self.sizes.remove(at) { self.waiting.push_back((self.epoch, ((size.max(1) + 15) & !15, align.max(16)), at)) }
    }
    /// Everything it is besides its memory (memo.rs), and the way back.
    pub fn told(&self) -> Vec<u64> {
        let mut w = vec![self.at, self.end, self.committed, self.epoch, self.sizes.from, self.sizes.to, self.sizes.words];
        let mut others: Vec<(u64, u64)> = self.sizes.others.iter().map(|(k, v)| (*k, *v)).collect();
        others.sort();
        w.push(others.len() as u64);
        for (k, v) in others { w.extend([k, v]) }
        let mut free: Vec<_> = self.free.iter().filter(|f| !f.1.is_empty()).collect();
        free.sort();
        w.push(free.len() as u64);
        for ((room, align), kept) in free { w.extend([*room, *align, kept.len() as u64]); w.extend(kept) }
        w.push(self.small.len() as u64);
        for kept in &self.small { w.push(kept.len() as u64); w.extend(kept) }
        w.push(self.waiting.len() as u64);
        for (epoch, (room, align), at) in &self.waiting { w.extend([*epoch, *room, *align, *at]) }
        w
    }
    pub fn becomes(&mut self, words: &[u64]) {
        let mut w = words.iter().copied();
        let mut n = || w.next().expect("an arena");
        (self.at, self.end, self.committed, self.epoch, self.sizes.from, self.sizes.to, self.sizes.words) = (n(), n(), n(), n(), n(), n(), n());
        self.sizes.others = (0..n()).map(|_| (n(), n())).collect();
        self.free = (0..n()).map(|_| ((n(), n()), (0..n()).map(|_| n()).collect())).collect();
        self.small = (0..n()).map(|_| (0..n()).map(|_| n()).collect()).collect();
        self.waiting = (0..n()).map(|_| (n(), (n(), n()), n())).collect();
    }
    fn next(&mut self) {
        self.epoch += 1;
        while self.waiting.front().map_or(false, |w| w.0 + 8 <= self.epoch) { let (_, key, at) = self.waiting.pop_front().unwrap(); if key.1 == 16 && key.0 >> 4 < SMALL && !self.small.is_empty() { self.small[key.0 as usize >> 4].push(at) } else { self.free.entry(key).or_default().push(at) } }
    }
}

#[derive(Default)]
pub struct Machine {
    pub blocks: Vec<u64>, pub slots: Map<u32, u64>, pub fiber_slots: Map<u32, u64>, pub thread: u32, pub other_threads: Vec<u32>,
    pub tick: u32, pub filetime: u64, pub names: Map<u64, String>, pub closed_files: Vec<(u64, u64, String)>, pub overlay: String,
    pub loader_event: u64, pub loaded: HashSet<u64>, pub allocator_words: Vec<u64>, pub heap: Arena, pub crt: Arena,
    pub(super) answers: Map<u64, (Answer, usize)>, asked: Vec<(String, u64)>, pub error: u32, pub files: Map<u64, File>, pub opened: u64,
    pub patches: HashMap<u32, Vec<(u64, u64, u64)>>, pub patch_file: Option<std::fs::File>, old_size: u64, noted: HashSet<String>,
    pub target: u64, pub real: Map<u64, usize>, pub breaks: HashMap<u64, super::breaks::Text>,
}
impl Machine {
    /// The function's name without its library's.
    pub fn short(&self, at: u64) -> &str { self.names.get(&at).map_or("?", |n| n.split_once('!').map_or(n, |x| x.1)) }
}
static mut MACHINE: Option<Machine> = None;
pub fn machine() -> &'static mut Machine { unsafe { MACHINE.get_or_insert_with(Default::default) } }
type Answer = unsafe fn(&mut Machine, &[u64; 16]) -> u64;

/// The addresses of the player's own allocator (nothing lies there; the engine only calls them).
pub const OWN: u64 = 0x7ffe_f000_0000;
/// The address the engine's loading calls to report its progress.
const PROGRESS: u64 = OWN + 0x1000;
pub unsafe fn progress() -> u64 { machine().names.insert(PROGRESS, "own!progress".into()); PROGRESS }

fn answer(name: &str) -> Option<Answer> {
    #[allow(unused_unsafe)]
    Some(unsafe { match name {
        "own!allocate" => |m, a| m.heap.take(a[1], a[2]),
        "own!progress" => |_, a| super::open::progress(a[0] as u32),
        "own!reallocate" => |_, _| 0, // not in place: the caller takes, copies and frees
        "own!free" => |m, a| { m.heap.give(a[1], a[2]); 0 },
        "own!size" => |m, a| match m.heap.sizes.of(a[1]) { Some(s) => s, None => unsafe { engine(Target::Address(m.old_size), &[a[0], a[1], a[2]]) } },
        "RtlAllocateHeap" | "HeapAlloc" => |m, a| m.crt.take(a[2], 16),
        "RtlFreeHeap" | "HeapFree" => |m, a| { m.crt.give(a[2], 16); 1 },
        "RtlReAllocateHeap" | "HeapReAlloc" => |m, a| {
            if a[1] & 0x10 != 0 { return 0 }
            let to = m.crt.take(a[3], 16);
            let n = m.crt.sizes.of(a[2]).map_or(a[3], |s| s.min(a[3]));
            std::ptr::copy(a[2] as *const u8, to as *mut u8, n as usize);
            to
        },
        "RtlSizeHeap" | "HeapSize" => |m, a| m.crt.sizes.of(a[2]).unwrap_or(0x10),
        "GetLastError" | "RtlGetLastWin32Error" => |m, _| m.error as u64,
        "SetLastError" | "RtlSetLastWin32Error" => |m, a| { m.error = a[0] as u32; 0 },
        "TlsGetValue" => |m, a| { m.error = 0; m.slots.get(&(a[0] as u32)).copied().unwrap_or(0) },
        "TlsSetValue" => |m, a| { m.slots.insert(a[0] as u32, a[1]); 1 },
        "FlsGetValue" => |m, a| { m.error = 0; m.fiber_slots.get(&(a[0] as u32)).copied().unwrap_or(0) },
        "FlsSetValue" => |m, a| { m.fiber_slots.insert(a[0] as u32, a[1]); 1 },
        "GetCurrentThreadId" => |m, _| m.thread as u64,
        "RtlEnterCriticalSection" | "EnterCriticalSection" => |m, a| { // LockCount +8, RecursionCount +0xc, OwningThread +0x10
            let again = if r64(a[0] + 0x10) == m.thread as u64 { r32(a[0] + 0xc) } else { 0 };
            w32(a[0] + 8, -2i32 as u32); w32(a[0] + 0xc, again + 1); w64(a[0] + 0x10, m.thread as u64); 0
        },
        "RtlTryEnterCriticalSection" | "TryEnterCriticalSection" => |m, a| {
            let owner = r64(a[0] + 0x10);
            if owner != 0 && owner != m.thread as u64 { return 0 }
            w32(a[0] + 8, -2i32 as u32); w32(a[0] + 0xc, if owner == 0 { 1 } else { r32(a[0] + 0xc) + 1 }); w64(a[0] + 0x10, m.thread as u64); 1
        },
        "RtlLeaveCriticalSection" | "LeaveCriticalSection" => |_, a| {
            let left = r32(a[0] + 0xc).wrapping_sub(1);
            w32(a[0] + 0xc, left);
            if left == 0 { w64(a[0] + 0x10, 0); w32(a[0] + 8, -1i32 as u32) } 0
        },
        "RtlInitializeCriticalSection" | "InitializeCriticalSection" => |_, a| { std::ptr::write_bytes(a[0] as *mut u8, 0, 0x28); w64(a[0], u64::MAX); w32(a[0] + 8, u32::MAX); 0 },
        "RtlDeleteCriticalSection" | "DeleteCriticalSection" => |_, a| { std::ptr::write_bytes(a[0] as *mut u8, 0, 0x28); 0 },
        "RtlWakeConditionVariable" | "WakeConditionVariable" | "RtlWakeAllConditionVariable" | "WakeAllConditionVariable" => |_, _| 0,
        "SetEvent" | "ResetEvent" | "ReleaseMutex" => |_, _| 1,
        "ReleaseSemaphore" => |_, a| { if a[2] != 0 { w32(a[2], 0) } 1 },
        "RtlAcquireSRWLockExclusive" | "AcquireSRWLockExclusive" | "RtlReleaseSRWLockExclusive" | "ReleaseSRWLockExclusive"
        | "RtlAcquireSRWLockShared" | "AcquireSRWLockShared" | "RtlReleaseSRWLockShared" | "ReleaseSRWLockShared" => |_, _| 0, // one thread
        "Sleep" | "SleepEx" => |_, a| { super::open::nap(a[0] as u32); 0 },
        "WaitForSingleObject" | "WaitForSingleObjectEx" => |m, a| { // no other thread exists: what is waited for has happened
            if a[0] == m.loader_event { load_queued(m) }
            if a[1] as u32 == u32::MAX || a[0] == m.loader_event { 0 } else { 0x102 }
        },
        "GetTickCount" => |m, _| m.tick as u64,
        "GetTickCount64" => |m, _| m.tick as u64,
        "GetSystemTimePreciseAsFileTime" | "GetSystemTimeAsFileTime" => |m, a| { w64(a[0], m.filetime); 0 },
        "QueryPerformanceFrequency" | "RtlQueryPerformanceFrequency" => |_, a| { w64(a[0], 10_000_000); 1 },
        "QueryPerformanceCounter" | "RtlQueryPerformanceCounter" => |m, a| { w64(a[0], m.filetime & 0xff_ffff_ffff); 1 },
        "SetFilePointerEx" => |m, a| {
            let Some(f) = m.files.get_mut(&a[0]) else { m.error = 6; return 0 };
            f.at = match a[3] as u32 { 0 => a[1], 1 => f.at.wrapping_add(a[1]), _ => f.size.wrapping_add(a[1]) };
            if a[2] != 0 { w64(a[2], f.at) } 1
        },
        "GetFileSizeEx" => |m, a| match m.files.get(&a[0]) { Some(f) => { w64(a[1], f.size); 1 } None => { m.error = 6; 0 } },
        "GetFileSize" => |m, a| match m.files.get(&a[0]) { Some(f) => { if a[1] != 0 { w32(a[1], (f.size >> 32) as u32) } m.error = 0; f.size & 0xffff_ffff } None => { m.error = 6; 0xffff_ffff } },
        "SetFilePointer" => |m, a| { // handle, distance, its upper half (in and out), from where
            let Some(f) = m.files.get_mut(&a[0]) else { m.error = 6; return 0xffff_ffff };
            let by = if a[2] != 0 { (r32(a[2]) as u64) << 32 | a[1] & 0xffff_ffff } else { a[1] as i32 as i64 as u64 };
            f.at = match a[3] as u32 { 0 => by, 1 => f.at.wrapping_add(by), _ => f.size.wrapping_add(by) };
            if a[2] != 0 { w32(a[2], (f.at >> 32) as u32) }
            m.error = 0;
            f.at & 0xffff_ffff
        },
        "ReadFile" => disk::read,
        "WriteFile" => disk::write,
        "SetEndOfFile" => disk::cut,
        "FlushFileBuffers" => |_, _| 1,
        "GetFileInformationByHandle" => disk::about,
        "CreateFileW" => disk::open,
        "CloseHandle" => |m, a| { if a[0] >= 0x4000_0000 { m.files.remove(&a[0]); } 1 },
        // the sockets of the recorded process do not exist here, and nothing is ever sent: "not a socket", as the system answers in the verified host
        "send" | "recv" | "sendto" | "recvfrom" | "closesocket" | "shutdown" | "ioctlsocket" | "setsockopt" | "getsockopt" | "WSASend" | "WSARecv" | "WSAIoctl" | "WSAEventSelect"
            | "getpeername" | "getsockname" => |m, _| { m.error = 10038; u32::MAX as u64 },
        "WSAGetLastError" => |m, _| m.error as u64,
        "WSASetLastError" => |m, a| { m.error = a[0] as u32; 0 },
        "GetSystemTime" => |m, a| { FileTimeToSystemTime(&m.filetime, a[0]); 0 },
        "GetLocalTime" => |m, a| { let mut local = 0u64; FileTimeToLocalFileTime(&m.filetime, &mut local); FileTimeToSystemTime(&local, a[0]); 0 },
        "MoveFileW" | "MoveFileExW" | "CopyFileW" | "CopyFileExW" => disk::by_paths,
        "ReplaceFileW" => |m, _| { m.error = 5; 0 },
        // no window and no mouse here: the engine's own way for "it did not work"
        "GetCursorInfo" | "GetCursorPos" | "GetForegroundWindow" | "GetActiveWindow" | "GetFocus" | "GetCapture" | "IsIconic" | "IsWindowVisible" | "GetClientRect" | "GetWindowRect" | "ScreenToClient" | "ClientToScreen" | "SetCursor" | "SetCursorPos" | "ClipCursor" | "ReleaseCapture" | "SetCapture" => |m, _| { m.error = 1400; 0 },
        // a texture out of a picture file: the null device's own CreateTexture2D, the picture is not looked at
        "D3DX11CreateTextureFromMemory" => |_, a| {
            let r = call(r64(r64(a[0]) + 0x28), &[a[0], 0, 0, a[5], 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
            if a[6] != 0 { w32(a[6], r as u32) }
            r
        },
        "VirtualProtect" => |_, a| { if a[3] != 0 { w32(a[3], 4) } 1 }, // the engine's data can be read and written throughout
        "GetFileType" => |m, a| if m.files.contains_key(&a[0]) { 1 } else { m.error = 6; 0 },
        "D3DCompile" => compile,
        "D3DReflect" => reflect,
        "FindResourceExW" => |m, a| { let r = if a[0] == 0 || a[0] == BASE { resource([a[1], a[2], a[3] as u16 as u64]) } else { 0 }; m.error = if r == 0 { 1813 } else { 0 }; r },
        "LoadResource" => |_, a| if a[1] == 0 { 0 } else { BASE + r32(a[1]) as u64 },
        "SizeofResource" => |_, a| if a[1] == 0 { 0 } else { r32(a[1] + 4) as u64 },
        "LockResource" => |_, a| a[0],
        "MultiByteToWideChar" => |m, a| { let r = MultiByteToWideChar(a[0] as u32, a[1] as u32, a[2], a[3] as i32, a[4], a[5] as i32); m.error = GetLastError(); r as u64 },
        "WideCharToMultiByte" => |m, a| { let r = WideCharToMultiByte(a[0] as u32, a[1] as u32, a[2], a[3] as i32, a[4], a[5] as i32, a[6], a[7]); m.error = GetLastError(); r as u64 },
        "??0UnicodeString@icu_52@@QEAA@PEB_W@Z" => |_, a| text::new_string(a[0], a[1]),
        "??1UnicodeString@icu_52@@UEAA@XZ" | "??1Locale@icu_52@@UEAA@XZ" => |_, _| 0,
        "??4UnicodeString@icu_52@@QEAAAEAV01@AEBV01@@Z" | "?copyFrom@UnicodeString@icu_52@@AEAAAEAV12@AEBV12@C@Z" => |_, a| text::copy_string(a[0], a[1]),
        "?getTerminatedBuffer@UnicodeString@icu_52@@QEAAPEB_WXZ" => |_, a| text::buffer(a[0]),
        "?toLower@UnicodeString@icu_52@@QEAAAEAV12@AEBVLocale@2@@Z" => |_, a| text::case(a[0], a[1], false),
        "?toUpper@UnicodeString@icu_52@@QEAAAEAV12@AEBVLocale@2@@Z" => |_, a| text::case(a[0], a[1], true),
        "?setText@RuleBasedBreakIterator@icu_52@@UEAAXAEBVUnicodeString@2@@Z" => |m, a| breaks::set_text(m, a[0], text::chars(a[1])),
        "?first@RuleBasedBreakIterator@icu_52@@UEAAHXZ" => breaks::first,
        "?last@RuleBasedBreakIterator@icu_52@@UEAAHXZ" => breaks::last,
        "?next@RuleBasedBreakIterator@icu_52@@UEAAHXZ" => breaks::next,
        "?previous@RuleBasedBreakIterator@icu_52@@UEAAHXZ" => breaks::previous,
        "?following@RuleBasedBreakIterator@icu_52@@UEAAHH@Z" => breaks::following,
        "?preceding@RuleBasedBreakIterator@icu_52@@UEAAHH@Z" => breaks::preceding,
        "?current@RuleBasedBreakIterator@icu_52@@UEBAHXZ" => breaks::current,
        "??0Locale@icu_52@@QEAA@XZ" => |_, a| text::new_locale(a[0], 0, 0),
        "??0Locale@icu_52@@QEAA@PEBD000@Z" => |_, a| text::new_locale(a[0], a[1], a[2]),
        "??4Locale@icu_52@@QEAAAEAV01@AEBV01@@Z" => |_, a| text::copy_locale(a[0], a[1]),
        "?getDefault@Locale@icu_52@@SAAEBV12@XZ" => |m, _| { static mut IT: u64 = 0; if IT == 0 { IT = m.crt.take(0x200, 16); text::new_locale(IT, 0, 0); } IT },
        "?format@NumberFormat@icu_52@@QEBAAEAVUnicodeString@2@NAEAV32@@Z" => |_, a| text::format(a[0], f64::from_bits(XMM[1] as u64), a[2]),
        "?format@NumberFormat@icu_52@@QEBAAEAVUnicodeString@2@HAEAV32@@Z" => |_, a| text::format(a[0], a[1] as i32 as f64, a[2]),
        "?setMaximumFractionDigits@DecimalFormat@icu_52@@UEAAXH@Z" => |_, a| text::most_behind(a[0], a[1] as i32),
        "?setMinimumFractionDigits@DecimalFormat@icu_52@@UEAAXH@Z" => |_, a| text::fewest_behind(a[0], a[1] as i32),
        "?setGroupingUsed@NumberFormat@icu_52@@UEAAXC@Z" => |_, a| text::groups(a[0], a[1] as u8 != 0),
        _ => return None,
    } })
}

/// A resource of the engine's own exe (its image is part of the memory): the entry for this type, name and language, or 0.
unsafe fn resource(wanted: [u64; 3]) -> u64 {
    let pe = BASE + r32(BASE + 0x3c) as u64;
    let root = BASE + r32(pe + 24 + 112 + 16) as u64;
    let mut at = root;
    for (level, w) in wanted.into_iter().enumerate() {
        let (named, numbered) = (r16(at + 12) as u64, r16(at + 14) as u64);
        let same = |name: u32| -> bool {
            if name >> 31 == 0 { return w >> 16 == 0 && name as u64 == w }
            if w >> 16 == 0 { return false }
            let text = root + (name & 0x7fff_ffff) as u64;
            let n = r16(text) as u64;
            r16(w + 2 * n) == 0 && (0..n).all(|k| (r16(w + 2 * k) as u8 as char).eq_ignore_ascii_case(&(r16(text + 2 + 2 * k) as u8 as char)))
        };
        let Some(k) = (0..named + numbered).find(|k| same(r32(at + 16 + 8 * k))) else { return 0 };
        let to = r32(at + 20 + 8 * k);
        if (to >> 31 != 0) != (level < 2) { return 0 }
        at = root + (to & 0x7fff_ffff) as u64;
    }
    at
}
/// Functions that only look something up (texts, keys, languages, a picture's header): the system's own answer.
/// Among them what the loading writes into its report: the memory and times of this process (the verified host gives the real ones too).
const LOOKUPS: [&str; 132] = ["InternetCrackUrlA", "PathIsUNCW", "SysAllocString", "AdjustWindowRectEx", "wsprintfW", "CLSIDFromString", "CryptStringToBinaryA", "CryptStringToBinaryW", "IsValidLocaleName", "GetDateFormatEx", "GetTimeFormatEx", "AreFileApisANSI", "VariantInit", "VariantClear", "VariantCopy", "SysStringLen", "SysFreeString", "CharLowerA", "CharLowerBuffA", "CopyRect", "UnionRect",
    "FormatMessageA", "FormatMessageW", "LocalFileTimeToFileTime", "GetDiskFreeSpaceW", "GetDiskFreeSpaceExA",
    "RtlInterlockedPushEntrySList", "RtlInterlockedPopEntrySList", "RtlInterlockedFlushSList", "RtlInitializeSListHead", "RtlFirstEntrySList", "RtlQueryDepthSList", "GetCurrentProcess", "GetCurrentProcessId", "K32GetProcessMemoryInfo", "GetProcessMemoryInfo", "K32GetPerformanceInfo", "GetProcessTimes", "GetProcessAffinityMask", "GetCurrentProcessorNumber", "GetThreadPriority", "GetCurrentThread", "htons", "htonl", "ntohs", "ntohl", "inet_addr", "inet_ntoa", "MapVirtualKeyExW", "MapVirtualKeyW", "GetKeyNameTextW", "GetKeyboardLayout", "VkKeyScanExW", "VkKeyScanW", "ToUnicodeEx", "GetKeyState", "GetAsyncKeyState",
    "GetSystemMetrics", "LCMapStringW", "LCMapStringEx", "CompareStringW", "CompareStringEx", "GetLocaleInfoW", "GetLocaleInfoEx", "GetStringTypeW", "GetACP", "GetOEMCP", "GetCPInfo", "IsValidCodePage",
    "GetUserDefaultLCID", "FileTimeToSystemTime", "SystemTimeToFileTime", "GetUserDefaultUILanguage", "GetSystemDefaultUILanguage", "GetUserDefaultLangID", "GetSystemDefaultLangID",
    "GetUserDefaultLocaleName", "GetSystemDefaultLCID", "GetThreadLocale", "GetTimeZoneInformation", "LCIDToLocaleName", "LocaleNameToLCID", "GetDateFormatW", "GetTimeFormatW",
    "FindNextFileW", "FindClose", "GetFullPathNameW", "GetLongPathNameW", "GetDiskFreeSpaceExW", "GetVolumeInformationW", "GetDriveTypeW", "D3DX11GetImageInfoFromMemory", "GetSystemInfo", "GetNativeSystemInfo", "FileTimeToLocalFileTime", "SystemTimeToTzSpecificLocalTime", "TzSpecificLocalTimeToSystemTime", "CompareFileTime", "GetEnvironmentVariableW", "GetTempPathW", "GetSystemDirectoryW", "GetWindowsDirectoryW", "GetComputerNameW", "IsValidLocale", "GetUserDefaultGeoName", "IsDBCSLeadByteEx", "GlobalMemoryStatusEx", "VerSetConditionMask", "lstrlenW", "lstrlenA", "GetVersion", "GetVersionExW", "VerifyVersionInfoW", "GetLogicalProcessorInformation", "IsProcessorFeaturePresent", "GetCurrentDirectoryW", "GetDoubleClickTime", "GetCaretBlinkTime", "GetSysColor", "EnumDisplayDevicesW", "EnumDisplaySettingsW", "MonitorFromPoint", "GetMonitorInfoW", "GetLogicalDrives", "GetSystemPowerStatus", "GetKeyboardLayoutList", "GetKeyboardType", "IsCharAlphaNumericW", "CharUpperW", "CharLowerW", "CharUpperBuffW", "CharLowerBuffW"];
unsafe fn of_the_system(library: &str, name: &str) -> usize {
    let at = GetProcAddress(LoadLibraryW(state::wide(library).as_ptr()), format!("{name}\0").as_ptr());
    if at == 0 { stop(&format!("this system has no {library}!{name}")) }
    at
}
/// An object of a system library was handed to the engine: its methods are the system's own.
unsafe fn hand_out(m: &mut Machine, object: u64, what: &str, methods: u64) {
    if object == 0 { return }
    for k in 0..methods {
        let at = r64(r64(object) + 8 * k);
        if m.answers.contains_key(&at) { continue }
        m.real.insert(at, at as usize);
        m.asked.push((format!("{what} method {k}"), 0));
        m.answers.insert(at, (lookup, m.asked.len() - 1));
    }
}
/// The reader of a shader's includes is an object of the engine: the compiler gets one of ours that asks it.
#[repr(C)] struct Include { methods: *const [usize; 2], of_the_engine: u64 }
unsafe extern "system" fn include_open(this: *const Include, kind: u32, name: u64, parent: u64, data: u64, size: u64) -> u32 {
    let o = (*this).of_the_engine;
    engine(Target::Address(r64(r64(o))), &[o, kind as u64, name, parent, data, size]) as u32
}
unsafe extern "system" fn include_close(this: *const Include, data: u64) -> u32 {
    let o = (*this).of_the_engine;
    engine(Target::Address(r64(r64(o) + 8)), &[o, data]) as u32
}
unsafe fn compile(m: &mut Machine, a: &[u64; 16]) -> u64 {
    let f: extern "system" fn(u64, u64, u64, u64, u64, u64, u64, u64, u64, u64, u64) -> u32 = std::mem::transmute(of_the_system("d3dcompiler_47.dll", "D3DCompile"));
    let methods = [include_open as usize, include_close as usize];
    let ours = Include { methods: &methods, of_the_engine: a[4] };
    let r = f(a[0], a[1], a[2], a[3], if a[4] > 1 { &ours as *const Include as u64 } else { a[4] }, a[5], a[6], a[7], a[8], a[9], a[10]);
    for out in [a[9], a[10]] { if out != 0 { hand_out(m, r64(out), "ID3DBlob", 5) } }
    r as u64
}
unsafe fn reflect(m: &mut Machine, a: &[u64; 16]) -> u64 {
    let f: extern "system" fn(u64, u64, u64, u64) -> u32 = std::mem::transmute(of_the_system("d3dcompiler_47.dll", "D3DReflect"));
    let r = f(a[0], a[1], a[2], a[3]);
    if r == 0 { hand_out(m, r64(a[3]), "ID3D11ShaderReflection", 22) }
    r as u64
}
unsafe fn lookup(m: &mut Machine, a: &[u64; 16]) -> u64 {
    for at in &a[..9] { state::writable(*at, 0x1000); } // it may write its answer there
    let f: extern "system" fn(u64, u64, u64, u64, u64, u64, u64, u64, u64) -> u64 = std::mem::transmute(m.real[&m.target]);
    let r = f(a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7], a[8]);
    m.error = GetLastError();
    r
}
/// The allocator object in the engine's memory gets the player's functions.
pub unsafe fn install() {
    let m = machine();
    let table = m.crt.take(16 * 8, 16);
    for (k, name) in ["unknown", "allocate", "reallocate", "unknown", "free", "size"].iter().enumerate() {
        w64(table + 8 * k as u64, OWN + 16 * k as u64);
        m.names.insert(OWN + 16 * k as u64, format!("own!{name}"));
    }
    let object = m.crt.take(64 * 8, 16);
    for (k, w) in m.allocator_words.iter().enumerate().take(64) { w64(object + 8 * k as u64, *w) }
    w64(object, table);
    let words = std::mem::take(&mut m.allocator_words);
    m.old_size = words.first().map_or(0, |t| r64(t + 0x28));
    w64(img(0x3008198), object);
    for (handle, at, path) in std::mem::take(&mut m.closed_files) {
        let name = path.rsplit(['\\', '/']).next().unwrap_or("");
        let archive = name.strip_prefix("data.").and_then(|n| n.parse().ok());
        m.files.insert(handle, File { real: None, archive, at, size: 0, path, ours: false, goes: None, over: None, view: None, looked: false });
    }
    if r32(img(0x3a274a0)) == 0 { queued(m); } // nothing waits: what stands in the queue has been run
    if m.overlay != "-" { // entries of the archives the game's later patch wrote over: (archive, offset, size, place in overlay.bin)
        let rows = std::fs::read_to_string(format!("{}/overlay.jsonl", m.overlay)).expect("overlay.jsonl");
        for row in rows.lines() {
            let n: Vec<u64> = row.trim_matches(['[', ']', ' ', '\r']).split(',').map(|x| x.trim().parse().expect("overlay.jsonl")).collect();
            m.patches.entry(n[0] as u32).or_default().push((n[1], n[2], n[3]));
        }
        for v in m.patches.values_mut() { v.sort() }
        m.patch_file = Some(std::fs::File::open(format!("{}/overlay.bin", m.overlay)).expect("overlay.bin"));
    }
}

/// The loader's jobs, the oldest first, as its thread would run them (snapshot_host.py, drain_loader_queue): the queue's
/// newest entry at 0x30813f0, each entry points to the one before it.
unsafe fn queued(m: &mut Machine) -> Vec<u64> {
    let (mut jobs, mut at, mut seen) = (Vec::new(), r64(img(0x30813f0)), 0);
    while at != 0 && at & 3 == 0 && seen < 1024 {
        let job = at.wrapping_sub(r64(at + 0x10));
        if r64(job + 0x28) == img(0x1381f50) { if !m.loaded.insert(job) { break } jobs.push(job) }
        at = r64(at);
        seen += 1;
    }
    jobs
}
unsafe fn load_queued(m: &mut Machine) {
    for job in queued(m).into_iter().rev() {
        let task = r64(job + 0x30);
        let id = (r8(task + 8) as i8 as i32 as u32) << 24 | (r8(task + 9) as u32) << 16 | r16(task + 10) as u32;
        w32(img(0x3a274a4), id);
        let how = r8(job + 0x48) != 0;
        engine(Target::Address(r64(r64(task) + if how { 0x10 } else { 8 })), &[task]);
        let info = r64(task + 0x10);
        if how && info != 0 { engine(Target::Rva(0x1380360), &[0xd, r8(info + 0x12) as u64]); }
        w32(img(0x3a274a0), r32(img(0x3a274a0)).wrapping_sub(1));
    }
}

/// What the arenas have not handed out yet, and the words for the sizes there.
pub fn unused() -> Vec<(u64, u64)> {
    let m = machine();
    [&m.heap, &m.crt].iter().flat_map(|a| [((a.at + 0xfff) & !0xfff, a.end), ((a.sizes.words + (a.at - a.sizes.from) / 4 + 0xfff) & !0xfff, a.sizes.words + (a.end - a.sizes.from) / 4)]).collect()
}
/// What a step of the start may change of the machine (memo.rs), and the way back.
pub fn kept() -> Vec<u64> {
    let m = machine();
    let mut w = vec![m.tick as u64, m.filetime, m.error as u64, m.opened];
    for of in [&m.slots, &m.fiber_slots] { let all = sorted(of); w.push(all.len() as u64); for (k, v) in all { w.extend([k as u64, v]) } }
    w
}
pub fn becomes(words: &[u64]) {
    let (m, mut w) = (machine(), words.iter().copied());
    let mut n = || w.next().expect("a machine");
    (m.tick, m.filetime, m.error, m.opened) = (n() as u32, n(), n() as u32, n());
    m.slots = (0..n()).map(|_| (n() as u32, n())).collect();
    m.fiber_slots = (0..n()).map(|_| (n() as u32, n())).collect();
}
/// What the machine is besides its memory, in pieces that can be compared (memo.rs).
pub unsafe fn told() -> Vec<(&'static str, String)> {
    let m = machine();
    let mut names: Vec<_> = m.names.iter().filter(|n| *n.0 >> 40 == 0x6f).collect();
    names.sort();
    let mut files: Vec<_> = m.files.iter().filter(|f| !f.1.ours).map(|(h, f)| (*h, format!("{h:x} {:?} {} {} {} {:?} {:?}\n", f.archive, f.at, f.size, f.path, f.goes, f.over))).collect();
    files.sort();
    // the client's own notes: how long they are depends on the time of day in them
    let mut own: Vec<_> = m.files.iter().filter(|f| f.1.ours).map(|(h, f)| (*h, if f.at == f.size { u64::MAX } else { f.at }, &f.path)).collect();
    own.sort();
    let mut breaks: Vec<_> = m.breaks.keys().collect();
    breaks.sort();
    vec![("thread", format!("{:x} {:x?} {:x?} {:x?} {:x?} {}", m.thread, m.blocks.iter().filter(|b| **b != 0).collect::<Vec<_>>(), m.other_threads, sorted(&m.slots), sorted(&m.fiber_slots), m.error)), ("clock", format!("{} {:x}", m.tick, m.filetime)),
        ("opened", m.opened.to_string()), ("loader", format!("{:x} {}", m.loader_event, m.loaded.len())), ("names", format!("{names:x?}")), ("files", files.into_iter().map(|f| f.1).collect()), ("breaks", format!("{breaks:x?}")), ("own files", format!("{own:x?}"))]
}
pub fn next_frame() { let m = machine(); m.heap.next(); m.crt.next(); advance(62) }
/// The clocks move on by so many milliseconds.
pub fn advance(ms: u32) { let m = machine(); m.tick = m.tick.wrapping_add(ms); m.filetime += ms as u64 * 10_000 }

/// Small functions the former host put in the place of the graphics device's: they answer with a fixed number, some hand
/// out an object that does nothing.
unsafe fn device(a: u64, args: &[u64; 16]) -> Option<u64> {
    let code: [u8; 24] = rd(a);
    if code[..3] == [0x31, 0xc0, 0xc3] { return Some(0) }
    if code[0] == 0xb8 && code[5] == 0xc3 { return Some(u32::from_le_bytes(code[1..5].try_into().unwrap()) as u64) }
    if code[..2] != [0x48, 0xb8] { return None }
    let object = u64::from_le_bytes(code[2..10].try_into().unwrap());
    let to = match code[10..13] { [0x48, 0x85, 0xd2] => args[1], [0x4d, 0x85, 0xc0] => args[2], [0x4d, 0x85, 0xc9] => args[3], [0x4c, 0x8b, 0x54] => args[(code[14] as usize - 8) / 8], _ => return None };
    if to != 0 { w64(to, object) }
    Some(0)
}
unsafe fn mapped(a: u64) -> bool {
    let mut info = [0u64; 6];
    state::VirtualQuery(a, info.as_mut_ptr(), 48) != 0 && info[4] as u32 == 0x1000 && info[4] >> 32 & 0x101 == 0
}
/// The answers asked last, each in the one place its address gives: a picture of a fight asks some ten thousand times, and the map lies all over.
const LAST: usize = 1 << 10;
static mut LAST_ASKED: [(u64, Option<Answer>, usize); LAST] = [(0, None, 0); LAST];
/// An answer was taken back.
pub(super) unsafe fn forget_last() { LAST_ASKED = [(0, None, 0); LAST] }
pub unsafe fn call(a: u64, args: &[u64; 16]) -> u64 {
    super::kernel::breath();
    let m = machine();
    let last = &mut *std::ptr::addr_of_mut!(LAST_ASKED[a.wrapping_mul(0x9E37_79B9_7F4A_7C15) as usize >> 54]);
    if last.0 == a { if let Some(f) = last.1 {
        m.asked[last.2].1 += 1;
        m.target = a;
        return f(m, args)
    } }
    let (f, n) = match m.answers.get(&a) {
        Some(x) => { *last = (a, Some(x.0), x.1); *x }
        None => {
            if a < 0x10000 { note(m, &format!("a call through a null pointer in {}", (0..super::DEPTH.min(4096)).rev().take(8).map(|k| format!("{:x}", super::CHAIN[k])).collect::<Vec<_>>().join(" < "))); return 0 } // as the former host answered it
            let known = m.names.get(&a).cloned();
            let name = known.as_deref().unwrap_or("?");
            let short = name.split_once('!').map_or(name, |x| x.1);
            if let Some(f) = super::screen::answer(short).or_else(|| super::sound::answer(short)) { m.asked.push((name.to_string(), 0)); m.answers.insert(a, (f, m.asked.len() - 1)); return call(a, args) }
            if super::boot::is_open(a) { m.asked.push((name.to_string(), 0)); m.answers.insert(a, (super::boot::as_it_is, m.asked.len() - 1)); return call(a, args) }
            let started = if super::kernel::ON { super::kernel::answer(short).or_else(|| super::net::answer(short)).or_else(|| super::boot::answer(short)) } else { None };
            match started.or_else(|| answer(name)).or_else(|| answer(name.split_once('!').map_or("", |x| x.1))) {
                Some(f) => { m.asked.push((name.to_string(), 0)); m.answers.insert(a, (f, m.asked.len() - 1)); (f, m.asked.len() - 1) }
                None => {
                    if let Some((library, short)) = name.split_once('!').filter(|x| LOOKUPS.contains(&x.1) || disk::BY_PATH.contains(&x.1)) {
                        let at = of_the_system(library, short);
                        m.real.insert(a, at);
                        m.asked.push((name.to_string(), 0));
                        m.answers.insert(a, (if disk::BY_PATH.contains(&short) { disk::by_path } else { lookup }, m.asked.len() - 1));
                        return call(a, args);
                    }
                    if known.is_none() && mapped(a) { if let Some(r) = device(a, args) { return r } }
                    stop(&format!("the system's function {name} at {a:x} has no answer yet"))
                }
            }
        }
    };
    m.asked[n].1 += 1;
    m.target = a;
    f(m, args)
}
/// Is there an answer for this name?
pub fn answered(name: &str) -> bool { super::kernel::answer(name).is_some() || super::boot::answer(name).is_some() || answer(name).is_some() || LOOKUPS.contains(&name) || disk::BY_PATH.contains(&name) }
pub fn note(m: &mut Machine, what: &str) { if m.noted.insert(what.to_string()) { println!("loop {}: {what}", unsafe { super::LOOP }) } }
/// How often each function of the system was asked so far.
pub fn asked() -> HashMap<String, u64> { let mut all = HashMap::new(); for (n, c) in &machine().asked { *all.entry(n.clone()).or_default() += c } all }
/// How often each function of the system was asked.
pub fn report() {
    let m = machine();
    let mut rows: Vec<_> = m.asked.iter().filter(|x| x.1 > 0).collect();
    rows.sort_by_key(|x| std::cmp::Reverse(x.1));
    if std::env::var_os("PLAY_ASKED").is_some() { for (name, n) in rows { println!("  {n:>10} {name}") } }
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
