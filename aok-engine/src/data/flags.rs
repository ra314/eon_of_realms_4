use serde::de::{Deserialize, Deserializer};
use serde::ser::{Serialize, SerializeSeq, Serializer};
use std::fmt;
use std::marker::PhantomData;

/// An enum usable as a member of a `FlagSet`. Every enum has at most 32 variants.
pub trait Flag: Copy + 'static {
    const ALL: &'static [Self];
    fn bit(self) -> u32;
}

/// A set of flags stored as a bitmask, written in RON as a list: `[PLAINS_CHARGE, SCOUT]`.
pub struct FlagSet<F> {
    bits: u32,
    _flag: PhantomData<F>,
}

impl<F: Flag> FlagSet<F> {
    pub const EMPTY: Self = Self {
        bits: 0,
        _flag: PhantomData,
    };

    pub fn contains(&self, flag: F) -> bool {
        self.bits & flag.bit() != 0
    }

    pub fn insert(&mut self, flag: F) {
        self.bits |= flag.bit();
    }

    pub fn is_empty(&self) -> bool {
        self.bits == 0
    }

    /// True if every flag in `other` is also in `self`.
    pub fn contains_all(&self, other: Self) -> bool {
        self.bits & other.bits == other.bits
    }

    pub fn iter(&self) -> impl Iterator<Item = F> + '_ {
        F::ALL.iter().copied().filter(|f| self.contains(*f))
    }
}

impl<F: Flag> FromIterator<F> for FlagSet<F> {
    fn from_iter<I: IntoIterator<Item = F>>(iter: I) -> Self {
        let mut set = Self::EMPTY;
        for flag in iter {
            set.insert(flag);
        }
        set
    }
}

impl<F: Flag, const N: usize> From<[F; N]> for FlagSet<F> {
    fn from(flags: [F; N]) -> Self {
        flags.into_iter().collect()
    }
}

// Manual impls: derives would wrongly require `F: Clone` etc. through `PhantomData`.
impl<F> Clone for FlagSet<F> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<F> Copy for FlagSet<F> {}

impl<F> PartialEq for FlagSet<F> {
    fn eq(&self, other: &Self) -> bool {
        self.bits == other.bits
    }
}

impl<F> Eq for FlagSet<F> {}

impl<F: Flag> Default for FlagSet<F> {
    fn default() -> Self {
        Self::EMPTY
    }
}

impl<F: Flag + fmt::Debug> fmt::Debug for FlagSet<F> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}

impl<F: Flag + Serialize> Serialize for FlagSet<F> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut seq = serializer.serialize_seq(None)?;
        for flag in self.iter() {
            seq.serialize_element(&flag)?;
        }
        seq.end()
    }
}

impl<'de, F: Flag + Deserialize<'de>> Deserialize<'de> for FlagSet<F> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Ok(Vec::<F>::deserialize(deserializer)?.into_iter().collect())
    }
}

#[cfg(test)]
mod tests {
    use crate::data::{Age, AgeSet};

    #[test]
    fn round_trips_through_ron_as_a_list() {
        let set = AgeSet::from([Age::Castle, Age::Feudal]);
        let text = ron::to_string(&set).unwrap();
        assert_eq!(text, "[Feudal,Castle]");
        assert_eq!(ron::from_str::<AgeSet>(&text).unwrap(), set);
    }
}
