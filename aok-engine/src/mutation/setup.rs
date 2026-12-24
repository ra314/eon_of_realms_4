//! Match setup (REQUIREMENTS.md §3.3, §13.2, ARCHITECTURE.md §23.2): the seed state of a match.

use super::economy::refresh_markets;
use super::mission::{check_objectives, setup_mission};
use super::turn::start_of_turn;
use super::world::teams_with_a_town;
use crate::data::building::BuildingKind;
use crate::data::map::{MapFile, MapObjectKind, TilePos};
use crate::data::{Age, AgeSet, Experiment, GameData, UnitKind};
use crate::events::GameEvent;
use crate::state::game_state::SetupError;
use crate::state::{BuildingInstance, GameState, HoldOutRule, MatchConfig, PlayerId, UnitInstance};
use crate::systems::building::anchor_for;
use crate::systems::movement::effective_speed;

/// The unit on a `Hero` start tile when heroes are off, or in a campaign mission (REQUIREMENTS.md
/// §13.2; `ROM Findings/T9.md` #16): promoted to the starting age like any placed unit.
pub const BASIC_UNIT: UnitKind = UnitKind::Militia;

/// Builds the state a match starts from: players on their start positions with their starting
/// objects, earlier ages' techs granted, and the first player's turn started. Start positions
/// are drawn with the game PRNG before any other draw.
pub fn setup_match(
    config: MatchConfig,
    map: &MapFile,
    data: &GameData,
) -> Result<(GameState, Vec<GameEvent>), SetupError> {
    let mut state = GameState::new(config, map, data)?;
    let mut events = Vec::new();
    let positions = assign_positions(&mut state, map);
    state.hold_out = map.hold_out.and_then(|h| {
        let i = positions.iter().position(|&p| p == h.position)?;
        Some(HoldOutRule {
            player: PlayerId(i as u8),
            rounds: h.rounds,
        })
    });

    let starting_age = state.config.starting_age;
    let earlier: Vec<_> = data
        .techs
        .values()
        .filter(|t| t.min_age < starting_age)
        .map(|t| t.id)
        .collect();
    let heroes = state.config.heroes_enabled
        && !matches!(state.config.mode, crate::state::MatchMode::Campaign { .. });

    for (i, &pos_index) in positions.iter().enumerate() {
        let player = PlayerId(i as u8);
        state.players[i]
            .researched_techs
            .extend(earlier.iter().cloned());
        let civ = state.players[i].civ;
        for obj in &map.starting_positions[pos_index].objects {
            match &obj.kind {
                MapObjectKind::Building(kind) => {
                    place_building(&mut state, data, player, *kind, obj.pos);
                    let id = state.building_at(obj.pos).map(|b| b.id);
                    if let Some(b) = id.and_then(|id| state.building_mut(id)) {
                        b.idle = map.idle_buildings;
                        if map.unfinished.contains(&obj.pos) {
                            b.is_complete = false;
                            b.hp = 50;
                        }
                    }
                }
                MapObjectKind::Unit(kind) => place_unit(&mut state, data, player, *kind, obj.pos),
                MapObjectKind::Hero => {
                    let kind = if heroes {
                        data.civs[&civ].hero_unit
                    } else {
                        BASIC_UNIT
                    };
                    place_unit(&mut state, data, player, kind, obj.pos);
                }
            }
        }
    }
    // Markets placed by the map get their first offer.
    for i in 0..state.players.len() {
        refresh_markets(&mut state, data, PlayerId(i as u8));
    }
    setup_mission(&mut state, data);
    // Who moves first: as configured, else player 1, but drawn on a map with fixed positions so
    // a fixed side does not also fix the turn order (REQUIREMENTS.md §13.2).
    let players = state.players.len();
    let first = state
        .config
        .first_player
        .filter(|p| p.index() < players)
        .unwrap_or_else(|| {
            if map.fixed_positions {
                PlayerId(state.prng.pick_one(players as u32) as u8)
            } else {
                PlayerId(0)
            }
        });
    state.first_player = first;
    state.active_player = first;
    start_of_turn(&mut state, data, first, &mut events);
    check_objectives(&mut state, data, &mut events);
    super::script::drive(&mut state, data, &mut events);
    Ok((state, events))
}

/// Switches on the rule that the last team with a working Town Center or a Villager wins
/// (REQUIREMENTS.md §13.6), in every victory condition. Call on a new match's seed state. It
/// stays off where a team starts with neither (the battle maps), and in missions won by goals.
pub fn use_last_town(state: &mut GameState) {
    let by_goals = state.config.mission.as_ref().is_some_and(|m| m.has_goals());
    let standing = teams_with_a_town(state);
    if !by_goals
        && state
            .players
            .iter()
            .all(|p| standing.contains(&state.team_of(p.id)))
    {
        state.config.experiments.insert(Experiment::LastTown);
    }
}

/// Which start position each player takes (REQUIREMENTS.md §13.2, DIVERGENCE §18 #22).
fn assign_positions(state: &mut GameState, map: &MapFile) -> Vec<usize> {
    let players = state.players.len();
    let count = map.starting_positions.len();
    if state.config.mode.is_campaign() || state.config.mission.is_some() || map.fixed_positions {
        return (0..players).collect();
    }
    let chosen: Vec<Option<usize>> = state
        .config
        .player_configs
        .iter()
        .map(|pc| pc.start_position.map(usize::from))
        .collect();
    if chosen.iter().any(Option::is_some) {
        return chosen_positions(state, map, &chosen);
    }
    if players == 2 && count == 4 {
        let pairs: Vec<(usize, usize)> = map.opposite_pairings().into_iter().flatten().collect();
        let (a, b) = pairs[state.prng.pick_one(pairs.len() as u32) as usize];
        return if state.prng.pick_one(2) == 0 {
            vec![a, b]
        } else {
            vec![b, a]
        };
    }
    // Partial Fisher–Yates: a random set of positions, one per player, in random order.
    let mut order: Vec<usize> = (0..count).collect();
    for i in 0..players {
        let j = i + state.prng.pick_one((count - i) as u32) as usize;
        order.swap(i, j);
    }
    order.truncate(players);
    order
}

/// Positions when some players chose theirs (`PlayerConfig::start_position`, validated by
/// `GameState::new`). In a 1v1 on four positions the other player takes one opposite the chosen
/// one; otherwise each player without a choice draws from the positions left, in seat order.
fn chosen_positions(state: &mut GameState, map: &MapFile, chosen: &[Option<usize>]) -> Vec<usize> {
    let count = map.starting_positions.len();
    if let [Some(a), None] | [None, Some(a)] = *chosen
        && count == 4
    {
        let partners: Vec<usize> = map
            .opposite_pairings()
            .into_iter()
            .flatten()
            .filter_map(|(x, y)| (x == a).then_some(y).or((y == a).then_some(x)))
            .collect();
        let b = partners[state.prng.pick_one(partners.len() as u32) as usize];
        return if chosen[0].is_some() {
            vec![a, b]
        } else {
            vec![b, a]
        };
    }
    let mut free: Vec<usize> = (0..count).filter(|p| !chosen.contains(&Some(*p))).collect();
    chosen
        .iter()
        .map(|c| c.unwrap_or_else(|| free.remove(state.prng.pick_one(free.len() as u32) as usize)))
        .collect()
}

/// A starting unit: full HP, able to act on its owner's first turn, promoted to the starting age
/// one age at a time (REQUIREMENTS.md §3.3).
pub fn place_unit(
    state: &mut GameState,
    data: &GameData,
    owner: PlayerId,
    kind: UnitKind,
    pos: TilePos,
) {
    let mut kind = kind;
    let mut age_bits: AgeSet = data.units[&kind].ages;
    let mut age = Age::Dark;
    while let Some(next) = age.next().filter(|n| *n <= state.config.starting_age) {
        let rec = &data.units[&kind];
        if let Some(p) = rec
            .promoted_unit
            .as_ref()
            .filter(|_| rec.ages.contains(age) && !rec.ages.contains(next))
        {
            kind = *p;
            age_bits = age_bits
                .iter()
                .chain(data.units[&kind].ages.iter())
                .collect();
        }
        age = next;
    }
    let id = state.alloc_unit_id();
    let mut unit = UnitInstance {
        id,
        kind,
        owner,
        hp: 100,
        pos: Some(pos),
        age_bits,
        battles_entered: 0,
        has_moved: false,
        has_acted: false,
        move_points: 0,
        is_newly_trained: false,
        carried_relic: false,
        transport_passengers: Vec::new(),
        embarked_in: None,
        stat_mod: None,
    };
    unit.move_points = effective_speed(state, data, &unit);
    state.set_unit_tile(pos, Some(id));
    state.insert_unit(unit);
}

/// A starting building: completed and active at 100 HP, anchored to the own TC (town buildings)
/// or Mill (Farms) beside it.
pub fn place_building(
    state: &mut GameState,
    data: &GameData,
    owner: PlayerId,
    kind: BuildingKind,
    pos: TilePos,
) {
    let rec = &data.buildings[&kind];
    let anchor_id = anchor_for(state, data, owner, kind, pos);
    let id = state.alloc_building_id();
    for tile in state.map.footprint(pos, rec.footprint) {
        state.set_building_tile(tile, Some(id));
    }
    state.insert_building(BuildingInstance {
        id,
        kind,
        owner,
        hp: 100,
        pos,
        has_relic: false,
        market_offer: None,
        anchor_id,
        is_complete: true,
        placed_this_turn: false,
        is_active: true,
        has_fired: false,
        wall_level: 0,
        idle: false,
    });
}
