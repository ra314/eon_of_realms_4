//! What a unit can do this turn and what threatens the seat next turn, worked out on the seat's
//! belief state (ARCHITECTURE.md §14.3), so nothing hidden leaks. Every option is the engine's
//! own command, simulated with `apply_command_undoable` and taken back; every battle is the
//! engine's exact preview (battles have no randomness, REQUIREMENTS.md §9.2).

use aok_engine::ai::{DistanceField, UNREACHABLE};
use aok_engine::command::{Command, RelicSource};
use aok_engine::data::GameData;
use aok_engine::data::building::BuildingKind;
use aok_engine::data::map::TilePos;
use aok_engine::data::unit::Ability;
use aok_engine::modifier::{effective_atk, effective_range};
use aok_engine::mutation::{apply_command_undoable, undo, validate_command};
use aok_engine::state::{AttackTarget, BuildingId, GameState, PlayerId, UnitId};
use aok_engine::systems::building::site_valid;
use aok_engine::systems::combat::preview_battle;
use aok_engine::systems::monk::{can_convert, can_heal};
use aok_engine::systems::movement::{can_move, effective_speed, move_range, reachable_paths};
use aok_engine::systems::target_tiles;
use std::collections::BTreeMap;

/// One thing a unit can do this turn, from where it stands or after one move.
#[derive(Clone, Debug)]
pub struct Opportunity {
    /// Empty: from where the unit stands.
    pub path: Vec<TilePos>,
    pub tile: TilePos,
    pub act: Act,
    pub command: Command,
}

#[derive(Clone, Debug)]
pub enum Act {
    Attack {
        target: AttackTarget,
        target_hp: (u32, u32),
        own_hp: (u32, u32),
        killed: bool,
        died: bool,
        countered: bool,
        struck_first: bool,
    },
    /// Percent; the roll is not simulated.
    Convert {
        target: UnitId,
        chance: i32,
    },
    Heal {
        target: UnitId,
        amount: u32,
    },
    Merge {
        target: UnitId,
    },
    TakeRelic,
    DonateRelic {
        church: BuildingId,
    },
}

impl Act {
    /// For ranking: kills first, then damage traded; a death weighs double.
    fn value(&self) -> i64 {
        match self {
            Act::Attack {
                target_hp,
                own_hp,
                killed,
                died,
                ..
            } => {
                let dealt = i64::from(target_hp.0) - i64::from(target_hp.1);
                let taken = i64::from(own_hp.0) - i64::from(own_hp.1);
                1000 * i64::from(*killed) - 2000 * i64::from(*died) + dealt - taken
            }
            Act::Convert { chance, .. } => i64::from(*chance) * 8,
            Act::Heal { amount, .. } => i64::from(*amount),
            Act::Merge { .. } => 40,
            Act::TakeRelic => 600,
            Act::DonateRelic { .. } => 800,
        }
    }

    fn key(&self) -> String {
        match self {
            Act::Attack { target, .. } => format!("attack {target:?}"),
            Act::Convert { target, .. } => format!("convert {}", target.0),
            Act::Heal { target, .. } => format!("heal {}", target.0),
            Act::Merge { target } => format!("merge {}", target.0),
            Act::TakeRelic => "relic".into(),
            Act::DonateRelic { church } => format!("donate {}", church.0),
        }
    }

    pub fn target(&self) -> Option<AttackTarget> {
        match self {
            Act::Attack { target, .. } => Some(*target),
            Act::Convert { target, .. } | Act::Heal { target, .. } | Act::Merge { target } => {
                Some(AttackTarget::Unit(*target))
            }
            Act::DonateRelic { church } => Some(AttackTarget::Building(*church)),
            Act::TakeRelic => None,
        }
    }
}

/// Everything `unit` can act on this turn, best first: for each target, the tile that does
/// best (an attack's outcome depends on where it is made from), ties going to the shorter
/// move. Tiles with a Ruin are left out: what a Ruin gives is a roll the seat cannot know.
pub fn opportunities(b: &mut GameState, data: &GameData, unit: UnitId) -> Vec<Opportunity> {
    let Some(u) = b.units.get(&unit) else {
        return Vec::new();
    };
    let Some(here) = u.pos else {
        return Vec::new();
    };
    if u.has_acted || u.is_newly_trained {
        return Vec::new();
    }
    let owner = u.owner;
    // The farthest an act can reach: range plus a terrain or garrison bonus.
    let reach = effective_range(b, data, unit) + 2;
    let mut spots: Vec<TilePos> = b
        .units
        .values()
        .filter(|o| o.id != unit)
        .filter_map(|o| o.pos)
        .collect();
    for bl in b.buildings.values() {
        if !b.are_friendly(bl.owner, owner) || bl.kind == BuildingKind::Church {
            spots.extend(b.map.footprint(bl.pos, data.buildings[&bl.kind].footprint));
        }
    }
    spots.extend(b.map.relics.iter().copied());
    let near = |b: &GameState, t: TilePos| spots.iter().any(|s| b.map.manhattan(*s, t) <= reach);

    let mut tiles = vec![(here, Vec::new())];
    if can_move(b, unit).is_ok() {
        tiles.extend(
            reachable_paths(b, data, unit)
                .into_iter()
                .filter(|(dest, _)| !b.map.ruins.contains(dest)),
        );
    }
    let mut best: BTreeMap<String, Opportunity> = BTreeMap::new();
    for (tile, path) in tiles {
        if !near(b, tile) {
            continue;
        }
        let taken_back = if path.is_empty() {
            None
        } else {
            let mv = Command::MoveUnit {
                unit_id: unit,
                path: path.clone(),
            };
            match apply_command_undoable(b, data, &mv) {
                Ok((_, u)) => Some(u),
                Err(_) => continue,
            }
        };
        if b.units.get(&unit).and_then(|u| u.pos) == Some(tile) {
            for (act, command) in acts_here(b, data, unit, tile, reach) {
                let o = Opportunity {
                    path: path.clone(),
                    tile,
                    act,
                    command,
                };
                let key = o.act.key();
                let better = best.get(&key).is_none_or(|old| {
                    (o.act.value(), std::cmp::Reverse(o.path.len()))
                        > (old.act.value(), std::cmp::Reverse(old.path.len()))
                });
                if better {
                    best.insert(key, o);
                }
            }
        }
        if let Some(u) = taken_back {
            undo(b, u);
        }
    }
    let mut out: Vec<Opportunity> = best.into_values().collect();
    out.sort_by_key(|o| (std::cmp::Reverse(o.act.value()), o.path.len()));
    out
}

/// The acts `unit`, standing on `tile`, may take now.
fn acts_here(
    b: &GameState,
    data: &GameData,
    unit: UnitId,
    tile: TilePos,
    reach: u32,
) -> Vec<(Act, Command)> {
    let ok = |cmd: &Command| validate_command(b, data, cmd).is_ok();
    let owner = b.units[&unit].owner;
    let mut out = Vec::new();
    let mut targets: Vec<AttackTarget> = b
        .units
        .values()
        .filter(|o| !b.are_friendly(o.owner, owner))
        .map(|o| AttackTarget::Unit(o.id))
        .collect();
    targets.extend(
        b.buildings
            .values()
            .filter(|x| !b.are_friendly(x.owner, owner))
            .map(|x| AttackTarget::Building(x.id)),
    );
    for t in targets {
        if !target_tiles(b, data, t)
            .iter()
            .any(|p| b.map.manhattan(*p, tile) <= reach)
        {
            continue;
        }
        let cmd = Command::Attack {
            attacker_id: unit,
            target: t,
        };
        if ok(&cmd) {
            let r = preview_battle(b, data, unit, t);
            out.push((
                Act::Attack {
                    target: t,
                    target_hp: (r.breakdown.defender.current_hp, r.defender_new_hp),
                    own_hp: (r.breakdown.attacker.current_hp, r.attacker_new_hp),
                    killed: r.defender_killed,
                    died: r.attacker_killed,
                    countered: r.defender_countered,
                    struck_first: r.defender_struck_first,
                },
                cmd,
            ));
        }
    }
    for o in b.units.values().filter(|o| o.id != unit) {
        let Some(opos) = o.pos else { continue };
        let dist = b.map.manhattan(opos, tile);
        if dist <= 2 && !b.are_friendly(o.owner, owner) {
            let cmd = Command::Convert {
                monk_id: unit,
                target_id: o.id,
            };
            if ok(&cmd) {
                let chance = can_convert(b, data, unit, o.id).unwrap_or(0);
                out.push((
                    Act::Convert {
                        target: o.id,
                        chance,
                    },
                    cmd,
                ));
            }
        }
        if dist == 1 && b.are_friendly(o.owner, owner) {
            let heal = Command::Heal {
                healer_id: unit,
                target_id: o.id,
            };
            if ok(&heal) {
                let amount = can_heal(b, data, unit, o.id).unwrap_or(0);
                out.push((
                    Act::Heal {
                        target: o.id,
                        amount,
                    },
                    heal,
                ));
            }
            let merge = Command::MergeUnit {
                initiator_id: unit,
                target_id: o.id,
            };
            // Worth offering only when little HP is wasted: a merge costs a unit.
            if b.units[&unit].hp + o.hp <= 120 && ok(&merge) {
                out.push((Act::Merge { target: o.id }, merge));
            }
        }
    }
    let take = Command::CaptureRelic {
        monk_id: unit,
        from: RelicSource::Tile,
    };
    if ok(&take) {
        out.push((Act::TakeRelic, take));
    }
    if let Some(church) = b.building_at(tile).map(|x| x.id) {
        let give = Command::DonateRelic {
            monk_id: unit,
            church_id: church,
        };
        if ok(&give) {
            out.push((Act::DonateRelic { church }, give));
        }
    }
    out
}

/// What each enemy unit in sight could strike next turn: own units and buildings within its
/// range of a tile it can reach with its full speed. An estimate (a ranged unit is given +1 for
/// high ground); the battle itself is not simulated.
pub fn threats(
    b: &GameState,
    data: &GameData,
    player: PlayerId,
) -> Vec<(UnitId, Vec<AttackTarget>)> {
    let mut out = Vec::new();
    for e in b.units.values() {
        if b.are_friendly(e.owner, player) {
            continue;
        }
        let Some(epos) = e.pos else { continue };
        if effective_atk(b, data, e.id, None, false) == 0 {
            continue;
        }
        let rec = &data.units[&e.kind];
        let range = effective_range(b, data, e.id) + u32::from(rec.attack_range > 1);
        let mut from = move_range(b, data, e.id);
        from.push(epos);
        let in_reach = |tiles: &[TilePos]| {
            tiles
                .iter()
                .any(|t| from.iter().any(|f| b.map.manhattan(*f, *t) <= range))
        };
        let mut victims = Vec::new();
        for u in b.units.values() {
            if u.owner == player && u.pos.is_some_and(|p| in_reach(&[p])) {
                victims.push(AttackTarget::Unit(u.id));
            }
        }
        for x in b.buildings.values() {
            if x.owner == player
                && in_reach(&b.map.footprint(x.pos, data.buildings[&x.kind].footprint))
            {
                victims.push(AttackTarget::Building(x.id));
            }
        }
        if !victims.is_empty() {
            out.push((e.id, victims));
        }
    }
    out
}

/// The reachable tile that makes the most progress toward `goal` by the unit's own move costs
/// (rivers and mountains route around), with its path and the turns still left from there.
/// `None` if no reachable tile is closer than where it stands.
pub fn toward(
    b: &GameState,
    data: &GameData,
    unit: UnitId,
    goal: TilePos,
) -> Option<(TilePos, Vec<TilePos>, u32)> {
    let u = b.units.get(&unit)?;
    let here = u.pos?;
    let speed = effective_speed(b, data, u).max(1);
    let field = DistanceField::for_unit(b, data, u.kind, speed, &[goal]);
    let now = field.at(here);
    let (dest, path) = reachable_paths(b, data, unit)
        .into_iter()
        .filter(|(d, _)| field.at(*d) != UNREACHABLE)
        .min_by_key(|(d, p)| (field.at(*d), p.len()))?;
    let left = field.at(dest);
    (left < now).then(|| (dest, path, left.div_ceil(speed)))
}

/// Move points from `from` to `goal` for the unit's kind, as turns of its full speed; `None`
/// if it cannot get there.
pub fn turns_to(b: &GameState, data: &GameData, unit: UnitId, goal: TilePos) -> Option<u32> {
    let u = b.units.get(&unit)?;
    let speed = effective_speed(b, data, u).max(1);
    let d = DistanceField::for_unit(b, data, u.kind, speed, &[goal]).at(u.pos?);
    (d != UNREACHABLE).then(|| d.div_ceil(speed))
}

/// Where `unit` could stand this turn: its tile (empty path) and every reachable tile.
fn stands(b: &GameState, data: &GameData, unit: UnitId) -> Vec<(TilePos, Vec<TilePos>)> {
    let Some(u) = b.units.get(&unit) else {
        return Vec::new();
    };
    let Some(here) = u.pos else {
        return Vec::new();
    };
    let builder = data.units[&u.kind].abilities.contains(Ability::Build);
    if !builder || u.has_acted || u.is_newly_trained {
        return Vec::new();
    }
    let mut out = vec![(here, Vec::new())];
    if can_move(b, unit).is_ok() {
        out.extend(reachable_paths(b, data, unit));
    }
    out
}

fn sites_from(
    b: &GameState,
    data: &GameData,
    unit: UnitId,
    kind: BuildingKind,
    stands: &[(TilePos, Vec<TilePos>)],
) -> Vec<(TilePos, Vec<TilePos>)> {
    let owner = b.units[&unit].owner;
    let size = data.buildings[&kind].footprint;
    let mut best: BTreeMap<TilePos, Vec<TilePos>> = BTreeMap::new();
    for (stand, path) in stands {
        let anchors: Vec<TilePos> = if size == 1 {
            vec![*stand]
        } else {
            [(0, 0), (-1, 0), (-1, -1), (0, -1)]
                .iter()
                .filter_map(|(dx, dy)| b.map.offset(*stand, *dx, *dy))
                .collect()
        };
        for a in anchors {
            if best.get(&a).is_some_and(|p| p.len() <= path.len()) {
                continue;
            }
            if site_valid(b, data, owner, kind, a, Some(unit)).is_ok() {
                best.insert(a, path.clone());
            }
        }
    }
    let mut out: Vec<_> = best.into_iter().collect();
    out.sort_by_key(|(_, p)| p.len());
    out
}

/// Where `unit` could place `kind` this turn, each anchor with the path to a tile of its
/// footprint (empty: where it stands), nearest first. Affordability is not checked.
pub fn build_sites(
    b: &GameState,
    data: &GameData,
    unit: UnitId,
    kind: BuildingKind,
) -> Vec<(TilePos, Vec<TilePos>)> {
    let st = stands(b, data, unit);
    if st.is_empty() {
        return Vec::new();
    }
    sites_from(b, data, unit, kind, &st)
}

/// Every kind of building `unit` could place this turn, with its nearest site.
pub fn build_options(b: &GameState, data: &GameData, unit: UnitId) -> Vec<(BuildingKind, TilePos)> {
    let st = stands(b, data, unit);
    let Some(u) = b.units.get(&unit).filter(|_| !st.is_empty()) else {
        return Vec::new();
    };
    let age = b.player(u.owner).age;
    data.buildings
        .values()
        .filter(|r| r.min_age <= age && r.experiment.is_none())
        .filter_map(|r| {
            sites_from(b, data, unit, r.kind, &st)
                .first()
                .map(|(t, _)| (r.kind, *t))
        })
        .collect()
}

/// The best explored tiles for a new Town Center now: valid sites scored by wheat and gold
/// within 3 tiles, nearer `from` first among equals.
pub fn town_sites(
    b: &GameState,
    data: &GameData,
    player: PlayerId,
    from: TilePos,
) -> Vec<(TilePos, u32)> {
    use aok_engine::data::map::ResourceTileKind;
    let mut sites = Vec::new();
    for y in 0..b.map.height {
        for x in 0..b.map.width {
            let p = TilePos::new(x, y);
            if site_valid(b, data, player, BuildingKind::TownCenter, p, None).is_err() {
                continue;
            }
            let score: u32 = b
                .map
                .resource_tiles
                .iter()
                .filter(|(r, _)| b.map.manhattan(**r, p) <= 3 && b.map.buildings.get(r).is_none())
                .map(|(_, k)| match k {
                    ResourceTileKind::Wheat => 2,
                    ResourceTileKind::GoldDeposit => 3,
                })
                .sum();
            sites.push((p, score));
        }
    }
    sites.sort_by_key(|(p, s)| (std::cmp::Reverse(*s), b.map.manhattan(*p, from)));
    sites.truncate(5);
    sites
}
