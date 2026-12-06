//! After a load the DS AIs rebuild their memory by playing along the log (`ai::catch_up`), so a
//! loaded match plays on exactly as if it had never stopped.

mod common;

use aok_engine::ai::{AiData, AiPlayer, catch_up};
use aok_engine::command::Command;
use aok_engine::data::CivId;
use aok_engine::mutation::{apply_command, setup_match};
use aok_engine::replay::GameSession;
use aok_engine::state::{AiPersonality, Difficulty, GameState, PlayerId};
use common::*;
use std::collections::BTreeMap;
use std::sync::LazyLock;

static AI: LazyLock<AiData> = LazyLock::new(AiData::shipped);

fn ais(state: &GameState) -> BTreeMap<PlayerId, AiPlayer> {
    (0..state.players.len())
        .map(|i| PlayerId(i as u8))
        .filter_map(|p| AiPlayer::for_seat(state, p, &AI).map(|a| (p, a)))
        .collect()
}

/// The next command of the AI to act, applied (or refused) as the frontend does.
fn step(state: &mut GameState, ais: &mut BTreeMap<PlayerId, AiPlayer>) -> Command {
    let ai = ais
        .get_mut(&state.active_player)
        .expect("every seat is an AI");
    let c = ai.next_command(state, data());
    if apply_command(state, data(), &c).is_err() {
        ai.refused(state, data(), &c);
    }
    c
}

#[test]
fn a_loaded_ds_ai_plays_on_as_if_it_had_never_stopped() {
    let mut cfg = config(&[CivId::Franks, CivId::Britons]);
    cfg.map_id = None;
    for (pc, p, d) in [
        (0, AiPersonality::DsAttila, Difficulty::Easy),
        (1, AiPersonality::DsTurtle, Difficulty::Hard),
    ] {
        let pc = &mut cfg.player_configs[pc];
        pc.is_ai = true;
        pc.personality = Some(p);
        pc.difficulty = Some(d);
    }
    let (state, _) = setup_match(cfg, &load_map("arabia"), data()).unwrap();
    let mut session = GameSession::new(state, None);
    let mut live = ais(&session.state);
    while session.state.round_number < 14 && session.state.outcome.is_none() {
        let p = session.state.active_player;
        let ai = live.get_mut(&p).unwrap();
        let c = ai.next_command(&session.state, data());
        if session.submit(data(), c.clone()).is_err() {
            ai.refused(&session.state, data(), &c);
        }
    }
    assert!(
        session.state.outcome.is_none(),
        "the match ended too soon to test"
    );

    // The load: fresh AIs, caught up on the log.
    let mut loaded = ais(&session.state);
    assert_eq!(
        catch_up(&mut loaded, &session.log, data()),
        Vec::<PlayerId>::new()
    );
    let mut fresh = ais(&session.state);

    let (mut a, mut b, mut c) = (session.state.clone(), session.state.clone(), session.state);
    let mut fresh_differs = false;
    for i in 0..3000 {
        if a.outcome.is_some() {
            break;
        }
        let x = step(&mut a, &mut live);
        let y = step(&mut b, &mut loaded);
        assert_eq!(x, y, "command {i} after the load");
        if !fresh_differs {
            let z = step(&mut c, &mut fresh);
            fresh_differs = z != x;
        }
    }
    // Without the catch-up the AI would have played differently.
    assert!(
        fresh_differs,
        "the test does not tell a caught-up AI from a fresh one"
    );
}
