//! `aok-sim`: plays AI-vs-AI matches in parallel and writes one JSON line per match.
//!
//! ```text
//! aok-sim play --map arabia|random:<style>[:<side>] --players attila:hard,ave:medium[:civ]
//!              [--seeds 1..100] [--threads N] [--max-rounds 60] [--age dark|feudal|castle|imperial]
//!              [--cheats <seat>:<income>:<cap>] [--maps-dir Maps] [--out results.jsonl]
//!              [--personalities FILE] [--difficulties FILE] [--trace on]
//!              [--options garrison,fire,walls,wrap,convert]
//! ```
//!
//! Prints a summary (wins per seat, failures, AI time) and exits with status 1 if any match
//! had a failure: a refused command, a stalled turn or a setup error.
//!
//! ```text
//! aok-sim tune [--personality ave] [--difficulty hard] [--opponents attila,turtle,ave]
//!              [--maps M1,M2,...] [--seeds 6] [--generations 40] [--lambda N] [--sigma 0.3]
//!              [--params eval,strategy,abilities] [--max-rounds 80] [--age dark]
//!              [--victory conquest|wonder] [--threads N] [--out tune-out] [--resume on]
//!              [--validate-every 5] [--validate-seeds 20] [--rng-seed 1]
//!              [--personalities FILE] [--difficulties FILE] [--maps-dir Maps]
//!              [--options garrison,fire,walls,wrap,convert]
//! ```
//!
//! Tunes one personality's weights by self-play (`tune.rs`, ARCHITECTURE.md §14.10).

#![allow(clippy::float_arithmetic)] // timing and score statistics only

use aok_engine::ai::AiData;
use aok_engine::data::{Age, CivId, GameData};
use aok_engine::state::VictoryCondition;
use aok_sim::{MatchOptions, MatchReport, MatchSpec, load_map, parse_map, parse_seat, play_match};
use std::io::Write;
use std::sync::Mutex;

const DEFAULT_CIVS: [CivId; 4] = [
    CivId::Franks,
    CivId::Britons,
    CivId::Mongols,
    CivId::Saracens,
];

fn usage() -> ! {
    eprintln!(
        "usage: aok-sim play --map NAME|random:STYLE[:SIDE] --players P[,P...] \
         [--seeds A..B] [--threads N] [--max-rounds R] [--age AGE] \
         [--cheats SEAT:INCOME:CAP] [--maps-dir DIR] [--out FILE] \
         [--personalities FILE] [--difficulties FILE] [--trace on] [--victory conquest|wonder] \
         [--options garrison,fire,walls,wrap,convert]\n\
         \x20      aok-sim tune [--personality P] [--generations G] [--out DIR] [--resume on] ...\n\
         \x20      (see aok-sim/README.md)"
    );
    std::process::exit(2)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let command = args.first().map(String::as_str);
    if command != Some("play") && command != Some("tune") {
        usage();
    }
    let mut opt = std::collections::BTreeMap::new();
    let mut it = args[1..].iter();
    while let Some(k) = it.next() {
        let Some(name) = k.strip_prefix("--") else {
            usage()
        };
        let Some(v) = it.next() else { usage() };
        opt.insert(name.to_owned(), v.clone());
    }
    if command == Some("tune") {
        if let Err(e) = aok_sim::tune::run(&opt) {
            fail(&e);
        }
        return;
    }
    let get = |k: &str| opt.get(k).map(String::as_str);
    let map = parse_map(get("map").unwrap_or_else(|| usage())).unwrap_or_else(|e| fail(&e));
    let mut seats: Vec<_> = get("players")
        .unwrap_or_else(|| usage())
        .split(',')
        .enumerate()
        .map(|(i, s)| parse_seat(s, DEFAULT_CIVS[i % 4]).unwrap_or_else(|e| fail(&e)))
        .collect();
    if let Some(c) = get("cheats") {
        for one in c.split(',') {
            let v: Vec<i64> = one
                .split(':')
                .map(|x| x.parse().unwrap_or_else(|_| usage()))
                .collect();
            let [seat, income, cap] = v[..] else { usage() };
            let s = seats.get_mut(seat as usize).unwrap_or_else(|| usage());
            s.cheats = (income as i16, cap as i16);
        }
    }
    let (from, to) = get("seeds")
        .unwrap_or("1..20")
        .split_once("..")
        .map(|(a, b)| {
            (
                a.parse().unwrap_or_else(|_| usage()),
                b.parse().unwrap_or_else(|_| usage()),
            )
        })
        .unwrap_or_else(|| usage());
    let threads: usize = get("threads")
        .map(|t| t.parse().unwrap_or_else(|_| usage()))
        .unwrap_or_else(|| std::thread::available_parallelism().map_or(1, |n| n.get()));
    let max_rounds = get("max-rounds").map_or(60, |r| r.parse().unwrap_or_else(|_| usage()));
    let age = match get("age").unwrap_or("dark") {
        "dark" => Age::Dark,
        "feudal" => Age::Feudal,
        "castle" => Age::Castle,
        "imperial" => Age::Imperial,
        _ => usage(),
    };
    let victory = match get("victory").unwrap_or("conquest") {
        "conquest" => VictoryCondition::Conquest,
        "wonder" => VictoryCondition::Wonder {
            rounds_required: 15,
        },
        _ => usage(),
    };
    let options = MatchOptions::parse(get("options").unwrap_or("")).unwrap_or_else(|e| fail(&e));
    let maps_dir = get("maps-dir").unwrap_or("Maps").to_owned();

    let data = GameData::load_test();
    // Weights from files instead of the shipped ones: experiments and tuning (§14.10).
    let read = |k: &str, shipped: &'static str| match get(k) {
        Some(path) => {
            std::fs::read_to_string(path).unwrap_or_else(|e| fail(&format!("{path}: {e}")))
        }
        None => shipped.to_owned(),
    };
    let ai = AiData::from_sources(
        &read(
            "personalities",
            include_str!("../../aok-engine/data/ai/personalities.ron"),
        ),
        &read(
            "difficulties",
            include_str!("../../aok-engine/data/ai/difficulties.ron"),
        ),
    )
    .unwrap_or_else(|e| fail(&e.to_string()));
    let seeds: Vec<u64> = (from..to).collect();
    let next = Mutex::new(0usize);
    let reports = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..threads.max(1) {
            scope.spawn(|| {
                loop {
                    let i = {
                        let mut n = next.lock().expect("lock");
                        *n += 1;
                        *n - 1
                    };
                    let Some(&seed) = seeds.get(i) else { break };
                    let spec = MatchSpec {
                        seed,
                        map: map.clone(),
                        seats: seats.clone(),
                        max_rounds,
                        starting_age: age,
                        victory,
                        trace: get("trace") == Some("on"),
                        options,
                    };
                    let report = match load_map(&spec, &maps_dir, &data) {
                        Ok(m) => play_match(&spec, &m, &data, &ai),
                        Err(e) => fail(&e),
                    };
                    eprintln!(
                        "seed {seed}: winner {:?} after {} rounds{}",
                        report.winner,
                        report.rounds,
                        if report.failures.is_empty() {
                            ""
                        } else {
                            " (FAILURES)"
                        }
                    );
                    reports.lock().expect("lock").push(report);
                }
            });
        }
    });
    let mut reports = reports.into_inner().expect("lock");
    reports.sort_by_key(|r| r.seed);
    if let Some(path) = get("out") {
        let mut f = std::fs::File::create(path).unwrap_or_else(|e| fail(&format!("{path}: {e}")));
        for r in &reports {
            writeln!(f, "{}", serde_json::to_string(r).expect("json")).expect("write");
        }
    }
    summarise(&reports, seats.len());
    if reports.iter().any(|r| !r.failures.is_empty()) {
        std::process::exit(1);
    }
}

fn summarise(reports: &[MatchReport], seats: usize) {
    let mut wins = vec![0; seats];
    let mut draws = 0;
    for r in reports {
        match r.winner {
            Some(w) => wins[usize::from(w)] += 1,
            None => draws += 1,
        }
    }
    println!("matches: {}  draws (round limit): {draws}", reports.len());
    for (i, w) in wins.iter().enumerate() {
        let (mean, max) = reports.iter().fold((0.0f64, 0.0f64), |(m, x), r| {
            let s = &r.per_seat[i];
            (
                m + s.mean_turn_ms / reports.len() as f64,
                x.max(s.max_turn_ms),
            )
        });
        let score: f64 = reports
            .iter()
            .map(|r| f64::from(r.per_seat[i].score))
            .sum::<f64>()
            / reports.len().max(1) as f64;
        println!(
            "seat {i} {:?}: {w} wins, mean score {score:.0}, AI turn {mean:.1} ms mean / {max:.1} ms max",
            reports.first().map(|r| (
                &r.seats[i].personality,
                &r.seats[i].difficulty,
                r.seats[i].civ.as_str()
            ))
        );
    }
    let mut uses = vec![aok_sim::Uses::default(); seats];
    for r in reports {
        for (i, s) in r.per_seat.iter().enumerate() {
            uses[i].add(&s.uses);
        }
    }
    for (i, u) in uses.iter().enumerate() {
        println!("seat {i} uses: {u:?}");
    }
    for r in reports.iter().filter(|r| !r.failures.is_empty()) {
        println!("seed {} failures:", r.seed);
        for f in r.failures.iter().take(5) {
            println!("  {f}");
        }
    }
}

fn fail(msg: &str) -> ! {
    eprintln!("aok-sim: {msg}");
    std::process::exit(2)
}
