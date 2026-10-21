//! Plays episodes with the scripted expert in the agent seat and prints what training will
//! see: decisions per episode, actions per decision, how often the expert's choice is among
//! the actions, and the time per decision.
//!
//! cargo run --release -p aok-rl --example episode_stats -- [episodes] [max_rounds]

#![allow(clippy::float_arithmetic)]

use aok_engine::ai::AiData;
use aok_engine::data::GameData;
use aok_rl::{Env, EnvConfig};
use std::sync::Arc;
use std::time::Instant;

fn main() {
    let args: Vec<u64> = std::env::args()
        .skip(1)
        .filter_map(|a| a.parse().ok())
        .collect();
    let episodes = args.first().copied().unwrap_or(4);
    let rounds = args.get(1).copied().unwrap_or(80) as u32;
    let config = EnvConfig {
        seats: vec!["agent".into(), "ai:ave:hard".into()],
        expert: Some("ave:hard".into()),
        max_rounds: rounds,
        ..EnvConfig::default()
    };
    let mut env = Env::new(
        &config,
        Arc::new(GameData::load_test()),
        Arc::new(AiData::shipped()),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    for seed in 1..=episodes {
        let t = Instant::now();
        let mut o = env.reset(seed).unwrap_or_else(|e| panic!("{e}"));
        let (mut decisions, mut actions, mut max_actions, mut found) = (0u64, 0u64, 0usize, 0u64);
        while !o.done {
            decisions += 1;
            actions += o.num_actions as u64;
            max_actions = max_actions.max(o.num_actions);
            if o.expert >= 0 {
                found += 1;
            }
            o = env.step(-1).unwrap_or_else(|e| panic!("{e}"));
        }
        let out = o.outcome.expect("done");
        println!(
            "seed {seed}: {} rounds, winner {:?}, {decisions} decisions, {:.0} actions each (max {max_actions}), expert found {:.1}%, {:.2} ms per decision, {} hidden refusals",
            out.rounds,
            out.winner,
            actions as f64 / decisions.max(1) as f64,
            100.0 * found as f64 / decisions.max(1) as f64,
            t.elapsed().as_secs_f64() * 1000.0 / decisions.max(1) as f64,
            out.stats.hidden_refusals,
        );
    }
}
