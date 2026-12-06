//! Mission scripts ripped from the original game (`tools/rip_joan_campaign.py`, `Design
//! Docs/TUTORIAL.md`): the original's compiled map scripts as bytecode, with the primitives they
//! call. This module holds the data, the script's state during play and the primitives that only
//! read; `mutation::script` runs the bytecode and applies the actions.
//!
//! The original runs a map's script whenever its action queue is empty. Conditions are read at
//! once; actions (spawns, dialogue, goals, state changes) are queued and applied one by one in
//! order, a line of dialogue or a question waiting for the player. When the queue is empty, the
//! script runs again. `Flag`/`SetFlag` work at once, so a script marks what it has done.

use crate::data::building::BuildingKind;
use crate::data::map::TilePos;
use crate::data::{GameData, TechId, UnitKind};
use crate::state::{BuildingId, GameState, PlayerId, UnitId};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, OnceLock};

/// The shipped scripts, by mission id.
const SCRIPTS: &[(&str, &str)] = &[
    ("joan1", include_str!("../data/missions/joan/joan1.script.json")),
    ("joan2", include_str!("../data/missions/joan/joan2.script.json")),
    ("joan3", include_str!("../data/missions/joan/joan3.script.json")),
    ("joan4", include_str!("../data/missions/joan/joan4.script.json")),
    ("joan5", include_str!("../data/missions/joan/joan5.script.json")),
    ("joan6", include_str!("../data/missions/joan/joan6.script.json")),
];

/// The script `id`, parsed once.
pub fn script(id: &str) -> Option<Arc<ScriptFile>> {
    static CACHE: OnceLock<BTreeMap<&'static str, Arc<ScriptFile>>> = OnceLock::new();
    CACHE
        .get_or_init(|| {
            SCRIPTS
                .iter()
                .map(|(id, text)| {
                    let file = ScriptFile::parse(text)
                        .unwrap_or_else(|e| panic!("script {id}: {e}"));
                    (*id, Arc::new(file))
                })
                .collect()
        })
        .get(id)
        .cloned()
}

/// One mission's script, as `tools/rip_joan_campaign.py` writes it.
#[derive(Clone, Debug, PartialEq)]
pub struct ScriptFile {
    pub mission: String,
    /// Named areas of the map: the tiles of each.
    pub areas: BTreeMap<u32, Vec<TilePos>>,
    /// The tags of objects the map places, by their tile.
    pub tags: Vec<MapTag>,
    /// Units the map stands on buildings, which its format cannot hold: placed at the start.
    pub units_on_buildings: Vec<PlacedUnit>,
    /// The campaign's own characters, by name: a unit kind with the original's stats on top.
    pub characters: BTreeMap<String, Character>,
    /// Every line the script shows, by string id (speakers too).
    pub strings: BTreeMap<u32, String>,
    pub code: Vec<Op>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MapTag {
    pub pos: TilePos,
    pub building: bool,
    pub tags: [u32; 2],
    pub character: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlacedUnit {
    pub kind: UnitKind,
    /// 0-based.
    pub player: u8,
    pub tag: MapTag,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Character {
    pub kind: UnitKind,
    pub name: String,
    pub atk: u32,
    pub def: u32,
    pub speed: u32,
    pub sight: u32,
}

/// One bytecode instruction. Registers: `r0` takes each call's result, `r4` a copy of it.
#[derive(Clone, Debug, PartialEq)]
pub enum Op {
    Call(Prim, Vec<Arg>),
    /// Sets the condition flags from `reg - value`.
    Cmp { reg: u8, value: u32 },
    /// Jumps to op `to` if `cond` holds.
    Branch { cond: Cond, to: usize },
    /// Ends this run if `cond` holds.
    Return(Cond),
    /// `r0` = the memory slot (`width` bytes, zero-extended).
    Load { addr: u32, width: u8 },
    /// The memory slot = `r0`, truncated to `width` bytes.
    Store { addr: u32, width: u8 },
    /// `r4` = `r0`.
    CopyR0ToR4,
}

/// An ARM condition code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cond {
    Always,
    Eq,
    Ne,
    Cs,
    Cc,
    Mi,
    Pl,
    Hi,
    Ls,
    Ge,
    Lt,
    Gt,
    Le,
}

/// A call argument: a number (hash, count, player 1-based) or a kind of thing.
#[derive(Clone, Debug, PartialEq)]
pub enum Arg {
    Num(u32),
    Kind(Kind),
    /// A campaign character: its unit kind and name.
    Character(UnitKind, String),
    Tech(TechId),
    Relic,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    Unit(UnitKind),
    Building(BuildingKind),
}

/// The original's script primitives (`tools/rip_joan_campaign.py` lists their addresses).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Prim {
    // Read at once.
    Flag,
    SetFlag,
    Rand,
    StateOn,
    StateIs,
    StateDays,
    Day,
    IsTurn,
    Alive,
    Dead,
    Count,
    AvgHp,
    DistToArea,
    PlayerDistToArea,
    DistGroups,
    CountKind,
    HasKind,
    NoKind,
    RelicsHeld,
    Age,
    ChurchHoldsRelic,
    CarriesRelic,
    GoalMet,
    Created,
    Researched,
    Food,
    Gold,
    // Queued.
    SpawnOne,
    Spawn,
    SetStat,
    Mark,
    MarkUnits,
    Goal,
    Say,
    Ask,
    SayImage,
    CameraGroup,
    CameraArea,
    Lose,
    /// The group heads for a point (a GROUP_MOVE project, action 0xf).
    AiMove,
    /// The group fights, the second group its priority targets (a BATTLE project, 0x11).
    AiAttack,
    /// The tagged units guard the object with the second tag (a PROTECT project, 0x13).
    AiGuard,
    /// The tagged units guard a point (a PROTECT project, 0x14).
    AiGuardPoint,
    /// The group's first unit builds a building on a point (a BUILD project, 0x15).
    AiBuild,
    SetCanTrain,
    SetCanResearch,
    SetBlackmap,
    SetTownCenterCap,
    SetPowersDisabled,
    SetFocus,
    SetState,
    TagKind,
    TagUnitsNear,
    TagBuildingsNear,
    MoveGroup,
    AddResources,
    Face,
    PlaceItem,
}

impl Prim {
    fn from_name(name: &str) -> Option<Self> {
        use Prim::*;
        Some(match name {
            "Flag" => Flag,
            "SetFlag" => SetFlag,
            "Rand" => Rand,
            "StateOn" => StateOn,
            "StateIs" => StateIs,
            "StateDays" => StateDays,
            "Day" => Day,
            "IsTurn" => IsTurn,
            "Alive" => Alive,
            "Dead" => Dead,
            "Count" => Count,
            "AvgHp" => AvgHp,
            "DistToArea" => DistToArea,
            "PlayerDistToArea" => PlayerDistToArea,
            "DistGroups" => DistGroups,
            "CountKind" => CountKind,
            "HasKind" => HasKind,
            "NoKind" => NoKind,
            "RelicsHeld" => RelicsHeld,
            "Age" => Age,
            "ChurchHoldsRelic" => ChurchHoldsRelic,
            "CarriesRelic" => CarriesRelic,
            "GoalMet" => GoalMet,
            "Created" => Created,
            "Researched" => Researched,
            "Food" => Food,
            "Gold" => Gold,
            "SpawnOne" => SpawnOne,
            "Spawn" => Spawn,
            "SetStat" => SetStat,
            "Mark" => Mark,
            "MarkUnits" => MarkUnits,
            "Goal" => Goal,
            "Say" => Say,
            "Ask" => Ask,
            "SayImage" => SayImage,
            "CameraGroup" => CameraGroup,
            "CameraArea" => CameraArea,
            "Lose" => Lose,
            "AiMove" => AiMove,
            "AiAttack" => AiAttack,
            "AiGuard" => AiGuard,
            "AiGuardPoint" => AiGuardPoint,
            "AiBuild" => AiBuild,
            "SetCanTrain" => SetCanTrain,
            "SetCanResearch" => SetCanResearch,
            "SetBlackmap" => SetBlackmap,
            "SetTownCenterCap" => SetTownCenterCap,
            "SetPowersDisabled" => SetPowersDisabled,
            "SetFocus" => SetFocus,
            "SetState" => SetState,
            "TagKind" => TagKind,
            "TagUnitsNear" => TagUnitsNear,
            "TagBuildingsNear" => TagBuildingsNear,
            "MoveGroup" => MoveGroup,
            "AddResources" => AddResources,
            "Face" => Face,
            "PlaceItem" => PlaceItem,
            _ => return None,
        })
    }

    /// Whether the call is queued as an action rather than answered at once.
    pub fn is_action(self) -> bool {
        self as u8 >= Prim::SpawnOne as u8
    }
}

impl ScriptFile {
    pub fn parse(text: &str) -> Result<Self, String> {
        let v: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let num = |v: &Value| v.as_u64().map(|n| n as u32).ok_or(format!("not a number: {v}"));
        let tile = |v: &Value| -> Result<TilePos, String> {
            Ok(TilePos::new(num(&v[0])? as u16, num(&v[1])? as u16))
        };
        let mut areas = BTreeMap::new();
        for (k, tiles) in v["areas"].as_object().ok_or("no areas")? {
            let tiles = tiles.as_array().ok_or("area")?;
            areas.insert(
                k.parse::<u32>().map_err(|e| e.to_string())?,
                tiles.iter().map(tile).collect::<Result<_, _>>()?,
            );
        }
        let map_tag = |t: &Value| -> Result<MapTag, String> {
            Ok(MapTag {
                pos: tile(&t["pos"])?,
                building: t["building"].as_bool().unwrap_or(false),
                tags: [num(&t["tags"][0])?, num(&t["tags"][1])?],
                character: t["character"].as_str().map(str::to_string),
            })
        };
        let tags = v["tags"]
            .as_array()
            .ok_or("no tags")?
            .iter()
            .map(map_tag)
            .collect::<Result<Vec<_>, _>>()?;
        let mut units_on_buildings = Vec::new();
        for t in v["units_on_buildings"].as_array().into_iter().flatten() {
            let name = t["kind"].as_str().unwrap_or_default();
            units_on_buildings.push(PlacedUnit {
                kind: UnitKind::from_name(name).ok_or(format!("unit {name}"))?,
                player: num(&t["player"])? as u8,
                tag: map_tag(t)?,
            });
        }
        let characters: BTreeMap<String, Character> =
            serde_json::from_value(v["characters"].clone()).map_err(|e| e.to_string())?;
        let mut strings = BTreeMap::new();
        for (k, s) in v["strings"].as_object().ok_or("no strings")? {
            strings.insert(
                k.parse::<u32>().map_err(|e| e.to_string())?,
                s.as_str().unwrap_or_default().to_string(),
            );
        }
        let mut code = Vec::new();
        for op in v["code"].as_array().ok_or("no code")? {
            code.push(parse_op(op, &characters)?);
        }
        Ok(Self {
            mission: v["mission"].as_str().unwrap_or_default().to_string(),
            areas,
            tags,
            units_on_buildings,
            characters,
            strings,
            code,
        })
    }

    /// The tiles of area `hash`; none for an unknown area.
    pub fn area(&self, hash: u32) -> &[TilePos] {
        self.areas.get(&hash).map_or(&[], Vec::as_slice)
    }

    pub fn text(&self, id: u32) -> &str {
        self.strings.get(&id).map_or("", String::as_str)
    }
}

fn parse_cond(s: &str) -> Result<Cond, String> {
    Ok(match s {
        "" => Cond::Always,
        "eq" => Cond::Eq,
        "ne" => Cond::Ne,
        "cs" => Cond::Cs,
        "cc" => Cond::Cc,
        "mi" => Cond::Mi,
        "pl" => Cond::Pl,
        "hi" => Cond::Hi,
        "ls" => Cond::Ls,
        "ge" => Cond::Ge,
        "lt" => Cond::Lt,
        "gt" => Cond::Gt,
        "le" => Cond::Le,
        _ => return Err(format!("condition {s:?}")),
    })
}

fn parse_op(op: &Value, characters: &BTreeMap<String, Character>) -> Result<Op, String> {
    let n = |i: usize| -> Result<u32, String> {
        op[i]
            .as_u64()
            .map(|n| n as u32)
            .ok_or_else(|| format!("op {op}: argument {i}"))
    };
    let s = |i: usize| op[i].as_str().unwrap_or_default();
    Ok(match s(0) {
        "call" => {
            let prim = Prim::from_name(s(1)).ok_or_else(|| format!("primitive {}", s(1)))?;
            let mut args = Vec::new();
            for a in op[2].as_array().ok_or("call arguments")? {
                args.push(match a {
                    Value::Number(x) => Arg::Num(x.as_u64().ok_or("argument")? as u32),
                    Value::String(name) => match characters.get(name) {
                        Some(c) => Arg::Character(c.kind, name.clone()),
                        None => parse_kind(name)?,
                    },
                    _ => return Err(format!("argument {a}")),
                });
            }
            Op::Call(prim, args)
        }
        "cmp" => Op::Cmp {
            reg: n(1)? as u8,
            value: n(2)?,
        },
        "b" => Op::Branch {
            cond: parse_cond(s(1))?,
            to: n(2)? as usize,
        },
        "ret" => Op::Return(parse_cond(s(1))?),
        "load" => Op::Load {
            addr: n(1)?,
            width: n(2)? as u8,
        },
        "store" => Op::Store {
            addr: n(1)?,
            width: n(2)? as u8,
        },
        "mov4" => Op::CopyR0ToR4,
        other => return Err(format!("op {other:?}")),
    })
}

fn parse_kind(name: &str) -> Result<Arg, String> {
    if name == "RELIC" {
        return Ok(Arg::Relic);
    }
    if let Some(k) = UnitKind::from_name(name) {
        return Ok(Arg::Kind(Kind::Unit(k)));
    }
    if let Ok(k) = serde_json::from_value::<BuildingKind>(Value::String(name.into())) {
        return Ok(Arg::Kind(Kind::Building(k)));
    }
    if let Some(t) = TechId::from_name(name) {
        return Ok(Arg::Tech(t));
    }
    Err(format!("unknown kind {name:?}"))
}

// --- State during play ---------------------------------------------------------------------------

/// A script's state (`MissionProgress::script`). Players are 1-based in the script, as in the
/// original; `PlayerId(p - 1)` here.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScriptState {
    pub flags: Vec<u32>,
    pub rand: Vec<u32>,
    /// Hash → (value, day set).
    pub states: BTreeMap<u32, (u32, u32)>,
    /// The few memory slots a script keeps values in (mission 6's cached rolls).
    pub memory: BTreeMap<u32, u32>,
    /// Two tag slots per object, as the original's +0xbc/+0xc0.
    pub unit_tags: BTreeMap<UnitId, [u32; 2]>,
    pub building_tags: BTreeMap<BuildingId, [u32; 2]>,
    /// Actions queued by the script, applied in order.
    pub queue: VecDeque<Action>,
    /// The line of dialogue or question the player is reading now.
    pub dialog: Option<Dialog>,
    /// Bumped by each camera move; the frontend pans when it changes.
    pub camera_seq: u32,
    pub camera: Vec<TilePos>,
    /// Highlighted areas (for player 1) and units.
    pub marked_areas: Vec<u32>,
    pub marked_groups: Vec<u32>,
    /// Goals by key: met or not.
    pub goals: BTreeMap<u32, bool>,
    /// Set by `Lose`: the mission ends lost once the queue is empty.
    pub lost: bool,
    /// Per seat (0-based): a building or unit was made since the script last asked.
    pub created: Vec<bool>,
    pub seats: Vec<SeatSwitches>,
    /// The AI projects the script's orders made (`ScriptProject`), in the order made.
    pub projects: Vec<ScriptProject>,
    /// Stat overrides: a campaign character's, or set by `SetStat`.
    pub stats: BTreeMap<UnitId, StatOverride>,
    /// The campaign characters' names.
    pub names: BTreeMap<UnitId, String>,
}

/// What the original keeps per player and the script switches.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SeatSwitches {
    pub can_train: bool,
    pub can_research: bool,
    pub can_build: bool,
    pub income: bool,
    pub powers_disabled: bool,
    /// The most Town Centers the seat may have.
    pub town_center_cap: Option<u32>,
    /// A fixed unit cap instead of the income-based one.
    pub unit_cap: Option<u32>,
    /// The tag of the unit the camera starts the seat's turn on.
    pub focus: u32,
}

impl Default for SeatSwitches {
    fn default() -> Self {
        Self {
            can_train: true,
            can_research: true,
            can_build: true,
            income: true,
            powers_disabled: false,
            town_center_cap: None,
            unit_cap: None,
            focus: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatOverride {
    pub atk: Option<u32>,
    pub def: Option<u32>,
    pub sight: Option<u32>,
    pub speed: Option<u32>,
}

/// A script order to a seat's units: one of the original's TacticalManager projects, which the
/// seat's AI carries out (`ai::ds`, ROM Findings/AI.md §9). Script projects have priority 10.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScriptProject {
    pub seat: PlayerId,
    /// The script tag the order named (+0x50); a later order for the same tag joins it.
    pub tag: u32,
    pub kind: ProjectKind,
    /// The units in the project, in the order they joined. A unit is in one move, battle or
    /// guard project at a time.
    pub members: Vec<UnitId>,
    /// Ended: its members are free for the AI's own projects.
    pub done: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProjectKind {
    /// GROUP_MOVE (type 1): head for `to`. With `release`, a unit leaves the project after one
    /// turn's move.
    GroupMove { to: TilePos, release: bool },
    /// BATTLE (type 2): fight; `targets` are priority targets, and the project ends once the
    /// last of them falls.
    Battle { targets: Vec<Target> },
    /// PROTECT (type 3): guard an object (the project ends when it falls) or a point.
    Protect {
        object: Option<Target>,
        point: Option<TilePos>,
    },
    /// BUILD (type 4): `builder` builds `kind` at `site`, or where the AI chooses when `site`
    /// is no longer usable.
    Build {
        builder: UnitId,
        kind: BuildingKind,
        site: Option<TilePos>,
    },
}

/// A unit or building a project aims at.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Target {
    Unit(UnitId),
    Building(BuildingId),
}

impl Target {
    /// Whether it still stands.
    pub fn alive(self, state: &GameState) -> bool {
        match self {
            Target::Unit(id) => state
                .units
                .get(&id)
                .is_some_and(|u| u.hp > 0 && u.pos.is_some()),
            Target::Building(id) => state.buildings.get(&id).is_some_and(|b| b.hp > 0),
        }
    }

    pub fn pos(self, state: &GameState) -> Option<TilePos> {
        match self {
            Target::Unit(id) => state.units.get(&id).and_then(|u| u.pos),
            Target::Building(id) => state.buildings.get(&id).map(|b| b.pos),
        }
    }
}

/// A queued action: the primitive and its arguments.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Action {
    pub prim: Prim,
    pub args: Vec<u32>,
    pub kind: Option<Kind>,
    /// A campaign character to spawn (`ScriptFile::characters`).
    pub character: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dialog {
    pub speaker: String,
    pub text: String,
    /// For a question: the state its answer goes to (yes = 1, no = 0).
    pub ask: Option<u32>,
}

// --- Reading the game ----------------------------------------------------------------------------

/// The seat a 1-based script player names.
pub fn seat(state: &GameState, p: u32) -> Option<PlayerId> {
    let i = p.checked_sub(1)? as usize;
    (i < state.players.len()).then_some(PlayerId(i as u8))
}

/// Living units with `tag` in either slot.
pub fn group_units(state: &GameState, tag: u32) -> Vec<UnitId> {
    if tag == 0 {
        return Vec::new();
    }
    let s = &state.mission.script;
    s.unit_tags
        .iter()
        .filter(|(id, t)| t.contains(&tag) && state.units.get(id).is_some_and(|u| u.hp > 0))
        .map(|(id, _)| *id)
        .collect()
}

/// Standing buildings with `tag` in either slot.
pub fn group_buildings(state: &GameState, tag: u32) -> Vec<BuildingId> {
    if tag == 0 {
        return Vec::new();
    }
    let s = &state.mission.script;
    s.building_tags
        .iter()
        .filter(|(id, t)| t.contains(&tag) && state.buildings.get(id).is_some_and(|b| b.hp > 0))
        .map(|(id, _)| *id)
        .collect()
}

/// The group's living members: units, then buildings.
pub fn group_targets(state: &GameState, tag: u32) -> Vec<Target> {
    let units = group_units(state, tag).into_iter().map(Target::Unit);
    let buildings = group_buildings(state, tag)
        .into_iter()
        .map(Target::Building);
    units.chain(buildings).collect()
}

/// The unit's move, battle or guard project, if it is in one that has not ended.
pub fn unit_project(state: &GameState, unit: UnitId) -> Option<usize> {
    state.mission.script.projects.iter().position(|p| {
        !p.done && !matches!(p.kind, ProjectKind::Build { .. }) && p.members.contains(&unit)
    })
}

/// Where the group's members stand: each unit's tile, each building's footprint.
pub fn group_tiles(state: &GameState, data: &GameData, tag: u32) -> Vec<TilePos> {
    let mut out: Vec<TilePos> = group_units(state, tag)
        .iter()
        .filter_map(|id| state.units[id].pos)
        .collect();
    for id in group_buildings(state, tag) {
        let b = &state.buildings[&id];
        out.extend(state.map.footprint(b.pos, data.buildings[&b.kind].footprint));
    }
    out
}

/// Living objects of `player` of `kind` (buildings counted whether finished or not).
pub fn count_kind(state: &GameState, player: PlayerId, kind: Kind) -> u32 {
    match kind {
        Kind::Unit(k) => state
            .units
            .values()
            .filter(|u| u.owner == player && u.kind == k && u.hp > 0)
            .count() as u32,
        Kind::Building(k) => state
            .buildings
            .values()
            .filter(|b| b.owner == player && b.kind == k && b.hp > 0)
            .count() as u32,
    }
}

/// Relics `player` holds: carried by its units or kept in its Churches.
pub fn relics_held(state: &GameState, player: PlayerId) -> u32 {
    let carried = state
        .units
        .values()
        .filter(|u| u.owner == player && u.carried_relic)
        .count();
    let kept = state
        .buildings
        .values()
        .filter(|b| b.owner == player && b.has_relic)
        .count();
    (carried + kept) as u32
}

/// The original's 0..=100 HP percentage, averaged over the group's living members.
pub fn average_hp(state: &GameState, tag: u32) -> u32 {
    let mut hp: Vec<u32> = group_units(state, tag)
        .iter()
        .map(|id| state.units[id].hp)
        .collect();
    hp.extend(
        group_buildings(state, tag)
            .iter()
            .map(|id| state.buildings[id].hp),
    );
    if hp.is_empty() {
        0
    } else {
        hp.iter().sum::<u32>() / hp.len() as u32
    }
}

/// The original's "far away" when nothing is there to measure.
pub const FAR: u32 = 10_000;

/// The least Manhattan distance from one of `from` to one of `to`.
pub fn distance(state: &GameState, from: &[TilePos], to: &[TilePos]) -> u32 {
    from.iter()
        .flat_map(|a| to.iter().map(move |b| state.map.manhattan(*a, *b)))
        .min()
        .unwrap_or(FAR)
}
