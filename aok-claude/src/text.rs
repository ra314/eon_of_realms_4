//! Names, numbers and the ASCII map: how the match is written for a language model. One glyph
//! per tile, coordinates on both axes, and a legend, so a tile can be named exactly.

use aok_engine::data::building::BuildingKind;
use aok_engine::data::map::TilePos;
use aok_engine::data::unit::{UnitCategory, UnitRecord};
use aok_engine::data::{GameData, ResourceCost, TechId, TerrainType, UnitKind};
use aok_engine::state::{GameState, PlayerId, VisibilityState};
use serde::Serialize;
use std::fmt::Write;

/// `"MEN_AT_ARMS"` → `"Men at Arms"`; `"GoodOmen"` → `"Good Omen"`.
pub fn pretty(id: &str) -> String {
    let mut words = Vec::new();
    for part in id.split('_').filter(|p| !p.is_empty()) {
        if part.chars().all(|c| c.is_uppercase() || c.is_ascii_digit()) {
            words.push(part.to_lowercase());
        } else {
            let mut w = String::new();
            for c in part.chars() {
                if c.is_uppercase() && !w.is_empty() {
                    words.push(std::mem::take(&mut w).to_lowercase());
                }
                w.push(c);
            }
            words.push(w.to_lowercase());
        }
    }
    words
        .iter()
        .enumerate()
        .map(|(i, w)| {
            if i > 0 && matches!(w.as_str(), "of" | "at" | "the" | "for" | "and") {
                w.clone()
            } else {
                let mut c = w.chars();
                c.next()
                    .map(|f| f.to_uppercase().chain(c).collect())
                    .unwrap_or_default()
            }
        })
        .collect::<Vec<String>>()
        .join(" ")
}

/// A serde unit variant's name, e.g. `BuildingKind::TownCenter` → `"TOWN_CENTER"`.
pub fn enum_name<T: Serialize>(v: &T) -> String {
    match serde_json::to_value(v) {
        Ok(serde_json::Value::String(s)) => s,
        _ => String::new(),
    }
}

pub fn unit_name(kind: UnitKind) -> String {
    pretty(kind.as_str())
}

pub fn building_name(kind: BuildingKind) -> String {
    pretty(&enum_name(&kind))
}

pub fn tech_name(tech: TechId) -> String {
    pretty(tech.as_str())
}

pub fn pos(p: TilePos) -> String {
    format!("({},{})", p.x, p.y)
}

pub fn cost(c: ResourceCost) -> String {
    match (c.food, c.gold) {
        (0, 0) => "free".into(),
        (f, 0) => format!("{f}f"),
        (0, g) => format!("{g}g"),
        (f, g) => format!("{f}f/{g}g"),
    }
}

/// An engine error for reading: `TilePos { x: 3, y: 4 }` becomes `(3,4)`.
pub fn tidy(e: &str) -> String {
    let mut out = String::new();
    let mut rest = e;
    while let Some(i) = rest.find("TilePos { x: ") {
        out.push_str(&rest[..i]);
        let tail = &rest[i + "TilePos { x: ".len()..];
        let parsed = tail.split_once(", y: ").and_then(|(x, r)| {
            let (y, r) = r.split_once(" }")?;
            Some((x, y, r))
        });
        match parsed {
            Some((x, y, r)) => {
                let _ = write!(out, "({x},{y})");
                rest = r;
            }
            None => {
                out.push_str("TilePos");
                rest = &rest[i + "TilePos".len()..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// Turns what a model wrote ("Men-at-arms", "knight", "TOWN_CENTER") into a data name
/// candidate list: the upper snake case, then with and without a plural S.
fn name_candidates(text: &str) -> Vec<String> {
    let mut s = String::new();
    for c in text.trim().chars() {
        if c.is_ascii_alphanumeric() {
            s.push(c.to_ascii_uppercase());
        } else if !s.ends_with('_') && !s.is_empty() {
            s.push('_');
        }
    }
    let s = s.trim_end_matches('_').to_owned();
    let mut out = vec![s.clone(), format!("{s}S")];
    if let Some(t) = s.strip_suffix('S') {
        out.push(t.to_owned());
    }
    out
}

pub fn parse_unit_kind(text: &str) -> Option<UnitKind> {
    name_candidates(text)
        .iter()
        .find_map(|c| UnitKind::from_name(c))
}

pub fn parse_building_kind(text: &str) -> Option<BuildingKind> {
    name_candidates(text)
        .iter()
        .find_map(|c| serde_json::from_value(serde_json::Value::String(c.clone())).ok())
}

pub fn parse_tech(text: &str) -> Option<TechId> {
    name_candidates(text)
        .iter()
        .find_map(|c| TechId::from_name(c))
}

pub fn terrain_glyph(t: TerrainType) -> char {
    match t.as_str() {
        "PLAINS" => '.',
        "DESERT" => ',',
        "HILLS" | "DESERT_HILLS" => ';',
        "MOUNTAIN" | "DESERT_MOUNTAIN" => '^',
        "FOREST" => '&',
        "SWAMP" => '%',
        "OCEAN" | "RIVER" => '~',
        "FORD" => '+',
        "BRIDGE" => '#',
        "CHASM" => '_',
        s if s.ends_with("_ROAD") => '=',
        _ => '.',
    }
}

/// Upper case; enemies are drawn in lower case.
pub fn unit_glyph(rec: &UnitRecord) -> char {
    if rec.is_hero {
        return 'H';
    }
    match rec.category {
        UnitCategory::Villager => 'V',
        UnitCategory::Infantry => 'I',
        UnitCategory::Ranged => 'A',
        UnitCategory::Cavalry => 'C',
        UnitCategory::Siege => 'S',
        UnitCategory::Monk => 'M',
        UnitCategory::Naval => 'N',
    }
}

/// Upper case; enemies are drawn in lower case.
pub fn building_glyph(kind: BuildingKind) -> char {
    match kind {
        BuildingKind::TownCenter => 'T',
        BuildingKind::Castle => 'K',
        BuildingKind::Tower => 'W',
        BuildingKind::Wonder => 'O',
        BuildingKind::Mill => 'L',
        BuildingKind::Farm => 'F',
        BuildingKind::Mine => 'G',
        _ => 'B',
    }
}

pub const MAP_LEGEND: &str = "\
Legend: x grows to the right, y grows downward; (x,y) names a tile.
Terrain: ? unexplored  . plains  , desert  ; hills  ^ mountain  & forest  % swamp  ~ water (impassable)
  + ford  = road  # bridge  _ chasm.  Features: \" wheat  $ gold deposit  ! relic  * ruin  @ goat/coin
Units (yours and allies' UPPER CASE, enemies' lower case): V villager  I infantry  A ranged  C cavalry
  S siege  M monk  H hero.  Buildings: T town center  K castle  W tower  L mill  F farm  G mine
  O wonder  B other.  Enemies show only where in sight now; remembered enemy buildings where last seen.";

/// An inclusive tile rectangle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x0: u16,
    pub y0: u16,
    pub x1: u16,
    pub y1: u16,
}

impl Rect {
    pub fn width(&self) -> u16 {
        self.x1 - self.x0 + 1
    }

    pub fn height(&self) -> u16 {
        self.y1 - self.y0 + 1
    }

    /// Clamped to the map; `None` if it lies wholly off it.
    pub fn clamp(self, state: &GameState) -> Option<Rect> {
        let (w, h) = (state.map.width, state.map.height);
        if self.x0 >= w || self.y0 >= h || self.x0 > self.x1 || self.y0 > self.y1 {
            return None;
        }
        Some(Rect {
            x0: self.x0,
            y0: self.y0,
            x1: self.x1.min(w - 1),
            y1: self.y1.min(h - 1),
        })
    }
}

/// The smallest rectangle holding every tile `player`'s team has explored, one tile wider on
/// each side.
pub fn explored(state: &GameState, player: PlayerId) -> Option<Rect> {
    let vis = &state.visibility[&state.team_of(player)];
    let mut r: Option<Rect> = None;
    for y in 0..state.map.height {
        for x in 0..state.map.width {
            let p = TilePos::new(x, y);
            if vis.get(&state.map, p) == VisibilityState::Blackmap {
                continue;
            }
            r = Some(match r {
                None => Rect {
                    x0: x,
                    y0: y,
                    x1: x,
                    y1: y,
                },
                Some(r) => Rect {
                    x0: r.x0.min(x),
                    y0: r.y0.min(y),
                    x1: r.x1.max(x),
                    y1: r.y1.max(y),
                },
            });
        }
    }
    r.map(|r| Rect {
        x0: r.x0.saturating_sub(1),
        y0: r.y0.saturating_sub(1),
        x1: (r.x1 + 1).min(state.map.width - 1),
        y1: (r.y1 + 1).min(state.map.height - 1),
    })
}

/// The glyph of one tile as `player` knows it in `belief` (ARCHITECTURE.md §14.3): hidden
/// enemies are already gone from a belief state.
pub fn tile_glyph(belief: &GameState, data: &GameData, player: PlayerId, p: TilePos) -> char {
    let vis = belief.visibility[&belief.team_of(player)].get(&belief.map, p);
    if vis == VisibilityState::Blackmap {
        return '?';
    }
    let case = |c: char, owner: PlayerId| {
        if belief.are_friendly(owner, player) {
            c
        } else {
            c.to_ascii_lowercase()
        }
    };
    if let Some(u) = belief.unit_at(p) {
        return case(unit_glyph(&data.units[&u.kind]), u.owner);
    }
    if let Some(b) = belief.building_at(p) {
        return case(building_glyph(b.kind), b.owner);
    }
    let visible = vis == VisibilityState::Visible;
    let m = &belief.map;
    if visible && m.relics.contains(&p) {
        return '!';
    }
    let team = belief.team_of(player);
    if belief.known_ruin_at(team, p) {
        return '*';
    }
    if belief.known_pickup_at(team, p).is_some() {
        return '@';
    }
    match m.resource_tiles.get(&p) {
        Some(aok_engine::data::map::ResourceTileKind::Wheat) => '"',
        Some(aok_engine::data::map::ResourceTileKind::GoldDeposit) => '$',
        None => terrain_glyph(*m.terrain(p)),
    }
}

/// The map inside `r` with coordinate rulers: column digits on top (hundreds, tens, units as
/// needed), the row number on the left.
pub fn render_map(belief: &GameState, data: &GameData, player: PlayerId, r: Rect) -> String {
    let mut out = String::new();
    let label = r.y1.to_string().len().max(2);
    let rows: &[u16] = if r.x1 >= 100 {
        &[100, 10, 1]
    } else if r.x1 >= 10 {
        &[10, 1]
    } else {
        &[1]
    };
    for &unit in rows {
        let _ = write!(out, "{:label$} ", "");
        for x in r.x0..=r.x1 {
            // Tens and hundreds only where they change, so the ruler stays readable.
            let digit = (x / unit) % 10;
            let show = unit == 1 || x % 10 == 0 || x == r.x0;
            out.push(if show && (x >= unit || unit == 1) {
                char::from(b'0' + digit as u8)
            } else {
                ' '
            });
        }
        out.push('\n');
    }
    for y in r.y0..=r.y1 {
        let _ = write!(out, "{y:>label$} ");
        for x in r.x0..=r.x1 {
            out.push(tile_glyph(belief, data, player, TilePos::new(x, y)));
        }
        out.push('\n');
    }
    out
}

/// Consecutive x runs per row: "y=3: 5-9, 12 | y=4: 4-10".
pub fn tile_runs(tiles: &[TilePos]) -> String {
    let mut sorted: Vec<TilePos> = tiles.to_vec();
    sorted.sort_by_key(|p| (p.y, p.x));
    let mut rows: Vec<String> = Vec::new();
    let mut i = 0;
    while i < sorted.len() {
        let y = sorted[i].y;
        let mut runs: Vec<String> = Vec::new();
        while i < sorted.len() && sorted[i].y == y {
            let start = sorted[i].x;
            let mut end = start;
            while i + 1 < sorted.len() && sorted[i + 1].y == y && sorted[i + 1].x == end + 1 {
                i += 1;
                end += 1;
            }
            runs.push(if start == end {
                start.to_string()
            } else {
                format!("{start}-{end}")
            });
            i += 1;
        }
        rows.push(format!("y={y}: x {}", runs.join(", ")));
    }
    rows.join(" | ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_parse_loosely() {
        assert_eq!(parse_unit_kind("Men-at-Arms"), Some(UnitKind::MenAtArms));
        assert_eq!(parse_unit_kind("knight"), Some(UnitKind::Knights));
        assert_eq!(parse_unit_kind("VILLAGERS"), Some(UnitKind::Villager));
        assert_eq!(
            parse_building_kind("town center"),
            Some(BuildingKind::TownCenter)
        );
        assert_eq!(parse_building_kind("Mills"), Some(BuildingKind::Mill));
        assert_eq!(parse_tech("wheelbarrow"), Some(TechId::Wheelbarrow));
        assert_eq!(parse_unit_kind("dragon"), None);
    }

    #[test]
    fn errors_name_tiles_briefly() {
        assert_eq!(
            tidy("an enemy holds TilePos { x: 3, y: 14 }"),
            "an enemy holds (3,14)"
        );
    }

    #[test]
    fn runs_group_rows() {
        let t = [(5, 3), (6, 3), (7, 3), (9, 3), (4, 4)].map(|(x, y)| TilePos::new(x, y));
        assert_eq!(tile_runs(&t), "y=3: x 5-7, 9 | y=4: x 4");
    }
}
