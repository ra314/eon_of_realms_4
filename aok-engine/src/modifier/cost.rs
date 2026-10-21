//! Every cost (REQUIREMENTS.md §6.4, ARCHITECTURE.md §7.4). All terms are flat and signed
//! (negative is a discount); each resource of the result is clamped at 0 (DIVERGENCE §18 #24).

use crate::data::building::BuildingKind;
use crate::data::civ::{CostModifierTarget, ResourceBonus};
use crate::data::tech::{CostTarget, TechEffect};
use crate::data::{GameData, ResourceCost, TechId, UnitKind};
use crate::state::{BuildingId, CostClass, GameState, PlayerId};

/// Gold surcharge on every Market hire, before MERCHANTS (REQUIREMENTS.md §5.9).
pub const MARKET_SURCHARGE_GOLD: i32 = 50;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CostKind {
    Build(BuildingKind),
    /// `building == Market` adds the Market surcharge.
    Train {
        building: BuildingKind,
        unit: UnitKind,
    },
    Research(TechId),
}

/// The price for `player` now. Age advancement is not a `CostKind`: it takes no modifiers
/// (`GameData::age_advance`).
pub fn effective_cost(
    state: &GameState,
    data: &GameData,
    player: PlayerId,
    kind: &CostKind,
) -> ResourceCost {
    let p = state.player(player);
    let civ = state.config.civ_specials.then(|| &data.civs[&p.civ]);
    let mut techs = p
        .researched_techs
        .iter()
        .filter_map(|t| data.techs.get(t))
        .flat_map(|t| &t.effects);
    let (mut food, mut gold);
    let class;
    match kind {
        CostKind::Build(b) => {
            let rec = &data.buildings[b];
            (food, gold) = (signed(rec.cost_food), signed(rec.cost_gold));
            class = CostClass::Purchase;
            for m in civ.iter().flat_map(|c| &c.cost_modifiers) {
                if m.target == CostModifierTarget::Building(*b) {
                    (food, gold) = (food + m.food_delta, gold + m.gold_delta);
                }
            }
            for e in techs {
                if let TechEffect::CostFlat {
                    target: CostTarget::Buildings(kinds),
                    food_delta,
                    gold_delta,
                } = e
                    && kinds.contains(b)
                {
                    (food, gold) = (food + food_delta, gold + gold_delta);
                }
            }
        }
        CostKind::Train { building, unit } => {
            let rec = &data.units[unit];
            (food, gold) = if rec.is_hero {
                let s = data.civs[&p.civ].hero_stats(p.age);
                (signed(s.cost_food), signed(s.cost_gold))
            } else {
                (signed(rec.cost_food), signed(rec.cost_gold))
            };
            class = CostClass::Purchase;
            for m in civ.iter().flat_map(|c| &c.cost_modifiers) {
                let hit = match &m.target {
                    CostModifierTarget::Unit(k) => k == unit,
                    CostModifierTarget::Type(t) => *t == rec.unit_type,
                    _ => false,
                };
                if hit {
                    (food, gold) = (food + m.food_delta, gold + m.gold_delta);
                }
            }
            let market = *building == BuildingKind::Market;
            if market {
                gold += MARKET_SURCHARGE_GOLD;
            }
            for e in techs.by_ref() {
                match e {
                    TechEffect::CostFlat {
                        target,
                        food_delta,
                        gold_delta,
                    } => {
                        let hit = match target {
                            CostTarget::Type(t) => *t == rec.unit_type,
                            CostTarget::Unit(k) => k == unit,
                            CostTarget::Buildings(_) => false,
                        };
                        if hit {
                            (food, gold) = (food + food_delta, gold + gold_delta);
                        }
                    }
                    TechEffect::MarketSurchargeDelta { gold: d } if market => gold += d,
                    _ => {}
                }
            }
        }
        CostKind::Research(tech) => {
            let rec = &data.techs[tech];
            (food, gold) = (signed(rec.cost_food), signed(rec.cost_gold));
            class = CostClass::Research;
            if let Some(c) = civ {
                if let ResourceBonus::ResearchCostFlat { delta } = c.resource_bonus {
                    (food, gold) = (food + delta, gold + delta);
                }
                for m in &c.cost_modifiers {
                    if m.target == CostModifierTarget::Tech(*tech) {
                        (food, gold) = (food + m.food_delta, gold + m.gold_delta);
                    }
                }
            }
        }
    }
    for m in p.turn_cost_mods.iter().filter(|m| m.applies_to == class) {
        if hero_on_own_town_center(state, player, m.hero) {
            (food, gold) = (food + m.food, gold + m.gold);
        }
    }
    ResourceCost {
        food: food.max(0) as u32,
        gold: gold.max(0) as u32,
    }
}

/// Repairing to full HP: `floor(build cost × missing HP / 100)` per resource, the build cost
/// being the player's current price (REQUIREMENTS.md §5.10).
pub fn repair_cost(
    state: &GameState,
    data: &GameData,
    player: PlayerId,
    building: BuildingId,
) -> ResourceCost {
    let b = &state.buildings[&building];
    let full = effective_cost(state, data, player, &CostKind::Build(b.kind));
    let missing = 100 - b.hp.min(100);
    ResourceCost {
        food: full.food * missing / 100,
        gold: full.gold * missing / 100,
    }
}

/// What demolishing `building` gives back per resource: `floor(hp × build_cost / 300)`, a third
/// of the current price at full health (REQUIREMENTS.md §5.11, `Building::Demolish`).
pub fn demolish_refund(
    state: &GameState,
    data: &GameData,
    player: PlayerId,
    building: BuildingId,
) -> ResourceCost {
    let b = &state.buildings[&building];
    let full = effective_cost(state, data, player, &CostKind::Build(b.kind));
    let hp = b.hp.min(100);
    ResourceCost {
        food: hp * full.food / 300,
        gold: hp * full.gold / 300,
    }
}

/// A hero-power discount applies only while its hero stands on its owner's live, completed Town
/// Center (REQUIREMENTS.md §8.1).
fn hero_on_own_town_center(
    state: &GameState,
    player: PlayerId,
    hero: crate::state::UnitId,
) -> bool {
    state
        .units
        .get(&hero)
        .and_then(|h| h.pos)
        .and_then(|pos| state.building_at(pos))
        .is_some_and(|b| {
            b.kind == BuildingKind::TownCenter && b.owner == player && b.hp > 0 && b.is_complete
        })
}

fn signed(v: u32) -> i32 {
    v as i32
}
