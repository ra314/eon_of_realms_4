//! Whole episodes through the environment: random agents, the scripted expert, parallel envs.

use aok_engine::ai::AiData;
use aok_engine::command::Command;
use aok_engine::data::{Age, GameData};
use aok_engine::prng::PrngState;
use aok_engine::state::{PlayerId, VictoryCondition, VisibilityState};
use aok_rl::action::{ACTION_FLOATS, ACTION_FLOATS_V2, ACTION_INTS};
use aok_rl::encode::{
    CAT_PLANES, CAT_PLANES_V2, GLOBALS, MODE_GLOBALS, NUM_PLANES, NUM_PLANES_V2, SCORE_GLOBALS,
    UNIT_TABLE_COLS, unit_table,
};
use aok_rl::env::Control;
use aok_rl::{Env, EnvConfig, Observation, PolicySeat, SeatSettings, Step, VecEnv};
use std::collections::BTreeMap;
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

/// A hybrid seat is played by the scripted AI up to its round, then decides like an agent seat
/// (but earns nothing).
#[test]
fn a_hybrid_seat_switches_to_decisions_after_its_rounds() {
    let c = config(&["agent", "hybrid:boomer:hard:4"], 10);
    let mut e = env(&c);
    let mut pick = PrngState::from_seed(2);
    let mut o = e.reset(7).unwrap();
    let hybrid = e
        .controls()
        .iter()
        .position(|c| matches!(c, Control::Hybrid(_, _, 4)))
        .unwrap();
    let mut hybrid_decisions = 0;
    while !o.done {
        if usize::from(o.seat) == hybrid {
            let round = e.state().unwrap().round_number;
            assert!(round > 4, "hybrid seat decided in round {round}");
            hybrid_decisions += 1;
        }
        let n = o.num_actions as u32;
        let a = if pick.roll_percent(25) {
            n - 1
        } else {
            pick.pick_one(n)
        };
        o = e.step(i64::from(a)).unwrap();
    }
    assert!(hybrid_decisions > 0, "the hybrid seat never decided");
    let out = o.outcome.unwrap();
    assert_eq!(out.rewards[hybrid], 0.0, "a hybrid seat gets no reward");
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

/// In a Time Limit match between two agents, the score reward adds up to each seat's final
/// score margin, the higher score wins, and the score features are appended to the globals.
#[test]
fn score_rewards_add_up_to_the_final_margin() {
    let mut c = config(&["agent", "agent"], 6);
    c.victory = "time_limit".into();
    c.score_reward = 1.0;
    c.score_globals = true;
    let mut e = env(&c);
    let mut o = e.reset(4).unwrap();
    let mut earned = [0.0f32; 2];
    while !o.done {
        let p = o.planes.as_ref().unwrap();
        assert_eq!(p.globals.len(), GLOBALS + SCORE_GLOBALS);
        earned[usize::from(o.seat)] += o.reward;
        o = e.step(-1).unwrap();
    }
    let out = o.outcome.unwrap();
    let winner = out.winner.expect("a Time Limit match has a winner");
    let s = &out.scores;
    assert!(
        s[usize::from(winner)] >= s[1 - usize::from(winner)],
        "{s:?}"
    );
    for i in 0..2 {
        let margin = (f32::from(s[i]) - f32::from(s[1 - i])) / 1000.0;
        let end = if usize::from(winner) == i { 1.0 } else { -1.0 };
        let total = earned[i] + out.rewards[i];
        assert!(
            (total - (margin + end)).abs() < 1e-4,
            "seat {i}: {total} vs {margin} + {end}"
        );
    }
}

/// With `score_potential`, the score reward is taken back at the end: each seat's return is
/// its win or loss alone.
#[test]
fn score_potential_returns_only_the_result() {
    let mut c = config(&["agent", "agent"], 6);
    c.victory = "time_limit".into();
    c.score_reward = 1.0;
    c.score_potential = true;
    let mut e = env(&c);
    let mut o = e.reset(4).unwrap();
    let mut earned = [0.0f32; 2];
    let mut guided = false;
    while !o.done {
        earned[usize::from(o.seat)] += o.reward;
        guided |= o.reward != 0.0;
        o = e.step(-1).unwrap();
    }
    assert!(guided, "the score reward still pays along the way");
    let out = o.outcome.unwrap();
    let winner = usize::from(out.winner.expect("a Time Limit match has a winner"));
    for (i, earned) in earned.iter().enumerate() {
        let end = if winner == i { 1.0 } else { -1.0 };
        let total = earned + out.rewards[i];
        assert!((total - end).abs() < 1e-4, "seat {i}: {total} vs {end}");
    }
}

/// With `income_reward` and `result_scale` 0, a seat earns its income once a turn and nothing
/// for the result: the first mover's earnings are its traced incomes, round by round.
#[test]
fn income_reward_pays_the_income_each_turn() {
    let mut c = config(&["agent", "agent"], 6);
    c.victory = "time_limit".into();
    c.income_reward = 1.0;
    c.result_scale = 0.0;
    let mut e = env(&c);
    let mut o = e.reset(4).unwrap();
    let mut earned = [0.0f32; 2];
    while !o.done {
        earned[usize::from(o.seat)] += o.reward;
        o = e.step(-1).unwrap();
    }
    let out = o.outcome.unwrap();
    assert!(out.winner.is_some(), "a Time Limit match has a winner");
    for i in 0..2 {
        assert_eq!(out.rewards[i], 0.0, "seat {i}: no result reward");
        assert!(earned[i] > 0.0, "seat {i} earned its income");
    }
    let first = usize::from(out.first);
    let traced: f32 = out
        .trace
        .iter()
        .filter(|r| usize::from(r.player) == first && r.round <= out.rounds)
        .map(|r| r.income as f32 / 1000.0)
        .sum();
    assert!(
        (earned[first] - traced).abs() < 1e-4,
        "{} vs {traced}",
        earned[first]
    );
}

/// With `survival_reward`, a loss pays −1 plus the share of the rounds survived; a win is
/// unchanged. A Time Limit loss lasts the whole match: −1 + 0.5.
#[test]
fn survival_reward_softens_a_late_loss() {
    let mut c = config(&["agent", "agent"], 6);
    c.victory = "time_limit".into();
    c.survival_reward = 0.5;
    let mut e = env(&c);
    let mut o = e.reset(4).unwrap();
    while !o.done {
        o = e.step(-1).unwrap();
    }
    let out = o.outcome.unwrap();
    assert_eq!(out.rounds, 6);
    let winner = usize::from(out.winner.expect("a Time Limit match has a winner"));
    for i in 0..2 {
        let end = if winner == i { 1.0 } else { -0.5 };
        assert!(
            (out.rewards[i] - end).abs() < 1e-4,
            "seat {i}: {} vs {end}",
            out.rewards[i]
        );
    }
}

/// With `draw_reward`, a draw at the round limit pays it to both seats.
#[test]
fn draw_reward_pays_a_draw() {
    let mut c = config(&["agent", "agent"], 3);
    c.victory = "conquest".into();
    c.draw_reward = -0.5;
    let mut e = env(&c);
    let mut o = e.reset(4).unwrap();
    while !o.done {
        o = e.step(-1).unwrap();
    }
    let out = o.outcome.unwrap();
    assert!(
        out.winner.is_none(),
        "ending every turn at once draws at the round limit"
    );
    for i in 0..2 {
        assert!(
            (out.rewards[i] + 0.5).abs() < 1e-4,
            "seat {i}: {}",
            out.rewards[i]
        );
    }
}

/// With `speed_reward`, a win pays 1 plus the share of the round limit left, and the loss the
/// share survived: an Agincourt conquest ends well inside 200 rounds.
#[test]
fn speed_reward_pays_a_fast_win_more() {
    let mut c = config(&["agent", "agent"], 200);
    c.maps = vec!["agincourt".into()];
    c.age = "castle".into();
    c.speed_reward = 0.5;
    c.survival_reward = 0.5;
    let mut e = env(&c);
    let mut o = e.reset(3).unwrap();
    while !o.done {
        o = e.step(-1).unwrap();
    }
    let out = o.outcome.unwrap();
    let winner = usize::from(out.winner.expect("the battle is won"));
    assert!(out.rounds < 200, "a conquest before the limit");
    let took = out.rounds as f32 / 200.0;
    for i in 0..2 {
        let end = if winner == i {
            1.0 + 0.5 * (1.0 - took)
        } else {
            -1.0 + 0.5 * took
        };
        assert!(
            (out.rewards[i] - end).abs() < 1e-4,
            "seat {i}: {} vs {end}",
            out.rewards[i]
        );
    }
    assert!(out.rewards[winner] > 1.0);
}

/// `reward_rounds` sets the pace of both bonuses apart from the round limit: the same battle
/// pays its winner 1 + 0.5 × (1 − rounds / 60), and survival is capped at the pace.
#[test]
fn reward_rounds_sets_the_bonus_pace() {
    let mut c = config(&["agent", "agent"], 300);
    c.maps = vec!["agincourt".into()];
    c.age = "castle".into();
    c.speed_reward = 0.5;
    c.survival_reward = 0.5;
    c.reward_rounds = 60;
    let mut e = env(&c);
    let mut o = e.reset(3).unwrap();
    while !o.done {
        o = e.step(-1).unwrap();
    }
    let out = o.outcome.unwrap();
    assert_eq!(out.map, "agincourt");
    let mut sides = out.positions.clone();
    sides.sort();
    assert_eq!(sides, vec![0, 1], "each army found on its side");
    let winner = usize::from(out.winner.expect("the battle is won"));
    let took = out.rounds.min(60) as f32 / 60.0;
    for i in 0..2 {
        let end = if winner == i {
            1.0 + 0.5 * (1.0 - took)
        } else {
            -1.0 + 0.5 * took
        };
        assert!(
            (out.rewards[i] - end).abs() < 1e-4,
            "seat {i}: {} vs {end}",
            out.rewards[i]
        );
    }
}

/// `agent_position` with the seats unshuffled starts the agent in that position and first to
/// move in every episode.
#[test]
fn agent_position_fixes_the_side() {
    let mut c = config(&["agent", "ai:ave:easy"], 2);
    c.maps = vec!["hastings".into()];
    c.age = "castle".into();
    c.shuffle_seats = false;
    c.agent_position = Some(0);
    let mut e = env(&c);
    for seed in 0..20 {
        let mut o = e.reset(seed).unwrap();
        assert_eq!(e.controls()[0], Control::Agent);
        while !o.done {
            o = e.step(-1).unwrap();
        }
        assert_eq!(o.outcome.unwrap().positions[0], 0, "seed {seed}");
    }
}

/// Heroes and civilization bonuses can be switched off; they are on by default.
#[test]
fn heroes_and_civ_specials_can_be_switched_off() {
    let mut c = config(&["agent", "ai:ave:easy"], 3);
    let mut e = env(&c);
    e.reset(2).unwrap();
    let on = &e.state().unwrap().config;
    assert!(on.heroes_enabled && on.civ_specials);
    c.heroes = false;
    c.civ_specials = false;
    let mut e = env(&c);
    e.reset(2).unwrap();
    let state = e.state().unwrap();
    assert!(!state.config.heroes_enabled && !state.config.civ_specials);
    assert!(
        state
            .units
            .values()
            .all(|u| !e.data().units[&u.kind].is_hero),
        "no hero starts"
    );
    let mut o = e.reset(5).unwrap();
    while !o.done {
        o = e.step(-1).unwrap();
    }
}

/// Mixed settings: each episode draws its victory, age, fog of war and blackmap, the match is
/// set up with them, and the mode features report them.
#[test]
fn mixed_settings_vary_and_are_observed() {
    let mut c = config(&["agent", "ai:ave:easy"], 3);
    c.victory = "conquest,time_limit".into();
    c.age = "dark,imperial".into();
    c.fog_of_war = "random".into();
    c.blackmap = "random".into();
    c.score_globals = true;
    c.mode_globals = true;
    let mut e = env(&c);
    let mut seen = std::collections::BTreeSet::new();
    for seed in 0..40 {
        let o = e.reset(seed).unwrap();
        let g = &o.planes.as_ref().unwrap().globals;
        assert_eq!(g.len(), GLOBALS + SCORE_GLOBALS + MODE_GLOBALS);
        let mode = &g[g.len() - MODE_GLOBALS..];
        let cfg = &e.state().unwrap().config;
        let time_limit = matches!(cfg.victory_condition, VictoryCondition::TimeLimit { .. });
        assert_eq!(mode[2] == 1.0, time_limit);
        assert_eq!(mode[0] == 1.0, !time_limit);
        assert_eq!(mode[3] == 1.0, cfg.fog_of_war);
        assert_eq!(mode[4] == 1.0, cfg.blackmap);
        assert!(mode[5] > 0.0 && mode[6] > 0.0);
        if !cfg.blackmap {
            let vis = &e.state().unwrap().visibility;
            assert!(
                vis.values()
                    .all(|v| v.tiles.iter().all(|t| *t != VisibilityState::Blackmap))
            );
        }
        seen.insert((
            time_limit,
            cfg.fog_of_war,
            cfg.blackmap,
            cfg.starting_age == Age::Imperial,
        ));
    }
    assert!(
        seen.len() >= 12,
        "only {} of 16 combinations in 40 episodes",
        seen.len()
    );
}

/// `/fog` and `/nofog` fix fog of war and blackmap for an entry; `map_weights` draws the
/// entries in proportion (a zero weight never), instead of in turn.
#[test]
fn map_entries_fix_fog_and_are_drawn_by_weight() {
    let mut c = config(&["agent", "ai:ave:easy"], 3);
    c.maps = vec!["agincourt@castle/fog".into(), "hastings@dark/nofog".into()];
    c.fog_of_war = "random".into();
    c.blackmap = "random".into();
    c.map_weights = vec![0.0, 1.0];
    let mut e = env(&c);
    for seed in 0..10 {
        e.reset(seed).unwrap();
        let st = e.state().unwrap();
        assert_eq!((st.map.height, st.config.starting_age), (20, Age::Dark));
        assert!(!st.config.fog_of_war && !st.config.blackmap);
    }
    c.map_weights = vec![3.0, 1.0];
    let mut e = env(&c);
    let mut agincourt = 0;
    for seed in 0..200 {
        e.reset(seed).unwrap();
        let st = e.state().unwrap();
        if st.config.starting_age == Age::Castle {
            agincourt += 1;
            assert!(st.config.fog_of_war && st.config.blackmap);
        }
    }
    assert!(
        (120..=180).contains(&agincourt),
        "{agincourt} of 200 from a 3:1 weight"
    );
    c.map_weights = vec![1.0];
    let data = Arc::new(GameData::load_test());
    assert!(Env::new(&c, data, Arc::new(AiData::shipped())).is_err());
}

/// `map_reward_rounds` paces each entry's speed and survival rewards: the same quick loss
/// earns more against a long pace than a short one.
#[test]
fn each_map_can_have_its_own_reward_pace() {
    let reward = |pace: u32| {
        let mut c = config(&["agent", "ai:attila:hard"], 100);
        c.maps = vec!["agincourt@imperial/nofog".into()];
        c.survival_reward = 0.5;
        c.speed_reward = 0.5;
        c.reward_rounds = 1000;
        c.map_reward_rounds = vec![pace];
        let mut v = VecEnv::new(&c, 1, 3, 1).unwrap();
        v.reset().unwrap();
        loop {
            let s = v.step(&[-1]).unwrap().remove(0);
            if let Some(out) = s.ended {
                return (out.rewards[0], out.winner, out.rounds);
            }
        }
    };
    let (short, w, rounds) = reward(5);
    let (long, w2, _) = reward(500);
    assert_eq!(w, w2, "the same seed plays the same match");
    assert!(w.is_some(), "a draw after {rounds} rounds tests nothing");
    if w == Some(0) {
        assert!(
            short < long,
            "a win paced at 5 rounds earns less after {rounds} rounds"
        );
    } else if w == Some(1) {
        assert!(
            short > long,
            "a loss paced at 5 rounds earns more after {rounds} rounds"
        );
    }
}

/// `map_max_rounds` sets each entry's round limit, and a time limit's: a conquest match on a
/// 4-round limit stops after round 4, and a time limit is decided at that entry's own limit.
#[test]
fn each_map_can_have_its_own_round_limit() {
    let mut c = config(&["agent", "ai:ave:easy"], 200);
    c.maps = vec!["arabia".into(), "arabia".into()];
    c.victory = "time_limit".into();
    c.map_max_rounds = vec![4, 0];
    c.obs_version = 2;
    let mut e = env(&c);
    for (seed, limit) in [(0u64, 4), (1, 200)] {
        e.reset(seed).unwrap();
        match e.state().unwrap().config.victory_condition {
            VictoryCondition::TimeLimit { rounds } => assert_eq!(rounds, limit),
            v => panic!("{v:?}"),
        }
    }
    c.victory = "conquest".into();
    let mut e = env(&c);
    let mut o = e.reset(0).unwrap();
    while !o.done {
        o = e.step(-1).unwrap();
    }
    assert_eq!(o.outcome.unwrap().rounds, 4);
    assert!(e.state().unwrap().round_number <= 5);
    c.map_max_rounds = vec![4];
    let data = Arc::new(GameData::load_test());
    assert!(Env::new(&c, data, Arc::new(AiData::shipped())).is_err());
}

/// `MAP@AGE` fixes that map's age; other maps draw theirs from `age`.
#[test]
fn a_map_can_fix_its_age() {
    let mut c = config(&["agent", "ai:ave:easy"], 3);
    c.maps = vec!["agincourt@imperial".into(), "random:continental:20".into()];
    c.age = "dark,feudal".into();
    let mut e = env(&c);
    for seed in 0..12 {
        e.reset(seed).unwrap();
        let st = e.state().unwrap();
        if st.map.width == 22 {
            assert_eq!(st.config.starting_age, Age::Imperial);
        } else {
            assert!(matches!(st.config.starting_age, Age::Dark | Age::Feudal));
        }
    }
}

/// Version 2 observations: the map's own size, bounded vocabularies, the unit table, ghosts of
/// enemies out of sight, and attack outcomes that match the battle that follows.
#[test]
fn version_2_observations_are_well_formed() {
    let mut c = config(&["agent", "ai:attila:hard"], 25);
    c.obs_version = 2;
    c.maps = vec!["agincourt@imperial".into(), "bastion".into()];
    let mut e = env(&c);
    let table = unit_table(e.data());
    assert!(table.iter().all(|r| r.len() == UNIT_TABLE_COLS));
    let mut pick = PrngState::from_seed(7);
    let (mut ghosts, mut attacks, mut kills_predicted) = (0, 0, 0);
    for seed in [1, 2] {
        let mut o = e.reset(seed).unwrap();
        let map = &e.state().unwrap().map;
        let (w, h) = (usize::from(map.width), usize::from(map.height));
        while !o.done {
            let p = o.planes.as_ref().unwrap();
            assert_eq!((p.width, p.height), (w, h));
            assert_eq!(p.cat.len(), CAT_PLANES_V2.len() * w * h);
            assert_eq!(p.num.len(), NUM_PLANES_V2.len() * w * h);
            for (k, &(_, vocab)) in CAT_PLANES_V2.iter().enumerate() {
                assert!(
                    p.cat[k * w * h..(k + 1) * w * h]
                        .iter()
                        .all(|&v| usize::from(v) < vocab)
                );
            }
            let remembered = NUM_PLANES_V2
                .iter()
                .position(|n| *n == "unit_remembered")
                .unwrap();
            ghosts += p.num[remembered * w * h..(remembered + 1) * w * h]
                .iter()
                .filter(|&&v| v > 0)
                .count();
            assert_eq!(o.action_floats.len(), o.num_actions * ACTION_FLOATS_V2);
            assert!(o.action_floats.iter().all(|f| f.is_finite()));
            // Prefer attacks, to check their predicted outcome against the real one.
            let attack =
                (0..o.num_actions).find(|&a| matches!(e.command(a), Some(Command::Attack { .. })));
            let a = match attack {
                Some(a) if pick.roll_percent(80) => a,
                _ if pick.roll_percent(30) => o.num_actions - 1,
                _ => pick.pick_one(o.num_actions as u32) as usize,
            };
            if let Some(Command::Attack { target, .. }) = e.command(a).cloned() {
                let f = &o.action_floats[a * ACTION_FLOATS_V2..(a + 1) * ACTION_FLOATS_V2];
                let killed = f[ACTION_FLOATS + 2] == 1.0;
                o = e.step(a as i64).unwrap();
                attacks += 1;
                if killed && !o.done {
                    kills_predicted += 1;
                    let gone = match target {
                        aok_engine::state::AttackTarget::Unit(u) => {
                            !e.state().unwrap().units.contains_key(&u)
                        }
                        aok_engine::state::AttackTarget::Building(b) => {
                            !e.state().unwrap().buildings.contains_key(&b)
                        }
                    };
                    assert!(gone, "a predicted kill left its target alive");
                }
            } else {
                o = e.step(a as i64).unwrap();
            }
        }
    }
    assert!(attacks > 5, "{attacks} attacks");
    assert!(kills_predicted > 0, "no attack was predicted to kill");
    assert!(ghosts > 0, "no ghost in two fogged games");
}

/// With shuffled seats the agent starts on either side of an asymmetric map and moves first or
/// second, each about half the time, and the two vary independently. On a set piece the side
/// follows the seat (`fixed_positions`) and the engine draws who moves first.
#[test]
fn shuffled_seats_vary_the_side_and_the_turn_order() {
    let mut c = config(&["agent", "ai:ave:easy"], 2);
    c.maps = vec!["hastings".into()];
    c.age = "castle".into();
    let mut counts = BTreeMap::new();
    for seed in 0..80u64 {
        let mut e = env(&c);
        let mut o = e.reset(seed).unwrap();
        let agent = e
            .controls()
            .iter()
            .position(|x| *x == Control::Agent)
            .unwrap();
        let first = e.state().unwrap().first_player.index() == agent;
        while !o.done {
            o = e.step(-1).unwrap();
        }
        let side = o.outcome.unwrap().positions[agent];
        *counts.entry((first, side)).or_insert(0) += 1;
    }
    assert_eq!(
        counts.len(),
        4,
        "every turn order and side combination: {counts:?}"
    );
    assert!(counts.values().all(|&n| n >= 10), "{counts:?}");
}

/// `PolicySeat` (the game's RL seats) sees what the environment's agent seat sees, decision for
/// decision, so a checkpoint plays in the game as it was rated.
#[test]
fn a_policy_seat_sees_what_the_agent_seat_sees() {
    let c = config(&["agent", "ai:ave:easy"], 6);
    let mut e = env(&c);
    let mut o = e.reset(5).unwrap();
    let settings = SeatSettings {
        obs_version: c.obs_version,
        obs_size: c.obs_size,
        max_rounds: c.max_rounds,
        max_commands_per_turn: c.max_commands_per_turn,
        extras: e.extras(),
    };
    let mut seat = PolicySeat::new(PlayerId(o.seat), settings, 5);
    let mut decisions = 0;
    while !o.done && decisions < 400 {
        let state = e.state().unwrap();
        let d = seat
            .decide(state, e.data())
            .expect("within the turn's commands");
        let (mine, theirs) = (&d.planes, o.planes.as_ref().unwrap());
        assert_eq!(mine.cat, theirs.cat, "decision {decisions}");
        assert_eq!(mine.num, theirs.num, "decision {decisions}");
        assert_eq!(mine.globals, theirs.globals, "decision {decisions}");
        assert_eq!(d.action_ints, o.action_ints, "decision {decisions}");
        assert_eq!(d.action_floats, o.action_floats, "decision {decisions}");
        let a = (decisions * 7 + 3) % o.num_actions;
        // On a copy: the seat learns what the engine refuses, the environment plays on.
        seat.apply(&mut state.clone(), e.data(), a).unwrap();
        o = e.step(a as i64).unwrap();
        decisions += 1;
    }
    assert!(decisions > 50, "only {decisions} decisions compared");
}

/// `snapshot` and `replay` carry an episode over a restart: a fresh environment, even with other
/// map weights, replays it to the same state, and both then play on identically (scripted AI
/// opponent, then self-play, with random options and the long-map round limit).
#[test]
fn an_episode_replays_from_its_snapshot() {
    for seats in [&["agent", "ai:attila:hard"][..], &["agent", "agent"][..]] {
        let mut c = config(seats, 150);
        c.obs_version = 2;
        c.maps = vec!["arabia".into(), "corner_kingdoms".into(), "bridge".into()];
        c.map_weights = vec![1.0, 1.0, 1.0];
        c.map_max_rounds = vec![0, 250, 0];
        c.victory = "conquest,wonder,time_limit".into();
        c.age = "dark,castle".into();
        c.fog_of_war = "random".into();
        c.blackmap = "random".into();
        c.random_options = "heroes,specials,garrison,fire,walls,wrap,convert".into();
        c.expert = None;
        let play = |e: &mut Env, o: &Observation, pick: &mut PrngState| {
            let n = o.num_actions as u32;
            let x = if pick.roll_percent(30) {
                n - 1
            } else {
                pick.pick_one(n)
            };
            e.step(i64::from(x)).unwrap()
        };
        let mut a = env(&c);
        let mut pick = PrngState::from_seed(7);
        // A seed whose match is still under way after 40 random decisions (random play loses fast).
        let mut o = 'found: {
            for seed in 0..50 {
                let mut o = a.reset(seed).unwrap();
                let mut steps = 0;
                while !o.done && steps < 40 {
                    o = play(&mut a, &o, &mut pick);
                    steps += 1;
                }
                if !o.done {
                    break 'found o;
                }
            }
            panic!("every match ended within 40 random decisions");
        };
        let snap = a.snapshot().expect("an episode under way");
        assert_eq!(snap.actions.len(), 40);
        c.map_weights = vec![5.0, 0.1, 3.0]; // the sampler moved on: the entry must not
        let mut b = env(&c);
        let mut ob = b.replay(&snap).unwrap();
        assert_eq!(a.state(), b.state());
        let mut pa = pick.clone();
        let mut pb = pick;
        for _ in 0..300 {
            assert_eq!(
                (o.seat, &o.action_ints, o.done),
                (ob.seat, &ob.action_ints, ob.done)
            );
            if o.done {
                break;
            }
            o = play(&mut a, &o, &mut pa);
            ob = play(&mut b, &ob, &mut pb);
        }
        assert_eq!(a.state(), b.state());
        let mut bad = snap.clone();
        bad.seed += 1;
        assert!(
            env(&c).replay(&bad).is_err(),
            "another match does not pass the check"
        );
    }
}

/// A queued start: when environment 0's episode ends, its next one is the snapshot's position
/// (same round and decision count), not a new match; used once.
#[test]
fn a_queued_start_replays_a_position_after_the_episode_ends() {
    let c = config(&["agent", "ai:ave:hard"], 6);
    let mut v = VecEnv::new(&c, 1, 11, 1).unwrap();
    let mut steps = v.reset().unwrap();
    let mut pick = PrngState::from_seed(4);
    let mut act = |s: &Step| {
        let n = s.obs.num_actions as u32;
        i64::from(if pick.roll_percent(30) {
            n - 1
        } else {
            pick.pick_one(n)
        })
    };
    // Play into the game and take a snapshot.
    for _ in 0..40 {
        let a = act(&steps[0]);
        steps = v.step(&[a]).unwrap();
    }
    let snap = v.snapshot()[0].clone().expect("an episode in progress");
    let round = v.env(0).unwrap().state().unwrap().round_number;
    v.queue_start(0, snap.clone()).unwrap();
    assert!(v.has_start(0));
    // Play on to the end of this episode: the next one starts at the snapshot.
    loop {
        let a = act(&steps[0]);
        steps = v.step(&[a]).unwrap();
        if steps[0].ended.is_some() {
            break;
        }
    }
    assert!(!v.has_start(0), "used once");
    assert_eq!(v.start_failures, 0);
    let now = v.env(0).unwrap().snapshot().unwrap();
    assert_eq!(
        now.check, snap.check,
        "the new episode is the snapshot's position"
    );
    assert_eq!(v.env(0).unwrap().state().unwrap().round_number, round);
}

/// Wait commands are filtered out of RL observations (`EndTurn` already ends idle units' turns).
#[test]
fn wait_is_never_offered_as_an_action() {
    let c = config(&["agent", "agent"], 6);
    let mut e = env(&c);
    let mut o = e.reset(19).unwrap();
    for _ in 0..30 {
        for k in 0..o.num_actions {
            assert_ne!(
                o.action_ints[k * ACTION_INTS],
                19,
                "Command::Wait must not appear in legal actions"
            );
            assert!(!matches!(e.command(k), Some(Command::Wait { .. })));
        }
        let end_turn = (o.num_actions - 1) as i64;
        o = e.step(end_turn).unwrap();
        if o.done {
            break;
        }
    }
}

/// A snapshot replays identically even after adaptive marginal sampling weights change.
#[test]
fn snapshot_replays_across_changed_marginal_weights() {
    let mut c1 = config(&["agent", "agent"], 40);
    c1.maps = vec!["high_pass".into(), "archipelago_small".into()];
    c1.map_weights = vec![0.8, 0.2];
    c1.age = "dark,feudal,castle,imperial".into();
    c1.age_weights = vec![0.7, 0.1, 0.1, 0.1];
    c1.victory = "conquest,wonder,time_limit".into();
    c1.victory_weights = vec![0.7, 0.2, 0.1];
    c1.fog_of_war = "random".into();
    c1.fog_prob = Some(0.9);
    c1.blackmap = "off".into();
    c1.random_options = "heroes,specials".into();
    c1.heroes_prob = Some(0.9);
    c1.specials_prob = Some(0.1);

    let mut e1 = env(&c1);
    let mut o = e1.reset(77).unwrap();
    for _ in 0..10 {
        let a = (o.num_actions - 1) as i64;
        o = e1.step(a).unwrap();
    }
    let snap = e1.snapshot().expect("episode in progress");

    // Flip every single marginal weight aggressively and replay the snapshot.
    let mut c2 = c1.clone();
    c2.map_weights = vec![0.1, 0.9];
    c2.age_weights = vec![0.05, 0.05, 0.1, 0.8];
    c2.victory_weights = vec![0.05, 0.15, 0.8];
    c2.fog_prob = Some(0.05);
    c2.heroes_prob = Some(0.05);
    c2.specials_prob = Some(0.95);
    let mut e2 = env(&c2);
    let o2 = e2.replay(&snap).expect("replay must succeed despite weight change");
    assert_eq!(o2.seat, o.seat);
    assert_eq!(e2.snapshot().unwrap().check, snap.check);
}

/// Uncapped Conquest plays past `max_rounds` and ends via territory-coverage deadlock when fixed.
#[test]
fn uncapped_conquest_triggers_territory_deadlock_past_max_rounds() {
    let mut c = config(&["agent", "agent"], 40);
    c.maps = vec!["high_pass".into()];
    c.victory = "conquest".into();
    c.uncapped_modes = true;
    c.deadlock_rounds = 15;
    c.expert = None;
    let mut e = env(&c);
    let mut o = e.reset(123).unwrap();
    while !o.done {
        // Both sides immediately EndTurn: territory stays fixed -> deadlock at round 80 + 15 = 95!
        let end_turn = (o.num_actions - 1) as i64;
        o = e.step(end_turn).unwrap();
    }
    let out = o.outcome.unwrap();
    assert_eq!(out.winner, None, "deadlock must end as a draw");
    assert!(
        out.rounds > 40 && out.rounds <= 100,
        "expected uncapped deadlock around round 95, got {}",
        out.rounds
    );
}

/// Fog-honest search cloning strips all hidden enemy state (units, buildings, resources, techs,
/// pending research, age, wonder timers, enemy visibility, PRNG) and disables `critic_full`:
/// mutating hidden enemy state in Fog yields a bit-for-bit identical search clone and rollout
/// observations, and round rollover does not falsely eliminate enemies hidden in fog.
#[test]
fn fog_honest_search_clone_has_zero_leakage() {
    use aok_engine::data::building::BuildingKind;
    use aok_engine::data::{AgeSet, ResourceCost, TechId, UnitKind};
    use aok_engine::state::{
        BuildingInstance, PendingKind, PendingResearch, UnitInstance, WonderTimer,
    };

    let mut c = config(&["agent", "ai:ave:hard"], 60);
    c.maps = vec!["arabia".into()];
    c.fog_of_war = "on".into();
    c.blackmap = "on".into();
    c.obs_version = 2;
    c.critic_full = true;
    c.score_globals = true;
    c.mode_globals = true;
    c.option_globals = true;
    c.shuffle_seats = false;
    c.expert = None;

    let mut e = env(&c);
    let o0 = e.reset(42).unwrap();
    let me = PlayerId(o0.seat);
    let enemy = PlayerId(1 - o0.seat);

    let mut c1 = e.clone_for_search(true).unwrap();
    assert!(!c1.critic_full(), "fog-honest clone must disable critic_full");
    assert_ne!(
        c1.state().unwrap().prng,
        e.state().unwrap().prng,
        "fog-honest clone must reseed PRNG"
    );
    // On arabia turn 1, enemy is completely in fog -> zero enemy units/buildings in belief clone.
    assert!(
        c1.state().unwrap().units.values().all(|u| u.owner == me),
        "hidden enemy units must be stripped"
    );
    assert!(
        c1.state()
            .unwrap()
            .buildings
            .values()
            .all(|b| b.owner == me),
        "un-scouted enemy buildings must be stripped"
    );
    assert_eq!(c1.state().unwrap().player(enemy).food, 0);
    assert_eq!(c1.state().unwrap().player(enemy).gold, 0);
    assert!(c1.state().unwrap().player(enemy).pending_research.is_none());
    assert!(c1.state().unwrap().wonder_timers.is_empty());

    // Heavily mutate hidden enemy state in the real environment (units, buildings, wonder timer,
    // resources, age, techs including Spies, pending research, enemy visibility, PRNG).
    {
        let st = e.state_mut().unwrap();
        let my_team = st.team_of(me);
        let enemy_team = st.team_of(enemy);
        let my_vis = st.visibility[&my_team].clone();
        // Find a hidden tile (not visible to `me`) without a unit or building.
        let hidden_tile = (0..st.map.height)
            .flat_map(|y| (0..st.map.width).map(move |x| aok_engine::data::map::TilePos::new(x, y)))
            .find(|&p| {
                my_vis.get(&st.map, p) != VisibilityState::Visible
                    && !st.map.units.contains_key(&p)
                    && !st.map.buildings.contains_key(&p)
            })
            .expect("a hidden tile on arabia");

        // Spawn a hidden enemy Knight and a hidden enemy Wonder + WonderTimer.
        let uid = st.alloc_unit_id();
        st.units.insert(
            uid,
            UnitInstance {
                id: uid,
                kind: UnitKind::Knights,
                owner: enemy,
                hp: 100,
                pos: Some(hidden_tile),
                age_bits: AgeSet::EMPTY,
                battles_entered: 0,
                has_moved: false,
                has_acted: false,
                move_points: 8,
                is_newly_trained: false,
                carried_relic: false,
                transport_passengers: Vec::new(),
                embarked_in: None,
                stat_mod: None,
            },
        );
        st.map.units.insert(hidden_tile, uid);

        let bid = st.alloc_building_id();
        st.buildings.insert(
            bid,
            BuildingInstance {
                id: bid,
                kind: BuildingKind::Wonder,
                owner: enemy,
                pos: hidden_tile,
                hp: 100,
                is_complete: true,
                is_active: true,
                anchor_id: None,
                wall_level: 0,
                has_relic: false,
                has_fired: false,
                placed_this_turn: false,
                market_offer: None,
                idle: false,
            },
        );
        st.map.buildings.insert(hidden_tile, bid);
        st.wonder_timers.insert(
            enemy,
            WonderTimer {
                owner: enemy,
                building_id: bid,
                rounds_required: 15,
                rounds_elapsed: 10,
            },
        );

        let q = &mut st.players[enemy.index()];
        q.food = 99_999;
        q.gold = 88_888;
        q.age = Age::Imperial;
        q.researched_techs.insert(TechId::Spies);
        q.researched_techs.insert(TechId::Loom);
        q.pending_research = Some(PendingResearch {
            kind: PendingKind::AgeAdvance,
            ready_after: st.round_number,
            paid: ResourceCost {
                food: 500,
                gold: 500,
            },
        });
        q.damage_to_units = 777;
        q.ruins_explored = 4;

        // Mutate enemy team's visibility map and game PRNG.
        if let Some(ev) = st.visibility.get_mut(&enemy_team) {
            for t in ev.tiles.iter_mut().take(16) {
                *t = VisibilityState::Visible;
            }
        }
        st.prng = PrngState::from_seed(0xDEAD_BEEF_CAFE_BABE);
    }

    let mut c2 = e.clone_for_search(true).unwrap();
    assert_eq!(
        c1.state(),
        c2.state(),
        "mutating hidden enemy state in fog must not change the fog-honest search clone"
    );

    // Step both clones through EndTurn + opponent reply EndTurn back to our next turn:
    // verify no false Conquest elimination, no `critic_planes` (`full_cat`), and identical obs.
    let end_turn = (o0.num_actions - 1) as i64;
    let r1 = c1.step(end_turn).unwrap();
    let r2 = c2.step(end_turn).unwrap();
    assert!(!r1.done && !r2.done, "must not falsely eliminate enemy in fog");
    assert_eq!(r1.seat, enemy.0);
    assert!(r1.critic_planes.is_none() && r2.critic_planes.is_none());

    let reply_end = (r1.num_actions - 1) as i64;
    let n1 = c1.step(reply_end).unwrap();
    let n2 = c2.step(reply_end).unwrap();
    assert!(!n1.done && !n2.done, "must survive round rollover with enemy in fog");
    assert_eq!(n1.seat, me.0);
    assert!(n1.critic_planes.is_none() && n2.critic_planes.is_none());
    let (p1, p2) = (n1.planes.unwrap(), n2.planes.unwrap());
    assert_eq!(p1.cat, p2.cat);
    assert_eq!(p1.num, p2.num);
    assert_eq!(p1.globals, p2.globals);
    assert_eq!(n1.action_ints, n2.action_ints);
    assert_eq!(n1.action_floats, n2.action_floats);
}

/// Even with Fog Off, `clone_for_search` reseeds `state.prng` so lookahead never peeks at real
/// combat RNG rolls, while keeping `critic_full = true`.
#[test]
fn clear_fog_search_clone_reseeds_prng_and_keeps_critic_full() {
    let mut c = config(&["agent", "ai:ave:hard"], 30);
    c.maps = vec!["agincourt@castle".into()];
    c.fog_of_war = "off".into();
    c.blackmap = "off".into();
    c.obs_version = 2;
    c.shuffle_seats = false;
    c.expert = None;

    let mut e = env(&c);
    let o0 = e.reset(7).unwrap();
    let mut clone = e.clone_for_search(true).unwrap();
    assert!(clone.critic_full());
    assert_ne!(
        clone.state().unwrap().prng,
        e.state().unwrap().prng,
        "Clear-Fog clone must still reseed PRNG"
    );
    let next = clone.step((o0.num_actions - 1) as i64).unwrap();
    assert!(!next.done);
    assert!(next.critic_planes.is_some());
}

/// `PolicySeat::export_search_state` produces a fog-honest JSON payload that `VecEnv::from_search_state_json`
/// turns into multi-branch search clones with distinct fresh PRNGs and zero hidden enemy entities.
#[test]
fn policy_seat_export_search_state_roundtrips_fog_honestly() {
    let mut c = config(&["agent", "ai:ave:hard"], 40);
    c.maps = vec!["arabia".into()];
    c.fog_of_war = "on".into();
    c.blackmap = "on".into();
    c.obs_version = 2;
    c.score_globals = true;
    c.mode_globals = true;
    c.option_globals = true;
    c.shuffle_seats = false;
    c.expert = None;

    let mut e = env(&c);
    let o0 = e.reset(15).unwrap();
    let settings = SeatSettings {
        obs_version: c.obs_version,
        obs_size: c.obs_size,
        max_rounds: c.max_rounds,
        max_commands_per_turn: c.max_commands_per_turn,
        extras: e.extras(),
    };
    let mut seat = PolicySeat::new(PlayerId(o0.seat), settings, 15);
    let d = seat.decide(e.state().unwrap(), e.data()).unwrap();
    assert_eq!(d.num_actions, o0.num_actions);

    let payload = seat.export_search_state(e.state().unwrap(), e.data());
    let mut senv = VecEnv::from_search_state_bytes(&payload, 4, 2, true).unwrap();
    assert_eq!(senv.len(), 4);
    let real_prng = e.state().unwrap().prng;
    for i in 0..4 {
        let env_i = senv.env(i).unwrap();
        assert!(!env_i.critic_full());
        assert_ne!(env_i.state().unwrap().prng, real_prng);
        assert!(
            env_i
                .state()
                .unwrap()
                .units
                .values()
                .all(|u| u.owner == PlayerId(o0.seat))
        );
    }
    assert_ne!(
        senv.env(0).unwrap().state().unwrap().prng,
        senv.env(1).unwrap().state().unwrap().prng,
        "each search branch should get its own fresh PRNG"
    );
    let end_turn = Some((o0.num_actions - 1) as i64);
    let stepped = senv.step_active(&[end_turn; 4]).unwrap();
    for s in stepped {
        let st = s.unwrap();
        assert!(!st.obs.done);
        assert!(st.obs.critic_planes.is_none());
    }
}
