//! Effective ATK, DEF and range (REQUIREMENTS.md §9.1, §9.3–§9.5; the ROM's
//! `Combat::GetAttackBonusPct` / `GetDefenseBonusPct`, `ROM Findings/ALL.md` T1 claim 3 and T2).

use super::source::{ModifierSource, total_pct};
use crate::data::building::BuildingKind;
use crate::data::map::TilePos;
use crate::data::tech::{
    BuildingTargetPredicate, MatchupTarget, StatKind, TechEffect, UnitTargetPredicate,
};
use crate::data::terrain::{TerrainRecord, TerrainSpecial};
use crate::data::unit::{Ability, UnitRecord, UnitType};
use crate::data::{Age, GameData};
use crate::state::{AttackTarget, BuildingInstance, GameState, PlayerId, UnitId, UnitInstance};
use crate::systems::building::wall_def_pct;

const CHARGE_PCT: i32 = 33;
const SCARES_HORSES_PCT: i32 = 33;
const VOLLEY_PCT: i32 = 33;
const VOLLEY_MIN_HP: u32 = 50;
const WOODSMAN_PCT: i32 = 33;
const ANTI_CAVALRY_PCT: i32 = 83;
const CAUSES_FEAR_PCT: i32 = -25;
const VETERAN_PCT_PER_RIBBON: i32 = 15;
const TOWER_PCT: i32 = 25;

/// `stat × (100 + pct) / 100`, rounded half up, exactly as the original computes it in float32
/// (REQUIREMENTS.md §9.3). The only floating-point code in the engine: do not "simplify" it to
/// integer rounding, which differs at some .5 cases (base 50, +5% → 52, not 53).
#[allow(clippy::float_arithmetic)]
pub fn apply_pct(base: u32, pct: i32) -> u32 {
    let r = (100.0f32 + pct as f32) / 100.0f32;
    let v = r * base as f32;
    let d = f64::from(v) + 0.5;
    if d <= 0.0 { 0 } else { d as u32 }
}

/// Veteran ribbons: one per 3 battles (2 with SEASONED_VETERAN), at most 3 (§7.7).
pub fn ribbons(unit: &UnitInstance, rec: &UnitRecord) -> u8 {
    let per = if rec.abilities.contains(Ability::SeasonedVeteran) {
        2
    } else {
        3
    };
    (unit.battles_entered / per).min(3)
}

/// The striker's ATK % terms against `target` (`None`: target-dependent terms are left out).
/// `is_counter`: charges apply only to the initiating strike, and Woodsman tests the striker's
/// own tile instead of the target's.
pub fn atk_modifiers(
    state: &GameState,
    data: &GameData,
    striker: UnitId,
    target: Option<AttackTarget>,
    is_counter: bool,
) -> Vec<ModifierSource> {
    let s = &state.units[&striker];
    let srec = &data.units[&s.kind];
    let target = target.map(|t| Side::of(state, data, t));
    let mut out = Vec::new();

    // 1. Type advantage.
    if let Some(t) = &target {
        push(
            &mut out,
            ModifierSource::TypeAdvantage {
                pct: type_advantage(state, data, s.owner, srec, t),
            },
        );
    }

    // 2. Abilities.
    let ab = |a| srec.abilities.contains(a);
    if let Some(t) = &target {
        let target_unit = t.unit_rec();
        let tile = if is_counter {
            unit_terrain(state, data, s)
        } else {
            t.terrain()
        };
        let has = |a| target_unit.is_some_and(|r| r.abilities.contains(a));
        if !is_counter && target_unit.is_some() {
            for (charge, gate) in [
                (Ability::DesertCharge, TerrainSpecial::DesertChargeBonus),
                (Ability::PlainsCharge, TerrainSpecial::PlainsChargeBonus),
            ] {
                if ab(charge)
                    && !has(charge)
                    && t.terrain().is_some_and(|tr| tr.special.contains(gate))
                {
                    push(
                        &mut out,
                        ModifierSource::Ability {
                            ability: charge,
                            pct: CHARGE_PCT,
                        },
                    );
                }
            }
        }
        if ab(Ability::ScaresHorses) && has(Ability::PlainsCharge) {
            push(
                &mut out,
                ModifierSource::Ability {
                    ability: Ability::ScaresHorses,
                    pct: SCARES_HORSES_PCT,
                },
            );
        }
        if ab(Ability::Woodsman)
            && tile.is_some_and(|tr| tr.special.contains(TerrainSpecial::WoodsmanBonus))
        {
            push(
                &mut out,
                ModifierSource::Ability {
                    ability: Ability::Woodsman,
                    pct: WOODSMAN_PCT,
                },
            );
        }
        if ab(Ability::AntiCavalry) && target_unit.is_some_and(|r| r.unit_type == UnitType::Cav) {
            push(
                &mut out,
                ModifierSource::Ability {
                    ability: Ability::AntiCavalry,
                    pct: ANTI_CAVALRY_PCT,
                },
            );
        }
        if has(Ability::CausesFear) {
            push(
                &mut out,
                ModifierSource::Ability {
                    ability: Ability::CausesFear,
                    pct: CAUSES_FEAR_PCT,
                },
            );
        }
    }
    // Pre-battle HP: the stored value, not the battle-local one.
    if ab(Ability::Volley) && s.hp >= VOLLEY_MIN_HP {
        push(
            &mut out,
            ModifierSource::Ability {
                ability: Ability::Volley,
                pct: VOLLEY_PCT,
            },
        );
    }

    // 3. Research: unit ATK, plus ATK vs buildings when the target is a building.
    let owner_age = state.player(s.owner).age;
    for (tech, effect) in researched(state, data, s.owner) {
        let pct = match effect {
            TechEffect::UnitStatPct {
                target: pred,
                stat: StatKind::Atk,
                pct,
            } if unit_matches(pred, srec, owner_age) => *pct,
            TechEffect::AtkVsBuildingsPct { target: pred, pct }
                if target.as_ref().is_some_and(Side::is_building)
                    && unit_matches(pred, srec, owner_age) =>
            {
                *pct
            }
            _ => continue,
        };
        push(&mut out, ModifierSource::Tech { tech: *tech, pct });
    }

    // 4. Veteran.
    let r = ribbons(s, srec);
    push(
        &mut out,
        ModifierSource::Veteran {
            ribbons: r,
            pct: VETERAN_PCT_PER_RIBBON * i32::from(r),
        },
    );

    // 5–6. Hero power, positive only; a `vs` modifier only against a matching target.
    if let Some(m) = &s.stat_mod {
        let applies = match (&m.vs, &target) {
            (None, _) => true,
            (Some(vs), Some(t)) => t.matches(vs),
            (Some(_), None) => false,
        };
        if applies && m.atk_pct > 0 {
            push(&mut out, ModifierSource::HeroPower { pct: m.atk_pct });
        }
    }

    // 7. Garrison: a completed attack building under the striker, any owner, active or not.
    if state.config.garrison_bonus
        && let Some(b) = s
            .pos
            .and_then(|p| state.building_at(p))
            .filter(|b| b.is_complete)
    {
        let pct = i32::from(data.buildings[&b.kind].garrison_atk_pct);
        push(&mut out, ModifierSource::Garrison { pct });
    }

    // 8. Random-event omen.
    push(
        &mut out,
        ModifierSource::EventOmen {
            pct: state.player(s.owner).omen_pct,
        },
    );
    out
}

/// The defender's DEF % terms against `striker` (`None`: striker-dependent terms are left out).
pub fn def_modifiers(
    state: &GameState,
    data: &GameData,
    defender: AttackTarget,
    striker: Option<UnitId>,
) -> Vec<ModifierSource> {
    let striker = striker.map(|id| &state.units[&id]);
    let srec = striker.map(|s| &data.units[&s.kind]);
    // Against a striker that is not a combat unit, no DEF bonus at all.
    if srec.is_some_and(|r| !r.combat_unit) {
        return Vec::new();
    }
    let mut out = Vec::new();
    match defender {
        AttackTarget::Unit(id) => {
            let d = &state.units[&id];
            let drec = &data.units[&d.kind];

            if let Some(srec) = srec {
                let side = Side::Unit {
                    rec: srec,
                    terrain: None,
                };
                push(
                    &mut out,
                    ModifierSource::TypeAdvantage {
                        pct: type_advantage(state, data, d.owner, drec, &side),
                    },
                );
            }

            // Abilities: all need the opponent to be a unit.
            if let (Some(s), Some(srec)) = (striker, srec) {
                let ab = |a| drec.abilities.contains(a);
                if srec.abilities.contains(Ability::CausesFear) {
                    push(
                        &mut out,
                        ModifierSource::Ability {
                            ability: Ability::CausesFear,
                            pct: CAUSES_FEAR_PCT,
                        },
                    );
                }
                if ab(Ability::AntiCavalry) && srec.unit_type == UnitType::Cav {
                    push(
                        &mut out,
                        ModifierSource::Ability {
                            ability: Ability::AntiCavalry,
                            pct: ANTI_CAVALRY_PCT,
                        },
                    );
                }
                if ab(Ability::ScaresHorses) && srec.abilities.contains(Ability::PlainsCharge) {
                    push(
                        &mut out,
                        ModifierSource::Ability {
                            ability: Ability::ScaresHorses,
                            pct: SCARES_HORSES_PCT,
                        },
                    );
                }
                // The defending unit's tile: the opponent's when this unit belongs to the
                // active player (it is the attacker being countered), else its own.
                let tile = if d.owner == state.active_player {
                    unit_terrain(state, data, s)
                } else {
                    unit_terrain(state, data, d)
                };
                if ab(Ability::Woodsman)
                    && tile.is_some_and(|t| t.special.contains(TerrainSpecial::WoodsmanBonus))
                {
                    push(
                        &mut out,
                        ModifierSource::Ability {
                            ability: Ability::Woodsman,
                            pct: WOODSMAN_PCT,
                        },
                    );
                }
            }

            let age = state.player(d.owner).age;
            for (tech, effect) in researched(state, data, d.owner) {
                if let TechEffect::UnitStatPct {
                    target,
                    stat: StatKind::Def,
                    pct,
                } = effect
                    && unit_matches(target, drec, age)
                {
                    push(
                        &mut out,
                        ModifierSource::Tech {
                            tech: *tech,
                            pct: *pct,
                        },
                    );
                }
            }

            let r = ribbons(d, drec);
            push(
                &mut out,
                ModifierSource::Veteran {
                    ribbons: r,
                    pct: VETERAN_PCT_PER_RIBBON * i32::from(r),
                },
            );

            if let Some(m) = d.stat_mod.as_ref().filter(|m| m.def_pct > 0) {
                push(&mut out, ModifierSource::HeroPower { pct: m.def_pct });
            }

            // Location: only when the defender's owner is not the active player.
            if d.owner != state.active_player
                && let Some(pos) = d.pos
            {
                let building = state
                    .building_at(pos)
                    .filter(|b| b.is_working())
                    .map(|b| i32::from(data.buildings[&b.kind].defense_boost))
                    .filter(|pct| *pct > 0);
                match building {
                    Some(pct) => push(&mut out, ModifierSource::BuildingTile { pct }),
                    None => {
                        let pct = i32::from(data.terrain[state.map.terrain(pos)].defense_boost);
                        push(&mut out, ModifierSource::Terrain { pct });
                    }
                }
            }

            push(
                &mut out,
                ModifierSource::EventOmen {
                    pct: state.player(d.owner).omen_pct,
                },
            );
        }
        AttackTarget::Building(id) => {
            let b = &state.buildings[&id];
            for (tech, effect) in researched(state, data, b.owner) {
                if let TechEffect::BuildingDefPct { target, pct } = effect {
                    let hit = match target {
                        BuildingTargetPredicate::All => true,
                        BuildingTargetPredicate::Kind(k) => *k == b.kind,
                    };
                    if hit {
                        push(
                            &mut out,
                            ModifierSource::Tech {
                                tech: *tech,
                                pct: *pct,
                            },
                        );
                    }
                }
            }
            let count = adjacent_towers(state, b);
            push(
                &mut out,
                ModifierSource::AdjacentTowers {
                    count,
                    pct: TOWER_PCT * i32::from(count),
                },
            );
            push(
                &mut out,
                ModifierSource::Walls {
                    pct: wall_def_pct(state, b),
                },
            );
        }
    }
    out
}

/// The striker's effective ATK against `target` (REQUIREMENTS.md §9.3).
pub fn effective_atk(
    state: &GameState,
    data: &GameData,
    striker: UnitId,
    target: Option<AttackTarget>,
    is_counter: bool,
) -> u32 {
    let u = &state.units[&striker];
    let base = base_stats(state, data, u).0;
    apply_pct(
        base,
        total_pct(&atk_modifiers(state, data, striker, target, is_counter)),
    )
}

/// The defender's effective DEF against `striker`.
pub fn effective_def(
    state: &GameState,
    data: &GameData,
    defender: AttackTarget,
    striker: Option<UnitId>,
) -> u32 {
    let base = match defender {
        AttackTarget::Unit(id) => base_stats(state, data, &state.units[&id]).1,
        AttackTarget::Building(id) => data.buildings[&state.buildings[&id].kind].defense_stat,
    };
    apply_pct(
        base,
        total_pct(&def_modifiers(state, data, defender, striker)),
    )
}

/// Attack range (REQUIREMENTS.md §9.1): melee ignores terrain; otherwise base range plus the
/// tile's range modifier, plus the garrison range bonus with that option on.
pub fn effective_range(state: &GameState, data: &GameData, unit: UnitId) -> u32 {
    let u = &state.units[&unit];
    let rec = &data.units[&u.kind];
    let base = i32::from(rec.attack_range) + u.stat_mod.as_ref().map_or(0, |m| m.range_delta);
    if base <= 1 {
        return 1;
    }
    let Some(pos) = u.pos else { return base as u32 };
    let mut range = base + i32::from(data.terrain[state.map.terrain(pos)].range_boost);
    if state.config.garrison_bonus
        && let Some(b) = state.building_at(pos).filter(|b| b.is_complete)
    {
        range += i32::from(data.buildings[&b.kind].garrison_range_bonus);
    }
    range.max(1) as u32
}

/// Base (ATK, DEF): the unit record's, or a hero's for its owner's current age (§8.2).
/// A mission script may have set either (`crate::script::StatOverride`).
pub fn base_stats(state: &GameState, data: &GameData, u: &UnitInstance) -> (u32, u32) {
    let rec = &data.units[&u.kind];
    let (atk, def) = if rec.is_hero {
        let player = state.player(u.owner);
        let s = data.civs[&player.civ].hero_stats(player.age);
        (s.atk, s.def)
    } else {
        (rec.attack_stat, rec.defense_stat)
    };
    match state.mission.script.stats.get(&u.id) {
        Some(o) => (o.atk.unwrap_or(atk), o.def.unwrap_or(def)),
        None => (atk, def),
    }
}

/// What a strike is aimed at, as the stack needs it.
enum Side<'a> {
    Unit {
        rec: &'a UnitRecord,
        terrain: Option<&'a TerrainRecord>,
    },
    Building {
        kind: BuildingKind,
        terrain: Option<&'a TerrainRecord>,
    },
}

impl<'a> Side<'a> {
    fn of(state: &'a GameState, data: &'a GameData, t: AttackTarget) -> Self {
        match t {
            AttackTarget::Unit(id) => {
                let u = &state.units[&id];
                Side::Unit {
                    rec: &data.units[&u.kind],
                    terrain: unit_terrain(state, data, u),
                }
            }
            AttackTarget::Building(id) => {
                let b = &state.buildings[&id];
                Side::Building {
                    kind: b.kind,
                    terrain: Some(&data.terrain[state.map.terrain(b.pos)]),
                }
            }
        }
    }

    fn unit_rec(&self) -> Option<&'a UnitRecord> {
        match self {
            Side::Unit { rec, .. } => Some(rec),
            Side::Building { .. } => None,
        }
    }

    /// The tile of the unit or building.
    fn terrain(&self) -> Option<&'a TerrainRecord> {
        match self {
            Side::Unit { terrain, .. } | Side::Building { terrain, .. } => *terrain,
        }
    }

    fn is_building(&self) -> bool {
        matches!(self, Side::Building { .. })
    }

    fn matches(&self, target: &MatchupTarget) -> bool {
        match (target, self) {
            (MatchupTarget::Type(t), Side::Unit { rec, .. }) => rec.unit_type == *t,
            (MatchupTarget::AnyBuilding, Side::Building { .. }) => true,
            (MatchupTarget::Buildings(kinds), Side::Building { kind, .. }) => kinds.contains(kind),
            _ => false,
        }
    }
}

/// Type advantage of a `unit` (owned by `owner`) against `other`: a researched naval
/// `MatchupOverride` first, then the first matching row of the §9.5 table, else 0.
fn type_advantage(
    state: &GameState,
    data: &GameData,
    owner: PlayerId,
    unit: &UnitRecord,
    other: &Side,
) -> i32 {
    let age = state.player(owner).age;
    let overridden = researched(state, data, owner).find_map(|(_, e)| match e {
        TechEffect::MatchupOverride {
            attacker,
            target,
            pct,
        } if unit_matches(attacker, unit, age) && other.matches(target) => Some(*pct),
        _ => None,
    });
    overridden
        .or_else(|| {
            data.matchups
                .iter()
                .find(|m| m.attacker == unit.unit_type && other.matches(&m.target))
                .map(|m| m.pct)
        })
        .unwrap_or(0)
}

/// Whether a tech target predicate covers a unit of this record, for an owner in `owner_age`.
pub(crate) fn unit_matches(pred: &UnitTargetPredicate, rec: &UnitRecord, owner_age: Age) -> bool {
    match pred {
        UnitTargetPredicate::All => true,
        UnitTargetPredicate::Type(t) => rec.unit_type == *t,
        UnitTargetPredicate::AgeType { age, unit_type } => {
            owner_age == *age && rec.unit_type == *unit_type
        }
        UnitTargetPredicate::Kinds(kinds) => kinds.contains(&rec.kind),
    }
}

/// Every effect of every tech the player has researched, in tech order.
fn researched<'a>(
    state: &'a GameState,
    data: &'a GameData,
    player: PlayerId,
) -> impl Iterator<Item = (&'a crate::data::TechId, &'a TechEffect)> + 'a {
    state
        .player(player)
        .researched_techs
        .iter()
        .filter_map(|id| data.techs.get(id))
        .flat_map(|t| t.effects.iter().map(move |e| (&t.id, e)))
}

fn unit_terrain<'a>(
    state: &'a GameState,
    data: &'a GameData,
    u: &UnitInstance,
) -> Option<&'a TerrainRecord> {
    u.pos.map(|p| &data.terrain[state.map.terrain(p)])
}

/// Completed, active Towers orthogonally next to the building, any owner, that stand in the same
/// town complex as it: the 3×3 around a live Town Center (REQUIREMENTS.md §5.6, DIVERGENCE §18
/// #25; the original counts any adjacent building). Castles, Wonders and the other standalone
/// buildings outside a complex get nothing.
fn adjacent_towers(state: &GameState, b: &BuildingInstance) -> u8 {
    let complexes: Vec<TilePos> = state
        .buildings
        .values()
        .filter(|tc| {
            tc.kind == BuildingKind::TownCenter
                && tc.hp > 0
                && state.map.chebyshev(tc.pos, b.pos) <= 1
        })
        .map(|tc| tc.pos)
        .collect();
    state
        .map
        .cardinal_neighbours(b.pos)
        .into_iter()
        .filter(|t| complexes.iter().any(|tc| state.map.chebyshev(*tc, *t) <= 1))
        .filter_map(|t| state.building_at(t))
        .filter(|n| n.kind == BuildingKind::Tower && n.is_working())
        .count() as u8
}

/// Adds a term unless it is 0, so breakdowns list only what applies.
fn push(out: &mut Vec<ModifierSource>, source: ModifierSource) {
    if source.pct() != 0 {
        out.push(source);
    }
}
