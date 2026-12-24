//! One Claude seat: what it remembers between calls (enemy buildings and units last seen, its
//! notes, how it left its last turn) and the text views it reads. Every view is built from the
//! seat's belief state (ARCHITECTURE.md §14.3), so Claude knows what a person in the seat could
//! know and no more.

use crate::reach::{self, Act, Opportunity};
use crate::text::{self, building_name, cost, pos, pretty, tech_name, tidy, unit_name};
use aok_engine::ai::{EnemyMemory, belief_state};
use aok_engine::command::Command;
use aok_engine::data::building::BuildingKind;
use aok_engine::data::map::{ResourceTileKind, TilePos};
use aok_engine::data::unit::Ability;
use aok_engine::data::{Age, Experiment, GameData, UnitKind};
use aok_engine::events::{MessageKind, MessageLogEntry, RuinOutcome};
use aok_engine::modifier::stack::ribbons;
use aok_engine::modifier::{
    CostKind, effective_atk, effective_cost, effective_def, effective_range,
};
use aok_engine::mutation::validate_command;
use aok_engine::mutation::world::refresh_visibility;
use aok_engine::prng::PrngState;
use aok_engine::query;
use aok_engine::state::{
    AttackTarget, BuildingId, GameState, PendingKind, PlayerId, UnitId, UnitInstance,
    VictoryCondition, VisibilityState,
};
use aok_engine::systems::building::{TRADE_RECEIVE, demolition, trade_price};
use aok_engine::systems::income::calculate_turn_income;
use aok_engine::systems::movement::{can_move, effective_speed, reachable_paths};
use aok_engine::systems::research::{can_advance, techs_of_current_age};
use aok_engine::systems::visible_to;
use aok_engine::systems::vision::unit_sight;
use std::collections::BTreeMap;
use std::fmt::Write;

/// How many acts the briefing lists per unit; `inspect` lists them all.
const BRIEF_ACTS: usize = 3;

pub struct Seat {
    pub player: PlayerId,
    memory: EnemyMemory,
    /// Enemy units as last seen, by id.
    seen: BTreeMap<UnitId, Sighting>,
    prng: PrngState,
    /// What Claude wrote for itself when it last ended a turn.
    pub notes: String,
    last_turn: Option<Snapshot>,
    /// (action-log entries, round) when the seat last looked, to skip looking twice.
    looked: (usize, u32),
}

#[derive(Clone, Debug)]
struct Sighting {
    kind: UnitKind,
    owner: PlayerId,
    hp: u32,
    pos: TilePos,
    round: u32,
}

/// The seat's own forces when it ended its turn: what "since your last turn" compares with.
struct Snapshot {
    units: BTreeMap<UnitId, (UnitKind, Option<TilePos>, u32)>,
    buildings: BTreeMap<BuildingId, (BuildingKind, TilePos, u32)>,
    messages: usize,
}

impl Seat {
    pub fn new(player: PlayerId, match_id: u64) -> Self {
        Self {
            player,
            memory: EnemyMemory::default(),
            seen: BTreeMap::new(),
            prng: PrngState::from_seed(match_id ^ (0xC1A0_DE00 + u64::from(player.0))),
            notes: String::new(),
            last_turn: None,
            looked: (usize::MAX, 0),
        }
    }

    /// Updates what the seat remembers from what its team sees now. Call after every change
    /// to the match, so enemies that pass through sight during other turns are remembered.
    pub fn observe(&mut self, state: &GameState, data: &GameData, log_len: usize) {
        if self.looked == (log_len, state.round_number) {
            return;
        }
        self.looked = (log_len, state.round_number);
        self.memory.observe(state, data, self.player);
        let p = self.player;
        let in_sight = |t: TilePos| visible_to(state, p, t);
        self.seen.retain(|_, s| !in_sight(s.pos));
        for u in state.units.values() {
            if state.are_friendly(u.owner, p) {
                continue;
            }
            if let Some(pos) = u.pos.filter(|t| in_sight(*t)) {
                self.seen.insert(
                    u.id,
                    Sighting {
                        kind: u.kind,
                        owner: u.owner,
                        hp: u.hp,
                        pos,
                        round: state.round_number,
                    },
                );
            }
        }
    }

    /// The match as the seat may know it.
    pub fn belief(&mut self, state: &GameState, data: &GameData) -> GameState {
        let mut b = belief_state(state, data, self.player, &self.memory, &mut self.prng);
        refresh_visibility(&mut b, data, &mut Vec::new());
        b
    }

    /// Records how the seat leaves its turn, and its notes for the next one.
    pub fn end_turn(&mut self, state: &GameState, notes: Option<String>) {
        let p = self.player;
        self.last_turn = Some(Snapshot {
            units: state
                .units
                .values()
                .filter(|u| u.owner == p)
                .map(|u| (u.id, (u.kind, u.pos, u.hp)))
                .collect(),
            buildings: state
                .buildings
                .values()
                .filter(|b| b.owner == p)
                .map(|b| (b.id, (b.kind, b.pos, b.hp)))
                .collect(),
            messages: state.message_log.len(),
        });
        if let Some(n) = notes {
            self.notes = n;
        }
    }

    /// The turn briefing: the state of play, what changed since the seat's last turn, its
    /// forces with what each can do now, the enemies it knows of, and what threatens it.
    pub fn briefing(&mut self, state: &GameState, data: &GameData) -> String {
        let b = &mut self.belief(state, data);
        let p = self.player;
        let me = b.player(p).clone();
        let mut o = String::new();

        let status = if b.outcome.is_some() {
            "the match is over".to_owned()
        } else if b.active_player == p {
            "YOUR TURN".to_owned()
        } else {
            format!("{}'s turn", player_name(b, b.active_player))
        };
        let _ = writeln!(o, "=== Round {} — {status} ===", b.round_number);
        let _ = writeln!(
            o,
            "You are {} ({} Age). Victory: {}. Map {}×{}.",
            player_name(b, p),
            age_name(me.age),
            victory_text(b),
            b.map.width,
            b.map.height
        );
        for q in &b.players {
            if q.id == p {
                continue;
            }
            let rel = if b.are_friendly(q.id, p) {
                "ally"
            } else {
                "enemy"
            };
            let units = b.units.values().filter(|u| u.owner == q.id).count();
            let _ = write!(
                o,
                "  {} — {rel}, {} Age, score {}",
                player_name(b, q.id),
                age_name(q.age),
                q.score.total
            );
            match q.defeated_round {
                Some(r) => {
                    let _ = writeln!(o, ", defeated in round {r}");
                }
                None if b.are_friendly(q.id, p) => {
                    let _ = writeln!(o, ", {units} units");
                }
                None => {
                    let _ = writeln!(o);
                }
            }
        }
        if let Some(out) = &b.outcome {
            let ranking: Vec<String> = out.ranking.iter().map(|r| player_name(b, *r)).collect();
            let _ = writeln!(
                o,
                "Winner: {}. Ranking: {}.",
                player_name(b, out.winner),
                ranking.join(", ")
            );
            return o;
        }
        if let Some(r) = me.defeated_round {
            let _ = writeln!(o, "You were defeated in round {r}.");
            return o;
        }

        // Economy.
        let income = calculate_turn_income(b, data, p);
        let own_units = b.units.values().filter(|u| u.owner == p).count();
        let _ = writeln!(
            o,
            "\nTreasury: {} food (+{}/turn), {} gold (+{}/turn). Units {own_units}/{} (the cap grows with income: 7, +1 per 125 above 600 income). Score {}.",
            me.food, income.food, me.gold, income.gold, me.unit_cap, me.score.total
        );
        let done_here = techs_of_current_age(b, data, p);
        match &me.pending_research {
            Some(r) => {
                let what = match &r.kind {
                    PendingKind::Tech(t) => tech_name(*t),
                    PendingKind::AgeAdvance => "Age Up".into(),
                };
                let _ = writeln!(
                    o,
                    "Research: {what} in progress, done at the start of your next turn (one research at a time; cancel_research refunds it this turn only)."
                );
            }
            None => {
                let _ = writeln!(
                    o,
                    "Research: none in progress (you may start one this turn)."
                );
            }
        }
        if let Some(adv) = data.age_advance_from(me.age) {
            let next = age_name(next_age(me.age));
            match can_advance(b, data, p) {
                Ok(c) => {
                    let afford = validate_command(b, data, &Command::BeginAgeAdvance).is_ok();
                    let _ = writeln!(
                        o,
                        "Age Up to {next}: ALLOWED now for {}{} (age_up order; takes effect at your next turn start).",
                        cost(c),
                        if afford {
                            ""
                        } else {
                            ", but you cannot afford it yet"
                        }
                    );
                }
                Err(e) => {
                    let short = u32::from(adv.techs_required) > u32::from(done_here);
                    let _ = writeln!(
                        o,
                        "Age Up to {next}: needs {} {} Age techs (you have {done_here}) and {}{}.",
                        adv.techs_required,
                        age_name(me.age),
                        cost(aok_engine::data::ResourceCost {
                            food: adv.cost_food,
                            gold: adv.cost_gold
                        }),
                        if short {
                            String::new()
                        } else {
                            format!("; not yet: {}", tidy(&e.to_string()))
                        }
                    );
                }
            }
        }
        if !self.notes.is_empty() {
            let _ = writeln!(o, "\nYour notes from last turn: {}", self.notes);
        }

        // Since the last turn.
        if let Some(snap) = &self.last_turn {
            let mut lines = Vec::new();
            for m in state.message_log.iter().skip(snap.messages) {
                if m.player != p || matches!(m.kind, MessageKind::TurnIncome { .. }) {
                    continue;
                }
                lines.push(message_text(b, m));
            }
            for (id, (kind, at, hp)) in &snap.units {
                match b.units.get(id) {
                    Some(u) if u.owner == p => {
                        if u.hp < *hp {
                            lines.push(format!(
                                "u{} {} was hurt: {hp}→{} HP",
                                id.0,
                                unit_name(*kind),
                                u.hp
                            ));
                        }
                    }
                    Some(u) => lines.push(format!(
                        "u{} {} was converted by {}",
                        id.0,
                        unit_name(*kind),
                        player_name(b, u.owner)
                    )),
                    None => lines.push(format!(
                        "u{} {} was lost{}",
                        id.0,
                        unit_name(*kind),
                        at.map(|t| format!(" at {}", pos(t))).unwrap_or_default()
                    )),
                }
            }
            for (id, (kind, at, hp)) in &snap.buildings {
                match b.buildings.get(id) {
                    Some(x) if x.owner == p => {
                        if x.hp < *hp {
                            lines.push(format!(
                                "b{} {} at {} was damaged: {hp}→{} HP",
                                id.0,
                                building_name(*kind),
                                pos(*at),
                                x.hp
                            ));
                        }
                    }
                    Some(x) => lines.push(format!(
                        "b{} {} at {} now belongs to {}",
                        id.0,
                        building_name(*kind),
                        pos(*at),
                        player_name(b, x.owner)
                    )),
                    None => lines.push(format!(
                        "b{} {} at {} was destroyed",
                        id.0,
                        building_name(*kind),
                        pos(*at)
                    )),
                }
            }
            if !lines.is_empty() {
                let _ = writeln!(o, "\nSince your last turn:");
                for l in lines {
                    let _ = writeln!(o, "- {l}");
                }
            }
        }

        // Own forces.
        let my_turn = b.active_player == p;
        let units: Vec<UnitId> = b
            .units
            .values()
            .filter(|u| u.owner == p)
            .map(|u| u.id)
            .collect();
        let _ = writeln!(
            o,
            "\nYour units ({}): id kind (x,y) terrain HP | ATK DEF range move | status",
            units.len()
        );
        for id in units {
            let line = unit_line(b, data, &b.units[&id], true);
            let _ = writeln!(o, "  {line}");
            if my_turn {
                let powers = usable_powers(b, data, id);
                if !powers.is_empty() {
                    let _ = writeln!(
                        o,
                        "      hero powers usable: {} (inspect u{} for effects)",
                        powers.join(", "),
                        id.0
                    );
                }
                let acts = reach::opportunities(b, data, id);
                for a in acts.iter().take(BRIEF_ACTS) {
                    let _ = writeln!(o, "      can {}", act_text(b, data, a));
                }
                if acts.len() > BRIEF_ACTS {
                    let _ = writeln!(
                        o,
                        "      (+{} more: inspect u{})",
                        acts.len() - BRIEF_ACTS,
                        id.0
                    );
                }
                let builds = reach::build_options(b, data, id);
                if !builds.is_empty() {
                    let list: Vec<String> = builds
                        .iter()
                        .map(|(k, t)| {
                            let c = effective_cost(b, data, p, &CostKind::Build(*k));
                            let poor = me.food < c.food || me.gold < c.gold;
                            format!(
                                "{} at {}{}",
                                text::enum_name(k),
                                pos(*t),
                                if poor { " (can't afford)" } else { "" }
                            )
                        })
                        .collect();
                    let _ = writeln!(
                        o,
                        "      can build (nearest site; inspect u{} for all): {}",
                        id.0,
                        list.join(", ")
                    );
                }
            }
        }
        let own_b: Vec<BuildingId> = b
            .buildings
            .values()
            .filter(|x| x.owner == p)
            .map(|x| x.id)
            .collect();
        let _ = writeln!(o, "\nYour buildings ({}):", own_b.len());
        if own_b.is_empty() {
            let _ = writeln!(
                o,
                "  none. With no Town Center you may build only a Town Center: that comes first."
            );
        }
        let capped = own_units as u32 >= me.unit_cap;
        let mut grouped: BTreeMap<BuildingKind, Vec<String>> = BTreeMap::new();
        for id in own_b {
            let x = &b.buildings[&id];
            let plain = matches!(
                x.kind,
                BuildingKind::Farm | BuildingKind::Mill | BuildingKind::Mine
            ) && x.is_complete
                && x.is_active;
            if plain {
                let hurt = if x.hp < 100 {
                    format!(" {}hp", x.hp)
                } else {
                    String::new()
                };
                grouped
                    .entry(x.kind)
                    .or_default()
                    .push(format!("b{} {}{hurt}", id.0, pos(x.pos)));
            } else {
                let _ = writeln!(o, "  {}", building_line(b, data, id, my_turn && !capped));
            }
        }
        for (kind, list) in grouped {
            let rec = &data.buildings[&kind];
            let _ = writeln!(
                o,
                "  {} ×{} (base {}f/{}g each): {}",
                building_name(kind),
                list.len(),
                rec.food_income,
                rec.gold_income,
                list.join(", ")
            );
        }
        if my_turn && capped {
            let _ = writeln!(
                o,
                "  Unit cap reached ({own_units}/{}): nothing can be trained until income grows or units fall.",
                me.unit_cap
            );
        }
        if my_turn && me.pending_research.is_none() {
            let research = research_options(b, data, p);
            if !research.is_empty() {
                let _ = writeln!(o, "\nResearch you can start now (one per turn):");
                for r in research {
                    let _ = writeln!(o, "  {r}");
                }
            }
        }
        let has_trade = validate_command(
            b,
            data,
            &Command::TradeResources {
                receive: aok_engine::command::Resource::Food,
            },
        )
        .is_ok()
            || validate_command(
                b,
                data,
                &Command::TradeResources {
                    receive: aok_engine::command::Resource::Gold,
                },
            )
            .is_ok();
        if my_turn && has_trade {
            let _ = writeln!(
                o,
                "Trade: buy {TRADE_RECEIVE} of either resource for {} of the other (trade order).",
                trade_price(b, data, p)
            );
        }

        // Enemies.
        let threats = reach::threats(b, data, p);
        let enemy_units: Vec<&UnitInstance> = b
            .units
            .values()
            .filter(|u| !b.are_friendly(u.owner, p))
            .collect();
        if enemy_units.is_empty() {
            let _ = writeln!(o, "\nEnemy units in sight: none.");
        } else {
            let _ = writeln!(o, "\nEnemy units in sight ({}):", enemy_units.len());
            for u in enemy_units {
                let mut line = unit_line(b, data, u, false);
                if let Some((_, victims)) = threats.iter().find(|(e, _)| *e == u.id) {
                    let mut names: Vec<String> = victims
                        .iter()
                        .take(6)
                        .map(|v| short_target(b, *v))
                        .collect();
                    if victims.len() > 6 {
                        names.push(format!("+{} more", victims.len() - 6));
                    }
                    let _ = write!(line, " | can reach next turn: {}", names.join(", "));
                }
                let _ = writeln!(o, "  {line}");
            }
        }
        let ghosts: Vec<(&UnitId, &Sighting)> = self
            .seen
            .iter()
            .filter(|(id, _)| !b.units.contains_key(id))
            .collect();
        if !ghosts.is_empty() {
            let _ = writeln!(o, "Enemy units seen before, now out of sight:");
            let mut ghosts = ghosts;
            ghosts.sort_by_key(|(_, s)| std::cmp::Reverse(s.round));
            for (id, s) in ghosts.iter().take(15) {
                let _ = writeln!(
                    o,
                    "  u{} {} ({}) at {} in round {}, {} HP",
                    id.0,
                    unit_name(s.kind),
                    short_player(s.owner),
                    pos(s.pos),
                    s.round,
                    s.hp
                );
            }
        }
        let enemy_b: Vec<_> = b
            .buildings
            .values()
            .filter(|x| !b.are_friendly(x.owner, p))
            .collect();
        if !enemy_b.is_empty() {
            let _ = writeln!(o, "Enemy buildings known ({}):", enemy_b.len());
            for x in enemy_b {
                let tiles = b.map.footprint(x.pos, data.buildings[&x.kind].footprint);
                let in_sight = tiles.iter().any(|t| visible_to(b, p, *t));
                let _ = writeln!(
                    o,
                    "  b{} {} ({}) {} {} HP{}{}",
                    x.id.0,
                    building_name(x.kind),
                    short_player(x.owner),
                    pos(x.pos),
                    x.hp,
                    if x.is_complete { "" } else { ", unfinished" },
                    if in_sight {
                        ""
                    } else {
                        " (remembered; not in sight)"
                    }
                );
            }
        }

        // Map features worth knowing.
        let anchor = home(b, p);
        let free = |kind: ResourceTileKind| -> Vec<TilePos> {
            let vis = &b.visibility[&b.team_of(p)];
            let mut v: Vec<TilePos> = b
                .map
                .resource_tiles
                .iter()
                .filter(|(t, k)| {
                    **k == kind
                        && b.map.buildings.get(t).is_none()
                        && vis.get(&b.map, **t) != VisibilityState::Blackmap
                })
                .map(|(t, _)| *t)
                .collect();
            if let Some(a) = anchor {
                v.sort_by_key(|t| b.map.manhattan(*t, a));
            }
            v
        };
        let wheat = free(ResourceTileKind::Wheat);
        let gold = free(ResourceTileKind::GoldDeposit);
        let list = |v: &[TilePos]| -> String {
            let shown: Vec<String> = v.iter().take(10).map(|t| pos(*t)).collect();
            let more = v.len().saturating_sub(10);
            format!(
                "{}{}",
                shown.join(" "),
                if more > 0 {
                    format!(" (+{more} more)")
                } else {
                    String::new()
                }
            )
        };
        let _ = writeln!(o, "\nMap (call map for the picture):");
        let _ = writeln!(
            o,
            "  Free wheat (Mill sites), nearest first: {}",
            if wheat.is_empty() {
                "none known".into()
            } else {
                list(&wheat)
            }
        );
        let _ = writeln!(
            o,
            "  Free gold deposits (Mine sites), nearest first: {}",
            if gold.is_empty() {
                "none known".into()
            } else {
                list(&gold)
            }
        );
        let in_sight = |set: &mut dyn Iterator<Item = TilePos>| -> Vec<TilePos> {
            set.filter(|t| visible_to(b, p, *t)).collect()
        };
        let relics = in_sight(&mut b.map.relics.iter().copied());
        // Ruins and Goats/Coins: also those seen earlier, in Fog as last seen.
        let team = b.team_of(p);
        let ruins = b.known_ruins(team);
        let pickups: Vec<TilePos> = b.known_pickups(team).into_iter().map(|(t, _)| t).collect();
        if !relics.is_empty() {
            let _ = writeln!(
                o,
                "  Relics in sight (Monks carry them to a Church): {}",
                list(&relics)
            );
        }
        if !ruins.is_empty() {
            let _ = writeln!(
                o,
                "  Ruins known (any unit may explore; random result; in fog as last seen): {}",
                list(&ruins)
            );
        }
        if !pickups.is_empty() {
            let _ = writeln!(
                o,
                "  Goats/coins known (+100 food/gold to the unit that stops there; in fog as last seen): {}",
                list(&pickups)
            );
        }
        let flags: Vec<TilePos> = b
            .map
            .white_flag_tiles
            .keys()
            .copied()
            .filter(|t| b.visibility[&b.team_of(p)].get(&b.map, *t) != VisibilityState::Blackmap)
            .collect();
        if !flags.is_empty() {
            let _ = writeln!(
                o,
                "  White flags (a Town Center completed there captures the inactive town buildings around it): {}",
                list(&flags)
            );
        }
        let has_tc = b
            .buildings
            .values()
            .any(|x| x.owner == p && x.kind == BuildingKind::TownCenter);
        if !has_tc && let Some(a) = anchor {
            let sites = reach::town_sites(b, data, p, a);
            if !sites.is_empty() {
                let s: Vec<String> = sites
                    .iter()
                    .map(|(t, score)| format!("{} (resources {score})", pos(*t)))
                    .collect();
                let _ = writeln!(o, "  Town Center sites: {}", s.join(", "));
            }
        }
        if my_turn {
            let _ = writeln!(
                o,
                "\nNext: inspect a unit or building for all its options, map for terrain, act to give orders, end_turn when done."
            );
        }
        o
    }

    /// Everything about one unit, building or tile.
    pub fn inspect(
        &mut self,
        state: &GameState,
        data: &GameData,
        what: &str,
    ) -> Result<String, String> {
        let b = &mut self.belief(state, data);
        let what = what.trim();
        if let Some(id) = parse_id(what, 'u') {
            let id = UnitId(id);
            if !b.units.contains_key(&id) {
                return Err(format!("no unit u{} in sight", id.0));
            }
            return Ok(inspect_unit(b, data, id, self.player));
        }
        if let Some(id) = parse_id(what, 'b') {
            let id = BuildingId(id);
            if !b.buildings.contains_key(&id) {
                return Err(format!("no building b{} known", id.0));
            }
            return Ok(inspect_building(b, data, id, self.player));
        }
        if let Some(t) = parse_tile(what) {
            if !b.map.in_bounds(t) {
                return Err(format!("{} is off the map", pos(t)));
            }
            return Ok(inspect_tile(b, data, t, self.player));
        }
        Err(format!(
            "inspect takes a unit id (u12), a building id (b3) or a tile (5,7); not {what:?}"
        ))
    }

    /// The map inside `r` (default: what the seat has explored), with the legend.
    pub fn map(
        &mut self,
        state: &GameState,
        data: &GameData,
        r: Option<text::Rect>,
    ) -> Result<String, String> {
        let b = self.belief(state, data);
        let r = match r {
            Some(r) => r.clamp(&b).ok_or("that region is off the map")?,
            None => text::explored(&b, self.player).ok_or("nothing explored yet")?,
        };
        let mut o = format!(
            "Map x {}–{}, y {}–{} (whole map {}×{}), round {}:\n",
            r.x0, r.x1, r.y0, r.y1, b.map.width, b.map.height, b.round_number
        );
        o.push_str(&text::render_map(&b, data, self.player, r));
        o.push_str(text::MAP_LEGEND);
        Ok(o)
    }
}

// --- Lines ------------------------------------------------------------------------------------

pub fn player_name(s: &GameState, p: PlayerId) -> String {
    format!("Player {} ({})", p.0 + 1, pretty(s.player(p).civ.as_str()))
}

pub fn short_player(p: PlayerId) -> String {
    format!("P{}", p.0 + 1)
}

pub fn age_name(a: Age) -> &'static str {
    match a {
        Age::Dark => "Dark",
        Age::Feudal => "Feudal",
        Age::Castle => "Castle",
        Age::Imperial => "Imperial",
    }
}

fn next_age(a: Age) -> Age {
    match a {
        Age::Dark => Age::Feudal,
        Age::Feudal => Age::Castle,
        _ => Age::Imperial,
    }
}

fn victory_text(s: &GameState) -> String {
    if s.config.experiments.contains(Experiment::LastTown) {
        let last = "the last team with a working Town Center or a Villager wins";
        return match s.config.victory_condition {
            VictoryCondition::Conquest => {
                format!("Conquest ({last}; other units and buildings do not count)")
            }
            VictoryCondition::Wonder { rounds_required } => format!(
                "Wonder (reach the Imperial Age, build a Wonder and hold it {rounds_required} rounds; also, {last})"
            ),
            VictoryCondition::TimeLimit { rounds } => {
                format!("Time limit: highest score after round {rounds} (before that, {last})")
            }
        };
    }
    match s.config.victory_condition {
        VictoryCondition::Conquest => {
            "Conquest (eliminate every enemy: a player with no units, Town Centers or Castles is out)".into()
        }
        VictoryCondition::Wonder { rounds_required } => format!(
            "Wonder (reach the Imperial Age, build a Wonder and hold it {rounds_required} rounds; eliminating everyone also wins)"
        ),
        VictoryCondition::TimeLimit { rounds } => {
            format!("Time limit: highest score after round {rounds} (or eliminate everyone)")
        }
    }
}

/// The seat's home: its first Town Center, else its first unit.
fn home(s: &GameState, p: PlayerId) -> Option<TilePos> {
    s.buildings
        .values()
        .find(|b| b.owner == p && b.kind == BuildingKind::TownCenter)
        .map(|b| b.pos)
        .or_else(|| s.units.values().find(|u| u.owner == p).and_then(|u| u.pos))
}

fn terrain_name(s: &GameState, t: TilePos) -> String {
    pretty(s.map.terrain(t).as_str()).to_lowercase()
}

fn unit_status(s: &GameState, u: &UnitInstance) -> &'static str {
    if u.is_newly_trained {
        "new: acts next turn"
    } else if u.has_acted {
        "done this turn"
    } else if can_move(s, u.id).is_ok() {
        "ready"
    } else {
        "moved, can still act"
    }
}

/// `u12 Knights (10,4) hills 80hp | ATK 70 DEF 45 rng 1 mv 8 | ready`.
fn unit_line(s: &GameState, d: &GameData, u: &UnitInstance, own: bool) -> String {
    let rec = &d.units[&u.kind];
    let mut line = format!("u{} {}", u.id.0, unit_name(u.kind));
    if !own {
        let _ = write!(line, " ({})", short_player(u.owner));
    }
    if let Some(t) = u.pos {
        let _ = write!(line, " {} {}", pos(t), terrain_name(s, t));
        if let Some(bl) = s.building_at(t) {
            let _ = write!(line, " on b{} {}", bl.id.0, building_name(bl.kind));
        }
    }
    let _ = write!(
        line,
        " {}hp | ATK {} DEF {} rng {} mv {}",
        u.hp,
        effective_atk(s, d, u.id, None, false),
        effective_def(s, d, AttackTarget::Unit(u.id), None),
        effective_range(s, d, u.id),
        effective_speed(s, d, u)
    );
    let r = ribbons(u, rec);
    if r > 0 {
        let _ = write!(line, " ribbons {r}");
    }
    if u.carried_relic {
        line.push_str(" carrying a relic");
    }
    if u.stat_mod.is_some() {
        line.push_str(" (hero power on it)");
    }
    if own {
        let _ = write!(line, " | {}", unit_status(s, u));
    }
    line
}

fn building_line(s: &GameState, d: &GameData, id: BuildingId, my_turn: bool) -> String {
    let x = &s.buildings[&id];
    let rec = &d.buildings[&x.kind];
    let mut line = format!(
        "b{} {} {} {}hp",
        id.0,
        building_name(x.kind),
        pos(x.pos),
        x.hp
    );
    if !x.is_complete {
        let builder = s
            .map
            .footprint(x.pos, rec.footprint)
            .iter()
            .filter_map(|t| s.unit_at(*t))
            .find(|u| u.owner == x.owner && d.units[&u.kind].abilities.contains(Ability::Build))
            .map(|u| u.id);
        match builder {
            Some(v) => {
                let _ = write!(line, ", unfinished: completes at your next turn start (u{} on it; keep it there)", v.0);
            }
            None => line.push_str(", unfinished: needs a Villager on it (it completes at your turn start, or with finish)"),
        }
        return line;
    }
    if !x.is_active {
        line.push_str(", INACTIVE (its Town Center or Mill fell): produces nothing");
    }
    let inc = (rec.food_income, rec.gold_income);
    if inc != (0, 0) {
        let _ = write!(line, ", base income {}f/{}g", inc.0, inc.1);
    }
    if x.has_relic {
        line.push_str(", holds a relic");
    }
    if x.wall_level > 0 {
        let _ = write!(line, ", walls {}", x.wall_level);
    }
    if my_turn && x.is_active {
        let offer = query::train_options(s, d, id);
        if !offer.is_empty() {
            let ok: Vec<String> = offer
                .iter()
                .filter(|(_, _, c)| c.is_ok())
                .map(|(k, c, _)| format!("{} {}", unit_name(*k), cost(*c)))
                .collect();
            if ok.is_empty() {
                let why = offer
                    .iter()
                    .find_map(|(_, _, c)| c.as_ref().err())
                    .map(|e| tidy(&e.to_string()))
                    .unwrap_or_default();
                let _ = write!(line, " | can't train now: {why}");
            } else {
                let _ = write!(line, " | can train: {}", ok.join(", "));
            }
        }
        let fires = query::building_attack_targets(s, d, id);
        if !fires.is_empty() {
            let t: Vec<String> = fires
                .iter()
                .map(|u| short_target(s, AttackTarget::Unit(*u)))
                .collect();
            let _ = write!(line, " | can fire at: {}", t.join(", "));
        }
    }
    line
}

/// `StartResearch` lines the player may issue now, with cost and effect.
fn research_options(s: &GameState, d: &GameData, p: PlayerId) -> Vec<String> {
    let mut out: Vec<(bool, String)> = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for x in s.buildings.values().filter(|x| x.owner == p) {
        for t in d.techs.values().filter(|t| t.building == x.kind) {
            if seen.contains(&t.id) {
                continue;
            }
            let cmd = Command::StartResearch {
                building_id: x.id,
                tech_id: t.id,
            };
            if validate_command(s, d, &cmd).is_ok() {
                seen.insert(t.id);
                let effect = d
                    .library
                    .techs
                    .get(&t.id)
                    .map(|e| e.effect.clone())
                    .unwrap_or_default();
                let toward = t.min_age == s.player(p).age;
                out.push((
                    !toward,
                    format!(
                        "{} at b{} {} ({}, {} Age){}: {}",
                        t.id.as_str(),
                        x.id.0,
                        building_name(x.kind),
                        cost(effective_cost(s, d, p, &CostKind::Research(t.id))),
                        age_name(t.min_age),
                        if toward { ", counts toward Age Up" } else { "" },
                        effect
                    ),
                ));
            }
        }
    }
    out.sort_by_key(|(later, _)| *later);
    out.into_iter().map(|(_, l)| l).collect()
}

/// The hero powers `id` may use this turn: `3 Weakened Resolve (3 units)`.
fn usable_powers(b: &GameState, d: &GameData, id: UnitId) -> Vec<String> {
    let u = &b.units[&id];
    if !d.units[&u.kind].is_hero {
        return Vec::new();
    }
    let civ = aok_engine::systems::hero::hero_civ(d, &u.kind);
    query::hero_powers(b, d, id)
        .into_iter()
        .filter_map(|(i, r)| {
            let units = r.ok()?;
            let cmd = Command::ActivateHeroPower {
                hero_id: id,
                power_index: i,
            };
            validate_command(b, d, &cmd).ok()?;
            let name = civ
                .and_then(|c| d.hero_powers.get(c))
                .and_then(|v| v.get(usize::from(i)))
                .map_or(format!("Power {i}"), |r| r.name.clone());
            Some(format!("{i} {name} ({})", count(units.len(), "unit")))
        })
        .collect()
}

pub fn short_target(s: &GameState, t: AttackTarget) -> String {
    match t {
        AttackTarget::Unit(id) => match s.units.get(&id) {
            Some(u) => format!("u{} {}", id.0, unit_name(u.kind)),
            None => format!("u{}", id.0),
        },
        AttackTarget::Building(id) => match s.buildings.get(&id) {
            Some(x) => format!("b{} {}", id.0, building_name(x.kind)),
            None => format!("b{}", id.0),
        },
    }
}

fn long_target(s: &GameState, t: AttackTarget) -> String {
    let owner = match t {
        AttackTarget::Unit(id) => s.units.get(&id).map(|u| u.owner),
        AttackTarget::Building(id) => s.buildings.get(&id).map(|x| x.owner),
    };
    match owner {
        Some(o) => format!("{} ({})", short_target(s, t), short_player(o)),
        None => short_target(s, t),
    }
}

/// `attack u40 Archers (P1) from (11,4): theirs 100→0 KILLED, yours 100→91`.
pub fn act_text(s: &GameState, _d: &GameData, o: &Opportunity) -> String {
    let from = if o.path.is_empty() {
        "from where it stands".to_owned()
    } else {
        format!("after moving to {}", pos(o.tile))
    };
    match &o.act {
        Act::Attack {
            target,
            target_hp,
            own_hp,
            killed,
            died,
            countered,
            struck_first,
        } => {
            let mut t = format!(
                "attack {} {from}: theirs {}→{}{}, yours {}→{}{}",
                long_target(s, *target),
                target_hp.0,
                target_hp.1,
                if *killed { " KILLED" } else { "" },
                own_hp.0,
                own_hp.1,
                if *died { " DIES" } else { "" }
            );
            if *struck_first {
                t.push_str(" (they strike first)");
            } else if !countered && !killed {
                t.push_str(" (no counter)");
            }
            t
        }
        Act::Convert { target, chance } => format!(
            "convert {} {from}: {}% chance",
            long_target(s, AttackTarget::Unit(*target)),
            (*chance).clamp(0, 100)
        ),
        Act::Heal { target, amount } => format!(
            "heal {} {from}: +{amount} HP",
            short_target(s, AttackTarget::Unit(*target))
        ),
        Act::Merge { target } => format!(
            "merge into {} {from}",
            short_target(s, AttackTarget::Unit(*target))
        ),
        Act::TakeRelic => format!("take the relic at {}", pos(o.tile)),
        Act::DonateRelic { church } => format!(
            "put its relic in {} ({})",
            short_target(s, AttackTarget::Building(*church)),
            pos(o.tile)
        ),
    }
}

/// A message-log entry for the seat (REQUIREMENTS.md §16.8).
pub fn message_text(s: &GameState, m: &MessageLogEntry) -> String {
    let round = m.round;
    let what = match &m.kind {
        MessageKind::TurnIncome { food, gold } => format!("income +{food} food, +{gold} gold"),
        MessageKind::AttackOnOwn {
            attacker_owner,
            target,
            ..
        } => format!(
            "{} attacked your {}",
            player_name(s, *attacker_owner),
            short_target(s, *target)
        ),
        MessageKind::ResearchDone { tech_id } => {
            format!("research complete: {}", tech_name(*tech_id))
        }
        MessageKind::RuinExplored { outcome } => match outcome {
            RuinOutcome::StoredFood => "a Ruin gave stored food".into(),
            RuinOutcome::HiddenGold => "a Ruin gave hidden gold".into(),
            RuinOutcome::LoyalFollower { spawned: Some(k) } => {
                format!("a Ruin gave a loyal {}", unit_name(*k))
            }
            RuinOutcome::LoyalFollower { spawned: None } => {
                "a Ruin's follower found no room to join".into()
            }
            RuinOutcome::Wisdom { granted } => format!("a Ruin granted {}", tech_name(*granted)),
            RuinOutcome::UnitLost => "the unit exploring a Ruin was lost".into(),
        },
        MessageKind::RandomEvent { event } => format!("event: {}", pretty(&format!("{event:?}"))),
        MessageKind::BuildingCaptured {
            building_id,
            new_owner,
        } => format!(
            "{} captured by {}",
            short_target(s, AttackTarget::Building(*building_id)),
            player_name(s, *new_owner)
        ),
        MessageKind::BuildingDeactivated { building_id } => format!(
            "{} is no longer active",
            short_target(s, AttackTarget::Building(*building_id))
        ),
        MessageKind::UnitCapWarning => "unit cap reached".into(),
    };
    format!("round {round}: {what}")
}

// --- Inspect ----------------------------------------------------------------------------------

fn parse_id(text: &str, prefix: char) -> Option<u32> {
    text.strip_prefix(prefix)
        .or_else(|| text.strip_prefix(prefix.to_ascii_uppercase()))?
        .trim()
        .parse()
        .ok()
}

/// `(5,7)`, `5,7` or `5 7`.
pub fn parse_tile(text: &str) -> Option<TilePos> {
    let t = text.trim().trim_start_matches('(').trim_end_matches(')');
    let mut it = t
        .split(|c: char| c == ',' || c.is_whitespace())
        .filter(|s| !s.is_empty());
    let x = it.next()?.parse().ok()?;
    let y = it.next()?.parse().ok()?;
    it.next().is_none().then(|| TilePos::new(x, y))
}

fn inspect_unit(b: &mut GameState, d: &GameData, id: UnitId, p: PlayerId) -> String {
    let u = b.units[&id].clone();
    let rec = &d.units[&u.kind];
    let own = u.owner == p;
    let mut o = String::new();
    let _ = writeln!(o, "{}", unit_line(b, d, &u, own));
    let _ = writeln!(
        o,
        "Type {:?}, category {:?}, sight {}, battles {}{}.",
        rec.unit_type,
        rec.category,
        unit_sight(b, d, &u, true),
        u.battles_entered,
        if rec.is_hero { ", hero" } else { "" }
    );
    let abilities: Vec<String> = rec
        .abilities
        .iter()
        .map(|a| match d.library.abilities.get(&a) {
            Some(t) => format!("{} ({})", t.name, t.text),
            None => pretty(&text::enum_name(&a)),
        })
        .collect();
    if !abilities.is_empty() {
        let _ = writeln!(o, "Abilities: {}.", abilities.join("; "));
    }
    if !own {
        if let Some(t) = u.pos {
            let _ = writeln!(o, "Terrain under it: {}.", tile_terrain_text(b, d, t));
        }
        return o;
    }
    let my_turn = b.active_player == p && b.outcome.is_none();
    if !my_turn {
        return o;
    }
    let _ = writeln!(o, "Status: {}.", unit_status(b, &u));
    if can_move(b, id).is_ok() {
        let tiles: Vec<TilePos> = reachable_paths(b, d, id).into_keys().collect();
        let _ = writeln!(
            o,
            "Can move to {} tiles this turn: {}",
            tiles.len(),
            text::tile_runs(&tiles)
        );
    }
    let acts = reach::opportunities(b, d, id);
    if acts.is_empty() {
        let _ = writeln!(
            o,
            "Nothing to attack, convert, heal, merge or carry within reach this turn."
        );
    } else {
        let _ = writeln!(o, "Can do this turn (best tile for each):");
        for a in &acts {
            let _ = writeln!(o, "  {}", act_text(b, d, a));
        }
    }
    if rec.abilities.contains(Ability::Build) && !u.has_acted {
        let me = b.player(p).clone();
        let _ = writeln!(
            o,
            "Build this turn (cost; anchors it can reach, nearest first):"
        );
        for (kind, brec) in d.buildings.iter().filter(|(_, r)| r.min_age <= me.age) {
            if brec.experiment.is_some() {
                continue;
            }
            let c = effective_cost(b, d, p, &CostKind::Build(*kind));
            let sites = reach::build_sites(b, d, id, *kind);
            if sites.is_empty() {
                continue;
            }
            let afford = me.food >= c.food && me.gold >= c.gold;
            let shown: Vec<String> = sites
                .iter()
                .take(8)
                .map(|(t, path)| {
                    if path.is_empty() {
                        format!("{} here", pos(*t))
                    } else {
                        pos(*t)
                    }
                })
                .collect();
            let _ = writeln!(
                o,
                "  {} ({}{}): {}{}",
                text::enum_name(kind),
                cost(c),
                if afford { "" } else { ", CAN'T AFFORD" },
                shown.join(" "),
                if sites.len() > 8 {
                    format!(" (+{} more)", sites.len() - 8)
                } else {
                    String::new()
                }
            );
        }
        if let Some(here) = u.pos {
            let sites = reach::town_sites(b, d, p, here);
            if !sites.is_empty() {
                let s: Vec<String> = sites
                    .iter()
                    .map(|(t, score)| {
                        let turns = reach::turns_to(b, d, id, *t)
                            .map_or("unreachable".into(), |n| format!("{n} turn(s)"));
                        format!("{} (resources {score}, {turns})", pos(*t))
                    })
                    .collect();
                let _ = writeln!(
                    o,
                    "Best Town Center sites in explored land (walk there with toward, then build): {}",
                    s.join(", ")
                );
            }
        }
    }
    let mut others = Vec::new();
    let ok = |cmd: &Command| validate_command(b, d, cmd).is_ok();
    if ok(&Command::FinishBuilding { builder_id: id }) {
        others.push("finish the building under it (finish order)".to_owned());
    }
    if let Some(bl) = u.pos.and_then(|t| b.building_at(t)).map(|x| x.id) {
        if ok(&Command::RepairBuilding {
            builder_id: id,
            target_id: bl,
        }) {
            let c = aok_engine::modifier::repair_cost(b, d, p, bl);
            others.push(format!("repair b{} for {} (repair order)", bl.0, cost(c)));
        }
        if ok(&Command::DemolishBuilding {
            builder_id: id,
            target_id: bl,
        }) {
            let (gone, refund) = demolition(b, d, bl);
            others.push(format!(
                "demolish b{} (and {} anchored town buildings) for {} back (demolish order)",
                bl.0,
                gone.len() - 1,
                cost(refund)
            ));
        }
    }
    if rec.is_hero {
        let civ = aok_engine::systems::hero::hero_civ(d, &u.kind);
        for (i, r) in query::hero_powers(b, d, id) {
            let rec = civ
                .and_then(|c| d.hero_powers.get(c))
                .and_then(|v| v.get(usize::from(i)));
            let name = rec.map_or(format!("Power {i}"), |r| r.name.clone());
            let desc = rec
                .and_then(|r| d.library.hero_powers.get(&r.name))
                .cloned()
                .unwrap_or_default();
            let cmd = Command::ActivateHeroPower {
                hero_id: id,
                power_index: i,
            };
            let state = match (&r, validate_command(b, d, &cmd)) {
                (Ok(units), Ok(())) => {
                    format!(
                        "USABLE now (power {i}), affects {}",
                        count(units.len(), "unit")
                    )
                }
                (Err(e), _) => format!("not now: {}", tidy(&e.to_string())),
                (_, Err(e)) => format!("not now: {}", tidy(&e.to_string())),
            };
            let needs = rec.map_or("", |r| power_condition(r.condition));
            others.push(format!("hero power {i} {name}: {desc}{needs} — {state}"));
        }
    }
    if !others.is_empty() {
        let _ = writeln!(o, "Other actions:");
        for x in others {
            let _ = writeln!(o, "  {x}");
        }
    }
    o
}

/// "1 unit", "3 units".
fn count(n: usize, what: &str) -> String {
    format!("{n} {what}{}", if n == 1 { "" } else { "s" })
}

/// When a hero power may be used (REQUIREMENTS.md §8.1).
fn power_condition(c: aok_engine::data::hero_power::PowerCondition) -> &'static str {
    use aok_engine::data::hero_power::PowerCondition as C;
    match c {
        C::Always => "",
        C::HasVisibleEnemies => " (needs an enemy in the hero's sight)",
        C::HasAdjOrDiagEnemies => " (needs an enemy on one of the 8 tiles around the hero)",
        C::HasAdjacentOwn => " (needs an own unit beside the hero, N/E/S/W)",
        C::HasAdjDiagOwn => " (needs an own unit on one of the 8 tiles around the hero)",
        C::HasVisibleOwnRanged => " (needs an own ranged unit in the hero's sight)",
        C::IsOnTownCenter => " (the hero must stand on an own completed Town Center)",
        C::HasVisibleOwn => " (needs an own unit in the hero's sight)",
    }
}

fn inspect_building(b: &GameState, d: &GameData, id: BuildingId, p: PlayerId) -> String {
    let x = &b.buildings[&id];
    let rec = &d.buildings[&x.kind];
    let mut o = String::new();
    let own = x.owner == p;
    let _ = writeln!(
        o,
        "b{} {} ({}) at {}, {}×{}, {} HP, DEF {}{}{}",
        id.0,
        building_name(x.kind),
        player_name(b, x.owner),
        pos(x.pos),
        rec.footprint,
        rec.footprint,
        x.hp,
        effective_def(b, d, AttackTarget::Building(id), None),
        if x.is_complete { "" } else { ", unfinished" },
        if x.is_active { "" } else { ", inactive" }
    );
    let _ = writeln!(
        o,
        "Base income {} food, {} gold (scales with HP). A unit standing on it gets +{}% DEF.",
        rec.food_income, rec.gold_income, rec.defense_boost
    );
    if !own || b.active_player != p || b.outcome.is_some() {
        return o;
    }
    let train = query::train_options(b, d, id);
    if !train.is_empty() {
        let _ = writeln!(o, "Trains (unit: cost, ATK/DEF/range/move — status):");
        for (k, c, check) in train {
            let u = &d.units[&k];
            let _ = writeln!(
                o,
                "  {} ({}): {}, {}/{}/{}/{} — {}",
                k.as_str(),
                unit_name(k),
                cost(c),
                u.attack_stat,
                u.defense_stat,
                u.attack_range,
                u.speed,
                match check {
                    Ok(()) => "can train now".into(),
                    Err(e) => tidy(&e.to_string()),
                }
            );
        }
    }
    let me = b.player(p);
    let mut techs: Vec<_> = d.techs.values().filter(|t| t.building == x.kind).collect();
    techs.sort_by_key(|t| (t.min_age, t.id));
    if !techs.is_empty() {
        let _ = writeln!(o, "Research here:");
        for t in techs {
            let cmd = Command::StartResearch {
                building_id: id,
                tech_id: t.id,
            };
            let status = if me.researched_techs.contains(&t.id) {
                "done".to_owned()
            } else if matches!(&me.pending_research, Some(r) if r.kind == PendingKind::Tech(t.id)) {
                "in progress".to_owned()
            } else {
                match validate_command(b, d, &cmd) {
                    Ok(()) => "CAN START NOW".to_owned(),
                    Err(e) => tidy(&e.to_string()),
                }
            };
            let effect = d
                .library
                .techs
                .get(&t.id)
                .map(|e| e.effect.clone())
                .unwrap_or_default();
            let _ = writeln!(
                o,
                "  {} ({} Age, {}): {effect} — {status}",
                t.id.as_str(),
                age_name(t.min_age),
                cost(effective_cost(b, d, p, &CostKind::Research(t.id)))
            );
        }
    }
    let fires = query::building_attack_targets(b, d, id);
    if !fires.is_empty() {
        let t: Vec<String> = fires
            .iter()
            .map(|u| long_target(b, AttackTarget::Unit(*u)))
            .collect();
        let _ = writeln!(o, "Can fire at (fire order): {}", t.join(", "));
    }
    let walls = Command::UpgradeWalls { building_id: id };
    if b.config.tc_walls && x.kind == BuildingKind::TownCenter {
        let _ = writeln!(
            o,
            "Walls level {}: {}",
            x.wall_level,
            match validate_command(b, d, &walls) {
                Ok(()) => "next level available (walls order)".to_owned(),
                Err(e) => tidy(&e.to_string()),
            }
        );
    }
    o
}

fn tile_terrain_text(s: &GameState, d: &GameData, t: TilePos) -> String {
    let tt = s.map.terrain(t);
    let r = &d.terrain[tt];
    format!(
        "{} (move cost {}, DEF {:+}%, ranged range {:+}, sight {:+})",
        terrain_name(s, t),
        r.speed_cost.map_or("impassable".into(), |c| c.to_string()),
        r.defense_boost,
        r.range_boost,
        r.sight_boost
    )
}

fn inspect_tile(b: &GameState, d: &GameData, t: TilePos, p: PlayerId) -> String {
    let vis = b.visibility[&b.team_of(p)].get(&b.map, t);
    if vis == VisibilityState::Blackmap {
        return format!("{} is unexplored.", pos(t));
    }
    let mut o = format!("{}: {}", pos(t), tile_terrain_text(b, d, t));
    let allowed: Vec<String> = d.terrain[b.map.terrain(t)]
        .buildings_allowed
        .iter()
        .map(|c| format!("{c:?}"))
        .collect();
    let _ = write!(o, ", buildings allowed: {}", allowed.join("/"));
    if let Some(k) = b.map.resource_tiles.get(&t) {
        let _ = write!(
            o,
            ", {}",
            match k {
                ResourceTileKind::Wheat => "wheat (Mill site)",
                ResourceTileKind::GoldDeposit => "gold deposit (Mine site)",
            }
        );
    }
    if vis == VisibilityState::Visible && b.map.relics.contains(&t) {
        o.push_str(", a relic");
    }
    if b.known_ruin_at(b.team_of(p), t) {
        o.push_str(", a Ruin");
    }
    if vis != VisibilityState::Visible {
        o.push_str(" (in fog: not in sight now; as last seen)");
    }
    if let Some(u) = b.unit_at(t) {
        let _ = write!(o, "\nUnit: {}", unit_line(b, d, u, u.owner == p));
    }
    if let Some(x) = b.building_at(t) {
        let _ = write!(
            o,
            "\nBuilding: b{} {} ({})",
            x.id.0,
            building_name(x.kind),
            player_name(b, x.owner)
        );
    }
    o
}
