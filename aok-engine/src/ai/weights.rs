//! The AI's tunable numbers (ARCHITECTURE.md §14.8): one `AiWeights` per personality and one
//! `AiSearch` per difficulty, from `data/ai/*.ron`. No AI decision uses a constant written in
//! code, so tuning (§14.10) only ever writes these files.

use super::features::Feature;
use crate::data::unit::Ability;
use crate::state::{AiPersonality, Difficulty};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AiWeights {
    /// The evaluation's weight per feature (§14.7); a missing feature weighs 0.
    pub eval: BTreeMap<Feature, f32>,
    pub strategy: StrategyWeights,
}

/// The strategy and operations layers' priorities (§14.5, §14.6).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StrategyWeights {
    /// Villagers wanted per own Town Center, and in all.
    pub villagers_per_town: u8,
    pub max_villagers: u8,
    /// Town Centers wanted before the army comes first.
    pub towns_wanted: u8,
    /// Share of the spending money that goes to the army, in percent, once the economy is up.
    pub army_share_pct: u8,
    /// Attack once the own army is worth this many times the enemy army the AI knows of...
    pub attack_ratio: f32,
    /// ...and has at least this many combat units.
    pub min_attack_units: u8,
    /// Towers per Town Center.
    pub towers_per_town: u8,
    /// Food and gold kept back for an Age Up once it is in reach, in percent of its cost.
    pub age_up_reserve_pct: u8,
    /// Monks kept while relics lie on the map (one otherwise, to heal).
    pub max_monks: u8,
    /// Priority of a Castle as a build task (0: never). A Castle trains the civilization's
    /// unique units, is the strongest building, and keeps its owner in the game.
    pub castle_priority: u8,
    /// Priority of a Wonder when it wins the match (Wonder victory) and, at a third of it, as
    /// an income building when very rich (0: never).
    pub wonder_priority: u8,
    /// What each ability adds to a unit's fighting worth when choosing what to train, in
    /// percent (negative for drawbacks). Abilities against cavalry (`ANTI_CAVALRY`,
    /// `SCARES_HORSES`) count in proportion to the enemy's cavalry; `BUILDINGS_ONLY` only
    /// while not attacking. Missing abilities count 0.
    #[serde(default)]
    pub ability_worth: BTreeMap<Ability, f32>,
    /// Tactical bonus per tile of progress toward a unit's objective, per 100 of its worth.
    pub progress: f32,
    /// Worth bonus for a battle that kills its target, per 100 of the target's worth.
    pub kill_bonus: f32,
    /// How far and how hard the economy grows; the defaults are the original personalities'.
    #[serde(default)]
    pub expansion: ExpansionWeights,
}

/// The economy's reach and its limits (the Boomer personality loosens them).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ExpansionWeights {
    /// Resource tiles this close to an own Town Center are worth a Mill or Mine.
    pub work_radius: u8,
    /// Villagers are kept to at most the unit cap divided by this, and at least `villager_floor`
    /// may be wanted whatever the cap: the army needs the rest of the cap.
    pub villager_cap_div: u8,
    pub villager_floor: u8,
    /// Food and gold kept after a research, on top of the Age Up reserve, so building and
    /// training go on.
    pub research_buffer: u16,
    /// A later Town Center site's score loses this much per tile from home.
    pub town_distance_weight: u8,
    /// Priority of a Mill or Mine after the first (the first: 80 / 78) and of a Farm.
    pub mill_priority: u8,
    pub mine_priority: u8,
    pub farm_priority: u8,
    /// Each build task goes to the Villager that scores it best (nearest, as a rule), all
    /// Villagers at once, instead of to whichever Villager moves first.
    pub assign_builders: bool,
    /// Town buildings (Barracks, Blacksmith and the rest) wait until this many Mills, Mines and
    /// Farms stand, unless the AI is defending.
    pub eco_before_town: u8,
    /// A trade happens when one resource exceeds the other by this much after paying.
    pub trade_gap: u16,
    /// The spending planner: each turn, buy the build tasks the Villagers can reach this turn
    /// in order of payback (income per food and gold spent; other buildings after), trading
    /// the spare resource for the short one when that pays for the next one, and send
    /// Villagers left over toward the best sites for the next turn.
    pub planner: bool,
    /// No research at all below this income per turn (food plus gold).
    pub research_min_income: u16,
    /// The first Town Center site's score loses this much per tile from the units.
    pub first_town_distance_weight: u8,
}

impl Default for ExpansionWeights {
    fn default() -> Self {
        Self {
            work_radius: 7,
            villager_cap_div: 3,
            villager_floor: 3,
            research_buffer: 300,
            town_distance_weight: 2,
            mill_priority: 58,
            mine_priority: 62,
            farm_priority: 55,
            assign_builders: false,
            eco_before_town: 0,
            trade_gap: 800,
            planner: false,
            research_min_income: 0,
            first_town_distance_weight: 6,
        }
    }
}

/// How much and how well the AI searches (§14.8, §14.11).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AiSearch {
    /// Candidate actions simulated per unit, after pre-scoring.
    pub simulate_top: u16,
    /// Random noise on candidate scores, in percent of a unit's worth: a weaker player.
    pub noise_pct: u8,
    /// Chance, in percent, that each economic opportunity (a Villager's task, a building's
    /// training, the turn's research) is taken up: a weaker player is less diligent.
    pub effort_pct: u8,
}

#[derive(Clone, Debug)]
pub struct AiData {
    pub personalities: BTreeMap<AiPersonality, AiWeights>,
    pub difficulties: BTreeMap<Difficulty, AiSearch>,
}

#[derive(Debug, thiserror::Error)]
pub enum AiDataError {
    #[error("{file}: {source}")]
    Parse {
        file: &'static str,
        source: ron::error::SpannedError,
    },
    #[error("{0}: missing")]
    Missing(String),
}

impl AiData {
    /// The shipped weights.
    pub fn load() -> Result<Self, AiDataError> {
        Self::from_sources(
            include_str!("../../data/ai/personalities.ron"),
            include_str!("../../data/ai/difficulties.ron"),
        )
    }

    /// The shipped weights; panics if they do not load (tests and the runner).
    pub fn shipped() -> Self {
        Self::load().unwrap_or_else(|e| panic!("{e}"))
    }

    pub fn from_sources(personalities: &str, difficulties: &str) -> Result<Self, AiDataError> {
        let personalities: BTreeMap<AiPersonality, AiWeights> = ron::from_str(personalities)
            .map_err(|source| AiDataError::Parse {
                file: "personalities.ron",
                source,
            })?;
        let difficulties: BTreeMap<Difficulty, AiSearch> =
            ron::from_str(difficulties).map_err(|source| AiDataError::Parse {
                file: "difficulties.ron",
                source,
            })?;
        for p in [
            AiPersonality::Attila,
            AiPersonality::Turtle,
            AiPersonality::Ave,
            AiPersonality::Boomer,
        ] {
            if !personalities.contains_key(&p) {
                return Err(AiDataError::Missing(format!("{p:?}")));
            }
        }
        for d in [Difficulty::Easy, Difficulty::Medium, Difficulty::Hard] {
            if !difficulties.contains_key(&d) {
                return Err(AiDataError::Missing(format!("{d:?}")));
            }
        }
        Ok(Self {
            personalities,
            difficulties,
        })
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_shipped_weights_load() {
        if let Err(e) = super::AiData::load() {
            panic!("{e}");
        }
    }
}
