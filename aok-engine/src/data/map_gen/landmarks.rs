//! Landmarks: one deliberate feature per style, carved after the climate step and before fords
//! and town sites, so the rest of the map is planned around it.
//!
//! - Highlands: a **mountain pass**. A ridge across the map with one or two passes paved with
//!   mountain road. Mountains cost 4 to enter and stop siege units outright; the passes cost 1.
//! - River Valleys: a **river delta**. The largest river splits into channels before the sea,
//!   leaving marshy islands; fords are placed on the channels like any river.
//! - Continental: a **ford chain**. A line of small islands heading straight out to sea, joined to
//!   the shore and to each other by fords; the last island holds a Relic and a gold deposit.
//! - Lakelands: a **lake causeway**. Islands and fords across a lake, joining two shores.
//! - Desert: a **central valley**. A fertile basin with an oasis in the middle of the map, walled on
//!   two sides by ridges and open on the other two.

use super::grid::{Idx, UNREACHED, cheapest, trace};
use super::{FORD, Generator, MapStyle, RIVER, Res, WATER, is_desertish, is_wet};
use crate::data::TerrainType;

impl Generator<'_, '_> {
    /// Carves the style's landmark; its name, or `None` if the map has no room for it.
    pub(super) fn landmark(&mut self) -> Option<&'static str> {
        match self.p.style {
            MapStyle::Highlands => self.mountain_pass().then_some("Mountain Pass"),
            MapStyle::RiverValleys => self.delta().then_some("River Delta"),
            MapStyle::Continental => self.ford_chain(false).then_some("Ford Chain"),
            MapStyle::Lakelands => self.ford_chain(true).then_some("Lake Causeway"),
            MapStyle::Desert => self.central_valley().then_some("Central Valley"),
        }
    }

    /// The tile at `along` on the axis and `across` on the other, if on the map.
    fn on_axis(&self, horizontal: bool, along: i64, across: i64) -> Option<Idx> {
        let (x, y) = if horizontal {
            (along, across)
        } else {
            (across, along)
        };
        (x >= 0 && y >= 0 && (x as usize) < self.grid.w && (y as usize) < self.grid.h)
            .then(|| self.grid.idx(x as usize, y as usize))
    }

    /// A random offset in `-spread..=spread`.
    fn wobble(&mut self, spread: usize) -> i64 {
        self.pick(2 * spread + 1) as i64 - spread as i64
    }

    // --- Mountain pass -------------------------------------------------------------------------

    fn mountain_pass(&mut self) -> bool {
        let horizontal = self.pick(2) == 0;
        let (len, span) = if horizontal {
            (self.grid.w, self.grid.h)
        } else {
            (self.grid.h, self.grid.w)
        };
        // The ridge wanders through the middle third; passes split it into even stretches.
        let (lo, hi) = (span as i64 / 3, span as i64 * 2 / 3);
        let mut centre = (span as i64 / 2 + self.wobble(span / 12)).clamp(lo, hi);
        let gaps = if len >= 40 { 2 } else { 1 };
        let passes: Vec<i64> = (1..=gaps)
            .map(|k| (len * k / (gaps + 1)) as i64 + self.wobble(len / 12))
            .collect();
        for t in 0..len as i64 {
            centre = (centre + self.wobble(1)).clamp(lo, hi);
            let in_pass = passes.iter().any(|p| t == *p || t == *p + 1);
            for d in -2..=2i64 {
                let Some(i) = self.on_axis(horizontal, t, centre + d) else {
                    continue;
                };
                let here = self.grid.t[i];
                if is_wet(here) {
                    continue;
                }
                let desert = is_desertish(here);
                let core = d.abs() <= 1;
                let t_new = match (in_pass, core, desert) {
                    // The pass: a road through the core, open hills beside it.
                    (true, true, _) if passes.contains(&t) => TerrainType::MountainRoad,
                    (true, _, true) => TerrainType::DesertHills,
                    (true, _, false) => TerrainType::Hills,
                    (false, true, true) => TerrainType::DesertMountain,
                    (false, true, false) => TerrainType::Mountain,
                    (false, false, true) => TerrainType::DesertHills,
                    (false, false, false) => TerrainType::Hills,
                };
                self.set(i, t_new);
            }
            // The road continues one step out of the pass on each side.
            if passes.contains(&t) {
                for d in [-2i64, 2] {
                    if let Some(i) = self.on_axis(horizontal, t, centre + d)
                        && !is_wet(self.grid.t[i])
                    {
                        let road = if is_desertish(self.grid.t[i]) {
                            TerrainType::DesertRoad
                        } else {
                            TerrainType::HillsRoad
                        };
                        self.set(i, road);
                    }
                }
            }
        }
        true
    }

    // --- River delta ---------------------------------------------------------------------------

    fn delta(&mut self) -> bool {
        let n = self.grid.len();
        // The largest river reaching the sea, by tile count.
        let mut component = vec![usize::MAX; n];
        let mut sizes = Vec::new();
        for start in 0..n {
            if self.grid.t[start] != RIVER || component[start] != usize::MAX {
                continue;
            }
            let id = sizes.len();
            let mut stack = vec![start];
            component[start] = id;
            let mut size = 0;
            while let Some(i) = stack.pop() {
                size += 1;
                for j in self.grid.cardinal(i).collect::<Vec<_>>() {
                    if self.grid.t[j] == RIVER && component[j] == usize::MAX {
                        component[j] = id;
                        stack.push(j);
                    }
                }
            }
            sizes.push(size);
        }
        let mouth = (0..n)
            .filter(|i| {
                self.grid.t[*i] == RIVER && self.grid.cardinal(*i).any(|j| self.grid.t[j] == WATER)
            })
            .max_by_key(|i| (sizes[component[*i]], std::cmp::Reverse(*i)));
        let Some(mouth) = mouth else { return false };
        // The fork: up to 8 river tiles upstream of the mouth.
        let id = component[mouth];
        let (along, _) = cheapest(&self.grid, &[(mouth, 0)], &|i| {
            (component[i] == id).then_some(1)
        });
        let Some(fork) = (0..n)
            .filter(|i| along[*i] != UNREACHED && along[*i] <= 8)
            .max_by_key(|i| (along[*i], std::cmp::Reverse(*i)))
        else {
            return false;
        };
        // Two more channels from the fork to the coast on either side of the mouth, along low
        // ground.
        let coast: Vec<Idx> = (0..n)
            .filter(|i| {
                self.grid.t[*i] == WATER
                    && self.grid.cardinal(*i).any(|j| !is_wet(self.grid.t[j]))
                    && (4..=11).contains(&self.grid.manhattan(*i, mouth))
            })
            .collect();
        if coast.is_empty() {
            return false;
        }
        let first = coast[self.pick(coast.len())];
        let second = coast
            .iter()
            .copied()
            .max_by_key(|c| (self.grid.manhattan(*c, first), std::cmp::Reverse(*c)))
            .unwrap_or(first);
        let elev = self.elev.clone();
        let low = |i: Idx, g: &super::grid::Grid| -> Option<u32> {
            match g.t[i] {
                WATER => Some(1),
                RIVER => Some(30),
                // Higher ground costs more, so channels follow the lowland.
                _ => Some(4 + (elev[i].max(0) / 4096) as u32),
            }
        };
        let mut carved = 0;
        for target in [first, second] {
            let (dist, from) = cheapest(&self.grid, &[(fork, 0)], &|i| low(i, &self.grid));
            if dist[target] == UNREACHED {
                continue;
            }
            for i in trace(&from, target) {
                if !is_wet(self.grid.t[i]) {
                    self.set(i, RIVER);
                    carved += 1;
                }
            }
        }
        // Marsh between the channels.
        for i in 0..n {
            if !is_wet(self.grid.t[i])
                && self.grid.manhattan(i, mouth) <= 6
                && self
                    .grid
                    .cardinal(i)
                    .filter(|j| is_wet(self.grid.t[*j]))
                    .count()
                    >= 2
                && self.jitter(i).is_multiple_of(3)
            {
                self.set(i, TerrainType::Swamp);
            }
        }
        carved > 0
    }

    // --- Ford chain and lake causeway ----------------------------------------------------------

    /// A straight line of islands and fords out from a shore: into the sea (`lake` false: water
    /// running on to the map edge or far out) or across a lake to the other shore.
    fn ford_chain(&mut self, lake: bool) -> bool {
        let n = self.grid.len();
        let dirs: [(i64, i64); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];
        let mut options: Vec<(Idx, (i64, i64), usize)> = Vec::new();
        for shore in 0..n {
            if is_wet(self.grid.t[shore]) || self.rules.speed(self.grid.t[shore]).is_none() {
                continue;
            }
            let (sx, sy) = self.grid.xy(shore);
            // Out to sea: straight toward the nearest map edge, so the chain leaves the coast.
            let (w, h) = (self.grid.w, self.grid.h);
            let outward = [
                (sy, dirs[0]),
                (w - 1 - sx, dirs[1]),
                (h - 1 - sy, dirs[2]),
                (sx, dirs[3]),
            ]
            .into_iter()
            .min_by_key(|(dist, _)| *dist)
            .map(|(_, d)| d);
            for d in dirs {
                if !lake && Some(d) != outward {
                    continue;
                }
                // Water tiles straight out from the shore, and what ends the run.
                let mut run = 0;
                let mut ends_on_land = false;
                loop {
                    let (x, y) = (sx as i64 + d.0 * (run + 1), sy as i64 + d.1 * (run + 1));
                    if x < 0 || y < 0 || x >= self.grid.w as i64 || y >= self.grid.h as i64 {
                        break;
                    }
                    let t = self.grid.t[self.grid.idx(x as usize, y as usize)];
                    if t != WATER {
                        ends_on_land = !is_wet(t);
                        break;
                    }
                    // Open water on both sides (not the map's edge), so the islands stand apart from
                    // the shore; the first tile out may touch the coast.
                    let width = 1;
                    let open = run == 0
                        || (1..=width).all(|o| {
                            [(d.1 * o, d.0 * o), (-d.1 * o, -d.0 * o)]
                                .iter()
                                .all(|(ox, oy)| {
                                    let (ax, ay) = (x + ox, y + oy);
                                    ax >= 0
                                        && ay >= 0
                                        && ax < self.grid.w as i64
                                        && ay < self.grid.h as i64
                                        && self.grid.t[self.grid.idx(ax as usize, ay as usize)]
                                            == WATER
                                })
                        });
                    if !open {
                        // Across a lake every tile must be open; out to sea the chain just ends.
                        ends_on_land = lake;
                        if lake {
                            run = 0;
                        }
                        break;
                    }
                    run += 1;
                }
                let run = run as usize;
                let fits = if lake {
                    ends_on_land && (5..=16).contains(&run)
                } else {
                    !ends_on_land && run >= 6
                };
                if fits {
                    options.push((shore, d, run));
                }
            }
        }
        if options.is_empty() {
            return false;
        }
        // Prefer chains nearer the middle of the map, where they matter to more players.
        let (cx, cy) = (self.grid.w / 2, self.grid.h / 2);
        let centre = self.grid.idx(cx, cy);
        options.sort_by_key(|(s, _, r)| (self.grid.manhattan(*s, centre), *r, *s));
        options.truncate(8);
        let (shore, d, run) = options[self.pick(options.len())];
        let (sx, sy) = self.grid.xy(shore);
        let land = if is_desertish(self.grid.t[shore]) {
            TerrainType::Desert
        } else {
            TerrainType::Plains
        };
        // Out to sea, the chain stops short of the edge; across a lake it reaches the far shore.
        let length = if lake { run } else { run.min(13) - 1 };
        let mut last_island = None;
        for k in 1..=length as i64 {
            let (x, y) = (
                (sx as i64 + d.0 * k) as usize,
                (sy as i64 + d.1 * k) as usize,
            );
            let i = self.grid.idx(x, y);
            // An island every third tile (three tiles across the line), fords between.
            if k % 3 == 0 && (!lake || (k as usize) < run) {
                self.set(i, land);
                for side in [(d.1, d.0), (-d.1, -d.0)] {
                    let (ax, ay) = (x as i64 + side.0, y as i64 + side.1);
                    if ax >= 0
                        && ay >= 0
                        && (ax as usize) < self.grid.w
                        && (ay as usize) < self.grid.h
                    {
                        let a = self.grid.idx(ax as usize, ay as usize);
                        if self.grid.t[a] == WATER {
                            self.set(a, land);
                        }
                    }
                }
                last_island = Some(i);
            } else {
                self.set(i, FORD);
            }
        }
        // The prize on the farthest island out to sea: a Relic and, beside it, gold.
        if !lake && let Some(i) = last_island {
            self.put(i, Res::Relic);
            self.reserve(i);
            if let Some(g) = self.grid.cardinal(i).find(|j| self.grid.t[*j] == land) {
                self.set(g, TerrainType::Hills);
                self.put(g, Res::Gold);
                self.reserve(g);
            }
        }
        true
    }

    // --- Central valley ------------------------------------------------------------------------

    fn central_valley(&mut self) -> bool {
        let (w, h) = (self.grid.w as i64, self.grid.h as i64);
        let r = (w.min(h) / 6).max(4);
        let (cx, cy) = (w / 2 + self.wobble(2), h / 2 + self.wobble(2));
        // Ridges on two opposite sides; the other two are the ways in.
        let walls_north_south = self.pick(2) == 0;
        for y in 0..h {
            for x in 0..w {
                let (dx, dy) = (x - cx, y - cy);
                let d2 = dx * dx + dy * dy;
                let i = self.grid.idx(x as usize, y as usize);
                if is_wet(self.grid.t[i]) {
                    continue;
                }
                if d2 <= 2 {
                    // The oasis.
                    self.set(i, WATER);
                } else if d2 <= r * r {
                    let t = if self.jitter(i).is_multiple_of(5) {
                        TerrainType::Forest
                    } else {
                        TerrainType::Plains
                    };
                    self.set(i, t);
                } else if d2 <= (r + 2) * (r + 2) {
                    let wall = if walls_north_south {
                        dy.abs() * 2 > dx.abs()
                    } else {
                        dx.abs() * 2 > dy.abs()
                    };
                    if wall {
                        self.set(i, TerrainType::DesertMountain);
                    }
                }
            }
        }
        true
    }
}
