//! Opens save files as the replay viewer does and reports each: entries, turns, or the error.
//!
//!     cargo run -p aok-gdext --example replay_check -- FILE.aok [FILE.aok ...]

use aok_engine::data::{ExperimentFlags, GameData};
use aok_gdext::replay::Replay;
use std::sync::Arc;

fn main() {
    let data = Arc::new(GameData::load(ExperimentFlags::EMPTY).expect("game data"));
    for path in std::env::args().skip(1) {
        let name = path.rsplit('/').next().unwrap_or(&path).to_owned();
        let bytes = match std::fs::read(&path) {
            Ok(b) => b,
            Err(e) => {
                println!("{name}: cannot read: {e}");
                continue;
            }
        };
        match Replay::open(data.clone(), &bytes) {
            Ok(r) => {
                let turns = r.turns().as_array().map_or(0, Vec::len);
                match &r.stopped {
                    None => println!("{name}: ok, {} commands, {turns} turns", r.len()),
                    Some((i, why)) => println!(
                        "{name}: replays {i} of {} commands ({turns} turns); command {} is refused: {why}",
                        r.saved,
                        i + 1
                    ),
                }
            }
            Err(e) => println!("{name}: {e}"),
        }
    }
}
