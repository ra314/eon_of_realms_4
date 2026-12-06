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
