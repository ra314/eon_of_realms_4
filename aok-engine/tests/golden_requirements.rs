//! Golden tests: the data in `aok-engine/data/` matches the tables in REQUIREMENTS.md.
//!
//! Tables are parsed from the document itself, so a change on either side that breaks parity
//! fails here. Prose-only rules (some tech and hero-power effects) are transcribed below.

use aok_engine::data::building::BuildingKind;
use aok_engine::data::civ::{CostModifierTarget, ResourceBonus};
use aok_engine::data::hero_power::{PowerCondition, PowerEffect, PowerScope};
use aok_engine::data::random::{RandomEventEffect, RandomEventKind, RuinOutcomeKind};
use aok_engine::data::tech::{
    CostTarget, MatchupTarget, StatKind, TechEffect, UnitTargetPredicate,
};
use aok_engine::data::terrain::TerrainSpecial;
use aok_engine::data::unit::{Ability, UnitType};
use aok_engine::data::{Age, GameData, TechId, UnitKind};
use aok_engine::data::{CivId, TerrainType};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

static DOC: LazyLock<String> = LazyLock::new(|| {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../Design Docs/REQUIREMENTS.md"
    );
    std::fs::read_to_string(path).expect("read REQUIREMENTS.md")
});
static DATA: LazyLock<GameData> = LazyLock::new(GameData::load_test);

/// The body rows of the `nth` (0-based) table after the line starting with `anchor`.
fn table(anchor: &str, nth: usize) -> Vec<Vec<String>> {
    let lines: Vec<&str> = DOC.lines().collect();
    let start = lines
        .iter()
        .position(|l| l.starts_with(anchor))
        .unwrap_or_else(|| panic!("no line starting with {anchor:?}"));
    let mut tables: Vec<Vec<Vec<String>>> = Vec::new();
    let mut in_table = false;
    for line in &lines[start + 1..] {
        if line.starts_with('|') {
            if !in_table {
                tables.push(Vec::new());
                in_table = true;
            }
            let cells = line
                .trim()
                .trim_matches('|')
                .split('|')
                .map(clean)
                .collect();
            tables.last_mut().unwrap().push(cells);
        } else {
            in_table = false;
            if tables.len() > nth {
                break;
            }
        }
    }
    let rows = tables.into_iter().nth(nth).expect("table not found");
    rows.into_iter().skip(2).collect() // header and separator
}

/// The first line after `anchor` that starts with `prefix`.
fn line_after(anchor: &str, prefix: &str) -> String {
    let start = DOC.find(anchor).unwrap_or_else(|| panic!("no {anchor:?}"));
    DOC[start..]
        .lines()
        .find(|l| l.starts_with(prefix))
        .unwrap_or_else(|| panic!("no line {prefix:?} after {anchor:?}"))
        .to_owned()
}

fn clean(s: &str) -> String {
    s.trim().replace('−', "-")
}

/// "Archery Range" → "ARCHERY_RANGE"; footnote marks dropped.
fn ident(s: &str) -> String {
    s.trim_matches(|c: char| c == '*' || c == '‡' || c.is_whitespace())
        .to_uppercase()
        .replace(' ', "_")
}

fn unit(s: &str) -> UnitKind {
    UnitKind::from_name(&ident(s)).unwrap_or_else(|| panic!("not a unit: {s:?}"))
}

fn building(s: &str) -> BuildingKind {
    ron::from_str(&ident(s)).unwrap_or_else(|_| panic!("not a building: {s:?}"))
}

fn num(s: &str) -> i32 {
    s.trim()
        .trim_start_matches('+')
        .parse()
        .unwrap_or_else(|_| panic!("not a number: {s:?}"))
}

/// "600 / 400" or "75/25" → (600, 400).
fn pair(s: &str) -> (u32, u32) {
    let (a, b) = s
        .split_once('/')
        .unwrap_or_else(|| panic!("not a pair: {s:?}"));
    (num(a) as u32, num(b) as u32)
}

fn list(s: &str) -> Vec<String> {
    if s == "—" {
        return Vec::new();
    }
    s.split(',').map(|x| x.trim().to_owned()).collect()
}

fn unit_type(s: &str) -> UnitType {
    match s {
        "INF" | "INFANTRY" => UnitType::Inf,
        "RGD" | "RANGED" => UnitType::Rgd,
        "CAV" | "CAVALRY" => UnitType::Cav,
        "SIEGE" => UnitType::Siege,
        _ => panic!("not a unit type: {s:?}"),
    }
}

fn age(s: &str) -> Age {
    ron::from_str(s.trim()).unwrap_or_else(|_| panic!("not an age: {s:?}"))
}

#[test]
fn terrain_matches_section_4_2() {
    let rows = table("### 4.2 Terrain Types", 1);
    assert_eq!(rows.len(), DATA.terrain.len());
    for r in rows {
        let t = &DATA.terrain[&TerrainType::from_name(&r[0]).unwrap()];
        let speed = (r[1] != "—").then(|| num(&r[1]) as u8);
        assert_eq!(t.speed_cost, speed, "{} speed", r[0]);
        assert_eq!(i32::from(t.sight_cost), num(&r[2]), "{} sight", r[0]);
        assert_eq!(i32::from(t.defense_boost), num(&r[3]), "{} DEF", r[0]);
        assert_eq!(i32::from(t.range_boost), num(&r[4]), "{} range", r[0]);
        assert_eq!(i32::from(t.sight_boost), num(&r[5]), "{} sight+", r[0]);
        // F Farm, M Mine, C Castle, O other; `iter` yields them in that order.
        let allowed: String = t
            .buildings_allowed
            .iter()
            .map(|c| format!("{c:?}").chars().next().unwrap())
            .collect();
        let expected = if r[6] == "—" {
            String::new()
        } else {
            r[6].clone()
        };
        assert_eq!(allowed, expected, "{} buildings", r[0]);
        let special: Vec<String> = t
            .special
            .iter()
            .map(|s| ron::to_string(&s).unwrap())
            .collect();
        let mut expected = list(&r[7]);
        expected.sort();
        let mut special_sorted = special.clone();
        special_sorted.sort();
        assert_eq!(special_sorted, expected, "{} special flags", r[0]);
        assert!(
            !t.special.contains(TerrainSpecial::Rough) || t.speed_cost.is_some(),
            "{} rough but impassable",
            r[0]
        );
    }
}

#[test]
fn units_match_section_7_5() {
    let rows = table("### 7.5 Unit Data Table", 0);
    let listed: BTreeSet<UnitKind> = rows.iter().map(|r| unit(&r[0])).collect();
    let loaded: BTreeSet<UnitKind> = DATA.units.keys().cloned().collect();
    assert_eq!(listed, loaded);
    for r in &rows {
        let u = &DATA.units[&unit(&r[0])];
        let name = &r[0];
        assert_eq!(u.speed as i32, num(&r[1]), "{name} speed");
        assert_eq!(u.attack_range as i32, num(&r[2]), "{name} range");
        if u.is_hero {
            assert_eq!(
                (r[3].as_str(), r[4].as_str(), r[6].as_str()),
                ("—", "—", "§8.2"),
                "{name}"
            );
        } else {
            assert_eq!(u.attack_stat as i32, num(&r[3]), "{name} ATK");
            assert_eq!(u.defense_stat as i32, num(&r[4]), "{name} DEF");
            assert_eq!((u.cost_food, u.cost_gold), pair(&r[6]), "{name} cost");
        }
        assert_eq!(u.sight as i32, num(&r[5]), "{name} sight");
        assert_eq!(u.unit_type, unit_type(&r[7]), "{name} type");
        let abilities: BTreeSet<String> = u
            .abilities
            .iter()
            .map(|a| ron::to_string(&a).unwrap())
            .collect();
        let expected: BTreeSet<String> = list(&r[8]).into_iter().collect();
        assert_eq!(abilities, expected, "{name} abilities");
        let promoted = (r[9] != "—").then(|| unit(&r[9]));
        assert_eq!(u.promoted_unit, promoted, "{name} promotion");
        assert_eq!(u.bonus_unit, name.ends_with('‡'), "{name} bonus unit");
    }
}

#[test]
fn locked_units_match_the_unlock_paragraph() {
    // REQUIREMENTS.md §7.5, the paragraph after the table.
    let expected: BTreeMap<UnitKind, Vec<(TechId, u8)>> = BTreeMap::from([
        (UnitKind::Champions, vec![(TechId::Arena, 2)]),
        (UnitKind::Paladins, vec![(TechId::Squires, 2)]),
        (UnitKind::HandCannoneers, vec![(TechId::Chemistry, 2)]),
        (
            UnitKind::BombardCannons,
            vec![(TechId::Chemistry, 1), (TechId::SiegeEng, 1)],
        ),
        (UnitKind::SiegeRams, vec![(TechId::SiegeEng, 2)]),
        (UnitKind::HeavyScorpions, vec![(TechId::SiegeEng, 2)]),
        (UnitKind::Trebuchet, vec![(TechId::SiegeEng, 2)]),
        (UnitKind::WarWolf, vec![(TechId::SiegeEng, 2)]),
        (UnitKind::DarkRam, vec![(TechId::SiegeEng, 2)]),
        (
            UnitKind::MonsMeg,
            vec![(TechId::Chemistry, 1), (TechId::SiegeEng, 1)],
        ),
    ]);
    let para = line_after("### 7.5 Unit Data Table", "Tech-gated units");
    assert!(
        para.contains("SIEGE_ENG → Siege Rams, Heavy Scorpions, Trebuchet, War Wolf, Dark Ram")
    );

    let mut actual: BTreeMap<String, Vec<(String, u8)>> = BTreeMap::new();
    for t in DATA.techs.values() {
        for e in &t.effects {
            if let TechEffect::UnlockUnit { unit, points } = e {
                actual
                    .entry(unit.to_string())
                    .or_default()
                    .push((t.id.to_string(), *points));
            }
        }
    }
    for v in actual.values_mut() {
        v.sort();
    }
    let expected: BTreeMap<String, Vec<(String, u8)>> = expected
        .into_iter()
        .map(|(u, v)| {
            (
                u.to_string(),
                v.into_iter().map(|(t, p)| (t.to_string(), p)).collect(),
            )
        })
        .collect();
    assert_eq!(actual, expected);
    let locked: BTreeSet<String> = DATA
        .units
        .values()
        .filter(|u| u.locked)
        .map(|u| u.kind.to_string())
        .collect();
    assert_eq!(locked, expected.keys().cloned().collect());
}

#[test]
fn buildings_match_section_5_2() {
    for r in table("### 5.2 Full Building List", 0) {
        let kind = building(&r[0]);
        let Some(b) = DATA.buildings.get(&kind) else {
            assert_eq!(
                kind,
                BuildingKind::Port,
                "only the naval Port may be missing"
            );
            continue;
        };
        assert_eq!(b.min_age, age(&r[1]), "{kind:?} age");
        assert_eq!(b.is_town_building, r[2].starts_with("Yes"), "{kind:?} town");
        assert_eq!(
            (b.food_income, b.gold_income),
            pair(&r[3]),
            "{kind:?} income"
        );
        assert_eq!(b.defense_boost as i32, num(&r[4]), "{kind:?} DEF%");
        assert_eq!(b.defense_stat as i32, num(&r[5]), "{kind:?} defense");
        assert_eq!((b.cost_food, b.cost_gold), pair(&r[6]), "{kind:?} cost");
        assert_eq!(b.sight as i32, num(&r[7]), "{kind:?} sight");
        let footprint = if r[8].contains("2×2") { 2 } else { 1 };
        assert_eq!(b.footprint, footprint, "{kind:?} footprint");
    }
}

/// Units in one roster cell, with the techs in their `{TECH}` annotations.
fn roster_cell(cell: &str) -> Vec<(UnitKind, BTreeSet<String>)> {
    if cell == "—" || cell.contains('§') {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut rest = cell;
    while !rest.trim().is_empty() {
        let end = rest.find([',', '{']).unwrap_or(rest.len());
        let name = rest[..end].trim();
        rest = &rest[end..];
        let mut techs = BTreeSet::new();
        if rest.starts_with('{') {
            let close = rest.find('}').unwrap();
            techs = rest[1..close]
                .split('+')
                .map(|t| t.trim().to_owned())
                .collect();
            rest = &rest[close + 1..];
        }
        rest = rest.trim_start().trim_start_matches(',');
        out.push((unit(name), techs));
    }
    out
}

#[test]
fn rosters_match_section_5_2a() {
    let mut expected: BTreeMap<(BuildingKind, Age), BTreeSet<UnitKind>> = BTreeMap::new();
    let mut gates: BTreeMap<UnitKind, BTreeSet<String>> = BTreeMap::new();
    let tables = [
        (table("### 5.2a Per-Building Unit Roster", 0), &Age::ALL[..]),
        (
            table("### 5.2a Per-Building Unit Roster", 1),
            &Age::ALL[1..],
        ),
    ];
    for (rows, ages) in tables {
        for r in rows {
            let kind = building(&r[0]);
            if matches!(kind, BuildingKind::Castle | BuildingKind::Market) {
                continue; // §5.3a and §5.9
            }
            for (cell, age) in r[1..].iter().zip(ages) {
                for (u, techs) in roster_cell(cell) {
                    expected.entry((kind, *age)).or_default().insert(u);
                    if !techs.is_empty() {
                        gates.insert(u, techs);
                    }
                }
            }
        }
    }
    for b in DATA.buildings.values() {
        if matches!(b.kind, BuildingKind::Castle | BuildingKind::Market) {
            continue;
        }
        for age in Age::ALL {
            let actual: BTreeSet<UnitKind> = b
                .unit_roster
                .get(&age)
                .into_iter()
                .flatten()
                .cloned()
                .collect();
            let want = expected.remove(&(b.kind, age)).unwrap_or_default();
            assert_eq!(actual, want, "{:?} {age:?}", b.kind);
        }
    }
    assert!(
        expected.is_empty(),
        "rosters for missing buildings: {expected:?}"
    );

    // Every `{TECH}` annotation names exactly the techs that unlock the unit.
    for (u, techs) in gates {
        let unlocking: BTreeSet<String> = DATA
            .techs
            .values()
            .filter(|t| {
                t.effects
                    .iter()
                    .any(|e| matches!(e, TechEffect::UnlockUnit { unit, .. } if *unit == u))
            })
            .map(|t| t.id.to_string())
            .collect();
        assert_eq!(unlocking, techs, "{u} unlock techs");
    }
}

#[test]
fn castle_roster_matches_section_5_3a() {
    let castle = &DATA.buildings[&BuildingKind::Castle].unit_roster;
    let specials: Vec<&UnitKind> = DATA.civs.values().map(|c| &c.special_unit).collect();
    let elites: Vec<&UnitKind> = DATA.civs.values().map(|c| &c.special_unit_elite).collect();
    let mut want_castle: BTreeSet<&UnitKind> = specials.into_iter().collect();
    let longswords = UnitKind::Longswordsmen;
    want_castle.insert(&longswords);
    assert_eq!(
        castle[&Age::Castle].iter().collect::<BTreeSet<_>>(),
        want_castle
    );

    let mut want_imperial: BTreeSet<&UnitKind> = elites.into_iter().collect();
    let extra = [
        UnitKind::DoubleHandedSwordsmen,
        UnitKind::Trebuchet,
        UnitKind::Dopplehanders,
        UnitKind::WarWolf,
    ];
    want_imperial.extend(extra.iter());
    assert_eq!(
        castle[&Age::Imperial].iter().collect::<BTreeSet<_>>(),
        want_imperial
    );

    for r in table("### 5.3 Special Unit Roster", 0) {
        let civ = DATA
            .civs
            .values()
            .find(|c| c.special_unit == unit(&r[1]))
            .unwrap();
        assert_eq!(civ.id.as_str(), ident(&r[0]));
        assert_eq!(civ.special_unit_elite, unit(&r[2]));
    }
}

#[test]
fn market_pools_match_section_5_9() {
    for r in table("### 5.9 Market Training Mechanic", 0) {
        let a = age(&r[0]);
        let pool = DATA.market_pool(a);
        let mut regular: Vec<UnitKind> = list(&r[1]).iter().map(|u| unit(u)).collect();
        regular.sort();
        assert_eq!(pool.regular, regular, "{a:?} regular");
        let chance = r[2].split('(').nth(1).unwrap().trim_end_matches("%)");
        assert_eq!(pool.mercenary_chance as i32, num(chance), "{a:?} chance");
        let mercenaries: Vec<UnitKind> = DATA
            .units
            .values()
            .filter(|u| u.is_mercenary && u.ages.contains(a))
            .map(|u| u.kind)
            .collect();
        let want = if r[2].starts_with("none") {
            Vec::new()
        } else {
            mercenaries
        };
        assert_eq!(pool.mercenary, want, "{a:?} mercenaries");
        if !pool.mercenary.is_empty() {
            assert_eq!(pool.mercenary.len(), 6);
        }
    }
    assert_eq!(*DATA.market_pool(Age::Dark), Default::default());
}

#[test]
fn ages_match_section_3_2() {
    let rows = table("### 3.2 Advancement Requirements", 0);
    assert_eq!(rows.len(), 3);
    for (r, rec) in rows.iter().zip(&DATA.age_advance) {
        assert_eq!(rec.from, age(&r[0]));
        assert_eq!(rec.techs_required as i32, num(&r[1]));
        assert_eq!(
            (rec.cost_food, rec.cost_gold),
            (num(&r[2]) as u32, num(&r[3]) as u32)
        );
    }
}

#[test]
fn civ_cost_deltas_match_section_2_2() {
    for r in table("#### Cost Deltas", 1) {
        let civ = &DATA.civs[&CivId::from_name(&ident(&r[0])).unwrap()];
        let mut expected = BTreeSet::new();
        for (cell, unit_delta) in [(&r[1], -10), (&r[2], 20)] {
            for item in list(cell) {
                let entry = match item.split_once('(') {
                    Some((b, amount)) => {
                        let d = num(amount.trim_end_matches(')'));
                        (
                            format!("{:?}", CostModifierTarget::Building(building(b))),
                            d,
                            d,
                        )
                    }
                    None => (
                        format!("{:?}", CostModifierTarget::Unit(unit(&item))),
                        unit_delta,
                        unit_delta,
                    ),
                };
                expected.insert(entry);
            }
        }
        let actual: BTreeSet<_> = civ
            .cost_modifiers
            .iter()
            .map(|m| (format!("{:?}", m.target), m.food_delta, m.gold_delta))
            .collect();
        assert_eq!(actual, expected, "{}", civ.id);
    }
}

#[test]
fn civ_resource_bonuses_match_section_2_1() {
    for r in table("### 2.1 Playable Civilizations", 0) {
        let civ = &DATA.civs[&CivId::from_name(&ident(&r[0])).unwrap()];
        let expected = match r[3].as_str() {
            "Gold income +5%" => ResourceBonus::GoldIncomePct { pct: 5 },
            "Food income +5%" => ResourceBonus::FoodIncomePct { pct: 5 },
            // §2.2: −15 food / −15 gold on every tech research.
            "Technology Research Discount" => ResourceBonus::ResearchCostFlat { delta: -15 },
            other => panic!("unknown bonus {other:?}"),
        };
        assert_eq!(civ.resource_bonus, expected, "{}", civ.id);
    }
    assert!(DOC.contains("**Technology Research Discount** (Mongols): −15 food / −15 gold"));
}

#[test]
fn hero_stats_match_section_8_2() {
    // "Stored cost of each form (food / gold): Dark 500 / 500, Feudal 500 / 500,
    //  Castle 750 / 750, Imperial 1000 / 1000, for every hero."
    let costs = [(500, 500), (500, 500), (750, 750), (1000, 1000)];
    assert!(
        DOC.contains("Dark 500 / 500, Feudal 500 / 500, Castle 750 / 750, Imperial 1000 / 1000")
    );
    let rows = table("### 8.2 Hero Combat Stats & Growth", 0);
    assert_eq!(rows.len(), DATA.civs.len());
    for r in rows {
        let civ = DATA
            .civs
            .values()
            .find(|c| c.hero_unit == unit(&r[0]))
            .unwrap();
        for (i, a) in Age::ALL.into_iter().enumerate() {
            let s = civ.hero_stats(a);
            assert_eq!(
                (s.atk, s.def),
                pair(r[1 + i].trim_end_matches('*')),
                "{} {a:?}",
                r[0]
            );
            assert_eq!((s.cost_food, s.cost_gold), costs[i], "{} {a:?} cost", r[0]);
        }
    }
}

/// Splits `Kinds` and `Buildings` lists so effect lists compare regardless of grouping.
fn normalize(effects: &[TechEffect]) -> Vec<String> {
    let mut out = Vec::new();
    for e in effects {
        match e {
            TechEffect::UnitStatPct {
                target: UnitTargetPredicate::Kinds(kinds),
                stat,
                pct,
            } => {
                for k in kinds {
                    out.push(format!(
                        "{:?}",
                        TechEffect::UnitStatPct {
                            target: UnitTargetPredicate::Kinds(vec![*k]),
                            stat: *stat,
                            pct: *pct,
                        }
                    ));
                }
            }
            TechEffect::CostFlat {
                target: CostTarget::Buildings(kinds),
                food_delta,
                gold_delta,
            } => {
                for k in kinds {
                    out.push(format!(
                        "{:?}",
                        TechEffect::CostFlat {
                            target: CostTarget::Buildings(vec![*k]),
                            food_delta: *food_delta,
                            gold_delta: *gold_delta,
                        }
                    ));
                }
            }
            other => out.push(format!("{other:?}")),
        }
    }
    out.sort();
    out
}

/// Expected effects from the §11.2 effect text. Regular phrasings are parsed; the rest are
/// transcribed from the text (and §6.4, §7.5, §9.5 where it points there).
fn expected_tech_effects(id: TechId, text: &str) -> Vec<TechEffect> {
    use TechEffect::*;
    use UnitTargetPredicate::*;
    let ty = |s: &str| unit_type(&s.to_uppercase());
    let kinds = |names: &[UnitKind]| Kinds(names.to_vec());
    let monks = || kinds(&[UnitKind::Monks, UnitKind::EliteMonks]);

    let words: Vec<&str> = text.split_whitespace().collect();
    match words.as_slice() {
        ["Age", n, a, rest @ ..] => {
            let age = Age::ALL[num(n) as usize - 1];
            let (types, rest) = match rest {
                ["and", b, rest @ ..] => (vec![ty(a), ty(b)], rest),
                rest => (vec![ty(a)], rest),
            };
            let stat = match rest {
                ["+25%", "ATK"] => StatKind::Atk,
                ["+25%", "DEF"] => StatKind::Def,
                _ => panic!("{id}: {text}"),
            };
            return types
                .into_iter()
                .map(|t| UnitStatPct {
                    target: AgeType { age, unit_type: t },
                    stat,
                    pct: 25,
                })
                .collect();
        }
        [res @ ("Food" | "Gold"), "income", pct, rest @ ..] => {
            let target = if *res == "Food" {
                aok_engine::data::tech::IncomeTarget::AllFood
            } else {
                aok_engine::data::tech::IncomeTarget::AllGold
            };
            let pct = num(pct.trim_end_matches(['%', ';']));
            let mut v = vec![IncomePct { target, pct }];
            if rest == ["improves", "trade", "rate"] {
                v.push(TradeRateImprovement);
            }
            return v;
        }
        ["Mine", "income", pct] => {
            let target = aok_engine::data::tech::IncomeTarget::Building(BuildingKind::Mine);
            return vec![IncomePct {
                target,
                pct: num(pct.trim_end_matches('%')),
            }];
        }
        [t, "cost", "-15", "food", "/", "-15", "gold"] => {
            return vec![CostFlat {
                target: CostTarget::Type(ty(t)),
                food_delta: -15,
                gold_delta: -15,
            }];
        }
        ["Improves", "trade", "rate"] => return vec![TradeRateImprovement],
        ["Building", "cost", "reduced", ..] => return building_cost_reductions(),
        ["Monks/Elite", "Monks", "heal", "+15%", ..] => {
            return vec![UnitStatPct {
                target: monks(),
                stat: StatKind::Heal,
                pct: 15,
            }];
        }
        ["Monks/Elite", "Monks", "conversion", "+10%", ..] => {
            return vec![UnitStatPct {
                target: monks(),
                stat: StatKind::Convert,
                pct: 10,
            }];
        }
        ["Monks/Elite", "Monks", "+25%", "DEF"] => {
            return vec![UnitStatPct {
                target: monks(),
                stat: StatKind::Def,
                pct: 25,
            }];
        }
        _ => {}
    }
    let tc = BuildingKind::TownCenter;
    let sight = aok_engine::data::tech::SightTarget::Building(tc);
    let unlock = |unit, points| UnlockUnit { unit, points };
    let (expected_text, effects): (&str, Vec<TechEffect>) = match id {
        TechId::Loom => (
            "All Villagers +50% DEF",
            vec![UnitStatPct {
                target: kinds(&[UnitKind::Villager]),
                stat: StatKind::Def,
                pct: 50,
            }],
        ),
        TechId::TownScouts => (
            "Town Centers +4 sight",
            vec![SightBonus {
                target: sight,
                delta: 4,
            }],
        ),
        TechId::LeatherSoles => (
            "All Villagers +1 move",
            vec![MoveBonus {
                target: kinds(&[UnitKind::Villager]),
                delta: 1,
            }],
        ),
        TechId::TownWatch | TechId::TownPatrol => (
            "TC +20% DEF, +2 sight",
            vec![
                BuildingDefPct {
                    target: aok_engine::data::tech::BuildingTargetPredicate::Kind(tc),
                    pct: 20,
                },
                SightBonus {
                    target: sight,
                    delta: 2,
                },
            ],
        ),
        TechId::Tracking => (
            "All Infantry +2 sight",
            vec![SightBonus {
                target: aok_engine::data::tech::SightTarget::Units(Type(UnitType::Inf)),
                delta: 2,
            }],
        ),
        TechId::Cartography => (
            "INF, RGD, CAV, SIEGE units +1 sight",
            [UnitType::Inf, UnitType::Rgd, UnitType::Cav, UnitType::Siege]
                .map(|t| SightBonus {
                    target: aok_engine::data::tech::SightTarget::Units(Type(t)),
                    delta: 1,
                })
                .into(),
        ),
        TechId::Merchants => (
            "Market hire surcharge -25 gold (§5.9)",
            vec![MarketSurchargeDelta { gold: -25 }],
        ),
        TechId::MurderHoles => (
            "Tower +25% DEF",
            vec![BuildingDefPct {
                target: aok_engine::data::tech::BuildingTargetPredicate::Kind(BuildingKind::Tower),
                pct: 25,
            }],
        ),
        TechId::Masonry | TechId::Architecture => (
            "All buildings +5% DEF",
            vec![BuildingDefPct {
                target: aok_engine::data::tech::BuildingTargetPredicate::All,
                pct: 5,
            }],
        ),
        TechId::Hoardings => (
            "Castle +35% DEF",
            vec![BuildingDefPct {
                target: aok_engine::data::tech::BuildingTargetPredicate::Kind(BuildingKind::Castle),
                pct: 35,
            }],
        ),
        TechId::Spies => (
            "Enemy Town Centers permanently sighted (§15.2)",
            vec![Spies],
        ),
        TechId::Illumination => (
            "Relic gold income +50%",
            vec![IncomePct {
                target: aok_engine::data::tech::IncomeTarget::Relics,
                pct: 50,
            }],
        ),
        // §9.5 and ARCHITECTURE.md §7.3.
        TechId::FlamingArrows => (
            "",
            vec![AtkVsBuildingsPct {
                target: Type(UnitType::Rgd),
                pct: 50,
            }],
        ),
        TechId::Sappers => (
            "",
            vec![AtkVsBuildingsPct {
                target: Type(UnitType::Inf),
                pct: 17,
            }],
        ),
        TechId::Ballistics => (
            "",
            vec![UnitStatPct {
                target: kinds(&[
                    UnitKind::Onagers,
                    UnitKind::Scorpions,
                    UnitKind::HeavyScorpions,
                    UnitKind::BombardCannons,
                    UnitKind::Trebuchet,
                    UnitKind::WarWolf,
                    UnitKind::MonsMeg,
                ]),
                stat: StatKind::Atk,
                pct: 25,
            }],
        ),
        // §7.5, the unlock paragraph.
        TechId::Arena => ("Unlocks Champions", vec![unlock(UnitKind::Champions, 2)]),
        TechId::Squires => ("Unlocks Paladins", vec![unlock(UnitKind::Paladins, 2)]),
        TechId::Chemistry => (
            "",
            vec![
                unlock(UnitKind::HandCannoneers, 2),
                unlock(UnitKind::BombardCannons, 1),
                unlock(UnitKind::MonsMeg, 1),
            ],
        ),
        TechId::SiegeEng => (
            "",
            vec![
                unlock(UnitKind::HeavyScorpions, 2),
                unlock(UnitKind::SiegeRams, 2),
                unlock(UnitKind::Trebuchet, 2),
                unlock(UnitKind::WarWolf, 2),
                unlock(UnitKind::DarkRam, 2),
                unlock(UnitKind::BombardCannons, 1),
                unlock(UnitKind::MonsMeg, 1),
            ],
        ),
        _ => panic!("{id}: no expected effects for {text:?}"),
    };
    if !expected_text.is_empty() {
        assert_eq!(
            text, expected_text,
            "{id}: effect text changed; update this transcription"
        );
    }
    effects
}

/// The building cost table of REQUIREMENTS.md §6.4, as one tech's effects.
fn building_cost_reductions() -> Vec<TechEffect> {
    table("### 6.4 Cost Modifiers", 1)
        .into_iter()
        .map(|r| {
            let (food, gold) = pair(&r[1]);
            TechEffect::CostFlat {
                target: CostTarget::Buildings(list(&r[0]).iter().map(|b| building(b)).collect()),
                food_delta: -(food as i32),
                gold_delta: -(gold as i32),
            }
        })
        .collect()
}

#[test]
fn techs_match_section_11_2() {
    let mut seen = BTreeSet::new();
    for (heading, a) in [
        ("#### Dark Age", Age::Dark),
        ("#### Feudal Age", Age::Feudal),
        ("#### Castle Age", Age::Castle),
        ("#### Imperial Age", Age::Imperial),
    ] {
        for r in table(heading, 0) {
            let id = TechId::from_name(&r[0]).unwrap_or_else(|| panic!("not a tech: {}", r[0]));
            let t = DATA
                .techs
                .get(&id)
                .unwrap_or_else(|| panic!("missing tech {id}"));
            assert_eq!(t.min_age, a, "{id} age");
            assert_eq!(t.building, building(&r[1]), "{id} building");
            assert_eq!((t.cost_food, t.cost_gold), pair(&r[2]), "{id} cost");
            assert_eq!(
                normalize(&t.effects),
                normalize(&expected_tech_effects(
                    TechId::from_name(&r[0]).unwrap(),
                    &r[3]
                )),
                "{id} effects"
            );
            seen.insert(id);
        }
    }
    assert_eq!(seen, DATA.techs.keys().cloned().collect());
}

#[test]
fn economy_techs_match_section_13_4() {
    let row = table("### 13.4 Scoring", 0)
        .into_iter()
        .find(|r| r[0] == "`eco_techs`")
        .unwrap();
    let listed = row[1].split_once(':').unwrap().1;
    let listed = &listed[..listed.find('(').unwrap()];
    let expected: BTreeSet<TechId> = list(listed)
        .iter()
        .map(|t| TechId::from_name(t).unwrap())
        .collect();
    let actual: BTreeSet<TechId> = DATA
        .techs
        .values()
        .filter(|t| t.economy)
        .map(|t| t.id)
        .collect();
    assert_eq!(actual, expected);
}

#[test]
fn matchups_match_section_9_5() {
    let rows = table("### 9.5 Attack Advantages", 0);
    assert_eq!(rows.len(), DATA.matchups.len());
    for (r, m) in rows.iter().zip(&DATA.matchups) {
        let target = match r[1].as_str() {
            "BUILDING" => MatchupTarget::AnyBuilding,
            t => MatchupTarget::Type(unit_type(t)),
        };
        let pct = (r[2].parse::<f64>().unwrap() * 100.0).round() as i32;
        assert_eq!(
            (m.attacker, &m.target, m.pct),
            (unit_type(&r[0]), &target, pct)
        );
    }
}

#[test]
fn ruins_match_section_12_2() {
    let rows = table("### 12.2 Ruin Effects", 0);
    let expected_kinds = [
        RuinOutcomeKind::StoredFood,
        RuinOutcomeKind::HiddenGold,
        RuinOutcomeKind::LoyalFollower,
        RuinOutcomeKind::Wisdom,
        RuinOutcomeKind::UnitLost,
    ];
    assert_eq!(rows.len(), DATA.ruins.outcomes.len());
    for ((r, o), kind) in rows.iter().zip(&DATA.ruins.outcomes).zip(expected_kinds) {
        assert_eq!(o.outcome, kind, "{}", r[0]);
        assert_eq!(o.weight as i32, num(r[1].trim_end_matches('%')), "{}", r[0]);
    }
    assert_eq!(rows[0][2], format!("+{} food", DATA.ruins.stored_food));
    assert_eq!(rows[1][2], format!("+{} gold", DATA.ruins.hidden_gold));

    let line = line_after("### 12.2 Ruin Effects", "**Ruin unit by age:**");
    let units = line
        .trim_start_matches("**Ruin unit by age:**")
        .trim()
        .trim_end_matches('.');
    for part in units.split(';') {
        let (a, u) = part.split_once('—').unwrap();
        assert_eq!(*DATA.ruins.follower(age(a)), unit(u), "{a}");
    }
}

#[test]
fn events_match_section_12_1() {
    let text = line_after("### 12.1 Random Events", "When enabled");
    assert!(text.contains(&format!("from Day {}", DATA.events.first_round)));
    assert!(text.contains(&format!("{}% chance per turn", DATA.events.chance_pct)));

    use RandomEventEffect::*;
    let rows = table("### 12.1 Random Events", 0);
    assert_eq!(rows.len(), DATA.events.events.len());
    for (r, e) in rows.iter().zip(&DATA.events.events) {
        let (kind, effect, text) = match r[0].as_str() {
            "Drought" => (
                RandomEventKind::Drought,
                IncomePct {
                    food_pct: -50,
                    gold_pct: 0,
                },
                "Food -50% of this turn's food income",
            ),
            "Bountiful Harvest" => (
                RandomEventKind::BountifulHarvest,
                IncomePct {
                    food_pct: 50,
                    gold_pct: 0,
                },
                "Food +50% of this turn's food income",
            ),
            "Fools Gold" => (
                RandomEventKind::FoolsGold,
                IncomePct {
                    food_pct: 0,
                    gold_pct: -50,
                },
                "Gold -50% of this turn's gold income",
            ),
            "Gold Rush" => (
                RandomEventKind::GoldRush,
                IncomePct {
                    food_pct: 0,
                    gold_pct: 50,
                },
                "Gold +50% of this turn's gold income",
            ),
            "Happy Serfs" => (
                RandomEventKind::HappySerfs,
                IncomePct {
                    food_pct: 25,
                    gold_pct: 25,
                },
                "Food and gold +25% of this turn's income of each",
            ),
            "Rebel Serfs" => (
                RandomEventKind::RebelSerfs,
                IncomePct {
                    food_pct: -25,
                    gold_pct: -25,
                },
                "Food and gold -25% of this turn's income of each",
            ),
            "Birth Boom" => (
                RandomEventKind::BirthBoom,
                SpawnOnTownCenters {
                    unit: UnitKind::Villager,
                },
                "One Villager on every own completed Town Center",
            ),
            "Plague" => (
                RandomEventKind::Plague,
                HpDeltaAllOwn { amount: -5 },
                "Every own unit (heroes and Villagers included) loses 5 HP",
            ),
            "Good Omen" => (
                RandomEventKind::GoodOmen,
                Omen { pct: 5 },
                "+5% ATK and +5% DEF",
            ),
            "Ill Omen" => (
                RandomEventKind::IllOmen,
                Omen { pct: -5 },
                "-5% ATK and -5% DEF",
            ),
            other => panic!("unknown event {other:?}"),
        };
        assert!(
            r[1].starts_with(text),
            "{}: effect text changed: {:?}",
            r[0],
            r[1]
        );
        assert_eq!((e.kind, &e.effect), (kind, &effect), "{}", r[0]);
    }
}

#[test]
fn hero_powers_match_section_8_3() {
    for (heading, civ) in [
        ("**Joan of Arc (Franks)**", CivId::Franks),
        ("**Minamoto no Yoshitsune (Japanese)**", CivId::Japanese),
        ("**Genghis Khan (Mongols)**", CivId::Mongols),
        ("**Saladin (Saracens)**", CivId::Saracens),
        ("**Richard the Lionheart (Britons)**", CivId::Britons),
    ] {
        let rows = table(heading, 0);
        let powers = &DATA.hero_powers[&civ];
        assert_eq!(rows.len(), powers.len(), "{civ}");
        for (r, p) in rows.iter().zip(powers) {
            let ctx = format!("{civ} {}", r[0]);
            assert_eq!(p.name, r[0], "{ctx} name/order");
            let condition = match r[1].as_str() {
                "None" => PowerCondition::Always,
                "Enemy units in sight" | "Enemies in sight" => PowerCondition::HasVisibleEnemies,
                "Enemy units adjacent or diagonal" | "Enemies adjacent or diagonal" => {
                    PowerCondition::HasAdjOrDiagEnemies
                }
                "Own units cardinally adjacent" => PowerCondition::HasAdjacentOwn,
                "Own units adjacent or diagonal" => PowerCondition::HasAdjDiagOwn,
                "Own units in sight" => PowerCondition::HasVisibleOwn,
                "Own ranged units in sight" => PowerCondition::HasVisibleOwnRanged,
                c if c.ends_with("on a Town Center") => PowerCondition::IsOnTownCenter,
                c => panic!("{ctx}: unknown condition {c:?}"),
            };
            assert_eq!(p.condition, condition, "{ctx} condition");

            // Effect kinds and scope from the wording; every value must appear in the text.
            let text = &r[2];
            let scope = if text.contains("cost") || text.contains("treasury") {
                PowerScope::SelfOnly
            } else if text.starts_with("No effect") {
                PowerScope::VisibleEnemy
            } else if text.contains("+ adjacent units") {
                PowerScope::SelfAndCardinalAdjOwn
            } else if text.starts_with("All own units") {
                PowerScope::AllOwn
            } else if text.starts_with("Adjacent/diagonal enemies") {
                PowerScope::AdjOrDiagEnemy
            } else if text.starts_with("Adjacent/diagonal own units") {
                PowerScope::AdjDiagOwn
            } else if text.starts_with("Adjacent own units") {
                PowerScope::CardinalAdjOwn
            } else if text.starts_with("RGD units in sight") {
                PowerScope::VisibleOwnRanged
            } else if text.starts_with("Own units in sight") {
                PowerScope::VisibleOwn
            } else {
                panic!("{ctx}: unknown scope in {text:?}")
            };
            assert_eq!(p.scope, scope, "{ctx} scope");

            let mut kinds: Vec<&str> = Vec::new();
            if text.contains(" HP") {
                kinds.push("HpDelta");
            }
            if text.contains("ATK vs.") {
                kinds.push("AtkVsPct");
            } else if text.contains("ATK") {
                kinds.push("AtkPct");
            }
            if text.contains("DEF") {
                kinds.push("DefPct");
            }
            if text.contains(" move") {
                kinds.push("MoveDelta");
            }
            if text.contains(" range") {
                kinds.push("RangeDelta");
            }
            if text.contains("treasury") {
                kinds.push("ResourceDelta");
            }
            if text.contains("unit, building and repair cost") {
                kinds.push("PurchaseCostDelta");
            }
            if text.contains("research cost") {
                kinds.push("ResearchCostDelta");
            }
            let mut actual: Vec<String> = p
                .effects
                .iter()
                .map(|e| {
                    format!("{e:?}")
                        .split([' ', '{', '('])
                        .next()
                        .unwrap()
                        .to_owned()
                })
                .collect();
            actual.sort();
            kinds.sort();
            assert_eq!(actual, kinds, "{ctx} effect kinds from {text:?}");

            let numbers: Vec<i32> = text
                .split(|c: char| !(c.is_ascii_digit() || c == '-' || c == '+'))
                .filter(|s| s.chars().any(|c| c.is_ascii_digit()))
                .map(num)
                .collect();
            for e in &p.effects {
                let values: Vec<i32> = match e {
                    PowerEffect::HpDelta { amount } => vec![*amount],
                    PowerEffect::AtkPct { pct }
                    | PowerEffect::DefPct { pct }
                    | PowerEffect::AtkVsPct { pct, .. } => vec![*pct],
                    PowerEffect::MoveDelta { delta } | PowerEffect::RangeDelta { delta } => {
                        vec![*delta]
                    }
                    PowerEffect::ResourceDelta { food, gold }
                    | PowerEffect::PurchaseCostDelta { food, gold }
                    | PowerEffect::ResearchCostDelta { food, gold } => vec![*food, *gold],
                };
                for v in values.into_iter().filter(|v| *v != 0) {
                    // "−25 HP" is written as a loss: "lose 25 HP" / "−25 HP".
                    assert!(
                        numbers.contains(&v) || numbers.contains(&v.abs()),
                        "{ctx}: {v} not in {text:?}"
                    );
                }
            }
        }
    }
    // The Pillage target named in the text.
    let pillage = &DATA.hero_powers[&aok_engine::data::CivId::Japanese][0];
    let target = MatchupTarget::Buildings(vec![
        BuildingKind::Mill,
        BuildingKind::Mine,
        BuildingKind::Farm,
    ]);
    assert_eq!(pillage.effects, [PowerEffect::AtkVsPct { target, pct: 50 }]);
}

#[test]
fn score_weights_reproduce_the_section_13_4_example() {
    // "10 units, 6 Militia and 4 Villagers, all at full HP; Barracks, Stable and Castle;
    //  5 military techs; 300 damage to units; max 4 Villagers and 1 Market; 3 economic techs; income 400; treasury 1000; 8 techs; half the
    //  map explored; 2 ruins → M 1584, E 1835, R 1356, X 4380, total 2288."
    let w = DATA.score;
    let cap = |v: u32| v.min(u32::from(w.category_cap));
    let military_points = [
        BuildingKind::Barracks,
        BuildingKind::Stable,
        BuildingKind::Castle,
    ]
    .iter()
    .map(|b| u32::from(DATA.buildings[b].military_score))
    .sum::<u32>();
    // Strength (ATK + DEF) × HP / 100: Militia 100 + 100, Villager 50 + 50.
    let strength = 6 * 200 * 100 / 100 + 4 * 100 * 100 / 100;
    let m = cap((strength * w.per_unit / 200
        + military_points * w.per_military_point
        + 5 * w.per_military_tech
        + 300 * w.per_damage_to_unit)
        / 256);
    let e = cap((4 * w.per_villager
        + w.per_market
        + 3 * w.per_economy_tech
        + 400 * w.per_income
        + 1000 * w.per_treasury)
        / 256);
    let r = cap(8 * w.per_tech / 256);
    let frac = 256 / 2;
    let x = cap((frac * w.full_exploration / 256 + 2 * w.per_ruin) / 256);
    assert_eq!((m, e, r, x), (1584, 1835, 1356, 4380));
    assert_eq!((m + e + r + x) / 4, 2288);
    assert!(DOC.contains("M 1584, E 1835, R 1356, X 4380, total 2288"));
}

#[test]
fn ability_names_match_section_7_4() {
    let listed: BTreeSet<String> = table("### 7.4 Special Abilities Catalogue", 0)
        .into_iter()
        .map(|r| r[0].clone())
        .collect();
    let ours: BTreeSet<String> = <Ability as aok_engine::data::Flag>::ALL
        .iter()
        .map(|a| ron::to_string(a).unwrap())
        .collect();
    assert_eq!(ours, listed);
}
