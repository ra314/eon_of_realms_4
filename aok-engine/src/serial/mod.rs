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
    // Older shapes of format 5, newest first:
    // - before mission scripts (2026-12-06): no `MissionProgress::script`, `MissionRules::script`
    //   or the `SeatRules` age, techs and switches; read as empty;
    // - before Fog remembered taken Goats, Coins and Ruins (2026-11-29): no
    //   `MapState::taken_unseen`; read as empty;
    // - before players could choose their start (2026-11-21): no `start_position` in
    //   `PlayerConfig`; read as None, every player drawing a start, as they did.
    let mut first = None;
    let shapes = [
        (false, false, false),
        (true, false, false),
        (true, true, false),
        (true, true, true),
    ];
    for (no_scripts, no_taken, no_start) in shapes {
        NO_SCRIPTS.set(no_scripts);
        NO_TAKEN_UNSEEN.set(no_taken);
        NO_START_POSITION.set(no_start);
        let r = bincode::deserialize::<(u32, T)>(bytes);
        NO_SCRIPTS.set(false);
        NO_TAKEN_UNSEEN.set(false);
        NO_START_POSITION.set(false);
        match r {
            Ok((_, value)) => return Ok(value),
            Err(e) => {
                first.get_or_insert(e);
            }
        }
    }
    Err(SaveError::Decode(first.expect("tried")))
}

thread_local! {
    /// Set while `decode` reads a save from before mission scripts.
    static NO_SCRIPTS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Set while `decode` reads a save from before `PlayerConfig::start_position`.
    static NO_START_POSITION: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Set while `decode` reads a save from before `MapState::taken_unseen`.
    static NO_TAKEN_UNSEEN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// `MapState::taken_unseen`: empty in saves from before it.
pub(crate) fn taken_unseen<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<
    std::collections::BTreeMap<crate::data::map::TilePos, crate::state::map_state::TakenUnseen>,
    D::Error,
> {
    use serde::Deserialize;
    if NO_TAKEN_UNSEEN.get() {
        return Ok(Default::default());
    }
    Deserialize::deserialize(d)
}

/// The fields mission scripts added (`crate::script`): absent, so default, in saves from before.
pub(crate) fn before_scripts<'de, D, T>(d: D) -> Result<T, D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::Deserialize<'de> + Default,
{
    if NO_SCRIPTS.get() {
        return Ok(T::default());
    }
    T::deserialize(d)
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
