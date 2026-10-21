//! `GameData`: the single owned collection of all static records (ARCHITECTURE.md §4.1).

use super::age::AgeAdvanceRecord;
use super::building::{BuildingCategory, BuildingKind, BuildingRecord, MarketPool};
use super::civ::{CivRecord, CostModifierTarget};
use super::hero_power::{HeroPowerRecord, PowerEffect};
use super::library::Library;
use super::random::{EventTable, RandomEventEffect, RuinTable};
use super::score::ScoreWeights;
use super::tech::{
    CostTarget, MatchupRecord, MatchupTarget, SightTarget, TechEffect, TechRecord,
    UnitTargetPredicate,
};
use super::terrain::{TerrainRecord, TerrainSpecial};
use super::unit::{Ability, UnitRecord};
use super::{Age, CivId, Experiment, ExperimentFlags, TechId, TerrainType, UnitKind};
use serde::de::DeserializeOwned;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// The text of every data file. `EMBEDDED` is the production data in `aok-engine/data/`.
#[derive(Clone, Copy, Debug)]
pub struct DataSources<'a> {
    pub terrain: &'a str,
    pub units: &'a str,
    pub buildings: &'a str,
    pub techs: &'a str,
    pub ages: &'a str,
    pub market_pools: &'a str,
    pub civs: &'a str,
    pub hero_powers: &'a str,
    pub matchups: &'a str,
    pub ruins: &'a str,
    pub events: &'a str,
    pub scoring: &'a str,
    pub library: &'a str,
}

impl DataSources<'static> {
    pub const EMBEDDED: Self = Self {
        terrain: include_str!("../../data/terrain.ron"),
        units: include_str!("../../data/units.ron"),
        buildings: include_str!("../../data/buildings.ron"),
        techs: include_str!("../../data/techs.ron"),
        ages: include_str!("../../data/ages.ron"),
        market_pools: include_str!("../../data/market_pools.ron"),
        civs: include_str!("../../data/civs.ron"),
        hero_powers: include_str!("../../data/hero_powers.ron"),
        matchups: include_str!("../../data/matchups.ron"),
        ruins: include_str!("../../data/ruins.ron"),
        events: include_str!("../../data/events.ron"),
        scoring: include_str!("../../data/scoring.ron"),
        library: include_str!("../../data/library.ron"),
    };
}

#[derive(Debug, thiserror::Error)]
pub enum LoadError {
    #[error("{file}: {source}")]
    Parse {
        file: &'static str,
        source: ron::error::SpannedError,
    },
    #[error("invalid game data:\n{}", .0.join("\n"))]
    Invalid(Vec<String>),
}

/// Immutable after load; passed as `&GameData` to every system function.
#[derive(Clone, Debug)]
pub struct GameData {
    pub terrain: BTreeMap<TerrainType, TerrainRecord>,
    pub units: BTreeMap<UnitKind, UnitRecord>,
    pub buildings: BTreeMap<BuildingKind, BuildingRecord>,
    pub techs: BTreeMap<TechId, TechRecord>,
    pub civs: BTreeMap<CivId, CivRecord>,
    /// Index = power slot.
    pub hero_powers: BTreeMap<CivId, Vec<HeroPowerRecord>>,
    pub matchups: Vec<MatchupRecord>,
    /// Dark→Feudal, Feudal→Castle, Castle→Imperial.
    pub age_advance: [AgeAdvanceRecord; 3],
    pub ruins: RuinTable,
    pub events: EventTable,
    /// Indexed by `Age::index`; Dark is empty. Each list is sorted and deduplicated so PRNG
    /// indices are stable (ARCHITECTURE.md §8.10).
    pub market_pools: [MarketPool; 4],
    pub score: ScoreWeights,
    /// Display text only (`library.rs`).
    pub library: Library,
}

impl GameData {
    /// Loads the embedded production data, keeping records of the enabled experiments.
    pub fn load(experiments: ExperimentFlags) -> Result<Self, LoadError> {
        Self::from_sources(&DataSources::EMBEDDED, experiments)
    }

    /// The production data with no experiments, for tests. There is no separate test dataset.
    pub fn load_test() -> Self {
        Self::load(ExperimentFlags::EMPTY).unwrap_or_else(|e| panic!("{e}"))
    }

    pub fn from_sources(
        src: &DataSources,
        experiments: ExperimentFlags,
    ) -> Result<Self, LoadError> {
        let enabled = |e: Option<Experiment>| e.is_none_or(|e| experiments.contains(e));
        let mut problems = Vec::new();

        let terrain = keyed(
            parse::<Vec<TerrainRecord>>("terrain.ron", src.terrain)?,
            |r| r.kind,
            "terrain.ron",
            &mut problems,
        );

        let all_units = parse::<Vec<UnitRecord>>("units.ron", src.units)?;
        let dropped_units: BTreeSet<UnitKind> = all_units
            .iter()
            .filter(|u| !enabled(u.experiment))
            .map(|u| u.kind)
            .collect();
        let units = keyed(
            all_units.into_iter().filter(|u| enabled(u.experiment)),
            |r| r.kind,
            "units.ron",
            &mut problems,
        );

        let mut buildings = keyed(
            parse::<Vec<BuildingRecord>>("buildings.ron", src.buildings)?
                .into_iter()
                .filter(|b| enabled(b.experiment)),
            |r| r.kind,
            "buildings.ron",
            &mut problems,
        );
        // Rosters of non-experimental buildings may list experimental units.
        for b in buildings.values_mut() {
            for list in b.unit_roster.values_mut() {
                list.retain(|u| !dropped_units.contains(u));
            }
        }

        let all_techs = parse::<Vec<TechRecord>>("techs.ron", src.techs)?;
        let dropped_techs: BTreeSet<TechId> = all_techs
            .iter()
            .filter(|t| !enabled(t.experiment))
            .map(|t| t.id)
            .collect();
        let techs = keyed(
            all_techs.into_iter().filter(|t| enabled(t.experiment)),
            |r| r.id,
            "techs.ron",
            &mut problems,
        );

        let civs = keyed(
            parse::<Vec<CivRecord>>("civs.ron", src.civs)?,
            |r| r.id,
            "civs.ron",
            &mut problems,
        );

        let ages = parse::<Vec<AgeAdvanceRecord>>("ages.ron", src.ages)?;
        let expected_from = [Age::Dark, Age::Feudal, Age::Castle];
        if ages.iter().map(|a| a.from).ne(expected_from) {
            problems.push("ages.ron: expected exactly Dark, Feudal, Castle, in that order".into());
        }

        let mut pools = parse::<BTreeMap<Age, MarketPool>>("market_pools.ron", src.market_pools)?;
        let market_pools = Age::ALL.map(|age| {
            let mut pool = pools.remove(&age).unwrap_or_default();
            for list in [&mut pool.regular, &mut pool.mercenary] {
                list.sort();
                list.dedup();
            }
            pool
        });

        let data = GameData {
            terrain,
            units,
            buildings,
            techs,
            civs,
            hero_powers: parse("hero_powers.ron", src.hero_powers)?,
            matchups: parse("matchups.ron", src.matchups)?,
            age_advance: match <[AgeAdvanceRecord; 3]>::try_from(ages) {
                Ok(ages) => ages,
                Err(_) => return Err(LoadError::Invalid(problems)),
            },
            ruins: parse("ruins.ron", src.ruins)?,
            events: parse("events.ron", src.events)?,
            market_pools,
            score: parse("scoring.ron", src.scoring)?,
            // The text of records an experiment drops goes with them.
            library: {
                let mut lib: Library = parse("library.ron", src.library)?;
                lib.units.retain(|u, _| !dropped_units.contains(u));
                lib.techs.retain(|t, _| !dropped_techs.contains(t));
                lib
            },
        };
        data.validate(&mut problems);
        if problems.is_empty() {
            Ok(data)
        } else {
            Err(LoadError::Invalid(problems))
        }
    }

    pub fn age_advance_from(&self, age: Age) -> Option<&AgeAdvanceRecord> {
        self.age_advance.get(age.index())
    }

    pub fn market_pool(&self, age: Age) -> &MarketPool {
        &self.market_pools[age.index()]
    }

    fn validate(&self, p: &mut Vec<String>) {
        self.validate_terrain(p);
        self.validate_units(p);
        self.validate_buildings(p);
        self.validate_techs(p);
        self.validate_civs(p);
        self.validate_tables(p);
        self.validate_costs(p);
        self.validate_library(p);
    }

    fn validate_terrain(&self, p: &mut Vec<String>) {
        for t in self.terrain.values() {
            let blocked = t.special.contains(TerrainSpecial::NavalOnly)
                || t.special.contains(TerrainSpecial::Impassable);
            match t.speed_cost {
                None if !blocked => {
                    p.push(problem(&t.kind, "no speed_cost but land units may enter"))
                }
                Some(0) => p.push(problem(&t.kind, "speed_cost is 0")),
                _ => {}
            }
            if t.sight_cost == 0 {
                p.push(problem(&t.kind, "sight_cost is 0"));
            }
        }
    }

    fn validate_units(&self, p: &mut Vec<String>) {
        let unlock_points = self.unlock_points();
        for u in self.units.values() {
            let k = &u.kind;
            if u.ages.is_empty() {
                p.push(problem(k, "available in no age"));
            }
            if u.speed == 0 || u.attack_range == 0 || u.sight == 0 {
                p.push(problem(
                    k,
                    "speed, attack_range and sight must be at least 1",
                ));
            }
            if u.abilities.contains(Ability::MinRange2) && u.attack_range < 2 {
                p.push(problem(k, "MIN_RANGE_2 with attack_range below 2"));
            }
            if let Some(next) = &u.promoted_unit {
                self.check_unit(next, &format!("{k}: promoted_unit"), p);
            }
            if let Some(civ) = &u.civ_exclusive {
                self.check_civ(civ, &format!("{k}: civ_exclusive"), p);
            }
            if u.is_hero {
                if u.attack_stat != 0 || u.defense_stat != 0 || u.cost_food != 0 || u.cost_gold != 0
                {
                    p.push(problem(k, "hero stats and costs belong in civs.ron"));
                }
                if !u.abilities.contains(Ability::HeroPowers) || u.civ_exclusive.is_none() {
                    p.push(problem(k, "a hero needs HERO_POWERS and civ_exclusive"));
                }
            }
            let converts = u.abilities.contains(Ability::Convert)
                || u.abilities.contains(Ability::ImprovedConvert);
            if converts != (u.convert_rate > 0) {
                p.push(problem(
                    k,
                    "convert_rate must be set exactly for CONVERT units",
                ));
            }
            let heals =
                u.abilities.contains(Ability::Heal) || u.abilities.contains(Ability::ImprovedHeal);
            if heals != (u.heal_amount > 0) {
                p.push(problem(k, "heal_amount must be set exactly for HEAL units"));
            }
            let points = unlock_points.get(k).copied().unwrap_or(0);
            if u.locked && points < 2 {
                p.push(problem(
                    k,
                    "locked, but techs give it fewer than 2 unlock points",
                ));
            }
            if !u.locked && points > 0 {
                p.push(problem(k, "not locked, but a tech unlocks it"));
            }
        }
    }

    fn validate_buildings(&self, p: &mut Vec<String>) {
        for b in self.buildings.values() {
            let k = format!("{:?}", b.kind);
            if !matches!(b.footprint, 1 | 2) {
                p.push(format!("{k}: footprint must be 1 or 2"));
            }
            let expected = match b.kind {
                BuildingKind::Farm => Some(BuildingCategory::Farm),
                BuildingKind::Mine => Some(BuildingCategory::Mine),
                BuildingKind::Castle => Some(BuildingCategory::Castle),
                _ => None,
            };
            if expected.is_some_and(|c| Some(c) != b.building_category) {
                p.push(format!("{k}: wrong building_category"));
            }
            for (age, list) in &b.unit_roster {
                if *age < b.min_age {
                    p.push(format!(
                        "{k}: roster for {age:?}, before the building is available"
                    ));
                }
                for unit in list {
                    let ctx = format!("{k}: {age:?} roster");
                    if let Some(u) = self.check_unit(unit, &ctx, p)
                        && !u.ages.contains(*age)
                    {
                        p.push(format!("{ctx}: {unit} is not available in {age:?}"));
                    }
                }
                if has_duplicates(list) {
                    p.push(format!("{k}: {age:?} roster lists a unit twice"));
                }
            }
        }
    }

    fn validate_techs(&self, p: &mut Vec<String>) {
        for t in self.techs.values() {
            let ctx = t.id.to_string();
            match self.buildings.get(&t.building) {
                None => p.push(format!(
                    "{ctx}: researched at missing building {:?}",
                    t.building
                )),
                Some(b) if t.min_age < b.min_age => {
                    p.push(format!("{ctx}: available before its building"))
                }
                Some(_) => {}
            }
            if t.effects.is_empty() {
                p.push(format!("{ctx}: no effects"));
            }
            for effect in &t.effects {
                self.check_effect(effect, &ctx, p);
            }
        }
    }

    fn check_effect(&self, effect: &TechEffect, ctx: &str, p: &mut Vec<String>) {
        match effect {
            TechEffect::UnitStatPct { target, .. }
            | TechEffect::AtkVsBuildingsPct { target, .. }
            | TechEffect::MoveBonus { target, .. }
            | TechEffect::SightBonus {
                target: SightTarget::Units(target),
                ..
            } => self.check_predicate(target, ctx, p),
            TechEffect::MatchupOverride {
                attacker, target, ..
            } => {
                self.check_predicate(attacker, ctx, p);
                self.check_matchup_target(target, ctx, p);
            }
            TechEffect::CostFlat {
                target: CostTarget::Unit(unit),
                ..
            } => {
                self.check_unit(unit, ctx, p);
            }
            TechEffect::CostFlat {
                target: CostTarget::Buildings(kinds),
                ..
            } => self.check_buildings(kinds, ctx, p),
            TechEffect::UnlockUnit { unit, points } => {
                if !matches!(points, 1 | 2) {
                    p.push(format!("{ctx}: unlock points must be 1 or 2"));
                }
                self.check_unit(unit, ctx, p);
            }
            TechEffect::BuildingDefPct { .. }
            | TechEffect::IncomePct { .. }
            | TechEffect::CostFlat { .. }
            | TechEffect::MarketSurchargeDelta { .. }
            | TechEffect::TradeRateImprovement
            | TechEffect::SightBonus { .. }
            | TechEffect::Spies => {}
        }
    }

    fn validate_civs(&self, p: &mut Vec<String>) {
        for c in self.civs.values() {
            let id = &c.id;
            if let Some(hero) = self.check_unit(&c.hero_unit, &format!("{id}: hero_unit"), p)
                && (!hero.is_hero || hero.civ_exclusive.as_ref() != Some(id))
            {
                p.push(format!("{id}: hero_unit must be a hero exclusive to {id}"));
            }
            let special = self.check_unit(&c.special_unit, &format!("{id}: special_unit"), p);
            self.check_unit(
                &c.special_unit_elite,
                &format!("{id}: special_unit_elite"),
                p,
            );
            if let Some(special) = special
                && (special.civ_exclusive.as_ref() != Some(id)
                    || special.promoted_unit.as_ref() != Some(&c.special_unit_elite))
            {
                p.push(format!(
                    "{id}: special_unit must be exclusive to {id} and promote to special_unit_elite"
                ));
            }
            if Age::ALL.iter().any(|a| !c.hero_age_stats.contains_key(a)) {
                p.push(format!("{id}: hero_age_stats needs every age"));
            }
            for m in &c.cost_modifiers {
                let ctx = format!("{id}: cost modifier");
                match &m.target {
                    CostModifierTarget::Unit(unit) => {
                        self.check_unit(unit, &ctx, p);
                    }
                    CostModifierTarget::Building(kind) => self.check_buildings(&[*kind], &ctx, p),
                    CostModifierTarget::Tech(tech) if !self.techs.contains_key(tech) => {
                        p.push(format!("{ctx}: missing tech {tech}"))
                    }
                    CostModifierTarget::Tech(_) | CostModifierTarget::Type(_) => {}
                }
            }
            match self.hero_powers.get(id).map(Vec::len) {
                Some(1..=4) => {}
                _ => p.push(format!("{id}: needs 1 to 4 hero powers")),
            }
        }
        for (civ, powers) in &self.hero_powers {
            self.check_civ(civ, "hero_powers.ron", p);
            for power in powers {
                let ctx = format!("{civ}: {}", power.name);
                if power.effects.is_empty() {
                    p.push(format!("{ctx}: no effects"));
                }
                for effect in &power.effects {
                    if let PowerEffect::AtkVsPct { target, .. } = effect {
                        self.check_matchup_target(target, &ctx, p);
                    }
                }
            }
        }
    }

    fn validate_tables(&self, p: &mut Vec<String>) {
        let mut pairs = BTreeSet::new();
        for m in &self.matchups {
            self.check_matchup_target(&m.target, "matchups.ron", p);
            if !pairs.insert(format!("{:?}/{:?}", m.attacker, m.target)) {
                p.push(format!(
                    "matchups.ron: {:?} vs {:?} listed twice",
                    m.attacker, m.target
                ));
            }
        }

        for (age, pool) in Age::ALL.iter().zip(&self.market_pools) {
            let ctx = format!("market_pools.ron: {age:?}");
            if pool.mercenary_chance > 100 {
                p.push(format!("{ctx}: mercenary_chance above 100"));
            }
            if pool.mercenary_chance > 0 && pool.mercenary.is_empty() {
                p.push(format!("{ctx}: mercenary_chance with no mercenaries"));
            }
            for (list, mercenary) in [(&pool.regular, false), (&pool.mercenary, true)] {
                for unit in list {
                    if let Some(u) = self.check_unit(unit, &ctx, p)
                        && (!u.ages.contains(*age) || u.is_mercenary != mercenary)
                    {
                        p.push(format!("{ctx}: {unit} is in the wrong pool or age"));
                    }
                }
            }
        }

        let ruins = &self.ruins;
        let kinds: BTreeSet<_> = ruins.outcomes.iter().map(|o| o.outcome).collect();
        if kinds.len() != ruins.outcomes.len() || ruins.outcomes.iter().all(|o| o.weight == 0) {
            p.push("ruins.ron: outcomes must be distinct with a non-zero total weight".into());
        }
        for age in Age::ALL {
            match ruins.follower_by_age.get(&age) {
                Some(unit) => {
                    self.check_unit(unit, "ruins.ron", p);
                }
                None => p.push(format!("ruins.ron: no follower for {age:?}")),
            }
        }

        let events = &self.events;
        let kinds: BTreeSet<_> = events.events.iter().map(|e| e.kind).collect();
        if events.chance_pct > 100 || events.events.is_empty() || kinds.len() != events.events.len()
        {
            p.push("events.ron: needs distinct events and a chance of at most 100".into());
        }
        for e in &events.events {
            if let RandomEventEffect::SpawnOnTownCenters { unit } = &e.effect {
                self.check_unit(unit, "events.ron", p);
            }
        }

        if self.score.category_cap == 0 {
            p.push("scoring.ron: category_cap is 0".into());
        }
    }

    /// Sanity check: base cost plus the civ delta plus every tech reduction that can apply stays
    /// ≥ 0 for every civ. Final costs are clamped at 0 (REQUIREMENTS.md §6.4, DIVERGENCE §18 #24),
    /// but only a hero-power discount should ever need that; without one, a negative means a data
    /// error.
    fn validate_costs(&self, p: &mut Vec<String>) {
        for civ in self.civs.values() {
            for u in self.units.values() {
                // A hero's base cost is its owner's per-age respawn price.
                let bases: Vec<(i64, i64)> = if !u.is_hero {
                    vec![(u.cost_food.into(), u.cost_gold.into())]
                } else if u.civ_exclusive.as_ref() == Some(&civ.id) {
                    civ.hero_age_stats
                        .values()
                        .map(|s| (s.cost_food.into(), s.cost_gold.into()))
                        .collect()
                } else {
                    continue;
                };
                let mut delta = (0, 0);
                for m in &civ.cost_modifiers {
                    let hit = match &m.target {
                        CostModifierTarget::Unit(k) => *k == u.kind,
                        CostModifierTarget::Type(t) => *t == u.unit_type,
                        _ => false,
                    };
                    if hit {
                        delta.0 += i64::from(m.food_delta);
                        delta.1 += i64::from(m.gold_delta);
                    }
                }
                for (f, g) in self.tech_cost_deltas(|t| match t {
                    CostTarget::Type(t) => *t == u.unit_type,
                    CostTarget::Unit(k) => *k == u.kind,
                    CostTarget::Buildings(_) => false,
                }) {
                    delta.0 += f;
                    delta.1 += g;
                }
                if bases.iter().any(|b| b.0 + delta.0 < 0 || b.1 + delta.1 < 0) {
                    p.push(format!("{}: {} can cost below 0", civ.id, u.kind));
                }
            }
            for b in self.buildings.values() {
                let mut cost = (i64::from(b.cost_food), i64::from(b.cost_gold));
                for m in &civ.cost_modifiers {
                    if m.target == CostModifierTarget::Building(b.kind) {
                        cost.0 += i64::from(m.food_delta);
                        cost.1 += i64::from(m.gold_delta);
                    }
                }
                for (f, g) in self.tech_cost_deltas(|t| match t {
                    CostTarget::Buildings(kinds) => kinds.contains(&b.kind),
                    _ => false,
                }) {
                    cost.0 += f;
                    cost.1 += g;
                }
                if cost.0 < 0 || cost.1 < 0 {
                    p.push(format!("{}: {:?} can cost below 0", civ.id, b.kind));
                }
            }
        }
    }

    fn tech_cost_deltas(&self, hit: impl Fn(&CostTarget) -> bool) -> Vec<(i64, i64)> {
        self.techs
            .values()
            .flat_map(|t| &t.effects)
            .filter_map(|e| match e {
                TechEffect::CostFlat {
                    target,
                    food_delta,
                    gold_delta,
                } if hit(target) => Some((i64::from(*food_delta), i64::from(*gold_delta))),
                _ => None,
            })
            .collect()
    }

    fn unlock_points(&self) -> BTreeMap<UnitKind, u32> {
        let mut points = BTreeMap::new();
        for effect in self.techs.values().flat_map(|t| &t.effects) {
            if let TechEffect::UnlockUnit { unit, points: n } = effect {
                *points.entry(*unit).or_default() += u32::from(*n);
            }
        }
        points
    }

    /// Every library key names a loaded record and every article reference exists.
    fn validate_library(&self, p: &mut Vec<String>) {
        let lib = &self.library;
        let ctx = "library.ron";
        let mut ids = BTreeSet::new();
        for a in &lib.articles {
            if !ids.insert(a.id.as_str()) {
                p.push(format!("{ctx}: article {} listed twice", a.id));
            }
            if a.paragraphs.is_empty() {
                p.push(format!("{ctx}: article {} is empty", a.id));
            }
        }
        let mut check_article = |id: &str, what: &str| {
            if !ids.contains(id) {
                p.push(format!("{ctx}: {what}: missing article {id}"));
            }
        };
        for (unit, article) in &lib.units {
            check_article(article, unit.as_str());
        }
        for (kind, article) in &lib.buildings {
            check_article(article, &format!("{kind:?}"));
        }
        for (tech, text) in &lib.techs {
            if let Some(article) = &text.article {
                check_article(article, tech.as_str());
            }
        }
        for (civ, text) in &lib.civs {
            check_article(&text.article, civ.as_str());
        }
        for (age, text) in &lib.ages {
            check_article(&text.article, &format!("{age:?}"));
        }
        for unit in lib.units.keys() {
            self.check_unit(unit, ctx, p);
        }
        let kinds: Vec<BuildingKind> = lib.buildings.keys().copied().collect();
        self.check_buildings(&kinds, ctx, p);
        for tech in lib.techs.keys() {
            if !self.techs.contains_key(tech) {
                p.push(format!("{ctx}: missing tech {tech}"));
            }
        }
        for civ in lib.civs.keys() {
            self.check_civ(civ, ctx, p);
        }
        let powers: BTreeSet<&str> = self
            .hero_powers
            .values()
            .flatten()
            .map(|h| h.name.as_str())
            .collect();
        for name in lib.hero_powers.keys() {
            if !powers.contains(name.as_str()) {
                p.push(format!("{ctx}: missing hero power {name}"));
            }
        }
    }

    fn check_unit(&self, kind: &UnitKind, ctx: &str, p: &mut Vec<String>) -> Option<&UnitRecord> {
        let found = self.units.get(kind);
        if found.is_none() {
            p.push(format!("{ctx}: missing unit {kind}"));
        }
        found
    }

    fn check_civ(&self, civ: &CivId, ctx: &str, p: &mut Vec<String>) {
        if !self.civs.contains_key(civ) {
            p.push(format!("{ctx}: missing civ {civ}"));
        }
    }

    fn check_buildings(&self, kinds: &[BuildingKind], ctx: &str, p: &mut Vec<String>) {
        for kind in kinds {
            if !self.buildings.contains_key(kind) {
                p.push(format!("{ctx}: missing building {kind:?}"));
            }
        }
    }

    fn check_predicate(&self, target: &UnitTargetPredicate, ctx: &str, p: &mut Vec<String>) {
        if let UnitTargetPredicate::Kinds(kinds) = target {
            if kinds.is_empty() {
                p.push(format!("{ctx}: empty unit list"));
            }
            for kind in kinds {
                self.check_unit(kind, ctx, p);
            }
        }
    }

    fn check_matchup_target(&self, target: &MatchupTarget, ctx: &str, p: &mut Vec<String>) {
        if let MatchupTarget::Buildings(kinds) = target {
            self.check_buildings(kinds, ctx, p);
        }
    }
}

fn parse<T: DeserializeOwned>(file: &'static str, text: &str) -> Result<T, LoadError> {
    ron::from_str(text).map_err(|source| LoadError::Parse { file, source })
}

/// Builds a map from records, reporting duplicate keys.
fn keyed<K: Ord + fmt::Debug, R>(
    records: impl IntoIterator<Item = R>,
    key: impl Fn(&R) -> K,
    file: &str,
    p: &mut Vec<String>,
) -> BTreeMap<K, R> {
    let mut map = BTreeMap::new();
    for r in records {
        let k = key(&r);
        if map.contains_key(&k) {
            p.push(format!("{file}: duplicate key {k:?}"));
        }
        map.insert(k, r);
    }
    map
}

fn problem(what: &impl fmt::Display, msg: &str) -> String {
    format!("{what}: {msg}")
}

fn has_duplicates<T: Ord>(list: &[T]) -> bool {
    list.iter().collect::<BTreeSet<_>>().len() != list.len()
}
