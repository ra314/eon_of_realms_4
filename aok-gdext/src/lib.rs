//! GDExtension bridge (ARCHITECTURE.md §13): one Godot class, `GameEngine`, over a `Frontend`.
//! Binding glue only: commands come in as JSON, views go out as JSON, game events become signals.

// godot-rust's `GodotClass` derive writes `base: base` in the code it generates.
#![allow(clippy::redundant_field_names)]

pub mod frontend;
#[cfg(not(target_family = "wasm"))]
pub mod online;
pub mod replay;
pub mod rl;

use aok_engine::data::map::MapFile;
use aok_engine::data::map_gen::{MapGenParams, MapStyle, generate_json, map_id};
use aok_engine::data::{ExperimentFlags, GameData};
use aok_engine::events::GameEvent;
use aok_engine::state::{BuildingId, PlayerId, TeamId, UnitId};
use frontend::{Frontend, events_json, parse_command, parse_config};
use godot::prelude::*;
use serde_json::{Value, json};
use std::sync::{Arc, LazyLock};

struct AokExtension;

#[gdextension]
unsafe impl ExtensionLibrary for AokExtension {}

static DATA: LazyLock<Arc<GameData>> = LazyLock::new(|| {
    Arc::new(GameData::load(ExperimentFlags::EMPTY).unwrap_or_else(|e| panic!("{e}")))
});

/// A match, for GDScript. Methods returning `String` return JSON (`JSON.parse_string`).
#[derive(GodotClass)]
#[class(base = RefCounted, init)]
pub struct GameEngine {
    base: Base<RefCounted>,
    inner: Option<Frontend>,
    /// The replay being watched, apart from any live match (`replay_open`).
    replay: Option<replay::Replay>,
}

#[godot_api]
impl GameEngine {
    #[signal]
    fn unit_died(unit_id: i64);
    #[signal]
    fn building_destroyed(building_id: i64);
    /// The `AudioEvent` as JSON.
    #[signal]
    fn audio_event(event: GString);
    #[signal]
    fn message_log_entry(player_id: i64);
    /// `team` is the team's first player id for a solo team, else 100 + the team number.
    #[signal]
    fn visibility_updated(team: i64);
    #[signal]
    fn turn_started(player_id: i64);
    /// -1 when there is no winner.
    #[signal]
    fn match_over(winner_player_id: i64);

    /// Units, buildings, terrain, techs and civs.
    #[func]
    fn catalog(&self) -> GString {
        gstr(frontend::catalog(&DATA))
    }

    /// A procedural map (ARCHITECTURE.md §23.3) as map-file JSON, for a preview and `new_match`.
    /// `style` is a `MapStyle` id from `catalog().map_styles`. Returns
    /// `{"ok": bool, "error": String, "id": String, "text": String}`.
    #[func]
    #[allow(clippy::too_many_arguments)]
    fn generate_map(
        &self,
        seed: i64,
        width: i64,
        height: i64,
        players: i64,
        style: GString,
        roads: bool,
    ) -> GString {
        let side = |v: i64| v.clamp(0, i64::from(u16::MAX)) as u16;
        let style = MapStyle::ALL
            .into_iter()
            .find(|s| frontend::enum_id(s) == style.to_string())
            .unwrap_or(MapStyle::Continental);
        let params = MapGenParams {
            width: side(width),
            height: side(height),
            players: players.clamp(0, 255) as u8,
            style,
            roads,
        };
        let seed = seed as u64;
        // Validated here, so the menu can show why a map is refused.
        let checked = generate_json(seed, params, &DATA)
            .map_err(|e| e.to_string())
            .and_then(|text| {
                MapFile::from_json(map_id(seed), &text, &DATA)
                    .map(|_| text)
                    .map_err(|e| e.to_string())
            });
        gstr(match checked {
            Ok(text) => {
                json!({"ok": true, "error": null, "id": map_id(seed).as_str(), "text": text})
            }
            Err(e) => json!({"ok": false, "error": e, "id": null, "text": null}),
        })
    }

    /// Starts a match from a `MatchConfig` (JSON) on the map `map_id`, whose file text the caller
    /// read (or `generate_map` made). Returns `{"ok": bool, "error": String}`.
    #[func]
    fn new_match(&mut self, config_json: GString, map_id: GString, map_text: GString) -> GString {
        let result = parse_config(&config_json.to_string()).and_then(|config| {
            Frontend::new_match(
                DATA.clone(),
                config,
                &map_id.to_string(),
                &map_text.to_string(),
            )
        });
        match result {
            Ok((f, events)) => {
                self.inner = Some(f);
                self.emit(&events);
                ok_json(Value::Array(Vec::new()))
            }
            Err(e) => err_json(&e),
        }
    }

    /// The tutorial lessons: `[{"id", "title", "summary", "map", "objectives": [{"text",
    /// "bonus"}]}]`.
    #[func]
    fn lessons(&self) -> GString {
        gstr(frontend::lessons())
    }

    /// Starts the shipped mission `mission_id` on its map, whose file text the caller read from
    /// `Maps/<map>.txt` (`lessons()` names the map). Returns `{"ok": bool, "error": String}`.
    #[func]
    fn new_mission(&mut self, mission_id: GString, match_id: i64, map_text: GString) -> GString {
        match Frontend::new_mission(
            DATA.clone(),
            &mission_id.to_string(),
            match_id as u64,
            &map_text.to_string(),
        ) {
            Ok((f, events)) => {
                self.inner = Some(f);
                self.emit(&events);
                ok_json(Value::Array(Vec::new()))
            }
            Err(e) => err_json(&e),
        }
    }

    /// The save file: the whole action log.
    #[func]
    fn save_match(&self) -> PackedByteArray {
        self.inner.as_ref().map_or_else(PackedByteArray::new, |f| {
            PackedByteArray::from(&f.save()[..])
        })
    }

    #[func]
    fn load_match(&mut self, save_bytes: PackedByteArray) -> GString {
        match Frontend::load(DATA.clone(), save_bytes.as_slice()) {
            Ok(f) => {
                self.inner = Some(f);
                ok_json(Value::Array(Vec::new()))
            }
            Err(e) => err_json(&e),
        }
    }

    #[func]
    fn has_match(&self) -> bool {
        self.inner.is_some()
    }

    /// Submits a `Command` (JSON, usually an action's `command` field). Returns
    /// `{"ok": bool, "error": String, "events": [...]}`.
    #[func]
    fn submit_command(&mut self, command_json: GString) -> GString {
        let Some(f) = self.inner.as_mut() else {
            return err_json("no match");
        };
        let cmd = match parse_command(&command_json.to_string()) {
            Ok(c) => c,
            Err(e) => return err_json(&e),
        };
        match f.submit(cmd) {
            Ok(events) => {
                let out = ok_json(events_json(&events));
                self.emit(&events);
                out
            }
            Err(e) => err_json(&e),
        }
    }

    /// Submits a player's `MoveUnit` (JSON), which `undo_move` can take back until their next
    /// command. Returns what `submit_command` does.
    #[func]
    fn submit_move(&mut self, command_json: GString) -> GString {
        let Some(f) = self.inner.as_mut() else {
            return err_json("no match");
        };
        let cmd = match parse_command(&command_json.to_string()) {
            Ok(c) => c,
            Err(e) => return err_json(&e),
        };
        match f.submit_move(cmd) {
            Ok(events) => {
                let out = ok_json(events_json(&events));
                self.emit(&events);
                out
            }
            Err(e) => err_json(&e),
        }
    }

    /// Takes back the move `submit_move` made, if it is still pending. Returns whether it did.
    #[func]
    fn undo_move(&mut self) -> bool {
        self.inner.as_mut().is_some_and(Frontend::undo_move)
    }

    /// Keeps the pending move without ending the unit's turn: the map shows what it uncovered.
    /// Returns what `submit_command` does.
    #[func]
    fn keep_move(&mut self) -> GString {
        let Some(f) = self.inner.as_mut() else {
            return err_json("no match");
        };
        match f.keep_move() {
            Ok(events) => {
                let out = ok_json(events_json(&events));
                self.emit(&events);
                out
            }
            Err(e) => err_json(&e),
        }
    }

    /// The seats of the save `save_bytes`, read without opening it: `{"ok": bool, "error":
    /// String, "players": [PlayerConfig]}` (civ, is_ai, personality, difficulty, team, ...).
    #[func]
    fn save_seats(&self, save_bytes: PackedByteArray) -> GString {
        match Frontend::save_seats(save_bytes.as_slice()) {
            Ok(players) => gstr(json!({"ok": true, "error": null, "players": players})),
            Err(e) => err_json(&e),
        }
    }

    /// Sets who plays `player` from now on: the scripted AI as `personality` ("Ave", "DsTurtle",
    /// ...) at `difficulty` ("Easy", "Medium", "Hard"), or no AI when `personality` is empty.
    /// The rules keep the match's own seats (`Frontend::set_seat_ai`). Call before serving
    /// Claude, RL or online seats. Returns `{"ok": bool, "error": String}`.
    #[func]
    fn set_seat_ai(&mut self, player: i64, personality: GString, difficulty: GString) -> GString {
        let Some(f) = self.inner.as_mut() else {
            return err_json("no match");
        };
        let ai = if personality.is_empty() {
            None
        } else {
            let p = serde_json::from_value(Value::String(personality.to_string()));
            let d = serde_json::from_value(Value::String(difficulty.to_string()));
            match (p, d) {
                (Ok(p), Ok(d)) => Some((p, d)),
                _ => return err_json(&format!("no AI {personality} at {difficulty}")),
            }
        };
        match f.set_seat_ai(PlayerId(player.clamp(0, 255) as u8), ai) {
            Ok(()) => ok_json(Value::Array(Vec::new())),
            Err(e) => err_json(&e),
        }
    }

    /// Whether an AI seat is to act now (ARCHITECTURE.md §14.2).
    #[func]
    fn is_ai_turn(&self) -> bool {
        self.inner.as_ref().is_some_and(Frontend::is_ai_turn)
    }

    /// Plays one command of the AI or RL seat whose turn it is; call once per frame while
    /// `is_ai_turn`. Returns `{"ok": bool, "error": String, "events": [...], "ended": bool,
    /// "failure": String, "command": Command}`: `ok` is false when the engine refused the command
    /// (the AI moves on), `ended` once it ended its turn, `failure` when the RL sidecar failed
    /// (its seats are then played by hand), `command` what it played (null while an RL seat's
    /// policy is still thinking, which returns no events), `progress` how far it has got with
    /// looking ahead, 0 to 1 (null when it is not).
    #[func]
    fn ai_step(&mut self) -> GString {
        let Some(step) = self.inner.as_mut().and_then(Frontend::ai_step) else {
            return err_json("no AI turn");
        };
        let ended =
            step.command == Some(aok_engine::command::Command::EndTurn) && step.refused.is_none();
        self.emit(&step.events);
        gstr(json!({
            "ok": step.refused.is_none(),
            "error": step.refused,
            "events": events_json(&step.events),
            "ended": ended,
            "failure": step.failure,
            "command": step.command,
            "progress": step.progress,
            "compute_seconds": step.compute.as_secs_f64(),
            "plan": step.plan,
        }))
    }

    /// Serves the Claude seats `seats` (player indices) to Claude Code on 127.0.0.1:`port`
    /// (ARCHITECTURE.md §14.13). Returns `{"ok": bool, "error": String, "port": int}`.
    #[func]
    fn claude_host(&mut self, port: i64, seats: PackedInt64Array) -> GString {
        let Some(f) = self.inner.as_mut() else {
            return err_json("no match");
        };
        #[cfg(not(target_family = "wasm"))]
        {
            let seats: Vec<PlayerId> = seats
                .as_slice()
                .iter()
                .map(|p| PlayerId((*p).clamp(0, 255) as u8))
                .collect();
            match f.host_claude(port.clamp(0, i64::from(u16::MAX)) as u16, &seats) {
                Ok(port) => gstr(json!({"ok": true, "error": null, "port": port})),
                Err(e) => err_json(&e),
            }
        }
        #[cfg(target_family = "wasm")]
        {
            let _ = (f, port, seats);
            err_json("Claude seats need the desktop build")
        }
    }

    /// Serves Claude Code's pending requests; call once per frame while the match screen runs.
    /// Returns `{"events": [...], "said": [{"player": int, "text": String}], "log": [String],
    /// "connected": [int]}`: what Claude's commands did, its words for the other players, one
    /// line per request served, and the Claude seats Claude Code is connected to.
    #[func]
    fn claude_poll(&mut self) -> GString {
        #[cfg(not(target_family = "wasm"))]
        if let Some(f) = self.inner.as_mut()
            && let Some(polled) = f.claude_poll()
        {
            let connected: Vec<u8> = f
                .claude
                .as_ref()
                .map(|l| {
                    l.seats
                        .keys()
                        .filter(|p| l.connected(**p))
                        .map(|p| p.0)
                        .collect()
                })
                .unwrap_or_default();
            self.emit(&polled.events);
            return gstr(json!({
                "events": events_json(&polled.events),
                "said": polled.said.iter().map(|(p, t)| json!({"player": p.0, "text": t})).collect::<Vec<_>>(),
                "log": polled.log,
                "connected": connected,
            }));
        }
        gstr(json!({"events": [], "said": [], "log": [], "connected": []}))
    }

    /// Starts pure-Rust zero-Python RL seats from `.v5bin` bytes loaded from Godot's `.pck`.
    #[func]
    fn rl_host_embedded(&mut self, model_bytes: PackedByteArray, seats_json: GString) -> GString {
        let Some(f) = self.inner.as_mut() else {
            return err_json("no match");
        };
        #[cfg(not(target_family = "wasm"))]
        {
            let specs: Vec<rl::RlSeatSpec> = match serde_json::from_str(&seats_json.to_string()) {
                Ok(s) => s,
                Err(e) => return err_json(&format!("RL seats: {e}")),
            };
            match f.host_rl_embedded(model_bytes.as_slice(), &specs) {
                Ok(()) => {
                    let (is_gpu, backend) = f
                        .rl
                        .as_ref()
                        .map_or((false, "CPU".to_string()), rl::RlLink::backend_info);
                    gstr(json!({
                        "ok": true,
                        "error": null,
                        "is_gpu": is_gpu,
                        "backend": backend,
                    }))
                }
                Err(e) => err_json(&e),
            }
        }
        #[cfg(target_family = "wasm")]
        {
            let _ = (f, model_bytes, seats_json);
            err_json("use rl_host_web on Web builds")
        }
    }

    /// Starts pull-based external-eval RL seats (driven asynchronously by WebGPU `onnxruntime-web`).
    #[func]
    fn rl_host_web(&mut self, seats_json: GString) -> GString {
        let Some(f) = self.inner.as_mut() else {
            return err_json("no match");
        };
        let specs: Vec<rl::RlSeatSpec> = match serde_json::from_str(&seats_json.to_string()) {
            Ok(s) => s,
            Err(e) => return err_json(&format!("RL seats: {e}")),
        };
        match f.host_rl_web(&specs) {
            Ok(()) => gstr(json!({"ok": true, "error": null})),
            Err(e) => err_json(&e),
        }
    }

    /// Returns a packed binary batch needing WebGPU evaluation, or an empty `PackedByteArray`.
    #[func]
    fn rl_poll_eval_batch(&mut self) -> PackedByteArray {
        let Some(f) = self.inner.as_mut() else {
            return PackedByteArray::new();
        };
        let Some(rl) = f.rl.as_mut() else {
            return PackedByteArray::new();
        };
        match rl.poll_external_batch_bytes() {
            Some(bytes) => PackedByteArray::from(&bytes[..]),
            None => PackedByteArray::new(),
        }
    }

    /// Feeds WebGPU `(logits, values)` for `batch_id` back into the active RL search session.
    #[func]
    fn rl_submit_eval_result(
        &mut self,
        batch_id: i64,
        logits: PackedFloat32Array,
        values: PackedFloat32Array,
    ) -> GString {
        let Some(f) = self.inner.as_mut() else {
            return err_json("no match");
        };
        let Some(rl) = f.rl.as_mut() else {
            return err_json("no RL link");
        };
        match rl.submit_external_eval(batch_id as u64, logits.as_slice(), values.as_slice()) {
            Ok(()) => gstr(json!({"ok": true, "error": null})),
            Err(e) => err_json(&e),
        }
    }

    /// Starts the legacy Python RL sidecar (`python -m aokrl.serve`) for `.pt` dev checkpoints.
    #[func]
    fn rl_host(&mut self, python: GString, package_dir: GString, seats_json: GString) -> GString {
        let Some(f) = self.inner.as_mut() else {
            return err_json("no match");
        };
        #[cfg(not(target_family = "wasm"))]
        {
            let specs: Vec<rl::RlSeatSpec> = match serde_json::from_str(&seats_json.to_string()) {
                Ok(s) => s,
                Err(e) => return err_json(&format!("RL seats: {e}")),
            };
            match f.host_rl(&python.to_string(), &package_dir.to_string(), &specs) {
                Ok(()) => gstr(json!({"ok": true, "error": null})),
                Err(e) => err_json(&e),
            }
        }
        #[cfg(target_family = "wasm")]
        {
            let _ = (f, python, package_dir, seats_json);
            err_json("RL Python sidecar needs the desktop build")
        }
    }

    /// Stops the RL host (leaving the match screen).
    #[func]
    fn rl_stop(&mut self) {
        if let Some(f) = self.inner.as_mut() {
            f.rl = None;
        }
    }

    /// Whether a Claude seat is to act now.
    #[func]
    fn is_claude_turn(&self) -> bool {
        self.inner.as_ref().is_some_and(Frontend::is_claude_turn)
    }

    /// Stops serving Claude seats (leaving the match screen).
    #[func]
    fn claude_stop(&mut self) {
        #[cfg(not(target_family = "wasm"))]
        if let Some(f) = self.inner.as_mut() {
            f.claude = None;
        }
    }

    /// The fixed port online matches are hosted on (`online::PORT`); 0 in the web build.
    #[func]
    fn net_port(&self) -> i64 {
        #[cfg(not(target_family = "wasm"))]
        return i64::from(online::PORT);
        #[cfg(target_family = "wasm")]
        0
    }

    /// Hosts the match online (ARCHITECTURE.md §12): players on other machines join the human
    /// seats `seats` (player indices) at this machine's address and `net_port()`. `names`: the
    /// players' nicknames by player index ("" for none); a joining player names its own seat.
    /// Returns `{"ok": bool, "error": String}`.
    #[func]
    fn net_host(&mut self, seats: PackedInt64Array, names: PackedStringArray) -> GString {
        let Some(f) = self.inner.as_mut() else {
            return err_json("no match");
        };
        #[cfg(not(target_family = "wasm"))]
        {
            let seats: Vec<PlayerId> = seats
                .as_slice()
                .iter()
                .map(|p| PlayerId((*p).clamp(0, 255) as u8))
                .collect();
            let names: Vec<String> = names.as_slice().iter().map(|n| n.to_string()).collect();
            match f.host_online(&seats, &names) {
                Ok(()) => ok_json(Value::Array(Vec::new())),
                Err(e) => err_json(&e),
            }
        }
        #[cfg(target_family = "wasm")]
        {
            let _ = (f, seats, names);
            err_json("online play needs the desktop build")
        }
    }

    /// Joins the match hosted at `address` (at `net_port()`) under the nickname `name` ("" for
    /// none); on success it is the live match, this machine playing the seat `player`. Returns
    /// `{"ok": bool, "error": String, "player": int}`.
    #[func]
    fn net_join(&mut self, address: GString, name: GString) -> GString {
        #[cfg(not(target_family = "wasm"))]
        {
            match Frontend::join_online(DATA.clone(), &address.to_string(), &name.to_string()) {
                Ok(f) => {
                    let player = self.net_player_of(&f);
                    self.inner = Some(f);
                    gstr(json!({"ok": true, "error": null, "player": player}))
                }
                Err(e) => err_json(&e),
            }
        }
        #[cfg(target_family = "wasm")]
        {
            let _ = (address, name);
            err_json("online play needs the desktop build")
        }
    }

    /// Online: serves the other machines; call once per frame while the match screen runs.
    /// Returns `{"events": [...], "log": [String], "connected": [int], "resynced": bool,
    /// "lost": bool, "names": [String] or null}`: what remote commands (or, on a client, the
    /// host's broadcasts) did, lines for the screen, the remote seats with a player connected
    /// (host), whether the state was replaced by the host's, whether the connection to the host
    /// is gone (client), and the players' nicknames when a player joined.
    #[func]
    fn net_poll(&mut self) -> GString {
        #[cfg(not(target_family = "wasm"))]
        if let Some(f) = self.inner.as_mut()
            && let Some(p) = f.net_poll()
        {
            let connected: Vec<u8> = match &f.net {
                Some(online::Net::Host(h)) => h.connected().iter().map(|p| p.0).collect(),
                _ => Vec::new(),
            };
            self.emit(&p.events);
            return gstr(json!({
                "events": events_json(&p.events),
                "log": p.log,
                "connected": connected,
                "resynced": p.resynced,
                "lost": p.lost,
                "names": p.names,
            }));
        }
        gstr(
            json!({"events": [], "log": [], "connected": [], "resynced": false, "lost": false,
            "names": null}),
        )
    }

    /// Stops hosting or leaves the hosted match (leaving the match screen).
    #[func]
    fn net_stop(&mut self) {
        #[cfg(not(target_family = "wasm"))]
        if let Some(f) = self.inner.as_mut() {
            f.net = None;
        }
    }

    /// Online: whether the player to act now plays on another machine.
    #[func]
    fn is_remote_turn(&self) -> bool {
        self.inner.as_ref().is_some_and(Frontend::is_remote_turn)
    }

    /// The day (round) being played; 0 without a match.
    #[func]
    fn round_number(&self) -> i64 {
        self.inner
            .as_ref()
            .map_or(0, |f| i64::from(f.session.state.round_number))
    }

    #[func]
    fn active_player(&self) -> i64 {
        self.inner
            .as_ref()
            .map_or(-1, |f| i64::from(f.session.state.active_player.0))
    }

    #[func]
    fn get_terrain(&self) -> GString {
        self.json(|f| f.terrain())
    }

    #[func]
    fn get_view(&self, viewer: i64) -> GString {
        self.json(|f| f.view(PlayerId(viewer as u8)))
    }

    #[func]
    fn get_unit_actions(&self, unit_id: i64, viewer: i64) -> GString {
        self.json(|f| f.unit_actions(UnitId(unit_id as u32), PlayerId(viewer.clamp(0, 255) as u8)))
    }

    #[func]
    fn get_building_actions(&self, building_id: i64, viewer: i64) -> GString {
        self.json(|f| {
            f.building_actions(
                BuildingId(building_id as u32),
                PlayerId(viewer.clamp(0, 255) as u8),
            )
        })
    }

    #[func]
    fn get_player_actions(&self) -> GString {
        self.json(|f| f.player_actions())
    }

    /// Opens a save file for watching (REQUIREMENTS.md §16.7), at its start. Returns
    /// `{"ok": bool, "error": String, "length": int, "turns": [{entry, round, player}]}`.
    #[func]
    fn replay_open(&mut self, save_bytes: PackedByteArray) -> GString {
        match replay::Replay::open(DATA.clone(), save_bytes.as_slice()) {
            Ok(r) => {
                let out = json!({
                    "ok": true, "error": null, "length": r.len(), "turns": r.turns(),
                    "saved": r.saved,
                    "stopped": r.stopped.as_ref().map(|(i, why)| json!({"entry": i, "error": why})),
                });
                self.replay = Some(r);
                gstr(out)
            }
            Err(e) => err_json(&e),
        }
    }

    /// Shows the replay after its first `entries` commands.
    #[func]
    fn replay_seek(&mut self, entries: i64) {
        if let Some(r) = self.replay.as_mut() {
            r.seek(entries.max(0) as usize);
        }
    }

    /// The replay's bird's-eye view: `get_view`'s fields with nothing hidden, plus `replay`
    /// (`cursor`, `length`, `last`: the last command in words, `last_player`, `last_events`).
    #[func]
    fn replay_view(&self) -> GString {
        self.replay_json(replay::Replay::view)
    }

    #[func]
    fn replay_terrain(&self) -> GString {
        self.replay_json(|r| r.frontend.terrain())
    }

    /// The replay cut at the shown point, as a save file to play on from.
    #[func]
    fn replay_branch(&self) -> PackedByteArray {
        self.replay.as_ref().map_or_else(PackedByteArray::new, |r| {
            PackedByteArray::from(&r.branch()[..])
        })
    }

    #[func]
    fn replay_close(&mut self) {
        self.replay = None;
    }

    /// The match state, bincode (ARCHITECTURE.md §13.2).
    #[func]
    fn get_state_snapshot(&self) -> PackedByteArray {
        self.inner.as_ref().map_or_else(PackedByteArray::new, |f| {
            PackedByteArray::from(&aok_engine::serial::encode(&f.session.state)[..])
        })
    }
}

impl GameEngine {
    #[cfg(not(target_family = "wasm"))]
    fn net_player_of(&self, f: &Frontend) -> i64 {
        match &f.net {
            Some(online::Net::Client(c)) => i64::from(c.client.player.0),
            _ => -1,
        }
    }

    fn replay_json(&self, f: impl FnOnce(&replay::Replay) -> Value) -> GString {
        gstr(self.replay.as_ref().map_or(Value::Null, f))
    }

    fn json(&self, f: impl FnOnce(&Frontend) -> Value) -> GString {
        gstr(self.inner.as_ref().map_or(Value::Null, f))
    }

    fn emit(&mut self, events: &[GameEvent]) {
        for e in events {
            match e {
                GameEvent::UnitDied { unit_id } => {
                    self.signals().unit_died().emit(i64::from(unit_id.0))
                }
                GameEvent::BuildingDestroyed { building_id } => self
                    .signals()
                    .building_destroyed()
                    .emit(i64::from(building_id.0)),
                GameEvent::Audio(a) => {
                    let text = serde_json::to_string(a).unwrap_or_default();
                    self.signals()
                        .audio_event()
                        .emit(&GString::from(text.as_str()))
                }
                GameEvent::Message(m) => self
                    .signals()
                    .message_log_entry()
                    .emit(i64::from(m.player.0)),
                GameEvent::VisibilityUpdate { team, .. } => {
                    let t = match team {
                        TeamId::Solo(p) => i64::from(p.0),
                        TeamId::Team(n) => 100 + i64::from(*n),
                    };
                    self.signals().visibility_updated().emit(t)
                }
                GameEvent::TurnStarted { player_id } => {
                    self.signals().turn_started().emit(i64::from(player_id.0))
                }
                GameEvent::MatchOver { winner } => self
                    .signals()
                    .match_over()
                    .emit(winner.map_or(-1, |p| i64::from(p.0))),
                _ => {}
            }
        }
    }
}

fn ok_json(events: Value) -> GString {
    gstr(json!({"ok": true, "error": null, "events": events}))
}

fn err_json(e: &str) -> GString {
    gstr(json!({"ok": false, "error": e, "events": []}))
}

fn gstr(v: Value) -> GString {
    GString::from(v.to_string().as_str())
}
