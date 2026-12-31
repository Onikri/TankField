use crate::{
    BlteError, BlteReader, CascKey, DirectCascError, DirectCascStorage, EncodedReader,
    EncodingEntry, EncodingError, EncodingTable, IndexedFile, MndxError, MndxHeader,
};
use std::{fmt, path::Path};

pub struct ResolvedAsset {
    pub content_key: CascKey,
    pub encoding: EncodingEntry,
    pub location: IndexedFile,
    pub reader: BlteReader<EncodedReader>,
}

pub struct AssetResolver {
    casc: DirectCascStorage,
    encoding: EncodingTable<BlteReader<EncodedReader>>,
}

impl AssetResolver {
    pub fn open(game_root: impl AsRef<Path>, build_key: &str) -> Result<Self, ResolverError> {
        let casc = DirectCascStorage::open(game_root, build_key).map_err(ResolverError::Casc)?;
        let encoded = casc.open_encoding_table().map_err(ResolverError::Casc)?;
        let decoded = BlteReader::new(encoded).map_err(ResolverError::Blte)?;
        let encoding = EncodingTable::new(decoded).map_err(ResolverError::Encoding)?;
        Ok(Self { casc, encoding })
    }

    pub fn casc(&self) -> &DirectCascStorage {
        &self.casc
    }

    pub fn encoding_page_count(&self) -> usize {
        self.encoding.content_page_count()
    }

    pub fn resident_directory_bytes(&self) -> usize {
        self.encoding.resident_directory_bytes()
    }

    pub fn open_content(&mut self, content_key: CascKey) -> Result<ResolvedAsset, ResolverError> {
        let encoding = self
            .encoding
            .lookup(content_key)
            .map_err(ResolverError::Encoding)?
            .ok_or(ResolverError::MissingContentKey(content_key))?;
        let encoded = self
            .casc
            .open_encoded(&encoding.encoding_key)
            .map_err(ResolverError::Casc)?;
        let location = encoded.location();
        let reader = BlteReader::new(encoded).map_err(ResolverError::Blte)?;
        if reader.len() != encoding.decoded_size {
            return Err(ResolverError::DecodedSizeMismatch {
                content_key,
                expected: encoding.decoded_size,
                actual: reader.len(),
            });
        }
        Ok(ResolvedAsset {
            content_key,
            encoding,
            location,
            reader,
        })
    }

    pub fn root_header(&mut self) -> Result<MndxHeader, ResolverError> {
        let root_key = self.casc.build().root_key;
        let mut root = self.open_content(root_key)?;
        MndxHeader::read(&mut root.reader).map_err(ResolverError::Mndx)
    }
}

#[derive(Debug)]
pub enum ResolverError {
    Casc(DirectCascError),
    Blte(BlteError),
    Encoding(EncodingError),
    Mndx(MndxError),
    MissingContentKey(CascKey),
    DecodedSizeMismatch {
        content_key: CascKey,
        expected: u64,
        actual: u64,
    },
}

impl fmt::Display for ResolverError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Casc(error) => error.fmt(formatter),
            Self::Blte(error) => error.fmt(formatter),
            Self::Encoding(error) => error.fmt(formatter),
            Self::Mndx(error) => error.fmt(formatter),
            Self::MissingContentKey(key) => {
                write!(formatter, "content key {key} отсутствует в encoding")
            }
            Self::DecodedSizeMismatch {
                content_key,
                expected,
                actual,
            } => write!(
                formatter,
                "размер ресурса {content_key} не совпадает: ожидалось {expected}, получено {actual}"
            ),
        }
    }
}

impl std::error::Error for ResolverError {}
