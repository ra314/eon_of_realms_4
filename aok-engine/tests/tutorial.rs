//! The tutorial lessons (`Design Docs/TUTORIAL.md` §8): every mission loads and sets up, and
//! each lesson's solution, played through the engine with the scripted seats taking their turns,
//! wins it by the day the lesson is meant to take.

use aok_engine::ai::{AiData, AiPlayer};
use aok_engine::command::{Command, RelicSource};
use aok_engine::data::building::BuildingKind;
use aok_engine::data::map::{MapFile, TilePos};
use aok_engine::data::unit::Ability;
use aok_engine::data::{GameData, MapId, TechId, UnitKind};
use aok_engine::events::{GameEvent, MessageKind, RuinOutcome};
use aok_engine::mission::{self, MissionFile, ObjectiveRole};
use aok_engine::mutation::{apply_command, setup_match};
use aok_engine::state::{AttackTarget, BuildingId, GameState, PlayerId, UnitId};
use aok_engine::systems::movement::find_path;
use std::collections::BTreeMap;
use std::sync::LazyLock;

static DATA: LazyLock<GameData> = LazyLock::new(GameData::load_test);
static AI: LazyLock<AiData> = LazyLock::new(AiData::shipped);
const ME: PlayerId = PlayerId(0);

fn t(x: u16, y: u16) -> TilePos {
    TilePos::new(x, y)
}

fn map_for(m: &MissionFile) -> MapFile {
    let path = format!("{}/../Maps/{}.txt", env!("CARGO_MANIFEST_DIR"), m.map);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    MapFile::from_json(MapId::new(&m.map), &text, &DATA).unwrap()
}

/// A lesson being played: the state, the seats' scripts, and every event so far.
struct Lesson {
    state: GameState,
    ai: BTreeMap<PlayerId, AiPlayer>,
    events: Vec<GameEvent>,
}

impl Lesson {
    fn start(id: &str) -> Self {
        Self::start_mission(mission::lesson(id).unwrap_or_else(|| panic!("no lesson {id}")))
    }

    fn start_mission(m: MissionFile) -> Self {
        let (state, events) = setup_match(m.match_config(1), &map_for(&m), &DATA).unwrap();
        let ai = (0..state.players.len())
            .map(|i| PlayerId(i as u8))
            .filter_map(|p| AiPlayer::for_seat(&state, p, &AI).map(|a| (p, a)))
            .collect();
        Self { state, ai, events }
    }

    fn day(&self) -> u32 {
        self.state.round_number
    }

    fn cmd(&mut self, c: Command) {
        match apply_command(&mut self.state, &DATA, &c) {
            Ok(ev) => self.events.extend(ev),
            Err(e) => panic!("day {}: {c:?} refused: {e}", self.day()),
        }
    }

    fn unit(&self, pos: TilePos) -> UnitId {
        self.state
            .unit_at(pos)
            .unwrap_or_else(|| panic!("day {}: no unit at {pos:?}", self.day()))
            .id
    }

    fn building(&self, pos: TilePos) -> BuildingId {
        self.state
            .building_at(pos)
            .unwrap_or_else(|| panic!("day {}: no building at {pos:?}", self.day()))
            .id
    }

    /// Moves the unit on `from` to `to` by the cheapest path.
    fn go(&mut self, from: TilePos, to: TilePos) {
        let id = self.unit(from);
        let path = find_path(&self.state, &DATA, id, to)
            .unwrap_or_else(|| panic!("day {}: {from:?} cannot reach {to:?}", self.day()));
        self.cmd(Command::MoveUnit { unit_id: id, path });
    }

    fn build(&mut self, at: TilePos, kind: BuildingKind) {
        let builder_id = self.unit(at);
        self.cmd(Command::BuildBuilding {
            builder_id,
            kind,
            pos: at,
        });
    }

    fn train(&mut self, at: TilePos, kind: UnitKind) {
        let building_id = self.building(at);
        self.cmd(Command::TrainUnit { building_id, kind });
    }

    fn research(&mut self, at: TilePos, tech: &str) {
        let building_id = self.building(at);
        self.cmd(Command::StartResearch {
            building_id,
            tech_id: TechId::from_name(tech).unwrap(),
        });
    }

    /// Ends the day: the other seats play their turns, until it is the human's again.
    fn end_day(&mut self) {
        self.cmd(Command::EndTurn);
        let mut guard = 0;
        while self.state.outcome.is_none() && self.state.active_player != ME {
            guard += 1;
            assert!(guard < 500, "the scripted seats never ended their turn");
            let p = self.state.active_player;
            let ai = self.ai.get_mut(&p).expect("an AI seat");
            let c = ai.next_command(&self.state, &DATA);
            match apply_command(&mut self.state, &DATA, &c) {
                Ok(ev) => self.events.extend(ev),
                Err(e) => {
                    assert_ne!(c, Command::EndTurn, "{e}");
                    ai.refused(&self.state, &DATA, &c);
                }
            }
        }
    }

    fn met(&self, i: usize) -> bool {
        self.state.mission.met[i]
    }

    fn assert_won(&self, by_day: u32) {
        let outcome = self.state.outcome.as_ref().unwrap_or_else(|| {
            panic!(
                "not won by day {}: {:?}\n{}",
                self.day(),
                self.state.mission.met,
                self.dump()
            )
        });
        assert_eq!(outcome.winner, ME);
        assert!(self.day() <= by_day, "won on day {}", self.day());
    }

    /// Every unit and building, for failure messages.
    fn dump(&self) -> String {
        let mut out = String::new();
        for u in self.state.units.values() {
            out += &format!("  P{} {} {:?} hp {}\n", u.owner.0, u.kind, u.pos, u.hp);
        }
        for b in self.state.buildings.values() {
            out += &format!("  P{} {:?} {:?} hp {}\n", b.owner.0, b.kind, b.pos, b.hp);
        }
        out
    }

    /// Moves the unit on `from` as far toward `goal` as it gets today; returns where it ends.
    fn toward(&mut self, from: TilePos, goal: TilePos) -> TilePos {
        let id = self.unit(from);
        let reach = aok_engine::systems::movement::reachable_paths(&self.state, &DATA, id);
        let Some((to, path)) = reach
            .iter()
            .min_by_key(|(p, path)| (self.state.map.manhattan(**p, goal), path.len()))
            .map(|(p, path)| (*p, path.clone()))
        else {
            return from;
        };
        if self.state.map.manhattan(to, goal) >= self.state.map.manhattan(from, goal) {
            return from;
        }
        self.cmd(Command::MoveUnit { unit_id: id, path });
        to
    }

    fn hp(&self, pos: TilePos) -> u32 {
        self.state.unit_at(pos).map_or(0, |u| u.hp)
    }
}

#[test]
fn every_lesson_loads_and_sets_up() {
    let lessons = mission::lessons().unwrap();
    assert_eq!(lessons.len(), 8);
    for m in &lessons {
        let (state, _) = setup_match(m.match_config(1), &map_for(m), &DATA)
            .unwrap_or_else(|e| panic!("{}: {e}", m.id));
        assert!(state.outcome.is_none(), "{} ended at setup", m.id);
        assert_eq!(state.mission.met.len(), m.objectives.len());
        // Nothing to do is already done, except staying alive.
        for (o, met) in m.objectives.iter().zip(&state.mission.met) {
            let survives = matches!(o.kind, mission::ObjectiveKind::UnitSurvives { .. });
            assert_eq!(
                *met,
                survives && o.role == ObjectiveRole::Primary,
                "{}: {}",
                m.id,
                o.text
            );
        }
        // Scripted groups found their units.
        for (i, seat) in m.players.iter().enumerate() {
            if let mission::Controller::Scripted { groups } = &seat.controller {
                for g in groups {
                    for pos in &g.units {
                        let u = state
                            .unit_at(*pos)
                            .unwrap_or_else(|| panic!("{}: no unit for a group at {pos:?}", m.id));
                        assert_eq!(u.owner, PlayerId(i as u8), "{}", m.id);
                    }
                }
            }
        }
    }
}

#[test]
fn a_dormant_lesson_plays_on_without_ending() {
    // Lesson 3's enemy has nothing in reach; ending days never ends the mission by itself.
    let mut l = Lesson::start("03_town");
    for _ in 0..5 {
        l.end_day();
    }
    assert!(l.state.outcome.is_none());
    assert_eq!(l.day(), 6);
}

#[test]
fn lesson_1_the_road() {
    let mut l = Lesson::start("01_road");
    // Day 1: Joan down the road; a Militia toward the hill with the Ruin.
    l.go(t(1, 6), t(8, 6));
    l.go(t(1, 5), t(4, 5));
    l.go(t(1, 7), t(4, 7));
    l.end_day();
    l.go(t(8, 6), t(15, 6));
    l.go(t(4, 5), t(6, 4)); // the Goat
    l.go(t(4, 7), t(8, 7));
    l.end_day();
    assert!(!l.met(0));
    l.go(t(6, 4), t(9, 4));
    l.go(t(8, 7), t(11, 7));
    // Arriving wins at once.
    l.go(t(15, 6), t(20, 6));
    l.assert_won(3);
}

#[test]
fn lesson_1_bonus_pickups_and_a_kind_ruin() {
    let mut l = Lesson::start("01_road");
    let food = l.state.player(ME).food;
    let (mut a, mut b) = (t(1, 5), t(1, 7));
    for _ in 0..6 {
        a = l.toward(a, t(6, 4));
        if a == t(6, 4) {
            break;
        }
        b = l.toward(b, t(13, 7));
        l.end_day();
    }
    assert_eq!(a, t(6, 4), "the Goat");
    for _ in 0..6 {
        if b != t(13, 7) {
            b = l.toward(b, t(13, 7));
        }
        if a != t(12, 3) {
            a = l.toward(a, t(12, 3));
        }
        if a == t(12, 3) && b == t(13, 7) {
            break;
        }
        l.end_day();
    }
    let ruin = l.events.iter().find_map(|e| match e {
        GameEvent::Message(m) => match &m.kind {
            MessageKind::RuinExplored { outcome } => Some(outcome.clone()),
            _ => None,
        },
        _ => None,
    });
    assert_eq!(ruin, Some(RuinOutcome::HiddenGold), "the seed's Ruin");
    l.cmd(Command::EndTurn);
    assert!(l.met(2));
    assert!(l.state.player(ME).food >= food + 100);
}

#[test]
fn lesson_2_bandits() {
    let mut l = Lesson::start("02_bandits");
    let mut day = 0;
    // Fight toward the bandits with everything, attacking whatever each unit can reach; the
    // test plays a simple greedy plan, as a careless player might.
    while l.state.outcome.is_none() && day < 8 {
        day += 1;
        greedy_day(&mut l);
        if l.state.outcome.is_none() {
            l.end_day();
        }
    }
    l.assert_won(6);
}

/// Each own unit: attack the weakest enemy it can hit from where it stands, else move to the
/// reachable tile nearest an enemy and attack from there if it can. Joan, Monks and Villagers
/// stay back.
fn greedy_day(l: &mut Lesson) {
    greedy_day_at(l, &|_| true);
}

/// `greedy_day`, attacking only the buildings `hit` allows.
fn greedy_day_at(l: &mut Lesson, hit: &dyn Fn(TilePos) -> bool) {
    let mine: Vec<UnitId> = l
        .state
        .units
        .values()
        .filter(|u| {
            let r = &DATA.units[&u.kind];
            u.owner == ME
                && !r.is_hero
                && r.heal_amount == 0
                && !r.abilities.contains(Ability::Build)
        })
        .map(|u| u.id)
        .collect();
    for id in mine {
        if l.state.outcome.is_some() {
            return;
        }
        let Some(u) = l.state.units.get(&id).cloned() else {
            continue;
        };
        if u.has_acted || u.is_newly_trained {
            continue;
        }
        if try_attack(l, id, hit) {
            continue;
        }
        let enemies: Vec<TilePos> = l
            .state
            .units
            .values()
            .filter(|e| e.owner != ME)
            .filter_map(|e| e.pos)
            .chain(
                l.state
                    .buildings
                    .values()
                    .filter(|b| b.owner != ME && hit(b.pos))
                    .map(|b| b.pos),
            )
            .collect();
        let reach = aok_engine::systems::movement::reachable_paths(&l.state, &DATA, id);
        let best = reach.iter().min_by_key(|(p, _)| {
            enemies
                .iter()
                .map(|e| l.state.map.manhattan(**p, *e))
                .min()
                .unwrap_or(0)
        });
        if let Some((_, path)) = best {
            l.cmd(Command::MoveUnit {
                unit_id: id,
                path: path.clone(),
            });
            try_attack(l, id, hit);
        }
    }
}

fn try_attack(l: &mut Lesson, id: UnitId, hit: &dyn Fn(TilePos) -> bool) -> bool {
    let targets: Vec<AttackTarget> = l
        .state
        .units
        .values()
        .filter(|e| e.owner != ME)
        .map(|e| AttackTarget::Unit(e.id))
        .chain(
            l.state
                .buildings
                .values()
                .filter(|b| b.owner != ME && hit(b.pos))
                .map(|b| AttackTarget::Building(b.id)),
        )
        .collect();
    let best = targets
        .into_iter()
        .map(|target| Command::Attack {
            attacker_id: id,
            target,
        })
        .filter(|c| aok_engine::mutation::validate_command(&l.state, &DATA, c).is_ok())
        .min_by_key(|c| match c {
            Command::Attack {
                target: AttackTarget::Unit(u),
                ..
            } => l.state.units[u].hp,
            _ => 1000,
        });
    match best {
        Some(c) => {
            l.cmd(c);
            true
        }
        None => false,
    }
}

#[test]
fn lesson_3_a_town() {
    let mut l = Lesson::start("03_town");
    // Day 1: the Town Center; the others set out for the Wheat and the gold.
    l.go(t(11, 8), t(10, 8));
    l.build(t(10, 8), BuildingKind::TownCenter);
    l.go(t(9, 9), t(7, 9));
    let miner = l.toward(t(11, 9), t(12, 4));
    l.end_day();
    assert!(l.met(0));
    // Day 2: Mill and Mine; the first builder heads for the fields.
    l.go(t(7, 9), t(6, 8));
    l.build(t(6, 8), BuildingKind::Mill);
    l.go(miner, t(12, 4));
    l.build(t(12, 4), BuildingKind::Mine);
    l.go(t(10, 8), t(7, 8));
    l.end_day();
    // Day 3: two Farms beside the Mill.
    l.build(t(7, 8), BuildingKind::Farm);
    l.go(t(6, 8), t(6, 7));
    l.build(t(6, 7), BuildingKind::Farm);
    l.end_day();
    assert!(l.met(4), "the bonus income");
    l.assert_won(4);
}

#[test]
fn lesson_4_call_to_arms() {
    let mut l = Lesson::start("04_call_to_arms");
    // Day 1: a Barracks north of the Town Center.
    l.go(t(9, 7), t(10, 7));
    l.build(t(10, 7), BuildingKind::Barracks);
    l.end_day();
    // Day 2: the first Militia (the raid comes the morning after day 3 starts).
    l.go(t(10, 7), t(9, 7));
    l.train(t(10, 7), UnitKind::Militia);
    l.end_day();
    assert_eq!(l.state.mission.spawned, [true], "the raid on day 3");
    // Day 3: the recruit steps off; a second one.
    l.go(t(10, 7), t(10, 6));
    l.train(t(10, 7), UnitKind::Militia);
    // Seven units: the cap. A Villager cannot be trained now.
    assert_eq!(l.state.player(ME).unit_cap, 7);
    let tc = l.building(t(10, 8));
    assert!(
        aok_engine::mutation::validate_command(
            &l.state,
            &DATA,
            &Command::TrainUnit {
                building_id: tc,
                kind: UnitKind::Villager
            }
        )
        .is_err()
    );
    l.end_day();
    assert!(l.met(1));
    let mut day = 0;
    while l.state.outcome.is_none() && day < 8 {
        day += 1;
        greedy_day(&mut l);
        if l.state.outcome.is_none() {
            l.end_day();
        }
    }
    l.assert_won(10);
}

#[test]
fn lesson_4_raiders_cannot_be_beaten_before_they_come() {
    let mut l = Lesson::start("04_call_to_arms");
    // Without training, the raid never comes and the scout alone is not the raid.
    for _ in 0..3 {
        l.end_day();
    }
    assert_eq!(l.state.mission.spawned, [false]);
    assert!(!l.met(2));
}

#[test]
fn lesson_5_a_new_age() {
    let mut l = Lesson::start("05_new_age");
    let tc = t(10, 8);
    l.research(tc, "LOOM");
    // Cancelling refunds in full.
    let gold = l.state.player(ME).gold;
    l.cmd(Command::CancelResearch);
    assert_eq!(l.state.player(ME).gold - gold, 150);
    l.research(tc, "LOOM");
    l.end_day();
    l.research(tc, "TOWN_SCOUTS");
    l.end_day();
    l.research(t(10, 7), "WEAPONSMITHS");
    l.end_day();
    l.cmd(Command::BeginAgeAdvance);
    l.end_day();
    assert!(l.met(0) && l.met(2), "Feudal on day 5");
    // The Militia became Men-at-Arms.
    assert_eq!(l.state.unit_at(t(12, 8)).unwrap().kind, UnitKind::MenAtArms);
    l.go(t(11, 9), t(11, 8));
    l.build(t(11, 8), BuildingKind::Market);
    l.end_day();
    l.assert_won(6);
}

#[test]
fn lesson_6_faith() {
    let l = play_lesson_6(mission::lesson("06_faith").unwrap());
    l.assert_won(10);
    assert!(l.met(3), "the seed's first conversion succeeds");
}

#[test]
#[ignore]
fn find_lesson_6_seed() {
    for seed in 1..60 {
        let mut m = mission::lesson("06_faith").unwrap();
        m.seed = seed;
        let l = play_lesson_6(m);
        println!(
            "seed {seed}: won {} converted {}",
            l.state.outcome.is_some(),
            l.met(3)
        );
    }
}

fn play_lesson_6(m: MissionFile) -> Lesson {
    let mut l = Lesson::start_mission(m);
    // Day 1: merge the wounded Longswordsmen.
    let a = l.unit(t(7, 6));
    let b = l.unit(t(7, 7));
    l.cmd(Command::MergeUnit {
        initiator_id: a,
        target_id: b,
    });
    assert_eq!(l.hp(t(7, 7)), 85);
    let mut day = 0;
    let mut converted = false;
    while l.state.outcome.is_none() && day < 10 {
        day += 1;
        // Monks: one fetches the relic, the other tries to convert.
        relic_run(&mut l);
        if !converted {
            converted = convert_try(&mut l);
        }
        greedy_day(&mut l);
        if l.state.outcome.is_none() {
            l.end_day();
        }
    }
    l
}

/// The Monk carrying (or fetching) the relic: toward it, Capture, home, Donate.
fn relic_run(l: &mut Lesson) {
    let relic = t(16, 11);
    let church = t(5, 6);
    let monks: Vec<UnitId> = l
        .state
        .units
        .values()
        .filter(|u| u.owner == ME && u.kind == UnitKind::Monks)
        .map(|u| u.id)
        .collect();
    let Some(&id) = monks
        .iter()
        .find(|m| l.state.units[m].carried_relic)
        .or(monks.first())
    else {
        return;
    };
    let u = l.state.units[&id].clone();
    let goal = if u.carried_relic { church } else { relic };
    if u.pos != Some(goal) {
        let reach = aok_engine::systems::movement::reachable_paths(&l.state, &DATA, id);
        if let Some((_, path)) = reach
            .iter()
            .min_by_key(|(p, _)| l.state.map.manhattan(**p, goal))
        {
            l.cmd(Command::MoveUnit {
                unit_id: id,
                path: path.clone(),
            });
        }
    }
    let u = &l.state.units[&id];
    if u.pos == Some(relic) && !u.carried_relic {
        l.cmd(Command::CaptureRelic {
            monk_id: id,
            from: RelicSource::Tile,
        });
    } else if u.pos == Some(church) && u.carried_relic {
        let church_id = l.building(church);
        l.cmd(Command::DonateRelic {
            monk_id: id,
            church_id,
        });
    }
}

/// The second Monk walks toward the nearest enemy and tries to convert it; true once one
/// converts.
fn convert_try(l: &mut Lesson) -> bool {
    let Some(monk_id) = l
        .state
        .units
        .values()
        .filter(|u| u.owner == ME && u.kind == UnitKind::Monks)
        .map(|u| u.id)
        .nth(1)
    else {
        return false;
    };
    let try_now = |l: &mut Lesson| {
        let targets: Vec<UnitId> = l
            .state
            .units
            .values()
            .filter(|u| u.owner != ME)
            .map(|u| u.id)
            .collect();
        for target_id in targets {
            let c = Command::Convert { monk_id, target_id };
            if aok_engine::mutation::validate_command(&l.state, &DATA, &c).is_ok() {
                l.cmd(c);
                return true;
            }
        }
        false
    };
    if !try_now(l) {
        let at = l.state.units[&monk_id].pos.unwrap();
        let nearest = l
            .state
            .units
            .values()
            .filter(|u| u.owner != ME)
            .filter_map(|u| u.pos)
            .min_by_key(|p| l.state.map.manhattan(at, *p));
        if let Some(goal) = nearest {
            l.toward(at, goal);
            try_now(l);
        }
    }
    l.state.mission.conversions > 0
}

#[test]
fn lesson_7_siege() {
    let mut l = Lesson::start("07_siege");
    let flag = t(18, 8);
    let mut day = 0;
    while l.state.outcome.is_none() && day < 14 {
        day += 1;
        // The army hits the Town Center alone, so the town is left to capture.
        greedy_day_at(&mut l, &|p| p == flag);
        // Once the Town Center is down, a Villager builds one on the white flag.
        if l.state.building_at(flag).is_none()
            && let Some(at) = l
                .state
                .units
                .values()
                .filter(|u| u.owner == ME && u.kind == UnitKind::Villager)
                .find_map(|u| u.pos)
        {
            let at = if at == flag { at } else { l.toward(at, flag) };
            if at == flag {
                l.build(flag, BuildingKind::TownCenter);
            }
        }
        if l.state.outcome.is_none() {
            l.end_day();
        }
    }
    l.assert_won(14);
    // The Barracks, Stable and Tower came with it.
    for p in [t(17, 8), t(18, 7), t(17, 7)] {
        assert_eq!(l.state.building_at(p).map(|b| b.owner), Some(ME), "{p:?}");
    }
}

#[test]
fn lesson_8_milestones_follow_a_standard_opening() {
    let mut l = Lesson::start("08_first_match");
    assert_eq!(l.state.unit_at(t(3, 2)).unwrap().kind, UnitKind::JoanOfArc);
    l.build(t(2, 2), BuildingKind::TownCenter);
    l.end_day();
    assert!(l.met(0), "Town Center by day 2");
    assert!(l.state.outcome.is_none());
    for _ in 0..4 {
        l.end_day();
    }
    assert!(l.state.outcome.is_none(), "milestones never end the match");
}
