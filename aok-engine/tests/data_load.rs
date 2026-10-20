//! `GameData::load` on the production data, and its validation on broken data.

use aok_engine::data::{DataSources, ExperimentFlags, GameData, LoadError};

#[test]
fn production_data_loads() {
    let data = GameData::load_test();
    assert_eq!(data.terrain.len(), 17);
    assert_eq!(data.buildings.len(), 15); // all 16 but the naval Port
    assert_eq!(data.civs.len(), 5);
}

/// Loads the production data with one file edited, returning the validation problems.
fn problems_after(edit: impl FnOnce(&mut DataSources<'static>)) -> Vec<String> {
    let mut src = DataSources::EMBEDDED;
    edit(&mut src);
    match GameData::from_sources(&src, ExperimentFlags::EMPTY) {
        Ok(_) => Vec::new(),
        Err(LoadError::Invalid(problems)) => problems,
        Err(e) => panic!("unexpected error: {e}"),
    }
}

fn leak(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

fn replace_once(text: &str, from: &str, to: &str) -> &'static str {
    assert_eq!(text.matches(from).count(), 1, "{from:?} must occur once");
    leak(text.replace(from, to))
}

fn assert_problem(problems: &[String], needle: &str) {
    assert!(
        problems.iter().any(|p| p.contains(needle)),
        "expected a problem containing {needle:?}, got {problems:#?}"
    );
}

#[test]
fn rejects_a_dangling_promotion() {
    let problems = problems_after(|s| {
        s.units = replace_once(
            s.units,
            r#"promoted_unit: Some("HEAVY_HORSE_ARCHERS")"#,
            r#"promoted_unit: Some("HEAVY_HORSE_ARCHERZ")"#,
        )
    });
    assert_problem(
        &problems,
        "HORSE_ARCHERS: promoted_unit: missing unit HEAVY_HORSE_ARCHERZ",
    );
}

#[test]
fn rejects_a_duplicate_tech() {
    let problems = problems_after(|s| {
        s.techs = replace_once(s.techs, r#"id: "TOWN_SCOUTS""#, r#"id: "LOOM""#)
    });
    assert_problem(&problems, "techs.ron: duplicate key");
}

#[test]
fn rejects_a_locked_unit_nothing_unlocks() {
    let problems = problems_after(|s| {
        s.techs = replace_once(
            s.techs,
            r#"UnlockUnit(unit: "CHAMPIONS", points: 2)"#,
            r#"UnlockUnit(unit: "CHAMPIONS", points: 1)"#,
        )
    });
    assert_problem(
        &problems,
        "CHAMPIONS: locked, but techs give it fewer than 2",
    );
}

#[test]
fn rejects_a_roster_unit_outside_its_ages() {
    let problems = problems_after(|s| {
        s.buildings = replace_once(s.buildings, r#"Dark: ["MILITIA"]"#, r#"Dark: ["KNIGHTS"]"#)
    });
    assert_problem(&problems, "KNIGHTS is not available in Dark");
}

#[test]
fn rejects_a_cost_that_can_go_negative() {
    // Militia gold 25 − 15 (CONSCRIPTION) − 20 would be below 0.
    let problems = problems_after(|s| {
        s.civs = replace_once(
            s.civs,
            r#"(target: Unit("SPEARMEN"), food_delta: -10, gold_delta: -10),"#,
            r#"(target: Unit("MILITIA"), food_delta: -10, gold_delta: -20),"#,
        )
    });
    assert_problem(&problems, "JAPANESE: MILITIA can cost below 0");
}

#[test]
fn reports_parse_errors_with_the_file_name() {
    let mut src = DataSources::EMBEDDED;
    src.ruins = "(";
    let err = GameData::from_sources(&src, ExperimentFlags::EMPTY).unwrap_err();
    assert!(err.to_string().starts_with("ruins.ron:"), "{err}");
}

#[test]
fn drops_experimental_records_unless_enabled() {
    let mut src = DataSources::EMBEDDED;
    let boat = r#"
    (
        kind: "TEST_BOAT", ages: [Dark], speed: 3, attack_range: 1, attack_stat: 50,
        defense_stat: 50, cost_food: 100, cost_gold: 125, sight: 6, unit_type: Inf,
        abilities: [], promoted_unit: None, category: Naval, combat_unit: true, convert_rate: 0, heal_amount: 0,
        unconvertible: false, locked: false, is_mercenary: false, is_hero: false,
        bonus_unit: false, civ_exclusive: None, experiment: Some(NAVAL),
    ),
]"#;
    let end = src.units.rfind(']').unwrap();
    src.units = leak(format!("{}{boat}", &src.units[..end]));
    src.buildings = replace_once(
        src.buildings,
        r#"Dark: ["VILLAGER"]"#,
        r#"Dark: ["VILLAGER", "TEST_BOAT"]"#,
    );

    let off = GameData::from_sources(&src, ExperimentFlags::EMPTY).unwrap();
    assert!(!off.units.keys().any(|k| k.as_str() == "TEST_BOAT"));
    let on = GameData::from_sources(&src, [aok_engine::data::Experiment::Naval].into()).unwrap();
    assert!(on.units.keys().any(|k| k.as_str() == "TEST_BOAT"));
}
