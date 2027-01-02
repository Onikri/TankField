//! Safe, streaming access to CASC files by their original logical game path.
//!
//! CascLib owns only archive metadata and live file handles. Asset payloads are
//! read on demand from the installed `data.###` segments and are never copied
//! into an unpacked mirror.

use crate::{AssetPath, AssetStorage, Blob};
use std::os::windows::ffi::OsStrExt;
use std::{
    ffi::{c_char, c_void, CStr, CString},
    fmt, io,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    ptr,
};

type CascHandle = *mut c_void;

const CASC_LOCALE_ALL: u32 = 0xffff_ffff;
const CASC_OPEN_BY_NAME: u32 = 0;
const FILE_BEGIN: u32 = 0;
const FILE_CURRENT: u32 = 1;
const FILE_END: u32 = 2;
const MAX_PATH: usize = 260;
const CASC_NAME_FULL: u32 = 0;

#[repr(C)]
struct CascFindData {
    file_name: [c_char; MAX_PATH],
    content_key: [u8; 16],
    encoded_key: [u8; 16],
    tag_bit_mask: u64,
    file_size: u64,
    plain_name: *mut c_char,
    file_data_id: u32,
    locale_flags: u32,
    content_flags: u32,
    span_count: u32,
    available_bits: u32,
    name_type: u32,
}

#[derive(Debug, Clone)]
pub struct CascFileRecord {
    pub logical_path: AssetPath,
    pub content_key: [u8; 16],
    pub encoded_key: [u8; 16],
    pub file_size: u64,
    pub locale_flags: u32,
    pub content_flags: u32,
    pub available: bool,
}

extern "system" {
    fn CascOpenStorage(parameters: *const u16, locale_mask: u32, storage: *mut CascHandle) -> bool;
    fn CascCloseStorage(storage: CascHandle) -> bool;
    fn CascOpenFile(
        storage: CascHandle,
        file_name: *const c_void,
        locale_flags: u32,
        open_flags: u32,
        file: *mut CascHandle,
    ) -> bool;
    fn CascGetFileSize64(file: CascHandle, file_size: *mut u64) -> bool;
    fn CascSetFilePointer64(
        file: CascHandle,
        distance: i64,
        new_position: *mut u64,
        move_method: u32,
    ) -> bool;
    fn CascReadFile(
        file: CascHandle,
        buffer: *mut c_void,
        bytes_to_read: u32,
        bytes_read: *mut u32,
    ) -> bool;
    fn CascCloseFile(file: CascHandle) -> bool;
    fn CascFindFirstFile(
        storage: CascHandle,
        mask: *const c_char,
        find_data: *mut CascFindData,
        list_file: *const u16,
    ) -> CascHandle;
    fn CascFindNextFile(find: CascHandle, find_data: *mut CascFindData) -> bool;
    fn CascFindClose(find: CascHandle) -> bool;
    fn GetCascError() -> u32;
}

pub struct LogicalCascStorage {
    handle: CascHandle,
    root: PathBuf,
}

impl LogicalCascStorage {
    pub fn open(root: impl AsRef<Path>) -> Result<Self, CascLibError> {
        let root = root.as_ref();
        let mut wide = root.as_os_str().encode_wide().collect::<Vec<_>>();
        wide.push(0);
        let mut handle = ptr::null_mut();
        let opened = unsafe { CascOpenStorage(wide.as_ptr(), CASC_LOCALE_ALL, &mut handle) };
        if !opened || handle.is_null() {
            return Err(CascLibError::Native {
                operation: "CascOpenStorage",
                code: last_error(),
            });
        }
        Ok(Self {
            handle,
            root: root.to_path_buf(),
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn open_file(&self, logical_path: &str) -> Result<LogicalCascFile, CascLibError> {
        let normalized = logical_path.replace('/', "\\");
        let path = CString::new(normalized).map_err(|_| CascLibError::InteriorNul)?;
        let mut handle = ptr::null_mut();
        let opened = unsafe {
            CascOpenFile(
                self.handle,
                path.as_ptr().cast(),
                CASC_LOCALE_ALL,
                CASC_OPEN_BY_NAME,
                &mut handle,
            )
        };
        if !opened || handle.is_null() {
            return Err(CascLibError::Native {
                operation: "CascOpenFile",
                code: last_error(),
            });
        }
        let mut len = 0_u64;
        if !unsafe { CascGetFileSize64(handle, &mut len) } {
            unsafe {
                CascCloseFile(handle);
            }
            return Err(CascLibError::Native {
                operation: "CascGetFileSize64",
                code: last_error(),
            });
        }
        Ok(LogicalCascFile {
            handle,
            len,
            position: 0,
        })
    }

    pub fn enumerate(&self) -> Result<Vec<CascFileRecord>, CascLibError> {
        let mask = CString::new("*").expect("static mask");
        let mut data: CascFindData = unsafe { std::mem::zeroed() };
        let find = unsafe { CascFindFirstFile(self.handle, mask.as_ptr(), &mut data, ptr::null()) };
        if find.is_null() || find as isize == -1 {
            return Err(CascLibError::Native {
                operation: "CascFindFirstFile",
                code: last_error(),
            });
        }
        let mut records = Vec::new();
        loop {
            if data.name_type == CASC_NAME_FULL {
                let name = unsafe { CStr::from_ptr(data.file_name.as_ptr()) }.to_string_lossy();
                if let Ok(logical_path) = AssetPath::new(name.as_ref()) {
                    records.push(CascFileRecord {
                        logical_path,
                        content_key: data.content_key,
                        encoded_key: data.encoded_key,
                        file_size: data.file_size,
                        locale_flags: data.locale_flags,
                        content_flags: data.content_flags,
                        available: data.available_bits & 1 != 0,
                    });
                }
            }
            if !unsafe { CascFindNextFile(find, &mut data) } {
                break;
            }
        }
        unsafe {
            CascFindClose(find);
        }
        records.sort_unstable_by(|left, right| left.logical_path.cmp(&right.logical_path));
        records.dedup_by(|left, right| left.logical_path == right.logical_path);
        Ok(records)
    }

    pub(crate) fn open_with_content_key(
        &self,
        path: &AssetPath,
        content_key: [u8; 16],
    ) -> Result<Blob, CascLibError> {
        let mut file = self.open_file(&path.casc_name())?;
        let capacity =
            usize::try_from(file.len).map_err(|_| CascLibError::AssetTooLarge(file.len))?;
        let mut bytes = Vec::with_capacity(capacity);
        file.read_to_end(&mut bytes).map_err(CascLibError::Io)?;
        Ok(Blob::from_casc_content_key(bytes, content_key))
    }
}

impl AssetStorage for LogicalCascStorage {
    type Error = CascLibError;

    fn open(&self, path: &AssetPath) -> Result<Blob, Self::Error> {
        let mut file = self.open_file(&path.casc_name())?;
        let capacity =
            usize::try_from(file.len).map_err(|_| CascLibError::AssetTooLarge(file.len))?;
        let mut bytes = Vec::with_capacity(capacity);
        file.read_to_end(&mut bytes).map_err(CascLibError::Io)?;
        Ok(Blob::from_vec(bytes))
    }
}

impl Drop for LogicalCascStorage {
    fn drop(&mut self) {
        if !self.handle.is_null() {
            unsafe {
                CascCloseStorage(self.handle);
            }
        }
    }
}

pub struct LogicalCascFile {
    handle: CascHandle,
    len: u64,
    position: u64,
}

impl LogicalCascFile {
    pub fn len(&self) -> u64 {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}

impl Read for LogicalCascFile {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if buffer.is_empty() || self.position >= self.len {
            return Ok(0);
        }
        let requested = buffer
            .len()
            .min(u32::MAX as usize)
            .min((self.len - self.position) as usize) as u32;
        let mut read = 0_u32;
        let ok = unsafe {
            CascReadFile(
                self.handle,
                buffer.as_mut_ptr().cast(),
                requested,
                &mut read,
            )
        };
        if !ok {
            return Err(io::Error::other(CascLibError::Native {
                operation: "CascReadFile",
                code: last_error(),
            }));
        }
        self.position = self.position.saturating_add(read as u64);
        Ok(read as usize)
    }
}

impl Seek for LogicalCascFile {
    fn seek(&mut self, position: SeekFrom) -> io::Result<u64> {
        let (distance, method) = match position {
            SeekFrom::Start(offset) => (
                i64::try_from(offset).map_err(|_| {
                    io::Error::new(io::ErrorKind::InvalidInput, "CASC offset exceeds i64")
                })?,
                FILE_BEGIN,
            ),
            SeekFrom::Current(offset) => (offset, FILE_CURRENT),
            SeekFrom::End(offset) => (offset, FILE_END),
        };
        let mut new_position = 0_u64;
        let ok = unsafe { CascSetFilePointer64(self.handle, distance, &mut new_position, method) };
        if !ok {
            return Err(io::Error::other(CascLibError::Native {
                operation: "CascSetFilePointer64",
                code: last_error(),
            }));
        }
        self.position = new_position;
        Ok(new_position)
    }
}

impl Drop for LogicalCascFile {
    fn drop(&mut self) {
        if !self.handle.is_null() {
            unsafe {
                CascCloseFile(self.handle);
            }
        }
    }
}

#[derive(Debug)]
pub enum CascLibError {
    InteriorNul,
    AssetTooLarge(u64),
    Io(io::Error),
    Native { operation: &'static str, code: u32 },
}

impl fmt::Display for CascLibError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InteriorNul => formatter.write_str("логический CASC-путь содержит NUL"),
            Self::AssetTooLarge(bytes) => write!(
                formatter,
                "ассет размером {bytes} байт не помещается в память"
            ),
            Self::Io(error) => error.fmt(formatter),
            Self::Native { operation, code } => {
                write!(
                    formatter,
                    "{operation} завершился ошибкой Windows/CASC {code}"
                )
            }
        }
    }
}

unsafe impl Send for CascLibError {}
unsafe impl Sync for CascLibError {}

impl std::error::Error for CascLibError {}

fn last_error() -> u32 {
    unsafe { GetCascError() }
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
