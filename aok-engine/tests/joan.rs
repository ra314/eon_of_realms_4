//! The tutorial: the original game's Joan of Arc campaign (`Design Docs/TUTORIAL.md`).

use aok_engine::ai::{AiData, AiPlayer};
use aok_engine::command::Command;
use aok_engine::data::map::MapFile;
use aok_engine::data::{GameData, MapId};
use aok_engine::mission::{self, MissionFile};
use aok_engine::mutation::{apply_command, setup_match};
use aok_engine::state::{GameState, PlayerId};
use std::collections::BTreeMap;
use std::sync::LazyLock;

static DATA: LazyLock<GameData> = LazyLock::new(GameData::load_test);
static AI: LazyLock<AiData> = LazyLock::new(AiData::shipped);

fn map_for(m: &MissionFile) -> MapFile {
    let path = format!("{}/../Maps/{}.txt", env!("CARGO_MANIFEST_DIR"), m.map);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    MapFile::from_json(MapId::new(&m.map), &text, &DATA).unwrap()
}

struct Play {
    state: GameState,
    ai: BTreeMap<PlayerId, AiPlayer>,
    log: Vec<String>,
}

impl Play {
    fn start(id: &str) -> Self {
        let m = mission::lesson(id).unwrap_or_else(|| panic!("no mission {id}"));
        let (state, _) = setup_match(m.match_config(1), &map_for(&m), &DATA).unwrap();
        let ai = (0..state.players.len())
            .map(|i| PlayerId(i as u8))
            .filter_map(|p| AiPlayer::for_seat(&state, p, &AI).map(|a| (p, a)))
            .collect();
        Self {
            state,
            ai,
            log: Vec::new(),
        }
    }

    fn cmd(&mut self, c: Command) -> bool {
        apply_command(&mut self.state, &DATA, &c).is_ok()
    }

    /// Answers dialogue with `yes` and lets the AI play its turns, until the human is to act
    /// with no dialogue open, or the match is over.
    fn settle(&mut self, yes: bool) {
        for _ in 0..2000 {
            if self.state.outcome.is_some() {
                return;
            }
            if let Some(d) = &self.state.mission.script.dialog {
                let line = format!(
                    "day {} {}: {}{}",
                    self.state.round_number,
                    d.speaker,
                    d.text,
                    if d.ask.is_some() { " [?]" } else { "" }
                );
                let yes = yes && !d.text.contains("repeat");
                self.log.push(line);
                assert!(self.cmd(Command::ScriptReply { yes }));
                continue;
            }
            let p = self.state.active_player;
            let Some(ai) = self.ai.get_mut(&p) else {
                return;
            };
            let c = ai.next_command(&self.state, &DATA);
            if apply_command(&mut self.state, &DATA, &c).is_err() {
                ai.refused(&self.state, &DATA, &c);
            }
        }
        panic!("the AI never handed back:\n{}", self.log[..self.log.len().min(60)].join("\n"));
    }
}

#[test]
fn every_mission_starts_and_talks() {
    for m in mission::lessons().unwrap() {
        let mut play = Play::start(&m.id);
        play.settle(true);
        assert!(!play.log.is_empty(), "{}: nothing said", m.id);
        for _ in 0..3 {
            play.cmd(Command::EndTurn);
            play.settle(false);
        }
        println!("== {}\n{}", m.id, play.log.join("\n"));
    }
}

/// The enemy seats are DS AIs (Attila Easy) that carry out the script's orders: in mission 2 the
/// script sets its men on Joan's party and they attack, and the enemy keeps fighting after.
#[test]
fn enemy_attacks() {
    let mut play = Play::start("joan2");
    let mut attacks = 0;
    for _ in 0..6 {
        for _ in 0..4000 {
            if play.state.outcome.is_some() {
                break;
            }
            if play.state.mission.script.dialog.is_some() {
                assert!(play.cmd(Command::ScriptReply { yes: false }));
                continue;
            }
            let p = play.state.active_player;
            let Some(ai) = play.ai.get_mut(&p) else {
                break;
            };
            let c = ai.next_command(&play.state, &DATA);
            if apply_command(&mut play.state, &DATA, &c).is_err() {
                ai.refused(&play.state, &DATA, &c);
            } else if matches!(c, Command::Attack { .. }) {
                attacks += 1;
            }
        }
        if play.state.outcome.is_some() {
            break;
        }
        play.cmd(Command::EndTurn);
    }
    assert!(attacks >= 4, "the enemy attacked {attacks} times in 6 days");
}

/// After a load the enemy AI catches up on the log (`ai::catch_up`), dialogue replies included,
/// and plays on as it would have.
#[test]
fn a_loaded_mission_plays_on_as_before() {
    let m = mission::lesson("joan5").unwrap();
    let (state, _) = setup_match(m.match_config(1), &map_for(&m), &DATA).unwrap();
    let mut session = aok_engine::replay::GameSession::new(state, None);
    let seats = |s: &aok_engine::state::GameState| -> BTreeMap<PlayerId, AiPlayer> {
        (0..s.players.len())
            .map(|i| PlayerId(i as u8))
            .filter_map(|p| AiPlayer::for_seat(s, p, &AI).map(|a| (p, a)))
            .collect()
    };
    let mut live = seats(&session.state);
    // The person answers every line and ends each turn; the enemy plays 8 days.
    while session.state.round_number < 8 && session.state.outcome.is_none() {
        let c = if session.state.mission.script.dialog.is_some() {
            Command::ScriptReply { yes: false }
        } else if let Some(ai) = live.get_mut(&session.state.active_player) {
            ai.next_command(&session.state, &DATA)
        } else {
            Command::EndTurn
        };
        if session.submit(&DATA, c.clone()).is_err()
            && let Some(ai) = live.get_mut(&session.state.active_player)
        {
            ai.refused(&session.state, &DATA, &c);
        }
    }
    let mut loaded = seats(&session.state);
    assert!(aok_engine::ai::catch_up(&mut loaded, &session.log, &DATA).is_empty());
    let (mut a, mut b) = (session.state.clone(), session.state);
    for i in 0..1500 {
        if a.outcome.is_some() {
            break;
        }
        let x;
        let y;
        if a.mission.script.dialog.is_some() {
            x = Command::ScriptReply { yes: false };
            y = x.clone();
        } else if let (Some(p), Some(q)) = (live.get_mut(&a.active_player), loaded.get_mut(&b.active_player)) {
            x = p.next_command(&a, &DATA);
            y = q.next_command(&b, &DATA);
        } else {
            x = Command::EndTurn;
            y = Command::EndTurn;
        }
        assert_eq!(x, y, "command {i} after the load");
        if apply_command(&mut a, &DATA, &x).is_err() {
            if let Some(p) = live.get_mut(&a.active_player) {
                p.refused(&a, &DATA, &x);
            }
            if let Some(q) = loaded.get_mut(&b.active_player) {
                q.refused(&b, &DATA, &y);
            }
        } else {
            apply_command(&mut b, &DATA, &y).unwrap();
        }
    }
}
