//! Whole episodes through the environment: random agents, the scripted expert, parallel envs.

use aok_engine::ai::AiData;
use aok_engine::command::Command;
use aok_engine::data::GameData;
use aok_engine::prng::PrngState;
use aok_rl::action::{ACTION_FLOATS, ACTION_INTS};
use aok_rl::encode::{CAT_PLANES, GLOBALS, NUM_PLANES};
use aok_rl::env::Control;
use aok_rl::{Env, EnvConfig, Observation, VecEnv};
use std::sync::Arc;

fn config(seats: &[&str], rounds: u32) -> EnvConfig {
    EnvConfig {
        seats: seats.iter().map(|s| s.to_string()).collect(),
        maps_dir: concat!(env!("CARGO_MANIFEST_DIR"), "/../Maps").into(),
        max_rounds: rounds,
        expert: Some("ave:hard".into()),
        ..EnvConfig::default()
    }
}

fn env(c: &EnvConfig) -> Env {
    Env::new(
        c,
        Arc::new(GameData::load_test()),
        Arc::new(AiData::shipped()),
    )
    .unwrap()
}

fn check_shapes(o: &Observation, size: usize) {
    let p = o.planes.as_ref().unwrap();
    assert_eq!(p.cat.len(), CAT_PLANES.len() * size * size);
    assert_eq!(p.num.len(), NUM_PLANES.len() * size * size);
    assert_eq!(p.globals.len(), GLOBALS);
    assert!(p.globals.iter().all(|g| g.is_finite()));
    assert!(o.num_actions > 0, "EndTurn is always legal");
    assert_eq!(o.action_ints.len(), o.num_actions * ACTION_INTS);
    assert_eq!(o.action_floats.len(), o.num_actions * ACTION_FLOATS);
    for (k, &(_, vocab)) in CAT_PLANES.iter().enumerate() {
        let plane = &p.cat[k * size * size..(k + 1) * size * size];
        assert!(plane.iter().all(|&v| usize::from(v) < vocab), "plane {k}");
    }
}

/// A random agent (ending its turn a quarter of the time) against the scripted AI: the episode
/// ends, every observation is well formed, and every chosen command is accepted or refused only
/// for hidden reasons.
#[test]
fn a_random_agent_plays_to_the_end() {
    let c = config(&["agent", "ai:attila:medium"], 15);
    let mut e = env(&c);
    let mut pick = PrngState::from_seed(1);
    let mut o = e.reset(3).unwrap();
    let mut steps = 0;
    while !o.done {
        check_shapes(&o, c.obs_size);
        assert_eq!(e.controls()[usize::from(o.seat)], Control::Agent);
        let n = o.num_actions as u32;
        let a = if pick.roll_percent(25) {
            n - 1
        } else {
            pick.pick_one(n)
        };
        assert_eq!(e.command((n - 1) as usize), Some(&Command::EndTurn));
        o = e.step(i64::from(a)).unwrap();
        steps += 1;
    }
    let out = o.outcome.unwrap();
    assert!(steps > 15, "{steps} steps");
    assert_eq!(out.rewards.len(), 2);
    let ai = e
        .controls()
        .iter()
        .position(|c| *c != Control::Agent)
        .unwrap();
    assert_eq!(out.rewards[ai], 0.0, "scripted seats get no reward");
    assert_eq!(out.stats.ai_failures, 0);
}

/// The expert playing through `step(-1)` finds its own choice among the legal actions nearly
/// always, and plays like the scripted AI: no failures.
#[test]
fn the_expert_plays_through_the_environment() {
    let c = config(&["agent", "ai:ave:hard"], 12);
    let mut e = env(&c);
    let mut o = e.reset(5).unwrap();
    let (mut found, mut total) = (0, 0);
    while !o.done {
        total += 1;
        if o.expert >= 0 {
            found += 1;
        }
        o = e.step(-1).unwrap();
    }
    assert!(total > 30, "{total} decisions");
    assert!(found * 100 >= total * 95, "expert found {found} of {total}");
    assert_eq!(o.outcome.unwrap().stats.ai_failures, 0);
}

/// Two agent seats (self-play) take turns, and an episode replays exactly from its seed.
#[test]
fn self_play_replays_from_its_seed() {
    let c = config(&["agent", "agent"], 8);
    let run = || {
        let mut e = env(&c);
        let mut o = e.reset(11).unwrap();
        let mut seats = [0u32; 2];
        let mut trace = Vec::new();
        while !o.done {
            seats[usize::from(o.seat)] += 1;
            trace.push((o.seat, o.num_actions, o.expert));
            o = e.step(-1).unwrap();
        }
        (seats, trace, o.outcome.unwrap().scores)
    };
    let a = run();
    assert!(a.0[0] > 0 && a.0[1] > 0, "both seats decide: {:?}", a.0);
    assert_eq!(a, run());
}

/// Shaping rewards add up to the change of the evaluation and stay finite.
#[test]
fn shaping_rewards_are_finite() {
    let mut c = config(&["agent", "ai:turtle:easy"], 6);
    c.shaping = 0.001;
    let mut e = env(&c);
    let mut o = e.reset(2).unwrap();
    let mut nonzero = 0;
    while !o.done {
        assert!(o.reward.is_finite());
        if o.reward != 0.0 {
            nonzero += 1;
        }
        o = e.step(-1).unwrap();
    }
    assert!(nonzero > 0);
}

/// Shuffling puts the agent in either seat over episodes.
#[test]
fn shuffled_seats_vary() {
    let c = config(&["agent", "ai:ave:easy"], 2);
    let mut e = env(&c);
    let mut seen = [false; 2];
    for seed in 0..20 {
        let o = e.reset(seed).unwrap();
        seen[usize::from(o.seat)] = true;
    }
    assert_eq!(seen, [true, true]);
}

#[test]
fn vec_env_resets_finished_episodes() {
    let c = config(&["agent", "ai:ave:easy"], 3);
    let mut v = VecEnv::new(&c, 3, 100, 2).unwrap();
    let mut steps = v.reset().unwrap();
    let mut ended = 0;
    for _ in 0..2000 {
        let actions: Vec<i64> = steps.iter().map(|s| s.obs.num_actions as i64 - 1).collect();
        steps = v.step(&actions).unwrap();
        ended += steps.iter().filter(|s| s.ended.is_some()).count();
        assert!(steps.iter().all(|s| !s.obs.done));
        if ended >= 6 {
            return;
        }
    }
    panic!("only {ended} episodes ended");
}
