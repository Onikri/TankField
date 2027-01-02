//! A version of the game that is not the installed one, beside the installed one: nearly all of an earlier version's data is still in the
//! installation (98785 beside 98858: all but 93 MB of 21 GB). What is not is fetched once from the game's own servers, checked by its keys and
//! kept in a folder of the user's. The installation is only read.
//!
//! The folder holds what the engine is to see in the place of the installed files (hots-engine, play/disk.rs, `OLDER`): `.build.info` with
//! the version's build key, the build's configuration, the 16 local indices with the fetched pieces added, and an archive with these pieces.
use std::collections::{HashMap, HashSet};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

pub struct Version {
    pub build: u32,
    /// The build's configuration: its MD5 is its name on the servers.
    pub key: &'static str,
}
/// The keys the game's servers named for the builds (their answers are kept in github.com/erorus-everynothing/ribbit, products/hero/versions);
/// those of 98858 and 98785 are also the Build Key of installations (`.build.info`).
pub const VERSIONS: [Version; 4] = [
    Version { build: 98858, key: "6771afb0d195e1fc304d352fb00613c9" },
    Version { build: 98785, key: "4e1fa2fae363e4c561fa8b038970389b" },
    Version { build: 98746, key: "672e6bffb31a8efc554ce6685716231b" },
    Version { build: 98348, key: "a64c9b7ebf1c6a811ffefad97865ed80" },
];
pub fn version(build: u32) -> Option<&'static Version> {
    VERSIONS.iter().find(|version| version.build == build)
}
const HEAD: usize = 30;

type Key9 = [u8; 9];
type Answer<T> = Result<T, String>;
fn text(error: impl std::fmt::Display) -> String {
    error.to_string()
}
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
fn of_hex(text: &str) -> Option<Vec<u8>> {
    (0..text.len()).step_by(2).map(|at| u8::from_str_radix(text.get(at..at + 2)?, 16).ok()).collect()
}
fn be(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0, |value, byte| value << 8 | u64::from(*byte))
}
fn le32(bytes: &[u8]) -> u32 {
    u32::from_le_bytes(bytes[..4].try_into().unwrap())
}
fn nine(key: &[u8]) -> Key9 {
    key[..9].try_into().unwrap()
}

/// The archive's own path below the game's folder.
fn data(root: &Path) -> PathBuf {
    root.join("HeroesData").join("data")
}
fn config_file(root: &Path, key: &str) -> PathBuf {
    root.join("HeroesData").join("config").join(&key[..2]).join(&key[2..4]).join(key)
}

// ---- the installation

struct Info {
    /// The installed build's key.
    installed: String,
    /// The table's text with another build key, for the version.
    changed: String,
    hosts: Vec<String>,
    path: String,
    tags: String,
}
fn info(game: &Path, key: &str) -> Answer<Info> {
    let whole = std::fs::read_to_string(game.join(".build.info")).map_err(text)?;
    let mut lines = whole.lines();
    let first = lines.next().ok_or("пустой .build.info")?;
    let names: Vec<&str> = first.split('|').map(|name| name.split('!').next().unwrap_or_default()).collect();
    let column = |name: &str| names.iter().position(|known| *known == name).ok_or_else(|| format!(".build.info без «{name}»"));
    let (active, build, hosts, path, tags) = (column("Active")?, column("Build Key")?, column("CDN Hosts")?, column("CDN Path")?, column("Tags")?);
    let mut row: Vec<String> = lines.map(|line| line.split('|').map(str::to_owned).collect::<Vec<_>>()).find(|row| row.get(active).is_some_and(|x| x == "1")).ok_or("нет действующей сборки")?;
    if row.len() < names.len() {
        return Err(".build.info повреждён".into());
    }
    let installed = std::mem::replace(&mut row[build], key.to_owned());
    Ok(Info {
        installed,
        changed: format!("{first}\n{}\n", row.join("|")),
        hosts: row[hosts].split_whitespace().map(str::to_owned).collect(),
        path: row[path].clone(),
        tags: row[tags].clone(),
    })
}

struct Index {
    name: String,
    bytes: Vec<u8>,
}
impl Index {
    fn entries(&self) -> impl Iterator<Item = &[u8]> {
        self.bytes[0x28..0x28 + le32(&self.bytes[0x20..]) as usize].chunks_exact(18)
    }
}
/// The newest index of each of the 16 buckets.
fn indices(game: &Path) -> Answer<Vec<Index>> {
    let mut newest = vec![String::new(); 16];
    for entry in std::fs::read_dir(data(game)).map_err(text)?.flatten() {
        let name = entry.file_name().to_string_lossy().to_lowercase();
        let Some(bucket) = name.strip_suffix(".idx").filter(|stem| stem.len() == 10).and_then(|stem| usize::from_str_radix(&stem[..2], 16).ok()) else { continue };
        if bucket < 16 && name > newest[bucket] {
            newest[bucket] = name;
        }
    }
    let read = |name: String| -> Answer<Index> {
        if name.is_empty() {
            return Err("в установке не все указатели данных".into());
        }
        let bytes = std::fs::read(data(game).join(&name)).map_err(text)?;
        let whole = bytes.len() >= 0x28 && bytes[8..10] == [7, 0] && bytes[12..16] == [4, 5, 9, 30] && 0x28 + le32(&bytes[0x20..]) as usize <= bytes.len();
        whole.then_some(Index { name, bytes }).ok_or_else(|| "незнакомый вид указателя данных".into())
    };
    newest.into_iter().map(read).collect()
}
fn place(entry: &[u8]) -> (u64, u64, usize) {
    let at = be(&entry[9..14]);
    (at >> 30, at & 0x3fff_ffff, le32(&entry[14..]) as usize)
}

// ---- the servers

struct Place {
    archive: Option<String>,
    offset: u64,
    size: u64,
    key: [u8; 16],
}
/// Where the servers have these pieces: the tables of their archives, which the installation keeps.
fn on_servers(game: &Path, wanted: &HashSet<Key9>) -> Answer<HashMap<Key9, Place>> {
    let mut found = HashMap::<Key9, Place>::new();
    for entry in std::fs::read_dir(game.join("HeroesData").join("indices")).map_err(text)?.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some(archive) = name.strip_suffix(".index").filter(|archive| archive.len() == 32) else { continue };
        let bytes = std::fs::read(entry.path()).map_err(text)?;
        let Some(foot) = bytes.len().checked_sub(28).map(|at| &bytes[at..]) else { continue };
        let (page, offsets, sizes, keys, count) = (usize::from(foot[11]) << 10, usize::from(foot[12]), usize::from(foot[13]), usize::from(foot[14]), le32(&foot[16..]) as usize);
        if !matches!(offsets, 0 | 4) || keys != 16 || page == 0 {
            continue; // the table of all archives together: each has its own as well
        }
        let one = keys + sizes + offsets;
        let mut seen = 0;
        for page in bytes[..bytes.len() - 28].chunks_exact(page) {
            for row in page.chunks_exact(one).take_while(|row| row[..keys].iter().any(|byte| *byte != 0)) {
                if seen == count {
                    break;
                }
                seen += 1;
                let key = nine(row);
                if wanted.contains(&key) && (offsets == 4 || !found.contains_key(&key)) {
                    let archive = (offsets == 4).then(|| archive.to_owned());
                    found.insert(key, Place { archive, offset: be(&row[keys + sizes..]), size: be(&row[keys..keys + sizes]), key: row[..16].try_into().unwrap() });
                }
            }
        }
    }
    Ok(found)
}
struct Servers<'a> {
    info: &'a Info,
    told: &'a (dyn Fn(u64) + Sync),
}
impl Servers<'_> {
    /// `kind`: config, data; a part of the file, when it is given.
    fn get(&self, kind: &str, name: &str, part: Option<(u64, u64)>) -> Answer<Vec<u8>> {
        let path = format!("/{}/{kind}/{}/{}/{name}", self.info.path.trim_matches('/'), &name[..2], &name[2..4]);
        let mut why = "нет адресов серверов игры".to_owned();
        // the net may be away for a moment
        for pause in [0, 1, 3, 8] {
            std::thread::sleep(std::time::Duration::from_secs(pause));
            for host in &self.info.hosts {
                match self.ask(host, &path, part) {
                    Ok(body) => return Ok(body),
                    Err(error) => why = format!("{host}: {error}"),
                }
            }
        }
        Err(format!("Не удалось скачать данные этой версии игры ({why}). Проверьте интернет и попробуйте ещё раз"))
    }
    fn ask(&self, host: &str, path: &str, part: Option<(u64, u64)>) -> Answer<Vec<u8>> {
        use std::net::{TcpStream, ToSocketAddrs};
        let wait = std::time::Duration::from_secs(20);
        let address = (host, 80).to_socket_addrs().map_err(text)?.next().ok_or("адрес не найден")?;
        let mut stream = TcpStream::connect_timeout(&address, wait).map_err(text)?;
        stream.set_read_timeout(Some(wait)).map_err(text)?;
        let range = part.map(|(from, size)| format!("Range: bytes={from}-{}\r\n", from + size - 1)).unwrap_or_default();
        stream.write_all(format!("GET {path} HTTP/1.1\r\nHost: {host}\r\nUser-Agent: casc-fetch\r\n{range}Connection: close\r\n\r\n").as_bytes()).map_err(text)?;
        let (mut got, mut room) = (Vec::new(), vec![0; 1 << 16]);
        let (body, length) = loop {
            let n = stream.read(&mut room).map_err(text)?;
            got.extend_from_slice(&room[..n]);
            if let Some(at) = got.windows(4).position(|end| end == b"\r\n\r\n") {
                let head = String::from_utf8_lossy(&got[..at]).to_lowercase();
                let answer = head.split_whitespace().nth(1).unwrap_or_default();
                if answer != if part.is_some() { "206" } else { "200" } {
                    return Err(format!("ответ {answer}"));
                }
                let length = head.lines().find_map(|line| line.strip_prefix("content-length:")?.trim().parse::<usize>().ok()).ok_or("ответ без длины")?;
                break (at + 4, length);
            }
            if n == 0 || got.len() > 1 << 16 {
                return Err("ответ оборван".into());
            }
        };
        got.drain(..body);
        (self.told)(got.len() as u64);
        while got.len() < length {
            let n = stream.read(&mut room).map_err(text)?;
            if n == 0 {
                return Err("передача оборвана".into());
            }
            got.extend_from_slice(&room[..n]);
            (self.told)(n as u64);
        }
        Ok(got)
    }
    /// One piece as it lies in an archive (BLTE), checked: its key is the MD5 of its table, which has the MD5 of each of its parts.
    fn piece(&self, place: &Place) -> Answer<Vec<u8>> {
        const PART: u64 = 4 << 20;
        let name = place.archive.clone().unwrap_or_else(|| hex(&place.key));
        let parts: Vec<(u64, u64)> = (0..place.size.div_ceil(PART)).map(|n| (n * PART, PART.min(place.size - n * PART))).collect();
        let (next, done) = (AtomicUsize::new(0), Mutex::new(vec![None; parts.len()]));
        std::thread::scope(|scope| {
            for _ in 0..parts.len().min(6) {
                scope.spawn(|| {
                    while let Some((from, size)) = parts.get(next.fetch_add(1, Ordering::Relaxed)) {
                        let got = self.get("data", &name, Some((place.offset + from, *size)));
                        done.lock().unwrap()[(from / PART) as usize] = Some(got);
                    }
                });
            }
        });
        let mut whole = Vec::with_capacity(place.size as usize);
        for part in done.into_inner().unwrap() {
            whole.extend(part.ok_or("часть не скачана")??);
        }
        if whole.len() as u64 == place.size && is_whole(&whole, &place.key) { Ok(whole) } else { Err("Скачанные данные игры повреждены: попробуйте ещё раз".into()) }
    }
}
fn is_whole(piece: &[u8], key: &[u8; 16]) -> bool {
    if piece.len() < 8 || &piece[..4] != b"BLTE" {
        return false;
    }
    let head = be(&piece[4..8]) as usize;
    if head == 0 {
        return md5(piece) == *key;
    }
    if head > piece.len() || head < 12 || md5(&piece[..head]) != *key {
        return false;
    }
    let mut at = head;
    piece[12..head].chunks_exact(24).all(|row| {
        let part = piece.get(at..at + be(&row[..4]) as usize);
        at += be(&row[..4]) as usize;
        part.is_some_and(|part| md5(part) == row[8..24])
    }) && at == piece.len()
}
fn unpacked(piece: &[u8]) -> Answer<Vec<u8>> {
    let mut whole = Vec::new();
    crate::BlteReader::new(std::io::Cursor::new(piece)).map_err(text)?.read_to_end(&mut whole).map_err(text)?;
    Ok(whole)
}

// ---- what a version consists of

/// The keys of all the installer would have on this computer: the version's download table (`DL`), of its rows those that have a tag of every
/// kind the installation asks for (`.build.info`, Tags: groups by `:`, a `?` behind those that need not be known). What is tagged `code`
/// lies beside the archives as a file.
fn wanted(table: &[u8], tags: &str) -> Answer<Vec<Key9>> {
    const BESIDE: u64 = 0x4000;
    if table.get(..2) != Some(b"DL") || !(1..=3).contains(&table[2]) || table[3] != 16 {
        return Err("незнакомый вид списка файлов игры".into());
    }
    let (count, kinds) = (be(&table[5..9]) as usize, be(&table[9..11]) as usize);
    let flags = if table[2] >= 2 { usize::from(table[11]) } else { 0 };
    let begin = match table[2] { 1 => 11, 2 => 12, _ => 16 };
    let row = 16 + 5 + 1 + if table[4] != 0 { 4 } else { 0 } + flags;
    let bits = count.div_ceil(8);
    let mut at = begin + count * row;
    let mut known = HashMap::<String, (u64, &[u8])>::new();
    for _ in 0..kinds {
        let rest = table.get(at..).ok_or("список файлов игры оборван")?;
        let end = rest.iter().position(|byte| *byte == 0).ok_or("список файлов игры оборван")?;
        let map = rest.get(end + 3..end + 3 + bits).ok_or("список файлов игры оборван")?;
        known.insert(String::from_utf8_lossy(&rest[..end]).into_owned(), (be(&rest[end + 1..end + 3]), map));
        at += end + 3 + bits;
    }
    let mut chosen = vec![0u8; bits];
    for group in tags.split(':') {
        let mut by_kind = HashMap::<u64, Vec<u8>>::new();
        for tag in group.split_whitespace() {
            let Some((kind, map)) = known.get(tag.trim_end_matches('?')).filter(|tag| tag.0 != BESIDE) else { continue };
            let all = by_kind.entry(*kind).or_insert_with(|| vec![0; bits]);
            all.iter_mut().zip(*map).for_each(|(all, one)| *all |= one);
        }
        let mut kinds = by_kind.into_values();
        let Some(first) = kinds.next() else { continue };
        let both = kinds.fold(first, |mut both, map| { both.iter_mut().zip(map).for_each(|(both, one)| *both &= one); both });
        chosen.iter_mut().zip(both).for_each(|(all, one)| *all |= one);
    }
    for (_, map) in known.values().filter(|tag| tag.0 == BESIDE) {
        chosen.iter_mut().zip(*map).for_each(|(all, one)| *all &= !one);
    }
    Ok((0..count).filter(|n| chosen[n / 8] & 0x80 >> (n % 8) != 0).map(|n| nine(&table[begin + n * row..])).collect())
}

/// The second key of a name in a build's configuration, that of the packed file, and its size.
fn named(config: &str, name: &str) -> Option<([u8; 16], u64)> {
    let second = |name: &str| config.lines().find_map(|line| line.strip_prefix(name)?.strip_prefix(" = ")?.split_whitespace().nth(1));
    Some((of_hex(second(name)?)?.try_into().ok()?, second(&format!("{name}-size"))?.parse().ok()?))
}
/// Has the folder all of the version, for the installation as it is now?
pub fn is_ready(game: &Path, version: &Version, folder: &Path) -> bool {
    std::fs::read_to_string(folder.join("ready")).is_ok_and(|ready| stamp(game, version).is_some_and(|now| now == ready))
}
/// The installation's indices as they are, and the names of its archives: an update of the game changes them, and so does the game itself.
fn stamp(game: &Path, version: &Version) -> Option<String> {
    let mut all: Vec<String> = std::fs::read_dir(data(game)).ok()?.flatten().filter_map(|entry| {
        let (name, about) = (entry.file_name().to_string_lossy().to_lowercase(), entry.metadata().ok()?);
        if name.starts_with("data.") {
            return Some(name);
        }
        let changed = about.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_nanos();
        name.ends_with(".idx").then(|| format!("{name} {} {changed}", about.len()))
    }).collect();
    all.sort();
    Some(format!("1 {}\n{}\n", version.key, all.join("\n")))
}

/// Makes the folder for the version, or brings it up to date. `tell`: bytes that have come, and all that have to.
pub fn prepare(game: &Path, version: &Version, folder: &Path, tell: &(dyn Fn(u64, u64) + Sync)) -> Answer<()> {
    std::fs::create_dir_all(data(folder)).map_err(text)?;
    let _alone = alone(folder)?;
    if is_ready(game, version, folder) {
        return Ok(());
    }
    let now = stamp(game, version).ok_or("не читается папка данных игры")?;
    let info = info(game, version.key)?;
    let come = Mutex::new((0u64, 0u64));
    let told = |more: u64| { let mut come = come.lock().unwrap(); come.0 += more; tell(come.0, come.1.max(come.0)) };
    let to_come = |more: u64| { let mut come = come.lock().unwrap(); come.1 += more; tell(come.0, come.1) };
    let servers = Servers { info: &info, told: &told };

    // the build's configuration
    let file = config_file(folder, version.key);
    if !std::fs::read(&file).is_ok_and(|bytes| hex(&md5(&bytes)) == version.key) {
        let installed = std::fs::read(config_file(game, version.key)).ok().filter(|bytes| hex(&md5(bytes)) == version.key);
        let bytes = match installed { Some(bytes) => bytes, None => servers.get("config", version.key, None)? };
        if hex(&md5(&bytes)) != version.key {
            return Err("Скачанные данные игры повреждены: попробуйте ещё раз".into());
        }
        std::fs::create_dir_all(file.parent().unwrap()).map_err(text)?;
        write(&file, &bytes)?;
    }
    let config = std::fs::read_to_string(&file).map_err(text)?;
    let (encoding, encoding_size) = named(&config, "encoding").ok_or("незнакомый вид сборки игры")?;

    // what is here: in the installation, and fetched before
    let mut installed = indices(game)?;
    let mut here: HashMap<Key9, (u64, u64, usize)> = installed.iter().flat_map(Index::entries).map(|entry| (nine(entry), place(entry))).collect();
    let mut kept = Kept::open(folder, next_archive(game)?)?;
    here.extend(kept.pieces.iter().map(|(key, at, size)| (nine(key), (kept.number, *at, *size))));

    // what the version needs
    let file = folder.join("needed");
    let before = std::fs::read(&file).ok().and_then(|bytes| bytes.strip_prefix(format!("{}\n", info.tags).as_bytes()).map(<[u8]>::to_vec));
    let needed: Vec<Key9> = match before {
        Some(bytes) => bytes.chunks_exact(9).map(nine).collect(),
        None => {
            let local = |key: &[u8; 16]| {
                let (archive, at, size) = here.get(&nine(key))?;
                read(&data(game).join(format!("data.{archive:03}")), at + HEAD as u64, size - HEAD).ok().filter(|piece| is_whole(piece, key))
            };
            let (key, size) = named(&config, "download").ok_or("незнакомый вид сборки игры")?;
            let piece = match local(&key) {
                Some(piece) => piece,
                None => { to_come(size); servers.piece(&Place { archive: None, offset: 0, size, key })? }
            };
            let mut needed = wanted(&unpacked(&piece)?, &info.tags)?;
            // what the installation has not got of its own version either lies beside the archives (libraries, the starter)
            let own = std::fs::read_to_string(config_file(game, &info.installed)).ok().and_then(|config| local(&named(&config, "download")?.0));
            if let Some(own) = own {
                let without: HashSet<Key9> = wanted(&unpacked(&own)?, &info.tags)?.into_iter().filter(|key| !here.contains_key(key)).collect();
                needed.retain(|key| !without.contains(key));
            }
            write(&file, &[format!("{}\n", info.tags).as_bytes(), &needed.concat()].concat())?;
            needed
        }
    };
    let missing: HashSet<Key9> = needed.iter().filter(|key| !here.contains_key(*key)).copied().collect();
    let mut found = if missing.is_empty() { HashMap::new() } else { on_servers(game, &missing)? };
    if found.len() < missing.len() {
        return Err(format!("Этой версии игры не хватает {} файлов, и на серверах игры их не видно", missing.len() - found.len()));
    }
    if !here.contains_key(&nine(&encoding)) {
        found.insert(nine(&encoding), Place { archive: None, offset: 0, size: encoding_size, key: encoding });
    }
    to_come(found.values().map(|place| place.size).sum());
    for place in found.values() {
        kept.add(&servers.piece(place)?, &place.key)?;
    }

    // the indices with the pieces of the folder in them
    let own: HashSet<Key9> = installed.iter().flat_map(Index::entries).map(nine).collect();
    for (key, at, size) in kept.pieces.iter().filter(|piece| !own.contains(&nine(&piece.0))) {
        let sum = key[..9].iter().fold(0, |sum, byte| sum ^ byte);
        let index = &mut installed[usize::from(sum & 15 ^ sum >> 4)];
        let at = [&key[..9], &(kept.number << 30 | at).to_be_bytes()[3..], &(*size as u32).to_le_bytes()].concat();
        let row = 0x28 + 18 * index.entries().position(|entry| entry[..9] > key[..9]).unwrap_or(index.entries().count());
        let length = le32(&index.bytes[0x20..]) + 18;
        index.bytes.splice(row..row, at);
        index.bytes[0x20..0x24].copy_from_slice(&length.to_le_bytes());
    }
    for old in std::fs::read_dir(data(folder)).map_err(text)?.flatten().filter(|entry| entry.file_name().to_string_lossy().ends_with(".idx")) {
        let _ = std::fs::remove_file(old.path());
    }
    for mut index in installed {
        let end = 0x28 + le32(&index.bytes[0x20..]) as usize;
        let sum = index.entries().fold((0, 0), |sum, entry| hash(entry, sum)).0;
        index.bytes[0x24..0x28].copy_from_slice(&sum.to_le_bytes());
        index.bytes.truncate(end);
        // the client asks for 0x7800 bytes for changes behind the last page of the rows
        index.bytes.resize((end + 0xfff & !0xfff) + 0x7800 + 0xffff & !0xffff, 0);
        write(&data(folder).join(&index.name), &index.bytes)?;
    }
    write(&folder.join(".build.info"), info.changed.as_bytes())?;
    write(&folder.join("ready"), now.as_bytes())
}
/// Takes away what `prepare` has made for versions nobody has asked for in `days`: `folders` has them as `game-NUMBER`.
pub fn forget(folders: &Path, days: u64) {
    for folder in std::fs::read_dir(folders).into_iter().flatten().flatten().map(|entry| entry.path()) {
        let is_ours = folder.file_name().and_then(|name| name.to_str()?.strip_prefix("game-")?.parse::<u32>().ok()).is_some();
        let asked = std::fs::metadata(folder.join("lock")).and_then(|lock| lock.modified()).ok().and_then(|time| time.elapsed().ok());
        // the lock goes first: it stays where another program holds it, and with it the folder
        if is_ours && asked.is_some_and(|ago| ago.as_secs() > days * 86400) && std::fs::remove_file(folder.join("lock")).is_ok() {
            let _ = std::fs::remove_dir_all(folder);
        }
    }
}
fn read(file: &Path, at: u64, size: usize) -> std::io::Result<Vec<u8>> {
    let mut file = std::fs::File::open(file)?;
    file.seek(SeekFrom::Start(at))?;
    let mut bytes = vec![0; size];
    file.read_exact(&mut bytes).map(|_| bytes)
}
/// The whole file or none.
fn write(file: &Path, bytes: &[u8]) -> Answer<()> {
    let new = file.with_extension("new");
    std::fs::write(&new, bytes).and_then(|_| std::fs::rename(&new, file)).map_err(|error| format!("{}: {error}", file.display()))
}
/// Only one program at a time makes the folder: the others wait.
fn alone(folder: &Path) -> Answer<std::fs::File> {
    #[cfg(windows)]
    use std::os::windows::fs::OpenOptionsExt;
    let mut why = String::new();
    for _ in 0..1200 {
        let mut how = std::fs::OpenOptions::new();
        how.write(true).create(true);
        #[cfg(windows)]
        how.share_mode(0);
        match how.open(folder.join("lock")) {
            Ok(mut file) => {
                let _ = file.write_all(b"1"); // its time says when the version was last asked for
                return Ok(file);
            }
            Err(error) => why = text(error),
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
    Err(why)
}

/// The number behind the installation's last archive: the client takes a gap between them for damage.
fn next_archive(game: &Path) -> Answer<u64> {
    let names = std::fs::read_dir(data(game)).map_err(text)?.flatten().map(|entry| entry.file_name().to_string_lossy().to_lowercase());
    names.filter_map(|name| name.strip_prefix("data.")?.parse::<u64>().ok()).max().map(|last| last + 1).ok_or_else(|| "в установке нет данных игры".into())
}
/// The archive with the pieces fetched so far: each lies behind a head of 30 bytes, as in the game's archives, and the heads tell what is there.
struct Kept {
    file: std::fs::File,
    number: u64,
    end: u64,
    pieces: Vec<([u8; 16], u64, usize)>,
}
impl Kept {
    /// The installation may have more archives than when this one was made: then it gets another number, which its heads tell too.
    fn open(folder: &Path, number: u64) -> Answer<Self> {
        let path = |number: u64| data(folder).join(format!("data.{number:03}"));
        let before = next_archive(folder).map_or(number, |next| next - 1);
        if before != number {
            std::fs::rename(path(before), path(number)).map_err(text)?;
        }
        let mut file = std::fs::OpenOptions::new().read(true).write(true).create(true).truncate(false).open(path(number)).map_err(text)?;
        let all = file.metadata().map_err(text)?.len();
        let (mut end, mut pieces) = (0, Vec::new());
        let mut head = [0; HEAD];
        while end + HEAD as u64 <= all {
            file.seek(SeekFrom::Start(end)).and_then(|_| file.read_exact(&mut head)).map_err(text)?;
            let size = le32(&head[16..]) as usize;
            let mut key: [u8; 16] = head[..16].try_into().unwrap();
            key.reverse();
            let is_of = |number: u64| head == head_of(&key, size, number << 30 | end);
            if size < HEAD || end + size as u64 > all || !(is_of(number) || is_of(before)) {
                break; // the last one was broken off
            }
            if !is_of(number) {
                file.seek(SeekFrom::Start(end)).and_then(|_| file.write_all(&head_of(&key, size, number << 30 | end))).map_err(text)?;
            }
            pieces.push((key, end, size));
            end += size as u64;
        }
        Ok(Self { file, number, end, pieces })
    }
    fn add(&mut self, piece: &[u8], key: &[u8; 16]) -> Answer<()> {
        let size = piece.len() + HEAD;
        // the head last: a piece that was broken off has none
        self.file.seek(SeekFrom::Start(self.end + HEAD as u64)).and_then(|_| self.file.write_all(piece)).map_err(text)?;
        self.file.seek(SeekFrom::Start(self.end)).and_then(|_| self.file.write_all(&head_of(key, size, self.number << 30 | self.end))).map_err(text)?;
        self.pieces.push((*key, self.end, size));
        self.end += size as u64;
        Ok(())
    }
}
/// The engine's writer 0x19147a0 (decomp/scripts/casc_98785_overlay.py has checked it on the installation's own entries).
fn head_of(key: &[u8; 16], size: usize, at: u64) -> [u8; HEAD] {
    const TABLE: [u32; 16] = [
        0x049396b8, 0x72a82a9b, 0xee626cca, 0x9917754f, 0x15de40b1, 0xf5a8a9b6, 0x421eac7e, 0xa9d55c9a, 0x317fd40c, 0x04faf80d, 0x3d6be971, 0x52933cfd, 0x27f64b7d, 0xc6f5c11b, 0xd5757e3a, 0x6c388745,
    ];
    let mut head = [0; HEAD];
    head[..16].copy_from_slice(key);
    head[..16].reverse();
    head[16..20].copy_from_slice(&(size as u32).to_le_bytes());
    let sum = hash(&head[..22], (0x3d6b_e971, 0)).0;
    head[22..26].copy_from_slice(&sum.to_le_bytes());
    let end = at + 0x1e;
    let last = (TABLE[(end & 15) as usize] ^ end as u32).to_le_bytes();
    let mut sum = [0; 4];
    for (n, byte) in head[..26].iter().enumerate() {
        sum[(at as usize + n) & 3] ^= byte;
    }
    for n in 26..30 {
        let k = (at as usize + n) & 3;
        head[n] = sum[k] ^ last[k];
    }
    head
}
/// Bob Jenkins' lookup3, `hashlittle2`.
fn hash(data: &[u8], (first, second): (u32, u32)) -> (u32, u32) {
    let start = 0xdead_beef_u32.wrapping_add(data.len() as u32).wrapping_add(first);
    let (mut a, mut b, mut c) = (start, start, start.wrapping_add(second));
    if data.is_empty() {
        return (c, b);
    }
    let parts = data.len().div_ceil(12);
    for (n, part) in data.chunks(12).enumerate() {
        let mut twelve = [0; 12];
        twelve[..part.len()].copy_from_slice(part);
        a = a.wrapping_add(le32(&twelve));
        b = b.wrapping_add(le32(&twelve[4..]));
        c = c.wrapping_add(le32(&twelve[8..]));
        if n + 1 < parts {
            for [x, y, z] in [[4, 6, 8], [16, 19, 4]] {
                a = a.wrapping_sub(c) ^ c.rotate_left(x);
                c = c.wrapping_add(b);
                b = b.wrapping_sub(a) ^ a.rotate_left(y);
                a = a.wrapping_add(c);
                c = c.wrapping_sub(b) ^ b.rotate_left(z);
                b = b.wrapping_add(a);
            }
        }
    }
    c = (c ^ b).wrapping_sub(b.rotate_left(14));
    a = (a ^ c).wrapping_sub(c.rotate_left(11));
    b = (b ^ a).wrapping_sub(a.rotate_left(25));
    c = (c ^ b).wrapping_sub(b.rotate_left(16));
    a = (a ^ c).wrapping_sub(c.rotate_left(4));
    b = (b ^ a).wrapping_sub(a.rotate_left(14));
    c = (c ^ b).wrapping_sub(b.rotate_left(24));
    (c, b)
}
/// RFC 1321.
fn md5(data: &[u8]) -> [u8; 16] {
    const TURNS: [[u32; 4]; 4] = [[7, 12, 17, 22], [5, 9, 14, 20], [4, 11, 16, 23], [6, 10, 15, 21]];
    let sines: [u32; 64] = std::array::from_fn(|n| ((n as f64 + 1.0).sin().abs() * 4_294_967_296.0) as u32);
    let mut state = [0x6745_2301_u32, 0xefcd_ab89, 0x98ba_dcfe, 0x1032_5476];
    let mut block = |bytes: &[u8]| {
        let words: [u32; 16] = std::array::from_fn(|n| le32(&bytes[4 * n..]));
        let [mut a, mut b, mut c, mut d] = state;
        for n in 0..64 {
            let (mix, word) = match n / 16 {
                0 => (b & c | !b & d, n),
                1 => (d & b | !d & c, (5 * n + 1) % 16),
                2 => (b ^ c ^ d, (3 * n + 5) % 16),
                _ => (c ^ (b | !d), 7 * n % 16),
            };
            let sum = a.wrapping_add(mix).wrapping_add(sines[n]).wrapping_add(words[word]);
            (a, d, c, b) = (d, c, b, b.wrapping_add(sum.rotate_left(TURNS[n / 16][n % 4])));
        }
        for (all, one) in state.iter_mut().zip([a, b, c, d]) {
            *all = all.wrapping_add(one);
        }
    };
    let whole = data.chunks_exact(64);
    let mut rest = whole.remainder().to_vec();
    whole.for_each(&mut block);
    rest.push(0x80);
    rest.resize(if rest.len() > 56 { 120 } else { 56 }, 0);
    rest.extend((data.len() as u64 * 8).to_le_bytes());
    rest.chunks_exact(64).for_each(&mut block);
    let mut sum = [0; 16];
    sum.chunks_exact_mut(4).zip(state).for_each(|(out, word)| out.copy_from_slice(&word.to_le_bytes()));
    sum
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sums_are_the_known_ones() {
        assert_eq!(hex(&md5(b"")), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(hex(&md5(b"12345678901234567890123456789012345678901234567890123456789012345678901234567890")), "57edf4a22be3c955ac49da2e2107b67a");
        // lookup3.c, driver5
        assert_eq!(hash(b"", (0, 0)), (0xdead_beef, 0xdead_beef));
        assert_eq!(hash(b"Four score and seven years ago", (0, 0)), (0x1777_0551, 0xce72_26e6));
        assert_eq!(hash(b"Four score and seven years ago", (1, 0)).0, 0xcd62_8161);
    }

    /// OLDER_FOLDER=... : makes the folder there, over the net (OLDER_BUILD, OLDER_KEY: of another version than 98785).
    #[test]
    #[ignore = "needs the installed game and the net"]
    fn an_older_version_is_made() {
        let (game, folder) = (crate::discover_installation().unwrap(), PathBuf::from(std::env::var_os("OLDER_FOLDER").unwrap()));
        let other = std::env::var("OLDER_BUILD").ok().zip(std::env::var("OLDER_KEY").ok());
        let other = other.map(|(build, key)| Version { build: build.parse().unwrap(), key: Box::leak(key.into_boxed_str()) });
        let version = other.as_ref().or(version(98785)).unwrap();
        let began = std::time::Instant::now();
        prepare(game.root(), version, &folder, &|come, all| if come == all { println!("{come} bytes, {:.1} s", began.elapsed().as_secs_f32()) }).unwrap();
        println!("done in {:.1} s", began.elapsed().as_secs_f32());
        assert!(is_ready(game.root(), version, &folder));
    }

    /// A text of 98785 in another language, out of the middle of an archive, and its list of libraries, a file of its own: 57 KB in all.
    #[test]
    #[ignore = "needs the installed game and the net"]
    fn pieces_come_from_the_servers() {
        let game = crate::discover_installation().unwrap();
        let info = info(game.root(), version(98785).unwrap().key).unwrap();
        let servers = Servers { info: &info, told: &|_| () };
        let keys: Vec<Key9> = ["f70d1f04f3b6ab54bd", "012f5869e0250f36e5"].iter().map(|key| nine(&of_hex(key).unwrap())).collect();
        let found = on_servers(game.root(), &keys.iter().copied().collect()).unwrap();
        let [text, list] = [0, 1].map(|n| &found[&keys[n]]);
        assert!(text.archive.is_some() && list.archive.is_none());
        assert!(unpacked(&servers.piece(text).unwrap()).unwrap().starts_with("\u{feff}Abil/".as_bytes()));
        assert!(unpacked(&servers.piece(list).unwrap()).unwrap().starts_with(b"IN"));
    }

    #[test]
    fn only_versions_nobody_asks_for_are_forgotten() {
        let folders = std::env::temp_dir().join(format!("older-forget-{}", std::process::id()));
        let long_ago = std::time::SystemTime::now() - std::time::Duration::from_secs(40 * 86400);
        for (name, is_old) in [("game-1", true), ("game-2", false), ("game-x", true)] {
            std::fs::create_dir_all(data(&folders.join(name))).unwrap();
            let lock = alone(&folders.join(name)).unwrap();
            if is_old {
                lock.set_modified(long_ago).unwrap();
            }
        }
        std::fs::create_dir_all(folders.join("game-3")).unwrap(); // not made by `prepare`
        forget(&folders, 30);
        assert_eq!(["game-1", "game-2", "game-x", "game-3"].map(|name| folders.join(name).exists()), [false, true, true, true]);
        std::fs::remove_dir_all(folders).unwrap();
    }

    #[test]
    fn an_archive_gets_another_number() {
        let folder = std::env::temp_dir().join(format!("older-{}", std::process::id()));
        std::fs::create_dir_all(data(&folder)).unwrap();
        let mut kept = Kept::open(&folder, 21).unwrap();
        kept.add(b"BLTE one", &[1; 16]).unwrap();
        kept.add(b"BLTE another", &[2; 16]).unwrap();
        let pieces = kept.pieces.clone();
        drop(kept);
        for number in [21, 23] {
            let kept = Kept::open(&folder, number).unwrap();
            assert_eq!((kept.number, &kept.pieces), (number, &pieces));
        }
        assert!(!data(&folder).join("data.021").exists());
        std::fs::remove_dir_all(folder).unwrap();
    }

    /// The rows an installation of 98858 has are those the download table of its own version asks for.
    #[test]
    #[ignore = "needs the installed game"]
    fn the_installation_is_what_the_table_asks_for() {
        let game = crate::discover_installation().unwrap();
        let info = info(game.root(), &game.build().build_key).unwrap();
        let config = std::fs::read_to_string(config_file(game.root(), &game.build().build_key)).unwrap();
        let (key, _) = named(&config, "download").unwrap();
        let all = indices(game.root()).unwrap();
        for index in &all {
            let sum = index.entries().fold((0, 0), |sum, entry| hash(entry, sum)).0;
            assert_eq!(sum, le32(&index.bytes[0x24..]), "{}", index.name);
        }
        let here: HashMap<Key9, _> = all.iter().flat_map(Index::entries).map(|entry| (nine(entry), place(entry))).collect();
        let (archive, at, size) = here[&nine(&key)];
        let piece = read(&data(game.root()).join(format!("data.{archive:03}")), at + 30, size - 30).unwrap();
        let needed = wanted(&unpacked(&piece).unwrap(), &info.tags).unwrap();
        let without = needed.iter().filter(|key| !here.contains_key(*key)).count();
        println!("{} rows here, {} asked for, {without} of them not here", here.len(), needed.len());
        assert!(needed.len() > here.len() / 2 && without < 1000);
    }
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
