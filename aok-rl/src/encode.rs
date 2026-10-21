//! What a learning agent sees, as fixed-layout arrays (aok-rl/README.md, "Observations"). Every
//! observation is built from the player's belief state (`aok_engine::ai::belief_state`): what a
//! human of that team could know, never the real state.
//!
//! - `cat`: categorical planes, `CAT_PLANES × size × size` bytes, each a small vocabulary that
//!   the network embeds (0 always means "nothing here" or "unknown").
//! - `num`: numeric planes, `NUM_PLANES × size × size` bytes, 0–255 for 0–1.
//! - `globals`: `GLOBALS` floats for the player as a whole.
//!
//! The map sits in the top-left corner; tiles past its edge have `ON_MAP` = 0.

use aok_engine::ai::{Feature, Features, Threat, extract_features};
use aok_engine::data::building::BuildingKind;
use aok_engine::data::map::{PickupKind, ResourceTileKind, TilePos};
use aok_engine::data::{Age, CivId, GameData, TechId, TerrainType, UnitKind};
use aok_engine::state::{GameState, PendingKind, PlayerId, VisibilityState};
use serde::Serialize;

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
pub const GLOBALS: usize = 12 + 4 + TechId::COUNT + 2 * CivId::COUNT + Feature::COUNT;

/// What an observation's arrays look like, for sizing a network (`spec()` in Python).
#[derive(Clone, Debug, Serialize)]
pub struct Spec {
    pub size: usize,
    pub cat_planes: Vec<(&'static str, usize)>,
    pub num_planes: Vec<&'static str>,
    pub globals: usize,
    pub action_types: usize,
    pub action_items: usize,
    pub action_ints: usize,
    pub action_floats: usize,
}

impl Spec {
    pub fn new(size: usize) -> Self {
        Self {
            size,
            cat_planes: CAT_PLANES.to_vec(),
            num_planes: NUM_PLANES.to_vec(),
            globals: GLOBALS,
            action_types: crate::action::ACTION_TYPES,
            action_items: crate::action::ACTION_ITEMS,
            action_ints: crate::action::ACTION_INTS,
            action_floats: crate::action::ACTION_FLOATS,
        }
    }
}

/// The arrays of one observation.
#[derive(Clone, Debug)]
pub struct Planes {
    pub cat: Vec<u8>,
    pub num: Vec<u8>,
    pub globals: Vec<f32>,
    /// The hand-written evaluation's features of the belief state, unscaled (reward shaping).
    pub features: Features,
}

fn byte(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// Encodes `belief` (`player`'s view) on a `size × size` grid. `max_rounds` scales the round.
pub fn encode(
    belief: &GameState,
    data: &GameData,
    player: PlayerId,
    size: usize,
    max_rounds: u32,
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
    Planes {
        cat,
        num,
        globals: globals(belief, player, max_rounds, &features),
        features,
    }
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
    g.extend(features.values.iter().map(|v| v / 100.0));
    debug_assert_eq!(g.len(), GLOBALS);
    g
}
