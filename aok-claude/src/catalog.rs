//! Reference lookups for the seat: the rules digest and the data tables (units, buildings,
//! techs, terrain, civilizations), as the seat's civilization and age see them. Numbers come
//! from the loaded data, so they stay true when the data changes.

use crate::seat::age_name;
use crate::text::{
    building_name, cost, enum_name, parse_building_kind, parse_tech, parse_unit_kind, pretty,
    tech_name, unit_name,
};
use aok_engine::data::building::BuildingKind;
use aok_engine::data::{Age, GameData, ResourceCost, UnitKind};
use aok_engine::modifier::{CostKind, effective_cost};
use aok_engine::state::{GameState, PlayerId};
use std::fmt::Write;

pub const TOPICS: &str =
    "rules, units, buildings, techs, terrain, civs, or the name of a unit, building or tech";

/// The rules a player needs, in brief; REQUIREMENTS.md has every detail.
pub const RULES: &str = "\
RULES DIGEST — Eon of Realms plays by the rules of Age of Empires: The Age of Kings (Nintendo DS).

Turns. Players take turns; a round (a \"day\") is one turn each. Income arrives at the start of
your turn; you give orders; end_turn passes play on.

Units. Each unit gets one order per turn: a move (up to its move points) and/or one action
(attack, build, convert, heal, merge, power, relic…). It may act after moving, or act without
moving, which gives up the move. A unit that has acted cannot move. Newly trained units appear
on their building's tile at 50 HP and can act from your next turn (+50 HP then). A building
cannot train while a unit stands on its tile: move new units off it.

Movement. Entering a tile costs plains/desert 2, hills/forest/swamp/ford 3, mountain 4, bridge
2, road 1, any building 1; water and chasms are impassable; cavalry cannot enter swamp, siege
cannot enter mountain/swamp/ford. A unit may pass friendly units but never enemies, and cannot
end on an occupied tile or an enemy building. Moving into an enemy you could not see stops the
unit before it (ambush) and ends its turn. A move reveals the map once it is kept (after the
unit's next order or anything else); a unit cannot attack an enemy its own move uncovered.

Combat. Deterministic: the previews you are shown are exact. The attacker strikes, then the
defender counters if it can reach back (some units strike first). Damage = ATK × HP / (2 × DEF),
at least 1: a wounded unit hits weaker, so strike with healthy units and finish wounded enemies.
Terrain DEF (hills/forest/swamp/ford +20%, mountain/bridge +40%, buildings their own bonus)
protects a unit only when it is attacked on the enemy's turn, not an attacker taking a counter:
end your turn on good ground. Ranged units get +1 range on hills and mountains. Type matchups:
cavalry +33% ATK and DEF against infantry and ranged; infantry +33% against siege and buildings;
siege +50% against buildings; ranged and cavalry −50% against buildings. Anti-cavalry and
first-strike units (Spearmen, Pikemen, Skirmishers…) turn the order of strikes. Every 3 battles
a unit earns a ribbon: +15% ATK and DEF, up to 3. Two damaged units of the same kind can merge.

Economy. Two resources, food and gold, start at 1500 each. Income each turn comes from Town
Centers (food and gold), Mills (food; built on wheat), Farms (food; beside a Mill), Mines (gold;
on a gold deposit), Wonders, and relics in Churches (gold). Income scales with the building's HP.
Unit cap = 7 below 725 total income, +1 per 125 more (max 40; 30 in a 4-player game): income is
army size. Trade at a Town Center or Market: 100 of one resource for 250 of the other (cheaper
with a Market and trade techs).

Building. A Villager builds on the tile it stands on (move it there first; orders do this for
you). The cost is paid at once; the building appears unfinished at 50 HP and completes at your
next turn start if the Villager is still on it (else use finish later). With no Town Center you
can build only a Town Center. Town buildings (Barracks, Archery Range, Stable, Blacksmith,
Market, Church, Siege Workshop, University) must touch an own completed Town Center on a side;
Towers go on its diagonals. Mills on wheat, Mines on gold deposits, Farms beside a Mill.
Castles and Wonders are 2×2. Town Centers: at least 6 tiles (Manhattan) from every Town Center,
at most 4 (3 with 4 players); Castles at most one per completed Town Center.

Research. One research at a time, tech or Age Up: paid at once, done at your next turn start.
Age Up needs techs of your current age (Dark 3, Feudal 7, Castle 11) and 500/500, 1000/1000,
1500/1500 food/gold. A new age unlocks units, buildings and techs and promotes existing units.

Towns. Destroying a Town Center deactivates the town buildings around it (a white flag marks
its tile); a Town Center completed on the flag captures them. Destroying a Mill deactivates its
Farms; a new Mill beside them takes them. Inactive buildings produce nothing.

Monks (Church, Castle Age). Heal an adjacent friend; convert an enemy within 2 tiles (the chance
is shown; heroes, Monks and special units cannot be converted); carry a relic to an own Church
(+200 gold per turn each). Heroes (one per civilization) have powers that depend on the units
around them; a fallen hero can be retrained at a Church. Ruins: the first unit to stop on one
gets a random reward (food, gold, a unit, a tech), or is lost.

Victory: see the briefing. In every mode the last team with a working Town Center or a Villager
wins; on maps where a side starts with neither, a player is out with no units, no Town Centers and
no Castles. Wonders do not keep a player in the game.";

pub fn lookup(s: &GameState, d: &GameData, p: PlayerId, topic: &str) -> Result<String, String> {
    let t = topic.trim().to_ascii_lowercase();
    match t.as_str() {
        "" | "rules" | "help" => Ok(RULES.to_owned()),
        "units" => Ok(units(s, d, p)),
        "buildings" => Ok(buildings(s, d, p)),
        "techs" | "technologies" | "research" => Ok(techs(s, d, p)),
        "terrain" => Ok(terrain(d)),
        "civs" | "civilizations" => Ok(civs(d)),
        _ => {
            if let Some(k) = parse_unit_kind(topic) {
                return Ok(unit_detail(s, d, p, k));
            }
            if let Some(k) = parse_building_kind(topic) {
                return Ok(building_detail(s, d, p, k));
            }
            if let Some(t) = parse_tech(topic) {
                let rec = &d.techs[&t];
                let text = d.library.techs.get(&t);
                return Ok(format!(
                    "{} ({}): {} Age, at {}, costs {} for you. {}\n{}",
                    t.as_str(),
                    tech_name(t),
                    age_name(rec.min_age),
                    building_name(rec.building),
                    cost(effective_cost(s, d, p, &CostKind::Research(t))),
                    text.map(|x| x.effect.as_str()).unwrap_or_default(),
                    text.map(|x| x.blurb.as_str()).unwrap_or_default()
                ));
            }
            Err(format!("no catalog entry for {topic:?}; topics: {TOPICS}"))
        }
    }
}

fn ages(set: &aok_engine::data::AgeSet) -> String {
    let v: Vec<&str> = Age::ALL
        .iter()
        .filter(|a| set.contains(**a))
        .map(|a| age_name(*a))
        .collect();
    v.join("/")
}

/// Where the seat's civilization trains `kind`.
fn trained_at(s: &GameState, d: &GameData, p: PlayerId, kind: UnitKind) -> Vec<BuildingKind> {
    let _ = (s, p);
    d.buildings
        .values()
        .filter(|b| b.unit_roster.values().any(|r| r.contains(&kind)))
        .map(|b| b.kind)
        .collect()
}

fn usable(s: &GameState, d: &GameData, p: PlayerId, kind: UnitKind) -> bool {
    let u = &d.units[&kind];
    let civ = s.player(p).civ;
    u.experiment.is_none()
        && (s.config.bonus_units || !u.bonus_unit)
        && (!s.config.civ_specials || u.civ_exclusive.is_none_or(|c| c == civ))
        && !u.is_hero
}

fn units(s: &GameState, d: &GameData, p: PlayerId) -> String {
    let mut o = String::from(
        "Units you can train (name: ages | cost for you | ATK DEF range move sight | type | where | abilities):\n",
    );
    for (kind, u) in &d.units {
        if !usable(s, d, p, *kind) {
            continue;
        }
        let at = trained_at(s, d, p, *kind);
        if at.is_empty() {
            continue;
        }
        let c = effective_cost(
            s,
            d,
            p,
            &CostKind::Train {
                building: at[0],
                unit: *kind,
            },
        );
        let abilities: Vec<String> = u.abilities.iter().map(|a| pretty(&enum_name(&a))).collect();
        let _ = writeln!(
            o,
            "  {}: {} | {} | {} {} {} {} {} | {:?} | {} | {}{}",
            kind.as_str(),
            ages(&u.ages),
            cost(c),
            u.attack_stat,
            u.defense_stat,
            u.attack_range,
            u.speed,
            u.sight,
            u.unit_type,
            at.iter()
                .map(|b| building_name(*b))
                .collect::<Vec<_>>()
                .join("/"),
            abilities.join(", "),
            if u.locked {
                " | needs an unlocking tech"
            } else {
                ""
            }
        );
    }
    let civ = &d.civs[&s.player(p).civ];
    let _ = writeln!(
        o,
        "Your hero: {} (retrained at a Church if it falls). Your special unit: {}.",
        unit_name(civ.hero_unit),
        unit_name(civ.special_unit)
    );
    o.push_str("Units promote to their next form when you advance an age.");
    o
}

fn buildings(s: &GameState, d: &GameData, p: PlayerId) -> String {
    let mut o = String::from(
        "Buildings (name: age | cost for you | base income f/g | DEF | size | notes):\n",
    );
    for (kind, b) in &d.buildings {
        if b.experiment.is_some() {
            continue;
        }
        let c = effective_cost(s, d, p, &CostKind::Build(*kind));
        let note = match kind {
            BuildingKind::TownCenter => {
                "hub; trains Villagers; trading post; 6+ tiles from other TCs"
            }
            BuildingKind::Mill => "on wheat; Farms go beside it",
            BuildingKind::Farm => "beside an own Mill",
            BuildingKind::Mine => "on a gold deposit",
            BuildingKind::Tower => {
                "on a Town Center's diagonal; +25% DEF to adjacent town buildings"
            }
            BuildingKind::Castle => "2×2; one per completed TC; keeps you in the game",
            BuildingKind::Wonder => "2×2; Wonder victory; income",
            _ if b.is_town_building => "beside an own completed Town Center",
            _ => "",
        };
        let _ = writeln!(
            o,
            "  {}: {} | {} | {}/{} | {} | {}×{} | {note}",
            enum_name(kind),
            age_name(b.min_age),
            cost(c),
            b.food_income,
            b.gold_income,
            b.defense_stat,
            b.footprint,
            b.footprint
        );
    }
    o
}

fn techs(s: &GameState, d: &GameData, p: PlayerId) -> String {
    let me = s.player(p);
    let mut o = String::from("Techs by age (name at building: cost for you — effect) [done]:\n");
    for age in Age::ALL {
        let _ = writeln!(o, "{} Age:", age_name(age));
        for t in d
            .techs
            .values()
            .filter(|t| t.min_age == age && t.experiment.is_none())
        {
            let _ = writeln!(
                o,
                "  {} at {}: {} — {}{}",
                t.id.as_str(),
                building_name(t.building),
                cost(effective_cost(s, d, p, &CostKind::Research(t.id))),
                d.library
                    .techs
                    .get(&t.id)
                    .map(|x| x.effect.as_str())
                    .unwrap_or_default(),
                if me.researched_techs.contains(&t.id) {
                    " [done]"
                } else {
                    ""
                }
            );
        }
    }
    o
}

fn terrain(d: &GameData) -> String {
    let mut o =
        String::from("Terrain (move cost | DEF % | ranged range bonus | sight bonus | notes):\n");
    for (t, r) in &d.terrain {
        let special: Vec<String> = r.special.iter().map(|x| pretty(&enum_name(&x))).collect();
        let _ = writeln!(
            o,
            "  {} '{}': {} | {:+} | {:+} | {:+} | {}",
            t.as_str(),
            crate::text::terrain_glyph(*t),
            r.speed_cost.map_or("impassable".into(), |c| c.to_string()),
            r.defense_boost,
            r.range_boost,
            r.sight_boost,
            special.join(", ")
        );
    }
    o
}

fn civs(d: &GameData) -> String {
    let mut o = String::new();
    for (id, c) in &d.civs {
        let _ = writeln!(
            o,
            "{}: hero {}, special unit {}. {}",
            pretty(id.as_str()),
            unit_name(c.hero_unit),
            unit_name(c.special_unit),
            d.library
                .civs
                .get(id)
                .map(|t| t.bonuses.as_str())
                .unwrap_or_default()
        );
    }
    o
}

fn unit_detail(s: &GameState, d: &GameData, p: PlayerId, k: UnitKind) -> String {
    let u = &d.units[&k];
    let abilities: Vec<String> = u
        .abilities
        .iter()
        .map(|a| match d.library.abilities.get(&a) {
            Some(t) => format!("{} ({})", t.name, t.text),
            None => pretty(&enum_name(&a)),
        })
        .collect();
    let at = trained_at(s, d, p, k);
    let price = at.first().map(|b| {
        effective_cost(
            s,
            d,
            p,
            &CostKind::Train {
                building: *b,
                unit: k,
            },
        )
    });
    format!(
        "{} ({}): {:?} {:?}, ages {}, ATK {} DEF {} range {} move {} sight {}, cost {} for you, trained at {}.{}{}\nAbilities: {}",
        k.as_str(),
        unit_name(k),
        u.category,
        u.unit_type,
        ages(&u.ages),
        u.attack_stat,
        u.defense_stat,
        u.attack_range,
        u.speed,
        u.sight,
        price.map_or("—".into(), cost),
        if at.is_empty() {
            "nowhere (hero or special)".into()
        } else {
            at.iter()
                .map(|b| building_name(*b))
                .collect::<Vec<_>>()
                .join(", ")
        },
        u.promoted_unit
            .map(|n| format!(" Becomes {} in the next age.", unit_name(n)))
            .unwrap_or_default(),
        if u.unconvertible {
            " Cannot be converted."
        } else {
            ""
        },
        if abilities.is_empty() {
            "none".into()
        } else {
            abilities.join("; ")
        }
    )
}

fn building_detail(s: &GameState, d: &GameData, p: PlayerId, k: BuildingKind) -> String {
    let b = &d.buildings[&k];
    let mut o = format!(
        "{} ({}): {} Age, cost {} for you, base income {}f/{}g, DEF {}, {}×{}, +{}% DEF to a unit on it.",
        enum_name(&k),
        building_name(k),
        age_name(b.min_age),
        cost(effective_cost(s, d, p, &CostKind::Build(k))),
        b.food_income,
        b.gold_income,
        b.defense_stat,
        b.footprint,
        b.footprint,
        b.defense_boost
    );
    for (age, roster) in &b.unit_roster {
        let names: Vec<&str> = roster
            .iter()
            .filter(|u| usable(s, d, p, **u))
            .map(|u| u.as_str())
            .collect();
        if !names.is_empty() {
            let _ = write!(
                o,
                "\nTrains in the {} Age: {}",
                age_name(*age),
                names.join(", ")
            );
        }
    }
    let techs: Vec<&str> = d
        .techs
        .values()
        .filter(|t| t.building == k && t.experiment.is_none())
        .map(|t| t.id.as_str())
        .collect();
    if !techs.is_empty() {
        let _ = write!(o, "\nResearch: {}", techs.join(", "));
    }
    let _ = ResourceCost::default();
    o
}
