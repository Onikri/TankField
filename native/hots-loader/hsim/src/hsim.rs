//! `.hsim` wire format: header, `FSIM` frames, 64-byte unit records, `FEND` trailer.

use std::{
    fmt,
    fs::File,
    io::{self, BufReader, BufWriter, Read, Write},
    path::Path,
};

pub const HSIM_MAGIC: &[u8; 8] = b"HSIM1\0\0\0";
pub const HSIM_VERSION: u32 = 1;
pub const UNIT_RECORD_SIZE: usize = 64;
/// `FSIM` in little-endian file order.
pub const FRAME_MAGIC: u32 = 0x4D49_5346;
/// `FEND` in little-endian file order.
pub const END_MAGIC: u32 = 0x444E_4546;
pub const END_REASON_REPLAY_ENDED: u32 = 0;
pub const END_REASON_TICK_LIMIT: u32 = 1;
pub const END_REASON_ERROR: u32 = 2;
pub const HSIM_HEADER_SIZE: usize = 20;
pub const FRAME_HEADER_SIZE: usize = 20;
pub const END_RECORD_SIZE: usize = 12;

#[derive(Debug)]
pub enum HsimError {
    Io(io::Error),
    Format(String),
}

impl fmt::Display for HsimError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(f, "hsim stream I/O: {error}"),
            Self::Format(what) => write!(f, "hsim stream format: {what}"),
        }
    }
}

impl std::error::Error for HsimError {}

impl From<io::Error> for HsimError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// One 64-byte record, matching `snapshot_host.py`:
/// `struct.Struct("<HHII BBBB iiii ii iiiiii")`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UnitRecord {
    pub index: u16,
    /// Unit bytes `+0x38` (low byte) and `+0x39` (high byte); `flags & 0x0400` is `+0x39 & 4`.
    pub flags: u16,
    /// Unit `+0x10`: `index << 22 | recycle`.
    pub tag: u32,
    /// Type record `+0x48`, or `0xFFFF_FFFF` when the lookup failed.
    pub type_id: u32,
    /// Unit `+0x44`.
    pub player: u8,
    /// Unit `+0x5e`.
    pub control_player: u8,
    /// Unit `+0xa3`.
    pub movement_state: u8,
    /// Padding byte written as zero by the host.
    pub padding: u8,
    /// Decoded `unit + 0x60` x (1/4096 cell).
    pub x: i32,
    /// Decoded `unit + 0x60` y (1/4096 cell).
    pub y: i32,
    /// Unit `+0x6c`.
    pub z: i32,
    /// Unit `+0x7c`.
    pub facing: i32,
    /// Unit `+0x74`.
    pub vx: i32,
    /// Unit `+0x78`.
    pub vy: i32,
    /// Unit `+0x220`.
    pub life_max: i32,
    /// Unit `+0x22c`.
    pub life_damage: i32,
    /// Unit `+0x224`.
    pub shield_max: i32,
    /// Unit `+0x230`.
    pub shield_damage: i32,
    /// Unit `+0x228`.
    pub energy_max: i32,
    /// Unit `+0x234`.
    pub energy: i32,
}

fn u16_at(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([bytes[at], bytes[at + 1]])
}

fn u32_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
}

fn i32_at(bytes: &[u8], at: usize) -> i32 {
    i32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
}

impl UnitRecord {
    pub const SIZE: usize = UNIT_RECORD_SIZE;

    pub fn from_bytes(bytes: &[u8; UNIT_RECORD_SIZE]) -> Self {
        Self {
            index: u16_at(bytes, 0),
            flags: u16_at(bytes, 2),
            tag: u32_at(bytes, 4),
            type_id: u32_at(bytes, 8),
            player: bytes[12],
            control_player: bytes[13],
            movement_state: bytes[14],
            padding: bytes[15],
            x: i32_at(bytes, 16),
            y: i32_at(bytes, 20),
            z: i32_at(bytes, 24),
            facing: i32_at(bytes, 28),
            vx: i32_at(bytes, 32),
            vy: i32_at(bytes, 36),
            life_max: i32_at(bytes, 40),
            life_damage: i32_at(bytes, 44),
            shield_max: i32_at(bytes, 48),
            shield_damage: i32_at(bytes, 52),
            energy_max: i32_at(bytes, 56),
            energy: i32_at(bytes, 60),
        }
    }

    pub fn from_slice(bytes: &[u8]) -> Result<Self, HsimError> {
        let array: &[u8; UNIT_RECORD_SIZE] = bytes.try_into().map_err(|_| {
            HsimError::Format(format!(
                "unit record is {} bytes, expected {UNIT_RECORD_SIZE}",
                bytes.len()
            ))
        })?;
        Ok(Self::from_bytes(array))
    }

    pub fn to_bytes(&self) -> [u8; UNIT_RECORD_SIZE] {
        let mut out = [0u8; UNIT_RECORD_SIZE];
        out[0..2].copy_from_slice(&self.index.to_le_bytes());
        out[2..4].copy_from_slice(&self.flags.to_le_bytes());
        out[4..8].copy_from_slice(&self.tag.to_le_bytes());
        out[8..12].copy_from_slice(&self.type_id.to_le_bytes());
        out[12] = self.player;
        out[13] = self.control_player;
        out[14] = self.movement_state;
        out[15] = self.padding;
        out[16..20].copy_from_slice(&self.x.to_le_bytes());
        out[20..24].copy_from_slice(&self.y.to_le_bytes());
        out[24..28].copy_from_slice(&self.z.to_le_bytes());
        out[28..32].copy_from_slice(&self.facing.to_le_bytes());
        out[32..36].copy_from_slice(&self.vx.to_le_bytes());
        out[36..40].copy_from_slice(&self.vy.to_le_bytes());
        out[40..44].copy_from_slice(&self.life_max.to_le_bytes());
        out[44..48].copy_from_slice(&self.life_damage.to_le_bytes());
        out[48..52].copy_from_slice(&self.shield_max.to_le_bytes());
        out[52..56].copy_from_slice(&self.shield_damage.to_le_bytes());
        out[56..60].copy_from_slice(&self.energy_max.to_le_bytes());
        out[60..64].copy_from_slice(&self.energy.to_le_bytes());
        out
    }

    /// Decodes a raw units blob; errors when its length is not a multiple of 64.
    pub fn decode_all(bytes: &[u8]) -> Result<Vec<Self>, HsimError> {
        if bytes.len() % UNIT_RECORD_SIZE != 0 {
            return Err(HsimError::Format(format!(
                "units blob is {} bytes, not a multiple of {UNIT_RECORD_SIZE}",
                bytes.len()
            )));
        }
        Ok(bytes
            .chunks_exact(UNIT_RECORD_SIZE)
            .map(|chunk| Self::from_bytes(chunk.try_into().unwrap()))
            .collect())
    }

    pub fn encode_all(records: &[Self]) -> Vec<u8> {
        let mut out = Vec::with_capacity(records.len() * UNIT_RECORD_SIZE);
        for record in records {
            out.extend_from_slice(&record.to_bytes());
        }
        out
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HsimHeader {
    pub version: u32,
    pub record_size: u32,
    pub variant: u32,
}

impl HsimHeader {
    pub fn new(variant: u32) -> Self {
        Self {
            version: HSIM_VERSION,
            record_size: UNIT_RECORD_SIZE as u32,
            variant,
        }
    }

    pub fn to_bytes(&self) -> [u8; HSIM_HEADER_SIZE] {
        let mut out = [0u8; HSIM_HEADER_SIZE];
        out[0..8].copy_from_slice(HSIM_MAGIC);
        out[8..12].copy_from_slice(&self.version.to_le_bytes());
        out[12..16].copy_from_slice(&self.record_size.to_le_bytes());
        out[16..20].copy_from_slice(&self.variant.to_le_bytes());
        out
    }

    pub fn from_bytes(bytes: &[u8; HSIM_HEADER_SIZE]) -> Result<Self, HsimError> {
        if &bytes[0..8] != HSIM_MAGIC {
            return Err(HsimError::Format("not a HSIM1 stream".into()));
        }
        let version = u32_at(bytes, 8);
        let record_size = u32_at(bytes, 12);
        let variant = u32_at(bytes, 16);
        if version != HSIM_VERSION {
            return Err(HsimError::Format(format!(
                "unsupported hsim version {version}"
            )));
        }
        if record_size as usize != UNIT_RECORD_SIZE {
            return Err(HsimError::Format(format!(
                "unsupported unit record size {record_size}"
            )));
        }
        Ok(Self {
            version,
            record_size,
            variant,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    /// Stored game time (`loop << 8`).
    pub time: u32,
    pub checksum: u32,
    /// Bit 0 is the desync flag from `FRAME_OBJECT + 0x79`.
    pub flags: u32,
    /// Raw 64-byte unit records, kept verbatim for byte-identical rewrites.
    pub units: Vec<u8>,
}

impl Frame {
    pub fn loop_index(&self) -> u32 {
        self.time >> 8
    }

    pub fn desync(&self) -> bool {
        self.flags & 1 != 0
    }

    pub fn unit_count(&self) -> usize {
        self.units.len() / UNIT_RECORD_SIZE
    }

    pub fn units_bytes(&self) -> &[u8] {
        &self.units
    }

    pub fn records(&self) -> Result<Vec<UnitRecord>, HsimError> {
        UnitRecord::decode_all(&self.units)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EndRecord {
    pub time: u32,
    pub reason: u32,
}

impl EndRecord {
    pub fn loop_index(&self) -> u32 {
        self.time >> 8
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HsimRecord {
    Frame(Frame),
    End(EndRecord),
}

/// Writes the header in `new`, frames with `push_frame`, and the `FEND` trailer with `finish`/`finish_with`.
pub struct HsimWriter<W: Write> {
    out: W,
    variant: u32,
    last_time: u32,
    end_reason: u32,
    frames: u64,
    finished: bool,
}

impl<W: Write> HsimWriter<W> {
    pub fn new(mut out: W, variant: u32) -> io::Result<Self> {
        let header = HsimHeader::new(variant);
        out.write_all(&header.to_bytes())?;
        Ok(Self {
            out,
            variant,
            last_time: 0,
            end_reason: END_REASON_REPLAY_ENDED,
            frames: 0,
            finished: false,
        })
    }

    pub fn variant(&self) -> u32 {
        self.variant
    }

    pub fn frames_written(&self) -> u64 {
        self.frames
    }

    pub fn last_time(&self) -> u32 {
        self.last_time
    }

    pub fn is_finished(&self) -> bool {
        self.finished
    }

    pub fn set_end_reason(&mut self, reason: u32) {
        self.end_reason = reason;
    }

    /// Appends one `FSIM` frame. `time` is written verbatim as the game time (`loop << 8`).
    /// `units_bytes` must be a whole number of 64-byte records; it is written verbatim.
    pub fn push_frame(
        &mut self,
        time: u32,
        checksum: u32,
        flags: u32,
        units_bytes: &[u8],
    ) -> io::Result<()> {
        if self.finished {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "hsim writer is already finished",
            ));
        }
        if units_bytes.len() % UNIT_RECORD_SIZE != 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!(
                    "units bytes length {} is not a multiple of {UNIT_RECORD_SIZE}",
                    units_bytes.len()
                ),
            ));
        }
        let count = u32::try_from(units_bytes.len() / UNIT_RECORD_SIZE).map_err(|_| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "too many unit records for one hsim frame",
            )
        })?;
        let mut head = [0u8; FRAME_HEADER_SIZE];
        head[0..4].copy_from_slice(&FRAME_MAGIC.to_le_bytes());
        head[4..8].copy_from_slice(&time.to_le_bytes());
        head[8..12].copy_from_slice(&checksum.to_le_bytes());
        head[12..16].copy_from_slice(&flags.to_le_bytes());
        head[16..20].copy_from_slice(&count.to_le_bytes());
        self.out.write_all(&head)?;
        self.out.write_all(units_bytes)?;
        self.last_time = time;
        self.frames += 1;
        Ok(())
    }

    /// Convenience for callers that index frames by loop; stores `loop_index << 8`.
    pub fn push_loop(
        &mut self,
        loop_index: u32,
        checksum: u32,
        flags: u32,
        units_bytes: &[u8],
    ) -> io::Result<()> {
        self.push_frame(loop_index << 8, checksum, flags, units_bytes)
    }

    pub fn push_frame_records(
        &mut self,
        time: u32,
        checksum: u32,
        flags: u32,
        records: &[UnitRecord],
    ) -> io::Result<()> {
        let units = UnitRecord::encode_all(records);
        self.push_frame(time, checksum, flags, &units)
    }

    /// Writes `FEND` with the last frame time and the configured end reason (default 0).
    pub fn finish(&mut self) -> io::Result<()> {
        let time = self.last_time;
        let reason = self.end_reason;
        self.finish_with(time, reason)
    }

    /// Writes `FEND` with an explicit end game time and reason (0 replay ended, 1 tick limit, 2 error).
    pub fn finish_with(&mut self, time: u32, reason: u32) -> io::Result<()> {
        if self.finished {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "hsim writer is already finished",
            ));
        }
        let mut end = [0u8; END_RECORD_SIZE];
        end[0..4].copy_from_slice(&END_MAGIC.to_le_bytes());
        end[4..8].copy_from_slice(&time.to_le_bytes());
        end[8..12].copy_from_slice(&reason.to_le_bytes());
        self.out.write_all(&end)?;
        self.out.flush()?;
        self.finished = true;
        Ok(())
    }

    pub fn into_inner(self) -> W {
        self.out
    }
}

impl HsimWriter<BufWriter<File>> {
    pub fn create(path: impl AsRef<Path>, variant: u32) -> io::Result<Self> {
        let file = File::create(path)?;
        Self::new(BufWriter::new(file), variant)
    }
}

/// Streaming reader. It never maps the whole file: one frame (header + its units) is held at a time.
pub struct HsimReader<R: Read> {
    inner: BufReader<R>,
    header: HsimHeader,
    end: Option<EndRecord>,
    finished: bool,
}

fn read_up_to<R: Read>(reader: &mut R, buf: &mut [u8]) -> io::Result<usize> {
    let mut filled = 0;
    while filled < buf.len() {
        match reader.read(&mut buf[filled..]) {
            Ok(0) => break,
            Ok(n) => filled += n,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        }
    }
    Ok(filled)
}

fn read_full<R: Read>(reader: &mut R, buf: &mut [u8], what: &str) -> Result<(), HsimError> {
    let got = read_up_to(reader, buf)?;
    if got == buf.len() {
        Ok(())
    } else {
        Err(HsimError::Format(format!(
            "truncated {what}: got {got} of {} bytes",
            buf.len()
        )))
    }
}

impl<R: Read> HsimReader<R> {
    pub fn new(reader: R) -> Result<Self, HsimError> {
        let mut inner = BufReader::new(reader);
        let mut head = [0u8; HSIM_HEADER_SIZE];
        read_full(&mut inner, &mut head, "hsim header")?;
        let header = HsimHeader::from_bytes(&head)?;
        Ok(Self {
            inner,
            header,
            end: None,
            finished: false,
        })
    }

    pub fn header(&self) -> HsimHeader {
        self.header
    }

    pub fn end_record(&self) -> Option<EndRecord> {
        self.end
    }

    pub fn is_finished(&self) -> bool {
        self.finished
    }

    /// Returns the next `Frame` or `End` record. Clean EOF after the last complete frame is allowed
    /// (the reference `.hsim` files end without `FEND`); partial records are errors.
    pub fn next_record(&mut self) -> Result<Option<HsimRecord>, HsimError> {
        if self.finished {
            return Ok(None);
        }
        let mut magic_bytes = [0u8; 4];
        let got = read_up_to(&mut self.inner, &mut magic_bytes)?;
        if got == 0 {
            self.finished = true;
            return Ok(None);
        }
        if got != 4 {
            return Err(HsimError::Format(format!(
                "trailing {got} bytes at record boundary"
            )));
        }
        let magic = u32::from_le_bytes(magic_bytes);
        match magic {
            FRAME_MAGIC => {
                let mut head = [0u8; FRAME_HEADER_SIZE - 4];
                read_full(&mut self.inner, &mut head, "frame header")?;
                let time = u32_at(&head, 0);
                let checksum = u32_at(&head, 4);
                let flags = u32_at(&head, 8);
                let count = u32_at(&head, 12);
                let units_len = usize::try_from(count)
                    .ok()
                    .and_then(|n| n.checked_mul(UNIT_RECORD_SIZE))
                    .ok_or_else(|| {
                        HsimError::Format(format!("unit count {count} overflows the record size"))
                    })?;
                let mut units = vec![0u8; units_len];
                read_full(&mut self.inner, &mut units, "frame units")?;
                Ok(Some(HsimRecord::Frame(Frame {
                    time,
                    checksum,
                    flags,
                    units,
                })))
            }
            END_MAGIC => {
                let mut rest = [0u8; END_RECORD_SIZE - 4];
                read_full(&mut self.inner, &mut rest, "end record")?;
                let end = EndRecord {
                    time: u32_at(&rest, 0),
                    reason: u32_at(&rest, 4),
                };
                self.end = Some(end);
                self.finished = true;
                Ok(Some(HsimRecord::End(end)))
            }
            other => Err(HsimError::Format(format!(
                "unknown record magic {other:#010x} (expected FSIM or FEND)"
            ))),
        }
    }

    /// Convenience wrapper returning frames only; stops after `End`/EOF.
    pub fn next_frame(&mut self) -> Result<Option<Frame>, HsimError> {
        match self.next_record()? {
            Some(HsimRecord::Frame(frame)) => Ok(Some(frame)),
            Some(HsimRecord::End(_)) | None => Ok(None),
        }
    }

    pub fn into_inner(self) -> BufReader<R> {
        self.inner
    }
}

impl HsimReader<File> {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, HsimError> {
        Self::new(File::open(path)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_record(seed: i32) -> UnitRecord {
        UnitRecord {
            index: 285,
            flags: 0x1234,
            tag: 0xAABB_CCDD,
            type_id: 0x0102_0304,
            player: 2,
            control_player: 3,
            movement_state: 4,
            padding: 0,
            x: 120 * 4096 + seed,
            y: -60 * 4096 - seed,
            z: seed,
            facing: 0x200,
            vx: -seed,
            vy: seed + 1,
            life_max: 4096 * 50,
            life_damage: 4096 * 7,
            shield_max: 4096 * 10,
            shield_damage: 4096,
            energy_max: 4096 * 20,
            energy: 4096 * 3,
        }
    }

    #[test]
    fn unit_record_layout_and_roundtrip() {
        let record = sample_record(17);
        let bytes = record.to_bytes();
        assert_eq!(bytes.len(), 64);
        assert_eq!(&bytes[0..2], &285u16.to_le_bytes());
        assert_eq!(&bytes[2..4], &0x1234u16.to_le_bytes());
        assert_eq!(&bytes[4..8], &0xAABB_CCDDu32.to_le_bytes());
        assert_eq!(&bytes[8..12], &0x0102_0304u32.to_le_bytes());
        assert_eq!(&bytes[12..16], &[2, 3, 4, 0]);
        assert_eq!(&bytes[16..20], &(120 * 4096 + 17i32).to_le_bytes());
        assert_eq!(&bytes[60..64], &(4096 * 3i32).to_le_bytes());
        assert_eq!(UnitRecord::from_bytes(&bytes), record);
        assert_eq!(UnitRecord::from_slice(&bytes).unwrap(), record);
        assert!(UnitRecord::from_slice(&bytes[..63]).is_err());
        let all = UnitRecord::encode_all(&[record, sample_record(18)]);
        assert_eq!(all.len(), 128);
        assert_eq!(UnitRecord::decode_all(&all).unwrap(), vec![record, sample_record(18)]);
    }

    #[test]
    fn writer_layout_matches_spec_and_reader_roundtrips() {
        let r0 = sample_record(1);
        let r1 = sample_record(-2);
        let units0 = r0.to_bytes().to_vec();
        let units1 = UnitRecord::encode_all(&[r0, r1]);

        let mut out = Vec::new();
        {
            let mut writer = HsimWriter::new(&mut out, 14).unwrap();
            writer.push_frame(0, 0xFFFF_FFFF, 0, &units0).unwrap();
            writer.push_frame(0x100, 0x030B_00E9, 1, &units1).unwrap();
            writer.finish_with(0x200, END_REASON_TICK_LIMIT).unwrap();
        }

        // Exact header bytes.
        assert_eq!(&out[0..8], b"HSIM1\0\0\0");
        assert_eq!(u32_at(&out, 8), 1);
        assert_eq!(u32_at(&out, 12), 64);
        assert_eq!(u32_at(&out, 16), 14);

        // Exact frame bytes.
        let f0 = 20;
        assert_eq!(u32_at(&out, f0), FRAME_MAGIC);
        assert_eq!(&out[f0..f0 + 4], b"FSIM");
        assert_eq!(u32_at(&out, f0 + 4), 0);
        assert_eq!(u32_at(&out, f0 + 8), 0xFFFF_FFFF);
        assert_eq!(u32_at(&out, f0 + 12), 0);
        assert_eq!(u32_at(&out, f0 + 16), 1);
        assert_eq!(&out[f0 + 20..f0 + 20 + 64], &units0[..]);

        let f1 = f0 + 20 + 64;
        assert_eq!(u32_at(&out, f1), FRAME_MAGIC);
        assert_eq!(u32_at(&out, f1 + 4), 0x100);
        assert_eq!(u32_at(&out, f1 + 8), 0x030B_00E9);
        assert_eq!(u32_at(&out, f1 + 12), 1);
        assert_eq!(u32_at(&out, f1 + 16), 2);
        assert_eq!(&out[f1 + 20..f1 + 20 + 128], &units1[..]);

        let end = f1 + 20 + 128;
        assert_eq!(out.len(), end + 12);
        assert_eq!(&out[end..end + 4], b"FEND");
        assert_eq!(u32_at(&out, end), END_MAGIC);
        assert_eq!(u32_at(&out, end + 4), 0x200);
        assert_eq!(u32_at(&out, end + 8), END_REASON_TICK_LIMIT);

        // Reader yields the same frames and trailer.
        let mut reader = HsimReader::new(io::Cursor::new(out)).unwrap();
        assert_eq!(
            reader.header(),
            HsimHeader {
                version: 1,
                record_size: 64,
                variant: 14
            }
        );
        let frame0 = reader.next_frame().unwrap().unwrap();
        assert_eq!(frame0.time, 0);
        assert_eq!(frame0.loop_index(), 0);
        assert_eq!(frame0.checksum, 0xFFFF_FFFF);
        assert!(!frame0.desync());
        assert_eq!(frame0.units, units0);
        assert_eq!(frame0.records().unwrap(), vec![r0]);
        let frame1 = reader.next_frame().unwrap().unwrap();
        assert_eq!(frame1.loop_index(), 1);
        assert!(frame1.desync());
        assert_eq!(frame1.records().unwrap(), vec![r0, r1]);
        assert_eq!(
            reader.next_record().unwrap(),
            Some(HsimRecord::End(EndRecord {
                time: 0x200,
                reason: END_REASON_TICK_LIMIT
            }))
        );
        assert_eq!(reader.end_record().unwrap().loop_index(), 2);
        assert_eq!(reader.next_record().unwrap(), None);
    }

    #[test]
    fn writer_checks_units_length_and_finish_once() {
        let mut writer = HsimWriter::new(Vec::new(), 14).unwrap();
        let err = writer.push_frame(0, 0, 0, &[0u8; 63]).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidInput);
        writer.push_frame(0, 0, 0, &[]).unwrap();
        writer.set_end_reason(END_REASON_REPLAY_ENDED);
        writer.finish().unwrap();
        assert!(writer.is_finished());
        assert_eq!(
            writer.finish().unwrap_err().kind(),
            io::ErrorKind::InvalidInput
        );
        assert_eq!(
            writer.push_frame(0, 0, 0, &[]).unwrap_err().kind(),
            io::ErrorKind::InvalidInput
        );
        let bytes = writer.into_inner();
        assert_eq!(u32_at(&bytes, bytes.len() - 8), 0);
        assert_eq!(u32_at(&bytes, bytes.len() - 4), END_REASON_REPLAY_ENDED);
    }

    #[test]
    fn reader_accepts_stream_without_fend_and_rejects_truncation() {
        let mut body = HsimHeader::new(14).to_bytes().to_vec();
        body.extend_from_slice(&FRAME_MAGIC.to_le_bytes());
        body.extend_from_slice(&0u32.to_le_bytes());
        body.extend_from_slice(&1u32.to_le_bytes());
        body.extend_from_slice(&0u32.to_le_bytes());
        body.extend_from_slice(&0u32.to_le_bytes());
        let mut reader = HsimReader::new(io::Cursor::new(body.clone())).unwrap();
        let frame = reader.next_frame().unwrap().unwrap();
        assert_eq!(frame.time, 0);
        assert!(reader.next_frame().unwrap().is_none());
        assert!(reader.end_record().is_none());

        let mut bad_magic = body.clone();
        bad_magic[20..24].copy_from_slice(b"NOPE");
        let mut reader = HsimReader::new(io::Cursor::new(bad_magic)).unwrap();
        assert!(reader.next_record().is_err());

        let truncated = &body[..body.len() - 1];
        let mut reader = HsimReader::new(io::Cursor::new(truncated.to_vec())).unwrap();
        assert!(reader.next_frame().is_err());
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
