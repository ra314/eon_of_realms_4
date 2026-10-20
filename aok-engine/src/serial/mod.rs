//! Save encoding (ARCHITECTURE.md §10): `bincode`, with a format version in front of every
//! blob. Saves must be byte-stable: the same state always encodes to the same bytes.

use serde::Serialize;
use serde::de::DeserializeOwned;

/// Bumped whenever a serialized type changes shape. Migration is to be defined before the first
/// public release (ARCHITECTURE.md §10.1).
pub const FORMAT_VERSION: u32 = 1;

#[derive(Debug, thiserror::Error)]
pub enum SaveError {
    #[error("save format {found}, this build reads {FORMAT_VERSION}")]
    Version { found: u32 },
    #[error("corrupt save: {0}")]
    Decode(#[from] bincode::Error),
}

pub fn encode<T: Serialize>(value: &T) -> Vec<u8> {
    bincode::serialize(&(FORMAT_VERSION, value)).expect("in-memory bincode encoding cannot fail")
}

pub fn decode<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, SaveError> {
    let found: u32 = bincode::deserialize(bytes)?;
    if found != FORMAT_VERSION {
        return Err(SaveError::Version { found });
    }
    let (_, value): (u32, T) = bincode::deserialize(bytes)?;
    Ok(value)
}
