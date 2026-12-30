//! What a learning agent sees, as fixed-layout arrays (aok-rl/README.md, "Observations"). Every
//! observation is built from the player's belief state (`aok_engine::ai::belief_state`): what a
//! human of that team could know, never the real state.
//!
//! - `cat`: categorical planes, `CAT_PLANES × size × size` bytes, each a small vocabulary that
//!   the network embeds (0 always means "nothing here" or "unknown").
//! - `num`: numeric planes, `NUM_PLANES × size × size` bytes, 0–255 for 0–1.
//! - `globals`: `GLOBALS` floats for the player as a whole, then `SCORE_GLOBALS` more with
//!   `score_globals` on, then `MODE_GLOBALS` more with `mode_globals` on, then `OPTION_GLOBALS`
//!   more with `option_globals` on.
//!
//! The map sits in the top-left corner; tiles past its edge have `ON_MAP` = 0.
//!
//! Version 2 (`encode_v2`, aok-rl/NETWORK.md) has its own planes, at the map's own size.

use aok_engine::ai::{Features, Threat, extract_features};
use aok_engine::data::building::BuildingKind;
use aok_engine::data::map::{PickupKind, ResourceTileKind, TilePos};
use aok_engine::data::unit::Ability;
use aok_engine::data::{Age, CivId, Flag, GameData, TechId, TerrainType, UnitKind};
use aok_engine::modifier::{effective_atk, effective_def, effective_range, ribbons};
use aok_engine::state::{
    AttackTarget, GameState, PendingKind, PlayerId, UnitInstance, VictoryCondition, VisibilityState,
};
use aok_engine::systems::movement::effective_speed;
use serde::{Deserialize, Serialize};

/// Building kinds, in declaration order (`BuildingKind` is not a `name_enum`).
pub const BUILDING_KINDS: usize = BuildingKind::Wonder as usize + 1;

/// Categorical planes, with their vocabulary sizes.
pub const CAT_PLANES: [(&str, usize); 6] = [
    ("terrain", TerrainType::COUNT + 1),
    ("unit_kind", UnitKind::COUNT + 1),
    ("unit_owner", 4),
    ("building_kind", BUILDING_KINDS + 1),
    ("building_owner", 4),
    // None, wheat, gold deposit, fish, goat, coin.
    ("map_object", 6),
];

pub const NUM_PLANES: [&str; 22] = [
    "on_map",
    "visible",
    "fog",
    "unit_hp",
    "unit_moved",
    "unit_acted",
    "unit_newly_trained",
    "unit_move_points",
    "unit_carries_relic",
    "building_hp",
    "building_complete",
    "building_active",
    "building_has_relic",
    "building_has_fired",
    "building_placed_this_turn",
    "wall_level",
    "relic",
    "ruin",
    "white_flag",
    "mill_flag",
    "threat_to_me",
    "threat_from_me",
];

/// Owners relative to the observer.
const OWN: u8 = 1;
const ALLY: u8 = 2;
const ENEMY: u8 = 3;

/// Global features: own economy and research, the round, civilizations, the hand-written
/// evaluation's features (ARCHITECTURE.md §14.7).
pub const GLOBALS: usize = 12 + 4 + TechId::COUNT + 2 * CivId::COUNT + ENCODED_FEATURES;

/// The scripted AI's features in the globals: the first 25, so checkpoints keep their input size
/// when the AI gains features (`Feature::Resting` came later).
pub const ENCODED_FEATURES: usize = 25;

/// Optional global features, appended after `GLOBALS`: the four score categories and the total
/// (REQUIREMENTS.md §13.4), own and the leading enemy's. Scores are public in the game.
pub const SCORE_GLOBALS: usize = 10;

/// Optional global features, appended after the score features: the match's settings, so one
/// network can play them all. Victory (conquest, wonder, time limit), fog of war, blackmap, and
/// the map's width and height in 64ths.
pub const MODE_GLOBALS: usize = 7;

/// Optional global features, appended after the mode features: the match options that change
/// play (REQUIREMENTS.md §13.2). Heroes, civilization specials, garrison bonus, building
/// attacks, Town Center walls, wrapping map, Joan's conversion.
pub const OPTION_GLOBALS: usize = 7;

/// The number of global features.
pub fn globals_len(extras: Extras) -> usize {
    GLOBALS
        + if extras.score_globals {
            SCORE_GLOBALS
        } else {
            0
        }
        + if extras.mode_globals { MODE_GLOBALS } else { 0 }
        + if extras.option_globals {
            OPTION_GLOBALS
        } else {
            0
        }
}

/// Which optional features an observation has.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Extras {
    pub score_globals: bool,
    pub mode_globals: bool,
    pub option_globals: bool,
}

/// What an observation's arrays look like, for sizing a network (`spec()` in Python).
#[derive(Clone, Debug, Serialize)]
pub struct Spec {
    /// 1: `encode`; 2: `encode_v2`.
    pub version: u8,
    /// Version 1: the grid's side. Version 2: the largest map side allowed.
    pub size: usize,
    pub cat_planes: Vec<(&'static str, usize)>,
    pub num_planes: Vec<&'static str>,
    pub globals: usize,
    /// The globals end with `SCORE_GLOBALS` score features, then `MODE_GLOBALS` mode features,
    /// then `OPTION_GLOBALS` option features.
    pub score_globals: bool,
    pub mode_globals: bool,
    pub option_globals: bool,
    pub action_types: usize,
    pub action_items: usize,
    pub action_ints: usize,
    pub action_floats: usize,
    /// Version 2: `unit_table`, one row per `unit_kind` value. Empty in version 1.
    pub unit_table: Vec<Vec<f32>>,
    /// Version 2: where the unit kinds start in the action item vocabulary.
    pub unit_items: usize,
}

impl Spec {
    pub fn new(size: usize, extras: Extras, version: u8, data: &GameData) -> Self {
        let v2 = version >= 2;
        Self {
            version,
            size,
            cat_planes: if v2 {
                CAT_PLANES_V2.to_vec()
            } else {
                CAT_PLANES.to_vec()
            },
            num_planes: if v2 {
                NUM_PLANES_V2.to_vec()
            } else {
                NUM_PLANES.to_vec()
            },
            globals: globals_len(extras),
            score_globals: extras.score_globals,
            mode_globals: extras.mode_globals,
            option_globals: extras.option_globals,
            action_types: crate::action::ACTION_TYPES,
            action_items: crate::action::ACTION_ITEMS,
            action_ints: crate::action::ACTION_INTS,
            action_floats: if v2 {
                crate::action::ACTION_FLOATS_V2
            } else {
                crate::action::ACTION_FLOATS
            },
            unit_table: if v2 { unit_table(data) } else { Vec::new() },
            unit_items: crate::action::UNIT_ITEMS,
        }
    }
}

/// The arrays of one observation.
#[derive(Clone, Debug)]
pub struct Planes {
    pub cat: Vec<u8>,
    pub num: Vec<u8>,
    /// The grid: `size × size` in version 1, the map's own size in version 2.
    pub width: usize,
    pub height: usize,
    pub globals: Vec<f32>,
    /// The hand-written evaluation's features of the belief state, unscaled (reward shaping).
    pub features: Features,
}

fn byte(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// Encodes `belief` (`player`'s view) on a `size × size` grid. `max_rounds` scales the round;
/// `extras` appends the optional features.
pub fn encode(
    belief: &GameState,
    data: &GameData,
    player: PlayerId,
    size: usize,
    max_rounds: u32,
    extras: Extras,
) -> Planes {
    let area = size * size;
    let mut cat = vec![0u8; CAT_PLANES.len() * area];
    let mut num = vec![0u8; NUM_PLANES.len() * area];
    let map = &belief.map;
    let team = belief.team_of(player);
    let vis = &belief.visibility[&team];
    let at = |plane: usize, p: TilePos| plane * area + usize::from(p.y) * size + usize::from(p.x);
    let owner = |o: PlayerId| {
        if o == player {
            OWN
        } else if belief.are_friendly(o, player) {
            ALLY
        } else {
            ENEMY
        }
    };

    for y in 0..map.height.min(size as u16) {
        for x in 0..map.width.min(size as u16) {
            let p = TilePos::new(x, y);
            num[at(0, p)] = 255;
            let v = vis.get(map, p);
            match v {
                VisibilityState::Visible => num[at(1, p)] = 255,
                VisibilityState::FogOfWar => num[at(2, p)] = 255,
                VisibilityState::Blackmap => continue,
            }
            cat[at(0, p)] = (map.terrain(p).index() + 1) as u8;
        }
    }
    let seen = |p: TilePos| {
        usize::from(p.x) < size
            && usize::from(p.y) < size
            && vis.get(map, p) != VisibilityState::Blackmap
    };
    let visible = |p: TilePos| seen(p) && vis.get(map, p) == VisibilityState::Visible;

    for (p, kind) in &map.resource_tiles {
        if seen(*p) {
            cat[at(5, *p)] = match kind {
                ResourceTileKind::Wheat => 1,
                ResourceTileKind::GoldDeposit => 2,
            };
        }
    }
    for p in &map.fish {
        if seen(*p) {
            cat[at(5, *p)] = 3;
        }
    }
    // Pickups, relics and Ruins can be taken by others unseen: shown only while in sight.
    for (p, kind) in &map.pickups {
        if visible(*p) {
            cat[at(5, *p)] = match kind {
                PickupKind::Goat => 4,
                PickupKind::Coin => 5,
            };
        }
    }
    for p in &map.relics {
        if visible(*p) {
            num[at(16, *p)] = 255;
        }
    }
    for p in &map.ruins {
        if seen(*p) {
            num[at(17, *p)] = 255;
        }
    }
    for (p, owners) in &map.white_flag_tiles {
        if seen(*p) && owners.iter().any(|b| belief.buildings.contains_key(b)) {
            num[at(18, *p)] = 255;
        }
    }
    for (p, owners) in &map.mill_flag_tiles {
        if seen(*p) && owners.iter().any(|b| belief.buildings.contains_key(b)) {
            num[at(19, *p)] = 255;
        }
    }

    // The belief state holds only the enemy units in sight and the enemy buildings remembered.
    for u in belief.units.values() {
        let Some(p) = u.pos else { continue };
        if usize::from(p.x) >= size || usize::from(p.y) >= size {
            continue;
        }
        cat[at(1, p)] = (u.kind.index() + 1) as u8;
        cat[at(2, p)] = owner(u.owner);
        num[at(3, p)] = byte(u.hp as f32 / 100.0);
        num[at(4, p)] = if u.has_moved { 255 } else { 0 };
        num[at(5, p)] = if u.has_acted { 255 } else { 0 };
        num[at(6, p)] = if u.is_newly_trained { 255 } else { 0 };
        num[at(7, p)] = byte(u.move_points as f32 / 16.0);
        num[at(8, p)] = if u.carried_relic { 255 } else { 0 };
    }
    for b in belief.buildings.values() {
        let fp = data.buildings[&b.kind].footprint;
        for p in map.footprint(b.pos, fp) {
            if usize::from(p.x) >= size || usize::from(p.y) >= size {
                continue;
            }
            cat[at(3, p)] = (b.kind as usize + 1) as u8;
            cat[at(4, p)] = owner(b.owner);
            num[at(9, p)] = byte(b.hp as f32 / 100.0);
            num[at(10, p)] = if b.is_complete { 255 } else { 0 };
            num[at(11, p)] = if b.is_active { 255 } else { 0 };
            num[at(12, p)] = if b.has_relic { 255 } else { 0 };
            num[at(13, p)] = if b.has_fired { 255 } else { 0 };
            num[at(14, p)] = if b.placed_this_turn { 255 } else { 0 };
            num[at(15, p)] = byte(f32::from(b.wall_level) / 4.0);
        }
    }

    let threat = Threat::compute(belief, data, player);
    let posed = Threat::posed_by(belief, data, player);
    for y in 0..map.height.min(size as u16) {
        for x in 0..map.width.min(size as u16) {
            let p = TilePos::new(x, y);
            num[at(20, p)] = byte(threat.at(p) / 100.0);
            num[at(21, p)] = byte(posed.at(p) / 100.0);
        }
    }

    let features = extract_features(belief, data, player);
    let globals = all_globals(belief, player, max_rounds, extras, &features);
    Planes {
        cat,
        num,
        width: size,
        height: size,
        globals,
        features,
    }
}

/// The globals with the optional score and mode features.
fn all_globals(
    belief: &GameState,
    player: PlayerId,
    max_rounds: u32,
    extras: Extras,
    features: &Features,
) -> Vec<f32> {
    let map = &belief.map;
    let mut globals = globals(belief, player, max_rounds, features);
    if extras.score_globals {
        let leader = belief
            .players
            .iter()
            .filter(|q| !belief.are_friendly(q.id, player))
            .map(|q| q.score)
            .max_by_key(|s| s.total)
            .unwrap_or_default();
        for s in [belief.player(player).score, leader] {
            globals.extend(
                [s.military, s.economy, s.research, s.exploration, s.total]
                    .map(|v| f32::from(v) / 1000.0),
            );
        }
    }
    if extras.mode_globals {
        let c = &belief.config;
        let flag = |b: bool| if b { 1.0 } else { 0.0 };
        globals.extend([
            flag(c.victory_condition == VictoryCondition::Conquest),
            flag(matches!(
                c.victory_condition,
                VictoryCondition::Wonder { .. }
            )),
            flag(matches!(
                c.victory_condition,
                VictoryCondition::TimeLimit { .. }
            )),
            flag(c.fog_of_war),
            flag(c.blackmap),
            f32::from(map.width) / 64.0,
            f32::from(map.height) / 64.0,
        ]);
    }
    if extras.option_globals {
        let c = &belief.config;
        let flag = |b: bool| if b { 1.0 } else { 0.0 };
        globals.extend([
            flag(c.heroes_enabled),
            flag(c.civ_specials),
            flag(c.garrison_bonus),
            flag(c.building_attacks),
            flag(c.tc_walls),
            flag(c.wrap_map),
            flag(c.hero_conversion),
        ]);
    }
    globals
}

fn globals(belief: &GameState, player: PlayerId, max_rounds: u32, features: &Features) -> Vec<f32> {
    let p = belief.player(player);
    let own_units = belief.units.values().filter(|u| u.owner == player).count();
    let alive = |q: &&aok_engine::state::PlayerState| q.defeated_round.is_none();
    let enemies: Vec<_> = belief
        .players
        .iter()
        .filter(alive)
        .filter(|q| !belief.are_friendly(q.id, player))
        .collect();
    let pending = p.pending_research.as_ref().map(|r| &r.kind);
    let mut g = vec![
        p.food as f32 / 1000.0,
        p.gold as f32 / 1000.0,
        p.turn_income as f32 / 100.0,
        p.unit_cap as f32 / 50.0,
        own_units as f32 / 50.0,
        f32::from(p.score.total) / 1000.0,
        f32::from(p.ruins_explored) / 5.0,
        if matches!(pending, Some(PendingKind::Tech(_))) {
            1.0
        } else {
            0.0
        },
        if matches!(pending, Some(PendingKind::AgeAdvance)) {
            1.0
        } else {
            0.0
        },
        belief.round_number as f32 / 100.0,
        belief.round_number as f32 / max_rounds.max(1) as f32,
        enemies.len() as f32,
    ];
    for age in [Age::Dark, Age::Feudal, Age::Castle, Age::Imperial] {
        g.push(if p.age == age { 1.0 } else { 0.0 });
    }
    let mut techs = vec![0.0; TechId::COUNT];
    for t in &p.researched_techs {
        techs[t.index()] = 1.0;
    }
    g.extend(techs);
    let mut civs = vec![0.0; 2 * CivId::COUNT];
    civs[p.civ.index()] = 1.0;
    if let Some(e) = enemies.first() {
        civs[CivId::COUNT + e.civ.index()] = 1.0;
    }
    g.extend(civs);
    let encoded = &features.values[..ENCODED_FEATURES];
    g.extend(encoded.iter().map(|v| v / 100.0));
    debug_assert_eq!(g.len(), GLOBALS);
    g
}

// Version 2 (aok-rl/NETWORK.md, "Board input, per tile").

pub const CAT_PLANES_V2: [(&str, usize); 4] = [
    ("terrain", TerrainType::COUNT + 1),
    ("unit_kind", UnitKind::COUNT + 1),
    ("building_kind", BUILDING_KINDS + 1),
    // None, wheat, gold deposit, fish, goat, coin.
    ("map_object", 6),
];

pub const NUM_PLANES_V2: [&str; 38] = [
    "on_map",
    "visible",
    "fog",
    "relic",
    "ruin",
    "white_flag",
    "mill_flag",
    "unit_own",
    "unit_ally",
    "unit_enemy",
    "unit_hp",
    "unit_moved",
    "unit_acted",
    "unit_newly_trained",
    "unit_move_points",
    "unit_carries_relic",
    "unit_atk",
    "unit_def",
    "unit_range",
    "unit_speed",
    "unit_ribbons",
    "unit_power",
    "unit_power_atk",
    "unit_power_def",
    "unit_remembered",
    "unit_seen_age",
    "building_own",
    "building_ally",
    "building_enemy",
    "building_hp",
    "building_complete",
    "building_active",
    "building_has_relic",
    "building_has_fired",
    "building_placed_this_turn",
    "wall_level",
    "threat_to_me",
    "threat_from_me",
];

/// Indices into `NUM_PLANES_V2`.
mod n2 {
    pub const ON_MAP: usize = 0;
    pub const VISIBLE: usize = 1;
    pub const FOG: usize = 2;
    pub const RELIC: usize = 3;
    pub const RUIN: usize = 4;
    pub const WHITE_FLAG: usize = 5;
    pub const MILL_FLAG: usize = 6;
    /// Own, ally, enemy: `UNIT_OWNER + owner − 1`.
    pub const UNIT_OWNER: usize = 7;
    pub const UNIT_HP: usize = 10;
    pub const UNIT_MOVED: usize = 11;
    pub const UNIT_ACTED: usize = 12;
    pub const UNIT_NEW: usize = 13;
    pub const UNIT_MOVE_POINTS: usize = 14;
    pub const UNIT_RELIC: usize = 15;
    pub const UNIT_ATK: usize = 16;
    pub const UNIT_DEF: usize = 17;
    pub const UNIT_RANGE: usize = 18;
    pub const UNIT_SPEED: usize = 19;
    pub const UNIT_RIBBONS: usize = 20;
    pub const UNIT_POWER: usize = 21;
    pub const UNIT_POWER_ATK: usize = 22;
    pub const UNIT_POWER_DEF: usize = 23;
    pub const UNIT_REMEMBERED: usize = 24;
    pub const UNIT_SEEN_AGE: usize = 25;
    pub const BUILDING_OWNER: usize = 26;
    pub const BUILDING_HP: usize = 29;
    pub const BUILDING_COMPLETE: usize = 30;
    pub const BUILDING_ACTIVE: usize = 31;
    pub const BUILDING_RELIC: usize = 32;
    pub const BUILDING_FIRED: usize = 33;
    pub const BUILDING_PLACED: usize = 34;
    pub const WALL_LEVEL: usize = 35;
    pub const THREAT_TO_ME: usize = 36;
    pub const THREAT_FROM_ME: usize = 37;
}

/// Columns of `unit_table`: base ATK, DEF, range, speed, sight, food and gold cost (7); combat
/// type (4); category (7); abilities; hero, mercenary, unconvertible, combat unit (4); convert
/// rate, heal amount (2).
pub const UNIT_TABLE_COLS: usize = 7 + 4 + 7 + <Ability as Flag>::ALL.len() + 4 + 2;

/// Every unit kind's static record, one row per `unit_kind` value; row 0 (no unit) is zeros.
/// Heroes store ATK, DEF and cost 0: theirs depend on the age (REQUIREMENTS.md §8.2).
pub fn unit_table(data: &GameData) -> Vec<Vec<f32>> {
    let flag = |b: bool| if b { 1.0 } else { 0.0 };
    let mut rows = vec![vec![0.0; UNIT_TABLE_COLS]];
    for kind in UnitKind::ALL {
        let Some(u) = data.units.get(kind) else {
            rows.push(vec![0.0; UNIT_TABLE_COLS]);
            continue;
        };
        let mut r = vec![
            u.attack_stat as f32 / 400.0,
            u.defense_stat as f32 / 400.0,
            f32::from(u.attack_range) / 4.0,
            f32::from(u.speed) / 16.0,
            f32::from(u.sight) / 12.0,
            u.cost_food as f32 / 300.0,
            u.cost_gold as f32 / 300.0,
        ];
        let mut one_hot = |k: usize, n: usize| r.extend((0..n).map(|i| flag(i == k)));
        one_hot(u.unit_type as usize, 4);
        one_hot(u.category as usize, 7);
        r.extend(
            <Ability as Flag>::ALL
                .iter()
                .map(|a| flag(u.abilities.contains(*a))),
        );
        r.extend([
            flag(u.is_hero),
            flag(u.is_mercenary),
            flag(u.unconvertible),
            flag(u.combat_unit),
            f32::from(u.convert_rate) / 40.0,
            f32::from(u.heal_amount) / 30.0,
        ]);
        debug_assert_eq!(r.len(), UNIT_TABLE_COLS);
        rows.push(r);
    }
    rows
}

/// A unit's stats after techs, civilization, ribbons, hero powers and its tile.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct UnitStats {
    pub atk: u32,
    pub def: u32,
    pub range: u32,
    pub speed: u32,
    pub ribbons: u8,
}

/// `unit`'s stats in `state`, with no particular opponent: what the in-game battle preview
/// shows a human (REQUIREMENTS.md §9.2).
pub fn unit_stats(state: &GameState, data: &GameData, unit: &UnitInstance) -> UnitStats {
    UnitStats {
        atk: effective_atk(state, data, unit.id, None, false),
        def: effective_def(state, data, AttackTarget::Unit(unit.id), None),
        range: effective_range(state, data, unit.id),
        speed: effective_speed(state, data, unit),
        ribbons: ribbons(unit, &data.units[&unit.kind]),
    }
}

/// An enemy unit out of sight, where its seat last saw it (aok-rl/NETWORK.md, "Enemy memory").
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Ghost {
    pub pos: TilePos,
    pub kind: UnitKind,
    pub owner: PlayerId,
    pub hp: u32,
    pub stats: UnitStats,
    /// The round it was last seen.
    pub round: u32,
}

/// `ln(1 + x / scale) / ln(1 + cap / scale)`: linear near 0, saturating at `cap`.
fn log_scale(x: f32, scale: f32, cap: f32) -> f32 {
    (1.0 + x.max(0.0) / scale).ln() / (1.0 + cap / scale).ln()
}

/// Encodes `belief` (`player`'s view) at the map's own size, with `ghosts` (enemy units the seat
/// remembers out of sight). `max_rounds` scales the round; `extras` appends the optional globals.
pub fn encode_v2(
    belief: &GameState,
    data: &GameData,
    player: PlayerId,
    max_rounds: u32,
    extras: Extras,
    ghosts: &[Ghost],
) -> Planes {
    let map = &belief.map;
    let (width, height) = (usize::from(map.width), usize::from(map.height));
    let area = width * height;
    let mut cat = vec![0u8; CAT_PLANES_V2.len() * area];
    let mut num = vec![0u8; NUM_PLANES_V2.len() * area];
    let team = belief.team_of(player);
    let vis = &belief.visibility[&team];
    let at = |plane: usize, p: TilePos| plane * area + usize::from(p.y) * width + usize::from(p.x);
    let owner = |o: PlayerId| {
        if o == player {
            OWN
        } else if belief.are_friendly(o, player) {
            ALLY
        } else {
            ENEMY
        }
    };
    let flag = |b: bool| if b { 255 } else { 0 };

    for y in 0..map.height {
        for x in 0..map.width {
            let p = TilePos::new(x, y);
            num[at(n2::ON_MAP, p)] = 255;
            match vis.get(map, p) {
                VisibilityState::Visible => num[at(n2::VISIBLE, p)] = 255,
                VisibilityState::FogOfWar => num[at(n2::FOG, p)] = 255,
                VisibilityState::Blackmap => continue,
            }
            cat[at(0, p)] = (map.terrain(p).index() + 1) as u8;
        }
    }
    let seen = |p: TilePos| vis.get(map, p) != VisibilityState::Blackmap;
    let visible = |p: TilePos| vis.get(map, p) == VisibilityState::Visible;
    for (p, kind) in &map.resource_tiles {
        if seen(*p) {
            cat[at(3, *p)] = match kind {
                ResourceTileKind::Wheat => 1,
                ResourceTileKind::GoldDeposit => 2,
            };
        }
    }
    for p in &map.fish {
        if seen(*p) {
            cat[at(3, *p)] = 3;
        }
    }
    // Pickups, relics and Ruins can be taken by others unseen: shown only while in sight.
    for (p, kind) in &map.pickups {
        if visible(*p) {
            cat[at(3, *p)] = match kind {
                PickupKind::Goat => 4,
                PickupKind::Coin => 5,
            };
        }
    }
    for p in &map.relics {
        if visible(*p) {
            num[at(n2::RELIC, *p)] = 255;
        }
    }
    for p in &map.ruins {
        if seen(*p) {
            num[at(n2::RUIN, *p)] = 255;
        }
    }
    for (p, owners) in &map.white_flag_tiles {
        if seen(*p) && owners.iter().any(|b| belief.buildings.contains_key(b)) {
            num[at(n2::WHITE_FLAG, *p)] = 255;
        }
    }
    for (p, owners) in &map.mill_flag_tiles {
        if seen(*p) && owners.iter().any(|b| belief.buildings.contains_key(b)) {
            num[at(n2::MILL_FLAG, *p)] = 255;
        }
    }

    let put_stats = |num: &mut Vec<u8>, p: TilePos, s: &UnitStats| {
        num[at(n2::UNIT_ATK, p)] = byte(s.atk as f32 / 400.0);
        num[at(n2::UNIT_DEF, p)] = byte(s.def as f32 / 400.0);
        num[at(n2::UNIT_RANGE, p)] = byte(s.range as f32 / 4.0);
        num[at(n2::UNIT_SPEED, p)] = byte(s.speed as f32 / 16.0);
        num[at(n2::UNIT_RIBBONS, p)] = byte(f32::from(s.ribbons) / 3.0);
    };
    // Ghosts only stand on tiles out of sight, where the belief state has no enemy unit.
    for g in ghosts {
        let p = g.pos;
        cat[at(1, p)] = (g.kind.index() + 1) as u8;
        num[at(n2::UNIT_OWNER + usize::from(owner(g.owner)) - 1, p)] = 255;
        num[at(n2::UNIT_HP, p)] = byte(g.hp as f32 / 100.0);
        put_stats(&mut num, p, &g.stats);
        num[at(n2::UNIT_REMEMBERED, p)] = 255;
        let age = belief.round_number.saturating_sub(g.round) as f32;
        num[at(n2::UNIT_SEEN_AGE, p)] = byte(log_scale(age, 1.0, 20.0));
    }
    for u in belief.units.values() {
        let Some(p) = u.pos else { continue };
        cat[at(1, p)] = (u.kind.index() + 1) as u8;
        num[at(n2::UNIT_OWNER + usize::from(owner(u.owner)) - 1, p)] = 255;
        num[at(n2::UNIT_HP, p)] = byte(u.hp as f32 / 100.0);
        num[at(n2::UNIT_MOVED, p)] = flag(u.has_moved);
        num[at(n2::UNIT_ACTED, p)] = flag(u.has_acted);
        num[at(n2::UNIT_NEW, p)] = flag(u.is_newly_trained);
        num[at(n2::UNIT_MOVE_POINTS, p)] = byte(u.move_points as f32 / 16.0);
        num[at(n2::UNIT_RELIC, p)] = flag(u.carried_relic);
        put_stats(&mut num, p, &unit_stats(belief, data, u));
        if let Some(m) = &u.stat_mod {
            num[at(n2::UNIT_POWER, p)] = 255;
            num[at(n2::UNIT_POWER_ATK, p)] = byte(m.atk_pct as f32 / 100.0);
            num[at(n2::UNIT_POWER_DEF, p)] = byte(m.def_pct as f32 / 100.0);
        }
    }
    for b in belief.buildings.values() {
        let fp = data.buildings[&b.kind].footprint;
        for p in map.footprint(b.pos, fp) {
            cat[at(2, p)] = (b.kind as usize + 1) as u8;
            num[at(n2::BUILDING_OWNER + usize::from(owner(b.owner)) - 1, p)] = 255;
            num[at(n2::BUILDING_HP, p)] = byte(b.hp as f32 / 100.0);
            num[at(n2::BUILDING_COMPLETE, p)] = flag(b.is_complete);
            num[at(n2::BUILDING_ACTIVE, p)] = flag(b.is_active);
            num[at(n2::BUILDING_RELIC, p)] = flag(b.has_relic);
            num[at(n2::BUILDING_FIRED, p)] = flag(b.has_fired);
            num[at(n2::BUILDING_PLACED, p)] = flag(b.placed_this_turn);
            num[at(n2::WALL_LEVEL, p)] = byte(f32::from(b.wall_level) / 4.0);
        }
    }

    // Threat sums ATK × HP / 100 over the units in reach: one full-HP Militia is 100.
    let threat = Threat::compute(belief, data, player);
    let posed = Threat::posed_by(belief, data, player);
    for y in 0..map.height {
        for x in 0..map.width {
            let p = TilePos::new(x, y);
            num[at(n2::THREAT_TO_ME, p)] = byte(log_scale(threat.at(p), 100.0, 2000.0));
            num[at(n2::THREAT_FROM_ME, p)] = byte(log_scale(posed.at(p), 100.0, 2000.0));
        }
    }

    let features = extract_features(belief, data, player);
    let globals = all_globals(belief, player, max_rounds, extras, &features);
    Planes {
        cat,
        num,
        width,
        height,
        globals,
        features,
    }
}
