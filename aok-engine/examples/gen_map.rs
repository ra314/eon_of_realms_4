//! Writes a procedural map as a `Maps/` file, so a generated map can be kept and replayed:
//!
//! ```text
//! cargo run --release -p aok-engine --example gen_map -- SEED STYLE WIDTH HEIGHT OUT [PLAYERS]
//! ```
//!
//! STYLE is one of Continental, RiverValleys, Highlands, Lakelands, Desert.

use aok_engine::data::GameData;
use aok_engine::data::map_gen::{MapGenParams, MapStyle, generate_json};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.len() < 5 {
        eprintln!("usage: gen_map SEED STYLE WIDTH HEIGHT OUT [PLAYERS]");
        std::process::exit(2);
    }
    let style = MapStyle::ALL
        .into_iter()
        .find(|m| m.name().replace(' ', "").eq_ignore_ascii_case(&a[1]))
        .expect("unknown style");
    let params = MapGenParams {
        width: a[2].parse().expect("width"),
        height: a[3].parse().expect("height"),
        players: a.get(5).map_or(2, |p| p.parse().expect("players")),
        style,
        roads: true,
    };
    let data = GameData::load_test();
    let json = generate_json(a[0].parse().expect("seed"), params, &data).expect("generate");
    std::fs::write(&a[4], json).expect("write");
}
