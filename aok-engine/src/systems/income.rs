//! Turn income and the unit cap (REQUIREMENTS.md §5.7, §5.8, §6.2, §10.2, ARCHITECTURE.md §8.5).

use crate::data::GameData;
use crate::data::building::BuildingKind;
use crate::data::civ::ResourceBonus;
use crate::data::tech::{IncomeTarget, TechEffect};
use crate::state::{BuildingId, GameState, PlayerId};
use serde::{Deserialize, Serialize};

/// Gold per relic in an own working Church, before ILLUMINATION (DIVERGENCE §18 #10; the
/// original pays 100).
pub const RELIC_GOLD: u32 = 200;
const UNIT_CAP_MIN: i64 = 7;
const UNIT_CAP_MAX: i64 = 40;
const UNIT_CAP_MAX_FOUR_PLAYERS: i64 = 30;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TurnIncome {
    pub food: u32,
    pub gold: u32,
    /// Per building, then relics, for the message log.
    pub sources: Vec<IncomeSource>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum IncomeSource {
    Building {
        id: BuildingId,
        kind: BuildingKind,
        food: u32,
        gold: u32,
    },
    Relics {
        count: u32,
        gold: u32,
    },
    /// The AI income cheat, as applied to each resource (REQUIREMENTS.md §13.3).
    AiBonus {
        food: i32,
        gold: i32,
    },
}

/// What `player` earns at the start of its turn now.
pub fn calculate_turn_income(state: &GameState, data: &GameData, player: PlayerId) -> TurnIncome {
    let p = state.player(player);
    let effects: Vec<&TechEffect> = p
        .researched_techs
        .iter()
        .filter_map(|t| data.techs.get(t))
        .flat_map(|t| &t.effects)
        .collect();
    let pct_for = |target: &IncomeTarget| -> u32 {
        effects
            .iter()
            .filter_map(|e| match e {
                TechEffect::IncomePct { target: t, pct } if t == target => Some(*pct),
                _ => None,
            })
            .sum::<i32>()
            .max(0) as u32
    };
    let civ_bonus = state
        .config
        .civ_specials
        .then(|| data.civs[&p.civ].resource_bonus);
    let food_pct = pct_for(&IncomeTarget::AllFood)
        + match civ_bonus {
            Some(ResourceBonus::FoodIncomePct { pct }) => pct.max(0) as u32,
            _ => 0,
        };
    let gold_pct = pct_for(&IncomeTarget::AllGold)
        + match civ_bonus {
            Some(ResourceBonus::GoldIncomePct { pct }) => pct.max(0) as u32,
            _ => 0,
        };

    let mut income = TurnIncome::default();
    for b in state
        .buildings
        .values()
        .filter(|b| b.owner == player && b.is_working())
    {
        let rec = &data.buildings[&b.kind];
        if rec.food_income == 0 && rec.gold_income == 0 {
            continue;
        }
        let type_pct = pct_for(&IncomeTarget::Building(b.kind));
        let food = building_income(rec.food_income, type_pct, food_pct, b.hp);
        let gold = building_income(rec.gold_income, type_pct, gold_pct, b.hp);
        income.food += food;
        income.gold += gold;
        income.sources.push(IncomeSource::Building {
            id: b.id,
            kind: b.kind,
            food,
            gold,
        });
    }

    let relics = state
        .buildings
        .values()
        .filter(|b| {
            b.owner == player && b.kind == BuildingKind::Church && b.is_working() && b.has_relic
        })
        .count() as u32;
    if relics > 0 {
        let per = RELIC_GOLD + RELIC_GOLD * pct_for(&IncomeTarget::Relics) / 100;
        let gold = round_up_to_5(per * relics);
        income.gold += gold;
        income.sources.push(IncomeSource::Relics {
            count: relics,
            gold,
        });
    }
    let bonus = i64::from(
        state.config.player_configs[player.index()]
            .effective_ai_cheats()
            .income_bonus,
    );
    if bonus != 0 {
        let apply = |v: &mut u32| {
            let new = (i64::from(*v) + bonus).max(0) as u32;
            let delta = i64::from(new) - i64::from(*v);
            *v = new;
            delta as i32
        };
        let food = apply(&mut income.food);
        let gold = apply(&mut income.gold);
        income.sources.push(IncomeSource::AiBonus { food, gold });
    }
    income
}

/// One building's income in one resource (REQUIREMENTS.md §5.8): building-type %, then
/// resource %, each floored; then scaled by HP, floored; then rounded up to a multiple of 5.
fn building_income(base: u32, type_pct: u32, resource_pct: u32, hp: u32) -> u32 {
    if base == 0 {
        return 0;
    }
    let b = base + base * type_pct / 100;
    let b = b + b * resource_pct / 100;
    round_up_to_5(b * hp.min(100) / 100)
}

fn round_up_to_5(v: u32) -> u32 {
    v.div_ceil(5) * 5
}

/// `clamp(7 + trunc((income − 600) / 125) + cheat, 7, 40)`, or 30 in a 4-player game, where
/// income is food + gold per turn (REQUIREMENTS.md §5.7) and cheat the player's AI unit cap
/// bonus (§13.3).
pub fn unit_cap(state: &GameState, player: PlayerId, income: &TurnIncome) -> u32 {
    let max = if state.config.player_configs.len() == 4 {
        UNIT_CAP_MAX_FOUR_PLAYERS
    } else {
        UNIT_CAP_MAX
    };
    let total = i64::from(income.food) + i64::from(income.gold);
    let cheat = i64::from(
        state.config.player_configs[player.index()]
            .effective_ai_cheats()
            .unit_cap_bonus,
    );
    (UNIT_CAP_MIN + (total - 600) / 125 + cheat).clamp(UNIT_CAP_MIN, max) as u32
}
