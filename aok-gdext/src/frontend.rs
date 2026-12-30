//! What the Godot frontend sees of a match (ARCHITECTURE.md §13): JSON views of the state for one
//! viewer, and every action a selected unit, building or player can take now, each with the
//! exact `Command` to submit. No game rule lives here: availability always comes from
//! `validate_command` and the engine's queries. Kept free of Godot types so it runs under
//! `cargo test`.

use aok_engine::ai::{AiData, AiPlayer};
use aok_engine::command::{Command, CommandError, RelicSource, Resource};
use aok_engine::data::building::BuildingKind;
use aok_engine::data::map::{MapFile, TilePos};
use aok_engine::data::map_gen::MapStyle;
use aok_engine::data::unit::Ability;
use aok_engine::data::{GameData, MapId};
use aok_engine::events::{GameEvent, MessageKind, MessageLogEntry, RuinOutcome};
use aok_engine::mission::{self, ObjectiveRole};
use aok_engine::modifier::stack::ribbons;
use aok_engine::modifier::{
    CostKind, effective_atk, effective_cost, effective_def, effective_range, repair_cost,
};
use aok_engine::mutation::{setup_match, use_last_town, validate_command};
use aok_engine::query;
use aok_engine::script;
use aok_engine::replay::{ActionLog, GameSession};
use aok_engine::serial;
use aok_engine::state::{
    AiPersonality, AttackTarget, BuildingId, Difficulty, GameState, MatchConfig, PendingKind,
    PlayerConfig, PlayerId, UnitId, VisibilityState,
};
use aok_engine::systems::building::{
    PlacementError, TC_SPACING, TRADE_RECEIVE, WALL_COST, WALL_DEF_PCT, WALL_MAX_LEVEL,
    building_cap, demolition, placement_valid, trade_price, wall_age,
};
use aok_engine::systems::combat::{preview_battle, resolve_building_strike};
use aok_engine::systems::income::calculate_turn_income;
use aok_engine::systems::monk::{can_convert, can_heal};
use aok_engine::systems::movement::{can_move, effective_speed, move_range, reachable_paths};
use aok_engine::systems::research::{can_advance, techs_of_current_age};
use aok_engine::systems::vision::{sight_tiles, unit_sight};
use aok_engine::systems::{target_tiles, visible_to};
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};

/// The shipped AI weights (ARCHITECTURE.md §14.8).
static AI: LazyLock<AiData> = LazyLock::new(AiData::shipped);

/// A live match, the data it runs on, an AI for each AI seat, the link serving the Claude
/// seats and the sidecar playing the RL seats, if any.
pub struct Frontend {
    pub data: Arc<GameData>,
    pub session: GameSession,
    pub ai: BTreeMap<PlayerId, AiPlayer>,
    #[cfg(not(target_family = "wasm"))]
    pub claude: Option<aok_claude::link::Link>,
    pub rl: Option<crate::rl::RlLink>,
    /// Online play (ARCHITECTURE.md §12): hosting this match, or a remote seat of another's.
    #[cfg(not(target_family = "wasm"))]
    pub net: Option<crate::online::Net>,
}

/// One AI or RL seat command, as played by `Frontend::ai_step`.
pub struct AiStep {
    /// `None` while an RL seat's policy is still thinking.
    pub command: Option<Command>,
    /// The engine refused it: something the AI could not see was in the way, or an AI bug.
    pub refused: Option<String>,
    pub events: Vec<GameEvent>,
    /// The RL sidecar failed: its seats are now played by hand.
    pub failure: Option<String>,
    /// While an RL seat looks ahead: how far it has got, 0 to 1.
    pub progress: Option<f32>,
    /// How long the seat computed for this step: not the wait for the next frame, nor the
    /// sidecar's start.
    pub compute: Duration,
    /// The RL seat planned its turn, or planned it again, for this command: `{"reason",
    /// "seconds", ...}` (aokrl/serve.py).
    pub plan: Option<serde_json::Value>,
}

impl Frontend {
    /// Sets up a match on `map_text` (a `Maps/` file the caller read).
    pub fn new_match(
        data: Arc<GameData>,
        config: MatchConfig,
        map_id: &str,
        map_text: &str,
    ) -> Result<(Self, Vec<GameEvent>), String> {
        let map =
            MapFile::from_json(MapId::new(map_id), map_text, &data).map_err(|e| e.to_string())?;
        let (mut state, events) = setup_match(config, &map, &data).map_err(|e| e.to_string())?;
        use_last_town(&mut state);
        let session = GameSession::new(state, None);
        Ok((Self::with_ai(data, session), events))
    }

    /// Sets up a shipped mission (`aok_engine::mission::lessons`) on its map's text, which the
    /// caller read from `Maps/<map>.txt`.
    pub fn new_mission(
        data: Arc<GameData>,
        mission_id: &str,
        match_id: u64,
        map_text: &str,
    ) -> Result<(Self, Vec<GameEvent>), String> {
        let m = mission::lesson(mission_id).ok_or_else(|| format!("no mission {mission_id}"))?;
        Self::new_match(data, m.match_config(match_id), &m.map, map_text)
    }

    pub(crate) fn with_ai(data: Arc<GameData>, session: GameSession) -> Self {
        let ai = (0..session.state.players.len())
            .map(|i| PlayerId(i as u8))
            .filter_map(|p| AiPlayer::for_seat(&session.state, p, &AI).map(|a| (p, a)))
            .collect();
        Self {
            data,
            session,
            ai,
            #[cfg(not(target_family = "wasm"))]
            claude: None,
            rl: None,
            #[cfg(not(target_family = "wasm"))]
            net: None,
        }
    }

    /// The seats of a save, read without opening it: the match's own `PlayerConfig`s.
    pub fn save_seats(bytes: &[u8]) -> Result<Vec<PlayerConfig>, String> {
        let log: ActionLog = serial::decode(bytes).map_err(|e| e.to_string())?;
        Ok(log.seed_state.config.player_configs)
    }

    /// Who plays `player` from now on: the scripted AI as `ai` (personality, difficulty), or no
    /// AI (`None`: a person, Claude, a checkpoint or an online player). Only the seat's controller
    /// changes; the rules keep the match's own `is_ai`, so the log replays as it was played (the
    /// seat's AI cheats stay with it, and "no human left" still counts the match's human seats).
    /// Call before serving Claude, RL or online seats, which need a seat with no AI.
    pub fn set_seat_ai(
        &mut self,
        player: PlayerId,
        ai: Option<(AiPersonality, Difficulty)>,
    ) -> Result<(), String> {
        let s = &self.session.state;
        let Some(pc) = s.config.player_configs.get(player.index()) else {
            return Err(format!("there is no Player {}", player.0 + 1));
        };
        #[cfg(not(target_family = "wasm"))]
        if matches!(self.net, Some(crate::online::Net::Client(_))) {
            return Err("the host chooses who plays each seat".into());
        }
        match ai {
            None => {
                self.ai.remove(&player);
            }
            // The match's own AI for the seat keeps its mission script, if any.
            Some((p, d))
                if pc.is_ai
                    && pc.personality.unwrap_or(AiPersonality::Ave) == p
                    && pc.difficulty.unwrap_or(Difficulty::Medium) == d =>
            {
                if let Some(a) = AiPlayer::for_seat(s, player, &AI) {
                    self.ai.insert(player, a);
                }
            }
            Some((p, d)) => {
                let a = AiPlayer::new(player, s.config.match_id, p, d, &AI);
                self.ai.insert(player, a);
            }
        }
        Ok(())
    }

    /// Whether the scripted AI plays `player` here. A client is told the match's own seats.
    pub fn is_ai_seat(&self, player: PlayerId) -> bool {
        #[cfg(not(target_family = "wasm"))]
        if matches!(self.net, Some(crate::online::Net::Client(_))) {
            return self
                .session
                .state
                .config
                .player_configs
                .get(player.index())
                .is_some_and(|pc| pc.is_ai);
        }
        self.ai.contains_key(&player)
    }

    /// Whether the player to act now is an AI or an RL seat.
    pub fn is_ai_turn(&self) -> bool {
        let s = &self.session.state;
        // A mission script's dialogue waits for the person playing, whoever's turn it is.
        s.outcome.is_none()
            && !aok_engine::mutation::script::waiting(s)
            && (self.ai.contains_key(&s.active_player) || self.is_rl_seat(s.active_player))
    }

    /// Whether a trained checkpoint plays `player` (ARCHITECTURE.md §14.14).
    pub fn is_rl_seat(&self, player: PlayerId) -> bool {
        self.rl.as_ref().is_some_and(|l| l.has_seat(player))
    }

    fn validate_rl_specs(&self, specs: &[crate::rl::RlSeatSpec]) -> Result<u64, String> {
        let s = &self.session.state;
        for spec in specs {
            match s.config.player_configs.get(usize::from(spec.player)) {
                None => return Err(format!("no player {}", spec.player)),
                Some(_) if self.ai.contains_key(&PlayerId(spec.player)) => {
                    return Err(format!("player {} is an AI seat", spec.player));
                }
                Some(_) => {}
            }
        }
        Ok(s.config.seed)
    }

    /// Starts pure-Rust zero-Python embedded RL seats from `.v5bin` bytes (Desktop).
    #[cfg(not(target_family = "wasm"))]
    pub fn host_rl_embedded(
        &mut self,
        model_bytes: &[u8],
        specs: &[crate::rl::RlSeatSpec],
    ) -> Result<(), String> {
        let seed = self.validate_rl_specs(specs)?;
        self.rl = Some(crate::rl::RlLink::start_embedded(model_bytes, specs, seed)?);
        Ok(())
    }

    /// Starts pull-based external-eval RL seats (WebGPU via `onnxruntime-web` on Web).
    pub fn host_rl_web(&mut self, specs: &[crate::rl::RlSeatSpec]) -> Result<(), String> {
        let seed = self.validate_rl_specs(specs)?;
        self.rl = Some(crate::rl::RlLink::start_external(specs, seed)?);
        Ok(())
    }

    /// Starts the legacy Python RL sidecar (`python -m aokrl.serve`) for `.pt` dev checkpoints.
    #[cfg(not(target_family = "wasm"))]
    pub fn host_rl(
        &mut self,
        python: &str,
        package_dir: &str,
        specs: &[crate::rl::RlSeatSpec],
    ) -> Result<(), String> {
        let seed = self.validate_rl_specs(specs)?;
        self.rl = Some(crate::rl::RlLink::start(python, package_dir, specs, seed)?);
        Ok(())
    }

    /// One frame of the RL seat whose turn it is: its command, or `None` while it thinks.
    fn rl_step(&mut self, player: PlayerId) -> AiStep {
        use crate::rl::RlStep;
        let link = self.rl.as_mut().expect("an RL seat");
        let thinking = AiStep {
            command: None,
            refused: None,
            events: Vec::new(),
            failure: None,
            progress: None,
            compute: Duration::ZERO,
            plan: None,
        };
        let connected = link.connected();
        let started = Instant::now();
        let step = link.step(&self.session.state, &self.data);
        let thinking = AiStep {
            compute: link.take_compute()
                + if connected {
                    started.elapsed()
                } else {
                    Duration::ZERO
                },
            plan: link.take_plan(),
            ..thinking
        };
        match step {
            Ok(RlStep::Thinking) => AiStep {
                progress: link.progress(),
                ..thinking
            },
            Ok(RlStep::Play(command)) => match self.session.submit(&self.data, command.clone()) {
                Ok(events) => AiStep {
                    command: Some(command),
                    events,
                    ..thinking
                },
                Err(e) => {
                    link.refused(player, command.clone());
                    AiStep {
                        command: Some(command),
                        refused: Some(e.to_string()),
                        ..thinking
                    }
                }
            },
            Err(e) => {
                self.rl = None;
                AiStep {
                    failure: Some(format!("{e}. The RL seats are now played by hand.")),
                    ..thinking
                }
            }
        }
    }

    /// Plays the AI's next command, if an AI is to act. Call once per frame while
    /// `is_ai_turn` holds; the turn passes on with the AI's `EndTurn`. A refused command is
    /// reported to the AI, which then moves on (ARCHITECTURE.md §14.2).
    pub fn ai_step(&mut self) -> Option<AiStep> {
        let step = self.ai_step_inner();
        self.broadcast();
        step
    }

    fn ai_step_inner(&mut self) -> Option<AiStep> {
        if !self.is_ai_turn() {
            return None;
        }
        let player = self.session.state.active_player;
        if self.is_rl_seat(player) {
            return Some(self.rl_step(player));
        }
        let ai = self.ai.get_mut(&player)?;
        let started = Instant::now();
        let command = ai.next_command(&self.session.state, &self.data);
        let compute = started.elapsed();
        match self.session.submit(&self.data, command.clone()) {
            Ok(events) => Some(AiStep {
                command: Some(command),
                refused: None,
                events,
                failure: None,
                progress: None,
                compute,
                plan: None,
            }),
            Err(e) => {
                ai.refused(&self.session.state, &self.data, &command);
                Some(AiStep {
                    command: Some(command),
                    refused: Some(e.to_string()),
                    events: Vec::new(),
                    failure: None,
                    progress: None,
                    compute,
                    plan: None,
                })
            }
        }
    }

    /// Serves the Claude seats `seats` to Claude Code on 127.0.0.1:`port` (0: any free port)
    /// (ARCHITECTURE.md §14.13). Returns the port. A Claude seat is a human seat to the engine.
    #[cfg(not(target_family = "wasm"))]
    pub fn host_claude(&mut self, port: u16, seats: &[PlayerId]) -> Result<u16, String> {
        let s = &self.session.state;
        for p in seats {
            match s.config.player_configs.get(p.index()) {
                Some(_) if !self.ai.contains_key(p) => {}
                Some(_) => return Err(format!("Player {} is an AI seat", p.0 + 1)),
                None => return Err(format!("there is no Player {}", p.0 + 1)),
            }
        }
        let link = aok_claude::link::Link::listen(port, seats, s.config.match_id)
            .map_err(|e| format!("cannot listen on port {port}: {e}"))?;
        let port = link.port();
        self.claude = Some(link);
        Ok(port)
    }

    /// Serves Claude Code's pending requests. Call once per frame while the match screen runs.
    #[cfg(not(target_family = "wasm"))]
    pub fn claude_poll(&mut self) -> Option<aok_claude::link::Polled> {
        let link = self.claude.as_mut()?;
        let polled = link.poll(&mut self.session, &self.data);
        self.broadcast();
        Some(polled)
    }

    /// Whether a Claude seat is to act now.
    pub fn is_claude_turn(&self) -> bool {
        #[cfg(not(target_family = "wasm"))]
        {
            let s = &self.session.state;
            s.outcome.is_none()
                && self
                    .claude
                    .as_ref()
                    .is_some_and(|l| l.is_seat(s.active_player))
        }
        #[cfg(target_family = "wasm")]
        false
    }

    /// The whole action log: the save file (ARCHITECTURE.md §10).
    pub fn save(&self) -> Vec<u8> {
        serial::encode(&self.session.log)
    }

    pub fn load(data: Arc<GameData>, bytes: &[u8]) -> Result<Self, String> {
        let log: ActionLog = serial::decode(bytes).map_err(|e| e.to_string())?;
        // A save from before a rule change can hold a command today's rules refuse; replaying
        // it would panic, so say so instead.
        let mut state = log.seed_state.clone();
        for (i, e) in log.entries.iter().enumerate() {
            if let Err(err) = aok_engine::mutation::apply_command(&mut state, &data, &e.command) {
                return Err(format!(
                    "this save no longer plays under the current rules: command {} of {} ({err}). \
                     Watch Replay shows it up to that point",
                    i + 1,
                    log.entries.len()
                ));
            }
        }
        let session = GameSession::from_log(log, &data, None);
        let mut this = Self::with_ai(data, session);
        // The DS AIs rebuild their memory by playing along the log; a seat another controller
        // had for a while starts afresh.
        for p in aok_engine::ai::catch_up(&mut this.ai, &this.session.log, &this.data) {
            if let Some(a) = AiPlayer::for_seat(&this.session.state, p, &AI) {
                this.ai.insert(p, a);
            }
        }
        Ok(this)
    }

    /// A command from a player at this screen. Online, a remote seat's turn is not this
    /// screen's to play, and a client's command goes to the host, which answers with its events.
    pub fn submit(&mut self, command: Command) -> Result<Vec<GameEvent>, String> {
        self.submit_with(command, false)
    }

    /// A player's move, which they can take back with `undo_move` until their next command
    /// (`GameSession::submit_move`). A client's move stays on this machine until kept.
    pub fn submit_move(&mut self, command: Command) -> Result<Vec<GameEvent>, String> {
        self.submit_with(command, true)
    }

    fn submit_with(&mut self, command: Command, undoable: bool) -> Result<Vec<GameEvent>, String> {
        #[cfg(not(target_family = "wasm"))]
        match self.net.as_mut() {
            Some(crate::online::Net::Client(c)) => {
                return if undoable {
                    c.submit_move(&mut self.session, &self.data, command)
                } else {
                    c.submit(&mut self.session, &self.data, command)
                };
            }
            Some(crate::online::Net::Host(h)) if h.server.is_remote_turn(&self.session) => {
                return Err(CommandError::NotYourTurn.to_string());
            }
            _ => {}
        }
        let events = if undoable {
            self.session.submit_move(&self.data, command)
        } else {
            self.session.submit(&self.data, command)
        }
        .map_err(|e| e.to_string())?;
        self.broadcast();
        Ok(events)
    }

    /// Hosting: sends the clients what was logged since the last broadcast.
    fn broadcast(&mut self) {
        #[cfg(not(target_family = "wasm"))]
        if let Some(crate::online::Net::Host(h)) = self.net.as_mut() {
            h.broadcast(&self.session);
        }
    }

    /// Hosts this match online at `online::PORT` for the human seats `seats`, which players on
    /// other machines join with this machine's address.
    #[cfg(not(target_family = "wasm"))]
    pub fn host_online(&mut self, seats: &[PlayerId], names: &[String]) -> Result<(), String> {
        let s = &self.session.state;
        for p in seats {
            match s.config.player_configs.get(p.index()) {
                Some(_) if !self.ai.contains_key(p) => {}
                Some(_) => return Err(format!("Player {} is an AI seat", p.0 + 1)),
                None => return Err(format!("there is no Player {}", p.0 + 1)),
            }
            if self.claude.as_ref().is_some_and(|l| l.is_seat(*p)) {
                return Err(format!("Claude plays Player {}", p.0 + 1));
            }
        }
        let host = crate::online::Host::listen(&self.session, seats.to_vec(), names)
            .map_err(|e| format!("cannot listen on port {}: {e}", crate::online::PORT))?;
        self.net = Some(crate::online::Net::Host(host));
        Ok(())
    }

    /// Joins the match hosted at `address` as a remote seat: this machine's copy of it. The AI
    /// and any Claude or RL seats play on the host.
    #[cfg(not(target_family = "wasm"))]
    pub fn join_online(data: Arc<GameData>, address: &str, name: &str) -> Result<Self, String> {
        let (client, session) = crate::online::Client::join(address, name)?;
        Ok(Self {
            data,
            session,
            ai: BTreeMap::new(),
            claude: None,
            rl: None,
            net: Some(crate::online::Net::Client(client)),
        })
    }

    /// Online: what arrived from the other machines. Call once per frame.
    #[cfg(not(target_family = "wasm"))]
    pub fn net_poll(&mut self) -> Option<crate::online::Polled> {
        Some(match self.net.as_mut()? {
            crate::online::Net::Host(h) => h.poll(&mut self.session, &self.data),
            crate::online::Net::Client(c) => c.poll(&mut self.session, &self.data),
        })
    }

    /// Online: whether the player to act now plays on another machine.
    pub fn is_remote_turn(&self) -> bool {
        #[cfg(not(target_family = "wasm"))]
        {
            let s = &self.session.state;
            s.outcome.is_none()
                && match self.net.as_ref() {
                    Some(crate::online::Net::Host(h)) => h.server.is_remote_turn(&self.session),
                    Some(crate::online::Net::Client(c)) => s.active_player != c.client.player,
                    None => false,
                }
        }
        #[cfg(target_family = "wasm")]
        false
    }

    pub fn undo_move(&mut self) -> bool {
        #[cfg(not(target_family = "wasm"))]
        if let Some(crate::online::Net::Client(c)) = self.net.as_mut() {
            return c.undo_move(&mut self.session);
        }
        self.session.undo_move()
    }

    /// Keeps the pending move without ending the unit's turn (`GameSession::keep_move`), so
    /// that its player sees around its new tile and can act from there.
    pub fn keep_move(&mut self) -> Result<Vec<GameEvent>, String> {
        #[cfg(not(target_family = "wasm"))]
        if let Some(crate::online::Net::Client(c)) = self.net.as_mut() {
            return c.keep_move(&mut self.session, &self.data);
        }
        let events = self.session.keep_move(&self.data);
        self.broadcast();
        Ok(events)
    }

    /// The tiles where a new Town Center would be too close to a Town Center or white flag that
    /// `viewer` knows of (REQUIREMENTS.md §5.4a).
    fn town_center_zone(&self, viewer: PlayerId) -> Vec<[u16; 2]> {
        let s = self.state();
        let team = s.team_of(viewer);
        let at = |p: TilePos| s.visibility[&team].get(&s.map, p);
        let centers: Vec<TilePos> = s
            .buildings
            .values()
            .filter(|b| b.kind == BuildingKind::TownCenter && b.hp > 0)
            .filter(|b| s.team_of(b.owner) == team || at(b.pos) == VisibilityState::Visible)
            .map(|b| b.pos)
            .collect();
        let flags: Vec<TilePos> = s
            .map
            .white_flag_tiles
            .keys()
            .copied()
            .filter(|p| at(*p) != VisibilityState::Blackmap)
            .collect();
        (0..s.map.height)
            .flat_map(|y| (0..s.map.width).map(move |x| TilePos::new(x, y)))
            .filter(|p| {
                centers.iter().any(|c| s.map.manhattan(*c, *p) < TC_SPACING)
                    || flags
                        .iter()
                        .any(|f| f != p && s.map.manhattan(*f, *p) < TC_SPACING)
            })
            .map(|p| [p.x, p.y])
            .collect()
    }

    /// The unit of the pending move and how its team sees its new tile, when not `Visible`: the
    /// view and its actions then give nothing of that tile away (REQUIREMENTS.md §7.8).
    fn unseen_mover(&self) -> Option<(UnitId, VisibilityState)> {
        let s = self.state();
        let id = self.session.undoable_move()?;
        let u = s.units.get(&id)?;
        let seen = s.visibility[&s.team_of(u.owner)].get(&s.map, u.pos?);
        (seen != VisibilityState::Visible).then_some((id, seen))
    }

    fn state(&self) -> &GameState {
        &self.session.state
    }

    /// The terrain, which never changes during a match.
    pub fn terrain(&self) -> Value {
        let m = &self.state().map;
        json!({
            "width": m.width,
            "height": m.height,
            "tiles": m.tiles.iter().map(|t| t.as_str()).collect::<Vec<_>>(),
            "wrap_x": m.wrap_x,
        })
    }

    /// The match as `viewer` sees it: their team's visibility, the units and buildings in
    /// sight, every player's public figures and their own resources and messages.
    pub fn view(&self, viewer: PlayerId) -> Value {
        self.view_as(viewer, false)
    }

    /// `view`, or with `all` the bird's-eye view of a replay (REQUIREMENTS.md §16.7): every
    /// tile visible, every unit and building, every player's resources and messages.
    pub fn view_as(&self, viewer: PlayerId, all: bool) -> Value {
        let s = self.state();
        let d = &*self.data;
        let team = s.team_of(viewer);
        let vis = &s.visibility[&team];
        let at = |p: TilePos| {
            if all {
                VisibilityState::Visible
            } else {
                vis.get(&s.map, p)
            }
        };
        let seen = |p: TilePos| at(p) != VisibilityState::Blackmap;
        let friendly = |owner: PlayerId| all || s.are_friendly(owner, viewer);

        let visibility: String = vis
            .tiles
            .iter()
            .map(|v| match v {
                _ if all => 'V',
                VisibilityState::Blackmap => 'B',
                VisibilityState::FogOfWar => 'F',
                VisibilityState::Visible => 'V',
            })
            .collect();
        // A move not yet kept reveals nothing, not even its own tile: the unit is marked, so
        // the frontend draws it over the fog.
        let unseen_mover = if all {
            None
        } else {
            self.unseen_mover().map(|m| m.0)
        };
        let players: Vec<Value> = s
            .players
            .iter()
            .map(|p| {
                let own = friendly(p.id);
                let pending = p.pending_research.as_ref().map(|r| match &r.kind {
                    PendingKind::Tech(t) => json!({"tech": t.as_str(), "name": pretty(t.as_str())}),
                    PendingKind::AgeAdvance => json!({"age_advance": true, "name": "Age Up"}),
                });
                let income = own.then(|| {
                    let i = calculate_turn_income(s, d, p.id);
                    json!({"food": i.food, "gold": i.gold})
                });
                json!({
                    "id": p.id.0,
                    "civ": p.civ.as_str(),
                    "civ_name": pretty(p.civ.as_str()),
                    "age": p.age,
                    "team": s.config.player_configs[p.id.index()].team,
                    "is_ai": self.is_ai_seat(p.id),
                    "defeated": p.defeated_round.is_some(),
                    "food": own.then_some(p.food),
                    "gold": own.then_some(p.gold),
                    "income": income,
                    "unit_cap": p.unit_cap,
                    "town_center_cap": building_cap(s, p.id, BuildingKind::TownCenter),
                    "unit_count": s.units.values().filter(|u| u.owner == p.id).count(),
                    "techs_this_age": techs_of_current_age(s, d, p.id),
                    "pending": if own { pending } else { None },
                    "score": p.score,
                    "score_history": p.score_history.iter().map(|r| json!({
                        "round": r.round,
                        "score": r.score,
                    })).collect::<Vec<_>>(),
                })
            })
            .collect();
        let units: Vec<Value> = s
            .units
            .values()
            .filter_map(|u| {
                let pos = u.pos?;
                (friendly(u.owner) || at(pos) == VisibilityState::Visible).then(|| {
                    let rec = &d.units[&u.kind];
                    json!({
                        "id": u.id.0,
                        "kind": u.kind.as_str(),
                        "name": unit_name(s, u),
                        "owner": u.owner.0,
                        "civ": s.player(u.owner).civ.as_str(),
                        "hp": u.hp,
                        "x": pos.x,
                        "y": pos.y,
                        "has_moved": u.has_moved,
                        "has_acted": u.has_acted,
                        "newly_trained": u.is_newly_trained,
                        "relic": u.carried_relic,
                        "ribbons": ribbons(u, rec),
                        "is_hero": rec.is_hero,
                        "powered": u.stat_mod.is_some(),
                        "unseen_tile": unseen_mover == Some(u.id),
                    })
                })
            })
            .collect();
        let buildings: Vec<Value> = s
            .buildings
            .values()
            .filter_map(|b| {
                let size = d.buildings[&b.kind].footprint;
                let tiles = s.map.footprint(b.pos, size);
                (friendly(b.owner) || tiles.iter().any(|t| at(*t) == VisibilityState::Visible))
                    .then(|| {
                        json!({
                            "id": b.id.0,
                            "kind": kind_str(b.kind),
                            "name": pretty(&kind_str(b.kind)),
                            "owner": b.owner.0,
                            "civ": s.player(b.owner).civ.as_str(),
                            "hp": b.hp,
                            "x": b.pos.x,
                            "y": b.pos.y,
                            "footprint": size,
                            "complete": b.is_complete,
                            "active": b.is_active,
                            "relic": b.has_relic,
                            "walls": b.wall_level,
                        })
                    })
            })
            .collect();
        let visible_tiles = |it: Vec<TilePos>| -> Vec<[u16; 2]> {
            it.into_iter()
                .filter(|p| at(*p) == VisibilityState::Visible)
                .map(|p| [p.x, p.y])
                .collect()
        };
        // Goats, Coins and Ruins: in Fog as the team last saw them (taken ones stay until seen).
        let (pickups, ruins) = if all {
            (
                s.map.pickups.iter().map(|(p, k)| (*p, *k)).collect(),
                s.map.ruins.iter().copied().collect(),
            )
        } else {
            (s.known_pickups(team), s.known_ruins(team))
        };
        let pickups: Vec<Value> = pickups
            .iter()
            .map(|(p, k)| json!({"x": p.x, "y": p.y, "kind": k}))
            .collect();
        let ruins: Vec<[u16; 2]> = ruins.iter().map(|p| [p.x, p.y]).collect();
        let resources: Vec<Value> = s
            .map
            .resource_tiles
            .iter()
            .filter(|(p, _)| seen(**p))
            .map(|(p, k)| json!({"x": p.x, "y": p.y, "kind": k}))
            .collect();
        let flags = |m: &std::collections::BTreeMap<TilePos, _>| -> Vec<[u16; 2]> {
            m.keys().filter(|p| seen(**p)).map(|p| [p.x, p.y]).collect()
        };
        let messages: Vec<Value> = s
            .message_log
            .iter()
            .filter(|m| all || m.player == viewer)
            .map(|m| json!({"round": m.round, "player": m.player.0, "text": message_text(s, d, m)}))
            .collect();
        json!({
            "viewer": viewer.0,
            "round": s.round_number,
            "active_player": s.active_player.0,
            "outcome": s.outcome.as_ref().map(|o| json!({
                "winner": o.winner.0,
                "ranking": o.ranking.iter().map(|p| p.0).collect::<Vec<_>>(),
            })),
            "victory": s.config.victory_condition,
            // A player who wins by holding out (REQUIREMENTS.md §13.6): Hannibal's Crossing.
            "hold_out": s.hold_out.map(|h| json!({"player": h.player.0, "rounds": h.rounds})),
            "players": players,
            "visibility": visibility,
            "units": units,
            "buildings": buildings,
            "relics": visible_tiles(s.map.relics.iter().copied().collect()),
            "ruins": ruins,
            "pickups": pickups,
            "resources": resources,
            "white_flags": flags(&s.map.white_flag_tiles),
            "mill_flags": flags(&s.map.mill_flag_tiles),
            "wonders": s.wonder_timers.values().map(|w| json!({
                "owner": w.owner.0,
                "rounds_elapsed": w.rounds_elapsed,
                "rounds_required": w.rounds_required,
            })).collect::<Vec<_>>(),
            "messages": messages,
            "mission": self.mission_view(),
        })
    }

    /// A mission's id and objectives (hidden ones left out), or null outside missions.
    pub fn mission_view(&self) -> Value {
        let s = self.state();
        let Some(m) = &s.config.mission else {
            return Value::Null;
        };
        let objectives: Vec<Value> = m
            .objectives
            .iter()
            .enumerate()
            .filter(|(_, o)| o.role != ObjectiveRole::Hidden)
            .map(|(i, o)| {
                json!({
                    "id": i,
                    "text": o.text,
                    "bonus": o.role == ObjectiveRole::Bonus,
                    "met": s.mission.met.get(i).copied().unwrap_or(false),
                    // Holds to the end rather than being achieved: "Joan must survive".
                    "condition": matches!(o.kind, mission::ObjectiveKind::UnitSurvives { .. }),
                })
            })
            .collect();
        json!({
            "id": m.id,
            "objectives": objectives,
            "met": s.mission.met,
            "spawned": s.mission.spawned,
            "goals": m.has_goals(),
            "script": self.script_view(),
        })
    }

    /// A mission script's dialogue, camera and marks (`aok_engine::script`), or null.
    fn script_view(&self) -> Value {
        let s = self.state();
        let Some(file) = s.config.mission.as_ref().and_then(|m| m.script.as_deref()).and_then(script::script) else {
            return Value::Null;
        };
        let sc = &s.mission.script;
        let tiles = |ts: &[TilePos]| ts.iter().map(|t| [t.x, t.y]).collect::<Vec<_>>();
        let marked_tiles: Vec<[u16; 2]> = sc
            .marked_areas
            .iter()
            .flat_map(|a| tiles(file.area(*a)))
            .collect();
        let marked_units: Vec<u32> = sc
            .marked_groups
            .iter()
            .flat_map(|g| script::group_units(s, *g))
            .map(|id| id.0)
            .collect();
        json!({
            "dialog": sc.dialog.as_ref().map(|d| json!({
                "speaker": d.speaker,
                "text": d.text,
                "ask": d.ask.is_some(),
            })),
            "camera_seq": sc.camera_seq,
            "camera": tiles(&sc.camera),
            "marked_tiles": marked_tiles,
            "marked_units": marked_units,
        })
    }

    /// A unit's stats as `viewer` may know them, and when it is `viewer`'s own unit on their
    /// turn, everything it can do now. Null for a unit of another team that `viewer` does not
    /// see now: what the live state knows of it (where it is, how far it reaches) is hidden.
    pub fn unit_actions(&self, id: UnitId, viewer: PlayerId) -> Value {
        let s = self.state();
        let d = &*self.data;
        let Some(u) = s.units.get(&id) else {
            return Value::Null;
        };
        let own_team = s.team_of(u.owner) == s.team_of(viewer);
        if !own_team && !u.pos.is_some_and(|p| visible_to(s, viewer, p)) {
            return Value::Null;
        }
        let rec = &d.units[&u.kind];
        // The tiles the unit sees from where it stands. For another team's unit, only the tiles
        // the viewer has explored: the rest would show terrain they have never seen.
        // Not from a pending move, which reveals nothing until kept, and not without fog of
        // war, where every tile is in sight anyway.
        let viewer_map = &s.visibility[&s.team_of(viewer)];
        let vision = u
            .pos
            .filter(|_| s.config.fog_of_war && self.session.undoable_move() != Some(id))
            .map(|p| {
                let seen: Vec<TilePos> = sight_tiles(s, d, p, unit_sight(s, d, u, true))
                    .into_iter()
                    .filter(|&t| {
                        own_team || viewer_map.get(&s.map, t) != VisibilityState::Blackmap
                    })
                    .collect();
                tiles_json(&seen)
            });
        let info = json!({
            "id": id.0,
            "kind": u.kind.as_str(),
            "name": unit_name(s, u),
            "owner": u.owner.0,
            "civ": s.player(u.owner).civ.as_str(),
            "hp": u.hp,
            "atk": effective_atk(s, d, id, None, false),
            "def": effective_def(s, d, AttackTarget::Unit(id), None),
            "range": effective_range(s, d, id),
            "speed": effective_speed(s, d, u),
            "sight": unit_sight(s, d, u, true),
            "ribbons": ribbons(u, rec),
            "battles": u.battles_entered,
            "vision": vision,
            "category": rec.category,
            "abilities": rec.abilities.iter().map(|a| enum_str(&a)).collect::<Vec<_>>(),
            "has_moved": u.has_moved,
            "has_acted": u.has_acted,
            "newly_trained": u.is_newly_trained,
        });
        let Some(pos) = u
            .pos
            .filter(|_| u.owner == s.active_player && u.owner == viewer && s.outcome.is_none())
        else {
            // Another player's unit (or the match is over): how far it reaches at full speed,
            // shown for a moment when selected.
            let range = u
                .pos
                .map_or(Vec::new(), |_| tiles_json(&move_range(s, d, id)));
            return json!({"info": info, "range": range});
        };
        let ok = |cmd: &Command| validate_command(s, d, cmd).is_ok();

        // Confirm ends a unit's turn once it has moved; until then the move can be undone.
        let wait = Command::Wait { unit_id: id };
        let confirm = (u.has_moved && ok(&wait)).then(|| cmd_json(&wait));
        // Moved onto a tile its team does not see: its player may confirm the move, take it
        // back, or keep it to see and act (`keep_move`). On Blackmap, what it could do there and
        // its Defense and Sight (terrain bonuses) would show the tile, so they wait; in Fog the
        // terrain is known and only a relic lying there is hidden.
        let unseen = self.unseen_mover().filter(|m| m.0 == id).map(|m| m.1);
        if unseen == Some(VisibilityState::Blackmap) {
            let mut info = info;
            info["def"] = Value::Null;
            info["sight"] = Value::Null;
            return json!({
                "info": info,
                "moves": [], "attacks": [], "heals": [], "converts": [], "merges": [],
                "builds": [], "others": [], "powers": [],
                "confirm": confirm,
                "stay": null,
                "can_undo": true,
                "unseen_tile": true,
                "range": [],
            });
        }
        // A unit that has not moved may stay where it is: the same `Wait`, kept apart from
        // `confirm` because deselecting a unit sends `confirm` and must not end this one's turn.
        let stay = (!u.has_moved && can_move(s, id).is_ok() && ok(&wait)).then(|| cmd_json(&wait));
        let can_undo = self.session.undoable_move() == Some(id);
        // How far a unit that can no longer move would reach with its full speed.
        let range = if can_move(s, id).is_err() {
            tiles_json(&move_range(s, d, id))
        } else {
            Vec::new()
        };

        let mut moves = Vec::new();
        if can_move(s, id).is_ok() {
            for (dest, path) in reachable_paths(s, d, id) {
                let cmd = Command::MoveUnit {
                    unit_id: id,
                    path: path.clone(),
                };
                if ok(&cmd) {
                    moves.push(json!({
                        "x": dest.x,
                        "y": dest.y,
                        "path": path.iter().map(|p| [p.x, p.y]).collect::<Vec<_>>(),
                        "command": cmd_json(&cmd),
                    }));
                }
            }
        }

        let attacks: Vec<Value> = query::attack_targets(s, d, id)
            .into_iter()
            .map(|t| {
                let b = preview_battle(s, d, id, t);
                let cmd = Command::Attack {
                    attacker_id: id,
                    target: t,
                };
                json!({
                    "target": target_json(s, d, t),
                    "tiles": tiles_json(&target_tiles(s, d, t)),
                    "attacker_hp": b.attacker_new_hp,
                    "defender_hp": b.defender_new_hp,
                    "attacker_killed": b.attacker_killed,
                    "defender_killed": b.defender_killed,
                    "countered": b.defender_countered,
                    "defender_first": b.defender_struck_first,
                    "breakdown": b.breakdown,
                    "command": cmd_json(&cmd),
                })
            })
            .collect();

        let mut heals = Vec::new();
        let mut converts = Vec::new();
        let mut merges = Vec::new();
        for (other, o) in &s.units {
            let Some(opos) = o.pos else { continue };
            let dist = s.map.manhattan(pos, opos);
            let entry = |cmd: &Command, extra: Value| {
                let mut v = json!({
                    "target": target_json(s, d, AttackTarget::Unit(*other)),
                    "tiles": [[opos.x, opos.y]],
                    "command": cmd_json(cmd),
                });
                if let (Value::Object(m), Value::Object(e)) = (&mut v, extra) {
                    m.extend(e);
                }
                v
            };
            if dist <= 1 {
                let heal = Command::Heal {
                    healer_id: id,
                    target_id: *other,
                };
                if ok(&heal) {
                    let amount = can_heal(s, d, id, *other).unwrap_or(0);
                    heals.push(entry(&heal, json!({"amount": amount})));
                }
                let merge = Command::MergeUnit {
                    initiator_id: id,
                    target_id: *other,
                };
                if ok(&merge) {
                    merges.push(entry(&merge, json!({})));
                }
            }
            if dist <= 2 {
                let convert = Command::Convert {
                    monk_id: id,
                    target_id: *other,
                };
                if ok(&convert) {
                    let chance = can_convert(s, d, id, *other).unwrap_or(0);
                    converts.push(entry(&convert, json!({"chance": chance})));
                }
            }
        }

        let mut builds = Vec::new();
        if rec.abilities.contains(Ability::Build) {
            let age = s.player(u.owner).age;
            for (kind, brec) in d.buildings.iter().filter(|(_, b)| b.min_age <= age) {
                let positions = query::build_positions(s, d, id, *kind);
                let error = positions.is_empty().then(|| {
                    let cmd = Command::BuildBuilding {
                        builder_id: id,
                        kind: *kind,
                        pos,
                    };
                    validate_command(s, d, &cmd)
                        .err()
                        .map_or("no valid position".to_owned(), |e| e.to_string())
                });
                // Placeable but for the cost: validation checks the cost last, so an anchor
                // refused only for it is a valid site.
                let placeable = !positions.is_empty()
                    || query::build_anchors(s, d, id, *kind).into_iter().any(|p| {
                        let cmd = Command::BuildBuilding {
                            builder_id: id,
                            kind: *kind,
                            pos: p,
                        };
                        matches!(
                            validate_command(s, d, &cmd),
                            Err(CommandError::CannotAfford { .. })
                        )
                    });
                // A site that is fine but for the Town Center spacing is offered all the same, so
                // that choosing it can say why not and show where the known ones rule it out.
                let too_close = (*kind == BuildingKind::TownCenter
                    && placement_valid(s, d, id, *kind, pos)
                        == Err(PlacementError::TooCloseToTownCenter))
                .then(|| self.town_center_zone(viewer));
                builds.push(json!({
                    "kind": kind_str(*kind),
                    "placeable": placeable,
                    "too_close": too_close,
                    "name": pretty(&kind_str(*kind)),
                    "footprint": brec.footprint,
                    "cost": effective_cost(s, d, u.owner, &CostKind::Build(*kind)),
                    "error": error,
                    "options": positions.iter().map(|p| {
                        let cmd = Command::BuildBuilding { builder_id: id, kind: *kind, pos: *p };
                        json!({"x": p.x, "y": p.y, "command": cmd_json(&cmd)})
                    }).collect::<Vec<_>>(),
                }));
            }
        }

        let mut others = Vec::new();
        let mut other = |label: &str, cmd: Command| {
            if ok(&cmd) {
                others.push(json!({"label": label, "command": cmd_json(&cmd)}));
            }
        };
        other(
            "Finish Building",
            Command::FinishBuilding { builder_id: id },
        );
        if unseen.is_none() {
            other(
                "Take Relic",
                Command::CaptureRelic {
                    monk_id: id,
                    from: RelicSource::Tile,
                },
            );
        }
        if let Some(&b) = s.map.buildings.get(&pos) {
            let cost = repair_cost(s, d, u.owner, b);
            other(
                &format!("Repair ({} food, {} gold)", cost.food, cost.gold),
                Command::RepairBuilding {
                    builder_id: id,
                    target_id: b,
                },
            );
            other(
                "Take Relic from Church",
                Command::CaptureRelic {
                    monk_id: id,
                    from: RelicSource::Church(b),
                },
            );
            other(
                "Donate Relic",
                Command::DonateRelic {
                    monk_id: id,
                    church_id: b,
                },
            );
            let demolish = Command::DemolishBuilding {
                builder_id: id,
                target_id: b,
            };
            if ok(&demolish) {
                // Irreversible, so the front end asks first.
                let (gone, refund) = demolition(s, d, b);
                let name = pretty(&kind_str(s.buildings[&b].kind));
                let what = match gone.len() - 1 {
                    0 => format!("the {name}"),
                    1 => format!("the {name} and the town building anchored to it"),
                    n => format!("the {name} and the {n} town buildings anchored to it"),
                };
                others.push(json!({
                    "label": format!("Demolish (+{} food, +{} gold)", refund.food, refund.gold),
                    "command": cmd_json(&demolish),
                    "confirm": format!(
                        "Demolish {what}? You get back {} food and {} gold.",
                        refund.food, refund.gold
                    ),
                }));
            }
        }

        let powers: Vec<Value> = if rec.is_hero {
            let civ = aok_engine::systems::hero::hero_civ(d, &u.kind);
            query::hero_powers(s, d, id)
                .into_iter()
                .map(|(i, r)| {
                    let name = civ
                        .and_then(|c| d.hero_powers.get(c))
                        .and_then(|p| p.get(usize::from(i)))
                        .map_or_else(|| format!("Power {}", i + 1), |p| p.name.clone());
                    let cmd = Command::ActivateHeroPower {
                        hero_id: id,
                        power_index: i,
                    };
                    match r {
                        Ok(units) => json!({
                            "name": name,
                            "affected": units.iter().map(|u| u.0).collect::<Vec<_>>(),
                            "error": validate_command(s, d, &cmd).err().map(|e| e.to_string()),
                            "command": cmd_json(&cmd),
                        }),
                        Err(e) => json!({"name": name, "affected": [], "error": e.to_string(), "command": cmd_json(&cmd)}),
                    }
                })
                .collect()
        } else {
            Vec::new()
        };

        json!({
            "info": info,
            "moves": moves,
            "attacks": attacks,
            "heals": heals,
            "converts": converts,
            "merges": merges,
            "builds": builds,
            "others": others,
            "powers": powers,
            "confirm": confirm,
            "stay": stay,
            "can_undo": can_undo,
            "unseen_tile": unseen.is_some(),
            "range": range,
        })
    }

    /// A building's state as `viewer` may know it (null for another team's building out of
    /// sight), and when it is `viewer`'s own on their turn, what it trains and researches.
    pub fn building_actions(&self, id: BuildingId, viewer: PlayerId) -> Value {
        let s = self.state();
        let d = &*self.data;
        let Some(b) = s.buildings.get(&id) else {
            return Value::Null;
        };
        let rec = &d.buildings[&b.kind];
        // Another team's building out of sight (as in the view): nothing of its live state.
        if s.team_of(b.owner) != s.team_of(viewer)
            && !s
                .map
                .footprint(b.pos, rec.footprint)
                .iter()
                .any(|t| visible_to(s, viewer, *t))
        {
            return Value::Null;
        }
        let info = json!({
            "id": id.0,
            "kind": kind_str(b.kind),
            "name": pretty(&kind_str(b.kind)),
            "owner": b.owner.0,
            "civ": s.player(b.owner).civ.as_str(),
            "hp": b.hp,
            "def": effective_def(s, d, AttackTarget::Building(id), None),
            "food_income": rec.food_income,
            "gold_income": rec.gold_income,
            "defense_boost": rec.defense_boost,
            "complete": b.is_complete,
            "active": b.is_active,
            "relic": b.has_relic,
            "walls": b.wall_level,
            "max_walls": WALL_MAX_LEVEL,
            "attack": s.config.building_attacks.then_some(rec.attack_stat).filter(|a| *a > 0),
            "attack_range": rec.attack_range,
            "has_fired": b.has_fired,
        });
        if b.owner != s.active_player || b.owner != viewer || s.outcome.is_some() {
            return json!({"info": info});
        }
        let train: Vec<Value> = query::train_options(s, d, id)
            .into_iter()
            .map(|(kind, cost, check)| {
                let cmd = Command::TrainUnit {
                    building_id: id,
                    kind: kind,
                };
                json!({
                    "kind": kind.as_str(),
                    "name": pretty(kind.as_str()),
                    "cost": cost,
                    "error": check.err().map(|e| e.to_string()),
                    "command": cmd_json(&cmd),
                })
            })
            .collect();
        let p = s.player(b.owner);
        let mut techs: Vec<_> = d.techs.values().filter(|t| t.building == b.kind).collect();
        techs.sort_by_key(|t| (t.min_age, t.id));
        let research: Vec<Value> = techs
            .into_iter()
            .map(|t| {
                let cmd = Command::StartResearch {
                    building_id: id,
                    tech_id: t.id,
                };
                let pending =
                    matches!(&p.pending_research, Some(r) if r.kind == PendingKind::Tech(t.id));
                json!({
                    "tech": t.id.as_str(),
                    "name": pretty(t.id.as_str()),
                    "age": t.min_age,
                    "cost": effective_cost(s, d, b.owner, &CostKind::Research(t.id)),
                    "researched": p.researched_techs.contains(&t.id),
                    "pending": pending,
                    "error": validate_command(s, d, &cmd).err().map(|e| e.to_string()),
                    "command": cmd_json(&cmd),
                })
            })
            .collect();
        let fires: Vec<Value> = query::building_attack_targets(s, d, id)
            .into_iter()
            .map(|t| {
                let strike = resolve_building_strike(s, d, id, t);
                let cmd = Command::BuildingAttack {
                    building_id: id,
                    target_id: t,
                };
                let target = AttackTarget::Unit(t);
                json!({
                    "target": target_json(s, d, target),
                    "tiles": tiles_json(&target_tiles(s, d, target)),
                    "damage": strike.damage,
                    "defender_hp": strike.target_new_hp,
                    "defender_killed": strike.target_killed,
                    "command": cmd_json(&cmd),
                })
            })
            .collect();
        let mut others = Vec::new();
        if s.config.tc_walls && b.kind == BuildingKind::TownCenter && b.wall_level < WALL_MAX_LEVEL
        {
            let cmd = Command::UpgradeWalls { building_id: id };
            let verb = if b.wall_level == 0 {
                "Build Walls"
            } else {
                "Upgrade Walls"
            };
            others.push(json!({
                "label": verb,
                "cost": WALL_COST,
                "tooltip": format!(
                    "Wall level {} of {WALL_MAX_LEVEL}: +{WALL_DEF_PCT}% DEF for this Town Center and the town buildings around it. \
                     Walled, it can be attacked only from an adjacent tile, except by siege. \
                     Needs the {:?} Age.",
                    b.wall_level + 1,
                    wall_age(b.wall_level + 1)
                ),
                "error": validate_command(s, d, &cmd).err().map(|e| e.to_string()),
                "command": cmd_json(&cmd),
            }));
        }
        json!({
            "info": info,
            "train": train,
            "research": research,
            "fires": fires,
            "others": others,
        })
    }

    /// The active player's own actions: Age Up, cancelling research, trading, ending the turn.
    pub fn player_actions(&self) -> Value {
        let s = self.state();
        let d = &*self.data;
        let player = s.active_player;
        let check = |cmd: &Command| validate_command(s, d, cmd).err().map(|e| e.to_string());
        let age_cmd = Command::BeginAgeAdvance;
        let age_up = match can_advance(s, d, player) {
            Ok(cost) => {
                json!({"cost": cost, "error": check(&age_cmd), "command": cmd_json(&age_cmd)})
            }
            Err(e) => json!({"cost": null, "error": e.to_string(), "command": cmd_json(&age_cmd)}),
        };
        let required = d
            .age_advance_from(s.player(player).age)
            .map(|r| r.techs_required);
        let trade = |receive: Resource| {
            let cmd = Command::TradeResources { receive };
            json!({"error": check(&cmd), "command": cmd_json(&cmd)})
        };
        // Every tech in the game for the research menu, including those whose building the
        // player has not built yet (`has_building` false), with that building's own age.
        let me = s.player(player);
        let mut all_techs: Vec<_> = d.techs.values().collect();
        all_techs.sort_by_key(|t| (t.min_age, t.building, t.id));
        let techs: Vec<Value> = all_techs
            .into_iter()
            .map(|t| {
                let has_building = s
                    .buildings
                    .values()
                    .any(|b| b.owner == player && b.kind == t.building && b.is_complete);
                let building_rec = d.buildings.get(&t.building);
                json!({
                    "tech": t.id.as_str(),
                    "name": pretty(t.id.as_str()),
                    "age": t.min_age,
                    "building": kind_str(t.building),
                    "building_name": pretty(&kind_str(t.building)),
                    "building_age": building_rec.map(|b| b.min_age),
                    "has_building": has_building,
                    "cost": effective_cost(s, d, player, &CostKind::Research(t.id)),
                    "researched": me.researched_techs.contains(&t.id),
                })
            })
            .collect();
        json!({
            "techs": techs,
            "age_up": age_up,
            "age_up_techs_required": required,
            "cancel": {"error": check(&Command::CancelResearch), "command": cmd_json(&Command::CancelResearch)},
            "trade_give": trade_price(s, d, player),
            "trade_receive": TRADE_RECEIVE,
            "buy_food": trade(Resource::Food),
            "buy_gold": trade(Resource::Gold),
            "end_turn": {"error": check(&Command::EndTurn), "command": cmd_json(&Command::EndTurn)},
        })
    }
}

/// Parses a command the frontend built. Godot's JSON writes every number as a float, so integral
/// floats are turned back into integers first.
pub fn parse_command(text: &str) -> Result<Command, String> {
    let mut v: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    integral(&mut v);
    serde_json::from_value(v).map_err(|e| e.to_string())
}

/// Parses a `MatchConfig` the frontend built (see `parse_command` for numbers).
pub fn parse_config(text: &str) -> Result<MatchConfig, String> {
    let mut v: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    integral(&mut v);
    serde_json::from_value(v).map_err(|e| e.to_string())
}

fn integral(v: &mut Value) {
    match v {
        Value::Number(n) => {
            if let Some(f) = n.as_f64().filter(|_| n.is_f64())
                && f.fract() == 0.0
                && (0.0..1.8e19).contains(&f)
            {
                *v = Value::from(f as u64);
            }
        }
        Value::Array(a) => a.iter_mut().for_each(integral),
        Value::Object(o) => o.values_mut().for_each(integral),
        _ => {}
    }
}

/// The events a command produced, for the frontend's animations and sounds.
pub fn events_json(events: &[GameEvent]) -> Value {
    Value::Array(
        events
            .iter()
            .filter(|e| !matches!(e, GameEvent::VisibilityUpdate { .. }))
            .map(|e| serde_json::to_value(e).unwrap_or(Value::Null))
            .collect(),
    )
}

/// The static records the frontend shows: unit, building, terrain, tech and civ tables, and the
/// library text.
/// The shipped tutorial lessons, in order: id, title, summary and map.
/// A unit's name: a campaign character's own, else its kind's.
fn unit_name(s: &GameState, u: &aok_engine::state::UnitInstance) -> String {
    s.mission
        .script
        .names
        .get(&u.id)
        .cloned()
        .unwrap_or_else(|| pretty(u.kind.as_str()))
}

pub fn lessons() -> Value {
    let lessons = mission::lessons().unwrap_or_default();
    Value::Array(
        lessons
            .iter()
            .map(|m| {
                json!({
                    "id": m.id,
                    "title": m.title,
                    "summary": m.summary,
                    "briefing": m.briefing,
                    "debriefing": m.debriefing,
                    "map": m.map,
                    "objectives": m.objectives.iter()
                        .filter(|o| o.role != ObjectiveRole::Hidden)
                        .map(|o| json!({"text": o.text, "bonus": o.role == ObjectiveRole::Bonus}))
                        .collect::<Vec<_>>(),
                })
            })
            .collect(),
    )
}

pub fn catalog(data: &GameData) -> Value {
    json!({
        "units": data.units.values().collect::<Vec<_>>(),
        "buildings": data.buildings.values().collect::<Vec<_>>(),
        "terrain": data.terrain.values().collect::<Vec<_>>(),
        "techs": data.techs.values().collect::<Vec<_>>(),
        // `hero_costs`: the hero's respawn cost by age, [food, gold] (REQUIREMENTS.md §8.4).
        "civs": data.civs.iter().map(|(c, r)| json!({
            "id": c.as_str(),
            "name": pretty(c.as_str()),
            "hero_costs": r.hero_age_stats.iter()
                .map(|(age, h)| (format!("{age:?}"), [h.cost_food, h.cost_gold]))
                .collect::<BTreeMap<_, _>>(),
        })).collect::<Vec<_>>(),
        "map_styles": MapStyle::ALL.iter().map(|s| json!({"id": enum_id(s), "name": s.name()})).collect::<Vec<_>>(),
        "hero_powers": &data.hero_powers,
        "library": &data.library,
    })
}

fn cmd_json(cmd: &Command) -> Value {
    serde_json::to_value(cmd).unwrap_or(Value::Null)
}

fn tiles_json(tiles: &[TilePos]) -> Vec<[u16; 2]> {
    tiles.iter().map(|p| [p.x, p.y]).collect()
}

fn target_json(s: &GameState, d: &GameData, t: AttackTarget) -> Value {
    match t {
        AttackTarget::Unit(id) => {
            let u = &s.units[&id];
            json!({"unit": id.0, "name": pretty(u.kind.as_str()), "owner": u.owner.0, "hp": u.hp})
        }
        AttackTarget::Building(id) => {
            let b = &s.buildings[&id];
            let _ = d;
            json!({"building": id.0, "name": pretty(&kind_str(b.kind)), "owner": b.owner.0, "hp": b.hp})
        }
    }
}

/// A unit enum variant's serde name, e.g. `"RiverValleys"`.
pub fn enum_id<T: Serialize>(v: &T) -> String {
    enum_str(v)
}

fn enum_str<T: Serialize>(v: &T) -> String {
    match serde_json::to_value(v) {
        Ok(Value::String(s)) => s,
        _ => String::new(),
    }
}

/// `BuildingKind` as written in the data files, e.g. `"TOWN_CENTER"`.
pub fn kind_str(kind: BuildingKind) -> String {
    enum_str(&kind)
}

/// `"MEN_AT_ARMS"` → `"Men at Arms"`; `"GoodOmen"` → `"Good Omen"`.
pub fn pretty(id: &str) -> String {
    let mut words = Vec::new();
    for part in id.split('_').filter(|p| !p.is_empty()) {
        if part.chars().all(|c| c.is_uppercase() || c.is_ascii_digit()) {
            words.push(part.to_lowercase());
        } else {
            // CamelCase
            let mut w = String::new();
            for c in part.chars() {
                if c.is_uppercase() && !w.is_empty() {
                    words.push(std::mem::take(&mut w).to_lowercase());
                }
                w.push(c);
            }
            words.push(w.to_lowercase());
        }
    }
    words
        .iter()
        .enumerate()
        .map(|(i, w)| {
            if i > 0 && matches!(w.as_str(), "of" | "at" | "the" | "for" | "and") {
                w.clone()
            } else {
                let mut c = w.chars();
                c.next()
                    .map(|f| f.to_uppercase().chain(c).collect())
                    .unwrap_or_default()
            }
        })
        .collect::<Vec<String>>()
        .join(" ")
}

fn player_name(s: &GameState, p: PlayerId) -> String {
    format!("Player {} ({})", p.0 + 1, pretty(s.player(p).civ.as_str()))
}

/// The message log line for an entry (REQUIREMENTS.md §16).
pub fn message_text(s: &GameState, d: &GameData, m: &MessageLogEntry) -> String {
    let building = |id: &BuildingId| {
        s.buildings
            .get(id)
            .map_or("building".to_owned(), |b| pretty(&kind_str(b.kind)))
    };
    let _ = d;
    match &m.kind {
        MessageKind::TurnIncome { food, gold } => format!("Income: +{food} food, +{gold} gold"),
        MessageKind::AttackOnOwn {
            attacker_owner,
            target,
            ..
        } => {
            let what = match target {
                AttackTarget::Unit(id) => s
                    .units
                    .get(id)
                    .map_or("unit".to_owned(), |u| pretty(u.kind.as_str())),
                AttackTarget::Building(id) => building(id),
            };
            format!("{} attacked your {what}", player_name(s, *attacker_owner))
        }
        MessageKind::ResearchDone { tech_id } => {
            format!("Research complete: {}", pretty(tech_id.as_str()))
        }
        MessageKind::RuinExplored { outcome } => match outcome {
            RuinOutcome::StoredFood => "Ruins: you found stored food".into(),
            RuinOutcome::HiddenGold => "Ruins: you found hidden gold".into(),
            RuinOutcome::LoyalFollower { spawned: Some(k) } => {
                format!("Ruins: a loyal {} joins you", pretty(k.as_str()))
            }
            RuinOutcome::LoyalFollower { spawned: None } => {
                "Ruins: a follower found no room to join you".into()
            }
            RuinOutcome::Wisdom { granted } => {
                format!("Ruins: ancient wisdom grants {}", pretty(granted.as_str()))
            }
            RuinOutcome::UnitLost => "Ruins: the explorer was lost".into(),
        },
        MessageKind::RandomEvent { event } => format!("Event: {}", pretty(&format!("{event:?}"))),
        MessageKind::BuildingCaptured {
            building_id,
            new_owner,
        } => format!(
            "{} captured by {}",
            building(building_id),
            player_name(s, *new_owner)
        ),
        MessageKind::BuildingDeactivated { building_id } => {
            format!("{} is no longer active", building(building_id))
        }
        MessageKind::UnitCapWarning => "Unit cap reached".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aok_engine::data::{Age, CivId, ExperimentFlags};
    use aok_engine::state::{MatchMode, PlayerConfig, VictoryCondition};

    fn config() -> MatchConfig {
        MatchConfig {
            match_id: 1,
            seed: 7,
            mode: MatchMode::Hotseat,
            map_id: Some(MapId::new("arabia")),
            map_seed: 0,
            player_configs: [CivId::Franks, CivId::Britons]
                .iter()
                .map(|&civ| PlayerConfig {
                    civ,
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

    /// The menu's seat entries (frontend/menu/menu.gd `_config`) parse, cheats included.
    #[test]
    fn menu_ai_seats_parse() {
        let mut v = serde_json::to_value(config()).unwrap();
        v["player_configs"] = serde_json::json!([
            {"ai_cheats": {"income_bonus": 0, "unit_cap_bonus": 0}, "civ": "BRITONS",
             "difficulty": null, "is_ai": false, "personality": null, "team": 0,
             "start_position": 2.0},
            {"ai_cheats": {"income_bonus": 150, "unit_cap_bonus": 5}, "civ": "FRANKS",
             "difficulty": "Hard", "is_ai": true, "personality": "Turtle", "team": 0,
             "start_position": null},
        ]);
        let cfg = parse_config(&v.to_string()).unwrap();
        let ai = &cfg.player_configs[1];
        assert!(ai.is_ai);
        assert_eq!(ai.difficulty, Some(aok_engine::state::Difficulty::Hard));
        assert_eq!(ai.ai_cheats.income_bonus, 150);
        // The seats' start choices: Godot writes 2 as 2.0.
        assert_eq!(cfg.player_configs[0].start_position, Some(2));
        assert_eq!(ai.start_position, None);
    }

    /// A stand-in for `python -m aokrl.serve` (no torch): checks each decision's sizes against
    /// its header and answers with a legal action.
    #[cfg(not(target_family = "wasm"))]
    const FAKE_SERVE: &str = r#"
import argparse, json, socket, time
p = argparse.ArgumentParser()
p.add_argument("--port", type=int)
port = p.parse_known_args()[0].port
conn, _ = socket.create_server(("127.0.0.1", port)).accept()
f = conn.makefile("rwb")
k = 0
while line := f.readline():
    h = json.loads(line)
    (c, hh, w), (n, _, _) = h["cat"], h["num"]
    size = (c + n) * hh * w + 4 * h["globals"] + h["actions"] * (2 * h["ints"] + 4 * h["floats"])
    assert len(f.read(size)) == size
    assert h["model"] == "fake.pt" and h["ints"] == 6 and h["floats"] == 12, h
    k += 1
    if k == 1:
        for p in (0.25, 0.5):
            f.write((json.dumps({"progress": p}) + "\n").encode())
        f.flush()
        time.sleep(0.3)
    plan = {"reason": "turn start", "seconds": 2.0} if k == 1 else None
    f.write((json.dumps({"action": k % h["actions"], "seconds": 2.0, "plan": plan}) + "\n").encode())
    f.flush()
"#;

    /// An RL seat (seat 0) against an AI (seat 1) on Agincourt, through a stand-in sidecar: the
    /// seat's commands play out over several rounds and the turn always comes back.
    #[cfg(not(target_family = "wasm"))]
    #[test]
    fn rl_seats_play_through_the_sidecar() {
        let dir = std::env::temp_dir().join(format!("aok-rl-serve-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("aokrl")).unwrap();
        std::fs::write(dir.join("aokrl/__init__.py"), "").unwrap();
        std::fs::write(dir.join("aokrl/serve.py"), FAKE_SERVE).unwrap();
        let data = Arc::new(GameData::load_test());
        let text = std::fs::read_to_string("../Maps/agincourt.txt").unwrap();
        let mut cfg = config();
        cfg.map_id = Some(MapId::new("agincourt"));
        cfg.player_configs[1].is_ai = true;
        cfg.player_configs[1].personality = Some(aok_engine::state::AiPersonality::Ave);
        cfg.player_configs[1].difficulty = Some(aok_engine::state::Difficulty::Easy);
        let mut f = Frontend::new_match(data, cfg, "agincourt", &text)
            .unwrap()
            .0;
        let spec = crate::rl::RlSeatSpec {
            player: 0,
            model: "fake.pt".into(),
            max_rounds: 100,
            obs_version: 2,
            score_globals: true,
            mode_globals: true,
            option_globals: false,
            search_k: 0,
            critic: None,
            root_explore: None,
            lookahead_rounds: None,
            lookahead_rounds_fog: None,
            max_replans_per_turn: None,
        };
        f.host_rl("python3", dir.to_str().unwrap(), &[spec])
            .unwrap();
        assert!(f.is_rl_seat(PlayerId(0)) && !f.is_rl_seat(PlayerId(1)));
        let (mut played, mut frames) = (0, 0);
        let mut progress = None;
        let (mut compute, mut plans) = (std::time::Duration::ZERO, Vec::new());
        while f.session.state.round_number <= 3 && f.session.state.outcome.is_none() {
            assert!(f.is_ai_turn(), "an RL or AI seat is always to act");
            let rl = f.session.state.active_player == PlayerId(0);
            let step = f.ai_step().expect("a seat to play");
            assert!(step.failure.is_none(), "{:?}", step.failure);
            assert!(step.command.is_none() || step.progress.is_none());
            progress = progress.max(step.progress.map(|p| (p * 100.0) as u32));
            if rl {
                compute += step.compute;
                plans.extend(step.plan);
            }
            match step.command {
                Some(_) if rl => played += 1,
                Some(_) => {}
                None => std::thread::sleep(std::time::Duration::from_millis(1)),
            }
            frames += 1;
            assert!(frames < 200_000, "the RL seat never finished its turns");
        }
        assert!(played > 10, "only {played} commands played");
        assert_eq!(progress, Some(50));
        assert!(compute.as_secs() >= 2 * 10, "the sidecar's own times count");
        assert_eq!(plans.len(), 1);
        assert_eq!(plans[0]["reason"], "turn start");
        f.rl = None; // stops the sidecar
        std::fs::remove_dir_all(dir).ok();
    }

    /// A save loaded with its seats swapped: the person takes the AI's seat and the AI theirs.
    /// The rules keep the match's own seats, so the swapped match saves and loads again.
    #[test]
    fn loaded_seats_can_change_hands() {
        let data = Arc::new(GameData::load_test());
        let text = std::fs::read_to_string("../Maps/arabia.txt").unwrap();
        let mut cfg = config();
        cfg.player_configs[1].is_ai = true;
        cfg.player_configs[1].personality = Some(AiPersonality::Turtle);
        cfg.player_configs[1].difficulty = Some(Difficulty::Hard);
        let f = Frontend::new_match(data.clone(), cfg, "arabia", &text)
            .unwrap()
            .0;
        let bytes = f.save();
        let seats = Frontend::save_seats(&bytes).unwrap();
        assert_eq!(seats.iter().map(|p| p.is_ai).collect::<Vec<_>>(), [false, true]);
        assert_eq!(seats[1].personality, Some(AiPersonality::Turtle));

        let mut f = Frontend::load(data.clone(), &bytes).unwrap();
        f.set_seat_ai(PlayerId(1), None).unwrap();
        f.set_seat_ai(PlayerId(0), Some((AiPersonality::DsAve, Difficulty::Easy)))
            .unwrap();
        assert!(f.set_seat_ai(PlayerId(5), None).is_err());
        assert!(f.is_ai_seat(PlayerId(0)) && !f.is_ai_seat(PlayerId(1)));
        // The view says who plays each seat now; the rules, who did when the match began.
        let view = f.view(PlayerId(1));
        assert_eq!(view["players"][0]["is_ai"], true);
        assert_eq!(view["players"][1]["is_ai"], false);
        assert!(f.session.state.player(PlayerId(1)).is_ai);
        for _ in 0..3 {
            let mut steps = 0;
            while f.is_ai_turn() {
                assert_eq!(f.session.state.active_player, PlayerId(0));
                f.ai_step().expect("an AI turn");
                steps += 1;
                assert!(steps < 5_000, "the AI never ended its turn");
            }
            assert_eq!(f.session.state.active_player, PlayerId(1));
            f.submit(Command::EndTurn).unwrap();
        }
        assert!(Frontend::load(data, &f.save()).is_ok());
    }

    /// A human (seat 0) against an AI (seat 1): each human `EndTurn` hands the turn to the AI,
    /// whose steps play out its turn and hand it back, with nothing refused.
    #[test]
    fn ai_seats_play_their_turns() {
        let data = Arc::new(GameData::load_test());
        let text = std::fs::read_to_string("../Maps/arabia.txt").unwrap();
        let mut cfg = config();
        cfg.player_configs[1].is_ai = true;
        cfg.player_configs[1].personality = Some(aok_engine::state::AiPersonality::Attila);
        cfg.player_configs[1].difficulty = Some(aok_engine::state::Difficulty::Hard);
        let mut f = Frontend::new_match(data, cfg, "arabia", &text).unwrap().0;
        assert_eq!(f.ai.keys().copied().collect::<Vec<_>>(), [PlayerId(1)]);
        for _ in 0..6 {
            assert!(!f.is_ai_turn());
            f.submit(Command::EndTurn).unwrap();
            let mut steps = 0;
            while f.is_ai_turn() {
                let step = f.ai_step().expect("an AI turn");
                assert!(
                    step.refused.is_none(),
                    "{:?}: {:?}",
                    step.command,
                    step.refused
                );
                steps += 1;
                assert!(steps < 500, "the AI never ended its turn");
            }
            assert_eq!(f.session.state.active_player, PlayerId(0));
        }
        // A loaded save gets its AI back.
        let loaded = Frontend::load(f.data.clone(), &f.save()).unwrap();
        assert!(loaded.ai.contains_key(&PlayerId(1)));
    }

    /// Every lesson starts from its map; its view lists the shown objectives; scripted seats
    /// play their turns; a save of a lesson loads back into the same mission.
    #[test]
    fn lessons_start_and_play() {
        let data = Arc::new(GameData::load_test());
        let lessons = lessons();
        assert_eq!(lessons.as_array().unwrap().len(), 6);
        // Answers the mission script's lines (no to its questions, as yes repeats a lesson).
        let talk = |f: &mut Frontend| {
            let mut lines = 0;
            while aok_engine::mutation::script::waiting(&f.session.state) {
                let ask = f.session.state.mission.script.dialog.as_ref().unwrap().ask.is_some();
                f.submit(Command::ScriptReply { yes: !ask }).unwrap();
                lines += 1;
                assert!(lines < 500, "a dialogue that never ends");
            }
        };
        for l in lessons.as_array().unwrap() {
            let id = l["id"].as_str().unwrap();
            let map = l["map"].as_str().unwrap();
            let text = std::fs::read_to_string(format!("../Maps/{map}.txt")).unwrap();
            let mut f = Frontend::new_mission(data.clone(), id, 1, &text).unwrap().0;
            let v = f.view(PlayerId(0));
            assert_eq!(v["mission"]["id"], id);
            assert!(!v["mission"]["objectives"].as_array().unwrap().is_empty());
            assert!(v["mission"]["script"]["dialog"]["text"].is_string(), "{id}: no opening line");
            talk(&mut f);
            f.submit(Command::EndTurn).unwrap();
            let mut steps = 0;
            loop {
                talk(&mut f);
                if !f.is_ai_turn() {
                    break;
                }
                f.ai_step().expect("an AI turn");
                steps += 1;
                assert!(steps < 500, "{id}: a seat never ended its turn");
            }
            assert_eq!(f.session.state.active_player, PlayerId(0), "{id}");
            let loaded = Frontend::load(f.data.clone(), &f.save()).unwrap();
            assert_eq!(
                loaded.view(PlayerId(0))["mission"],
                f.view(PlayerId(0))["mission"]
            );
        }
    }

    /// The advisor's tips (frontend/tutorial/tips.json): each has an id and a short line, and its
    /// triggers are ones the director knows.
    #[test]
    fn lesson_scripts_are_valid() {
        const TRIGGERS: &[&str] = &[
            "start",
            "event",
            "round",
            "objective",
            "spawned",
            "in_sight",
            "on_tiles",
            "own_damaged",
            "cap",
            "pending",
            "age",
            "techs",
            "offered",
            "selected_error",
            "build_option",
            "unfinished_alone",
            "all_done",
            "lost",
            "own_building",
            "age_up_ready",
            "hero_lost",
            "victory",
            "ribbon",
            "all",
            "any",
            "not",
        ];
        fn check_trigger(t: &Value, objectives: usize, spawns: usize, at: &str) {
            let t = t
                .as_object()
                .unwrap_or_else(|| panic!("{at}: a trigger is an object"));
            for (k, v) in t {
                assert!(TRIGGERS.contains(&k.as_str()), "{at}: unknown trigger {k}");
                match k.as_str() {
                    "all" | "any" => {
                        for x in v.as_array().unwrap() {
                            check_trigger(x, objectives, spawns, at);
                        }
                    }
                    "not" => check_trigger(v, objectives, spawns, at),
                    "objective" => assert!((v.as_u64().unwrap() as usize) < objectives, "{at}"),
                    "spawned" => assert!((v.as_u64().unwrap() as usize) < spawns, "{at}"),
                    _ => {}
                }
            }
        }
        fn check_step(s: &Value, size: (u64, u64), objectives: usize, spawns: usize, file: &str) {
            let id = s["id"]
                .as_str()
                .unwrap_or_else(|| panic!("{file}: a step without an id"));
            let at = format!("{file} {id}");
            let line = s["line"]
                .as_str()
                .unwrap_or_else(|| panic!("{at}: no line"));
            assert!(line.split_whitespace().count() <= 25, "{at}: line too long");
            if let Some(more) = s.get("more") {
                assert!(
                    more.as_array().unwrap().len() <= 3,
                    "{at}: more than 3 lines"
                );
            }
            for k in ["when", "until"] {
                if let Some(t) = s.get(k) {
                    check_trigger(t, objectives, spawns, &at);
                }
            }
            for m in s
                .get("marks")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                for t in m
                    .get("tiles")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                {
                    let (x, y) = (t[0].as_u64().unwrap(), t[1].as_u64().unwrap());
                    assert!(x < size.0 && y < size.1, "{at}: tile {x},{y} off the map");
                }
            }
        }
        let tips: Value = serde_json::from_str(
            &std::fs::read_to_string("../frontend/tutorial/tips.json").unwrap(),
        )
        .unwrap();
        for t in tips["tips"].as_array().unwrap() {
            check_step(t, (u64::MAX, u64::MAX), 0, 0, "tips.json");
        }
    }

    /// A Claude seat is served from the frontend: the link answers on its port and the seat's
    /// turn is Claude's.
    #[test]
    fn claude_seats_are_served() {
        let data = Arc::new(GameData::load_test());
        let text = std::fs::read_to_string("../Maps/arabia.txt").unwrap();
        let mut f = Frontend::new_match(data, config(), "arabia", &text)
            .unwrap()
            .0;
        assert!(f.host_claude(0, &[PlayerId(5)]).is_err());
        let port = f.host_claude(0, &[PlayerId(1)]).unwrap();
        assert!(!f.is_claude_turn());
        f.submit(Command::EndTurn).unwrap();
        assert!(f.is_claude_turn());
        let mut stream = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        use std::io::{BufRead, Write};
        writeln!(stream, r#"{{"hello": {}}}"#, aok_claude::PROTOCOL).unwrap();
        writeln!(
            stream,
            r#"{{"id": 1, "tool": "end_turn", "args": {{"say": "hi"}}}}"#
        )
        .unwrap();
        let mut said = Vec::new();
        for _ in 0..200 {
            if let Some(p) = f.claude_poll() {
                said.extend(p.said);
            }
            if !f.is_claude_turn() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(!f.is_claude_turn(), "Claude's end_turn never arrived");
        assert_eq!(said, [(PlayerId(1), "hi".to_owned())]);
        let mut lines = std::io::BufReader::new(stream).lines();
        assert!(lines.next().unwrap().unwrap().contains("\"seat\":2"));
        assert!(lines.next().unwrap().unwrap().contains("Turn ended"));
    }

    /// Every seat's score and its per-day history reach every viewer, opponents' included.
    #[test]
    fn view_carries_every_score_history() {
        let mut f = match_on("arabia");
        for _ in 0..4 {
            f.submit(Command::EndTurn).unwrap();
        }
        let v = f.view(PlayerId(0));
        for p in v["players"].as_array().unwrap() {
            let h = p["score_history"].as_array().unwrap();
            let rounds: Vec<u64> = h.iter().map(|r| r["round"].as_u64().unwrap()).collect();
            assert_eq!(rounds, [1, 2]);
            assert_eq!(h[1]["score"], p["score"]);
            assert!(p["score"]["total"].as_u64().is_some());
        }
    }

    /// Online over real sockets: the host plays seat 0 (with moves it could take back), a client
    /// on another thread joins at 127.0.0.1 and plays seat 1; both copies stay in step.
    #[test]
    fn online_host_and_client_play_in_step() {
        use aok_engine::net::state_hash;
        use aok_engine::query::legal_commands;
        const LAST: u32 = 4;
        let data = Arc::new(GameData::load_test());
        let text = std::fs::read_to_string("../Maps/arabia.txt").unwrap();
        let mut host = Frontend::new_match(data.clone(), config(), "arabia", &text)
            .unwrap()
            .0;
        host.host_online(&[PlayerId(1)], &["Host".into()]).unwrap();
        // Some legal commands of the active player, then EndTurn.
        fn turn(f: &Frontend, k: usize) -> Vec<Command> {
            let mut cmds: Vec<Command> = legal_commands(&f.session.state, &f.data)
                .into_iter()
                .filter(|c| *c != Command::EndTurn)
                .skip(k)
                .take(1)
                .collect();
            cmds.push(Command::EndTurn);
            cmds
        }
        let client = std::thread::spawn(move || {
            let data = Arc::new(GameData::load_test());
            let mut f = Frontend::join_online(data, "127.0.0.1", "Guest").unwrap();
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
            let mut names = None;
            let mut undone = 0;
            while f.session.state.round_number <= LAST {
                assert!(std::time::Instant::now() < deadline, "timed out");
                if let Some(n) = f.net_poll().and_then(|p| p.names) {
                    names = Some(n);
                }
                if f.is_remote_turn() {
                    std::thread::sleep(std::time::Duration::from_millis(1));
                    continue;
                }
                for c in turn(&f, 3) {
                    if !matches!(c, Command::MoveUnit { .. }) {
                        f.submit(c).unwrap();
                        continue;
                    }
                    // A guest takes a move back as at home; the one left pending is kept
                    // by EndTurn.
                    let before = state_hash(&f.session.state);
                    f.submit_move(c.clone()).unwrap();
                    if f.session.undoable_move().is_some() {
                        assert!(f.undo_move());
                        assert_eq!(state_hash(&f.session.state), before);
                        undone += 1;
                        f.submit_move(c).unwrap();
                    }
                }
            }
            assert!(undone > 0);
            (state_hash(&f.session.state), names)
        });
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
        let mut names = None;
        while !client.is_finished() {
            assert!(std::time::Instant::now() < deadline, "timed out");
            if let Some(n) = host.net_poll().and_then(|p| p.names) {
                names = Some(n);
            }
            if host.is_remote_turn() || host.session.state.round_number > LAST {
                std::thread::sleep(std::time::Duration::from_millis(1));
                continue;
            }
            // A remote seat's turn is refused at the host.
            for c in turn(&host, 1) {
                if matches!(c, Command::MoveUnit { .. }) {
                    host.submit_move(c).unwrap();
                } else {
                    host.submit(c).unwrap();
                }
            }
            assert!(host.submit(Command::EndTurn).is_err());
        }
        let (hash, client_names) = client.join().unwrap();
        assert_eq!(hash, state_hash(&host.session.state));
        // Both sides know the host's name for seat 0 and the guest's for seat 1.
        let want = vec!["Host".to_string(), "Guest".to_string()];
        assert_eq!(names.as_ref().map(|n| &n[..2]), Some(&want[..]));
        assert_eq!(client_names.as_ref().map(|n| &n[..2]), Some(&want[..]));
        assert!(host.session.log.entries.len() > 2 * LAST as usize);
    }

    fn match_on(map: &str) -> Frontend {
        let data = Arc::new(GameData::load_test());
        let text = std::fs::read_to_string(format!("../Maps/{map}.txt")).unwrap();
        Frontend::new_match(data, config(), map, &text).unwrap().0
    }

    /// A Tower and Town Center of seat 0 next to its first unit, every tile visible.
    fn with_tower_and_tc(f: &mut Frontend) -> (BuildingId, BuildingId) {
        use aok_engine::state::BuildingInstance;
        let s = &mut f.session.state;
        s.config.building_attacks = true;
        s.config.tc_walls = true;
        s.players[0].age = Age::Feudal;
        for v in s.visibility.values_mut() {
            v.tiles.fill(VisibilityState::Visible);
        }
        let near = s
            .units
            .values()
            .find(|u| u.owner == PlayerId(0))
            .unwrap()
            .pos
            .unwrap();
        let mut ids = Vec::new();
        for kind in [BuildingKind::Tower, BuildingKind::TownCenter] {
            let pos = (0..s.map.height)
                .flat_map(|y| (0..s.map.width).map(move |x| TilePos::new(x, y)))
                .filter(|p| s.map.buildings.get(p).is_none() && s.map.units.get(p).is_none())
                .min_by_key(|p| s.map.manhattan(*p, near))
                .unwrap();
            let id = s.alloc_building_id();
            s.set_building_tile(pos, Some(id));
            s.insert_building(BuildingInstance {
                id,
                kind,
                owner: PlayerId(0),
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
            });
            ids.push(id);
        }
        (ids[0], ids[1])
    }

    #[test]
    fn buildings_offer_fire_and_walls() {
        let mut f = match_on("arabia");
        let (tower, tc) = with_tower_and_tc(&mut f);
        // An enemy unit right beside the Tower.
        let tpos = f.session.state.buildings[&tower].pos;
        let enemy = f
            .session
            .state
            .units
            .values()
            .find(|u| u.owner == PlayerId(1))
            .unwrap()
            .id;
        let spot = f
            .session
            .state
            .map
            .cardinal_neighbours(tpos)
            .into_iter()
            .find(|p| f.session.state.map.units.get(p).is_none())
            .unwrap();
        let s = &mut f.session.state;
        let old = s.units[&enemy].pos.unwrap();
        s.set_unit_tile(old, None);
        s.set_unit_tile(spot, Some(enemy));
        s.unit_mut(enemy).unwrap().pos = Some(spot);

        let acts = f.building_actions(tower, f.session.state.active_player);
        assert_eq!(acts["info"]["attack"], 100);
        let fires = acts["fires"].as_array().unwrap();
        assert_eq!(fires.len(), 1);
        let cmd = parse_command(&fires[0]["command"].to_string()).unwrap();
        f.submit(cmd).unwrap();
        assert!(
            f.building_actions(tower, f.session.state.active_player)["fires"]
                .as_array()
                .unwrap()
                .is_empty()
        );

        let walls = &f.building_actions(tc, f.session.state.active_player)["others"][0];
        assert!(walls["error"].is_null(), "{walls}");
        assert_eq!(walls["label"], "Build Walls");
        let cmd = parse_command(&walls["command"].to_string()).unwrap();
        f.submit(cmd).unwrap();
        assert_eq!(
            f.building_actions(tc, f.session.state.active_player)["info"]["walls"],
            1
        );
        assert_eq!(
            f.view(PlayerId(0))["buildings"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|b| b["walls"] == 1)
                .count(),
            1
        );
    }

    #[test]
    fn wrap_shows_in_the_terrain() {
        let data = Arc::new(GameData::load_test());
        let text = std::fs::read_to_string("../Maps/arabia.txt").unwrap();
        let mut cfg = config();
        cfg.wrap_map = true;
        let f = Frontend::new_match(data, cfg, "arabia", &text).unwrap().0;
        assert_eq!(f.terrain()["wrap_x"], true);
    }

    #[test]
    fn pretty_names() {
        assert_eq!(pretty("MEN_AT_ARMS"), "Men at Arms");
        assert_eq!(pretty("TOWN_CENTER"), "Town Center");
        assert_eq!(pretty("GoodOmen"), "Good Omen");
        assert_eq!(pretty("FRANKS"), "Franks");
    }

    #[test]
    fn godot_json_numbers_parse() {
        let cmd =
            parse_command(r#"{"MoveUnit":{"unit_id":3.0,"path":[{"x":1.0,"y":2.0}]}}"#).unwrap();
        assert_eq!(
            cmd,
            Command::MoveUnit {
                unit_id: UnitId(3),
                path: vec![TilePos::new(1, 2)]
            }
        );
        assert_eq!(parse_command(r#""EndTurn""#).unwrap(), Command::EndTurn);
    }

    #[test]
    fn config_round_trips_through_json() {
        let text = serde_json::to_string(&config()).unwrap();
        assert_eq!(parse_config(&text).unwrap(), config());
    }

    /// A villager's build list marks what could be placed where it stands: a Town Center on the
    /// open start tile stays placeable when unaffordable, the rest (no Town Center yet) does not.
    /// Another player's unit reports its move range.
    #[test]
    fn builds_mark_placeable_and_enemy_units_report_range() {
        let mut f = match_on("arabia");
        let villager = f
            .session
            .state
            .units
            .values()
            .find(|u| u.owner == PlayerId(0) && u.kind.as_str() == "VILLAGER")
            .unwrap()
            .id;
        let tc = |f: &Frontend| {
            let acts = f.unit_actions(villager, f.session.state.active_player);
            let builds = acts["builds"].as_array().unwrap().clone();
            builds
                .into_iter()
                .find(|b| b["kind"] == "TOWN_CENTER")
                .unwrap()
        };
        let b = tc(&f);
        assert_eq!(b["placeable"], true, "{b}");
        assert!(b["error"].is_null(), "{b}");
        let acts = f.unit_actions(villager, f.session.state.active_player);
        for b in acts["builds"].as_array().unwrap() {
            if b["kind"] != "TOWN_CENTER" {
                assert_eq!(b["placeable"], false, "{b}");
            }
        }
        assert!(b["too_close"].is_null(), "{b}");
        // Beside a Town Center it is not placeable, but comes with the tiles that are too close.
        let mut near = match_on("arabia");
        let (_, id) = with_tower_and_tc(&mut near);
        let at = near.session.state.buildings[&id].pos;
        let b = tc(&near);
        assert_eq!(b["placeable"], false, "{b}");
        let zone = b["too_close"].as_array().unwrap();
        let map = &near.session.state.map;
        for y in 0..map.height {
            for x in 0..map.width {
                let close = map.manhattan(at, TilePos::new(x, y)) < TC_SPACING;
                assert_eq!(zone.contains(&json!([x, y])), close, "{x}, {y}");
            }
        }
        f.session.state.players[0].food = 0;
        let b = tc(&f);
        assert_eq!(b["placeable"], true, "{b}");
        assert!(b["error"].as_str().unwrap().contains("not enough"), "{b}");

        let enemy = f
            .session
            .state
            .units
            .values()
            .find(|u| u.owner != PlayerId(0) && u.pos.is_some())
            .unwrap()
            .id;
        // Out of sight, another team's unit tells nothing, not even that it is there.
        let team = f.session.state.team_of(PlayerId(0));
        let pos = f.session.state.units[&enemy].pos.unwrap();
        let tile = f.session.state.map.index(pos);
        f.session.state.visibility.get_mut(&team).unwrap().tiles[tile] = VisibilityState::FogOfWar;
        assert_eq!(f.unit_actions(enemy, PlayerId(0)), Value::Null);
        // In sight, on an explored map: its stats, how far it reaches and what it sees, but no
        // orders.
        let saved = f.session.state.visibility[&team].clone();
        let explore = |f: &mut Frontend, state: VisibilityState| {
            let tiles = &mut f.session.state.visibility.get_mut(&team).unwrap().tiles;
            tiles.iter_mut().for_each(|t| *t = state);
            tiles[tile] = VisibilityState::Visible;
        };
        explore(&mut f, VisibilityState::FogOfWar);
        let acts = f.unit_actions(enemy, PlayerId(0));
        assert!(!acts["range"].as_array().unwrap().is_empty(), "{acts}");
        assert!(acts.get("moves").is_none());
        assert!(acts["info"]["vision"].as_array().unwrap().len() > 1, "{acts}");
        // Its vision leaves out the tiles the viewer has never seen.
        explore(&mut f, VisibilityState::Blackmap);
        let acts = f.unit_actions(enemy, PlayerId(0));
        assert_eq!(acts["info"]["vision"], json!([[pos.x, pos.y]]), "{acts}");
        f.session.state.visibility.insert(team, saved);
        // The active player's own unit, looked at by another player: no orders.
        let own = f
            .session
            .state
            .units
            .values()
            .find(|u| u.owner == PlayerId(0) && u.pos.is_some())
            .unwrap()
            .id;
        let mine = f.unit_actions(own, PlayerId(0));
        assert!(
            mine.get("moves").is_some() && mine["info"]["vision"].is_array(),
            "{mine}"
        );
        // Without fog of war there is no vision outline to show.
        f.session.state.config.fog_of_war = false;
        assert!(f.unit_actions(own, PlayerId(0))["info"]["vision"].is_null());
        f.session.state.config.fog_of_war = true;
        let other = f.session.state.units[&enemy].owner;
        let theirs = f.unit_actions(own, other);
        if theirs != Value::Null {
            assert!(theirs.get("moves").is_none(), "{theirs}");
        }
    }

    /// Every offered action is accepted, and the view only shows what the viewer may see.
    #[test]
    fn offered_commands_are_accepted() {
        let mut f = match_on("arabia");
        let view = f.view(PlayerId(0));
        assert_eq!(view["players"][1]["food"], Value::Null);
        assert!(view["players"][0]["food"].is_u64());
        let own: Vec<u64> = view["units"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|u| u["owner"] == 0)
            .map(|u| u["id"].as_u64().unwrap())
            .collect();
        assert!(!own.is_empty());
        let vis = view["visibility"].as_str().unwrap();
        for u in view["units"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|u| u["owner"] != 0)
        {
            let w = view_width(&f);
            let i = u["y"].as_u64().unwrap() as usize * w + u["x"].as_u64().unwrap() as usize;
            assert_eq!(&vis[i..=i], "V");
        }
        for id in own {
            let acts = f.unit_actions(UnitId(id as u32), f.session.state.active_player);
            for key in [
                "moves", "attacks", "heals", "converts", "merges", "others", "powers",
            ] {
                for a in acts[key].as_array().unwrap() {
                    if a["error"].is_string() {
                        continue;
                    }
                    let cmd = parse_command(&a["command"].to_string()).unwrap();
                    validate_command(&f.session.state, &f.data, &cmd).unwrap();
                }
            }
            for b in acts["builds"].as_array().unwrap() {
                for o in b["options"].as_array().unwrap() {
                    let cmd = parse_command(&o["command"].to_string()).unwrap();
                    validate_command(&f.session.state, &f.data, &cmd).unwrap();
                }
            }
        }
        // Move the first unit that can, then save, load and compare.
        let mover = f
            .session
            .state
            .units
            .values()
            .find(|u| u.owner == PlayerId(0))
            .unwrap()
            .id;
        let acts = f.unit_actions(mover, f.session.state.active_player);
        let mv = &acts["moves"][0]["command"];
        let cmd = parse_command(&mv.to_string()).unwrap();
        f.submit(cmd).unwrap();
        f.submit(Command::EndTurn).unwrap();
        let loaded = Frontend::load(f.data.clone(), &f.save()).unwrap();
        assert_eq!(loaded.session.state, f.session.state);
        assert_eq!(f.view(PlayerId(1))["active_player"], 1);
    }

    #[test]
    fn a_pending_move_onto_an_unseen_tile_gives_it_away_nowhere() {
        let mut f = match_on("arabia");
        let mover = f
            .session
            .state
            .units
            .values()
            .find(|u| u.owner == PlayerId(0))
            .unwrap()
            .id;
        let acts = f.unit_actions(mover, f.session.state.active_player);
        let mv = parse_command(&acts["moves"][0]["command"].to_string()).unwrap();
        f.submit_move(mv).unwrap();
        assert_eq!(f.session.undoable_move(), Some(mover));
        // As if the new tile were one the team has never seen.
        let s = &mut f.session.state;
        let pos = s.units[&mover].pos.unwrap();
        let i = s.map.index(pos);
        let team = s.team_of(PlayerId(0));
        s.visibility.get_mut(&team).unwrap().tiles[i] = VisibilityState::Blackmap;

        let view = f.view(PlayerId(0));
        assert_eq!(&view["visibility"].as_str().unwrap()[i..=i], "B");
        let u = view["units"]
            .as_array()
            .unwrap()
            .iter()
            .find(|u| u["id"] == mover.0)
            .unwrap();
        assert_eq!(u["unseen_tile"], true);
        let acts = f.unit_actions(mover, f.session.state.active_player);
        assert_eq!(acts["unseen_tile"], true);
        assert_eq!(acts["info"]["def"], Value::Null);
        assert_eq!(acts["can_undo"], true);
        assert!(acts["confirm"].is_object());
        for key in [
            "attacks", "builds", "others", "powers", "heals", "converts", "merges",
        ] {
            assert!(acts[key].as_array().unwrap().is_empty(), "{key}");
        }

        // In Fog the terrain is known: the stats show, the move can still be kept or undone.
        let s = &mut f.session.state;
        s.visibility.get_mut(&team).unwrap().tiles[i] = VisibilityState::FogOfWar;
        let acts = f.unit_actions(mover, f.session.state.active_player);
        assert_eq!(acts["unseen_tile"], true);
        assert!(acts["info"]["def"].is_number());
        assert_eq!(acts["can_undo"], true);
        assert!(
            acts["others"]
                .as_array()
                .unwrap()
                .iter()
                .all(|o| o["label"] != "Take Relic")
        );

        // Kept: the tile is seen, the move is final, and the unit can still act.
        f.keep_move().unwrap();
        assert_eq!(f.session.undoable_move(), None);
        let view = f.view(PlayerId(0));
        assert_eq!(&view["visibility"].as_str().unwrap()[i..=i], "V");
        let acts = f.unit_actions(mover, f.session.state.active_player);
        assert_eq!(acts["unseen_tile"], false);
        assert!(acts["info"]["def"].is_number());
        assert!(acts["confirm"].is_object());
    }

    /// A save from before `MapState::taken_unseen` (arabia, after one End Turn) still loads.
    #[test]
    fn saves_from_before_fog_memory_load() {
        let data = Arc::new(GameData::load_test());
        let bytes = std::fs::read("testdata/save_before_taken_unseen.sav").unwrap();
        let f = Frontend::load(data, &bytes).unwrap();
        assert!(f.session.state.map.taken_unseen.is_empty());
        assert_eq!(f.session.state.active_player, PlayerId(1));
        assert!(!f.session.state.map.pickups.is_empty() || !f.session.state.map.ruins.is_empty());
    }

    fn view_width(f: &Frontend) -> usize {
        usize::from(f.session.state.map.width)
    }

    #[test]
    fn buildings_offer_training_and_research() {
        let f = match_on("arabia");
        let s = &f.session.state;
        let tc = s
            .buildings
            .values()
            .find(|b| b.owner == PlayerId(0) && b.kind == BuildingKind::TownCenter);
        if let Some(tc) = tc {
            let acts = f.building_actions(tc.id, f.session.state.active_player);
            assert!(!acts["train"].as_array().unwrap().is_empty());
        }
        let p = f.player_actions();
        assert!(p["end_turn"]["error"].is_null());
        assert_eq!(p["trade_receive"], 100);
    }
}
