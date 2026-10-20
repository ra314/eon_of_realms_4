//! Age advancement records (REQUIREMENTS.md §3.2).

use super::Age;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgeAdvanceRecord {
    pub from: Age,
    /// Techs researched from the current age (`min_age == from`) needed to advance.
    pub techs_required: u8,
    /// Never discounted.
    pub cost_food: u32,
    pub cost_gold: u32,
}
