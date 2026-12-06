//! The replay viewer's model (REQUIREMENTS.md §16.7, ARCHITECTURE.md §11): a saved action log
//! and a cursor into it. Seeking re-executes the log from the nearest kept state; nothing is
//! logged or saved, and the log itself never changes.

use crate::frontend::{Frontend, events_json, kind_str, pretty};
use aok_engine::command::Command;
use aok_engine::data::GameData;
use aok_engine::mutation::apply_command;
use aok_engine::replay::{ActionLog, GameSession};
use aok_engine::serial;
use aok_engine::state::{AttackTarget, BuildingId, GameState, PlayerId, UnitId};
use serde_json::{Value, json};
use std::sync::Arc;

/// A state is kept every this many entries, so a step back re-executes at most this many.
const KEEP_EVERY: usize = 64;

pub struct Replay {
    log: ActionLog,
    /// `kept[k]`: the state after the first `k × KEEP_EVERY` entries.
    kept: Vec<GameState>,
    /// How many entries have been applied to the shown state.
    cursor: usize,
    /// The last applied entry in words, the tiles it acted on and the events it caused.
    last: Option<(String, Value, Value)>,
    /// Shows the state: `view_as`, with the frontend's own code.
    pub frontend: Frontend,
    /// A save from before a rule change can hold a command today's rules refuse: the replay
    /// ends before it. `(entry, why)`, with the save's whole length in `saved`.
    pub stopped: Option<(usize, String)>,
    pub saved: usize,
}

impl Replay {
    /// Reads a save file (`Frontend::save`) and plays it through once, keeping states for seeking.
    pub fn open(data: Arc<GameData>, bytes: &[u8]) -> Result<Self, String> {
        let mut log: ActionLog = serial::decode(bytes).map_err(|e| e.to_string())?;
        let saved = log.entries.len();
        let mut stopped = None;
        let mut state = log.seed_state.clone();
        let mut kept = vec![state.clone()];
        for (i, e) in log.entries.iter().enumerate() {
            if let Err(err) = apply_command(&mut state, &data, &e.command) {
                stopped = Some((i, err.to_string()));
                break;
            }
            if (i + 1) % KEEP_EVERY == 0 {
                kept.push(state.clone());
            }
        }
        if let Some((i, _)) = &stopped {
            log.entries.truncate(*i);
            // `kept` must not hold a state past the cut: the last one is at most `i` entries in.
            kept.truncate(i / KEEP_EVERY + 1);
        }
        let start = ActionLog {
            seed_state: log.seed_state.clone(),
            entries: Vec::new(),
        };
        let session = GameSession::from_log(start, &data, None);
        Ok(Self {
            log,
            kept,
            cursor: 0,
            last: None,
            frontend: Frontend::with_ai(data, session),
            stopped,
            saved,
        })
    }

    pub fn is_empty(&self) -> bool {
        self.log.entries.is_empty()
    }

    pub fn len(&self) -> usize {
        self.log.entries.len()
    }

    pub fn cursor(&self) -> usize {
        self.cursor
    }

    /// Shows the state after the first `n` entries (at most all of them).
    pub fn seek(&mut self, n: usize) {
        let n = n.min(self.len());
        if n == self.cursor {
            return;
        }
        let data = self.frontend.data.clone();
        // Walk forward from the shown state, or from the last kept state before the target.
        let from = if n > self.cursor && n - self.cursor <= KEEP_EVERY {
            self.cursor
        } else {
            let k = n.saturating_sub(1) / KEEP_EVERY;
            self.frontend.session.state = self.kept[k].clone();
            k * KEEP_EVERY
        };
        let state = &mut self.frontend.session.state;
        self.last = None;
        for i in from..n {
            let cmd = &self.log.entries[i].command;
            let before = (i + 1 == n).then(|| (describe(state, cmd), tiles(state, cmd)));
            let events = apply_command(state, &data, cmd).unwrap_or_default();
            if let Some((text, tiles)) = before {
                self.last = Some((text, tiles, events_json(&events)));
            }
        }
        self.cursor = n;
    }

    /// The bird's-eye view of the shown state, as the active player's turn sees the board.
    pub fn view(&self) -> Value {
        let s = &self.frontend.session.state;
        let mut v = self.frontend.view_as(s.active_player, true);
        v["replay"] = json!({
            "cursor": self.cursor,
            "length": self.len(),
            "last": self.last.as_ref().map(|(t, _, _)| t.clone()),
            "last_player": self.cursor.checked_sub(1).map(|i| self.log.entries[i].player.0),
            "last_tiles": self.last.as_ref().map_or(json!([]), |(_, t, _)| t.clone()),
            "last_events": self.last.as_ref().map_or(Value::Null, |(_, _, e)| e.clone()),
        });
        v
    }

    /// Where each turn begins: `{entry, round, player}`, in order. A turn's first entry follows
    /// the previous turn's End Turn; the last turn may begin at the log's end (no entry yet).
    pub fn turns(&self) -> Value {
        let mut out = Vec::new();
        let mut start = true;
        for (i, e) in self.log.entries.iter().enumerate() {
            if start {
                out.push(json!({"entry": i, "round": e.round, "player": e.player.0}));
                start = false;
            }
            if e.command == Command::EndTurn {
                start = true;
            }
        }
        if start {
            // The turn after the last End Turn: who comes next is the replayed state's to know.
            let mut s = self.kept[self.kept.len() - 1].clone();
            let tail = (self.kept.len() - 1) * KEEP_EVERY;
            for e in &self.log.entries[tail..] {
                let _ = apply_command(&mut s, &self.frontend.data, &e.command);
            }
            out.push(json!({
                "entry": self.len(),
                "round": s.round_number,
                "player": s.active_player.0,
            }));
        }
        Value::Array(out)
    }

    /// The log cut at the shown state, as a save file: a live match from here.
    pub fn branch(&self) -> Vec<u8> {
        serial::encode(&ActionLog {
            seed_state: self.log.seed_state.clone(),
            entries: self.log.entries[..self.cursor].to_vec(),
        })
    }
}

/// The tiles a command acts on, from the state before it ran: where its unit or building
/// stands, then where it goes or what it targets, as `[[x, y], ...]`.
fn tiles(s: &GameState, cmd: &Command) -> Value {
    let unit = |id: &UnitId| s.units.get(id).and_then(|u| u.pos).map(|p| [p.x, p.y]);
    let building = |id: &BuildingId| s.buildings.get(id).map(|b| [b.pos.x, b.pos.y]);
    let t: Vec<Option<[u16; 2]>> = match cmd {
        Command::MoveUnit { unit_id, path } => {
            vec![unit(unit_id), path.last().map(|p| [p.x, p.y])]
        }
        Command::Attack {
            attacker_id,
            target,
        } => vec![
            unit(attacker_id),
            match target {
                AttackTarget::Unit(id) => unit(id),
                AttackTarget::Building(id) => building(id),
            },
        ],
        Command::Heal {
            healer_id: a,
            target_id: b,
        }
        | Command::Convert {
            monk_id: a,
            target_id: b,
        }
        | Command::MergeUnit {
            initiator_id: a,
            target_id: b,
        } => vec![unit(a), unit(b)],
        Command::BuildBuilding {
            builder_id, pos, ..
        } => vec![unit(builder_id), Some([pos.x, pos.y])],
        Command::RepairBuilding {
            builder_id,
            target_id,
        }
        | Command::DemolishBuilding {
            builder_id,
            target_id,
        } => vec![unit(builder_id), building(target_id)],
        Command::DonateRelic { monk_id, church_id } => vec![unit(monk_id), building(church_id)],
        Command::BuildingAttack {
            building_id,
            target_id,
        } => vec![building(building_id), unit(target_id)],
        Command::TrainUnit { building_id, .. }
        | Command::UpgradeWalls { building_id }
        | Command::StartResearch { building_id, .. } => vec![building(building_id)],
        Command::FinishBuilding { builder_id: id }
        | Command::ActivateHeroPower { hero_id: id, .. }
        | Command::CaptureRelic { monk_id: id, .. }
        | Command::Wait { unit_id: id } => vec![unit(id)],
        Command::CancelResearch
        | Command::TradeResources { .. }
        | Command::BeginAgeAdvance
        | Command::EndTurn
        | Command::ScriptReply { .. } => vec![],
    };
    json!(t.into_iter().flatten().collect::<Vec<_>>())
}

/// A command in a few words, from the state before it ran (its units still alive).
fn describe(s: &GameState, cmd: &Command) -> String {
    let unit = |id: &UnitId| {
        s.units.get(id).map_or("a unit".to_string(), |u| {
            let at = u
                .pos
                .map_or(String::new(), |p| format!(" ({}, {})", p.x, p.y));
            format!("{}{at}", pretty(u.kind.as_str()))
        })
    };
    let building = |id: &BuildingId| {
        s.buildings.get(id).map_or("a building".to_string(), |b| {
            format!("{} ({}, {})", pretty(&kind_str(b.kind)), b.pos.x, b.pos.y)
        })
    };
    let owner_of_unit = |id: &UnitId| s.units.get(id).map(|u| u.owner);
    let enemy = |owner: Option<PlayerId>| match owner {
        Some(p) => format!("player {}'s ", p.0 + 1),
        None => String::new(),
    };
    match cmd {
        Command::MoveUnit { unit_id, path } => match path.last() {
            Some(p) => format!("{} moves to ({}, {})", unit(unit_id), p.x, p.y),
            None => format!("{} moves", unit(unit_id)),
        },
        Command::Attack {
            attacker_id,
            target,
        } => {
            let t = match target {
                AttackTarget::Unit(id) => format!("{}{}", enemy(owner_of_unit(id)), unit(id)),
                AttackTarget::Building(id) => {
                    let o = s.buildings.get(id).map(|b| b.owner);
                    format!("{}{}", enemy(o), building(id))
                }
            };
            format!("{} attacks {t}", unit(attacker_id))
        }
        Command::Heal {
            healer_id,
            target_id,
        } => format!("{} heals {}", unit(healer_id), unit(target_id)),
        Command::Convert { monk_id, target_id } => {
            format!("{} converts {}", unit(monk_id), unit(target_id))
        }
        Command::ActivateHeroPower { hero_id, .. } => {
            format!("{} uses its power", unit(hero_id))
        }
        Command::BuildBuilding {
            builder_id,
            kind,
            pos,
        } => format!(
            "{} builds a {} at ({}, {})",
            unit(builder_id),
            pretty(&kind_str(*kind)),
            pos.x,
            pos.y
        ),
        Command::RepairBuilding {
            builder_id,
            target_id,
        } => format!("{} repairs {}", unit(builder_id), building(target_id)),
        Command::DemolishBuilding {
            builder_id,
            target_id,
        } => format!("{} demolishes {}", unit(builder_id), building(target_id)),
        Command::FinishBuilding { builder_id } => {
            format!("{} finishes its building", unit(builder_id))
        }
        Command::TrainUnit { building_id, kind } => {
            format!("{} trains {}", building(building_id), pretty(kind.as_str()))
        }
        Command::BuildingAttack {
            building_id,
            target_id,
        } => format!("{} shoots {}", building(building_id), unit(target_id)),
        Command::UpgradeWalls { building_id } => {
            format!("{} upgrades its walls", building(building_id))
        }
        Command::StartResearch {
            building_id,
            tech_id,
        } => format!(
            "{} researches {}",
            building(building_id),
            pretty(tech_id.as_str())
        ),
        Command::CancelResearch => "cancels the research".into(),
        Command::TradeResources { receive } => format!("trades for 100 {receive:?}").to_lowercase(),
        Command::BeginAgeAdvance => "begins advancing to the next age".into(),
        Command::MergeUnit {
            initiator_id,
            target_id,
        } => format!("{} merges into {}", unit(initiator_id), unit(target_id)),
        Command::CaptureRelic { monk_id, .. } => format!("{} picks up a relic", unit(monk_id)),
        Command::DonateRelic { monk_id, church_id } => {
            format!(
                "{} brings a relic to {}",
                unit(monk_id),
                building(church_id)
            )
        }
        Command::Wait { unit_id } => format!("{} holds", unit(unit_id)),
        Command::EndTurn => "ends the turn".into(),
        Command::ScriptReply { yes } => format!("answers {}", if *yes { "yes" } else { "no" }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aok_engine::data::{Age, CivId, ExperimentFlags, MapId};
    use aok_engine::replay::replay_to;
    use aok_engine::state::{
        AiPersonality, Difficulty, MatchConfig, MatchMode, PlayerConfig, VictoryCondition,
    };

    /// Two scripted AIs play 40 turns of Arabia; the save it makes.
    fn ai_match() -> (Arc<GameData>, Vec<u8>) {
        let ai = |civ| PlayerConfig {
            civ,
            is_ai: true,
            personality: Some(AiPersonality::Attila),
            difficulty: Some(Difficulty::Hard),
            ai_cheats: Default::default(),
            team: 0,
            start_position: None,
        };
        let config = MatchConfig {
            match_id: 3,
            seed: 3,
            mode: MatchMode::Hotseat,
            map_id: Some(MapId::new("arabia")),
            map_seed: 0,
            player_configs: vec![ai(CivId::Franks), ai(CivId::Britons)],
            starting_age: Age::Dark,
            victory_condition: VictoryCondition::Conquest,
            blackmap: true,
            fog_of_war: true,
            heroes_enabled: true,
            civ_specials: true,
            random_events: true,
            bonus_units: false,
            garrison_bonus: false,
            building_attacks: false,
            tc_walls: false,
            wrap_map: false,
            hero_conversion: false,
            experiments: ExperimentFlags::EMPTY,
            mission: None,
            first_player: None,
        };
        let text =
            std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../Maps/arabia.txt"))
                .unwrap();
        let data = Arc::new(GameData::load_test());
        let mut f = Frontend::new_match(data.clone(), config, "arabia", &text)
            .unwrap()
            .0;
        while f.session.state.outcome.is_none() && f.session.state.round_number <= 20 {
            f.ai_step().expect("an AI seat is to act");
        }
        (data, f.save())
    }

    /// Seeking anywhere, in any order, shows what replaying from the start shows.
    #[test]
    fn seeking_matches_replaying_from_the_start() {
        let (data, bytes) = ai_match();
        let log: ActionLog = serial::decode(&bytes).unwrap();
        let mut r = Replay::open(data.clone(), &bytes).unwrap();
        let n = r.len();
        assert!(n > 3 * KEEP_EVERY, "a long enough match: {n} entries");
        for target in [
            n,
            0,
            1,
            KEEP_EVERY,
            KEEP_EVERY + 1,
            n / 2,
            n / 2 - 1,
            5,
            n - 1,
            n + 9,
        ] {
            r.seek(target);
            let want = replay_to(&log, &data, target);
            assert_eq!(r.frontend.session.state, want, "seek to {target}");
            assert_eq!(r.cursor(), target.min(n));
        }
        // Stepping one entry at a time, as playback does.
        r.seek(0);
        for i in 1..=n {
            r.seek(i);
            assert!(r.view()["replay"]["last"].is_string());
        }
        assert_eq!(r.frontend.session.state, replay_to(&log, &data, n));
        // Turns: the first begins at entry 0, each later one right after an End Turn.
        let turns = r.turns();
        let turns = turns.as_array().unwrap();
        assert_eq!(turns[0]["entry"], 0);
        for t in &turns[1..] {
            let i = t["entry"].as_u64().unwrap() as usize;
            assert_eq!(log.entries[i - 1].command, Command::EndTurn);
        }
        // Nothing is hidden, and the branch is the log cut where it stands.
        r.seek(n / 2);
        let v = r.view();
        assert!(v["visibility"].as_str().unwrap().chars().all(|c| c == 'V'));
        assert!(
            v["players"]
                .as_array()
                .unwrap()
                .iter()
                .all(|p| p["food"].is_number())
        );
        let cut: ActionLog = serial::decode(&r.branch()).unwrap();
        assert_eq!(cut.entries.len(), n / 2);
    }

    /// A save holding a command today's rules refuse (one made before a rule change) replays up
    /// to it, and says where it stopped; loading it as a match is refused, not a panic.
    #[test]
    fn a_save_that_no_longer_plays_replays_up_to_the_refused_command() {
        let (data, bytes) = ai_match();
        let mut log: ActionLog = serial::decode(&bytes).unwrap();
        let cut = 3 * KEEP_EVERY + 5;
        let player = log.entries[cut].player;
        log.entries[cut].command = Command::Wait {
            unit_id: UnitId(60_000),
        };
        log.entries[cut].player = player;
        let bytes = serial::encode(&log);
        let mut r = Replay::open(data.clone(), &bytes).unwrap();
        assert_eq!(r.len(), cut);
        assert_eq!(r.saved, log.entries.len());
        assert_eq!(r.stopped.as_ref().map(|s| s.0), Some(cut));
        r.seek(usize::MAX);
        assert_eq!(r.frontend.session.state, replay_to(&log, &data, cut));
        r.seek(cut - 1);
        assert_eq!(r.frontend.session.state, replay_to(&log, &data, cut - 1));
        let err = Frontend::load(data, &bytes).err().expect("refused");
        assert!(err.contains(&format!("command {}", cut + 1)), "{err}");
    }
}
