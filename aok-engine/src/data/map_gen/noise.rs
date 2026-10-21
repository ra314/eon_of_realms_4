//! Integer gradient noise. Fixed point throughout (1.0 = `ONE`), so a seed gives the same map on
//! every machine.

use super::grid::{Grid, Symmetry, isqrt};
use crate::prng::PrngState;

pub const ONE: i64 = 1 << 16;

/// One octave of 2D gradient (Perlin) noise.
struct Perlin {
    seed: u64,
}

impl Perlin {
    fn hash(&self, ix: i64, iy: i64) -> u64 {
        let mut z = self.seed
            ^ (ix as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ (iy as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn grad(&self, ix: i64, iy: i64, dx: i64, dy: i64) -> i64 {
        // Eight unit directions (46341 / 65536 = 1/√2).
        const D: i64 = 46341;
        let (gx, gy) = [
            (ONE, 0),
            (-ONE, 0),
            (0, ONE),
            (0, -ONE),
            (D, D),
            (-D, D),
            (D, -D),
            (-D, -D),
        ][(self.hash(ix, iy) & 7) as usize];
        (gx * dx + gy * dy) / ONE
    }

    /// At lattice coordinates `(fx, fy)` (fixed point); about −0.7..0.7.
    fn at(&self, fx: i64, fy: i64) -> i64 {
        let (ix, iy) = (fx.div_euclid(ONE), fy.div_euclid(ONE));
        let (dx, dy) = (fx - ix * ONE, fy - iy * ONE);
        let n00 = self.grad(ix, iy, dx, dy);
        let n10 = self.grad(ix + 1, iy, dx - ONE, dy);
        let n01 = self.grad(ix, iy + 1, dx, dy - ONE);
        let n11 = self.grad(ix + 1, iy + 1, dx - ONE, dy - ONE);
        let (u, v) = (fade(dx), fade(dy));
        lerp(lerp(n00, n10, u), lerp(n01, n11, u), v)
    }
}

/// 6t⁵ − 15t⁴ + 10t³.
fn fade(t: i64) -> i64 {
    let t2 = t * t / ONE;
    let t3 = t2 * t / ONE;
    t3 * ((t * (t * 6 - 15 * ONE)) / ONE + 10 * ONE) / ONE
}

fn lerp(a: i64, b: i64, t: i64) -> i64 {
    a + (b - a) * t / ONE
}

/// Fractal noise: octaves of halving size and weight.
pub struct Fbm {
    octaves: Vec<Perlin>,
    /// Tiles per lattice cell of the first octave.
    cell: i64,
}

impl Fbm {
    pub fn new(rng: &mut PrngState, octaves: usize, cell: i64) -> Self {
        Self {
            octaves: (0..octaves)
                .map(|_| Perlin {
                    seed: rng.next_u64(),
                })
                .collect(),
            cell: cell.max(1),
        }
    }

    /// At tile coordinates `(x, y)` in fixed point.
    pub fn at(&self, x: i64, y: i64) -> i64 {
        let mut sum = 0;
        for (o, p) in self.octaves.iter().enumerate() {
            let scale = 1 << o;
            sum += p.at(x * scale / self.cell, y * scale / self.cell) / scale;
        }
        sum
    }
}

/// A noise field over the map, the same at every image of a tile under `sym` (the noise is
/// summed over the symmetry group), optionally domain-warped by `warp` (two fields and a
/// strength in tiles), then normalised to mean 0 and standard deviation `ONE / 2`.
pub fn field(
    grid: &Grid,
    sym: &Symmetry,
    noise: &Fbm,
    warp: Option<(&Fbm, &Fbm, i64)>,
) -> Vec<i64> {
    let raw: Vec<i64> = (0..grid.len())
        .map(|i| {
            (0..sym.order())
                .map(|g| {
                    let (x, y) = grid.xy(sym.apply(g, i));
                    let (mut fx, mut fy) = (x as i64 * ONE, y as i64 * ONE);
                    if let Some((wx, wy, amount)) = warp {
                        let (ox, oy) = (wx.at(fx, fy), wy.at(fx, fy));
                        fx += ox * amount;
                        fy += oy * amount;
                    }
                    noise.at(fx, fy)
                })
                .sum()
        })
        .collect();
    normalise(raw)
}

/// Mean 0, standard deviation `ONE / 2`.
pub fn normalise(mut v: Vec<i64>) -> Vec<i64> {
    let n = v.len().max(1) as i128;
    let mean = v.iter().map(|x| i128::from(*x)).sum::<i128>() / n;
    let var = v
        .iter()
        .map(|x| {
            let d = i128::from(*x) - mean;
            d * d
        })
        .sum::<i128>()
        / n;
    let sd = (isqrt(var as u128) as i128).max(1);
    for x in &mut v {
        *x = ((i128::from(*x) - mean) * i128::from(ONE / 2) / sd) as i64;
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::map_gen::grid::SymKind;

    #[test]
    fn fade_ends() {
        assert_eq!(fade(0), 0);
        assert_eq!(fade(ONE), ONE);
        assert_eq!(fade(ONE / 2), ONE / 2);
    }

    #[test]
    fn fields_are_symmetric_and_normalised() {
        let grid = Grid::new(30, 20, "PLAINS");
        let mut rng = PrngState::from_seed(5);
        let noise = Fbm::new(&mut rng, 3, 8);
        for kind in [SymKind::Rot180, SymKind::Quad] {
            let sym = Symmetry::new(kind, 30, 20);
            let f = field(&grid, &sym, &noise, None);
            for i in 0..grid.len() {
                for j in sym.orbit(i) {
                    assert_eq!(f[i], f[j]);
                }
            }
            let mean: i64 = f.iter().sum::<i64>() / f.len() as i64;
            assert!(mean.abs() < ONE / 50);
        }
    }
}
