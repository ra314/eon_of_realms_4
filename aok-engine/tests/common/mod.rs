//! Test fixtures: small hand-drawn maps and states with units and buildings placed directly.
//! Tests write `GameState` fields themselves; game code goes through `apply_command`.
#![allow(dead_code)]

use aok_engine::data::building::BuildingKind;
use aok_engine::data::map::{MapFile, MapObject, MapObjectKind, StartingPosition, TilePos};
use aok_engine::data::{
    Age, CivId, ExperimentFlags, GameData, MapId, TechId, TerrainType, UnitKind,
};
use aok_engine::state::{
    BuildingId, BuildingInstance, GameState, MatchConfig, MatchMode, PlayerConfig, PlayerId,
    UnitId, UnitInstance, VictoryCondition, VisibilityState,
};
use std::sync::LazyLock;

pub static DATA: LazyLock<GameData> = LazyLock::new(GameData::load_test);

pub fn data() -> &'static GameData {
    &DATA
}

/// A map from rows of letters: P plains, D desert, F forest, H hills, M mountain, S swamp,
/// O ocean, R plains road, W desert road. Two starting positions in the top corners.
pub fn map(rows: &[&str]) -> MapFile {
    let tiles = rows
        .iter()
        .flat_map(|r| r.chars())
        .map(|c| match c {
            'P' => TerrainType::Plains,
            'D' => TerrainType::Desert,
            'F' => TerrainType::Forest,
            'H' => TerrainType::Hills,
            'M' => TerrainType::Mountain,
            'S' => TerrainType::Swamp,
            'O' => TerrainType::Ocean,
            'R' => TerrainType::PlainsRoad,
            'W' => TerrainType::DesertRoad,
            _ => panic!("unknown terrain letter {c:?}"),
        })
        .collect();
    let width = rows[0].len() as u16;
    let start = |x| StartingPosition {
        objects: vec![MapObject {
            pos: TilePos::new(x, 0),
            kind: MapObjectKind::Unit(UnitKind::Villager),
        }],
    };
    MapFile {
        id: MapId::new("test"),
        description: String::new(),
        legacy: false,
        width,
        height: rows.len() as u16,
        tiles,
        starting_positions: vec![start(0), start(width - 1)],
        relics: Vec::new(),
        ruins: Vec::new(),
        pickups: Vec::new(),
        resource_tiles: Vec::new(),
        fish: Vec::new(),
        idle_buildings: false,
        unfinished: Vec::new(),
        hold_out: None,
        fixed_positions: false,
    }
}

pub fn config(civs: &[CivId]) -> MatchConfig {
    MatchConfig {
        match_id: 1,
        seed: 1,
        mode: MatchMode::Hotseat,
        map_id: Some(MapId::new("test")),
        map_seed: 0,
        player_configs: civs
            .iter()
            .map(|c| PlayerConfig {
                civ: *c,
                is_ai: false,
                personality: None,
                difficulty: None,
                ai_cheats: Default::default(),
                team: 0,
                start_position: None,
            })
            .collect(),
        starting_age: Age::Dark,
        victory_condition: VictoryCondition::Conquest,
        blackmap: true,
        fog_of_war: true,
        heroes_enabled: true,
        civ_specials: true,
        random_events: false,
        bonus_units: false,
        garrison_bonus: false,
        building_attacks: false,
        tc_walls: false,
        wrap_map: false,
        hero_conversion: false,
        experiments: ExperimentFlags::EMPTY,
        mission: None,
        first_player: None,
    }
}

pub struct Fixture {
    pub state: GameState,
}

pub const P0: PlayerId = PlayerId(0);
pub const P1: PlayerId = PlayerId(1);

impl Fixture {
    /// Two players (Franks vs Britons by default) on a hand-drawn map.
    pub fn new(rows: &[&str]) -> Self {
        Self::with_config(rows, config(&[CivId::Franks, CivId::Britons]))
    }

    pub fn with_config(rows: &[&str], config: MatchConfig) -> Self {
        let state = GameState::new(config, &map(rows), data()).unwrap();
        Self { state }
    }

    pub fn unit(&mut self, kind: UnitKind, owner: PlayerId, x: u16, y: u16) -> UnitId {
        let rec = &data().units[&kind];
        let id = self.state.alloc_unit_id();
        let pos = TilePos::new(x, y);
        assert!(
            self.state.map.units.insert(pos, id).is_none(),
            "tile {pos:?} already has a unit"
        );
        self.state.units.insert(
            id,
            UnitInstance {
                id,
                kind,
                owner,
                hp: 100,
                pos: Some(pos),
                age_bits: rec.ages,
                battles_entered: 0,
                has_moved: false,
                has_acted: false,
                move_points: u32::from(rec.speed),
                is_newly_trained: false,
                carried_relic: false,
                transport_passengers: Vec::new(),
                embarked_in: None,
                stat_mod: None,
            },
        );
        id
    }

    /// A completed, active building at full HP.
    pub fn building(&mut self, kind: BuildingKind, owner: PlayerId, x: u16, y: u16) -> BuildingId {
        let id = self.state.alloc_building_id();
        let pos = TilePos::new(x, y);
        let size = data().buildings[&kind].footprint;
        for tile in self.state.map.footprint(pos, size) {
            assert!(
                self.state.map.buildings.insert(tile, id).is_none(),
                "tile {tile:?} already has a building"
            );
        }
        self.state.buildings.insert(
            id,
            BuildingInstance {
                id,
                kind,
                owner,
                hp: 100,
                pos,
                has_relic: false,
                market_offer: None,
                anchor_id: None,
                is_complete: true,
                placed_this_turn: false,
                is_active: true,
                has_fired: false,
                wall_level: 0,
                idle: false,
            },
        );
        id
    }

    /// Every tile `Visible` to every team.
    pub fn reveal_all(&mut self) {
        for v in self.state.visibility.values_mut() {
            v.tiles.fill(VisibilityState::Visible);
        }
    }

    pub fn research(&mut self, player: PlayerId, tech: TechId) {
        assert!(data().techs.contains_key(&tech), "unknown tech {tech}");
        self.state.players[player.index()]
            .researched_techs
            .insert(tech);
    }

    pub fn set_age(&mut self, player: PlayerId, age: Age) {
        self.state.players[player.index()].age = age;
    }

    pub fn u(&mut self, id: UnitId) -> &mut UnitInstance {
        self.state.units.get_mut(&id).unwrap()
    }

    pub fn b(&mut self, id: BuildingId) -> &mut BuildingInstance {
        self.state.buildings.get_mut(&id).unwrap()
    }
}

/// A map from `Maps/`.
pub fn load_map(name: &str) -> MapFile {
    let path = format!("{}/../Maps/{name}.txt", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(path).unwrap();
    MapFile::from_json(MapId::new(name), &text, data()).unwrap()
}
