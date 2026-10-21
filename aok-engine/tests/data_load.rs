//! `GameData::load` on the production data, and its validation on broken data.

use aok_engine::data::{DataSources, ExperimentFlags, GameData, LoadError, UnitKind};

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
fn rejects_an_unknown_unit_name() {
    let mut src = DataSources::EMBEDDED;
    src.units = replace_once(
        src.units,
        r#"promoted_unit: Some("HEAVY_HORSE_ARCHERS")"#,
        r#"promoted_unit: Some("HEAVY_HORSE_ARCHERZ")"#,
    );
    let err = GameData::from_sources(&src, ExperimentFlags::EMPTY).unwrap_err();
    let err = err.to_string();
    assert!(
        err.starts_with("units.ron:") && err.contains("unknown UnitKind \"HEAVY_HORSE_ARCHERZ\""),
        "{err}"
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
    src.units = replace_once(
        src.units,
        r#"kind: "WELSH_BOWMEN","#,
        r#"kind: "WELSH_BOWMEN", experiment: Some(NAVAL),"#,
    );
    let off = GameData::from_sources(&src, ExperimentFlags::EMPTY).unwrap();
    assert!(!off.units.contains_key(&UnitKind::WelshBowmen));
    let on = GameData::from_sources(&src, [aok_engine::data::Experiment::Naval].into()).unwrap();
    assert!(on.units.contains_key(&UnitKind::WelshBowmen));
}
