//! The working map, its symmetry, and cheapest paths over it.

use crate::data::GameData;
use crate::data::TerrainType;
use crate::data::building::BuildingCategory;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// A tile index: `y * width + x`.
pub type Idx = usize;
pub const UNREACHED: u32 = u32::MAX;

/// Terrain by name while generating; the names are `terrain.ron`'s.
#[derive(Clone)]
pub struct Grid {
    pub w: usize,
    pub h: usize,
    pub t: Vec<&'static str>,
}

impl Grid {
    pub fn new(w: usize, h: usize, fill: &'static str) -> Self {
        Self {
            w,
            h,
            t: vec![fill; w * h],
        }
    }

    pub fn len(&self) -> usize {
        self.w * self.h
    }

    pub fn xy(&self, i: Idx) -> (usize, usize) {
        (i % self.w, i / self.w)
    }

    pub fn idx(&self, x: usize, y: usize) -> Idx {
        y * self.w + x
    }

    /// Up, right, down, left, on the map.
    pub fn cardinal(&self, i: Idx) -> impl Iterator<Item = Idx> + use<> {
        let (x, y, w, h) = (i % self.w, i / self.w, self.w, self.h);
        [
            (y > 0).then(|| i - w),
            (x + 1 < w).then(|| i + 1),
            (y + 1 < h).then(|| i + w),
            (x > 0).then(|| i - 1),
        ]
        .into_iter()
        .flatten()
    }

    pub fn manhattan(&self, a: Idx, b: Idx) -> u32 {
        let ((ax, ay), (bx, by)) = (self.xy(a), self.xy(b));
        (ax.abs_diff(bx) + ay.abs_diff(by)) as u32
    }

    pub fn on_edge(&self, i: Idx) -> bool {
        let (x, y) = self.xy(i);
        x == 0 || y == 0 || x + 1 == self.w || y + 1 == self.h
    }
}

/// What the generator needs to know about each terrain, read from `GameData`.
pub struct Rules<'a> {
    data: &'a GameData,
}

impl<'a> Rules<'a> {
    pub fn new(data: &'a GameData) -> Self {
        Self { data }
    }

    fn allows(&self, t: &str, c: BuildingCategory) -> bool {
        self.data
            .terrain
            .get(&TerrainType::new(t))
            .is_some_and(|r| r.buildings_allowed.contains(c))
    }

    /// Move points to enter, `None` for water.
    pub fn speed(&self, t: &str) -> Option<u32> {
        self.data
            .terrain
            .get(&TerrainType::new(t))
            .and_then(|r| r.speed_cost)
            .map(u32::from)
    }

    /// A Town Center (and every town building) may stand here.
    pub fn town_ok(&self, t: &str) -> bool {
        self.allows(t, BuildingCategory::Other)
    }

    pub fn mine_ok(&self, t: &str) -> bool {
        self.allows(t, BuildingCategory::Mine)
    }

    pub fn farm_ok(&self, t: &str) -> bool {
        self.allows(t, BuildingCategory::Farm)
    }
}

/// The map's symmetry: every edit is made to a tile's whole orbit, so a mirrored map stays
/// exactly mirrored and every player gets the same land.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SymKind {
    None,
    /// Turned half a turn about the centre: two players.
    Rot180,
    /// Mirrored left–right and top–bottom: four players, one per quarter.
    Quad,
    /// Turned a quarter turn about the centre (square maps): four players. Looks less made than
    /// mirroring, which shows its seams.
    Rot90,
}

#[derive(Clone, Copy)]
pub struct Symmetry {
    pub kind: SymKind,
    w: usize,
    h: usize,
}

impl Symmetry {
    pub fn new(kind: SymKind, w: usize, h: usize) -> Self {
        Self { kind, w, h }
    }

    /// Group size: how many players share the map by symmetry.
    pub fn order(&self) -> usize {
        match self.kind {
            SymKind::None => 1,
            SymKind::Rot180 => 2,
            SymKind::Quad | SymKind::Rot90 => 4,
        }
    }

    /// The `g`-th symmetry applied to tile `i`.
    pub fn apply(&self, g: usize, i: Idx) -> Idx {
        let (x, y) = (i % self.w, i / self.w);
        let (rx, ry) = (self.w - 1 - x, self.h - 1 - y);
        let (nx, ny) = match (self.kind, g) {
            (_, 0) => (x, y),
            (SymKind::Rot180, _) => (rx, ry),
            (SymKind::Quad, 1) => (rx, y),
            (SymKind::Quad, 2) => (x, ry),
            (SymKind::Quad, _) => (rx, ry),
            (SymKind::Rot90, 1) => (self.w - 1 - y, x),
            (SymKind::Rot90, 2) => (rx, ry),
            (SymKind::Rot90, _) => (y, self.h - 1 - x),
            (SymKind::None, _) => (x, y),
        };
        ny * self.w + nx
    }

    /// The tile and its distinct images.
    pub fn orbit(&self, i: Idx) -> Vec<Idx> {
        let mut out = Vec::with_capacity(4);
        for g in 0..self.order() {
            let j = self.apply(g, i);
            if !out.contains(&j) {
                out.push(j);
            }
        }
        out
    }

    pub fn canonical(&self, i: Idx) -> Idx {
        self.orbit(i).into_iter().min().unwrap_or(i)
    }
}

/// Cheapest paths from `sources` (tile, starting cost). `cost(i)` is the cost to enter tile `i`,
/// `None` where it cannot be entered. Returns the cost to each tile and the tile it was reached
/// from (`UNREACHED` / itself for sources).
pub fn cheapest(
    grid: &Grid,
    sources: &[(Idx, u32)],
    cost: &dyn Fn(Idx) -> Option<u32>,
) -> (Vec<u32>, Vec<Idx>) {
    let mut dist = vec![UNREACHED; grid.len()];
    let mut from: Vec<Idx> = (0..grid.len()).collect();
    let mut heap = BinaryHeap::new();
    for &(s, c) in sources {
        if c < dist[s] {
            dist[s] = c;
            heap.push(Reverse((c, s)));
        }
    }
    while let Some(Reverse((d, i))) = heap.pop() {
        if d > dist[i] {
            continue;
        }
        for n in grid.cardinal(i) {
            let Some(c) = cost(n) else { continue };
            let nd = d.saturating_add(c);
            if nd < dist[n] {
                dist[n] = nd;
                from[n] = i;
                heap.push(Reverse((nd, n)));
            }
        }
    }
    (dist, from)
}

/// The tiles from a source to `to`, source first, following `from`.
pub fn trace(from: &[Idx], to: Idx) -> Vec<Idx> {
    let mut path = vec![to];
    let mut i = to;
    while from[i] != i {
        i = from[i];
        path.push(i);
    }
    path.reverse();
    path
}

/// Integer square root.
pub fn isqrt(v: u128) -> u128 {
    if v < 2 {
        return v;
    }
    let mut x = v;
    let mut y = x.div_ceil(2);
    while y < x {
        x = y;
        y = (x + v / x) / 2;
    }
    x
}

/// The value at `permille` thousandths of the way through the sorted values.
pub fn percentile(mut values: Vec<i64>, permille: u32) -> i64 {
    if values.is_empty() {
        return 0;
    }
    values.sort_unstable();
    let k = (values.len() * permille.min(1000) as usize / 1000).min(values.len() - 1);
    values[k]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orbits_are_closed() {
        for (kind, w, h) in [
            (SymKind::None, 7, 5),
            (SymKind::Rot180, 7, 5),
            (SymKind::Quad, 7, 5),
            (SymKind::Rot90, 6, 6),
        ] {
            let s = Symmetry::new(kind, w, h);
            for i in 0..w * h {
                for j in s.orbit(i) {
                    let mut a = s.orbit(i);
                    let mut b = s.orbit(j);
                    a.sort();
                    b.sort();
                    assert_eq!(a, b);
                }
            }
        }
    }

    #[test]
    fn square_roots() {
        for v in [0u128, 1, 2, 3, 4, 15, 16, 17, 1 << 40, 123_456_789] {
            let r = isqrt(v);
            assert!(r * r <= v && (r + 1) * (r + 1) > v, "{v}");
        }
    }
}
