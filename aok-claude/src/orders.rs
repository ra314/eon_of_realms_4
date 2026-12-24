//! Orders: what Claude asks for, in the terms a player thinks in ("attack u40", "build a Mill at
//! (5,7)", "go toward (30,12)"), turned into the engine's commands. An order that needs its unit
//! somewhere else first gets the move too: the best tile for an attack (by the engine's own
//! preview), the nearest for the rest. Moves go through `GameSession::submit_move` and acts
//! through `submit`, exactly as the in-game UI sends them, so the rules a person plays by
//! (a move reveals the map only once it is kept, an ambush ends the unit's turn) hold for Claude.

use crate::reach::{self, Act};
use crate::seat::{Seat, short_target};
use crate::text::{
    building_name, cost, parse_building_kind, parse_tech, parse_unit_kind, pos, tech_name, tidy,
    unit_name,
};
use aok_engine::command::{Command, RelicSource, Resource};
use aok_engine::data::building::BuildingKind;
use aok_engine::data::map::TilePos;
use aok_engine::data::{GameData, ResourceCost, TechId, UnitKind};
use aok_engine::events::{GameEvent, MessageKind};
use aok_engine::mutation::validate_command;
use aok_engine::replay::GameSession;
use aok_engine::state::{AttackTarget, BuildingId, GameState, PlayerId, UnitId};
use aok_engine::systems::movement::{can_move, reachable_paths};
use aok_engine::systems::visible_to;
use serde_json::Value;
use std::collections::BTreeSet;
use std::fmt::Write;

#[derive(Clone, Debug, PartialEq)]
pub enum Order {
    Move {
        unit: UnitId,
        to: TilePos,
    },
    Toward {
        unit: UnitId,
        to: TilePos,
    },
    /// Attack, convert, heal, merge, or take or give a relic; moving first if needed.
    Act {
        unit: UnitId,
        what: ActKind,
        from: Option<TilePos>,
    },
    Build {
        unit: UnitId,
        kind: BuildingKind,
        at: TilePos,
    },
    Repair {
        unit: UnitId,
    },
    Demolish {
        unit: UnitId,
    },
    Finish {
        unit: UnitId,
    },
    Power {
        unit: UnitId,
        index: u8,
    },
    Wait {
        unit: UnitId,
    },
    Undo,
    Train {
        building: BuildingId,
        kind: UnitKind,
    },
    Research {
        building: BuildingId,
        tech: TechId,
    },
    Fire {
        building: BuildingId,
        target: UnitId,
    },
    Walls {
        building: BuildingId,
    },
    AgeUp,
    CancelResearch,
    Trade {
        receive: Resource,
        times: u32,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub enum ActKind {
    Attack(AttackTarget),
    Convert(UnitId),
    Heal(UnitId),
    Merge(UnitId),
    TakeRelic,
    DonateRelic,
}

/// What one `act` call did.
pub struct Report {
    pub text: String,
    pub events: Vec<GameEvent>,
}

// --- Parsing ----------------------------------------------------------------------------------

fn id_of(v: &Value, prefix: char) -> Option<u32> {
    match v {
        Value::Number(n) => n.as_u64().map(|n| n as u32),
        Value::String(s) => {
            let s = s.trim();
            let s = s
                .strip_prefix(prefix)
                .or_else(|| s.strip_prefix(prefix.to_ascii_uppercase()))
                .unwrap_or(s);
            s.parse().ok()
        }
        _ => None,
    }
}

pub fn tile_of(v: &Value) -> Option<TilePos> {
    match v {
        Value::Array(a) if a.len() == 2 => {
            Some(TilePos::new(a[0].as_u64()? as u16, a[1].as_u64()? as u16))
        }
        Value::Object(o) => Some(TilePos::new(
            o.get("x")?.as_u64()? as u16,
            o.get("y")?.as_u64()? as u16,
        )),
        Value::String(s) => crate::seat::parse_tile(s),
        _ => None,
    }
}

/// A target: "u40", "b7", a bare number (a unit), or a tile, resolved to what stands there.
fn target_of(v: &Value, s: &GameState) -> Result<AttackTarget, String> {
    if let Value::String(t) = v {
        let t = t.trim();
        if t.starts_with(['b', 'B']) {
            return id_of(v, 'b')
                .map(|i| AttackTarget::Building(BuildingId(i)))
                .ok_or(format!("can't read target {t:?}"));
        }
        if t.starts_with(['u', 'U']) {
            return id_of(v, 'u')
                .map(|i| AttackTarget::Unit(UnitId(i)))
                .ok_or(format!("can't read target {t:?}"));
        }
    }
    if let Value::Number(n) = v {
        return n
            .as_u64()
            .map(|i| AttackTarget::Unit(UnitId(i as u32)))
            .ok_or("bad id".into());
    }
    let tile = tile_of(v).ok_or(format!("can't read target {v}"))?;
    if let Some(u) = s.unit_at(tile) {
        return Ok(AttackTarget::Unit(u.id));
    }
    if let Some(b) = s.building_at(tile) {
        return Ok(AttackTarget::Building(b.id));
    }
    Err(format!("nothing known at {}", pos(tile)))
}

fn unit_target(v: &Value, s: &GameState) -> Result<UnitId, String> {
    match target_of(v, s)? {
        AttackTarget::Unit(u) => Ok(u),
        AttackTarget::Building(b) => Err(format!("b{} is a building, not a unit", b.0)),
    }
}

/// Parses one order object. `s` is the seat's belief state, for targets given as tiles.
pub fn parse(v: &Value, s: &GameState) -> Result<Order, String> {
    let o = v
        .as_object()
        .ok_or("each order is an object, e.g. {\"unit\": \"u3\", \"move\": [5, 7]}")?;
    let get = |k: &str| o.get(k).filter(|x| !x.is_null());
    let flag = |k: &str| get(k).is_some_and(|x| x.as_bool() != Some(false));
    let tile = |k: &str| -> Result<Option<TilePos>, String> {
        match get(k) {
            None => Ok(None),
            Some(x) => tile_of(x)
                .map(Some)
                .ok_or(format!("{k} wants a tile like [5, 7], not {x}")),
        }
    };

    if let Some(u) = get("unit") {
        let unit = UnitId(id_of(u, 'u').ok_or(format!("can't read unit id {u}"))?);
        let from = tile("from")?;
        if let Some(t) = tile("move")? {
            return Ok(Order::Move { unit, to: t });
        }
        if let Some(t) = tile("toward")? {
            return Ok(Order::Toward { unit, to: t });
        }
        let act = |what| Ok(Order::Act { unit, what, from });
        if let Some(t) = get("attack") {
            return act(ActKind::Attack(target_of(t, s)?));
        }
        if let Some(t) = get("convert") {
            return act(ActKind::Convert(unit_target(t, s)?));
        }
        if let Some(t) = get("heal") {
            return act(ActKind::Heal(unit_target(t, s)?));
        }
        if let Some(t) = get("merge") {
            return act(ActKind::Merge(unit_target(t, s)?));
        }
        if let Some(r) = get("relic") {
            return match r.as_str() {
                Some("take") => act(ActKind::TakeRelic),
                Some("donate") | Some("give") => act(ActKind::DonateRelic),
                _ => Err("relic is \"take\" or \"donate\"".into()),
            };
        }
        if let Some(k) = get("build") {
            let name = k.as_str().unwrap_or_default();
            let kind = parse_building_kind(name).ok_or(format!("unknown building {k}"))?;
            let at = tile("at")?
                .or(from)
                .or_else(|| s.units.get(&unit).and_then(|u| u.pos))
                .ok_or("build wants \"at\": [x, y]")?;
            return Ok(Order::Build { unit, kind, at });
        }
        if let Some(i) = get("power") {
            let index = i.as_u64().ok_or("power wants a power index: 0, 1, …")? as u8;
            return Ok(Order::Power { unit, index });
        }
        if flag("repair") {
            return Ok(Order::Repair { unit });
        }
        if flag("demolish") {
            return Ok(Order::Demolish { unit });
        }
        if flag("finish") {
            return Ok(Order::Finish { unit });
        }
        if flag("wait") {
            return Ok(Order::Wait { unit });
        }
        return Err(format!(
            "a unit order needs one of move, toward, attack, convert, heal, merge, relic, build, power, repair, demolish, finish, wait: {v}"
        ));
    }
    if let Some(b) = get("building") {
        let building = BuildingId(id_of(b, 'b').ok_or(format!("can't read building id {b}"))?);
        if let Some(k) = get("train") {
            let kind = parse_unit_kind(k.as_str().unwrap_or_default())
                .ok_or(format!("unknown unit {k}"))?;
            return Ok(Order::Train { building, kind });
        }
        if let Some(t) = get("research") {
            let tech =
                parse_tech(t.as_str().unwrap_or_default()).ok_or(format!("unknown tech {t}"))?;
            return Ok(Order::Research { building, tech });
        }
        if let Some(t) = get("fire") {
            return Ok(Order::Fire {
                building,
                target: unit_target(t, s)?,
            });
        }
        if flag("walls") {
            return Ok(Order::Walls { building });
        }
        return Err(format!(
            "a building order needs one of train, research, fire, walls: {v}"
        ));
    }
    if flag("undo") {
        return Ok(Order::Undo);
    }
    if flag("age_up") {
        return Ok(Order::AgeUp);
    }
    if flag("cancel_research") {
        return Ok(Order::CancelResearch);
    }
    if let Some(r) = get("trade") {
        let receive = match r.as_str().map(str::to_ascii_lowercase).as_deref() {
            Some("food") => Resource::Food,
            Some("gold") => Resource::Gold,
            _ => return Err("trade is \"food\" or \"gold\" (the resource to receive)".into()),
        };
        let times = match v.get("times") {
            None => 1,
            Some(t) => match t.as_u64() {
                Some(n @ 1..=20) => n as u32,
                _ => return Err("times is a whole number from 1 to 20".into()),
            },
        };
        return Ok(Order::Trade { receive, times });
    }
    Err(format!("can't read order {v}"))
}

// --- Planning ---------------------------------------------------------------------------------

/// `Plan::note` for an act given `from`: its command is built once the unit stands there.
const THEN_ACT: &str = "then act";
/// `Plan::note` for the undo order.
const UNDO: &str = "undo";

/// A planned order: an optional move, then an optional command.
struct Plan {
    path: Vec<TilePos>,
    command: Option<Command>,
    /// What to say before the outcome, e.g. the toward order's turns left.
    note: Option<String>,
}

fn act_command(unit: UnitId, what: &ActKind, s: &GameState) -> Option<Command> {
    Some(match what {
        ActKind::Attack(t) => Command::Attack {
            attacker_id: unit,
            target: *t,
        },
        ActKind::Convert(t) => Command::Convert {
            monk_id: unit,
            target_id: *t,
        },
        ActKind::Heal(t) => Command::Heal {
            healer_id: unit,
            target_id: *t,
        },
        ActKind::Merge(t) => Command::MergeUnit {
            initiator_id: unit,
            target_id: *t,
        },
        ActKind::TakeRelic => Command::CaptureRelic {
            monk_id: unit,
            from: RelicSource::Tile,
        },
        ActKind::DonateRelic => {
            let at = s.units.get(&unit)?.pos?;
            Command::DonateRelic {
                monk_id: unit,
                church_id: s.building_at(at)?.id,
            }
        }
    })
}

fn matches(act: &Act, what: &ActKind) -> bool {
    match (act, what) {
        (Act::Attack { target, .. }, ActKind::Attack(t)) => target == t,
        (Act::Convert { target, .. }, ActKind::Convert(t)) => target == t,
        (Act::Heal { target, .. }, ActKind::Heal(t)) => target == t,
        (Act::Merge { target }, ActKind::Merge(t)) => target == t,
        (Act::TakeRelic, ActKind::TakeRelic) => true,
        (Act::DonateRelic { .. }, ActKind::DonateRelic) => true,
        _ => false,
    }
}

/// The path to `to` this turn, or why not, with the nearest reachable tiles as a hint.
fn path_to(
    s: &GameState,
    data: &GameData,
    unit: UnitId,
    to: TilePos,
) -> Result<Vec<TilePos>, String> {
    let u = &s.units[&unit];
    if u.pos == Some(to) {
        return Ok(Vec::new());
    }
    if let Err(e) = can_move(s, unit) {
        return Err(format!("u{} cannot move: {}", unit.0, tidy(&e.to_string())));
    }
    let paths = reachable_paths(s, data, unit);
    if let Some(p) = paths.get(&to) {
        return Ok(p.clone());
    }
    let mut near: Vec<TilePos> = paths.keys().copied().collect();
    near.sort_by_key(|t| s.map.manhattan(*t, to));
    let hint: Vec<String> = near.iter().take(6).map(|t| pos(*t)).collect();
    Err(format!(
        "u{} cannot end its move on {} this turn (out of reach, blocked or occupied). Nearest it can reach: {}. Use toward to head for a far tile.",
        unit.0,
        pos(to),
        if hint.is_empty() {
            "nothing".into()
        } else {
            hint.join(" ")
        }
    ))
}

fn own_unit(s: &GameState, p: PlayerId, unit: UnitId) -> Result<(), String> {
    match s.units.get(&unit) {
        Some(u) if u.owner == p => Ok(()),
        Some(_) => Err(format!("u{} is not yours", unit.0)),
        None => Err(format!("you have no unit u{}", unit.0)),
    }
}

fn plan(
    order: &Order,
    s: &GameState,
    b: &mut GameState,
    data: &GameData,
    p: PlayerId,
) -> Result<Plan, String> {
    let simple = |command| {
        Ok(Plan {
            path: Vec::new(),
            command: Some(command),
            note: None,
        })
    };
    match order {
        Order::Move { unit, to } => {
            own_unit(s, p, *unit)?;
            Ok(Plan {
                path: path_to(s, data, *unit, *to)?,
                command: None,
                note: None,
            })
        }
        Order::Toward { unit, to } => {
            own_unit(s, p, *unit)?;
            if let Err(e) = can_move(s, *unit) {
                return Err(format!("u{} cannot move: {}", unit.0, tidy(&e.to_string())));
            }
            if let Ok(path) = path_to(s, data, *unit, *to) {
                return Ok(Plan {
                    path,
                    command: None,
                    note: Some("arrived".into()),
                });
            }
            let (dest, _, left) = reach::toward(b, data, *unit, *to).ok_or(format!(
                "u{} can get no closer to {} this turn (no route by land, or already as close as it can get)",
                unit.0,
                pos(*to)
            ))?;
            Ok(Plan {
                path: path_to(s, data, *unit, dest)?,
                command: None,
                note: Some(format!("about {left} more turn(s) to {}", pos(*to))),
            })
        }
        Order::Act { unit, what, from } => {
            own_unit(s, p, *unit)?;
            let target = match what {
                ActKind::Attack(t) => Some(*t),
                ActKind::Convert(t) | ActKind::Heal(t) | ActKind::Merge(t) => {
                    Some(AttackTarget::Unit(*t))
                }
                ActKind::TakeRelic | ActKind::DonateRelic => None,
            };
            let known = |t: AttackTarget| match t {
                AttackTarget::Unit(id) => b.units.contains_key(&id),
                AttackTarget::Building(id) => b.buildings.contains_key(&id),
            };
            if let Some(t) = target.filter(|t| !known(*t)) {
                return Err(format!("{} is not in sight", short_target(s, t)));
            }
            if let Some(f) = from {
                // The act's command is built after the move, when the unit stands there.
                return Ok(Plan {
                    path: path_to(s, data, *unit, *f)?,
                    command: None,
                    note: Some(THEN_ACT.into()),
                });
            }
            if let Some(cmd) = act_command(*unit, what, s)
                && validate_command(s, data, &cmd).is_ok()
            {
                return simple(cmd);
            }
            let found = reach::opportunities(b, data, *unit)
                .into_iter()
                .find(|o| matches(&o.act, what));
            match found {
                Some(o) => Ok(Plan {
                    path: o.path,
                    command: Some(o.command),
                    note: None,
                }),
                None => {
                    let why = act_command(*unit, what, s)
                        .and_then(|c| validate_command(s, data, &c).err())
                        .map(|e| tidy(&e.to_string()))
                        .unwrap_or_else(|| "nothing to act on here".into());
                    let far = match what {
                        ActKind::Attack(t) => b
                            .units
                            .get(&match t {
                                AttackTarget::Unit(u) => *u,
                                AttackTarget::Building(_) => UnitId(u32::MAX),
                            })
                            .and_then(|x| x.pos)
                            .or_else(|| match t {
                                AttackTarget::Building(id) => b.buildings.get(id).map(|x| x.pos),
                                AttackTarget::Unit(_) => None,
                            })
                            .and_then(|goal| reach::turns_to(b, data, *unit, goal))
                            .map(|n| format!(" It is about {n} turn(s) of movement away."))
                            .unwrap_or_default(),
                        _ => String::new(),
                    };
                    Err(format!(
                        "u{} has no way to do that this turn, from here or after a move ({why}).{far}",
                        unit.0
                    ))
                }
            }
        }
        Order::Build { unit, kind, at } => {
            own_unit(s, p, *unit)?;
            let cmd = Command::BuildBuilding {
                builder_id: *unit,
                kind: *kind,
                pos: *at,
            };
            if validate_command(s, data, &cmd).is_ok() {
                return simple(cmd);
            }
            let sites = reach::build_sites(b, data, *unit, *kind);
            if let Some((_, path)) = sites.iter().find(|(a, _)| a == at) {
                return Ok(Plan {
                    path: path.clone(),
                    command: Some(cmd),
                    note: None,
                });
            }
            let site = aok_engine::systems::building::site_valid(b, data, p, *kind, *at, None);
            let why = match site {
                Err(e) => format!("the site is not valid: {}", tidy(&e.to_string())),
                Ok(()) => {
                    let turns = reach::turns_to(b, data, *unit, *at)
                        .map_or(String::new(), |n| format!(" (about {n} turn(s) away)"));
                    format!(
                        "the site is valid but u{} cannot stand on it this turn{turns}: send it with toward first",
                        unit.0
                    )
                }
            };
            let near: Vec<String> = sites.iter().take(6).map(|(a, _)| pos(*a)).collect();
            Err(format!(
                "u{} can't build a {} at {}: {why}.{}",
                unit.0,
                building_name(*kind),
                pos(*at),
                if near.is_empty() {
                    String::new()
                } else {
                    format!(" Sites it can use this turn: {}", near.join(" "))
                }
            ))
        }
        Order::Repair { unit } => {
            own_unit(s, p, *unit)?;
            let at = s.units[unit].pos.ok_or("the unit is not on the map")?;
            let target = s
                .building_at(at)
                .ok_or("repair: stand on the building first")?
                .id;
            simple(Command::RepairBuilding {
                builder_id: *unit,
                target_id: target,
            })
        }
        Order::Demolish { unit } => {
            own_unit(s, p, *unit)?;
            let at = s.units[unit].pos.ok_or("the unit is not on the map")?;
            let target = s
                .building_at(at)
                .ok_or("demolish: stand on the building first")?
                .id;
            simple(Command::DemolishBuilding {
                builder_id: *unit,
                target_id: target,
            })
        }
        Order::Finish { unit } => simple(Command::FinishBuilding { builder_id: *unit }),
        Order::Power { unit, index } => simple(Command::ActivateHeroPower {
            hero_id: *unit,
            power_index: *index,
        }),
        Order::Wait { unit } => simple(Command::Wait { unit_id: *unit }),
        Order::Undo => Ok(Plan {
            path: Vec::new(),
            command: None,
            note: Some(UNDO.into()),
        }),
        Order::Train { building, kind } => simple(Command::TrainUnit {
            building_id: *building,
            kind: *kind,
        }),
        Order::Research { building, tech } => simple(Command::StartResearch {
            building_id: *building,
            tech_id: *tech,
        }),
        Order::Fire { building, target } => simple(Command::BuildingAttack {
            building_id: *building,
            target_id: *target,
        }),
        Order::Walls { building } => simple(Command::UpgradeWalls {
            building_id: *building,
        }),
        Order::AgeUp => simple(Command::BeginAgeAdvance),
        Order::CancelResearch => simple(Command::CancelResearch),
        Order::Trade { receive, .. } => simple(Command::TradeResources { receive: *receive }),
    }
}

// --- Running ----------------------------------------------------------------------------------

/// Enemy units in `p`'s sight.
fn enemies_in_sight(s: &GameState, p: PlayerId) -> BTreeSet<UnitId> {
    s.units
        .values()
        .filter(|u| !s.are_friendly(u.owner, p) && u.pos.is_some_and(|t| visible_to(s, p, t)))
        .map(|u| u.id)
        .collect()
}

fn money(s: &GameState, p: PlayerId) -> ResourceCost {
    let q = s.player(p);
    ResourceCost {
        food: q.food,
        gold: q.gold,
    }
}

fn money_change(before: ResourceCost, after: ResourceCost) -> String {
    let df = i64::from(after.food) - i64::from(before.food);
    let dg = i64::from(after.gold) - i64::from(before.gold);
    if df == 0 && dg == 0 {
        return String::new();
    }
    let part = |d: i64, what: &str| (d != 0).then(|| format!("{} {what}", d.abs()));
    if df <= 0 && dg <= 0 {
        return format!(
            "; paid {}",
            cost(ResourceCost {
                food: (-df) as u32,
                gold: (-dg) as u32
            })
        );
    }
    if df >= 0 && dg >= 0 {
        let got: Vec<String> = [part(df, "food"), part(dg, "gold")]
            .into_iter()
            .flatten()
            .collect();
        return format!("; gained {}", got.join(" and "));
    }
    format!("; food {df:+}, gold {dg:+}")
}

/// The unit an order is for.
fn order_unit(order: &Order) -> Option<UnitId> {
    match order {
        Order::Move { unit, .. }
        | Order::Toward { unit, .. }
        | Order::Act { unit, .. }
        | Order::Build { unit, .. }
        | Order::Repair { unit }
        | Order::Demolish { unit }
        | Order::Finish { unit }
        | Order::Power { unit, .. }
        | Order::Wait { unit } => Some(*unit),
        _ => None,
    }
}

/// Keeps a unit's pending move, as the in-game UI does when the player turns to something else:
/// moving and acting are one order (REQUIREMENTS.md §7.8), so the unit is done, and the map
/// shows what the move uncovered. Returns the enemies that came into sight.
fn keep_move(
    session: &mut GameSession,
    data: &GameData,
    p: PlayerId,
    events: &mut Vec<GameEvent>,
) -> Vec<UnitId> {
    let Some(unit) = session.undoable_move() else {
        return Vec::new();
    };
    let sighted = enemies_in_sight(&session.state, p);
    if let Ok(ev) = session.submit(data, Command::Wait { unit_id: unit }) {
        events.extend(ev);
    }
    enemies_in_sight(&session.state, p)
        .difference(&sighted)
        .copied()
        .collect()
}

/// Within this many tiles (Manhattan) of a newly seen enemy, a unit's order was planned without
/// it: the batch stops before that order. Farther units, and orders for buildings, go on.
const SURPRISE_RADIUS: u32 = 10;

/// Whether one of `orders` is for a unit near one of the `enemies` that just came into sight.
fn near_surprise(s: &GameState, orders: &[Value], enemies: &[UnitId]) -> bool {
    let spots: Vec<TilePos> = enemies
        .iter()
        .filter_map(|id| s.units.get(id).and_then(|u| u.pos))
        .collect();
    orders.iter().any(|v| {
        let at = v
            .get("unit")
            .and_then(|u| id_of(u, 'u'))
            .and_then(|id| s.units.get(&UnitId(id)))
            .and_then(|u| u.pos);
        at.is_some_and(|a| {
            spots.iter().any(|e| {
                u32::from(a.x.abs_diff(e.x)) + u32::from(a.y.abs_diff(e.y)) <= SURPRISE_RADIUS
            })
        })
    })
}

fn enemy_text(s: &GameState, id: UnitId) -> String {
    let u = &s.units[&id];
    format!(
        "u{} {} ({}) at {}",
        id.0,
        unit_name(u.kind),
        crate::seat::short_player(u.owner),
        u.pos.map(pos).unwrap_or_default()
    )
}

/// Runs `orders` in turn for the seat, stopping at the first that fails or at a surprise (an
/// ambush, a loss, or new enemies in sight near a unit with orders still to run), and says what
/// happened.
pub fn run(
    seat: &mut Seat,
    session: &mut GameSession,
    data: &GameData,
    orders: &[Value],
) -> Report {
    let p = seat.player;
    let mut out = String::new();
    let mut events = Vec::new();
    let mut stopped = None;
    for (i, v) in orders.iter().enumerate() {
        let n = i + 1;
        let log_len = session.log.entries.len();
        seat.observe(&session.state, data, log_len);
        let mut b = seat.belief(&session.state, data);
        let order = match parse(v, &b) {
            Ok(o) => o,
            Err(e) => {
                let _ = writeln!(out, "{n}. NOT DONE — {e}");
                stopped = Some(n);
                break;
            }
        };
        // Another unit's order: the unit that moved last is done.
        let mover = session.undoable_move();
        if mover.is_some() && order != Order::Undo && order_unit(&order) != mover {
            let seen = keep_move(session, data, p, &mut events);
            if !seen.is_empty() {
                let s = &session.state;
                let list: Vec<String> = seen.iter().map(|id| enemy_text(s, *id)).collect();
                let _ = writeln!(
                    out,
                    "   u{}'s move uncovered enemies: {}.",
                    mover.map_or(0, |u| u.0),
                    list.join(", ")
                );
                if near_surprise(s, &orders[i..], &seen) {
                    stopped = Some(n);
                    break;
                }
            }
            b = seat.belief(&session.state, data);
        }
        let s = &session.state;
        let planned = match plan(&order, s, &mut b, data, p) {
            Ok(pl) => pl,
            Err(e) => {
                let _ = writeln!(out, "{n}. NOT DONE — {e}");
                stopped = Some(n);
                break;
            }
        };
        let before = s.clone();
        let sighted = enemies_in_sight(s, p);
        let mut line = String::new();
        let mut fail = None;
        let mut new_events = Vec::new();

        if planned.note.as_deref() == Some(UNDO) {
            line = if session.undo_move() {
                "took back the last move".into()
            } else {
                fail = Some("there is no move to take back (only the last move, before any other order, can be)".to_owned());
                String::new()
            };
        } else {
            let unit = match &order {
                Order::Move { unit, .. }
                | Order::Toward { unit, .. }
                | Order::Act { unit, .. }
                | Order::Build { unit, .. } => Some(*unit),
                _ => None,
            };
            let mut ambushed = false;
            if let Some(u) = unit.filter(|_| !planned.path.is_empty()) {
                let mv = Command::MoveUnit {
                    unit_id: u,
                    path: planned.path.clone(),
                };
                match session.submit_move(data, mv) {
                    Ok(mut ev) => {
                        // A Ruin or pickup is resolved now, so that this order's report has it.
                        let at = session.state.units.get(&u).and_then(|x| x.pos);
                        if at.is_some_and(|t| {
                            let m = &session.state.map;
                            m.ruins.contains(&t) || m.pickups.contains_key(&t)
                        }) {
                            ev.extend(session.keep_move(data));
                        }
                        ambushed = ev.iter().any(|e| matches!(e, GameEvent::AmbushStop { .. }));
                        new_events.extend(ev);
                        let now = session.state.units.get(&u).and_then(|x| x.pos);
                        let _ = write!(
                            line,
                            "u{} {} moved {}→{}",
                            u.0,
                            unit_name(before.units[&u].kind),
                            before.units[&u].pos.map(pos).unwrap_or_default(),
                            now.map(pos).unwrap_or("(gone)".into())
                        );
                        if ambushed {
                            line.push_str(
                                " — AMBUSHED: an unseen enemy stopped it; its turn is over",
                            );
                        }
                    }
                    Err(e) => {
                        fail = Some(format!("the move was refused: {}", tidy(&e.to_string())))
                    }
                }
            }
            // The act, built now if it had to wait for the move (an act given `from`).
            let command = match (&planned.command, &order) {
                (Some(c), _) => Some(c.clone()),
                (None, Order::Act { unit, what, .. }) => act_command(*unit, what, &session.state),
                _ => None,
            };
            if fail.is_none()
                && !ambushed
                && let Some(cmd) = command
            {
                if !line.is_empty() {
                    line.push_str(", then ");
                }
                match session.submit(data, cmd.clone()) {
                    Ok(ev) => {
                        line.push_str(&describe(&before, &session.state, data, p, &cmd, &ev));
                        new_events.extend(ev);
                        // A repeated trade: the same command again.
                        if let Order::Trade { times, .. } = order {
                            let mut done = 1;
                            while done < times {
                                match session.submit(data, cmd.clone()) {
                                    Ok(ev) => new_events.extend(ev),
                                    Err(e) => {
                                        fail = Some(format!(
                                            "trade {} of {times} was refused: {}",
                                            done + 1,
                                            tidy(&e.to_string())
                                        ));
                                        break;
                                    }
                                }
                                done += 1;
                            }
                            if done > 1 {
                                let _ = write!(line, " ×{done}");
                            }
                        }
                    }
                    Err(e) => {
                        fail = Some(format!(
                            "{} was refused: {}",
                            command_name(&before, &cmd),
                            tidy(&e.to_string())
                        ));
                    }
                }
            } else if line.is_empty() && fail.is_none() {
                line = "nothing to do".into();
            }
            if let (Some(note), true) = (&planned.note, fail.is_none())
                && note != THEN_ACT
            {
                let _ = write!(line, " ({note})");
            }
        }
        line.push_str(&money_change(money(&before, p), money(&session.state, p)));
        for m in session
            .state
            .message_log
            .iter()
            .skip(before.message_log.len())
        {
            if m.player == p && !matches!(m.kind, MessageKind::TurnIncome { .. }) {
                let _ = write!(line, "; {}", crate::seat::message_text(&session.state, m));
            }
        }
        match &fail {
            Some(e) if line.trim().is_empty() || line.starts_with(';') => {
                let _ = writeln!(out, "{n}. NOT DONE — {e}");
            }
            Some(e) => {
                let _ = writeln!(out, "{n}. {line} — but NOT DONE: {e}");
            }
            None => {
                let _ = writeln!(out, "{n}. {line}");
            }
        }
        events.extend(new_events.iter().cloned());

        // Surprises end the batch: the rest was planned without them.
        let s = &session.state;
        let lost: Vec<String> = before
            .units
            .values()
            .filter(|u| u.owner == p)
            .filter(|u| s.units.get(&u.id).is_none_or(|x| x.owner != p))
            .map(|u| format!("u{} {}", u.id.0, unit_name(u.kind)))
            .collect();
        let new_ids: Vec<UnitId> = enemies_in_sight(s, p)
            .difference(&sighted)
            .copied()
            .collect();
        let new_enemies: Vec<String> = new_ids.iter().map(|id| enemy_text(s, *id)).collect();
        let near = near_surprise(s, &orders[i + 1..], &new_ids);
        let ambush = new_events
            .iter()
            .any(|e| matches!(e, GameEvent::AmbushStop { .. }));
        if s.outcome.is_some() {
            let _ = writeln!(out, "The match is over.");
            stopped = Some(n + 1);
            break;
        }
        if !lost.is_empty() {
            let _ = writeln!(out, "   Lost: {}.", lost.join(", "));
        }
        if !new_enemies.is_empty() {
            let _ = writeln!(out, "   New enemies in sight: {}.", new_enemies.join(", "));
            if !near && i + 1 < orders.len() {
                let _ = writeln!(
                    out,
                    "   (none within {SURPRISE_RADIUS} tiles of a unit with orders left: the batch goes on)"
                );
            }
        }
        if fail.is_some() || ambush || !lost.is_empty() || near {
            stopped = Some(n + 1);
            break;
        }
    }
    // The batch is over: a move still pending is kept, so the next look sees what it uncovered.
    let mover = session.undoable_move();
    let seen = keep_move(session, data, p, &mut events);
    if !seen.is_empty() {
        let s = &session.state;
        let list: Vec<String> = seen.iter().map(|id| enemy_text(s, *id)).collect();
        let _ = writeln!(
            out,
            "   u{}'s move uncovered enemies: {}.",
            mover.map_or(0, |u| u.0),
            list.join(", ")
        );
    }
    if let Some(k) = stopped
        && k <= orders.len()
    {
        let which = if k == orders.len() {
            format!("order {k} was")
        } else {
            format!("orders {k}–{} were", orders.len())
        };
        let _ = writeln!(
            out,
            "Stopped: {which} not carried out. Look again (briefing or inspect) and re-plan."
        );
    }
    let log_len = session.log.entries.len();
    seat.observe(&session.state, data, log_len);
    out.push_str(&status_line(&session.state, data, p));
    Report { text: out, events }
}

/// Treasury and which units can still do something.
pub fn status_line(s: &GameState, data: &GameData, p: PlayerId) -> String {
    let q = s.player(p);
    let mut ready = Vec::new();
    let mut acting = Vec::new();
    for u in s.units.values().filter(|u| u.owner == p) {
        if u.is_newly_trained || u.has_acted {
            continue;
        }
        if can_move(s, u.id).is_ok() {
            ready.push(format!("u{}", u.id.0));
        } else {
            acting.push(format!("u{}", u.id.0));
        }
    }
    let units = s.units.values().filter(|u| u.owner == p).count();
    let _ = data;
    format!(
        "Now: {} food, {} gold; units {units}/{}. Not yet moved: {}. Moved, may still act: {}.",
        q.food,
        q.gold,
        q.unit_cap,
        if ready.is_empty() {
            "none".into()
        } else {
            ready.join(" ")
        },
        if acting.is_empty() {
            "none".into()
        } else {
            acting.join(" ")
        }
    )
}

fn command_name(s: &GameState, cmd: &Command) -> String {
    match cmd {
        Command::Attack { target, .. } => format!("the attack on {}", short_target(s, *target)),
        Command::BuildBuilding { kind, pos: at, .. } => {
            format!("building a {} at {}", building_name(*kind), pos(*at))
        }
        Command::TrainUnit { kind, .. } => format!("training {}", unit_name(*kind)),
        Command::StartResearch { tech_id, .. } => format!("researching {}", tech_name(*tech_id)),
        other => format!("{other:?}"),
    }
}

/// What a command did, from the state before and after it.
fn describe(
    before: &GameState,
    after: &GameState,
    data: &GameData,
    p: PlayerId,
    cmd: &Command,
    events: &[GameEvent],
) -> String {
    let hp = |s: &GameState, t: AttackTarget| match t {
        AttackTarget::Unit(id) => s
            .units
            .get(&id)
            .filter(|u| u.owner == before_owner(before, t))
            .map(|u| u.hp),
        AttackTarget::Building(id) => s.buildings.get(&id).map(|b| b.hp),
    };
    let unit_hp = |s: &GameState, id: UnitId| s.units.get(&id).map(|u| u.hp);
    match cmd {
        Command::Attack {
            attacker_id,
            target,
        } => {
            let (t0, t1) = (hp(before, *target).unwrap_or(0), hp(after, *target));
            let (a0, a1) = (
                unit_hp(before, *attacker_id).unwrap_or(0),
                unit_hp(after, *attacker_id),
            );
            format!(
                "u{} attacked {}: theirs {t0}→{}, yours {a0}→{}",
                attacker_id.0,
                short_target(before, *target),
                t1.map_or("0 DESTROYED".into(), |h| h.to_string()),
                a1.map_or("0 DIED".into(), |h| h.to_string())
            )
        }
        Command::Convert { monk_id, target_id } => {
            let won = after.units.get(target_id).is_some_and(|u| u.owner == p);
            format!(
                "u{} tried to convert {}: {}",
                monk_id.0,
                short_target(before, AttackTarget::Unit(*target_id)),
                if won {
                    "CONVERTED, it is yours now"
                } else {
                    "failed"
                }
            )
        }
        Command::Heal { target_id, .. } => format!(
            "healed u{}: {}→{} HP",
            target_id.0,
            unit_hp(before, *target_id).unwrap_or(0),
            unit_hp(after, *target_id).unwrap_or(0)
        ),
        Command::MergeUnit { target_id, .. } => format!(
            "merged into u{}: now {} HP",
            target_id.0,
            unit_hp(after, *target_id).unwrap_or(0)
        ),
        Command::BuildBuilding {
            builder_id,
            kind,
            pos: at,
        } => {
            let id = after.building_at(*at).map(|b| b.id.0).unwrap_or(0);
            format!(
                "placed b{id} {} at {} (unfinished, 50 HP: it completes at your next turn start while u{} stays on it)",
                building_name(*kind),
                pos(*at),
                builder_id.0
            )
        }
        Command::TrainUnit { building_id, kind } => {
            let new: Vec<String> = after
                .units
                .keys()
                .filter(|id| !before.units.contains_key(id))
                .map(|id| format!("u{}", id.0))
                .collect();
            format!(
                "b{} trained {} {} (50 HP; it can act from your next turn)",
                building_id.0,
                unit_name(*kind),
                new.join(" ")
            )
        }
        Command::StartResearch { tech_id, .. } => format!(
            "started researching {} (done at your next turn start)",
            tech_name(*tech_id)
        ),
        Command::CancelResearch => "cancelled the research (refunded)".into(),
        Command::BeginAgeAdvance => {
            "began the Age Up (the new age starts at your next turn start)".into()
        }
        Command::TradeResources { receive } => format!(
            "bought 100 {}",
            match receive {
                Resource::Food => "food",
                Resource::Gold => "gold",
            }
        ),
        Command::FinishBuilding { builder_id } => {
            format!("u{} finished the building", builder_id.0)
        }
        Command::RepairBuilding { target_id, .. } => format!(
            "repaired b{}: {} HP",
            target_id.0,
            after.buildings.get(target_id).map_or(0, |b| b.hp)
        ),
        Command::DemolishBuilding { target_id, .. } => format!("demolished b{}", target_id.0),
        Command::CaptureRelic { monk_id, .. } => format!("u{} took the relic", monk_id.0),
        Command::DonateRelic { church_id, .. } => {
            format!("the relic is in b{} (+gold each turn)", church_id.0)
        }
        Command::ActivateHeroPower {
            hero_id,
            power_index,
        } => {
            let killed = events
                .iter()
                .filter(|e| matches!(e, GameEvent::UnitDied { .. }))
                .count();
            format!(
                "u{} used power {power_index}{}",
                hero_id.0,
                if killed > 0 {
                    format!("; {killed} unit(s) died")
                } else {
                    String::new()
                }
            )
        }
        Command::BuildingAttack {
            building_id,
            target_id,
        } => format!(
            "b{} fired at u{}: {}→{}",
            building_id.0,
            target_id.0,
            unit_hp(before, *target_id).unwrap_or(0),
            unit_hp(after, *target_id).map_or("0 DESTROYED".into(), |h| h.to_string())
        ),
        Command::UpgradeWalls { building_id } => format!(
            "b{} walls now level {}",
            building_id.0,
            after.buildings.get(building_id).map_or(0, |b| b.wall_level)
        ),
        Command::Wait { unit_id } => format!("u{} holds for the turn", unit_id.0),
        Command::ScriptReply { yes } => format!("answered {}", if *yes { "yes" } else { "no" }),
        Command::MoveUnit { .. } | Command::EndTurn => {
            let _ = data;
            "done".into()
        }
    }
}

fn before_owner(s: &GameState, t: AttackTarget) -> PlayerId {
    match t {
        AttackTarget::Unit(id) => s.units.get(&id).map_or(PlayerId(255), |u| u.owner),
        AttackTarget::Building(id) => s.buildings.get(&id).map_or(PlayerId(255), |b| b.owner),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn orders_parse() {
        let data = GameData::load_test();
        let text = std::fs::read_to_string("../Maps/arabia.txt").unwrap();
        let map = aok_engine::data::map::MapFile::from_json(
            aok_engine::data::MapId::new("arabia"),
            &text,
            &data,
        )
        .unwrap();
        let spec = crate::host::spec_for_test(&map);
        let (s, _) = aok_engine::mutation::setup_match(spec, &map, &data).unwrap();
        let p = |v: Value| parse(&v, &s);
        assert_eq!(
            p(json!({"unit": "u3", "move": [5, 7]})),
            Ok(Order::Move {
                unit: UnitId(3),
                to: TilePos::new(5, 7)
            })
        );
        assert_eq!(
            p(json!({"unit": 3, "attack": "b9", "from": "(4,4)"})),
            Ok(Order::Act {
                unit: UnitId(3),
                what: ActKind::Attack(AttackTarget::Building(BuildingId(9))),
                from: Some(TilePos::new(4, 4))
            })
        );
        assert_eq!(
            p(json!({"unit": "u2", "build": "mill", "at": {"x": 1, "y": 2}})),
            Ok(Order::Build {
                unit: UnitId(2),
                kind: BuildingKind::Mill,
                at: TilePos::new(1, 2)
            })
        );
        assert_eq!(
            p(json!({"building": "b1", "train": "Villager"})),
            Ok(Order::Train {
                building: BuildingId(1),
                kind: UnitKind::Villager
            })
        );
        assert_eq!(
            p(json!({"trade": "Gold"})),
            Ok(Order::Trade {
                receive: Resource::Gold,
                times: 1
            })
        );
        assert_eq!(
            p(json!({"trade": "food", "times": 3})),
            Ok(Order::Trade {
                receive: Resource::Food,
                times: 3
            })
        );
        assert!(p(json!({"trade": "food", "times": 0})).is_err());
        assert_eq!(p(json!({"age_up": true})), Ok(Order::AgeUp));
        assert!(p(json!({"unit": "u3"})).is_err());
        assert!(p(json!({"building": "b1", "train": "dragon"})).is_err());
    }
}
