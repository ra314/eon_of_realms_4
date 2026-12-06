use super::journal::{Change, Journal};
use super::map_state::{MapState, Taken, TakenUnseen, VisibilityMap, VisibilityState};
use super::player_state::{PlayerState, Score};
use super::unit_state::UnitInstance;
use super::{BuildingId, BuildingInstance, PlayerId, TeamId, UnitId};
use crate::data::map::{MapFile, PickupKind, TilePos};
use crate::data::{Age, CivId, ExperimentFlags, GameData, MapId, UnitKind};
use crate::events::MessageLogEntry;
use crate::mission::MissionRules;
use crate::prng::PrngState;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Food and gold each player starts with outside campaign missions (REQUIREMENTS.md §13.2).
pub const STARTING_RESOURCES: u32 = 1500;
/// The unit cap below 725 income (REQUIREMENTS.md §5.7).
pub const MIN_UNIT_CAP: u32 = 7;

/// The root of all mutable match state (ARCHITECTURE.md §5.1).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GameState {
    pub config: MatchConfig,
    pub prng: PrngState,
    /// Starts at 1; incremented by EndTurn when the turn comes back to `first_player`. The UI's "day".
    pub round_number: u32,
    pub active_player: PlayerId,
    /// Indexed by `PlayerId`; one per `config.player_configs` entry.
    pub players: Vec<PlayerState>,
    pub map: MapState,
    pub units: BTreeMap<UnitId, UnitInstance>,
    pub buildings: BTreeMap<BuildingId, BuildingInstance>,
    /// Monotonic; advanced only by `alloc_unit_id`.
    pub next_unit_id: u32,
    /// Monotonic; advanced only by `alloc_building_id`.
    pub next_building_id: u32,
    pub wonder_timers: BTreeMap<PlayerId, WonderTimer>,
    pub message_log: Vec<MessageLogEntry>,
    /// Per team; serialized and hashed (ARCHITECTURE.md §18.3).
    pub visibility: BTreeMap<TeamId, VisibilityMap>,
    /// Set when the match ends; no command is accepted after that.
    pub outcome: Option<MatchOutcome>,
    /// How a mission's objectives and spawns stand (`crate::mission`).
    #[serde(default)]
    pub mission: MissionProgress,
    /// The player who wins by holding out, from the map (`MapFile::hold_out`); set at setup.
    #[serde(default)]
    pub hold_out: Option<HoldOutRule>,
    /// Who moved first on day 1; each day starts with them (`MatchConfig::first_player`).
    #[serde(default = "first_seat")]
    pub first_player: PlayerId,
    /// Records replaced values while a command is applied undoably; not saved.
    #[serde(skip)]
    pub journal: Journal,
}

fn first_seat() -> PlayerId {
    PlayerId(0)
}

/// A player who wins if the match is still on when `rounds` rounds have ended (REQUIREMENTS.md
/// §13.6): the player who started at the map's `hold_out` position.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HoldOutRule {
    pub player: PlayerId,
    pub rounds: u32,
}

/// The end of a match (REQUIREMENTS.md §13.6).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchOutcome {
    /// Never defeated first, then later defeat rounds first; ties by latest score.
    pub ranking: Vec<PlayerId>,
    pub winner: PlayerId,
}

/// Immutable setup parameters (ARCHITECTURE.md §18.1).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MatchConfig {
    pub match_id: u64,
    /// Seeds the game PRNG (`GameState::prng`).
    pub seed: u64,
    pub mode: MatchMode,
    /// `None`: a procedural map from `map_seed` (ARCHITECTURE.md §23.3).
    pub map_id: Option<MapId>,
    pub map_seed: u64,
    /// 1–4 entries; entry i is `PlayerId(i)`.
    pub player_configs: Vec<PlayerConfig>,
    pub starting_age: Age,
    pub victory_condition: VictoryCondition,
    pub blackmap: bool,
    pub fog_of_war: bool,
    pub heroes_enabled: bool,
    pub civ_specials: bool,
    pub random_events: bool,
    /// Opt-in; always false in campaigns (REQUIREMENTS.md §18 #21).
    pub bonus_units: bool,
    /// Opt-in; always false in campaigns (REQUIREMENTS.md §18 #17).
    pub garrison_bonus: bool,
    /// Opt-in: Towers, Castles and Town Centers fire at enemy units (REQUIREMENTS.md §9.6,
    /// DIVERGENCE §18 #27).
    #[serde(default)]
    pub building_attacks: bool,
    /// Opt-in: Town Centers can buy wall levels (REQUIREMENTS.md §5.12, DIVERGENCE §18 #28).
    #[serde(default)]
    pub tc_walls: bool,
    /// Opt-in: the map wraps east–west; leaving the left edge enters at the right
    /// (REQUIREMENTS.md §4.5, DIVERGENCE §18 #29).
    #[serde(default)]
    pub wrap_map: bool,
    /// Opt-in: Joan of Arc can convert adjacent enemy units (REQUIREMENTS.md §10.4,
    /// DIVERGENCE §18 #30).
    #[serde(default)]
    pub hero_conversion: bool,
    pub experiments: ExperimentFlags,
    /// A mission's objectives, spawns and scripted seats (`crate::mission`); `None` outside
    /// missions.
    #[serde(default)]
    pub mission: Option<MissionRules>,
    /// Who moves first each day. `None`: player 1, or on a map with `fixed_positions` a random
    /// draw (REQUIREMENTS.md §13.2), so a fixed side does not fix the turn order.
    #[serde(default)]
    pub first_player: Option<PlayerId>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MatchMode {
    SinglePlayerScenario,
    Campaign {
        civ: CivId,
        mission_index: u8,
    },
    Hotseat,
    Online {
        lobby_id: String,
    },
    /// A tutorial lesson (`Design Docs/TUTORIAL.md`), played by campaign rules.
    Tutorial {
        mission: String,
    },
}

impl MatchMode {
    /// Campaign rules: fixed start positions, no hero respawn, no random events, and a Militia
    /// on a `Hero` start tile (REQUIREMENTS.md §8.4, §12.1, §13.2).
    pub fn is_campaign(&self) -> bool {
        matches!(
            self,
            MatchMode::Campaign { .. } | MatchMode::Tutorial { .. }
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerConfig {
    pub civ: CivId,
    pub is_ai: bool,
    pub personality: Option<AiPersonality>,
    pub difficulty: Option<Difficulty>,
    /// AI players only; zero by default (REQUIREMENTS.md §13.3).
    #[serde(default)]
    pub ai_cheats: AiCheats,
    /// 0 = free-for-all; a shared non-zero value = allied.
    pub team: u8,
    /// The map's start position (index into `MapFile::starting_positions`) this player takes;
    /// `None` draws one. Ignored in campaigns, missions and on maps with fixed positions.
    #[serde(default, deserialize_with = "crate::serial::start_position")]
    pub start_position: Option<u8>,
}

/// The original's optional AI bonuses (`SetAICheatsCommand`; REQUIREMENTS.md §13.3,
/// ARCHITECTURE.md §14.12).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiCheats {
    /// Added to both food and gold income each turn; an income never drops below 0.
    pub income_bonus: i16,
    /// Added to the unit cap before the 7..max clamp.
    pub unit_cap_bonus: i16,
}

impl AiCheats {
    /// The cheats the ROM's AI posts for itself at each difficulty (`SetAICheatsCommand` with
    /// personality keys 17e99d5d and 433ea1c2; Design Docs/ROM Findings/AI.md §2).
    pub fn rom(difficulty: Difficulty) -> Self {
        let (income_bonus, unit_cap_bonus) = match difficulty {
            Difficulty::Easy => (0, 0),
            Difficulty::Medium => (10, 1),
            Difficulty::Hard => (20, 3),
        };
        Self {
            income_bonus,
            unit_cap_bonus,
        }
    }
}

impl PlayerConfig {
    /// The cheats in force: the match setup's, plus the ROM's own for a DS port.
    pub fn effective_ai_cheats(&self) -> AiCheats {
        let mut c = self.ai_cheats;
        if self.is_ai && self.personality.is_some_and(AiPersonality::is_ds) {
            let rom = AiCheats::rom(self.difficulty.unwrap_or(Difficulty::Medium));
            c.income_bonus = c.income_bonus.saturating_add(rom.income_bonus);
            c.unit_cap_bonus = c.unit_cap_bonus.saturating_add(rom.unit_cap_bonus);
        }
        c
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum AiPersonality {
    Attila,
    Turtle,
    Ave,
    /// Grows its economy first and far (more Villagers, Town Centers and resource sites);
    /// an economic sparring partner for the RL model (aok-rl/PLAN-superhuman.md).
    Boomer,
    /// The original DS AIs, ported from the ROM (`ai::ds`; Design Docs/ROM Findings/AI.md).
    /// Attila: aggressive, loves a good battle.
    DsAttila,
    /// Ave: no particular strengths or weaknesses.
    DsAve,
    /// Turtle: docile and defensive, but not weak.
    DsTurtle,
}

impl AiPersonality {
    /// The DS ports, as opposed to this game's own scripted AIs.
    pub fn is_ds(self) -> bool {
        matches!(self, Self::DsAttila | Self::DsAve | Self::DsTurtle)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Difficulty {
    Easy,
    Medium,
    Hard,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum VictoryCondition {
    Conquest,
    /// 15; wins when `rounds_elapsed > rounds_required`.
    Wonder {
        rounds_required: u32,
    },
    /// 25, 35 or 45 "days" in the UI.
    TimeLimit {
        rounds: u32,
    },
}

/// A mission's progress (`crate::mission`); empty outside missions.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MissionProgress {
    /// Per objective: met (and so kept), or for `UnitSurvives`, holding now.
    pub met: Vec<bool>,
    /// Per spawn: whether it has happened.
    pub spawned: Vec<bool>,
    /// Scripted units and the index of their group in their owner's controller.
    pub groups: BTreeMap<UnitId, usize>,
    /// Units player 0 has trained, by kind.
    pub trained: BTreeMap<UnitKind, u32>,
    /// Enemy units player 0 has converted.
    pub conversions: u32,
    /// Repairs player 0 has made.
    pub repairs: u32,
    /// The mission script's state (`crate::script`).
    #[serde(default, deserialize_with = "crate::serial::before_scripts")]
    pub script: crate::script::ScriptState,
}

/// At most one per player (ARCHITECTURE.md §20).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WonderTimer {
    pub owner: PlayerId,
    pub building_id: BuildingId,
    pub rounds_required: u32,
    /// Incremented on each round rollover once the Wonder is complete.
    pub rounds_elapsed: u32,
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum SetupError {
    #[error("a match needs 1 to 4 players, not {0}")]
    PlayerCount(usize),
    #[error("player {0}: unknown civilization {1}")]
    UnknownCiv(u8, CivId),
    #[error("player {0}: AI cheats are for AI players only")]
    CheatsOnHuman(u8),
    #[error("the map has {positions} starting positions for {players} players")]
    TooFewPositions { positions: usize, players: usize },
    #[error("player {0}: the map has no starting position {1}")]
    UnknownStartPosition(u8, u8),
    #[error("players {0} and {1} chose the same starting position")]
    SharedStartPosition(u8, u8),
}

impl GameState {
    /// The state before `MatchInit`: players, map features and all-Blackmap visibility, with no
    /// units or buildings placed (ARCHITECTURE.md §23.2).
    pub fn new(config: MatchConfig, map: &MapFile, data: &GameData) -> Result<Self, SetupError> {
        let n = config.player_configs.len();
        if !(1..=4).contains(&n) {
            return Err(SetupError::PlayerCount(n));
        }
        if map.starting_positions.len() < n {
            return Err(SetupError::TooFewPositions {
                positions: map.starting_positions.len(),
                players: n,
            });
        }
        let mut chosen: Vec<Option<u8>> = vec![None; map.starting_positions.len()];
        for (i, pc) in config.player_configs.iter().enumerate() {
            let Some(p) = pc.start_position else {
                continue;
            };
            match chosen.get_mut(p as usize) {
                None => return Err(SetupError::UnknownStartPosition(i as u8, p)),
                Some(Some(other)) => return Err(SetupError::SharedStartPosition(*other, i as u8)),
                Some(slot) => *slot = Some(i as u8),
            }
        }
        let mut players = Vec::with_capacity(n);
        for (i, pc) in config.player_configs.iter().enumerate() {
            if !data.civs.contains_key(&pc.civ) {
                return Err(SetupError::UnknownCiv(i as u8, pc.civ));
            }
            if !pc.is_ai && pc.ai_cheats != AiCheats::default() {
                return Err(SetupError::CheatsOnHuman(i as u8));
            }
            players.push(PlayerState {
                id: PlayerId(i as u8),
                civ: pc.civ,
                age: config.starting_age,
                food: STARTING_RESOURCES,
                gold: STARTING_RESOURCES,
                researched_techs: BTreeSet::new(),
                unit_cap: MIN_UNIT_CAP,
                turn_cost_mods: Vec::new(),
                pending_research: None,
                omen_pct: 0,
                defeated_round: None,
                is_ai: pc.is_ai,
                damage_to_units: 0,
                damage_to_buildings: 0,
                turn_income: 0,
                ruins_explored: 0,
                score: Score::default(),
                score_history: Vec::new(),
            });
        }
        let mut map_state = MapState::from_file(map);
        map_state.wrap_x = config.wrap_map;
        let mut state = GameState {
            prng: PrngState::from_seed(config.seed),
            config,
            round_number: 1,
            active_player: PlayerId(0),
            players,
            visibility: BTreeMap::new(),
            map: map_state,
            units: BTreeMap::new(),
            buildings: BTreeMap::new(),
            next_unit_id: 1,
            next_building_id: 1,
            wonder_timers: BTreeMap::new(),
            message_log: Vec::new(),
            outcome: None,
            mission: MissionProgress::default(),
            hold_out: None,
            first_player: PlayerId(0),
            journal: Journal::default(),
        };
        let teams: BTreeSet<TeamId> = (0..n).map(|i| state.team_of(PlayerId(i as u8))).collect();
        for team in teams {
            let blank = VisibilityMap::all(VisibilityState::Blackmap, &state.map);
            state.visibility.insert(team, blank);
        }
        Ok(state)
    }

    pub fn alloc_unit_id(&mut self) -> UnitId {
        let id = UnitId(self.next_unit_id);
        self.next_unit_id += 1;
        id
    }

    pub fn alloc_building_id(&mut self) -> BuildingId {
        let id = BuildingId(self.next_building_id);
        self.next_building_id += 1;
        id
    }

    pub fn player(&self, id: PlayerId) -> &PlayerState {
        &self.players[id.index()]
    }

    pub fn team_of(&self, player: PlayerId) -> TeamId {
        match self.config.player_configs[player.index()].team {
            0 => TeamId::Solo(player),
            t => TeamId::Team(t),
        }
    }

    /// Same team, the player itself included (REQUIREMENTS.md §1.3 "friendly").
    pub fn are_friendly(&self, a: PlayerId, b: PlayerId) -> bool {
        self.team_of(a) == self.team_of(b)
    }

    // Writes to units, buildings, the tile grids and map features go through these, so the
    // undo journal sees them (ARCHITECTURE.md §6.3b). Mutation code only.

    pub fn unit_mut(&mut self, id: UnitId) -> Option<&mut UnitInstance> {
        let u = self.units.get_mut(&id)?;
        self.journal.record(|| Change::Unit(id, Some(u.clone())));
        Some(u)
    }

    /// Every unit, mutably (turn start and end).
    pub fn units_mut(&mut self) -> impl Iterator<Item = &mut UnitInstance> {
        let journal = &mut self.journal;
        self.units.values_mut().inspect(move |u| {
            journal.record(|| Change::Unit(u.id, Some((*u).clone())));
        })
    }

    pub fn insert_unit(&mut self, unit: UnitInstance) -> Option<UnitInstance> {
        let id = unit.id;
        let old = self.units.insert(id, unit);
        self.journal.record(|| Change::Unit(id, old.clone()));
        old
    }

    pub fn remove_unit(&mut self, id: UnitId) -> Option<UnitInstance> {
        let old = self.units.remove(&id);
        self.journal.record(|| Change::Unit(id, old.clone()));
        old
    }

    pub fn building_mut(&mut self, id: BuildingId) -> Option<&mut BuildingInstance> {
        let b = self.buildings.get_mut(&id)?;
        self.journal
            .record(|| Change::Building(id, Some(b.clone())));
        Some(b)
    }

    pub fn buildings_mut(&mut self) -> impl Iterator<Item = &mut BuildingInstance> {
        let journal = &mut self.journal;
        self.buildings.values_mut().inspect(move |b| {
            journal.record(|| Change::Building(b.id, Some((*b).clone())));
        })
    }

    pub fn insert_building(&mut self, building: BuildingInstance) -> Option<BuildingInstance> {
        let id = building.id;
        let old = self.buildings.insert(id, building);
        self.journal.record(|| Change::Building(id, old.clone()));
        old
    }

    pub fn remove_building(&mut self, id: BuildingId) -> Option<BuildingInstance> {
        let old = self.buildings.remove(&id);
        self.journal.record(|| Change::Building(id, old.clone()));
        old
    }

    /// Sets or clears the unit standing on `pos`; returns the previous one.
    pub fn set_unit_tile(&mut self, pos: TilePos, unit: Option<UnitId>) -> Option<UnitId> {
        let old = match unit {
            Some(id) => self.map.units.insert(pos, id),
            None => self.map.units.remove(&pos),
        };
        self.journal.record(|| Change::UnitTile(pos, old));
        old
    }

    pub fn set_building_tile(
        &mut self,
        pos: TilePos,
        building: Option<BuildingId>,
    ) -> Option<BuildingId> {
        let old = match building {
            Some(id) => self.map.buildings.insert(pos, id),
            None => self.map.buildings.remove(&pos),
        };
        self.journal.record(|| Change::BuildingTile(pos, old));
        old
    }

    /// Places or lifts a relic lying on `pos`; returns whether one was there.
    pub fn set_relic(&mut self, pos: TilePos, present: bool) -> bool {
        let was = if present {
            !self.map.relics.insert(pos)
        } else {
            self.map.relics.remove(&pos)
        };
        self.journal.record(|| Change::Relic(pos, was));
        was
    }

    /// Removes the Ruin on `pos`; returns whether there was one.
    pub fn take_ruin(&mut self, pos: TilePos) -> bool {
        let was = self.map.ruins.remove(&pos);
        self.journal.record(|| Change::Ruin(pos, was));
        if was {
            self.note_taken(pos, Taken::Ruin);
        }
        was
    }

    pub fn take_pickup(&mut self, pos: TilePos) -> Option<PickupKind> {
        let old = self.map.pickups.remove(&pos);
        self.journal.record(|| Change::Pickup(pos, old));
        if let Some(k) = old {
            self.note_taken(pos, Taken::Pickup(k));
        }
        old
    }

    /// Every team that does not see `pos` now keeps seeing `what` there in Fog until it does.
    /// The taker's own team is dropped by the next `refresh_visibility`.
    fn note_taken(&mut self, pos: TilePos, what: Taken) {
        let teams: BTreeSet<TeamId> = self
            .visibility
            .iter()
            .filter(|(_, v)| v.get(&self.map, pos) != VisibilityState::Visible)
            .map(|(t, _)| *t)
            .collect();
        if teams.is_empty() {
            return;
        }
        let old = self
            .map
            .taken_unseen
            .insert(pos, TakenUnseen { what, teams });
        self.journal.record(|| Change::TakenUnseen(pos, old));
    }

    /// After sight changes: a team that now sees the tile of something taken knows it is gone.
    pub(crate) fn forget_seen_taken(&mut self) {
        if self.map.taken_unseen.is_empty() {
            return;
        }
        let tiles: Vec<TilePos> = self.map.taken_unseen.keys().copied().collect();
        for pos in tiles {
            let entry = &self.map.taken_unseen[&pos];
            let teams: BTreeSet<TeamId> = entry
                .teams
                .iter()
                .copied()
                .filter(|t| {
                    self.visibility
                        .get(t)
                        .is_some_and(|v| v.get(&self.map, pos) != VisibilityState::Visible)
                })
                .collect();
            if teams.len() == entry.teams.len() {
                continue;
            }
            let old = if teams.is_empty() {
                self.map.taken_unseen.remove(&pos)
            } else {
                let what = entry.what;
                self.map
                    .taken_unseen
                    .insert(pos, TakenUnseen { what, teams })
            };
            self.journal.record(|| Change::TakenUnseen(pos, old));
        }
    }

    /// The Goats and Coins `team` knows of: on tiles it sees, those there; in Fog of War, those
    /// there when it last saw the tile (REQUIREMENTS.md §4.3).
    pub fn known_pickups(&self, team: TeamId) -> Vec<(TilePos, PickupKind)> {
        let Some(vis) = self.visibility.get(&team) else {
            return Vec::new();
        };
        let mut out: Vec<(TilePos, PickupKind)> = self
            .map
            .pickups
            .iter()
            .filter(|(p, _)| vis.get(&self.map, **p) != VisibilityState::Blackmap)
            .map(|(p, k)| (*p, *k))
            .collect();
        out.extend(self.remembered(team, vis).filter_map(|(p, w)| match w {
            Taken::Pickup(k) => Some((p, k)),
            Taken::Ruin => None,
        }));
        out.sort_by_key(|(p, _)| *p);
        out
    }

    /// The Ruins `team` knows of, as `known_pickups`.
    pub fn known_ruins(&self, team: TeamId) -> Vec<TilePos> {
        let Some(vis) = self.visibility.get(&team) else {
            return Vec::new();
        };
        let mut out: Vec<TilePos> = self
            .map
            .ruins
            .iter()
            .copied()
            .filter(|p| vis.get(&self.map, *p) != VisibilityState::Blackmap)
            .collect();
        out.extend(
            self.remembered(team, vis)
                .filter(|(_, w)| *w == Taken::Ruin)
                .map(|(p, _)| p),
        );
        out.sort();
        out
    }

    /// The Goat or Coin `team` knows of on `pos` (`known_pickups`, for one tile).
    pub fn known_pickup_at(&self, team: TeamId, pos: TilePos) -> Option<PickupKind> {
        let vis = self.visibility.get(&team)?.get(&self.map, pos);
        if vis == VisibilityState::Blackmap {
            return None;
        }
        self.map
            .pickups
            .get(&pos)
            .copied()
            .or_else(|| match self.map.taken_unseen.get(&pos) {
                Some(t) if vis == VisibilityState::FogOfWar && t.teams.contains(&team) => {
                    match t.what {
                        Taken::Pickup(k) => Some(k),
                        Taken::Ruin => None,
                    }
                }
                _ => None,
            })
    }

    /// Whether `team` knows of a Ruin on `pos` (`known_ruins`, for one tile).
    pub fn known_ruin_at(&self, team: TeamId, pos: TilePos) -> bool {
        let Some(vis) = self.visibility.get(&team).map(|v| v.get(&self.map, pos)) else {
            return false;
        };
        vis != VisibilityState::Blackmap
            && (self.map.ruins.contains(&pos)
                || self.map.taken_unseen.get(&pos).is_some_and(|t| {
                    vis == VisibilityState::FogOfWar
                        && t.what == Taken::Ruin
                        && t.teams.contains(&team)
                }))
    }

    /// What `team` still believes lies on Fog tiles, though it was taken.
    fn remembered<'a>(
        &'a self,
        team: TeamId,
        vis: &'a VisibilityMap,
    ) -> impl Iterator<Item = (TilePos, Taken)> + 'a {
        self.map
            .taken_unseen
            .iter()
            .filter(move |(p, t)| {
                t.teams.contains(&team) && vis.get(&self.map, **p) == VisibilityState::FogOfWar
            })
            .map(|(p, t)| (*p, t.what))
    }

    pub fn unit_at(&self, pos: crate::data::map::TilePos) -> Option<&UnitInstance> {
        self.map.units.get(&pos).map(|id| &self.units[id])
    }

    pub fn building_at(&self, pos: crate::data::map::TilePos) -> Option<&BuildingInstance> {
        self.map.buildings.get(&pos).map(|id| &self.buildings[id])
    }
}
