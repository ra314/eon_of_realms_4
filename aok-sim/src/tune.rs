//! Self-play weight tuning (ARCHITECTURE.md §14.10): a separable CMA-ES over one personality's
//! weights, each candidate scored by AI-vs-AI matches against the baseline weights.
//!
//! The optimiser works in a normalised space: parameter `i` is `base_i + x_i × scale_i`, then
//! clamped to its bounds (and rounded for integer fields), so every coordinate moves on a
//! similar scale whatever its units. The mean of the search distribution is the current best
//! estimate; it is what `personalities.ron` in the output directory holds.

use crate::{MapChoice, MatchOptions, MatchSpec, Seat, load_map, parse_map, play_match_with};
use aok_engine::ai::{AiData, AiWeights, StrategyWeights};
use aok_engine::data::{Age, CivId, GameData};
use aok_engine::state::game_state::VictoryCondition;
use aok_engine::state::{AiPersonality, Difficulty};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Civilizations in the order seeds walk through them, so a candidate meets every pairing.
const CIVS: [CivId; 5] = [
    CivId::Britons,
    CivId::Franks,
    CivId::Japanese,
    CivId::Mongols,
    CivId::Saracens,
];

/// Seeds of the validation matches start here, apart from the training seeds.
const VALIDATION_SEED: u64 = 1_000_000_000;

/// The bound of a weight free on one side (finite, so the run state is valid JSON).
const UNBOUNDED: f64 = 1e9;

// --- Parameters ---------------------------------------------------------------------------

/// Which parts of `AiWeights` are tuned.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Groups {
    /// The evaluation's feature weights.
    pub eval: bool,
    /// The strategy layer's numbers (villagers, attack ratio, priorities, ...).
    pub strategy: bool,
    /// `ability_worth`.
    pub abilities: bool,
}

impl Groups {
    pub const ALL: Groups = Groups {
        eval: true,
        strategy: true,
        abilities: true,
    };

    /// Parses `eval,strategy,abilities` (any subset).
    pub fn parse(s: &str) -> Result<Self, String> {
        let mut g = Groups {
            eval: false,
            strategy: false,
            abilities: false,
        };
        for part in s.split(',') {
            match part.trim() {
                "eval" => g.eval = true,
                "strategy" => g.strategy = true,
                "abilities" => g.abilities = true,
                other => return Err(format!("unknown parameter group {other}")),
            }
        }
        Ok(g)
    }
}

/// One tuned number: where it starts, how far one step of the optimiser moves it, its bounds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Param {
    pub name: String,
    pub base: f64,
    pub scale: f64,
    pub min: f64,
    pub max: f64,
    pub integer: bool,
}

impl Param {
    /// The parameter's value at normalised coordinate `x`.
    pub fn value(&self, x: f64) -> f64 {
        let v = (self.base + x * self.scale).clamp(self.min, self.max);
        if self.integer { v.round() } else { v }
    }
}

enum Slot<'a> {
    F(&'a mut f32),
    U8(&'a mut u8),
}

struct Field<'a> {
    name: String,
    slot: Slot<'a>,
    scale: f64,
    min: f64,
    max: f64,
}

/// Every tuned field of `w`, in a fixed order: the one place that says what is tuned and how.
fn fields(w: &mut AiWeights, groups: Groups) -> Vec<Field<'_>> {
    let AiWeights { eval, strategy } = w;
    let StrategyWeights {
        villagers_per_town,
        max_villagers,
        towns_wanted,
        army_share_pct,
        attack_ratio,
        min_attack_units,
        towers_per_town,
        age_up_reserve_pct,
        max_monks,
        castle_priority,
        wonder_priority,
        ability_worth,
        progress,
        kill_bonus,
        expansion: _,
    } = strategy;
    let mut out = Vec::new();
    if groups.eval {
        for (f, v) in eval.iter_mut() {
            // A feature keeps its sign: own army is good, enemy army bad, whatever the tuning.
            let base = f64::from(*v);
            let (min, max) = if base > 0.0 {
                (0.0, UNBOUNDED)
            } else if base < 0.0 {
                (-UNBOUNDED, 0.0)
            } else {
                (-UNBOUNDED, UNBOUNDED)
            };
            out.push(Field {
                name: format!("eval.{f:?}"),
                scale: (base.abs() * 0.5).max(0.5),
                slot: Slot::F(v),
                min,
                max,
            });
        }
    }
    if groups.strategy {
        let progress_scale = (f64::from(*progress) * 0.5).max(0.05);
        let kill_scale = (f64::from(*kill_bonus) * 0.5).max(0.05);
        let fields: [(&str, Slot<'_>, f64, f64, f64); 13] = [
            (
                "villagers_per_town",
                Slot::U8(villagers_per_town),
                1.0,
                1.0,
                6.0,
            ),
            ("max_villagers", Slot::U8(max_villagers), 2.0, 1.0, 30.0),
            ("towns_wanted", Slot::U8(towns_wanted), 1.0, 1.0, 8.0),
            ("army_share_pct", Slot::U8(army_share_pct), 15.0, 0.0, 100.0),
            ("attack_ratio", Slot::F(attack_ratio), 0.3, 0.1, 5.0),
            (
                "min_attack_units",
                Slot::U8(min_attack_units),
                2.0,
                1.0,
                30.0,
            ),
            ("towers_per_town", Slot::U8(towers_per_town), 1.0, 0.0, 6.0),
            (
                "age_up_reserve_pct",
                Slot::U8(age_up_reserve_pct),
                25.0,
                0.0,
                200.0,
            ),
            ("max_monks", Slot::U8(max_monks), 1.0, 0.0, 8.0),
            (
                "castle_priority",
                Slot::U8(castle_priority),
                20.0,
                0.0,
                200.0,
            ),
            (
                "wonder_priority",
                Slot::U8(wonder_priority),
                20.0,
                0.0,
                200.0,
            ),
            ("progress", Slot::F(progress), progress_scale, 0.0, 5.0),
            ("kill_bonus", Slot::F(kill_bonus), kill_scale, 0.0, 5.0),
        ];
        for (name, slot, scale, min, max) in fields {
            out.push(Field {
                name: format!("strategy.{name}"),
                slot,
                scale,
                min,
                max,
            });
        }
    }
    if groups.abilities {
        for (a, v) in ability_worth.iter_mut() {
            out.push(Field {
                name: format!("ability.{a:?}"),
                slot: Slot::F(v),
                scale: 10.0,
                min: -100.0,
                max: 200.0,
            });
        }
    }
    out
}

/// The tuned parameters of `w`, starting at its values.
pub fn params(w: &AiWeights, groups: Groups) -> Vec<Param> {
    let mut w = w.clone();
    fields(&mut w, groups)
        .into_iter()
        .map(|f| {
            let (base, integer) = match f.slot {
                Slot::F(v) => (f64::from(*v), false),
                Slot::U8(v) => (f64::from(*v), true),
            };
            Param {
                name: f.name,
                base,
                scale: f.scale,
                min: f.min,
                max: f.max,
                integer,
            }
        })
        .collect()
}

/// `w` with the tuned parameters at normalised coordinates `x`.
pub fn apply(w: &AiWeights, groups: Groups, params: &[Param], x: &[f64]) -> AiWeights {
    let mut out = w.clone();
    for ((f, p), &xi) in fields(&mut out, groups).into_iter().zip(params).zip(x) {
        let v = p.value(xi);
        match f.slot {
            Slot::F(s) => *s = v as f32,
            Slot::U8(s) => *s = v.clamp(0.0, 255.0) as u8,
        }
    }
    out
}

// --- Separable CMA-ES (Ros & Hansen 2008) ------------------------------------------------

/// A small seeded generator (SplitMix64) and normal samples by Box–Muller: the tuning run
/// replays exactly from its `--rng-seed`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in (0, 1].
    fn uniform(&mut self) -> f64 {
        ((self.next_u64() >> 11) + 1) as f64 / (1u64 << 53) as f64
    }

    pub fn normal(&mut self) -> f64 {
        let (u, v) = (self.uniform(), self.uniform());
        (-2.0 * u.ln()).sqrt() * (std::f64::consts::TAU * v).cos()
    }
}

/// CMA-ES with a diagonal covariance: linear cost in the dimension, and enough for a few
/// dozen loosely coupled weights.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SepCma {
    pub generation: u32,
    pub lambda: usize,
    pub mean: Vec<f64>,
    pub sigma: f64,
    /// The covariance's diagonal.
    pub diag: Vec<f64>,
    pc: Vec<f64>,
    ps: Vec<f64>,
}

impl SepCma {
    /// The default population for `n` dimensions: 4 + 3 ln n.
    pub fn default_lambda(n: usize) -> usize {
        4 + (3.0 * (n.max(1) as f64).ln()).floor() as usize
    }

    pub fn new(n: usize, lambda: usize, sigma: f64) -> Self {
        Self {
            generation: 0,
            lambda: lambda.max(4),
            mean: vec![0.0; n],
            sigma,
            diag: vec![1.0; n],
            pc: vec![0.0; n],
            ps: vec![0.0; n],
        }
    }

    fn mu(&self) -> usize {
        self.lambda / 2
    }

    fn recombination_weights(&self) -> Vec<f64> {
        let mu = self.mu();
        let raw: Vec<f64> = (1..=mu)
            .map(|i| (mu as f64 + 0.5).ln() - (i as f64).ln())
            .collect();
        let sum: f64 = raw.iter().sum();
        raw.into_iter().map(|w| w / sum).collect()
    }

    /// The generation's candidates, as normalised coordinates.
    pub fn ask(&self, rng: &mut Rng) -> Vec<Vec<f64>> {
        (0..self.lambda)
            .map(|_| {
                self.mean
                    .iter()
                    .zip(&self.diag)
                    .map(|(m, d)| m + self.sigma * d.sqrt() * rng.normal())
                    .collect()
            })
            .collect()
    }

    /// Updates the distribution from the candidates `ask` gave and their fitness (higher is
    /// better).
    pub fn tell(&mut self, xs: &[Vec<f64>], fitness: &[f64]) {
        let n = self.mean.len();
        let nf = n as f64;
        let w = self.recombination_weights();
        let mueff = 1.0 / w.iter().map(|x| x * x).sum::<f64>();
        let cs = (mueff + 2.0) / (nf + mueff + 5.0);
        let ds = 1.0 + 2.0 * (((mueff - 1.0) / (nf + 1.0)).sqrt() - 1.0).max(0.0) + cs;
        let cc = (4.0 + mueff / nf) / (nf + 4.0 + 2.0 * mueff / nf);
        let sep = (nf + 2.0) / 3.0;
        let c1 = (sep * 2.0 / ((nf + 1.3).powi(2) + mueff)).min(1.0);
        let cmu = (sep * 2.0 * (mueff - 2.0 + 1.0 / mueff) / ((nf + 2.0).powi(2) + mueff))
            .min(1.0 - c1)
            .max(0.0);
        let chi_n = nf.sqrt() * (1.0 - 1.0 / (4.0 * nf) + 1.0 / (21.0 * nf * nf));

        let mut order: Vec<usize> = (0..xs.len()).collect();
        order.sort_by(|&a, &b| fitness[b].total_cmp(&fitness[a]));
        let ys: Vec<Vec<f64>> = order[..self.mu()]
            .iter()
            .map(|&k| {
                xs[k]
                    .iter()
                    .zip(&self.mean)
                    .map(|(x, m)| (x - m) / self.sigma)
                    .collect()
            })
            .collect();
        let yw: Vec<f64> = (0..n)
            .map(|i| ys.iter().zip(&w).map(|(y, wk)| wk * y[i]).sum())
            .collect();
        for (m, y) in self.mean.iter_mut().zip(&yw) {
            *m += self.sigma * y;
        }
        let a = (cs * (2.0 - cs) * mueff).sqrt();
        for ((p, y), d) in self.ps.iter_mut().zip(&yw).zip(&self.diag) {
            *p = (1.0 - cs) * *p + a * y / d.sqrt();
        }
        let ps_norm = self.ps.iter().map(|x| x * x).sum::<f64>().sqrt();
        let g = f64::from(self.generation + 1);
        let hs =
            ps_norm / (1.0 - (1.0 - cs).powf(2.0 * g)).sqrt() < (1.4 + 2.0 / (nf + 1.0)) * chi_n;
        let hs = if hs { 1.0 } else { 0.0 };
        let b = (cc * (2.0 - cc) * mueff).sqrt();
        for i in 0..n {
            self.pc[i] = (1.0 - cc) * self.pc[i] + hs * b * yw[i];
            let rank_mu: f64 = ys.iter().zip(&w).map(|(y, wk)| wk * y[i] * y[i]).sum();
            self.diag[i] = (1.0 - c1 - cmu) * self.diag[i]
                + c1 * (self.pc[i] * self.pc[i] + (1.0 - hs) * cc * (2.0 - cc) * self.diag[i])
                + cmu * rank_mu;
        }
        self.sigma *= ((cs / ds) * (ps_norm / chi_n - 1.0)).exp();
        self.generation += 1;
    }
}

// --- Fitness by matches ------------------------------------------------------------------

/// The matches each candidate plays.
#[derive(Clone, Debug)]
pub struct Arena {
    pub personality: AiPersonality,
    pub difficulty: Difficulty,
    /// The baseline personalities played against, one after another.
    pub opponents: Vec<AiPersonality>,
    pub maps: Vec<MapChoice>,
    pub maps_dir: String,
    /// Seeds per opponent; each is played from both sides.
    pub seeds: u32,
    pub max_rounds: u32,
    pub starting_age: Age,
    pub victory: VictoryCondition,
    /// Optional rules switched on (`--options`).
    pub options: MatchOptions,
    pub threads: usize,
}

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct Tally {
    pub games: u32,
    pub wins: u32,
    pub losses: u32,
    pub draws: u32,
    pub failures: u32,
    /// Wins, plus the score share of each draw (round limit).
    pub points: f64,
}

impl Tally {
    pub fn fitness(&self) -> f64 {
        if self.games == 0 {
            0.0
        } else {
            self.points / f64::from(self.games)
        }
    }

    /// Half the width of a 95% confidence interval on `fitness`, by the normal approximation.
    pub fn margin(&self) -> f64 {
        let p = self.fitness();
        1.96 * (p * (1.0 - p) / f64::from(self.games.max(1))).sqrt()
    }

    fn add(&mut self, o: &Tally) {
        self.games += o.games;
        self.wins += o.wins;
        self.losses += o.losses;
        self.draws += o.draws;
        self.failures += o.failures;
        self.points += o.points;
    }
}

struct Job {
    candidate: usize,
    opponent: AiPersonality,
    seed: u64,
    map: MapChoice,
    civs: (CivId, CivId),
    /// The candidate's seat.
    side: usize,
}

impl Arena {
    /// The jobs for `candidates` candidates from `first_seed`: every candidate plays the same
    /// seeds, maps and civilizations (common random numbers), so the noise between them is
    /// smaller than the noise of a match.
    fn jobs(&self, candidates: usize, first_seed: u64) -> Vec<Job> {
        let mut jobs = Vec::new();
        for candidate in 0..candidates {
            for (o, &opponent) in self.opponents.iter().enumerate() {
                for k in 0..u64::from(self.seeds) {
                    let i = (o as u64) * u64::from(self.seeds) + k;
                    let a = (i % 5) as usize;
                    let b = (a + 1 + ((i / 5) % 4) as usize) % 5;
                    for side in 0..2 {
                        jobs.push(Job {
                            candidate,
                            opponent,
                            seed: first_seed + i,
                            map: self.maps[i as usize % self.maps.len()].clone(),
                            civs: (CIVS[a], CIVS[b]),
                            side,
                        });
                    }
                }
            }
        }
        jobs
    }

    /// Plays every candidate's matches against `baseline` and tallies each candidate's results.
    pub fn evaluate(
        &self,
        candidates: &[AiData],
        baseline: &AiData,
        first_seed: u64,
        data: &GameData,
    ) -> Vec<Tally> {
        let jobs = self.jobs(candidates.len(), first_seed);
        let next = AtomicUsize::new(0);
        let tallies = Mutex::new(vec![Tally::default(); candidates.len()]);
        std::thread::scope(|scope| {
            for _ in 0..self.threads.max(1) {
                scope.spawn(|| {
                    while let Some(job) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) {
                        let t = self.play(job, &candidates[job.candidate], baseline, data);
                        tallies.lock().expect("lock")[job.candidate].add(&t);
                    }
                });
            }
        });
        tallies.into_inner().expect("lock")
    }

    fn play(&self, job: &Job, candidate: &AiData, baseline: &AiData, data: &GameData) -> Tally {
        let me = Seat {
            civ: job.civs.0,
            personality: self.personality,
            difficulty: self.difficulty,
            cheats: (0, 0),
        };
        let them = Seat {
            civ: job.civs.1,
            personality: job.opponent,
            difficulty: self.difficulty,
            cheats: (0, 0),
        };
        let (seats, ais) = if job.side == 0 {
            (vec![me, them], [candidate, baseline])
        } else {
            (vec![them, me], [baseline, candidate])
        };
        let spec = MatchSpec {
            seed: job.seed,
            map: job.map.clone(),
            seats,
            max_rounds: self.max_rounds,
            starting_age: self.starting_age,
            victory: self.victory,
            trace: false,
            options: self.options,
        };
        let mut t = Tally {
            games: 1,
            ..Tally::default()
        };
        let map = match load_map(&spec, &self.maps_dir, data) {
            Ok(m) => m,
            Err(e) => {
                eprintln!("aok-sim tune: {e}");
                t.failures = 1;
                t.points = 0.5;
                return t;
            }
        };
        let r = play_match_with(&spec, &map, data, &ais);
        if !r.failures.is_empty() {
            // An AI bug, not the weights' doing as a rule: counted, scored neutral.
            t.failures = 1;
        }
        let other = 1 - job.side;
        match r.winner {
            Some(w) if usize::from(w) == job.side => {
                t.wins = 1;
                t.points = 1.0;
            }
            Some(_) => t.losses = 1,
            None if !r.failures.is_empty() => {
                t.draws = 1;
                t.points = 0.5;
            }
            None => {
                t.draws = 1;
                let (a, b) = (
                    f64::from(r.per_seat[job.side].score),
                    f64::from(r.per_seat[other].score),
                );
                t.points = if a + b > 0.0 { a / (a + b) } else { 0.5 };
            }
        }
        t
    }
}

// --- The tuning run ------------------------------------------------------------------------

#[derive(Clone, Debug, Serialize, Deserialize)]
struct RunState {
    personality: AiPersonality,
    groups: Groups,
    params: Vec<Param>,
    cma: SepCma,
    rng: Rng,
    seed: u64,
}

#[derive(Serialize)]
struct GenerationLog<'a> {
    generation: u32,
    sigma: f64,
    games: u32,
    best: f64,
    median: f64,
    worst: f64,
    failures: u32,
    seconds: f64,
    mean: BTreeMap<&'a str, f64>,
}

#[derive(Serialize)]
struct ValidationLog {
    generation: u32,
    #[serde(flatten)]
    tally: Tally,
    fitness: f64,
    margin: f64,
}

/// Options of `aok-sim tune`, from `--name value` pairs.
pub fn run(opt: &BTreeMap<String, String>) -> Result<(), String> {
    let get = |k: &str| opt.get(k).map(String::as_str);
    let num = |k: &str, default: u64| -> Result<u64, String> {
        get(k).map_or(Ok(default), |v| {
            v.parse().map_err(|_| format!("--{k}: not a number: {v}"))
        })
    };
    let personality = parse_personality(get("personality").unwrap_or("ave"))?;
    let difficulty = match get("difficulty").unwrap_or("hard") {
        "easy" => Difficulty::Easy,
        "medium" => Difficulty::Medium,
        "hard" => Difficulty::Hard,
        d => return Err(format!("unknown difficulty {d}")),
    };
    let opponents = get("opponents")
        .unwrap_or("attila,turtle,ave")
        .split(',')
        .map(parse_personality)
        .collect::<Result<Vec<_>, _>>()?;
    let maps = get("maps")
        .unwrap_or("random:continental:30,random:highlands:30,random:rivervalleys:30,random:lakelands:30,random:desert:30")
        .split(',')
        .map(parse_map)
        .collect::<Result<Vec<_>, _>>()?;
    let starting_age = match get("age").unwrap_or("dark") {
        "dark" => Age::Dark,
        "feudal" => Age::Feudal,
        "castle" => Age::Castle,
        "imperial" => Age::Imperial,
        a => return Err(format!("unknown age {a}")),
    };
    let victory = match get("victory").unwrap_or("conquest") {
        "conquest" => VictoryCondition::Conquest,
        "wonder" => VictoryCondition::Wonder {
            rounds_required: 15,
        },
        v => return Err(format!("unknown victory {v}")),
    };
    let threads = match get("threads") {
        Some(t) => t.parse().map_err(|_| format!("--threads: {t}"))?,
        None => std::thread::available_parallelism().map_or(1, |n| n.get()),
    };
    let arena = Arena {
        personality,
        difficulty,
        opponents,
        maps,
        maps_dir: get("maps-dir").unwrap_or("Maps").to_owned(),
        seeds: num("seeds", 6)? as u32,
        max_rounds: num("max-rounds", 80)? as u32,
        starting_age,
        victory,
        options: MatchOptions::parse(get("options").unwrap_or(""))?,
        threads,
    };
    let generations = num("generations", 40)? as u32;
    let validate_every = num("validate-every", 5)? as u32;
    let validate_seeds = num("validate-seeds", 20)? as u32;
    let out = PathBuf::from(get("out").unwrap_or("tune-out"));

    let read = |k: &str, shipped: &'static str| -> Result<String, String> {
        match get(k) {
            Some(path) => std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}")),
            None => Ok(shipped.to_owned()),
        }
    };
    let baseline = AiData::from_sources(
        &read(
            "personalities",
            include_str!("../../aok-engine/data/ai/personalities.ron"),
        )?,
        &read(
            "difficulties",
            include_str!("../../aok-engine/data/ai/difficulties.ron"),
        )?,
    )
    .map_err(|e| e.to_string())?;
    let data = GameData::load_test();
    let base_weights = baseline.personalities[&personality].clone();

    std::fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
    let state_path = out.join("state.json");
    let mut st = if get("resume") == Some("on") {
        let text = std::fs::read_to_string(&state_path)
            .map_err(|e| format!("{}: {e}", state_path.display()))?;
        let st: RunState = serde_json::from_str(&text).map_err(|e| e.to_string())?;
        if st.personality != personality {
            return Err(format!(
                "{} tunes {:?}, not {personality:?}",
                state_path.display(),
                st.personality
            ));
        }
        eprintln!("resuming at generation {}", st.cma.generation);
        st
    } else {
        let groups = match get("params") {
            Some(p) => Groups::parse(p)?,
            None => Groups::ALL,
        };
        let params = params(&base_weights, groups);
        let lambda = match get("lambda") {
            Some(l) => l.parse().map_err(|_| format!("--lambda: {l}"))?,
            None => SepCma::default_lambda(params.len()),
        };
        let sigma: f64 = match get("sigma") {
            Some(s) => s.parse().map_err(|_| format!("--sigma: {s}"))?,
            None => 0.3,
        };
        let seed = num("rng-seed", 1)?;
        RunState {
            personality,
            groups,
            cma: SepCma::new(params.len(), lambda, sigma),
            params,
            rng: Rng::new(seed),
            seed,
        }
    };
    let games_per_candidate = arena.opponents.len() as u32 * arena.seeds * 2;
    eprintln!(
        "tuning {personality:?} ({difficulty:?}): {} parameters, {} candidates × {} games per generation, {} threads",
        st.params.len(),
        st.cma.lambda,
        games_per_candidate,
        arena.threads
    );

    let candidate_data = |x: &[f64]| {
        let mut ai = baseline.clone();
        ai.personalities
            .insert(personality, apply(&base_weights, st.groups, &st.params, x));
        ai
    };
    let validate = |x: &[f64], generation: u32| -> Result<(), String> {
        let v_arena = Arena {
            seeds: validate_seeds,
            ..arena.clone()
        };
        let t = v_arena.evaluate(&[candidate_data(x)], &baseline, VALIDATION_SEED, &data)[0];
        eprintln!(
            "validation after generation {generation}: {} wins, {} losses, {} draws of {} → {:.3} ± {:.3} (95%; 0.5 is level with the baseline)",
            t.wins,
            t.losses,
            t.draws,
            t.games,
            t.fitness(),
            t.margin()
        );
        append_line(
            &out.join("validation.jsonl"),
            &ValidationLog {
                generation,
                tally: t,
                fitness: t.fitness(),
                margin: t.margin(),
            },
        )
    };

    while st.cma.generation < generations {
        let started = std::time::Instant::now();
        let xs = st.cma.ask(&mut st.rng);
        let cands: Vec<AiData> = xs.iter().map(|x| candidate_data(x)).collect();
        let first_seed = st.seed * 1_000_000 + u64::from(st.cma.generation) * 1000;
        let tallies = arena.evaluate(&cands, &baseline, first_seed, &data);
        let fitness: Vec<f64> = tallies.iter().map(Tally::fitness).collect();
        st.cma.tell(&xs, &fitness);

        let mut sorted = fitness.clone();
        sorted.sort_by(f64::total_cmp);
        let log = GenerationLog {
            generation: st.cma.generation,
            sigma: st.cma.sigma,
            games: tallies.iter().map(|t| t.games).sum(),
            best: sorted.last().copied().unwrap_or(0.0),
            median: sorted.get(sorted.len() / 2).copied().unwrap_or(0.0),
            worst: sorted.first().copied().unwrap_or(0.0),
            failures: tallies.iter().map(|t| t.failures).sum(),
            seconds: started.elapsed().as_secs_f64(),
            mean: st
                .params
                .iter()
                .zip(&st.cma.mean)
                .map(|(p, &x)| (p.name.as_str(), p.value(x)))
                .collect(),
        };
        eprintln!(
            "generation {}: fitness best {:.3} median {:.3} worst {:.3}, sigma {:.3}, {:.0} s{}",
            log.generation,
            log.best,
            log.median,
            log.worst,
            log.sigma,
            log.seconds,
            if log.failures > 0 {
                format!(", {} games with AI failures", log.failures)
            } else {
                String::new()
            }
        );
        append_line(&out.join("log.jsonl"), &log)?;
        write_personalities(
            &out.join("personalities.ron"),
            &candidate_data(&st.cma.mean),
        )?;
        let text = serde_json::to_string_pretty(&st).map_err(|e| e.to_string())?;
        std::fs::write(&state_path, text).map_err(|e| format!("{}: {e}", state_path.display()))?;

        if validate_every > 0 && st.cma.generation % validate_every == 0 {
            validate(&st.cma.mean, st.cma.generation)?;
        }
    }
    if validate_every == 0 || st.cma.generation % validate_every != 0 {
        validate(&st.cma.mean, st.cma.generation)?;
    }

    println!("tuned {personality:?}: changes from the baseline");
    for (p, &x) in st.params.iter().zip(&st.cma.mean) {
        let v = p.value(x);
        if (v - p.base).abs() > 1e-6 {
            println!("  {:<34} {:>10.3} → {:>10.3}", p.name, p.base, v);
        }
    }
    println!("written: {}", out.join("personalities.ron").display());
    Ok(())
}

fn parse_personality(s: &str) -> Result<AiPersonality, String> {
    match s.trim().to_ascii_lowercase().as_str() {
        "attila" => Ok(AiPersonality::Attila),
        "turtle" => Ok(AiPersonality::Turtle),
        "ave" => Ok(AiPersonality::Ave),
        "boomer" => Ok(AiPersonality::Boomer),
        other => Err(format!("unknown personality {other}")),
    }
}

fn append_line<T: Serialize>(path: &Path, v: &T) -> Result<(), String> {
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    let line = serde_json::to_string(v).map_err(|e| e.to_string())?;
    writeln!(f, "{line}").map_err(|e| format!("{}: {e}", path.display()))
}

/// Writes every personality's weights as a `personalities.ron` that `aok-sim --personalities`
/// and the engine read.
pub fn write_personalities(path: &Path, ai: &AiData) -> Result<(), String> {
    let body = personalities_ron(ai)?;
    let text = format!(
        "// Written by `aok-sim tune` (ARCHITECTURE.md §14.10). Copy over\n\
         // aok-engine/data/ai/personalities.ron to ship it.\n{body}\n"
    );
    std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
}

pub fn personalities_ron(ai: &AiData) -> Result<String, String> {
    ron::ser::to_string_pretty(&ai.personalities, ron::ser::PrettyConfig::default())
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn written_weights_load_back() {
        let ai = AiData::shipped();
        let text = personalities_ron(&ai).unwrap();
        let back = AiData::from_sources(
            &text,
            include_str!("../../aok-engine/data/ai/difficulties.ron"),
        )
        .unwrap();
        assert_eq!(back.personalities, ai.personalities);
    }

    #[test]
    fn the_zero_point_is_the_baseline() {
        let ai = AiData::shipped();
        let w = &ai.personalities[&AiPersonality::Turtle];
        let p = params(w, Groups::ALL);
        assert!(p.len() > 30);
        assert_eq!(&apply(w, Groups::ALL, &p, &vec![0.0; p.len()]), w);
    }

    #[test]
    fn values_stay_in_bounds() {
        let ai = AiData::shipped();
        let w = &ai.personalities[&AiPersonality::Attila];
        let p = params(w, Groups::ALL);
        let far = apply(w, Groups::ALL, &p, &vec![-50.0; p.len()]);
        assert!(far.strategy.villagers_per_town >= 1);
        assert!(
            far.eval
                .values()
                .zip(w.eval.values())
                .all(|(a, b)| a * b >= 0.0)
        );
    }

    /// On a separable bowl the optimiser closes in on the optimum.
    #[test]
    fn sep_cma_minimises_a_sphere() {
        let target = [1.0, -2.0, 0.5, 3.0];
        let mut cma = SepCma::new(4, 8, 1.0);
        let mut rng = Rng::new(3);
        for _ in 0..200 {
            let xs = cma.ask(&mut rng);
            let f: Vec<f64> = xs
                .iter()
                .map(|x| {
                    -x.iter()
                        .zip(&target)
                        .map(|(a, b)| (a - b).powi(2))
                        .sum::<f64>()
                })
                .collect();
            cma.tell(&xs, &f);
        }
        for (m, t) in cma.mean.iter().zip(&target) {
            assert!((m - t).abs() < 1e-3, "{:?}", cma.mean);
        }
    }

    /// A tiny run: two candidates, one short match each way, no failures.
    #[test]
    fn an_arena_plays_both_sides() {
        let data = GameData::load_test();
        let ai = AiData::shipped();
        let arena = Arena {
            personality: AiPersonality::Ave,
            difficulty: Difficulty::Hard,
            opponents: vec![AiPersonality::Attila],
            maps: vec![parse_map("random:desert:30").unwrap()],
            maps_dir: String::new(),
            seeds: 1,
            max_rounds: 6,
            starting_age: Age::Dark,
            victory: VictoryCondition::Conquest,
            options: MatchOptions::default(),
            threads: 2,
        };
        let t = arena.evaluate(&[ai.clone(), ai.clone()], &ai, 5, &data);
        assert_eq!(t.len(), 2);
        for t in &t {
            assert_eq!(t.games, 2);
            assert_eq!(t.failures, 0);
        }
        // The same weights on the same seeds score the same.
        assert_eq!(t[0].points, t[1].points);
    }
}
