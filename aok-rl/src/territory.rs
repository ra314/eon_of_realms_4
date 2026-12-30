//! Multi-source weighted Dijkstra territorial & resource-control potential Φ(s) ∈ [-1, +1].
//!
//! Designed as a smooth, zero-sum potential-based reward shaping (PBRS) signal that captures
//! forward economic expansion, chokepoint denial, and defensive Zone of Control (ZoC):
//! - Runs multi-source weighted Dijkstra from each team's buildings and units across passable land
//!   using `terrain.ron` `speed_cost` (impassable Ocean/River/Chasm are walls).
//! - Enemy buildings impose both a direct siege cost when stepping onto their tile AND an
//!   HP-scaled pass-by Zone of Control (ZoC) friction aura on nearby tiles (Manhattan radius 2
//!   by default for Mills/Mines/Farms/Units; Manhattan radius 3 for Castles, Town Centers,
//!   Towers, and town buildings — matching AoK DS range-3 structures).
//! - Combines smooth Voronoi resource control (`sigmoid((d_opp - d_self) / τ)`) with active
//!   economic exploitation (`TownCenter`, `Mill`, `Farm`, `Mine`) weighted by game-accurate tile
//!   value (`GoldDeposit=6`, `Wheat=5`, `Plains` cardinally adjacent to `Wheat` [Farm slot]=`2`,
//!   other buildable land=`0.4`, unbuildable passable land=`0.2`).
//! - Returns `Score(my_team) - max_{enemy_team} Score(enemy_team)` ∈ [-1, +1].

use aok_engine::data::building::{BuildingCategory, BuildingKind};
use aok_engine::data::map::{ResourceTileKind, TilePos};
use aok_engine::data::GameData;
use aok_engine::state::{GameState, PlayerId, TeamId};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

const ALPHA: f32 = 0.50;
const TAU: f32 = 6.0;
const UNIT_TILE_BLOCK: f32 = 5.0;
const MAX_ZOC_PENALTY: f32 = 24.0;
const INF: f32 = 1.0e6;

#[inline]
fn is_eco_building(kind: BuildingKind) -> bool {
    matches!(
        kind,
        BuildingKind::TownCenter | BuildingKind::Mill | BuildingKind::Farm | BuildingKind::Mine
    )
}

#[inline]
fn source_dist(kind: BuildingKind) -> f32 {
    match kind {
        BuildingKind::TownCenter => 0.0,
        BuildingKind::Barracks
        | BuildingKind::Stable
        | BuildingKind::ArcheryRange
        | BuildingKind::Castle
        | BuildingKind::SiegeWorkshop => 1.0,
        BuildingKind::Mill | BuildingKind::Mine => 2.0,
        _ => 3.0,
    }
}

#[inline]
fn building_tile_block(kind: BuildingKind, hp_frac: f32) -> f32 {
    match kind {
        BuildingKind::Castle | BuildingKind::TownCenter | BuildingKind::Tower => {
            18.0 + 26.0 * hp_frac
        }
        BuildingKind::Barracks
        | BuildingKind::Stable
        | BuildingKind::ArcheryRange
        | BuildingKind::SiegeWorkshop => 14.0 + 22.0 * hp_frac,
        BuildingKind::Mill | BuildingKind::Mine => 12.0 + 20.0 * hp_frac,
        _ => 8.0 + 14.0 * hp_frac,
    }
}

/// Returns `(radius, [d=1, d=2, d=3])` ZoC pass-by penalties before HP scaling.
/// Default ZoC radius is 2 (Mill/Mine/Farm/Port/Units); radius 3 is reserved for Castle,
/// TownCenter, Tower, and town buildings (`is_town_building`).
#[inline]
fn building_zoc_profile(kind: BuildingKind, is_town_building: bool) -> (i32, [f32; 3]) {
    match kind {
        BuildingKind::Castle | BuildingKind::TownCenter | BuildingKind::Tower => {
            (3, [10.0, 5.0, 2.5])
        }
        BuildingKind::Barracks
        | BuildingKind::Stable
        | BuildingKind::ArcheryRange
        | BuildingKind::SiegeWorkshop => (3, [7.0, 3.5, 1.5]),
        _ if is_town_building => (3, [5.0, 2.5, 1.0]),
        BuildingKind::Mill | BuildingKind::Mine => (2, [5.0, 2.5, 0.0]),
        _ => (2, [2.0, 1.0, 0.0]),
    }
}

/// Stamps Manhattan-distance ZoC around a 1×1 or 2×2 entity footprint without double-counting
/// tiles within the same entity.
fn stamp_zoc(
    map: &aok_engine::state::MapState,
    speed: &[f32],
    zoc_team: &mut [f32],
    footprint: &[TilePos],
    radius: i32,
    ring_costs: [f32; 3],
    hp_scale: f32,
) {
    if footprint.is_empty() || radius <= 0 {
        return;
    }
    if footprint.len() == 1 {
        let anchor = footprint[0];
        for dy in -radius..=radius {
            let rem = radius - dy.abs();
            for dx in -rem..=rem {
                let d = (dx.abs() + dy.abs()) as usize;
                if d == 0 || d > 3 {
                    continue;
                }
                let cost = ring_costs[d - 1] * hp_scale;
                if cost <= 0.0 {
                    continue;
                }
                if let Some(np) = map.offset(anchor, dx, dy) {
                    let nidx = map.index(np);
                    if speed[nidx] > 0.0 {
                        zoc_team[nidx] += cost;
                    }
                }
            }
        }
        return;
    }
    // 2×2 footprint: iterate over bounding box around anchor and take min Manhattan dist to footprint.
    let anchor = footprint[0];
    let pad = radius + 1;
    for dy in -pad..=pad {
        for dx in -pad..=pad {
            let Some(np) = map.offset(anchor, dx, dy) else {
                continue;
            };
            let nidx = map.index(np);
            if speed[nidx] <= 0.0 {
                continue;
            }
            let min_d = footprint
                .iter()
                .map(|&fp| map.manhattan(fp, np))
                .min()
                .unwrap_or(u32::MAX) as usize;
            if min_d >= 1 && min_d <= radius as usize && min_d <= 3 {
                let cost = ring_costs[min_d - 1] * hp_scale;
                if cost > 0.0 {
                    zoc_team[nidx] += cost;
                }
            }
        }
    }
}

/// Computes the zero-sum territorial & resource-control potential Φ(s) ∈ [-1, +1] for `seat`.
pub fn territory_phi(state: &GameState, data: &GameData, seat: PlayerId) -> f32 {
    let map = &state.map;
    let w = usize::from(map.width);
    let h = usize::from(map.height);
    let n_tiles = w * h;
    if n_tiles == 0 || state.players.len() < 2 {
        return 0.0;
    }

    // Collect distinct teams in player order (typically 2 teams in 1v1).
    let mut teams: Vec<TeamId> = Vec::with_capacity(state.players.len());
    for p in &state.players {
        let t = state.team_of(p.id);
        if !teams.contains(&t) {
            teams.push(t);
        }
    }
    if teams.len() < 2 {
        return 0.0;
    }
    let my_team = state.team_of(seat);
    let Some(my_ti) = teams.iter().position(|&t| t == my_team) else {
        return 0.0;
    };

    // Precompute tiles cardinally adjacent to any Wheat resource (actual Farm slots).
    let mut wheat_adj = vec![false; n_tiles];
    for (&pos, &kind) in &map.resource_tiles {
        if kind == ResourceTileKind::Wheat {
            for (dx, dy) in [(0i32, -1i32), (1, 0), (0, 1), (-1, 0)] {
                if let Some(np) = map.offset(pos, dx, dy) {
                    wheat_adj[map.index(np)] = true;
                }
            }
        }
    }

    // Static passability, movement cost, and game-accurate intrinsic tile value.
    let mut speed = vec![0.0f32; n_tiles];
    let mut val = vec![0.0f32; n_tiles];
    let mut v_tot = 0.0f32;
    for y in 0..map.height {
        let row = usize::from(y) * w;
        for x in 0..map.width {
            let pos = TilePos::new(x, y);
            let idx = row + usize::from(x);
            let terr = map.terrain(pos);
            let Some(rec) = data.terrain.get(terr) else {
                continue;
            };
            let Some(sc) = rec.speed_cost else {
                continue;
            };
            speed[idx] = f32::from(sc);
            let v = match map.resource_tiles.get(&pos) {
                Some(ResourceTileKind::GoldDeposit) => 6.0,
                Some(ResourceTileKind::Wheat) => 5.0,
                None => {
                    if wheat_adj[idx] && rec.buildings_allowed.contains(BuildingCategory::Farm) {
                        2.0
                    } else if !rec.buildings_allowed.is_empty() {
                        0.4
                    } else {
                        0.2
                    }
                }
            };
            val[idx] = v;
            v_tot += v;
        }
    }
    if v_tot <= 0.0 {
        return 0.0;
    }

    let n_teams = teams.len();
    let mut dists: Vec<Vec<f32>> = vec![vec![INF; n_tiles]; n_teams];
    let mut eco_owned: Vec<Vec<bool>> = vec![vec![false; n_tiles]; n_teams];
    let mut zoc: Vec<Vec<f32>> = vec![vec![0.0; n_tiles]; n_teams];

    // Pre-index direct tile blocking + per-team pass-by ZoC aura.
    let mut bld_team: Vec<i8> = vec![-1; n_tiles];
    let mut bld_block: Vec<f32> = vec![0.0; n_tiles];
    let mut unit_team: Vec<i8> = vec![-1; n_tiles];
    let mut unit_block: Vec<f32> = vec![0.0; n_tiles];

    for b in state.buildings.values() {
        if b.hp == 0 {
            continue;
        }
        let bt = state.team_of(b.owner);
        let Some(ti) = teams.iter().position(|&t| t == bt) else {
            continue;
        };
        let rec = data.buildings.get(&b.kind);
        let fp = rec.map_or(1, |r| r.footprint);
        let is_town = rec.is_some_and(|r| r.is_town_building);
        let hp_frac = (b.hp as f32 / 100.0).clamp(0.0, 1.0);
        let hp_scale = 0.4 + 0.6 * hp_frac;
        let d0 = source_dist(b.kind);
        let block = building_tile_block(b.kind, hp_frac);
        let eco = b.is_active && is_eco_building(b.kind);
        let fp_tiles = map.footprint(b.pos, fp);
        for &pos in &fp_tiles {
            let idx = map.index(pos);
            if speed[idx] <= 0.0 {
                continue;
            }
            if d0 < dists[ti][idx] {
                dists[ti][idx] = d0;
            }
            if eco {
                eco_owned[ti][idx] = true;
            }
            bld_team[idx] = ti as i8;
            bld_block[idx] = bld_block[idx].max(block);
        }
        let (radius, rings) = building_zoc_profile(b.kind, is_town);
        stamp_zoc(map, &speed, &mut zoc[ti], &fp_tiles, radius, rings, hp_scale);
    }

    for u in state.units.values() {
        if u.hp == 0 {
            continue;
        }
        let Some(pos) = u.pos else {
            continue;
        };
        let ut = state.team_of(u.owner);
        let Some(ti) = teams.iter().position(|&t| t == ut) else {
            continue;
        };
        let idx = map.index(pos);
        if speed[idx] <= 0.0 {
            continue;
        }
        let hp_scale = 0.4 + 0.6 * (u.hp as f32 / 100.0).clamp(0.0, 1.0);
        if 3.0 < dists[ti][idx] {
            dists[ti][idx] = 3.0;
        }
        unit_team[idx] = ti as i8;
        unit_block[idx] = unit_block[idx].max(UNIT_TILE_BLOCK * hp_scale);
        stamp_zoc(
            map,
            &speed,
            &mut zoc[ti],
            &[pos],
            2,
            [3.0, 1.0, 0.0],
            hp_scale,
        );
    }

    // Run multi-source weighted Dijkstra for each team.
    let mut heap: BinaryHeap<Reverse<(u32, usize)>> = BinaryHeap::with_capacity(n_tiles);
    for ti in 0..n_teams {
        heap.clear();
        let dist = &mut dists[ti];
        for (idx, &d) in dist.iter().enumerate() {
            if d < INF {
                heap.push(Reverse((d.to_bits(), idx)));
            }
        }
        let ti_i8 = ti as i8;
        while let Some(Reverse((d_bits, idx))) = heap.pop() {
            let d = f32::from_bits(d_bits);
            if d > dist[idx] {
                continue;
            }
            let pos = TilePos::new((idx % w) as u16, (idx / w) as u16);
            for (dx, dy) in [(0i32, -1i32), (1, 0), (0, 1), (-1, 0)] {
                let Some(np) = map.offset(pos, dx, dy) else {
                    continue;
                };
                let nidx = map.index(np);
                let sc = speed[nidx];
                if sc <= 0.0 {
                    continue;
                }
                let direct = if bld_team[nidx] >= 0 && bld_team[nidx] != ti_i8 {
                    bld_block[nidx]
                } else if unit_team[nidx] >= 0 && unit_team[nidx] != ti_i8 {
                    unit_block[nidx]
                } else {
                    0.0
                };
                // Enemy pass-by Zone of Control penalty on nearby tiles.
                let mut enemy_zoc = 0.0f32;
                for (qi, qz) in zoc.iter().enumerate() {
                    if qi != ti {
                        enemy_zoc += qz[nidx];
                    }
                }
                let nd = d + sc + direct + enemy_zoc.min(MAX_ZOC_PENALTY);
                if nd < dist[nidx] {
                    dist[nidx] = nd;
                    heap.push(Reverse((nd.to_bits(), nidx)));
                }
            }
        }
    }

    // Combine smooth Voronoi territorial control + active economic exploitation per team.
    let mut scores = vec![0.0f32; n_teams];
    for ti in 0..n_teams {
        let mut ctrl = 0.0f32;
        let mut harv = 0.0f32;
        for idx in 0..n_tiles {
            let v = val[idx];
            if v <= 0.0 {
                continue;
            }
            let d_self = dists[ti][idx];
            let mut d_opp = INF;
            for (qi, qdist) in dists.iter().enumerate() {
                if qi != ti && qdist[idx] < d_opp {
                    d_opp = qdist[idx];
                }
            }
            let diff = ((d_opp - d_self) / TAU).clamp(-30.0, 30.0);
            let c = 1.0 / (1.0 + (-diff).exp());
            ctrl += v * c;
            if eco_owned[ti][idx] {
                harv += v;
            }
        }
        scores[ti] = (ALPHA * ctrl + (1.0 - ALPHA) * harv) / v_tot;
    }

    let my_score = scores[my_ti];
    let best_enemy = scores
        .iter()
        .enumerate()
        .filter(|&(ti, _)| ti != my_ti)
        .map(|(_, &s)| s)
        .fold(0.0f32, f32::max);
    (my_score - best_enemy).clamp(-1.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use aok_engine::data::map::{
        MapFile, MapObject, MapObjectKind, ResourceTileKind, StartingPosition,
    };
    use aok_engine::data::{Age, CivId, ExperimentFlags, MapId, TerrainType};
    use aok_engine::mutation::setup_match;
    use aok_engine::state::{
        AiPersonality, BuildingId, BuildingInstance, Difficulty, PlayerId, VictoryCondition,
    };
    use aok_sim::{MapChoice, MatchOptions, MatchSpec, Seat, match_config};

    fn test_data() -> GameData {
        GameData::load(ExperimentFlags::default()).expect("embedded data loads")
    }

    fn chokepoint_map() -> MapFile {
        // 11x5 map:
        // Left island x=0..=3 (P0 TC at (1,2)), Ocean at x=4..=6 except a Bridge at (4..=6, 2),
        // Right island x=7..=10 (Gold at (8,1), Wheat at (8,3), P1 TC at (9,2)).
        let w = 11u16;
        let h = 5u16;
        let mut tiles = vec![TerrainType::Plains; usize::from(w * h)];
        for y in 0..h {
            for x in 4u16..=6u16 {
                let idx = usize::from(y) * usize::from(w) + usize::from(x);
                tiles[idx] = if y == 2 {
                    TerrainType::Bridge
                } else {
                    TerrainType::Ocean
                };
            }
        }
        MapFile {
            id: MapId::new("choke_test"),
            description: "choke test".into(),
            legacy: false,
            width: w,
            height: h,
            tiles,
            starting_positions: vec![
                StartingPosition {
                    objects: vec![MapObject {
                        pos: TilePos::new(1, 2),
                        kind: MapObjectKind::Building(BuildingKind::TownCenter),
                    }],
                },
                StartingPosition {
                    objects: vec![MapObject {
                        pos: TilePos::new(9, 2),
                        kind: MapObjectKind::Building(BuildingKind::TownCenter),
                    }],
                },
            ],
            relics: Vec::new(),
            ruins: Vec::new(),
            pickups: Vec::new(),
            resource_tiles: vec![
                (TilePos::new(2, 1), ResourceTileKind::GoldDeposit),
                (TilePos::new(2, 3), ResourceTileKind::Wheat),
                (TilePos::new(8, 1), ResourceTileKind::GoldDeposit),
                (TilePos::new(8, 3), ResourceTileKind::Wheat),
            ],
            fish: Vec::new(),
            idle_buildings: false,
            unfinished: Vec::new(),
            hold_out: None,
            fixed_positions: true,
        }
    }

    fn wide_corridor_map() -> MapFile {
        // 13x5 open Plains corridor so enemy can march around a flanking building on y=0 via y=1..4.
        let w = 13u16;
        let h = 5u16;
        MapFile {
            id: MapId::new("corridor_test"),
            description: "wide corridor".into(),
            legacy: false,
            width: w,
            height: h,
            tiles: vec![TerrainType::Plains; usize::from(w * h)],
            starting_positions: vec![
                StartingPosition {
                    objects: vec![MapObject {
                        pos: TilePos::new(1, 2),
                        kind: MapObjectKind::Building(BuildingKind::TownCenter),
                    }],
                },
                StartingPosition {
                    objects: vec![MapObject {
                        pos: TilePos::new(11, 2),
                        kind: MapObjectKind::Building(BuildingKind::TownCenter),
                    }],
                },
            ],
            relics: Vec::new(),
            ruins: Vec::new(),
            pickups: Vec::new(),
            resource_tiles: vec![
                (TilePos::new(6, 3), ResourceTileKind::GoldDeposit),
                (TilePos::new(6, 4), ResourceTileKind::Wheat),
            ],
            fish: Vec::new(),
            idle_buildings: false,
            unfinished: Vec::new(),
            hold_out: None,
            fixed_positions: true,
        }
    }

    fn make_state(map: &MapFile, data: &GameData) -> GameState {
        let spec = MatchSpec {
            seed: 42,
            map: MapChoice::Named("choke_test".into()),
            seats: vec![
                Seat {
                    civ: CivId::Franks,
                    personality: AiPersonality::Ave,
                    difficulty: Difficulty::Hard,
                    cheats: (0, 0),
                },
                Seat {
                    civ: CivId::Franks,
                    personality: AiPersonality::Ave,
                    difficulty: Difficulty::Hard,
                    cheats: (0, 0),
                },
            ],
            max_rounds: 100,
            starting_age: Age::Dark,
            victory: VictoryCondition::Conquest,
            trace: false,
            options: MatchOptions::default(),
        };
        let mut cfg = match_config(&spec, map);
        cfg.fog_of_war = false;
        cfg.blackmap = false;
        cfg.heroes_enabled = false;
        cfg.civ_specials = false;
        let (state, _) = setup_match(cfg, map, data).expect("match sets up");
        state
    }

    fn add_building(
        state: &mut GameState,
        owner: PlayerId,
        kind: BuildingKind,
        pos: TilePos,
        hp: u32,
        is_active: bool,
    ) -> BuildingId {
        let id = BuildingId(state.buildings.len() as u32 + 100);
        state.buildings.insert(
            id,
            BuildingInstance {
                id,
                kind,
                owner,
                hp,
                pos,
                has_relic: false,
                market_offer: None,
                anchor_id: None,
                is_complete: true,
                placed_this_turn: false,
                is_active,
                has_fired: false,
                wall_level: 0,
                idle: false,
            },
        );
        id
    }

    #[test]
    fn symmetric_start_is_zero_sum_and_balanced() {
        let data = test_data();
        let map = chokepoint_map();
        let state = make_state(&map, &data);
        let p0 = territory_phi(&state, &data, PlayerId(0));
        let p1 = territory_phi(&state, &data, PlayerId(1));
        assert!(p0.abs() < 0.05, "symmetric map should start near 0, got {p0}");
        assert!((p0 + p1).abs() < 1e-5, "1v1 must be zero-sum: {p0} vs {p1}");
        assert!((-1.0..=1.0).contains(&p0));
    }

    #[test]
    fn forward_chokepoint_mill_and_exploitation_increase_phi() {
        let data = test_data();
        let map = chokepoint_map();
        let mut state = make_state(&map, &data);
        let base = territory_phi(&state, &data, PlayerId(0));

        // P0 seals the central bridge chokepoint at (5, 2) with a full-HP Mill.
        let mill_id = add_building(
            &mut state,
            PlayerId(0),
            BuildingKind::Mill,
            TilePos::new(5, 2),
            100,
            true,
        );
        let after_choke = territory_phi(&state, &data, PlayerId(0));
        assert!(
            after_choke > base + 0.02,
            "chokepoint Mill should substantially raise phi: {base} -> {after_choke}"
        );

        // Damaging P0's chokepoint Mill smoothly weakens its blocking advantage.
        state.buildings.get_mut(&mill_id).unwrap().hp = 20;
        let after_damage = territory_phi(&state, &data, PlayerId(0));
        assert!(
            after_damage < after_choke && after_damage > base,
            "damaged choke Mill should sit between base and full: base={base}, dmg={after_damage}, full={after_choke}"
        );
        state.buildings.get_mut(&mill_id).unwrap().hp = 100;

        // Exploiting P0's Gold deposit with a Mine increases phi further.
        add_building(
            &mut state,
            PlayerId(0),
            BuildingKind::Mine,
            TilePos::new(2, 1),
            100,
            true,
        );
        let after_mine = territory_phi(&state, &data, PlayerId(0));
        assert!(
            after_mine > after_choke + 0.02,
            "exploiting Gold should add on top of control: {after_choke} -> {after_mine}"
        );

        // Zero-sum holds after asymmetric changes.
        let p1 = territory_phi(&state, &data, PlayerId(1));
        assert!((after_mine + p1).abs() < 1e-5, "still zero-sum: {after_mine} vs {p1}");
    }

    #[test]
    fn radius3_castle_and_tower_outproject_radius2_mill_in_open_corridor() {
        let data = test_data();
        let map = wide_corridor_map();

        // Compare P0 placing a Mill vs a Tower vs a Castle at (6, 0) — 3 tiles away from Gold at (6, 3).
        let mut s_mill = make_state(&map, &data);
        add_building(&mut s_mill, PlayerId(0), BuildingKind::Mill, TilePos::new(6, 0), 100, false);
        let phi_mill = territory_phi(&s_mill, &data, PlayerId(0));

        let mut s_tower = make_state(&map, &data);
        add_building(&mut s_tower, PlayerId(0), BuildingKind::Tower, TilePos::new(6, 0), 100, true);
        let phi_tower = territory_phi(&s_tower, &data, PlayerId(0));

        let mut s_castle = make_state(&map, &data);
        add_building(&mut s_castle, PlayerId(0), BuildingKind::Castle, TilePos::new(6, 0), 100, true);
        let phi_castle = territory_phi(&s_castle, &data, PlayerId(0));

        assert!(
            phi_tower > phi_mill,
            "radius-3 Tower ZoC should deny the open corridor more than radius-2 Mill: tower={phi_tower} vs mill={phi_mill}"
        );
        assert!(
            phi_castle >= phi_tower,
            "Castle should project at least as strongly as Tower: castle={phi_castle} vs tower={phi_tower}"
        );
    }
}
