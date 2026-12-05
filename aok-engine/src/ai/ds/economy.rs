//! The DS AI's economy: the resource tree, its per-turn weights and strategy rules, and the
//! random walk that picks what to build, train and research (ROM Findings/AI.md §3, §5).

use super::data::{BUILDINGS, Group, LINES, Personality, RESEARCH, Tag};
use super::sites::has_site;
use crate::command::{Command, Resource};
use crate::data::building::BuildingKind;
use crate::data::map::TilePos;
use crate::data::unit::{Ability, UnitType};
use crate::data::{GameData, ResourceCost, TechId, UnitKind};
use crate::modifier::cost::{CostKind, effective_cost};
use crate::mutation::validate_command;
use crate::prng::PrngState;
use crate::state::{BuildingId, GameState, PlayerId, UnitId};
use crate::systems::building::{trade_price, training_offer};
use crate::systems::income::calculate_turn_income;
use crate::systems::research::can_research;
use crate::systems::score::compute_score;
use std::collections::{BTreeMap, BTreeSet};

/// What a leaf of the tree does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Leaf {
    Build(BuildingKind),
    /// Index into `LINES`.
    Train(usize),
    /// Index into `RESEARCH`.
    Research(usize),
    /// "HealHero": the Church offers the hero again when it has none.
    Hero,
    /// "Hire": the Market's mercenary.
    Hire,
}

/// The tree's nodes, by what the ROM names them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Key {
    Root,
    Army,
    Building,
    Research,
    Group(Group),
    Rams,
    ResourceBuilding,
    Food,
    ArmyBuilding,
    ResearchBuildings,
    Leaf(Leaf),
}

struct Node {
    key: Key,
    parent: Option<usize>,
    children: Vec<usize>,
    /// Q8 weight (`+8`), 0..=256.
    w: f64,
    blocked: bool,
}

/// What the turn's facts are, gathered once at its start (InfoManager, `FUN_0215c474`).
pub struct Ctx {
    pub player: PlayerId,
    pub food: u32,
    pub gold: u32,
    pub food_income: u32,
    pub gold_income: u32,
    /// Units and buildings per player: INF, RGD, CAV, SIEGE, BUILDING.
    pub counts: BTreeMap<PlayerId, [u32; 5]>,
    /// Own buildings by kind, finished or not.
    pub own: BTreeMap<BuildingKind, u32>,
    pub own_units: BTreeMap<UnitKind, u32>,
    pub villagers: u32,
    pub at_unit_cap: bool,
}

impl Ctx {
    pub fn new(state: &GameState, data: &GameData, player: PlayerId) -> Self {
        let p = state.player(player);
        let income = calculate_turn_income(state, data, player);
        let mut counts: BTreeMap<PlayerId, [u32; 5]> = BTreeMap::new();
        let mut own_units = BTreeMap::new();
        let mut units = 0u32;
        for u in state.units.values().filter(|u| u.pos.is_some()) {
            let rec = &data.units[&u.kind];
            let c = match rec.unit_type {
                UnitType::Inf => 0,
                UnitType::Rgd => 1,
                UnitType::Cav => 2,
                UnitType::Siege => 3,
            };
            counts.entry(u.owner).or_default()[c] += 1;
            if u.owner == player {
                *own_units.entry(u.kind).or_insert(0) += 1;
                if !rec.is_hero {
                    units += 1;
                }
            }
        }
        let mut own = BTreeMap::new();
        for b in state.buildings.values() {
            counts.entry(b.owner).or_default()[4] += 1;
            if b.owner == player {
                *own.entry(b.kind).or_insert(0) += 1;
            }
        }
        let villagers = state
            .units
            .values()
            .filter(|u| u.owner == player && u.pos.is_some())
            .filter(|u| data.units[&u.kind].abilities.contains(Ability::Build))
            .count() as u32;
        Self {
            player,
            food: p.food,
            gold: p.gold,
            food_income: income.food,
            gold_income: income.gold,
            counts,
            own,
            own_units,
            villagers,
            at_unit_cap: units >= p.unit_cap,
        }
    }

    pub fn count(&self, player: PlayerId, cat: usize) -> u32 {
        self.counts.get(&player).map_or(0, |c| c[cat])
    }

    pub fn owned(&self, kind: BuildingKind) -> u32 {
        self.own.get(&kind).copied().unwrap_or(0)
    }

    fn units_of(&self, names: &[&str]) -> u32 {
        names
            .iter()
            .filter_map(|n| UnitKind::from_name(n))
            .map(|k| self.own_units.get(&k).copied().unwrap_or(0))
            .sum()
    }
}

/// The tree for one turn, with the forced requests the strategy rules made.
pub struct Tree {
    nodes: Vec<Node>,
    index: BTreeMap<Key, usize>,
    /// Per-leaf maximums set by strategy (`+0x28`): Villagers 4–6, Monks 5.
    pub maximum: BTreeMap<Leaf, u32>,
}

impl Tree {
    /// The tree with the per-turn base weights (`FUN_021704ac`, `FUN_0216f868`).
    pub fn new(ctx: &Ctx, pers: &Personality, favourite: Option<Tag>) -> Self {
        let mut t = Tree {
            nodes: Vec::new(),
            index: BTreeMap::new(),
            maximum: BTreeMap::new(),
        };
        let root = t.add(Key::Root, None, 256.0);
        // Army 0.4, Building 0.3, Research 0.3 (table FUN_02190288); AgeUp is always 0.
        let army = t.add(Key::Army, Some(root), 102.4);
        let building = t.add(Key::Building, Some(root), 76.8);
        let research = t.add(Key::Research, Some(root), 76.8);

        // Army: Hero 0.5, Mercenary 0.047, Support 0.047; each class 0.4 × like / Σ likes.
        let likes = &pers.likes;
        let sum: u32 = [
            Tag::Infantry,
            Tag::Ranged,
            Tag::Cavalry,
            Tag::Siege,
            Tag::Monk,
        ]
        .iter()
        .map(|t| likes[t.slot()])
        .sum();
        let class_w = |tag: Tag| 102.4 * f64::from(likes[tag.slot()]) / f64::from(sum.max(1));
        t.add(Key::Leaf(Leaf::Hero), Some(army), 128.0);
        t.add(Key::Leaf(Leaf::Hire), Some(army), 12.0);
        for (g, tag) in [
            (Group::Infantry, Tag::Infantry),
            (Group::Cavalry, Tag::Cavalry),
            (Group::Ranged, Tag::Ranged),
            (Group::Siege, Tag::Siege),
            (Group::Monk, Tag::Monk),
        ] {
            t.add(Key::Group(g), Some(army), class_w(tag));
        }
        t.add(Key::Group(Group::Support), Some(army), 12.0);
        let rams = t.add(Key::Rams, Some(t.index[&Key::Group(Group::Siege)]), 0.0);
        for (i, line) in LINES.iter().enumerate() {
            let parent = if line.name == "Battering_Ram" {
                rams
            } else {
                t.index[&Key::Group(line.group)]
            };
            t.add(Key::Leaf(Leaf::Train(i)), Some(parent), 0.0);
        }
        // Children of the unit groups share their group equally.
        for g in [
            Group::Infantry,
            Group::Cavalry,
            Group::Ranged,
            Group::Siege,
            Group::Monk,
            Group::Support,
        ] {
            t.equalize(t.index[&Key::Group(g)]);
        }
        t.equalize(rams);

        // Building: every leaf's weight is its score over its group's (FUN_0216f868).
        let score = |kind: BuildingKind| -> f64 {
            let b = BUILDINGS
                .iter()
                .find(|b| b.kind == kind)
                .expect("in BUILDINGS");
            let mut s = b.base;
            if b.tag.is_some() && b.tag == favourite {
                s += 2;
            }
            if ctx.owned(kind) == 0 {
                s += b.if_none;
            }
            f64::from(s.max(0))
        };
        let sum_of = |ks: &[BuildingKind]| ks.iter().map(|k| score(*k)).sum::<f64>();
        let food_ks = [BuildingKind::Mill, BuildingKind::Farm];
        let res_ks = [BuildingKind::Mine, BuildingKind::Mill, BuildingKind::Farm];
        let army_ks = [
            BuildingKind::Barracks,
            BuildingKind::ArcheryRange,
            BuildingKind::Stable,
            BuildingKind::SiegeWorkshop,
            BuildingKind::Church,
            BuildingKind::Castle,
            BuildingKind::Market,
        ];
        let rb_ks = [BuildingKind::University, BuildingKind::Blacksmith];
        let total = BUILDINGS
            .iter()
            .map(|b| score(b.kind))
            .sum::<f64>()
            .max(1.0);
        let frac = |a: f64, b: f64| if b > 0.0 { 256.0 * a / b } else { 0.0 };
        for k in [
            BuildingKind::TownCenter,
            BuildingKind::Tower,
            BuildingKind::Wonder,
        ] {
            t.add(
                Key::Leaf(Leaf::Build(k)),
                Some(building),
                frac(score(k), total),
            );
        }
        let res = t.add(
            Key::ResourceBuilding,
            Some(building),
            frac(sum_of(&res_ks), total),
        );
        t.add(
            Key::Leaf(Leaf::Build(BuildingKind::Mine)),
            Some(res),
            frac(score(BuildingKind::Mine), sum_of(&res_ks)),
        );
        let food = t.add(
            Key::Food,
            Some(res),
            frac(sum_of(&food_ks), sum_of(&res_ks)),
        );
        for k in food_ks {
            t.add(
                Key::Leaf(Leaf::Build(k)),
                Some(food),
                frac(score(k), sum_of(&food_ks)),
            );
        }
        let ab = t.add(
            Key::ArmyBuilding,
            Some(building),
            frac(sum_of(&army_ks), total),
        );
        for k in army_ks {
            t.add(
                Key::Leaf(Leaf::Build(k)),
                Some(ab),
                frac(score(k), sum_of(&army_ks)),
            );
        }
        let rb = t.add(
            Key::ResearchBuildings,
            Some(building),
            frac(sum_of(&rb_ks), total),
        );
        for k in rb_ks {
            t.add(
                Key::Leaf(Leaf::Build(k)),
                Some(rb),
                frac(score(k), sum_of(&rb_ks)),
            );
        }
        for i in 0..RESEARCH.len() {
            t.add(Key::Leaf(Leaf::Research(i)), Some(research), 0.0);
        }
        t.equalize(research);
        t
    }

    fn add(&mut self, key: Key, parent: Option<usize>, w: f64) -> usize {
        let i = self.nodes.len();
        self.nodes.push(Node {
            key,
            parent,
            children: Vec::new(),
            w,
            blocked: false,
        });
        if let Some(p) = parent {
            self.nodes[p].children.push(i);
        }
        self.index.insert(key, i);
        i
    }

    fn equalize(&mut self, i: usize) {
        let n = self.nodes[i].children.len().max(1) as f64;
        for c in self.nodes[i].children.clone() {
            self.nodes[c].w = 256.0 / n;
        }
    }

    pub fn w(&self, key: Key) -> f64 {
        self.index.get(&key).map_or(0.0, |&i| self.nodes[i].w)
    }

    /// `FUN_02155034`: sets the weight and rescales the siblings so the group keeps its sum.
    pub fn set(&mut self, key: Key, w: f64) {
        let Some(&i) = self.index.get(&key) else {
            return;
        };
        let w = w.clamp(0.0, 256.0);
        let Some(parent) = self.nodes[i].parent else {
            return;
        };
        let siblings: Vec<usize> = self.nodes[parent]
            .children
            .iter()
            .copied()
            .filter(|&s| s != i)
            .collect();
        if siblings.is_empty() {
            self.nodes[i].w = 256.0;
            return;
        }
        let old = self.nodes[i].w;
        self.nodes[i].w = w;
        let rest = 256.0 - old;
        for s in siblings {
            self.nodes[s].w = if rest > 0.0 {
                self.nodes[s].w * (256.0 - w) / rest
            } else {
                (256.0 - w) / (self.nodes[parent].children.len() - 1) as f64
            };
        }
    }

    /// `FUN_02154fdc`: multiplies the weight (then rescales the siblings).
    pub fn mul(&mut self, key: Key, f: f64) {
        self.set(key, self.w(key) * f);
    }

    fn update_blocked(&mut self, i: usize) {
        let children = self.nodes[i].children.clone();
        if children.is_empty() {
            return;
        }
        for &c in &children {
            self.update_blocked(c);
        }
        if children.iter().all(|&c| self.nodes[c].blocked) {
            self.nodes[i].blocked = true;
        }
    }

    pub fn block(&mut self, key: Key) {
        if let Some(&i) = self.index.get(&key) {
            self.nodes[i].blocked = true;
        }
    }

    pub fn is_blocked(&self, key: Key) -> bool {
        self.index.get(&key).is_none_or(|&i| self.nodes[i].blocked)
    }
}

/// The DS AI's state that lasts across turns: the forced requests and the villager projects.
#[derive(Default)]
pub struct Economy {
    /// Forced requests (`FUN_021545d0`): `(at, target)`; consumed when picked.
    pub requests: Vec<(Key, Key)>,
    /// BUILD, REPAIR and MOVE projects (TacticalManager +0x20), in creation order.
    pub projects: Vec<Project>,
}

/// What a villager project does (`Project::TypeName` `FUN_02157030`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Job {
    /// BUILD (4): the site is chosen once a villager is known.
    Build {
        kind: BuildingKind,
        site: Option<TilePos>,
    },
    /// REPAIR (8).
    Repair(BuildingId),
    /// MOVE (0): walk toward a resource or pickup.
    Move(TilePos),
}

#[derive(Clone, Debug)]
pub struct Project {
    pub job: Job,
    pub unit: Option<UnitId>,
    /// Rounds its villager made no progress; this port drops a stuck project after a few.
    pub stale: u32,
}

impl Project {
    pub fn new(job: Job, unit: Option<UnitId>) -> Self {
        Self {
            job,
            unit,
            stale: 0,
        }
    }
}

impl Economy {
    fn has_request(&self, at: Key, target: Key) -> bool {
        self.requests.contains(&(at, target))
    }

    fn request(&mut self, at: Key, target: Key) {
        if !self.has_request(at, target) {
            self.requests.push((at, target));
        }
    }

    /// BUILD projects for `kind` (`TacticalManager::CountProjects(4, kind)`).
    pub fn projects(&self, kind: BuildingKind) -> u32 {
        self.projects
            .iter()
            .filter(|p| matches!(p.job, Job::Build { kind: k, .. } if k == kind))
            .count() as u32
    }

    /// Whether a BUILD project other than `except` has its site on `t`.
    pub fn build_at(&self, t: TilePos, except: Option<usize>) -> bool {
        self.projects.iter().enumerate().any(|(i, p)| {
            Some(i) != except && matches!(p.job, Job::Build { site: Some(s), .. } if s == t)
        })
    }

    /// Whether the unit belongs to a project (unit +0xb4).
    pub fn in_project(&self, unit: UnitId) -> bool {
        self.projects.iter().any(|p| p.unit == Some(unit))
    }
}

/// The age-up reserve: the next age's cost once its techs are done, and whether it is
/// affordable now (`FUN_02156a64`, without the Market top-up).
pub fn age_reserve(state: &GameState, data: &GameData, player: PlayerId) -> Option<ResourceCost> {
    let p = state.player(player);
    let rec = data.age_advance.iter().find(|a| a.from == p.age)?;
    let done = p
        .researched_techs
        .iter()
        .filter(|t| data.techs.get(*t).is_some_and(|r| r.min_age == p.age))
        .count();
    (done >= usize::from(rec.techs_required)).then_some(ResourceCost {
        food: rec.cost_food,
        gold: rec.cost_gold,
    })
}

pub fn affordable(state: &GameState, player: PlayerId, reserve: Option<ResourceCost>) -> bool {
    let p = state.player(player);
    reserve.is_none_or(|r| p.food >= r.food && p.gold >= r.gold)
}

/// The Market rule (`FUN_0214cd04`, the live branch): with food/gold above 2, buy gold 100 at
/// a time while food exceeds gold by 400 and is above 800, unless both are above 1200.
pub fn trade_command(state: &GameState, data: &GameData, player: PlayerId) -> Option<Command> {
    let p = state.player(player);
    let (food, gold) = (p.food, p.gold);
    if food < 800 && gold < 800 {
        return None;
    }
    if food > 1200 && gold > 1200 {
        return None;
    }
    let ratio_over_two = u64::from(food) > 2 * u64::from(gold);
    if !(ratio_over_two && food > 800 && food > gold + 400) {
        return None;
    }
    let cmd = Command::TradeResources {
        receive: Resource::Gold,
    };
    validate_command(state, data, &cmd).is_ok().then_some(cmd)
}

/// The Market top-up for the age-up reserve (`FUN_02156a64`): buy the short resource 100 at a
/// time while the other one's surplus over the reserve pays for it.
pub fn top_up_command(
    state: &GameState,
    data: &GameData,
    player: PlayerId,
    reserve: ResourceCost,
) -> Option<Command> {
    let p = state.player(player);
    let price = trade_price(state, data, player);
    let receive = if p.gold < reserve.gold && p.food >= reserve.food + price {
        Resource::Gold
    } else if p.food < reserve.food && p.gold >= reserve.gold + price {
        Resource::Food
    } else {
        return None;
    };
    let cmd = Command::TradeResources { receive };
    validate_command(state, data, &cmd).is_ok().then_some(cmd)
}

/// The strategy rules (`FUN_0214d210`), applied to the turn's tree.
#[allow(clippy::too_many_arguments)]
pub fn strategy(
    state: &GameState,
    data: &GameData,
    ctx: &Ctx,
    pers: &Personality,
    tree: &mut Tree,
    eco: &mut Economy,
    reserve: &mut Option<ResourceCost>,
    prng: &mut PrngState,
) {
    let me = ctx.player;
    let tc = Key::Leaf(Leaf::Build(BuildingKind::TownCenter));
    let build = |k: BuildingKind| Key::Leaf(Leaf::Build(k));
    let (gi, fi) = (ctx.gold_income, ctx.food_income);
    // 1. No Town Center: one is all that matters.
    if ctx.owned(BuildingKind::TownCenter) == 0 {
        if eco.projects(BuildingKind::TownCenter) == 0 {
            eco.request(Key::Root, tc);
        }
        return;
    }
    // 2. Poor: resource buildings; research only sometimes.
    if gi <= 250 && fi <= 250 {
        tree.mul(Key::ResourceBuilding, 1.5);
        let value = tree.w(Key::Research) * 100.0 / 256.0;
        if value < f64::from(prng.pick_one(100)) {
            tree.set(Key::Research, 0.0);
        }
    }
    // 3. Weak economy: the first army building before luxuries.
    if gi < 601 && fi < 601 {
        let n = [
            BuildingKind::Barracks,
            BuildingKind::ArcheryRange,
            BuildingKind::Stable,
            BuildingKind::SiegeWorkshop,
        ]
        .iter()
        .map(|k| ctx.owned(*k))
        .sum::<u32>();
        if n == 0 && gi > 200 && fi > 200 {
            eco.request(Key::Root, Key::ArmyBuilding);
        }
        if n == 0 {
            tree.set(build(BuildingKind::Church), 0.0);
            tree.set(build(BuildingKind::Market), 0.0);
            tree.set(Key::ResearchBuildings, 0.0);
        }
        if n < 3 {
            tree.set(build(BuildingKind::Tower), 0.0);
        }
        if n < 4 {
            tree.set(build(BuildingKind::Wonder), 0.0);
        }
    }
    // 4. Villager and Monk maximums.
    let cap = state.player(me).unit_cap;
    let villager_line = LINES
        .iter()
        .position(|l| l.group == Group::Support)
        .expect("villager");
    let monk_line = LINES
        .iter()
        .position(|l| l.group == Group::Monk)
        .expect("monk");
    tree.maximum.insert(
        Leaf::Train(villager_line),
        if cap <= 16 {
            4
        } else if cap <= 25 {
            5
        } else {
            6
        },
    );
    tree.maximum.insert(Leaf::Train(monk_line), 5);
    // 5. No room for a Barracks: expand.
    let mut expanding = false;
    if !has_site(state, data, me, BuildingKind::Barracks, eco)
        && eco.projects(BuildingKind::TownCenter) == 0
        && !eco.has_request(Key::Root, tc)
    {
        expanding = true;
        tree.mul(tc, 3.0);
    }
    // 6. Little food: a Farm or Mill.
    if fi <= 200
        && !eco.has_request(Key::Root, Key::Food)
        && eco.projects(BuildingKind::Farm) == 0
        && eco.projects(BuildingKind::Mill) == 0
    {
        eco.request(Key::Root, Key::Food);
    }
    // 7. Few buildings: build more.
    let mine_count = ctx.count(me, 4);
    if mine_count < 10 {
        tree.mul(Key::Building, 2.0 - f64::from(mine_count) / 10.0);
    }
    // 8. Low income: resource buildings.
    if gi + fi < 1200 {
        tree.mul(Key::ResourceBuilding, 2.0 - f64::from(gi + fi) / 1200.0);
    }
    // 9. Little gold: a Mine.
    if gi <= 100
        && !eco.has_request(Key::Root, build(BuildingKind::Mine))
        && eco.projects(BuildingKind::Mine) == 0
    {
        eco.request(Key::Root, build(BuildingKind::Mine));
    }
    // 10. Mines weighted by the food share of the stock.
    if gi > 250 || fi > 250 {
        let total = f64::from(ctx.food + ctx.gold).max(1.0);
        tree.set(
            build(BuildingKind::Mine),
            256.0 * f64::from(ctx.food) / total,
        );
    }
    // 11. Early days: resource buildings.
    if state.round_number < 8 {
        tree.mul(
            Key::ResourceBuilding,
            1.05f64.powi(8 - state.round_number as i32),
        );
    }
    // 12. At the unit cap (not a fixed one, below 40): more income raises it.
    if ctx.at_unit_cap
        && cap < 40
        && !eco.has_request(Key::Root, Key::ResourceBuilding)
        && eco.projects(BuildingKind::Farm)
            + eco.projects(BuildingKind::Mill)
            + eco.projects(BuildingKind::Mine)
            == 0
    {
        eco.request(Key::Root, Key::ResourceBuilding);
        tree.mul(tc, 3.0);
    }
    // 13–14. Wonder victory, and the reserves for Wonders and Castles under way.
    let wonder_game = matches!(
        state.config.victory_condition,
        crate::state::VictoryCondition::Wonder { .. }
    );
    let cost = |k: BuildingKind| effective_cost(state, data, me, &CostKind::Build(k));
    if wonder_game
        && eco.projects(BuildingKind::Wonder) == 0
        && !eco.has_request(Key::Building, build(BuildingKind::Wonder))
        && has_site(state, data, me, BuildingKind::Wonder, eco)
    {
        let c = cost(BuildingKind::Wonder);
        if (gi > 300 && fi > 300) || (ctx.gold > c.gold && ctx.food > c.food) {
            eco.request(Key::Building, build(BuildingKind::Wonder));
        }
    }
    if eco.projects(BuildingKind::Wonder) > 0 {
        let c = cost(BuildingKind::Wonder);
        *reserve = Some(ResourceCost {
            food: c.food + 500,
            gold: c.gold + 500,
        });
    } else if eco.projects(BuildingKind::Castle) > 0 {
        let c = cost(BuildingKind::Castle);
        *reserve = Some(ResourceCost {
            food: c.food + 300,
            gold: c.gold + 300,
        });
    }
    // 15. Military and economic standing against the strongest enemy.
    let mut leader = (1u32, 1u32);
    for other in state.players.iter().map(|p| p.id).filter(|&o| o != me) {
        let s = compute_score(state, data, other);
        let (m, e) = (u32::from(s.military), u32::from(s.economy));
        if m + e > leader.0 + leader.1 {
            leader = (m.max(1), e.max(1));
        }
    }
    let own = compute_score(state, data, me);
    let mil = f64::from(own.military) / f64::from(leader.0);
    let eco_rel = f64::from(own.economy) / f64::from(leader.1);
    if mil > 0.0 && eco_rel / mil > 0.5 {
        if eco_rel > 0.0 && mil / eco_rel <= 0.5 {
            tree.mul(Key::Army, 1.3);
            tree.mul(Key::ArmyBuilding, 1.3);
        }
    } else {
        tree.mul(Key::ResourceBuilding, 1.3);
        tree.mul(Key::Group(Group::Support), 1.3);
    }
    // 16. Personality.
    if pers.aggression > 204 {
        tree.mul(Key::Army, 1.3);
        tree.mul(Key::ArmyBuilding, 1.3);
        tree.mul(Key::Group(Group::Support), 0.9);
        tree.mul(build(BuildingKind::Tower), 0.1);
    } else if pers.aggression < 102 {
        tree.mul(Key::ResourceBuilding, 1.4);
        tree.mul(Key::Group(Group::Support), 1.2);
        tree.mul(build(BuildingKind::Tower), 2.0);
    }
    // 17–18. Castles when rich, none when poor.
    if ((gi > 600 && fi > 600) || (ctx.gold > 2000 && ctx.food > 2000))
        && ctx.owned(BuildingKind::Castle) == 0
        && eco.projects(BuildingKind::Castle) == 0
        && eco.projects(BuildingKind::Wonder) == 0
        && !eco.has_request(Key::Building, build(BuildingKind::Wonder))
    {
        tree.mul(build(BuildingKind::Castle), 2.0);
    }
    if ctx.gold < 1200 && ctx.food < 1200 && gi < 350 && fi < 350 {
        tree.set(build(BuildingKind::Castle), 0.0);
    }
    // 19. Town Centers: when rich, or behind the leading enemy.
    let own_tcs = ctx.owned(BuildingKind::TownCenter) + eco.projects(BuildingKind::TownCenter);
    let leader_tcs = state
        .players
        .iter()
        .map(|p| p.id)
        .filter(|&o| o != me)
        .max_by_key(|o| compute_score(state, data, *o).total)
        .map_or(0, |o| {
            state
                .buildings
                .values()
                .filter(|b| b.owner == o && b.kind == BuildingKind::TownCenter)
                .count() as u32
        });
    if (ctx.gold > 1000 && ctx.food > 1200) || (own_tcs > 0 && own_tcs < leader_tcs) {
        tree.mul(tc, 2.0);
    }
    // 20. Enemy cavalry: spears.
    let spears = ctx.units_of(&["SPEARMEN", "PIKEMEN", "ELITE_PIKEMEN"]);
    let enemy_cav: u32 = state
        .players
        .iter()
        .map(|p| p.id)
        .filter(|o| !state.are_friendly(*o, me))
        .map(|o| ctx.count(o, 2))
        .sum();
    if spears < enemy_cav {
        tree.mul(Key::Group(Group::Infantry), 1.5);
        if let Some(i) = LINES.iter().position(|l| l.name == "Spearman") {
            tree.mul(Key::Leaf(Leaf::Train(i)), 2.0);
        }
        if ctx.owned(BuildingKind::Barracks) == 0 && eco.projects(BuildingKind::Barracks) == 0 {
            eco.request(Key::Building, build(BuildingKind::Barracks));
        }
    }
    // 21. No enemy building: no rams.
    let enemy_buildings = state
        .buildings
        .values()
        .any(|b| !state.are_friendly(b.owner, me));
    if !enemy_buildings {
        tree.set(Key::Rams, 0.0);
    }
    // 22. A white flag (destroyed Town Center) or Mill flag within 15 tiles of a villager not
    // in a project: rebuild it. The ROM walks its placeables in creation order and stops at
    // the first Mill request; this port takes the flags in tile order.
    let free: Vec<TilePos> = state
        .units
        .values()
        .filter(|u| u.owner == me && data.units[&u.kind].abilities.contains(Ability::Build))
        .filter(|u| !eco.in_project(u.id))
        .filter_map(|u| u.pos)
        .collect();
    let near = |f: TilePos| free.iter().any(|v| state.map.manhattan(*v, f) < 15);
    let mut flags: Vec<(TilePos, BuildingKind)> = state
        .map
        .white_flag_tiles
        .keys()
        .map(|t| (*t, BuildingKind::TownCenter))
        .chain(
            state
                .map
                .mill_flag_tiles
                .keys()
                .map(|t| (*t, BuildingKind::Mill)),
        )
        .collect();
    flags.sort();
    for (f, kind) in flags {
        let leaf = build(kind);
        if eco.projects(kind) > 0 || eco.has_request(Key::Root, leaf) || !near(f) {
            continue;
        }
        if kind == BuildingKind::TownCenter {
            if !expanding {
                eco.request(Key::Root, leaf);
            }
        } else {
            eco.request(Key::Root, leaf);
            return;
        }
    }
}

/// What a picked leaf costs now.
pub fn leaf_cost(state: &GameState, data: &GameData, player: PlayerId, leaf: Leaf) -> ResourceCost {
    match leaf {
        Leaf::Build(k) => effective_cost(state, data, player, &CostKind::Build(k)),
        Leaf::Research(i) => TechId::from_name(RESEARCH[i].0)
            .map(|t| effective_cost(state, data, player, &CostKind::Research(t)))
            .unwrap_or_default(),
        Leaf::Train(i) => line_kinds(i)
            .last()
            .and_then(|k| data.units.get(k))
            .map(|r| ResourceCost {
                food: r.cost_food,
                gold: r.cost_gold,
            })
            .unwrap_or_default(),
        Leaf::Hero | Leaf::Hire => ResourceCost::default(),
    }
}

pub fn line_kinds(i: usize) -> Vec<UnitKind> {
    LINES[i]
        .units
        .iter()
        .filter_map(|n| UnitKind::from_name(n))
        .collect()
}

/// The score of a research leaf (`FUN_02150aa8`).
pub fn research_score(i: usize, pers: &Personality, favourite: Option<Tag>) -> u32 {
    let (_, base, mult, tags) = RESEARCH[i];
    let likes: i32 = tags
        .iter()
        .map(|t| {
            if t.is_class() {
                if Some(*t) == favourite { 2 } else { 0 }
            } else {
                pers.likes[t.slot()] as i32
            }
        })
        .sum();
    (base + mult + likes).max(0) as u32
}

/// An own building that can train one of `kinds` now and is not used yet this turn.
pub fn train_site(
    state: &GameState,
    data: &GameData,
    player: PlayerId,
    kinds: &[UnitKind],
    used: &BTreeSet<BuildingId>,
) -> Option<(BuildingId, UnitKind)> {
    state
        .buildings
        .values()
        .filter(|b| b.owner == player && b.is_complete && !used.contains(&b.id))
        .find_map(|b| {
            let offer = training_offer(state, data, b);
            kinds
                .iter()
                .rev()
                .find(|k| offer.contains(k))
                .map(|k| (b.id, *k))
        })
}

/// The leaf requirement check (`FUN_02152fd4`), against what was picked this turn.
#[allow(clippy::too_many_arguments)]
fn leaf_ok(
    state: &GameState,
    data: &GameData,
    ctx: &Ctx,
    tree: &Tree,
    eco: &Economy,
    leaf: Leaf,
    picked: &[Leaf],
    used: &BTreeSet<BuildingId>,
) -> bool {
    let me = ctx.player;
    let p = state.player(me);
    let n_picked = picked.iter().filter(|l| **l == leaf).count() as u32;
    match leaf {
        Leaf::Build(kind) => {
            if data.buildings.get(&kind).is_none_or(|r| r.min_age > p.age) {
                return false;
            }
            let have = ctx.owned(kind) + eco.projects(kind) + n_picked;
            if let Some(max) = BUILDINGS
                .iter()
                .find(|b| b.kind == kind)
                .and_then(|b| b.maximum)
                && have >= max
            {
                return false;
            }
            has_site(state, data, me, kind, eco)
        }
        Leaf::Research(i) => {
            let Some(tech) = TechId::from_name(RESEARCH[i].0) else {
                return false;
            };
            picked.iter().all(|l| !matches!(l, Leaf::Research(_)))
                && state.buildings.values().any(|b| {
                    b.owner == me && b.is_complete && can_research(state, data, b, &tech).is_ok()
                })
        }
        Leaf::Train(i) => {
            if ctx.at_unit_cap {
                return false;
            }
            if let Some(req) = LINES[i].requires
                && !TechId::from_name(req).is_some_and(|t| p.researched_techs.contains(&t))
            {
                return false;
            }
            let kinds = line_kinds(i);
            if let Some(max) = tree.maximum.get(&leaf) {
                let have = kinds
                    .iter()
                    .map(|k| ctx.own_units.get(k).copied().unwrap_or(0))
                    .sum::<u32>();
                if have + n_picked >= *max {
                    return false;
                }
            }
            // A building trains once a turn: one per picked Train leaf.
            let mut used = used.clone();
            for _ in 0..=n_picked {
                match train_site(state, data, me, &kinds, &used) {
                    Some((b, _)) => {
                        used.insert(b);
                    }
                    None => return false,
                }
            }
            true
        }
        Leaf::Hero => {
            n_picked == 0
                && state.buildings.values().any(|b| {
                    b.owner == me
                        && b.kind == BuildingKind::Church
                        && b.is_complete
                        && training_offer(state, data, b)
                            .iter()
                            .any(|k| data.units[k].is_hero)
                })
        }
        Leaf::Hire => {
            n_picked == 0
                && !ctx.at_unit_cap
                && state.buildings.values().any(|b| {
                    b.owner == me
                        && b.kind == BuildingKind::Market
                        && b.is_complete
                        && !training_offer(state, data, b).is_empty()
                })
        }
    }
}

/// The turn's picks (`FUN_0214f3c4` / `FUN_0214f754` / `FUN_02154334`).
#[allow(clippy::too_many_arguments)]
pub fn pick_leaves(
    state: &GameState,
    data: &GameData,
    ctx: &Ctx,
    pers: &Personality,
    favourite: Option<Tag>,
    tree: &mut Tree,
    eco: &mut Economy,
    reserve: Option<ResourceCost>,
    prng: &mut PrngState,
) -> Vec<Leaf> {
    let me = ctx.player;
    let can_afford = affordable(state, me, reserve);
    let max_picks = if can_afford { 10 } else { 2 };
    // Blocked subtrees.
    let builds_queued = eco
        .projects
        .iter()
        .filter(|p| matches!(p.job, Job::Build { .. }))
        .count() as u32;
    if ctx.villagers <= builds_queued {
        tree.block(Key::Building);
    }
    if ctx.at_unit_cap {
        tree.block(Key::Army);
    }
    if state.player(me).pending_research.is_some() {
        tree.block(Key::Research);
    }
    let mut picked: Vec<Leaf> = Vec::new();
    let used = BTreeSet::new();
    // Leaves that failed their check are blocked for the rest of the turn.
    for _ in 0..max_picks {
        if !can_afford {
            let spent = picked
                .iter()
                .map(|l| leaf_cost(state, data, me, *l))
                .fold(0u32, |a, c| a + c.food + c.gold);
            if spent >= (ctx.gold_income + ctx.food_income) / 2 {
                break;
            }
        }
        let mut found = None;
        for _ in 0..64 {
            let root = tree.index[&Key::Root];
            tree.update_blocked(root);
            if tree.nodes[root].blocked {
                break;
            }
            let Some(leaf) = walk(tree, eco, ctx, pers, favourite, Key::Root, can_afford, prng)
            else {
                break;
            };
            if leaf_ok(state, data, ctx, tree, eco, leaf, &picked, &used) {
                found = Some(leaf);
                break;
            }
            tree.block(Key::Leaf(leaf));
        }
        match found {
            Some(l) => {
                if matches!(l, Leaf::Build(_))
                    && ctx.villagers
                        <= builds_queued
                            + picked
                                .iter()
                                .filter(|l| matches!(l, Leaf::Build(_)))
                                .count() as u32
                            + 1
                {
                    tree.block(Key::Building);
                }
                if matches!(l, Leaf::Research(_)) {
                    tree.block(Key::Research);
                }
                picked.push(l);
            }
            None => break,
        }
    }
    picked
}

/// One random walk from `at` to a leaf.
#[allow(clippy::too_many_arguments)]
fn walk(
    tree: &mut Tree,
    eco: &mut Economy,
    ctx: &Ctx,
    pers: &Personality,
    favourite: Option<Tag>,
    at: Key,
    can_afford: bool,
    prng: &mut PrngState,
) -> Option<Leaf> {
    if let Key::Leaf(l) = at {
        return Some(l);
    }
    // Forced requests at this node come first.
    if let Some(pos) = eco
        .requests
        .iter()
        .position(|(n, target)| *n == at && !tree.is_blocked(*target))
    {
        let (_, target) = eco.requests.remove(pos);
        return walk(tree, eco, ctx, pers, favourite, target, can_afford, prng);
    }
    let next = match at {
        Key::Root if !can_afford => {
            if tree.is_blocked(Key::Army) {
                return None;
            }
            Key::Army
        }
        Key::Food => {
            let farm = Key::Leaf(Leaf::Build(BuildingKind::Farm));
            if tree.is_blocked(farm) {
                Key::Leaf(Leaf::Build(BuildingKind::Mill))
            } else {
                farm
            }
        }
        Key::Research => {
            let options: Vec<(usize, u32)> = (0..RESEARCH.len())
                .filter(|i| !tree.is_blocked(Key::Leaf(Leaf::Research(*i))))
                .map(|i| (i, research_score(i, pers, favourite)))
                .filter(|(_, s)| *s > 0)
                .collect();
            if options.is_empty() {
                tree.block(Key::Research);
                return None;
            }
            let weights: Vec<u32> = options.iter().map(|o| o.1).collect();
            Key::Leaf(Leaf::Research(options[prng.pick_weighted(&weights)].0))
        }
        _ => {
            let i = *tree.index.get(&at)?;
            let children = tree.nodes[i].children.clone();
            let mut options = Vec::new();
            for c in children {
                let n = &tree.nodes[c];
                if n.blocked {
                    continue;
                }
                let mut v = (n.w * 100.0 / 256.0).floor() as u32;
                // ×4 for an empty Monk or Siege group (`FUN_02154d80`).
                let none_owned = match n.key {
                    Key::Group(Group::Monk) => !ctx.own_units.keys().any(|k| {
                        LINES
                            .iter()
                            .any(|l| l.group == Group::Monk && l.units.contains(&k.as_str()))
                    }),
                    Key::Group(Group::Siege) => ctx.count(ctx.player, 3) == 0,
                    _ => false,
                };
                if none_owned {
                    v *= 4;
                }
                if v > 0 {
                    options.push((n.key, v));
                }
            }
            if options.is_empty() {
                tree.nodes[i].blocked = true;
                return None;
            }
            let weights: Vec<u32> = options.iter().map(|o| o.1).collect();
            options[prng.pick_weighted(&weights)].0
        }
    };
    walk(tree, eco, ctx, pers, favourite, next, can_afford, prng)
}

/// The research command for a picked leaf: at the first own building that can research it.
pub fn research_command(
    state: &GameState,
    data: &GameData,
    player: PlayerId,
    i: usize,
) -> Option<Command> {
    let tech = TechId::from_name(RESEARCH[i].0)?;
    state
        .buildings
        .values()
        .filter(|b| b.owner == player && b.is_complete)
        .find(|b| can_research(state, data, b, &tech).is_ok())
        .map(|b| Command::StartResearch {
            building_id: b.id,
            tech_id: tech,
        })
}

/// The favourite class's tag (`FUN_02171608`).
pub fn favourite_tag(slot: Option<usize>) -> Option<Tag> {
    match slot {
        Some(5) => Some(Tag::Infantry),
        Some(6) => Some(Tag::Ranged),
        Some(7) => Some(Tag::Cavalry),
        Some(8) => Some(Tag::Siege),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{AiPersonality, Difficulty};

    #[test]
    fn setting_a_weight_keeps_the_group_sum() {
        let ctx = Ctx {
            player: PlayerId(0),
            food: 0,
            gold: 0,
            food_income: 0,
            gold_income: 0,
            counts: BTreeMap::new(),
            own: BTreeMap::new(),
            own_units: BTreeMap::new(),
            villagers: 0,
            at_unit_cap: false,
        };
        let pers =
            super::super::data::personality(AiPersonality::DsAttila, Difficulty::Hard).unwrap();
        let mut t = Tree::new(&ctx, &pers, None);
        let sum = |t: &Tree| t.w(Key::Army) + t.w(Key::Building) + t.w(Key::Research);
        assert!((sum(&t) - 256.0).abs() < 1e-6);
        t.mul(Key::Army, 1.3);
        assert!((t.w(Key::Army) - 102.4 * 1.3).abs() < 1e-6);
        assert!((sum(&t) - 256.0).abs() < 1e-6);
        t.set(Key::Research, 0.0);
        assert_eq!(t.w(Key::Research), 0.0);
        assert!((sum(&t) - 256.0).abs() < 1e-6);
    }

    #[test]
    fn research_scores_follow_the_personality() {
        let attila =
            super::super::data::personality(AiPersonality::DsAttila, Difficulty::Easy).unwrap();
        let turtle =
            super::super::data::personality(AiPersonality::DsTurtle, Difficulty::Easy).unwrap();
        let idx = |id: &str| RESEARCH.iter().position(|r| r.0 == id).unwrap();
        // Sappers (Aggressive): base 3 + 1 + like 5 for Attila, 1 for Turtle.
        assert_eq!(research_score(idx("SAPPERS"), &attila, None), 9);
        assert_eq!(research_score(idx("SAPPERS"), &turtle, None), 5);
        // Murder Holes (Defensive) the other way round.
        assert_eq!(research_score(idx("MURDER_HOLES"), &attila, None), 5);
        assert_eq!(research_score(idx("MURDER_HOLES"), &turtle, None), 9);
        // A class tag counts only for the favourite class.
        assert_eq!(research_score(idx("FLETCHING"), &attila, None), 3);
        assert_eq!(
            research_score(idx("FLETCHING"), &attila, Some(Tag::Ranged)),
            5
        );
    }

    #[test]
    fn every_table_entry_names_real_content() {
        for (id, ..) in RESEARCH {
            assert!(TechId::from_name(id).is_some(), "{id}");
        }
        for line in LINES {
            for u in line.units {
                assert!(UnitKind::from_name(u).is_some(), "{u}");
            }
            if let Some(r) = line.requires {
                assert!(TechId::from_name(r).is_some(), "{r}");
            }
        }
    }
}
