//! Save encoding (ARCHITECTURE.md §10): `bincode`, with a format version in front of every
//! blob. Saves must be byte-stable: the same state always encodes to the same bytes.

use serde::Serialize;
use serde::de::DeserializeOwned;

/// Bumped whenever a serialized type changes shape. Migration is to be defined before the first
/// public release (ARCHITECTURE.md §10.1).
pub const FORMAT_VERSION: u32 = 5;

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
    match bincode::deserialize::<(u32, T)>(bytes) {
        Ok((_, value)) => Ok(value),
        // Format 5 before players could choose their start (2026-11-21): no `start_position`
        // in `PlayerConfig`. Read as written, every player drawing a start, as they did.
        Err(e) => {
            NO_START_POSITION.set(true);
            let old = bincode::deserialize::<(u32, T)>(bytes);
            NO_START_POSITION.set(false);
            old.map(|(_, v)| v).map_err(|_| SaveError::Decode(e))
        }
    }
}

thread_local! {
    /// Set while `decode` reads a save from before `PlayerConfig::start_position`.
    static NO_START_POSITION: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// `PlayerConfig::start_position`: absent (None, nothing read) in saves from before it.
pub(crate) fn start_position<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<Option<u8>, D::Error> {
    use serde::Deserialize;
    if NO_START_POSITION.get() {
        return Ok(None);
    }
    Option::<u8>::deserialize(d)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::{Deserialize, Serialize};

    #[derive(Serialize)]
    struct Before {
        team: u8,
        next: u32,
    }

    #[derive(Debug, PartialEq, Deserialize)]
    struct After {
        team: u8,
        #[serde(default, deserialize_with = "start_position")]
        start: Option<u8>,
        next: u32,
    }

    /// A blob from before `start_position` reads with no start chosen; a new one as written.
    #[test]
    fn saves_from_before_start_positions_still_decode() {
        let old = encode(&vec![
            Before { team: 1, next: 7 },
            Before { team: 0, next: 9 },
        ]);
        let got: Vec<After> = decode(&old).unwrap();
        assert_eq!(
            got,
            vec![
                After {
                    team: 1,
                    start: None,
                    next: 7
                },
                After {
                    team: 0,
                    start: None,
                    next: 9
                }
            ]
        );
        let new = encode(&(1u8, Some(2u8), 7u32));
        let got: After = decode(&new).unwrap();
        assert_eq!(got.start, Some(2));
    }
}
