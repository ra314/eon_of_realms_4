# Age of Empires: The Age of Kings — PC Clone
## Architecture Document
**Version:** 1.52 | **Status:** Complete; revised as implementation finds gaps

**Companion documents:** `REQUIREMENTS.md` v1.19, `BACKGROUND.md`

---

## Table of Contents

1. [Guiding Principles](#1-guiding-principles)
2. [Crate Structure](#2-crate-structure)
3. [Module Layout](#3-module-layout)
4. [Data Layer](#4-data-layer)
5. [State Model](#5-state-model)
6. [Command Pipeline](#6-command-pipeline)
7. [Modifier Stack](#7-modifier-stack)
8. [Systems — Pure Functions](#8-systems--pure-functions)
9. [Event System](#9-event-system)
10. [Serialization & Save Model](#10-serialization--save-model)
11. [Replay System](#11-replay-system)
12. [Networking](#12-networking)
13. [GDExtension Boundary](#13-gdextension-boundary)
14. [AI Module](#14-ai-module)
15. [PRNG](#15-prng)
16. [Performance Contracts](#16-performance-contracts)
17. [Out of Scope](#17-out-of-scope)
18. [Remaining Type Definitions](#18-remaining-type-definitions)
19. [Building Construction & Capture](#19-building-construction--capture)
20. [Wonder Victory Condition](#20-wonder-victory-condition)
21. [Scoring](#21-scoring)
22. [Campaign System](#22-campaign-system)
23. [Map Loading](#23-map-loading)
24. [Data File Format](#24-data-file-format)
25. [Testing Strategy](#25-testing-strategy)

---

## 1. Guiding Principles

**Stats in data, kinds in code.** Terrain costs, unit stats, abilities, tech effects, hero powers, building rosters, civ bonuses — all are data records loaded at startup, so a balance change is a data edit. The kinds themselves (units, techs, civs, terrain, buildings) are enums (§4.2): the game fixes them, the compiler checks every name, and lookups are cheap. A new kind is an enum variant plus its record. Rules still dispatch on record fields and flags (`TerrainSpecial`, `Ability`, `TechEffect`) wherever they can, not on particular kinds.

**Single modifier stack.** All stat and resource mutations share one `ModifierSource` enum and one set of composition functions. The query surfaces live in `modifier/`: `effective_atk` / `effective_def` / `effective_range` (combat stats, built from `atk_modifiers` / `def_modifiers`) and `effective_cost` (every price). `calculate_turn_income` (§8.5) reads tech and civ income terms the same way. No other code adds a percentage or a cost term.

**Pure functions over state.** Combat, pathfinding, income, and cost computation take `&GameState` + `&GameData` and return results. They never mutate state.

**Single mutation path.** All state changes go through `apply_command` (or its undoable twin, §6.3b). Nothing outside `mutation/` may write to `GameState`, and inside it units, buildings, the tile grids and map features are written only through `GameState`'s recording accessors.

**Determinism.** No floating-point arithmetic in game logic, except the float32 effective-stat step (§7.2), which reproduces the original exactly and uses only deterministic IEEE-754 operations. The PRNG state is part of `GameState`. Same initial state + same command sequence = byte-identical result on any machine. Every map or set in serialized state is a `BTreeMap`/`BTreeSet`.

**Single serialization path.** `GameState` is the format for single-player saves, multiplayer auto-saves, and replay seed states.

**Backend/frontend separation.** `aok-engine` has no Godot dependency. Only `aok-gdext` calls Godot APIs. Data crosses the boundary as JSON text, bincode bytes (saves, snapshots) or primitives (§13).

---

## 2. Crate Structure

```
workspace/
├── project.godot       # the Godot project (frontend); res:// is the repository root
├── aok.gdextension     # loads aok-gdext from target/debug or target/release
├── Assets/             # art, fonts and sound
├── Maps/               # map files, JSON (§23.1)
├── frontend/           # Godot scenes and GDScript: menu, map view, HUD (§13.3)
├── aok-engine/         # Pure Rust game logic library (no Godot deps)
│   └── data/           # static game data, one RON file per table (§24)
├── aok-gdext/          # GDExtension bridge (depends on aok-engine + godot-rust)
├── aok-sim/            # headless AI-vs-AI runner, a library and a binary (§14.9)
├── aok-claude/         # Claude seats: text views, orders, the MCP server (§14.13)
└── tools/
    ├── csv_to_ron.py   # one-off bootstrap of data/ from the ROM CSVs (§24); not part of the build
    └── autotile.py     # builds frontend/tiles/autotile.json from the terrain atlas
```

Before pushing, run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets` and `cargo test --workspace`; there is no hosted CI.

`aok-engine` is a library crate. All game tests live here and run without Godot.

`aok-sim` plays AI-vs-AI matches without Godot, for AI regression checks, map fairness and weight tuning (§14.9).

`aok-claude` lets Claude Code play a seat (§14.13): the game links it to serve the seat, and its binary is the MCP server Claude Code starts.

`aok-gdext` is binding glue only: the Godot-visible `GameEngine` class and the JSON views the frontend draws from (§13). No game logic. Its pure-Rust half (`frontend.rs`) is tested under `cargo test` without Godot.

Folders without Godot content carry a `.gdignore`; `aok-gdext/build.rs` writes one into Cargo's target directory.

---

## 3. Module Layout

```
aok-engine/src/
├── data/
│   ├── mod.rs            # Age, AgeSet, ExperimentFlags, ResourceCost; MapId (a string ID)
│   ├── ids.rs            # the content enums UnitKind, TechId, CivId, TerrainType
│   ├── flags.rs          # Flag trait and FlagSet<F>: enum sets written in RON as lists
│   ├── terrain.rs        # TerrainRecord, TerrainSpecial
│   ├── unit.rs           # UnitRecord, UnitType, UnitCategory, Ability
│   ├── building.rs       # BuildingRecord, BuildingKind, BuildingCategory, MarketPool
│   ├── tech.rs           # TechRecord, TechEffect, target predicates, MatchupRecord
│   ├── civ.rs            # CivRecord, HeroAgeStat, CostModifierEntry, ResourceBonus
│   ├── hero_power.rs     # HeroPowerRecord, PowerCondition, PowerEffect, PowerScope
│   ├── age.rs            # AgeAdvanceRecord
│   ├── map.rs            # MapFile, TilePos: the JSON maps in Maps/ (§23)
│   ├── random.rs         # RuinTable, EventTable
│   ├── score.rs          # ScoreWeights
│   ├── map_gen.rs        # procedural MapFile generation (§23.3)
│   └── registry.rs       # GameData — the single owned collection of all records
├── prng.rs               # PrngState: the game PRNG (§15)
├── state/
│   ├── mod.rs            # UnitId, BuildingId, PlayerId, TeamId, AttackTarget
│   ├── game_state.rs     # GameState (root), MatchConfig, PlayerConfig, WonderTimer
│   ├── journal.rs        # Journal, Change: the undo journal (§6.3b)
│   ├── player_state.rs   # PlayerState: resources, age, techs, unit cap
│   ├── map_state.rs      # MapState: 2D grid of TileState
│   ├── unit_state.rs     # UnitInstance: id, kind, owner, hp, pos, ribbons, status
│   └── building_state.rs # BuildingInstance, MarketOffer
├── modifier/
│   ├── mod.rs
│   ├── source.rs         # ModifierSource enum
│   ├── stack.rs          # apply_pct(), atk_modifiers(), def_modifiers(), effective_atk/def/range()
│   └── cost.rs           # CostKind, effective_cost(), repair_cost()
├── systems/
│   ├── mod.rs            # visible_to(), target helpers (distances: MapState::manhattan etc.)
│   ├── movement.rs       # tile_move_cost(), effective_speed(), reachable_tiles(), find_path(),
│   │                     # check_path(), walk_path()
│   ├── vision.rs         # sight_tiles(), unit_sight(), recompute_visibility()
│   ├── combat.rs         # can_attack(), can_target(), resolve_battle(), preview_battle()
│   ├── income.rs         # calculate_turn_income(), unit_cap()
│   ├── research.rs       # can_research(), can_advance(), promotions()
│   ├── hero.rs           # precompute_hero_context(), power_condition_met(), can_activate()
│   ├── monk.rs           # can_heal(), convert_chance(), can_convert(), relic checks, can_merge()
│   ├── ruin.rs           # resolve_ruin()
│   ├── building.rs       # placement_valid(), training_offer(), refresh_market_offer()
│   └── scoring.rs        # compute_score()
├── ai/                   # the AI (§14): reads state, never writes it; see §14.1
├── command/
│   └── mod.rs            # Command enum, RelicSource, CommandError
├── query/
│   └── mod.rs            # legal_commands(), attack_targets(), build_positions(), hero_powers(),
│                         # train_options(): read-only, each answer checked by validate_command()
├── mutation/
│   ├── mod.rs            # validate_command(), apply_command() — the single state mutation entry point
│   ├── commands.rs       # per-command check() (pure, shared with validate) and apply()
│   ├── turn.rs           # start_of_turn(), end_turn()
│   ├── setup.rs          # setup_match()
│   ├── undo.rs           # apply_command_undoable(), undo(), Undo (§6.3b)
│   ├── world.rs          # deaths, destruction, deactivate_dependents(), visibility, elimination
│   ├── economy.rs        # construction, capture_dependents(), research, Market refresh
│   └── units.rs          # activate_power(), convert(), merge()
├── events/
│   └── mod.rs            # GameEvent, AudioEvent, MessageLogEntry, MessageKind, RuinOutcome
├── replay/
│   └── mod.rs            # ActionEntry, ActionLog, GameSession (§6.3a), replay_to()
├── net/
│   └── mod.rs            # ClientMessage, ServerMessage, MatchServer, MatchClient, state_hash()
└── serial/
    └── mod.rs            # encode() / decode(): bincode with FORMAT_VERSION in front

aok-gdext/src/
├── lib.rs                # GameEngine: Godot class registration, JSON in and out,
│                         # GameEvent → Godot signal dispatch
└── frontend.rs           # Frontend: views for one viewer, per-selection actions (each with its
                          # Command), message text; no Godot types

frontend/
├── session.gd            # autoload: the GameEngine, JSON parsing, saves, scene changes
├── art.gd, ui.gd         # sprite lookup and player colours; widget styling
├── menu/                 # match setup
├── game/                 # game.gd (input, hotseat hand-off), terrain_layer.gd (autotiling),
│                         # board.gd (features, buildings, highlights), unit_node.gd, fog_layer.gd,
│                         # camera.gd, hud.gd
├── tiles/autotile.json   # generated by tools/autotile.py
└── dev/autoplay.gd       # command-line driver for screenshots and smoke tests
```

---

## 4. Data Layer

### 4.1 GameData

`GameData` owns all static game records. Built once at startup from RON files (§24), validated, then passed as `&GameData` to every system function. Immutable after load.

```rust
pub struct GameData {
    pub terrain:      BTreeMap<TerrainType, TerrainRecord>,
    pub units:        BTreeMap<UnitKind, UnitRecord>,
    pub buildings:    BTreeMap<BuildingKind, BuildingRecord>,
    pub techs:        BTreeMap<TechId, TechRecord>,
    pub civs:         BTreeMap<CivId, CivRecord>,
    pub hero_powers:  BTreeMap<CivId, Vec<HeroPowerRecord>>,  // index = power slot (0..3)
    pub matchups:     Vec<MatchupRecord>,                     // REQUIREMENTS.md §9.5 table
    pub age_advance:  [AgeAdvanceRecord; 3],                  // Dark→Feudal, Feudal→Castle, Castle→Imperial
    pub ruins:        RuinTable,                              // outcome weights, rewards, follower per age (§8.11)
    pub events:       EventTable,                             // chance, first round, the ten events
    pub market_pools: [MarketPool; 4],                        // indexed by Age; REQUIREMENTS.md §5.9 (§8.10)
    pub score:        ScoreWeights,                           // REQUIREMENTS.md §13.4 (§21)
}

impl GameData {
    pub fn load(experiments: ExperimentFlags) -> Result<GameData, LoadError>  // embedded files
    pub fn from_sources(src: &DataSources, experiments: ExperimentFlags) -> Result<GameData, LoadError>
    pub fn load_test() -> GameData  // production data, no experiments; panics on error
}
```

**IDs.** Units, techs, civs, terrain and buildings are closed enums (`UnitKind::Knights`, `TechId`, `CivId`, `TerrainType`, `BuildingKind`): the game fixes them, so the compiler checks every name and a lookup is an integer comparison. Their stats stay in the RON records, keyed by the enums. `UnitKind`, `TechId`, `CivId` and `TerrainType` (`data/ids.rs`) are written by their data names (`"KNIGHTS"`) in RON, map files, saves and the frontend's JSON, and their variants are declared in name order, so sorting by enum and by name agree; an unknown name is a parse error. Maps are an open set: `MapId` is a string ID. Flag sets (`AgeSet`, `AbilitySet`, terrain flags, building categories, `ExperimentFlags`) are `FlagSet<F>`: a `u32` mask over an enum, written in RON as a list.

**Validation at load** (`LoadError::Invalid` lists every problem found): duplicate keys; every referenced unit, building, tech and civ exists (promotions, rosters, tech effects, civ heroes and special units, cost modifiers, hero-power targets, Market pools, ruin followers, events); roster and Market-pool units are available in that age; every `locked` unit gets at least 2 unlock points and no unlocked unit gets any; heroes keep stats and costs in `civs.ron`; `convert_rate` / `heal_amount` are set exactly for CONVERT / HEAL units; every civ has 1–4 hero powers and stats for every age; the three age-advance records are Dark, Feudal, Castle in order; ruin outcomes and events are distinct; and no unit or building can cost below 0 after its civ delta and every tech reduction (§7.4).

### 4.2 Key Record Definitions

**TerrainRecord** — terrain data per REQUIREMENTS.md §4.2:

```rust
pub struct TerrainRecord {
    pub kind:              TerrainType,
    pub speed_cost:        Option<u8>,  // None: no land unit may enter (OCEAN, RIVER, CHASM)
    pub sight_cost:        u8,
    pub defense_boost:     i8,   // percentage points (OCEAN stores −1)
    pub range_boost:       i8,   // may be negative
    pub sight_boost:       u8,
    pub terrain_id:        u8,   // rendering hint
    pub buildings_allowed: FlagSet<BuildingCategory>,  // Farm, Mine, Castle, Other
    pub special:           FlagSet<TerrainSpecial>,
}

pub enum TerrainSpecial {
    NavalOnly,
    SiegeBlocked,
    CavalryBlocked,
    PlainsChargeBonus,  // gate for PLAINS_CHARGE
    DesertChargeBonus,  // gate for DESERT_CHARGE
    WoodsmanBonus,      // gate for WOODSMAN; checked on the defending unit's tile
    Rough,              // SCOUT units' move cost here is 2 (replaces speed_cost)
    Impassable,         // no unit may enter (e.g. CHASM)
}
```

**UnitRecord** — unit data per REQUIREMENTS.md §7.3 and §7.5:

```rust
pub struct UnitRecord {
    pub kind:         UnitKind,
    pub ages:         AgeSet, // ages the unit is available in; drives promotion (§8.7)
    pub speed:        u8,
    pub attack_range: u8,    // fixed base range; never derived at runtime
    pub attack_stat:  u32,   // 0 for heroes (age-dependent; see CivRecord)
    pub defense_stat: u32,   // 0 for heroes (age-dependent; see CivRecord)
    pub cost_food:    u32,
    pub cost_gold:    u32,
    pub sight:        u8,    // default 7; Scout Cavalry 10; naval: see REQUIREMENTS §17.2
    pub unit_type:    UnitType,      // Inf, Rgd, Cav, Siege: combat category for §7.3
    pub abilities:    AbilitySet,
    pub promoted_unit:Option<UnitKind>,
    pub category:     UnitCategory,  // Infantry, Cavalry, Ranged, Siege, Naval, Villager, Monk
    pub combat_unit:  bool,          // ROM CombatUnit; false for Villager, Monk, Elite Monk (§7.2)
    pub convert_rate: u8,            // base conversion %: Monk 20, Elite Monk 40, else 0
    pub heal_amount:  u8,            // HP per heal: Monk 20, Elite Monk 30, else 0
    pub unconvertible:bool,          // heroes, Monks, mercenaries, civ specials
    pub locked:       bool,          // needs 2 unlock points from techs (TechEffect::UnlockUnit)
    pub is_mercenary: bool,
    pub is_hero:      bool,
    pub bonus_unit:   bool,          // the eight bonus units: trainable only with MatchConfig.bonus_units (REQUIREMENTS.md §18 #21)
    pub civ_exclusive:Option<CivId>,
    pub experiment:   Option<Experiment>,  // e.g. Some(NAVAL); omitted in RON when None (§4.3)
}
```

All units share a single fixed max HP:

```rust
pub const MAX_HP: u32 = 100;
```

There is no `required_tech` field; a `locked` unit is trainable once its researched `UnlockUnit` effects give it 2 points.

`AgeSet` is a `FlagSet<Age>`. `UnitType` is separate from `UnitCategory` because Villagers and Monks fight as `Inf` (REQUIREMENTS.md §7.1). Tech effects and civ cost deltas that the ROM aims at a "category" (`cat=INF` in `techs.csv`) target a `UnitType`, so they include Villagers, Monks and the INF heroes (REQUIREMENTS.md §19 #16). `UnitCategory` says what a unit is (Villager, Monk, Naval, …) for rules that name those.

**BuildingRecord** — building data per REQUIREMENTS.md §5.1 and §5.2:

```rust
pub struct BuildingRecord {
    pub kind:              BuildingKind,
    pub min_age:           Age,
    pub is_town_building:  bool,
    pub food_income:       u32,
    pub gold_income:       u32,
    pub defense_boost:     u8,     // % DEF for occupying unit
    pub defense_stat:      u32,
    pub cost_food:         u32,
    pub cost_gold:         u32,
    pub sight:             u8,     // per building, REQUIREMENTS.md §5.2
    pub military_score:    u8,     // Military score points: Castle 2; Barracks, Archery Range, Stable,
                                   // Siege Workshop, Blacksmith 1; else 0 (REQUIREMENTS.md §13.4)
    pub garrison_atk_pct:  u8,     // Tower 25, Castle 25, TC 10, else 0; read only when
                                   // MatchConfig.garrison_bonus (DIVERGENCE §18 #17; ROM value 0)
    pub garrison_range_bonus: u8,  // Tower 1, Castle 1, else 0 (ROM attack_range_bonus); same flag
    pub attack_stat:       u32,    // Tower 100, Castle 150, TC 75, else 0; read only when
                                   // MatchConfig.building_attacks (DIVERGENCE §18 #27; no ROM value)
    pub attack_range:      u8,     // ROM attack_range: 3 for Tower, Castle, TC; same flag
    pub footprint:         u8,     // 1 = 1×1, 2 = 2×2
    pub building_category: Option<BuildingCategory>,  // terrain flag needed: Farm, Mine, Castle or Other;
                                                      // None: no terrain check (Mill, Tower)
    /// Units trainable in each age (REQUIREMENTS.md §5.2a). Not cumulative: each age lists its full set.
    /// Includes bonus and tech-locked units; training offers filter them.
    pub unit_roster:       BTreeMap<Age, Vec<UnitKind>>,
    pub experiment:        Option<Experiment>,
}
```

Exceptions: the Castle's offer comes from `castle_training_offer` (§8.9), the Church's from `church_training_offer` (§8.9) and the Market's from `refresh_market_offer` (§8.10).

**TechRecord:**

```rust
pub struct TechRecord {
    pub id:         TechId,
    pub building:   BuildingKind,
    pub cost_food:  u32,
    pub cost_gold:  u32,
    pub min_age:    Age,
    pub economy:    bool,          // Economy vs Military score (REQUIREMENTS.md §13.4); ROM flag ba9a6bfe
    pub effects:    Vec<TechEffect>,
    pub experiment: Option<Experiment>,
}

/// Deltas are signed: negative is a discount.
pub enum TechEffect {
    UnitStatPct       { target: UnitTargetPredicate, stat: StatKind, pct: i32 },
    BuildingDefPct    { target: BuildingTargetPredicate, pct: i32 },
    AtkVsBuildingsPct { target: UnitTargetPredicate, pct: i32 },  // FLAMING_ARROWS, SAPPERS (§7.3)
    MatchupOverride   { attacker: UnitTargetPredicate, target: MatchupTarget, pct: i32 },  // naval only (§7.3)
    IncomePct         { target: IncomeTarget, pct: i32 },
    CostFlat          { target: CostTarget, food_delta: i32, gold_delta: i32 },
    MarketSurchargeDelta { gold: i32 },  // MERCHANTS: −25
    TradeRateImprovement,
    SightBonus        { target: SightTarget, delta: u8 },
    MoveBonus         { target: UnitTargetPredicate, delta: u8 },  // LEATHER_SOLES
    UnlockUnit        { unit: UnitKind, points: u8 },  // 2 = full unlock, 1 = half
    Spies,            // handled by vision system (§8.2)
}

/// Heal and Convert are % of the unit's base heal_amount / convert_rate.
pub enum StatKind { Atk, Def, Heal, Convert }

pub enum UnitTargetPredicate {
    All,
    Type    (UnitType),
    AgeType { age: Age, unit_type: UnitType },  // "Age 2 Infantry": applies only while the player is in `age`
    Kinds   (Vec<UnitKind>),
}

/// What an attack is aimed at, for type-advantage and "vs buildings" modifiers.
pub enum MatchupTarget {
    Type      (UnitType),
    AnyBuilding,
    Buildings (Vec<BuildingKind>),
}

pub struct MatchupRecord {
    pub attacker: UnitType,
    pub target:   MatchupTarget,
    pub pct:      i32,
}

pub enum IncomeTarget { AllFood, AllGold, Building(BuildingKind), Relics }

pub enum SightTarget { Units(UnitTargetPredicate), Building(BuildingKind) }

pub enum CostTarget {
    Type      (UnitType),
    Unit      (UnitKind),
    Buildings (Vec<BuildingKind>),  // WHEELBARROW, HAND_CART, TREAD_CRANE (REQUIREMENTS.md §6.4)
}

pub enum BuildingTargetPredicate {
    Kind (BuildingKind),
    All,
}
```

System code never matches on `TechId`; it dispatches on `TechEffect` variants.

**HeroPowerRecord:**

```rust
pub struct HeroPowerRecord {
    pub name:      String,  // e.g. "Inspiration"
    pub condition: PowerCondition,
    pub effects:   Vec<PowerEffect>,
    pub scope:     PowerScope,
}

pub enum PowerCondition {
    Always,
    HasVisibleEnemies,
    HasAdjOrDiagEnemies,      // enemy in the 8 immediately surrounding tiles
    HasAdjacentOwn,    // own unit in the 4 cardinal tiles
    HasAdjDiagOwn,     // own unit in the 8 immediately surrounding tiles
    HasVisibleOwnRanged,
    IsOnTownCenter,
    HasVisibleOwn,
}

pub enum PowerEffect {
    HpDelta                   { amount: i32 },
    AtkPct                    { pct: i32 },
    DefPct                    { pct: i32 },
    MoveDelta                 { delta: i32 },
    RangeDelta                { delta: i32 },
    ResourceDelta             { food: i32, gold: i32 },
    PurchaseCostDelta         { food: i32, gold: i32 },  // units, buildings and repairs; negative = discount
    ResearchCostDelta         { food: i32, gold: i32 },  // negative = discount
    AtkVsPct                  { target: MatchupTarget, pct: i32 },  // e.g. Pillage: Buildings([MILL, MINE, FARM])
}

pub enum PowerScope {
    SelfOnly,
    SelfAndCardinalAdjOwn,
    CardinalAdjOwn,
    AllOwn,
    VisibleOwn,       // hero excluded
    VisibleOwnRanged, // Rgd unit_type; hero excluded
    AdjDiagOwn,   // own units in the 8 surrounding tiles, hero excluded
    AdjOrDiagEnemy,    // 8 immediately surrounding enemies
    VisibleEnemy,
}
```

"Own" means same owner, not same team (REQUIREMENTS.md §1.3). `CardinalAdjOwn` excludes the hero; `SelfAndCardinalAdjOwn` and `AllOwn` include it.

`MarketPool` (REQUIREMENTS.md §5.9):

```rust
pub struct MarketPool {
    pub regular:            Vec<UnitKind>,
    pub mercenary:          Vec<UnitKind>,
    pub mercenary_chance:   u8,  // % per draw: 0 Feudal, 25 Castle and Imperial
}
```

### 4.3 Experiment Flags

Units, buildings and techs carry `experiment: Option<Experiment>`. When an experiment flag (currently only `NAVAL`) is off, its records are filtered out of `GameData` at load, and roster entries naming a filtered unit are dropped. System code has no runtime flag checks. No naval records exist yet; they are written with the naval work (REQUIREMENTS.md §17).

---

## 5. State Model

### 5.1 GameState

`GameState` is the root of all mutable match state and is fully `Serialize + Deserialize`. Every field that affects resolution lives here. `ActionLog` is not a field; `GameSession` (§6.3a) and `SaveFile` (§10.3) hold it alongside `GameState`.

```rust
pub struct GameState {
    pub config:           MatchConfig,
    pub prng:             PrngState,    // game PRNG; see §15
    pub round_number:     u32,          // starts at 1; incremented in EndTurn when active_player wraps
    pub active_player:    PlayerId,
    pub players:          Vec<PlayerState>,  // indexed by PlayerId; one per player_configs entry
    pub map:              MapState,
    pub units:            BTreeMap<UnitId, UnitInstance>,
    pub buildings:        BTreeMap<BuildingId, BuildingInstance>,
    pub next_unit_id:     u32,          // monotonic; advanced by alloc_unit_id()
    pub next_building_id: u32,          // monotonic; advanced by alloc_building_id()
    pub wonder_timers:    BTreeMap<PlayerId, WonderTimer>,
    pub message_log:      Vec<MessageLogEntry>,
    pub visibility:       BTreeMap<TeamId, VisibilityMap>,  // per team; serialized and hashed (§18.3)
}
```

Transient hero-power effects live as `StatMod`s on the affected units (§5.3, §8.4).

`GameState::new(config, &map, &data)` builds the state before setup places anything (`setup_match`, §6.1): one `PlayerState` per `PlayerConfig` with 1500 food and gold, the map's terrain and features, all-Blackmap visibility per team, no units or buildings, and the PRNG seeded from `config.seed`. It rejects 0 or more than 4 players, unknown civs and maps with fewer starting positions than players.

**ID allocation.** `next_unit_id` and `next_building_id` are the only source of new IDs. Both start at 1; 0 is a sentinel.

```rust
pub fn alloc_unit_id(state: &mut GameState) -> UnitId {
    let id = UnitId(state.next_unit_id);
    state.next_unit_id += 1;
    id
}
// alloc_building_id is analogous
```

`MatchConfig` holds immutable setup parameters: player count, starting age, map seed, victory condition, experiment flags, civ assignments, difficulty, and boolean toggles for fog/blackmap/heroes/random events/civ specials/bonus units/garrison bonus.

### 5.2 PlayerState

```rust
pub struct PlayerState {
    pub id:                 PlayerId,
    pub civ:                CivId,
    pub age:                Age,
    pub food:               u32,
    pub gold:               u32,
    pub researched_techs:   BTreeSet<TechId>,
    pub unit_cap:           u32,            // cached; recomputed on income events
    pub turn_cost_mods:     Vec<TurnCostMod>,  // hero-power cost deltas; cleared by EndTurn (§7.4)
    pub pending_research:   Option<PendingResearch>,  // one tech or age advance at a time (§8.6)
    pub omen_pct:           i32,  // random-event omen: 0, +5 or −5; cleared at the player's StartOfTurn (§6.4)
    pub defeated_round:     Option<u32>,  // round of elimination or defeat; None while in the game (§18.1)
    pub is_ai:              bool,
    // Score inputs and results (REQUIREMENTS.md §13.4, §21)
    pub damage_to_units:     u32,  // cumulative HP dealt to units, strikes and counters
    pub damage_to_buildings: u32,  // cumulative HP dealt to buildings
    pub turn_income:         u32,  // set at income; + random resource events and pickups this turn
    pub ruins_explored:      u8,
    pub score:               Score,       // latest
    pub score_history:       Vec<ScoreRecord>,  // one per update, for the score graph
}
```

### 5.3 UnitInstance

```rust
pub struct UnitInstance {
    pub id:                   UnitId,
    pub kind:                 UnitKind,
    pub owner:                PlayerId,
    pub hp:                   u32,              // 0..=100
    pub pos:                  Option<TilePos>,  // None when embarked
    pub age_bits:             AgeSet,           // union of `ages` of every form this unit has had (§8.7)
    pub battles_entered:      u8,
    pub has_moved:            bool,
    pub has_acted:            bool,
    pub move_points:          u32,              // left this turn; refilled at StartOfTurn and by move powers
    pub is_newly_trained:     bool,             // cleared, with +50 HP, at the owner's next StartOfTurn
    pub carried_relic:        bool,
    pub transport_passengers: Vec<UnitId>,
    pub embarked_in:          Option<UnitId>,
    pub stat_mod:             Option<StatMod>,  // at most one; a new power replaces it
}

/// Hero-power modifier. Attached at activation, removed by EndTurn (§6.4).
/// Values are assigned, not added.
pub struct StatMod {
    pub atk_pct:     i32,
    pub def_pct:     i32,
    pub move_delta:  i32,
    pub range_delta: i32,
    pub vs:          Option<MatchupTarget>,  // atk_pct applies only against this target
    pub hero:        UnitId,                 // the hero and power that set it, for the breakdown
    pub power_index: u8,
}
```

Ribbons are derived, never stored: `ribbons = min(battles_entered / threshold, 3)`.

### 5.4 MapState

```rust
pub struct MapState {
    pub width:            u16,
    pub height:           u16,
    pub tiles:            Arc<[TerrainType]>,                 // flat [y * width + x]; shared by copies
    pub units:            TileGrid<UnitId>,                   // spatial index
    pub buildings:        TileGrid<BuildingId>,               // every footprint tile
    pub relics:           BTreeSet<TilePos>,                  // relics lying on the map (at most one per tile)
    pub ruins:            BTreeSet<TilePos>,
    pub pickups:          BTreeMap<TilePos, PickupKind>,       // one-time, consumed on use
    pub resource_tiles:   BTreeMap<TilePos, ResourceTileKind>, // permanent
    pub fish:             BTreeSet<TilePos>,                   // experimental
    pub white_flag_tiles: BTreeMap<TilePos, BTreeSet<BuildingId>>,  // former TC tile → its complex members still inactive (§19.2)
    pub mill_flag_tiles:  BTreeMap<TilePos, BTreeSet<BuildingId>>,  // former Mill tile → its Farms still inactive (§19.2)
    pub wrap_x:           bool,                                // MatchConfig.wrap_map (REQUIREMENTS.md §4.5)
}

pub enum PickupKind       { Goat, Coin }
pub enum ResourceTileKind { Wheat, GoldDeposit }
```

**Geometry.** Every distance and neighbour goes through `MapState`: `delta(from, to)` (the shortest signed step, across the seam when `wrap_x`), `manhattan`, `chebyshev`, `offset(pos, dx, dy)`, `cardinal_neighbours`, `neighbours8`. Code never subtracts coordinates itself, so the wrapping map (REQUIREMENTS.md §4.5) needs no other special case. `footprint` alone does not wrap: a 2×2 never straddles the seam.

`MapState.tiles` is the only terrain representation. All terrain queries go through `data.terrain[&map.tiles[pos]]`. Terrain never changes during a match, so the grid is an `Arc` that every copy of the state shares; the AI copies the state often (§14.4).

`TileGrid<T>` holds at most one value per tile in a dense row-major `Vec<Option<T>>`, so a lookup is one index (pathfinding and vision do many). Its API mirrors the `BTreeMap` it replaced (`get`, `insert`, `remove`, `contains_key`, `iter` in row-major order). It is serialized sparsely, as the occupied tiles, so saves do not grow with the map.

---

## 6. Command Pipeline

### 6.1 The Command Enum

Player actions are `Command` variants (`command/mod.rs`). Every command is issued by the active player; there are no engine-generated commands (match setup and turn starts below).

```rust
pub enum Command {
    MoveUnit         { unit_id: UnitId, path: Vec<TilePos> },   // path excludes the unit's tile
    Attack           { attacker_id: UnitId, target: AttackTarget },
    Heal             { healer_id: UnitId, target_id: UnitId },   // REQUIREMENTS.md §10.1
    Convert          { monk_id: UnitId, target_id: UnitId },     // REQUIREMENTS.md §10.3
    ActivateHeroPower{ hero_id: UnitId, power_index: u8 },
    BuildBuilding    { builder_id: UnitId, kind: BuildingKind, pos: TilePos },
    RepairBuilding   { builder_id: UnitId, target_id: BuildingId },
    DemolishBuilding { builder_id: UnitId, target_id: BuildingId },  // REQUIREMENTS.md §5.11
    BuildingAttack   { building_id: BuildingId, target_id: UnitId }, // once per turn; building attacks option (§9.6)
    UpgradeWalls     { building_id: BuildingId },                     // next TC wall level; walls option (§5.12)
    FinishBuilding   { builder_id: UnitId },  // completes the unfinished building under the builder
    TrainUnit        { building_id: BuildingId, kind: UnitKind },
    StartResearch    { building_id: BuildingId, tech_id: TechId },
    CancelResearch,                           // tech or age advance chosen this turn; refunds PendingResearch.paid (§8.6)
    TradeResources   { receive: Resource },   // receives exactly 100; pays the other resource; needs an own completed
                                              // TC or completed, active Market (REQUIREMENTS.md §6.3)
    BeginAgeAdvance,                          // pays now; completes at the next StartOfTurn (§8.7)
    MergeUnit        { initiator_id: UnitId, target_id: UnitId },
    CaptureRelic     { monk_id: UnitId, from: RelicSource },
    DonateRelic      { monk_id: UnitId, church_id: BuildingId },
    Wait             { unit_id: UnitId },     // ends the unit's turn: a confirmed move (REQUIREMENTS.md §7.8)
    EndTurn,
}

pub enum Resource      { Food, Gold }
pub enum AttackTarget  { Unit(UnitId), Building(BuildingId) }    // state/mod.rs
pub enum RelicSource   { Tile, Church(BuildingId) }  // Church: own, completed and active only (REQUIREMENTS.md §10.2, §18 #15)
```

`GameSession::submit_move` applies a player's `MoveUnit` undoably and keeps it out of the log until their next command, so the UI can take it back (`undo_move`, §6.3b); a move that met an ambush is logged at once. Keeping a pending move undoes it and applies it again in full (`apply_command`), so a Ruin, Goat or Coin on its tile is resolved then, and the log replays to the same state. Naval `EmbarkUnit` / `DisembarkUnit` come with the naval experiment. Commands are `Serialize + Deserialize` and are the unit of both the action log and network transmission. `CommandError` (`command/mod.rs`) says why a command was rejected, wrapping `MoveError`, `AttackError` and the like.

**Match setup.** `mutation::setup_match(config, &map, &data)` builds the seed state: `GameState::new`, start positions drawn with the game PRNG before any other draw (§23.2), earlier ages' techs granted, each start's objects placed, visibility computed, and player 0's `StartOfTurn` run. The `ActionLog` starts from this state.

### 6.2 Validation

`mutation::validate_command(state, data, cmd) -> Result<(), CommandError>` is pure. It checks that the match is not over, ownership (the unit or building is the active player's), action availability, range, tech prerequisites, resources, placement, and ability eligibility. Each command's checks live in one function that also returns what the apply step needs (a battle's result, a path's walk), so the checks the UI sees are exactly the ones applied.

It runs twice per command: once in the UI or network layer (advisory, for UI gating) and once inside `apply_command` (authoritative). Do not remove the second call.

### 6.3 The Single Mutation Entry Point

```rust
pub fn apply_command(
    state: &mut GameState,
    data:  &GameData,
    cmd:   &Command,
) -> Result<Vec<GameEvent>, CommandError>
```

The only function that changes a `GameState`. Steps:

1. Re-validates the command. Every check finishes before the first write, so on an error `state` is unchanged.
2. Applies all state mutations. This step cannot fail: anything that could reject the command belongs in step 1.
3. Returns the `Vec<GameEvent>` (audio cues, message log entries, visibility updates).

`apply_command` does no logging and no I/O, so replays (§11.2) and the AI's simulations (§14.4) can call it freely. Recording a live match is `GameSession`'s job (below).

### 6.3a GameSession

```rust
// replay/mod.rs
pub type OnEntry = Box<dyn FnMut(&ActionEntry)>;  // save-file append (§10.2)

pub struct GameSession {
    pub state:    GameState,
    pub log:      ActionLog,
    on_entry:     Option<OnEntry>,
}

impl GameSession {
    pub fn new(seed_state: GameState, on_entry: Option<OnEntry>) -> Self
    pub fn from_log(log: ActionLog, data: &GameData, on_entry: Option<OnEntry>) -> Self  // load: replay_to the end
    pub fn submit(&mut self, data: &GameData, cmd: Command) -> Result<Vec<GameEvent>, CommandError>
}
```

`submit` is how a live match advances:

1. Snapshots `state.prng`.
2. Calls `apply_command` on its state. On error, nothing changes and nothing is recorded.
3. On success, appends `ActionEntry { command, prng_snapshot, .. }` to `log` and passes it to `on_entry`, which appends it to the save file (append-only; full state is never re-serialized per command).
4. Returns the events.

`GameEngine` (§13.1), `MatchServer` and each online client (§12.1) hold a `GameSession`. Tests and replays without recording call `apply_command` directly.

### 6.3b Undo

```rust
// mutation/undo.rs
pub fn apply_command_undoable(state: &mut GameState, data: &GameData, cmd: &Command)
    -> Result<(Vec<GameEvent>, Undo), CommandError>
pub fn undo(state: &mut GameState, undo: Undo)
```

The AI's search (§14.4) explores a branch by applying a command and taking it back, instead of copying the state. `apply_command_undoable` does what `apply_command` does and also returns an `Undo`; `undo` restores the state exactly, provided it is as that command left it. A branch of several commands is undone in reverse order.

An `Undo` has two parts:

- **A copy of the small parts**, taken before the command: the players (without their score histories, which only grow: their lengths are kept and the histories truncated back), `prng`, `round_number`, `active_player`, the id counters, `wonder_timers`, `outcome`, the message log's length, and the TC and Mill flag maps (§19.2). These are cheap to copy and written all over the mutation code.
- **The journal** (`state/journal.rs`): while it records, every write to the large parts logs the value it replaced, as a `Change`. Units and buildings are logged per entity, the tile grids per slot, relics, Ruins and pickups per tile, and visibility per changed tile, sighting count and source list (§8.2). `undo` replays the changes backwards, then restores the copy.

So that the journal sees every write, mutation code writes units, buildings, the tile grids and map features only through `GameState`'s accessors (`unit_mut`, `units_mut`, `insert_unit`, `remove_unit`, the building equivalents, `set_unit_tile`, `set_building_tile`, `set_relic`, `take_ruin`, `take_pickup`), never through the collections directly. The journal is `GameState.journal`, not saved and ignored by equality; it records only inside `apply_command_undoable`, so normal play pays a branch per write. `terrain`, `resource_tiles`, `fish` and `config` never change during a match.

`random_play` enforces the rule: before every command it checks that the undoable path leaves the same state as `apply_command` and that `undo` restores the original, sight indexes included, and it unwinds each whole turn in reverse. A write that bypasses the accessors shows up there as a state that undo cannot restore.

### 6.4 Turn Lifecycle

Each player's turn is a sequence of commands ending with `EndTurn`. `EndTurn` ends the active player's turn and runs the next player's `StartOfTurn` in the same command, so every turn starts inside the command that ended the previous one (the first turn inside `setup_match`):

```
[StartOfTurn(p) ran]  → p submits N commands in any order → EndTurn
                                                             ├ end p's turn
                                                             ├ round rollover if play wraps
                                                             └ StartOfTurn(next)
```

**`StartOfTurn`**, in order:
1. Clears `has_moved` and `has_acted` on the active player's units.
2. Completes each unfinished building of the player with a Villager standing on it (+50 HP, capped at 100); unfinished buildings without one stay unfinished (REQUIREMENTS.md §5.4c). A TC or Mill with inactive dependents (§19.2) is deferred to step 5.
3. Gives each `is_newly_trained` unit +50 HP and clears the flag (REQUIREMENTS.md §7.6).
4. Sets the player's `omen_pct` to 0, applies income, resolves the player's `pending_research` if due (a tech, or an age advance, §8.7).
5. Completes the TCs and Mills deferred in step 2 and runs `capture_dependents` for each (§19.2). They and the buildings they take over first earn at the next `StartOfTurn`.
6. Rolls the player's random event (if enabled, any player including AI, not a campaign, round ≥ 3, 12%; REQUIREMENTS.md §12.1).
7. Recomputes visibility and logs income.

**`EndTurn`** removes every `StatMod` on every unit, clears the player's `turn_cost_mods`, refreshes the offer of each Market the player owns (§8.10), updates the player's score (§21), then advances `active_player` to the next non-eliminated player. If that player's index is lower than the current one, `round_number` is incremented and every defeated player's score is updated. The rollover then checks, in order: elimination (§18.1), Wonder timers (§20), the time limit (REQUIREMENTS.md §13.6). If the match is still on, the next player's `StartOfTurn` runs.

---

## 7. Modifier Stack

### 7.1 ModifierSource

One labelled term of an ATK or DEF percentage sum; the battle breakdown lists them (§18.4). Zero terms are left out.

```rust
pub enum ModifierSource {
    TypeAdvantage  { pct: i32 },                  // §9.5 table, or a researched naval MatchupOverride
    Ability        { ability: Ability, pct: i32 },// charges, SCARES_HORSES, VOLLEY, WOODSMAN, ANTI_CAVALRY,
                                                  // CAUSES_FEAR (−25)
    Tech           { tech: TechId, pct: i32 },    // UnitStatPct, AtkVsBuildingsPct vs buildings, BuildingDefPct
    Veteran        { ribbons: u8, pct: i32 },     // +15 per ribbon
    HeroPower      { pct: i32 },                  // the unit's StatMod; only positive values
    Garrison       { pct: i32 },                  // ATK only; MatchConfig.garrison_bonus (REQUIREMENTS.md §18 #17)
    EventOmen      { pct: i32 },                  // owner's omen_pct, on any player's turn; units only
    Terrain        { pct: i32 },                  // defending unit's tile, owner not the active player
    BuildingTile   { pct: i32 },                  // completed, active building there with defense_boost > 0:
                                                  // replaces Terrain; same active-player rule
    AdjacentTowers { count: u8, pct: i32 },       // buildings: +25 per orthogonally adjacent completed,
                                                  // active Tower, any owner, no cap; only inside the
                                                  // 3×3 complex of a live TC (DIVERGENCE §18 #25)
    Walls          { pct: i32 },                  // buildings: +25 per wall level of the TC itself or of
                                                  // own TCs among its 8 neighbours (REQUIREMENTS.md §5.12)
}
```

Range is computed separately (`effective_range`, §7.2).

### 7.2 Effective Stat Calculation

```rust
/// Effective attack stat incorporating all modifier sources. `target: None` leaves out
/// target-dependent terms (info screens).
pub fn effective_atk(
    state:       &GameState,
    data:        &GameData,
    unit_id:     UnitId,
    target:      Option<AttackTarget>,
    is_counter:  bool,          // charges apply only to the initiating strike; Woodsman tests the
                                // striker's own tile on a counter
) -> u32

/// Effective defense stat for a unit or building.
/// `opponent` required for matchup-based DEF modifiers (ANTI_CAVALRY, SCARES_HORSES, CAUSES_FEAR).
///
/// Building DEF: pct_modifiers = BuildingDefPct tech effects + AdjacentTower bonuses.
///   Buildings are never affected by ability matchup modifiers, type advantage or terrain DEF.
///
/// Unit DEF on a building tile:
///   Uses building.defense_boost instead of terrain DEF (when > 0 and the building is completed and active).
///   All other unit DEF modifiers (abilities, tech, StatMods, veterans) apply normally.
///   If the striker is not a combat unit (`UnitRecord.combat_unit` false: Villagers, Monks), the
///   defender's DEF % total is 0, for units and buildings alike.
pub fn effective_def(
    state:    &GameState,
    data:     &GameData,
    target:   AttackTarget,
    striker:  Option<UnitId>,   // None: a building's shot (§9.6), or striker-free terms only
) -> u32

/// §9.1: 1 for melee; otherwise base + hero RangeDelta + tile range_boost (+ garrison_range_bonus
/// on a completed Tower / Castle with MatchConfig.garrison_bonus).
pub fn effective_range(state: &GameState, data: &GameData, unit_id: UnitId) -> u32
```

`effective_atk` and `effective_def` sum the terms of `atk_modifiers(...)` / `def_modifiers(...)` (§7.1), in the order of the ROM's `Combat::GetAttackBonusPct` / `GetDefenseBonusPct` (`ROM Findings/ALL.md` T1 claim 3, T2), then:

```rust
/// The only floating-point code in aok-engine (REQUIREMENTS.md §9.3, §16.2).
/// Reproduces the original's float32 steps exactly; do not "simplify" to integer rounding.
pub fn apply_pct(base: u32, pct: i32) -> u32 {
    let r = (100.0f32 + pct as f32) / 100.0f32;
    let v = r * base as f32;
    let d = v as f64 + 0.5;
    if d <= 0.0 { 0 } else { d as u32 }   // truncates; negative → 0
}
```

Only IEEE-754 add, multiply, divide and int/float conversions are used. These are correctly rounded and bit-identical on every supported target; Rust never contracts them into fused multiply-adds. No `f32` value is ever stored in `GameState`. Tests check `apply_pct` against a table generated from the ROM formula.

HP does not enter the stat; it enters the damage formula (§8.3). Heroes read `base_stat` from `CivRecord.hero_age_stats[age]` (§18.2). Buildings use `BuildingRecord.defense_stat`.

Percentages sum as `i32`. A negative result becomes 0. Everything around `apply_pct`, including the damage formula, is integer.

`atk_modifiers` and `def_modifiers` are pure and read transient effects from each unit's `stat_mod` (§5.3). `preview_battle` and `resolve_battle` share this path, so preview always matches resolution.

### 7.3 Type-Advantage Matchup

`GameData.matchups` holds the REQUIREMENTS.md §9.5 table, keyed by `UnitType` (BUILDING for any building target). The `TypeAdvantage` modifier for an (attacker, target) pair is:

1. the `pct` of a researched `MatchupOverride` matching the pair (naval only), else
2. the `pct` of the first matching `MatchupRecord`, else
3. 0.

The same lookup gives DEF: a unit adds the value for (its own type, the striker's type) to its DEF %, when the striker is a unit.

| Tech           | Effect                                                                  |
|----------------|-------------------------------------------------------------------------|
| FLAMING_ARROWS | `AtkVsBuildingsPct { target: Type(Rgd), pct: 50 }` (cancels −50) |
| SAPPERS        | `AtkVsBuildingsPct { target: Type(Inf), pct: 17 }` (+33 → +50) |
| BOMBARDMENT    | `MatchupOverride { attacker: Kinds([BATTLE_SHIP]), target: AnyBuilding, pct: 50 }` |
| BALLISTICS     | `UnitStatPct { target: Kinds([ONAGERS, SCORPIONS, HEAVY_SCORPIONS, BOMBARD_CANNONS, TREBUCHET, MONS_MEG, WAR_WOLF]), stat: Atk, pct: 25 }` |

Hero-power `StatMod`s with `vs: Some(..)` (e.g. Pillage, Overwhelming Siege) are added only when the defender matches.

### 7.4 Cost Calculation

Rules and term definitions: REQUIREMENTS.md §6.4. All terms are flat, per resource. Every delta in the data is signed (negative is a discount), so all of them are added:

```
unit / building / repair base:
    final = max(0, base + civ_delta + market_surcharge + Σ CostFlat + Σ turn_cost_mods(Purchase))
research:
    final = max(0, base + civ_research_delta + Σ turn_cost_mods(Research))
market_surcharge (gold, any Market hire) = 50 + Σ MarketSurchargeDelta
```

`civ_delta` is the sum of the matching `CivRecord.cost_modifiers`; `civ_research_delta` is `ResourceBonus::ResearchCostFlat.delta` (Mongols −15).

A hero's `base` is `CivRecord.hero_age_stats[owner's age].cost_food / cost_gold` (REQUIREMENTS.md §8.4); every other term applies as for any unit.

Each resource of every final cost is clamped at 0 (REQUIREMENTS.md §6.4, DIVERGENCE §18 #24; the original clamps only research). `effective_cost` computes in `i32` and clamps before returning the unsigned `ResourceCost`. Only a hero-power discount can push a shipped price below 0: Scout Cavalry for the Britons or Japanese with HUSBANDRY and Recruit for the Cause / Warrior Code, 30 − 15 − 20 = −5 gold, charged as 0. `GameData::load` still rejects data where base + civ delta + every tech reduction is below 0, as a sanity check: no shipped price does that, so it would mean a data error.

```rust
pub enum CostKind {
    Build    (BuildingKind),
    Train    { building: BuildingKind, unit: UnitKind },  // building = MARKET → surcharge
    Research (TechId),
}

/// Pushed by PurchaseCostDelta / ResearchCostDelta hero powers; cleared by EndTurn.
pub struct TurnCostMod {
    pub applies_to: CostClass,
    pub food:       i32,
    pub gold:       i32,
    pub hero:       UnitId,  // applies only while this hero stands on its owner's Town Center
}

pub enum CostClass { Purchase, Research }  // Purchase: units, buildings, repairs

pub fn effective_cost(state: &GameState, data: &GameData, player_id: PlayerId, kind: &CostKind) -> ResourceCost
pub fn repair_cost(state: &GameState, data: &GameData, player_id: PlayerId, building: BuildingId) -> ResourceCost
```

The Market surcharge base (50 gold) is `MARKET_SURCHARGE_GOLD` in `modifier/cost.rs`.

All costs go through `effective_cost`.

---

## 8. Systems — Pure Functions

Systems are pure functions over `&GameState` and `&GameData`. They never call `apply_command` or mutate state.

### 8.1 Movement System (`systems/movement.rs`)

```rust
pub fn tile_move_cost(state: &GameState, data: &GameData, unit: &UnitRecord, pos: TilePos) -> Option<u32>
pub fn effective_speed(state: &GameState, data: &GameData, unit: &UnitInstance) -> u32
pub fn reachable_tiles(state: &GameState, data: &GameData, unit_id: UnitId) -> BTreeMap<TilePos, u32>
pub fn find_path(state: &GameState, data: &GameData, unit_id: UnitId, target: TilePos) -> Option<Vec<TilePos>>
pub fn check_path(state: &GameState, data: &GameData, unit_id: UnitId, path: &[TilePos]) -> Result<u32, MoveError>
pub fn walk_path(state: &GameState, data: &GameData, unit_id: UnitId, path: &[TilePos]) -> WalkResult
```

**Tile cost** (`tile_move_cost`), per tile entered:

1. `IMPASSABLE` and `NAVAL_ONLY` bar land units; `SIEGE_BLOCKED` bars `UnitType::Siege` unless the tile holds a building; `CAVALRY_BLOCKED` bars `UnitType::Cav`.
2. If the tile contains any building: cost **1**, regardless of terrain.
3. Else if the unit has `SCOUT` and the terrain has `ROUGH`: **2**.
4. Else: `TerrainRecord.speed_cost`.

**One move per turn** (REQUIREMENTS.md §7.8). `can_move` requires the unit to be not newly trained, not acted and `move_points > 0`; `check_path` calls it. A path may cost up to `move_points`, and the move sets `move_points = 0` and `has_moved = true`: unused points are lost. Acting on the unit's own tile sets `has_acted`, which forgoes the move. `move_points` is refilled to `effective_speed` (speed + researched `MoveBonus` + the hero-power `move_delta`) at the owner's `StartOfTurn` and by a move power (§8.4), which is the only way to move twice.

**Planning** (`reachable_tiles`, `find_path`, `check_path`) uses what the mover's team sees: tiles holding enemy units or buildings are impassable only when `Visible` in its `VisibilityMap`; hidden occupants are ignored, so paths and `reachable_tiles` reveal nothing (the AI uses the same functions). A unit may pass through tiles held by friendly (same-team) units but not stop there. The search is a Dijkstra bounded by the unit's move points (budgets are small, so A* buys nothing); ties break on `TilePos` order, so the chosen path is the same on every machine.

**Ambush stop** (`walk_path`). `MoveUnit` is validated by `check_path` against visible occupancy only. The apply step walks the path and stops before the first tile holding an enemy unit or building, seen or not, backing up past friendly-occupied tiles to the last tile the unit may end on. The unit is moved there, pays move points for the tiles up to it, and gets `has_moved = true`, `has_acted = true` and `move_points = 0` (it cannot act this turn). An `AmbushStop` event is emitted, then visibility is recomputed (REQUIREMENTS.md §7.8).

Naval movement (REQUIREMENTS.md §17.3) comes with the naval experiment.

**Tile-effect timing:** Ruin, Goat, and Coin tile effects trigger only when a unit **stops** on the tile.

### 8.2 Vision System (`systems/vision.rs`)

```rust
pub fn recompute_visibility(
    state: &GameState, data: &GameData,
    team: TeamId,
) -> VisibilityMap
```

Algorithm:

1. Start from the team's previous `VisibilityMap`. Tiles seen before become `FogOfWar` (stay `Visible` with `fog_of_war` off). `Blackmap` stays `Blackmap` (becomes `FogOfWar`, or `Visible` with fog of war off too, when `blackmap` is off: the map is explored from the start).
2. Collect the sight sources of every player on the team (units + buildings with vision radius).
3. For each source, run the sight flood fill (`sight_tiles`, the ROM's `Hero::SightFloodFill`): 4-connected from the source's tile, each tile entered costs its `TerrainRecord.sight_cost`, and a tile is seen while the budget left is ≥ 0 (a tile costing 0 is seen but stops the spread). A unit's budget is its `sight` + researched `SightBonus` + its tile's `sight_boost`; a building's is its `sight` + `SightBonus(Building(kind))` (TOWN_SCOUTS, TOWN_WATCH, TOWN_PATROL), filled from each of its footprint tiles. Tiles in sight → `Visible`. Hero-power "in sight" sets use the same fill without the tile's `sight_boost`, as in the ROM.
4. Apply SPIES visibility (§18.3): if any player on the team has researched SPIES, mark all enemy TC complex tiles (TC + cardinally adjacent town buildings) and all enemy-owned Tower tiles as `Visible`. Derived fresh from current `MapState` every call, so a TC complex or Tower is revealed as soon as it is placed.

`recompute_visibility` is the full computation. Matches update visibility incrementally instead (`refresh_visibility`, `mutation/world.rs`):

- A team's sight depends only on its **sight sources** (`SightSources`): a `(tile, sight points)` pair per live unit and per tile of each live building, plus the SPIES tiles. Gathering them is cheap next to the flood fills.
- Each `VisibilityMap` carries a **sight index** (`SightIndex`): the sources it was computed from and, per tile, how many of them see it. It is derived data: never saved, ignored by equality and hashing, shared by copies of the state until one changes it (`Arc`), and rebuilt in full when missing (after a load).
- A refresh compares the team's current sources with the index's, as multisets. Every new source's flood adds a sighting to each tile it sees (a tile going from 0 becomes `Visible`); every lost source's flood removes one (a tile reaching 0 falls back to `FogOfWar`, or stays `Visible` with fog of war off). Gains are applied first, so a tile seen from both the old and the new spot never passes through 0. Terrain never changes, so re-flooding a lost source finds exactly the tiles it saw.
- A move is one source lost and one gained: two small flood fills. A team whose sources did not change costs only the comparison. Deaths, conversions, new buildings, sight techs (same tile, new budget) and SPIES all fall out of the same comparison, so commands need not say whose sight they changed.

`refresh_visibility` runs at `StartOfTurn` and after every command that can change a sight source (`MoveUnit`, `DisembarkUnit`, `TrainUnit`, `BuildBuilding`, conversion, unit or building loss), and emits a `VisibilityUpdate` for each team whose map changed. `random_play` checks after every command that each map and its counts equal a full recompute. The Exploration score counts the team's non-Blackmap tiles (§21).

The replay viewer calls `full_visibility_map(state) -> VisibilityMap` (all tiles `Visible`) for bird's-eye view.

### 8.3 Combat System (`systems/combat.rs`)

```rust
pub fn can_attack(state: &GameState, data: &GameData, attacker: UnitId, target: AttackTarget) -> Result<(), AttackError>
pub fn can_target(state: &GameState, data: &GameData, unit: UnitId, target: AttackTarget, is_counter: bool) -> Result<(), AttackError>
pub fn resolve_battle(state: &GameState, data: &GameData, attacker: UnitId, defender: AttackTarget) -> BattleResult
pub fn preview_battle(state: &GameState, data: &GameData, attacker: UnitId, defender: AttackTarget) -> BattleResult  // = resolve_battle
```

`can_target` is the ROM's `CombatUnit::CanTarget`: enemy, alive, on a tile visible to the unit's team, base ATK not 0, within `effective_range` (a 2×2 building is in range if any of its tiles is), `MIN_RANGE_2`, `UNITS_ONLY` / `BUILDINGS_ONLY`, and, for initiating strikes only, the melee CAV/SIEGE rule against targets on tiles the unit cannot enter. `can_attack` adds the action checks: not acted, not newly trained, not moved with `NO_MOVE_AND_ATTACK`. A counter needs only `can_target(.., is_counter = true)` and no `NO_COUNTERATTACK`, so a newly trained unit still counterattacks.

`BattleResult` (`systems/combat.rs`) holds every `Strike` (striker side, battle HP used, ATK, DEF, damage), the counter and first-strike flags, ZEAL heals, new HP and kills, the units that earn a ribbon, the score damage for each side, the `BattleBreakdown` (§18.4) and the audio events.

Sequence: REQUIREMENTS.md §9.4. Each strike:

```
damage = if striker_hp == 0 { 0 } else { max(1, atk × striker_hp / (2 × def)) }   // multiply before dividing
```

`striker_hp` is the striker's battle-local HP (100 with `FRENZY`). Battle HP is local until the end; the final HP is floored at 0. ATK and DEF are recomputed for every strike; the defender's strikes are counters (`is_counter = true`). A DEF of 0 is treated as 1 to avoid dividing by zero.

The apply step credits score damage (REQUIREMENTS.md §13.4): the attacker's owner gets the defender's HP lost plus any ZEAL heal, in `damage_to_units` or `damage_to_buildings`; the defender's owner gets the attacker's HP lost plus any ZEAL heal in `damage_to_units`.

### 8.4 Hero System (`systems/hero.rs`)

```rust
pub struct HeroPrecompute {
    pub vis_en_units:      Vec<UnitId>,  // enemies in sight range
    pub vis_own_units:      Vec<UnitId>,  // own units in sight range
    pub vis_own_rgd_units:  Vec<UnitId>,  // own ranged units in sight
    pub adj_diag_en_units: Vec<UnitId>,  // enemies in 8 immediately surrounding tiles
    pub adj_diag_own_units: Vec<UnitId>,  // own units in 8 immediately surrounding tiles
    pub adj_own_units:      Vec<UnitId>,  // own units in 4 cardinal tiles
    pub is_on_tc:          bool,
}
// "adj_diag" = the 8 tiles at Chebyshev distance 1, not an 8-tile radius.

pub fn precompute_hero_context(state: &GameState, data: &GameData, hero_id: UnitId) -> HeroPrecompute
pub fn power_condition_met(precompute: &HeroPrecompute, condition: PowerCondition) -> bool
pub fn power_affected_units(
    state: &GameState, precompute: &HeroPrecompute,
    scope: PowerScope, hero_id: UnitId,
) -> Vec<UnitId>
pub fn can_activate(state: &GameState, data: &GameData, hero_id: UnitId, index: u8)
    -> Result<(&HeroPowerRecord, Vec<UnitId>), HeroPowerError>
// mutation/units.rs
pub fn activate_power(..)
```

The power list is `hero_powers[civ]` for the civ whose `hero_unit` is the hero's kind. "In sight" uses the hero's sight without its tile's sight bonus (§8.2); "own" is the same owner, "enemy" another team. The lists are in unit-id order.

`ActivateHeroPower` is valid only if the hero's `has_acted` is false, and it sets `has_acted` (one power per turn; no attack after, and none after attacking). Powers whose effects target units also need at least one affected unit. The handler calls `precompute_hero_context` → `power_condition_met` → `power_affected_units` once. Effects:

- `HpDelta`, `ResourceDelta`: applied once, nothing stored. Units reduced to 0 HP die. Gold and food are capped at 999,999.
- `PurchaseCostDelta`, `ResearchCostDelta`: pushed onto `PlayerState.turn_cost_mods` (§7.4); applied only while the hero still stands on its owner's live, completed Town Center.
- `AtkPct`, `DefPct`, `MoveDelta`, `RangeDelta`, `AtkVsPct`: one `StatMod` (§5.3) per power, holding all of that power's stat effects, on each affected unit, replacing any earlier one. `MoveDelta` also refills the unit's move points to `speed + delta`. Negative `AtkPct` / `DefPct` are stored but ignored by the modifier stack (Blinding Faith, Mongol Terror).

Everything stored is removed by `EndTurn`.

The affected set is a snapshot taken at activation; units entering range later are not affected.

### 8.5 Income System (`systems/income.rs`)

```rust
pub struct TurnIncome {
    pub food:    u32,
    pub gold:    u32,
    pub sources: Vec<IncomeSource>,  // for message log breakdown
}

pub fn calculate_turn_income(
    state: &GameState, data: &GameData, player_id: PlayerId,
) -> TurnIncome
```

Sources: building income, relic income (REQUIREMENTS.md §10.2), `TechEffect::IncomePct`, and `CivRecord.resource_bonus`. Unfinished and inactive buildings produce nothing.

Per-building order (REQUIREMENTS.md §5.8), integer, flooring:
1. **Building-type %:** `b = base + base × Σ IncomePct(Building(kind)) / 100` (Mines: ADV_MINING, SHAFT_MINING).
2. **Resource %:** `b = b + b × (Σ IncomePct(AllFood or AllGold) + civ resource %) / 100`.
3. **Scale by HP:** `v = b × current_hp / 100`.
4. **Round:** round `v` up to a multiple of 5.

Relic gold: `Σ (base_relic + base_relic × Σ IncomePct(Relics) / 100)` over own completed, active Churches with `has_relic` (DIVERGENCE §18 #20), rounded up to a multiple of 5 once; no HP scaling, no gold %.

When NAVAL is enabled: for each own `UnitInstance` with `FISHING_NET` on a `MapState.fish` tile, +150 food is added (scaled by the boat's `current_hp / 100`).

`unit_cap(state, &income)` is recomputed after income: `clamp(7 + (food + gold income − 600) / 125, 7, 40 or 30)` (REQUIREMENTS.md §5.7). The relic base is `RELIC_GOLD` = 200 (DIVERGENCE §18 #10). `TurnIncome.sources` lists each building's share and the relics' for the message log.

### 8.6 Research System (`systems/research.rs`)

```rust
pub fn can_research(state: &GameState, data: &GameData, building: &BuildingInstance, tech: &TechId) -> Result<ResourceCost, ResearchError>
pub fn techs_of_current_age(state: &GameState, data: &GameData, player: PlayerId) -> usize
// mutation/economy.rs
pub fn resolve_research(state: &mut GameState, data: &GameData, player: PlayerId, events: &mut Vec<GameEvent>)
pub fn cancel_research(state: &mut GameState, player: PlayerId)
```

`StartResearch` deducts cost and sets `PlayerState.pending_research = Some(PendingResearch { kind: Tech(tech_id), ready_after: round_number, paid })`, where `paid` is the cost actually deducted. It and `BeginAgeAdvance` are rejected while `pending_research` is `Some` (REQUIREMENTS.md §11.1). `StartOfTurn` resolves it when `round_number > ready_after`, i.e. at the researching player's next turn, and clears it. A Ruin's free tech (§8.11) is applied at once and never uses this slot.

`CancelResearch` (tech or age advance, REQUIREMENTS.md §11.1) is valid only for the active player, with `pending_research == Some(p)` and `p.ready_after == round_number` (chosen this turn). It adds `p.paid` back to food and gold, capped at 999,999, and sets `pending_research = None`. Nothing else is touched: until `StartOfTurn` resolves it, a pending research or age advance has no effect besides the payment. The refund is the stored amount, not a recomputed price, and the slot is cleared in the same step, so a cancel can never return more than was paid or be repeated (test: start, cancel, start again with and without a discount active; the treasury must end where it started, less the last price).

### 8.7 Age Advance (`systems/research.rs`)

```rust
pub fn can_advance(state: &GameState, data: &GameData, player: PlayerId) -> Result<ResourceCost, ResearchError>
pub fn promotions(state: &GameState, data: &GameData, player: PlayerId, new_age: Age) -> Vec<(UnitId, UnitKind)>
```

`can_advance` needs an own completed TC and counts researched techs from the current age only (thresholds: REQUIREMENTS.md §3.2) and is false while the player has any `pending_research`. `BeginAgeAdvance` pays the cost and sets `pending_research` to `PendingResearch { kind: AgeAdvance, paid, .. }` (cancellable like a tech, §8.6); `StartOfTurn` completes it (REQUIREMENTS.md §3.3) and applies `promotions` for the new age.

`promotions` returns `(unit, promoted_kind)` for each unit with a `promoted_unit` whose current record's `ages` contain the previous age but not `new_age` (REQUIREMENTS.md §3.3). The apply step swaps `kind`, ORs the new kind's `ages` into `age_bits`, and keeps HP, `battles_entered`, and position; a promoted unit that has not moved gets the new kind's move points. One step per advance. Hero stats follow from `hero_age_stats[age]` with no extra state, so every hero, Joan included, gains stats each age (REQUIREMENTS.md §18 #13). Market offers are refreshed after the age changes (§8.10).

### 8.8 Unit Merge, Healing, Conversion and Relics (`systems/monk.rs`)

```rust
pub fn can_merge(state: &GameState, initiator_id: UnitId, target_id: UnitId) -> Result<MergeResult, MergeError>

pub struct MergeResult {                // the target survives
    pub new_hp:       u32,     // min(initiator.hp + target.hp, 100)
    pub new_battles:  u8,      // health-weighted average; see REQUIREMENTS.md §7.9
}

pub fn can_heal(state, data, healer_id, target_id) -> Result<u32, MonkError>      // HP healed
pub fn convert_chance(state, data, monk: &UnitInstance, target: &UnitInstance) -> i32
pub fn can_convert(state, data, monk_id, target_id) -> Result<i32, MonkError>     // the chance
pub fn can_capture_from_tile / can_capture_from_church / can_donate(..) -> Result<(), MonkError>
```

**Merge eligibility:** Same `UnitKind`, same player (not just same team), both `hp < 100`, initiator not newly trained, `has_acted = false` (may have moved) and carrying no passengers, initiator cardinally adjacent to target.

**Post-merge:** target `has_acted = true` and its move ends; initiator removed. A relic the initiator carries passes to the target, or drops on the initiator's tile if the target carries one.

**Conversion:** the check draws `roll = prng.pick_one(100)` from a copy of the game PRNG and returns the copy; apply stores it, so the roll is fixed when the order is issued and consumed whether the attempt succeeds or not. On success the target changes owner, keeps HP, battles and relic, and is done for the turn (`has_moved`, `has_acted`, 0 move points).

### 8.9 Training Offers (`systems/building.rs`)

```rust
pub fn training_offer(state: &GameState, data: &GameData, building: &BuildingInstance) -> Vec<UnitKind>
```

One function for every building; the Castle and Church cases below are rows of `unit_roster` plus the extra rules, and a Market returns its stored offer (§8.10).

Implements REQUIREMENTS.md §5.3a; `civ_specials` semantics in §13.2. Rosters in `buildings.ron` list the bonus units; every training offer (`unit_roster` and `castle_training_offer`) drops units with `bonus_unit` unless `config.bonus_units`. Called by `validate_command`, `query_train_options`, and the `TrainUnit` apply path. No state stored on `BuildingInstance`.

The Church's roster for the current age, plus the owner's `CivRecord.hero_unit` when `config.heroes_enabled`, `config.mode` is not `Campaign`, and the owner has no living unit with `is_hero` (embarked units count). This is hero respawn (REQUIREMENTS.md §8.4): an ordinary `TrainUnit`, so cost, spawn, newly-trained status and unit cap follow the normal path. "Hero is dead" is derived; nothing is stored. Same callers as the Castle offer.

### 8.10 Market Training Offer (`systems/building.rs`)

The offer is stored as `BuildingInstance.market_offer` (§18.7). Pools are built by `GameData::load` per REQUIREMENTS.md §5.9, deduplicated and sorted so PRNG indices are stable.

```rust
pub fn refresh_market_offer(
    state: &GameState, data: &GameData, owner: PlayerId, prng: &mut PrngState,
) -> Option<MarketOffer>
```

For each of 3 slots: with `mercenary_chance`% (game PRNG) draw from `data.market_pools[player.age].mercenary`, otherwise from `.regular`; uniform, without replacement within the refresh. No offer before the Feudal Age. Called in `EndTurn` for each Market the player owns, on age advance, when a Market is completed, reactivated or captured, and in `setup_match` for Markets placed by a scenario. Never on load: offers are restored from the log (REQUIREMENTS.md §18 #14). Market offers skip civ and lock checks. The gold surcharge is applied in `effective_cost` for every `CostKind::Train { building: MARKET, .. }` (§7.4).

### 8.11 Ruin Resolution (`systems/ruin.rs`, `mutation/random.rs`)

```rust
pub fn draw_ruin(state: &GameState, data: &GameData, player: PlayerId, prng: &mut PrngState) -> RuinDraw
pub fn wisdom_candidates(state: &GameState, data: &GameData, player: PlayerId) -> Vec<TechId>
pub fn nearest_free_tile(state, data, kind: &UnitKind, owner: PlayerId, from: TilePos) -> Option<TilePos>
// mutation/random.rs
pub fn explore_ruin(..)        // on a unit's stop, after Goat / Coin pickups
pub fn roll_random_event(..)   // StartOfTurn step 6
```

One `pick_weighted` draw over the outcome weights; when Wisdom is not allowed (no candidate, or a research pending) its weight is 0 for that draw, which has the same odds as rerolling. Wisdom then picks a candidate with `pick_one` (candidates in id order). Loyal Follower and Birth Boom units go to `nearest_free_tile`: Manhattan rings outward from the tile, the first tile with no unit, no other player's building, and terrain the unit can enter. They spawn at 100 HP with full move points.

Outcome rules: REQUIREMENTS.md §12.2.

```rust
pub enum RuinOutcome {          // weights 35 / 35 / 10 / 5 / 15
    StoredFood,                 // +200 food
    HiddenGold,                 // +200 gold
    LoyalFollower { spawned: Option<UnitKind> },  // None if no valid tile
    Wisdom        { granted: TechId },            // no candidate → resolve_ruin rolls again
    UnitLost,                   // exploring unit killed
}
```

The Loyal Follower is `data.ruins.follower(player.age)` (`ruins.ron`): Militia, Men at Arms, Longswordsmen, Longswordsmen.

---

## 9. Event System

```rust
pub enum GameEvent {
    Audio(AudioEvent),
    Message(MessageLogEntry),
    VisibilityUpdate     { team: TeamId, map: VisibilityMap },
    UnitDied             { unit_id: UnitId },
    AmbushStop           { unit_id: UnitId, stopped_at: TilePos, blocker: TilePos },  // REQUIREMENTS.md §7.8
    BuildingDestroyed    { building_id: BuildingId },
    UnitConverted        { unit_id: UnitId, new_owner: PlayerId },
    AgeAdvanced          { player_id: PlayerId, new_age: Age },
    ResearchCompleted    { player_id: PlayerId, tech_id: TechId },
    TurnStarted          { player_id: PlayerId },
    TurnEnded            { player_id: PlayerId },
    ObjectiveStateChanged{ objective_id: ObjectiveId, satisfied: bool },
    MatchOver            { winner: Option<PlayerId> },
}

pub enum AudioEvent {
    UnitAttack       { attacker_kind: UnitKind },
    UnitDeath        { unit_kind: UnitKind },
    BuildingDestroy  { building_kind: BuildingKind },
    AgeAdvance,
    ResearchComplete,
    HeroPowerActivate{ civ: CivId, power_index: u8 },
    MonkHeal         { target_id: UnitId },
    MonkConvert      { target_id: UnitId, success: bool },
}

pub struct MessageLogEntry {
    pub round: u32,
    pub kind: MessageKind,
}

pub enum MessageKind {
    TurnIncome       { food: u32, gold: u32 },
    AttackOnOwn { attacker_owner: PlayerId, target_id: UnitId, off_screen: bool },
    ResearchDone     { tech_id: TechId },
    RuinExplored     { outcome: RuinOutcome },
    RandomEvent      { event: RandomEventKind },
    BuildingCaptured { building_id: BuildingId, new_owner: PlayerId },
    BuildingDeactivated { building_id: BuildingId },
    UnitCapWarning,
}
```

`aok-gdext` iterates the returned `Vec<GameEvent>` and emits Godot signals.

---

## 10. Serialization & Save Model

### 10.1 Formats

- **`bincode`**: saves, network, replay seed states.
- **`ron`** (or JSON): debugging only.

Every saved blob starts with `format_version: u32` (`serial::encode` / `decode`, `FORMAT_VERSION`); `decode` rejects other versions. Migration is to be defined before the first public release. `FlagSet`s encode as their `u32` mask in bincode and as a list in RON. The `saves_round_trip_byte_for_byte` test checks that a state re-encodes to the same bytes.

### 10.2 Auto-Save Model

Append-only. `aok-gdext` passes an I/O callback to `GameSession` (§6.3a). After each successful `GameSession::submit`, the session passes it the new `ActionEntry`, which is appended to the save file. The engine does no I/O itself, and replays never call the callback.

Loading builds a `GameSession` with `GameSession::from_log`, which replays the `ActionLog` from its seed state (§11.2) without recording anything. In multiplayer the host's save is authoritative.

### 10.3 What Is Saved

```rust
pub struct SaveFile {
    pub format_version: u32,
    pub action_log:     ActionLog,  // seed state (includes MatchConfig) + appended commands
}
```

Single-player slots additionally bundle:

```rust
pub struct PlayerProfile {
    pub campaign_progress: BTreeMap<CivId, u8>,  // highest unlocked mission index
    pub unlocked_maps:     BTreeSet<MapId>,
}
```

`PlayerProfile` is a separate `bincode` file.

---

## 11. Replay System

### 11.1 ActionLog Structure

```rust
pub struct ActionEntry {
    pub sequence:      u32,        // monotonically increasing across the match
    pub round:         u32,
    pub player:        PlayerId,
    pub command:       Command,
    pub prng_snapshot: PrngState,  // game-PRNG state before any random resolution
}

pub struct ActionLog {
    pub seed_state: GameState,     // setup_match's result: player 0's first turn has started
    pub entries:    Vec<ActionEntry>,
}
```

### 11.2 Forward and Backward Scrubbing

Both directions re-execute `apply_command` from the seed state, without logging or saving (§6.3). Mutations are never inverted.

```rust
/// State after applying the first `entry_count` entries.
pub fn replay_to(
    log: &ActionLog, data: &GameData, entry_count: usize,
) -> GameState
```

`replay_to` alone costs O(N) in log length per backward step, so stepping back through a whole match that way is O(N²); the `backward_scrub` benchmark (§25.4) checks that re-execution is fast enough. The replay viewer (§11.3) bounds it instead: it keeps the state every 64 entries and re-executes from the nearest kept state, so any seek costs at most 64 commands.

### 11.3 The replay viewer

`aok-gdext/src/replay.rs` (`Replay`) holds a save's log and a cursor; `GameEngine.replay_open / replay_seek / replay_view / replay_terrain / replay_branch / replay_close` expose it, apart from any live match. Opening plays the log through once and keeps the state every 64 entries, so a seek re-executes at most 64 commands (a step forward, one). `replay_view` is `Frontend::view_as(active player, all = true)`: every tile visible, every unit and building, every player's resources and messages, plus `replay` (cursor, length, the last command in words and the tiles it acted on). `replay_branch` is the log cut at the cursor, loaded as a live match ("Play from here", with the save's Claude and RL seats).

The screen is `frontend/replay/replay.tscn`, opened from the menu's **Watch Replay** (each game's latest save, newest first) or with `-- --replay=PATH [--replay-at=N] [--shot=out.png]`. Controls: play / pause at 1–60 commands per second or a turn per second, a command or a turn back and forward, start / end, a slider over the commands, Follow (keep the last command on screen). Keys: Space, Left / Right, Up / Down, Home / End, F, Escape. Maps that wrap east–west are drawn once, without the repeat.

Older saves: a save holding a command today's rules refuse (made before a rule change) replays up to that command, and the screen says where and why it stops (`Replay::stopped`); `Frontend::load` refuses such a save with the same reason instead of panicking in `replay_to`. Format 5 saves from before `PlayerConfig::start_position` (2026-11-21) still decode: `serial::decode` retries without that field (`serial::start_position`), every player drawing a start. `cargo run -p aok-gdext --example replay_check -- FILE.aok...` reports how far each save replays.

### 11.3 Branching Replay

From any scrub point the player may branch into a live session:

1. Scrub to the branch point (entry index N, state S).
2. Copy the `ActionLog` and truncate the copy's entries to the first N.
3. Build a `GameSession` with state S and the truncated log. Player takes control; new entries are appended from N onward.

A branch is an ordinary `ActionLog` and can be saved, resumed, and branched again.

### 11.4 Replay Viewer Fog Bypass

The replay viewer uses `full_visibility_map()` instead of the team's `GameState.visibility` entry. `GameState` is not modified. The same query serves a defeated human's view for the rest of the match (REQUIREMENTS.md §13.6).

---

## 12. Networking

### 12.1 Model

The host runs a `MatchServer`, which holds the authoritative `GameSession` (§6.3a). Every client holds its own `GameSession` with a full copy of the state and log. The host submits each command, then broadcasts it; clients submit it locally and stay in sync through determinism. Only the host's session writes the authoritative save (REQUIREMENTS.md §14.3). Clients generate `StartOfTurn` locally after each broadcast `EndTurn`.

**AI players:** only the host runs the AI (§14.1). On an AI player's turn the host's `MatchServer` calls `AiPlayer::next_command` until it returns `EndTurn`, submits each command through its `GameSession` and broadcasts it like any other command. Clients never run the AI; they apply the broadcast commands. Hotseat and single-player games run the AI on the one machine.

Because every client holds the full state, fog of war is enforced only by the client UI. There is no anti-cheat; multiplayer is for casual play (REQUIREMENTS.md §14.4).

```
Client                         Host
  |                              |
  |--- SubmitCommand ----------→ |   validate + apply locally
  |                              |   broadcast Command to all other clients
  |←-- CommandBroadcast -------- |
  |    apply locally             |
```

### 12.2 Protocol Messages

```rust
pub enum ClientMessage {
    JoinLobby     { lobby_id: String, player_name: String },
    SubmitCommand { round: u32, command: Command },   // a stale round is refused
    RequestResync,
}

pub enum ServerMessage {
    LobbyJoined      { player_id: PlayerId, state: Vec<u8>, next_sequence: u32 },  // full state on join only
    JoinRefused      { reason: JoinRefusal },                    // WrongLobby, Full
    CommandBroadcast { sequence: u32, command: Command },        // to every client, the sender included
    CommandRejected  { error: CommandError },                    // to the sender; nothing changed
    StateHash        { sequence: u32, hash: u64 },               // after every EndTurn; sequence of that entry
    StateSnapshot    { state: Vec<u8>, next_sequence: u32 },     // response to RequestResync
    PlayerEliminated { player_id: PlayerId },
    MatchOver        { winner: Option<PlayerId> },
}
```

Full state is sent only on join and resync. The engine side is transport-agnostic (`net/mod.rs`), and neither side owns the `GameSession`: the caller keeps it (the host's frontend also runs the AI and the Claude and RL seats on it) and lends it to each call. `MatchServer::handle(session, data, ClientId, ClientMessage)` returns messages addressed to one client or all, plus the events of a remote command it applied. The host applies its own players' commands (its local humans, the AI, Claude) to the session directly and then calls `MatchServer::flush`, which broadcasts every entry logged since the last flush, eliminations, the match's end and, after an `EndTurn`, the state hash; `is_remote_turn` tells the host not to play a remote seat. A move the host can still undo is not logged, so it is not broadcast until kept; a client joining meanwhile gets the state rebuilt from the log. The server is created with the remote seats; a joining connection takes the first free one, and a rejoin after `disconnect` takes the freed seat. A command is accepted only from the connection holding the active player's seat. A sender does not apply its own command optimistically: it applies the broadcast like everyone else. `MatchClient` validates a local command before sending it, applies each broadcast in sequence, and answers a sequence gap, a refused broadcast or a hash mismatch with `RequestResync`.

**Transport** (`aok-gdext/src/online.rs`, desktop builds): TCP on the fixed port **47480**; the host listens on every interface. Each message is a bincode frame behind its length (u32, little-endian), at most 64 MiB. Sockets are non-blocking and polled once per frame by the match screen (`GameEngine.net_poll`), except that a client waits (up to 15 s) for the host's answer to its own command, so the screen gets that command's events or refusal back at once. A client's moves are therefore final (no Undo Move). In the menu a seat's controller can be **Online player**: starting the match then hosts it, the port shown on the waiting status line and in the game menu; others use **Join Online Game** with the host's address. A machine hosts one match at a time, so the transport always uses the one lobby id `eon-of-realms`: players never see a lobby code. A save keeps the online seats beside it (`<save>.online.json`) and loading it hosts again. The client keeps no autosave: the host's is authoritative. Dev: `-- --autoplay --online --turns=N` and `-- --autoplay --join=127.0.0.1 --turns=N` play two instances against each other and print the final state's MD5.

### 12.3 Determinism & Desync Detection

At the end of every turn the host broadcasts `StateHash` (xxHash of the bincode-serialized `GameState`). A client whose hash differs sends `RequestResync`. Visibility is part of `GameState`, so it is hashed and travels with every snapshot (§18.3).

---

## 13. GDExtension Boundary

### 13.1 Design

`aok-gdext` exposes one Godot class, `GameEngine` (a `RefCounted`), holding a `Frontend`: a `GameSession` (§6.3a) and `Arc<GameData>`.

No Godot type enters `aok-engine`. GDScript cannot read bincode, so commands, configs and views cross as JSON text (serde's encoding of the engine types; GDScript uses `JSON.parse_string` / `JSON.stringify`). Godot's JSON writes every number as a float; the bridge turns integral floats back into integers before deserializing. Saves and state snapshots stay bincode (§10) and cross as `PackedByteArray`.

The frontend never decides what is legal. Each view lists what the selection may do now, every entry carrying the exact `Command` to send back; availability comes from `validate_command` and `aok_engine::query`, so the UI never offers a command `apply_command` would refuse.

### 13.2 Exposed API

```gdscript
# Initialization
func catalog() -> String                         # units, buildings, terrain, techs, civs
func new_match(config_json: String, map_id: String, map_text: String) -> String  # {ok, error, events}
func load_match(save_bytes: PackedByteArray) -> String
func save_match() -> PackedByteArray            # the ActionLog (§10)

# Command submission
func submit_command(command_json: String) -> String   # {ok: bool, error: String, events: [...]}

# AI seats (§14.2): one command per call, once per frame while is_ai_turn()
func is_ai_turn() -> bool
func ai_step() -> String                         # {ok: bool, error: String, events: [...], ended: bool}

# Views (JSON)
func get_terrain() -> String                     # width, height, terrain per tile
func get_view(viewer: int) -> String             # what the viewer's team sees: visibility, units and
                                                 # buildings in sight, map features, players (own
                                                 # resources only), the viewer's message log
func get_unit_actions(unit_id: int) -> String    # stats; for the active player's unit also moves
                                                 # (with paths), attacks (with battle preview), heals,
                                                 # conversions, merges, builds, hero powers, others
func get_building_actions(building_id: int) -> String  # stats; training and research options
func get_player_actions() -> String              # Age Up, cancel research, trade, end turn
func active_player() -> int

# State access
func get_state_snapshot() -> PackedByteArray     # bincode GameState

# Claude seats (§14.13; desktop builds only)
func claude_host(port: int, seats: PackedInt64Array) -> String  # {ok, error, port}
func claude_poll() -> String                     # {events, said, log, connected}; once per frame
func is_claude_turn() -> bool
func claude_stop()
```

`legal_commands(state, data)` lists every command the active player may issue (moves: one per reachable tile, on the cheapest path), `EndTurn` last; the AI (§14) and the random-play test use it.

**Godot signals emitted by `GameEngine`** (emitted from the `GameEvent`s returned by each command; `submit_command` also returns them, for animation):
`unit_died(unit_id)`, `building_destroyed(building_id)`, `audio_event(event_json)`, `message_log_entry(player_id)`, `visibility_updated(team)`, `turn_started(player_id)`, `match_over(winner_player_id)`

### 13.3 Rendering Responsibility

The frontend (`frontend/`, GDScript) renders the views (including the white flags, Mill flags and inactive-building flags, REQUIREMENTS.md §5.6), plays audio on `audio_event`, shows the message log, animates movement and combat, and sends the `Command`s the views offer to `submit_command`. It contains no game logic.

Terrain is drawn from the atlas `Assets/Tiles/Tileset_Map.png`: water (with grass or sand shores) and swamp join their neighbours through 47-tile blob sets, roads through 16-tile sets, using the table `tools/autotile.py` derives from the atlas's edge colours. Unit and building art comes in the original's three styles: Britons and Franks share one, Mongols and Saracens another, the Japanese a third; owners are told apart by player-coloured frames and badges on units and by the colour of a building's HP bar. Most unit art is temporary (ripped from the original, with opaque backgrounds) and is drawn as framed tokens until new sprites replace it. Blackmap and Fog of War use the original's fog pieces (the earlier version's TileSet terrain set 1), a dual grid: each piece is drawn centred on a tile corner by which of the four tiles there are unseen, so unseen areas get soft edges; Fog of War is the same shapes, translucent. Hotseat play hides the map between turns until the next player is ready. Saves go to `user://saves/`, one folder per game (`<map>_<start time>/`, named by its `game.json`): `latest.aok`, rewritten each time a turn passes; `day_DDD_pP.aok`, kept at the end of every turn (day DDD, player P); and the player's own saves, `saved_dayDDD_<time>.aok`. Each save keeps its Claude, RL and online seats and the players' nicknames beside it (`.claude.json`, `.rl.json`, `.online.json`, `.names.json`). Load Game lists the games, each a submenu of its saves. Loading a game's latest save carries on in its folder; loading an earlier one starts a new folder (with the turn saves up to that point), so the original's later saves are kept.

---

## 14. AI Module

The AI aims for strength only. It does not reproduce the original's AI (REQUIREMENTS.md §13.3, DIVERGENCE §18 #26): it may research anything, TREAD_CRANE included, and it chooses hero powers on their merits.

### 14.1 Design Overview

A hand-written AI in two halves:

- **Rules and utilities** decide what to do: the strategy layer once per turn (§14.5), and the economy, which gives Villagers their build tasks and buildings their training (§14.6).
- **Simulate and score** decides how each other unit moves and acts: candidates are applied to the AI's view of the state with `apply_command_undoable` (§6.3b), scored by an evaluation over a feature vector, and undone (§14.7).

Every tunable number lives in data (`data/ai/*.ron`, §14.8), and the evaluation is a trait over a fixed feature vector, so weights can be tuned by self-play later without code changes (§14.10).

The AI lives in `aok-engine/src/ai/`. It reads `GameState` and writes only its own copies; the match advances only through the commands it returns. Only the host runs it (§12.1), so it may use floating point (the module allows `clippy::float_arithmetic`) and need not be deterministic across machines. On one machine it is: its randomness comes from its own PRNG, seeded per turn.

```
ai/
├── mod.rs        # AiPlayer: phases, the turn plan, refusals
├── belief.rs     # belief_state(), EnemyMemory (§14.3)
├── strategy.rs   # Plan: posture, objective, search targets, Villager target, reserve (§14.5)
├── economy.rs    # build tasks, Villager commands, training, research, Age Up, trading (§14.6)
├── tactics.rs    # per-unit candidates, simulation and scoring (§14.7)
├── features.rs   # Feature, Features, extract_features()
├── eval.rs       # Evaluator, LinearEvaluator
├── influence.rs  # Threat grids
├── paths.rs      # DistanceField per unit kind, FieldCache
├── values.rs     # unit and building worth
└── weights.rs    # AiData, AiWeights, StrategyWeights, AiSearch
```

### 14.2 AiPlayer

One stateful controller per AI seat, held by whoever runs the match (`Frontend` §13.1, `MatchServer` §12.1, `aok-sim` §14.9):

```rust
impl AiPlayer {
    pub fn new(player: PlayerId, match_id: u64, personality: AiPersonality, difficulty: Difficulty, ai: &AiData) -> Self
    pub fn for_seat(state: &GameState, player: PlayerId, ai: &AiData) -> Option<Self>  // None for a human seat
    /// The next command for this player's turn; EndTurn once the turn is done.
    pub fn next_command(&mut self, state: &GameState, data: &GameData) -> Command
    /// The engine refused `cmd`: Hidden (the AI's view allowed it) or Bug.
    pub fn refused(&mut self, state: &GameState, data: &GameData, cmd: &Command) -> Refusal
    pub fn set_evaluator(&mut self, eval: Box<dyn Evaluator>)
}
```

The caller submits each command and calls again until it submits the `EndTurn`. `AiPlayer` is not saved; a loaded match gets fresh AIs (their enemy memory starts empty).

**Each call** updates the AI's memory of enemy buildings, builds its belief state (§14.3), and does a bounded amount of work: one start-of-turn command, one unit's decision, or one building's training. What the previous command revealed (an ambush, a Ruin's outcome) is therefore in the next decision's view, with no separate replanning step.

**A turn** runs in phases, the first call also running the strategy layer and listing the build tasks:

1. **Start:** Age Up if possible and affordable, else a research, else a Town Center wall level (walls option: when defending, or with 600 of each to spare), else a trade, one per call (at most 8).
2. **Fire** (building attacks option): each own Tower, Castle and TC fires at the target that loses the most worth, a kill counting double (`tactics::building_fire`), before any unit moves.
3. **Units**, in order: heroes, ranged, melee, Monks, Villagers; within a class, units on own buildings first, to free spawn tiles. A Villager takes a build task (§14.6); any other unit is decided by the tactics (§14.7). A decision of a move and an action returns the move, then the action on the next call if it is still valid.
4. **Production:** each own building in turn may train one unit (§14.6).
5. `EndTurn`.

Every command is validated on the belief state before it is returned. If the engine still refuses it (something hidden was in the way), the AI is told through `refused`, which classifies it and, for a building site, blocks the site for the rest of the match; the AI then moves on, so a refusal never stalls a turn.

**Reproducibility:** the AI's PRNG is reseeded at the start of each turn from `match_id`, `round_number` and the seat (splitmix64), so an AI-vs-AI match replays the same from its seed (tested in `aok-sim`).

### 14.3 Honesty: Fog of War and the PRNG

The AI plays by what a human of its team could know, by construction: all its reasoning reads a **belief state**, never the raw `GameState`.

```rust
pub fn belief_state(state: &GameState, data: &GameData, player: PlayerId, memory: &EnemyMemory, prng: &mut PrngState) -> GameState
```

It copies the state (about 50 µs on the worst-case map, §25.4) and:

- removes every enemy unit on a tile not `Visible` to the player's team;
- removes every enemy building not in sight and adds back the ones `EnemyMemory` last saw (a human remembers them; the engine does not store them). The memory updates every call: buildings in sight are remembered as they are, and remembered ones whose tiles are in sight but which are gone are forgotten;
- replaces `state.prng` with a draw from the AI's own PRNG, so simulations cannot see future conversion rolls, Ruins, random events or Market offers.

`AiPlayer` then runs `refresh_visibility` on the copy, so the enemy teams' sight indexes (§8.2) match the units the copy kept; otherwise every simulated command would re-flood them.

The belief keeps enemy players' resources and techs, which the AI does not read: its features (§14.7) use only its own player's figures and what is on the map.

### 14.4 Simulation and Branching

The tactics explore candidates by applying them to the belief state with `apply_command_undoable` and undoing them (§6.3b), never copying the state per branch. On the worst-case benchmark state one step costs about 31 µs (apply, then undo) against 87 µs (copy, then apply). Candidates are pre-filtered by cheap tests before any simulation (§14.7).

### 14.5 Strategy Layer

`strategy::make_plan`, once per turn on the belief state, produces a `Plan`:

- **Posture.** `Defend` when enemy combat units are within 8 tiles of home and the AI's army is not worth `attack_ratio` times theirs; `Attack` when its army is worth at least `attack_ratio` times the enemy army it knows of and it has `min_attack_units` combat units; otherwise `Build`, gathering at home. A player at its unit cap with more than 6000 food and gold banked attacks whatever its caution: it has nothing better to spend on.
- **Home:** its first Town Center, else its first unit's tile; under Wonder victory its own Wonder, which must be held.
- **Objective:** under Wonder victory the nearest known enemy Wonder first; then the nearest known enemy Town Center or Castle, else building, else combat unit.
- **Search targets** for when no enemy is known: home mirrored through the map's centre (maps put starts opposite each other), then never-seen tiles far from home and from each other (up to 6, at least 8 apart), then half-remembered ones.
- **Villagers wanted:** `villagers_per_town` per Town Center, at most `max_villagers` and at most a third of the unit cap: as the cap fills, Villagers make room for the army.
- **Reserve:** food and gold held back once an Age Up is one tech away (`age_up_reserve_pct` of its cost).
- **Town sites:** the 12 best tiles for a new Town Center: explored, allowed terrain, not on a resource or relic, at the spacing from every known TC and white flag, scored by nearby wheat and gold and closeness to home.

### 14.6 Economy

**Build tasks** (`economy::build_tasks`, once per turn) list every worthwhile (kind, tile, priority), each site checked with the engine's own `site_valid` (`systems/building.rs`: placement minus the builder checks, so the AI never plans what the engine would refuse, caps included):

| Priority | Task |
|---|---|
| 100 | The first Town Center, at the best town sites |
| 80 / 58 | A Mill on wheat near an own TC (the first / more) |
| 78 / 62 | A Mine on gold near an own TC (the first / more) |
| 55 | Farms on the cardinals of own completed Mills |
| 50 | More Town Centers, up to `towns_wanted`, or whenever rich (2000 food, 1500 gold) |
| 25–60, +10 per current-age tech, +20 when rich | One of each town building (Barracks, Archery Range, Stable, Blacksmith, Market, University, Siege Workshop, Church), on the cardinals of own completed TCs |
| 35 | Towers on TC diagonals, up to `towers_per_town` |
| 70 | Another Church when a Monk carries a relic and no own Church has room (a Church holds one) |
| `castle_priority` (−10 per Castle owned) | Castles from the Castle Age, up to one per completed TC (the cap), anchored 2–4 tiles from a town, nearest the objective first |
| `wonder_priority`, a third of it under Conquest | A Wonder in the Imperial Age: under Wonder victory always; under Conquest only when very rich (4000 food, 3000 gold), as income |

Income raises the unit cap (REQUIREMENTS.md §5.7), so every Mill, Mine and Farm near a town is worth building. A building that offers techs of the current age gains priority, since those techs gate the next Age Up. A 2×2 building (Castle, Wonder) is built from any of its four tiles, and its whole footprint is claimed.

**Villagers** (`villager_commands`): a Villager on an own unfinished building stays, so it completes at the next turn start. One whose tile is in danger (risk over 0.5, §14.7) retreats toward home. Otherwise it takes the best affordable unclaimed task by priority and distance, claiming the tile (and, for one-of-a-kind buildings and Town Centers, the kind) for the turn. It builds where it stands, moves there and builds if the site is in reach, or walks toward it. The first Town Center may be walked to before it is affordable.

**Training** (`training_command`): a building trains only if its spawn tile is free and the player is below its cap. A Church offers a dead hero first; a Town Center trains Villagers up to the wanted number. Military buildings train once some economy stands (a completed TC and two Villagers) or when defending, within a per-turn military budget (`army_share_pct` of what is spendable after the reserve). The unit is the best value for its cost against the enemy mix the AI has seen: √(ATK × DEF), more for range and speed, adjusted by the type table both ways (§7.3), by the buildings matchup when attacking, and by its abilities (`ability_worth`; abilities against cavalry in proportion to the enemy's cavalry). Market hires compete on the same terms, surcharge included. Monks: one to heal, or up to `max_monks` while relics lie on the map; then a Church trains a Monk before anything else, and soldiers leave it a slot under the unit cap.

**Research and Age Up** (`turn_start_command`): Age Up as soon as it is allowed and affordable. Otherwise the best affordable tech (300 of each resource kept besides the reserve) by worth: +6 if it counts toward the next Age Up, plus per effect (income +5, unit stats +2.5, cost and move +2, …), minus cost / 400.

**Trading:** whenever one resource exceeds the other by 800 plus the price, buy 100 of the poorer.

### 14.7 Features, Evaluation and Tactics

```rust
pub enum Feature { OwnArmy, OwnVillagers, OwnSupport, EnemyArmy, EnemyCivilians, OwnBuildings, EnemyBuildings,
    OwnAnchors, EnemyAnchors, FoodIncome, GoldIncome, Food, Gold, Techs, Age, PendingResearch, PendingAgeUp,
    UnitCapRoom, Exposure, EnemyExposure, Explored, InSight, Relics, EnemiesDefeated, Defeated }
pub fn extract_features(belief: &GameState, data: &GameData, player: PlayerId) -> Features  // [f32; Feature::COUNT]

pub trait Evaluator: Send + Sync { fn evaluate(&self, features: &Features) -> f32; }
pub struct LinearEvaluator { pub weights: [f32; Feature::COUNT] }  // from AiWeights::eval
```

Worths are cost × HP / 100 in hundreds (heroes at their Castle Age respawn cost; Town Centers and Castles double). `Exposure` and `EnemyExposure` use **threat grids** (`influence.rs`), recomputed on each scored state, so a simulated kill also removes the danger the victim posed: each unit spreads its effective ATK × HP to every tile within half its move points plus its range, and a unit's risk on a tile is `threat / (threat + 2 × DEF)`. `Explored` and `InSight` count the team's seen and visible tiles; they make units scout, which is how an AI finds its enemy (without them, an AI with random noise beat a deterministic one 2 to 1, by wandering).

**Tactics** (`Tactics::decide`), for one non-Villager unit:

1. **Goal:** for a Monk carrying a relic, the nearest own working Church with room; for a Monk otherwise, the nearest relic on the map, if any. For the rest, the objective when attacking (or one of the search targets, spread by unit id, while no enemy is known); home when gathering or defending and more than 4 tiles away; the fastest combat unit scouts the search targets while the AI is building up.
2. **End tiles:** where it stands; the `simulate_top` reachable tiles with the most progress toward the goal less risk; and every reachable tile within range (+1) of something to act on: enemies, wounded friends and relics for a Monk, own Churches for a relic carrier.
3. **Candidates:** for each end tile, the move alone and the move plus each plausible action there (attack, heal, convert, take or give a relic); a hero's powers where it stands. Pre-scored by safety and options, capped at 4 × `simulate_top`.
4. **Scoring:** each candidate is applied undoably to the belief state; the score is the evaluation's change, plus the expected gain of a conversion (chance × twice the target's worth: the AI cannot see the roll, so it is not simulated), plus a kill bonus (`kill_bonus` × the target's worth), plus the worth of ATK/DEF buffs a hero power gave (which the features do not see), plus `progress` × the unit's worth × move points gained toward the goal, plus noise (`noise_pct`). A refused candidate is dropped.
5. The best candidate wins if it beats staying put (score 0 plus noise).

**Distance fields** (`paths.rs`) measure progress: Dijkstra from the goal with the engine's own move costs for the unit's kind (`tile_move_cost`), a tile costing more than the unit's move points being impassable (a unit moves once a turn, so it could never enter it). Fields are cached per turn by (kind, speed, goal). A generic field sent units against mountain ranges they could not cross.

### 14.8 Weights and Difficulty

```rust
pub struct AiWeights { pub eval: BTreeMap<Feature, f32>, pub strategy: StrategyWeights }   // data/ai/personalities.ron
pub struct StrategyWeights { villagers_per_town, max_villagers, towns_wanted, army_share_pct, attack_ratio,
    min_attack_units, towers_per_town, age_up_reserve_pct, max_monks, castle_priority, wonder_priority,
    ability_worth: BTreeMap<Ability, f32>, progress, kill_bonus }
pub struct AiSearch { pub simulate_top: u16, pub noise_pct: u8, pub effort_pct: u8 }           // data/ai/difficulties.ron
```

`AiData::load` reads the shipped files (`include_str!`; a unit test checks they parse); `AiData::from_sources` takes any text, and `aok-sim` takes `--personalities FILE` and `--difficulties FILE`. No AI decision uses a tunable constant written in code; the constants left in code are structural (radii, the number of search targets).

Personalities differ only in weights: Attila values enemy losses more, minds danger less, wants fewer Villagers and towns and attacks at a lower ratio; Turtle builds Towers, more Villagers and towns, minds danger more and attacks late; Ave sits between them.

Difficulty never changes the rules (cheats are separate, §14.11). It sets how widely the tactics search (`simulate_top` 3 / 6 / 12), how much random noise blurs their choices (40 / 10 / 0 %), and how diligent the economy is (`effort_pct` 60 / 85 / 100: the chance each Villager task, each building's training and the turn's research is taken up). Measured with `aok-sim` on arabia, Ave against Ave, 80 matches each with seats swapped: Hard beats Medium 43–26, Medium beats Easy 53–13, Hard beats Easy 52–20. Without `effort_pct`, Medium and Easy were level: the economy decides more games than the tactics.

### 14.9 Headless Runner

`aok-sim` (a library and a binary) plays AI-vs-AI matches with no Godot and no network:

```
aok-sim play --map NAME|random:STYLE[:SIDE] --players attila:hard,ave:medium[:civ] [--seeds A..B] [--threads N]
             [--max-rounds R] [--age AGE] [--cheats SEAT:INCOME:CAP] [--maps-dir DIR] [--out results.jsonl]
             [--personalities FILE] [--difficulties FILE] [--trace on] [--victory conquest|wonder]
             [--options garrison,fire,walls,wrap,convert]
```

Matches run in parallel from their seeds, every seat an AI; with no human, a match ends only when one team is left (REQUIREMENTS.md §13.6). Each match writes a JSON line: seed, map, seats, winner, ranking, rounds, and per seat the score, units, buildings, age, Ruins explored, commands, AI time per turn (mean and max), and `uses`: Castles and Wonders placed, Market hires, Monks trained, relics donated and conversions tried. The summary prints wins and uses per seat.

**A/B tests** use one binary: a personalities file in which one personality is a copy of another with a single weight changed (a feature off, say), played against it with seats swapped. Measured this way on generated 40×40 maps (60 matches per map): Castles and Wonders 41–34 under Conquest; counting abilities 71–61; Monks for relics level; Wonders under Wonder victory 47–13. On arabia every such test came out level, the result following the seat (civilization and start), not the change. `--trace on` prints every command and each player's holdings each turn.

A match **fails** when the engine refuses a command the AI's own view allowed not (`Refusal::Bug`), when a turn passes 600 commands (a stall), or on a setup error; refusals caused by hidden information are counted separately (`hidden_refusals`), not failures. The binary exits with 1 on any failure.

Uses:

- **CI smoke test** (`aok-sim` unit tests, part of `cargo test`): short matches with every personality on a shipped map and two generated ones, no failure allowed; and a same-seed replay check.
- **Strength regression** (manual): the difficulty table of §14.8.
- **Map fairness** (TODO.txt §5): each start played from both sides.
- **Tuning** (§14.10). A 60-round match on a small map takes a fraction of a second.

### 14.10 Learning Scaffolding

The hand-written AI ships first; these make tuning possible without rework:

- **Weights as data** (§14.8) and a **swappable `Evaluator`** (`AiPlayer::set_evaluator`): a tuned weight file or a learned evaluator drops in.
- **The runner** scores any weight file against another over fixed seeds, which is all an evolutionary optimiser needs.
- **`aok-sim tune`** (`aok-sim/src/tune.rs`; how to run it: `aok-sim/README.md`) tunes one personality by separable CMA-ES. A candidate is a point in a normalised space, each tuned field moving as `base + x × scale` within bounds (feature weights keep their sign; integer fields round); `fields()` lists what is tuned and how. A candidate's fitness is its points per match (win 1, draw its score share) against the baseline weights: every opponent personality, the same seeds, maps and civilization pairs for all candidates, each seed from both sides. After each generation the distribution's mean is written as a complete `personalities.ron`, with the optimiser state for `--resume on`; every few generations the mean is validated on seeds training never uses. Defaults: 55 parameters, 16 candidates, 36 matches each, about 600 matches a generation.
- **`aok-rl`** (§14.12): the whole game as an RL environment, for learned policies.

### 14.11 AI Cheats


Optional per-player bonuses that are part of the rules, so they live in `PlayerConfig` and are saved with the state (§18.1). They reproduce the original's `SetAICheatsCommand`:

```rust
pub struct AiCheats {
    pub income_bonus:   i16,  // added to both food and gold income each turn; income never drops below 0
    pub unit_cap_bonus: i16,  // added to the unit cap before the 7..max_cap clamp
}
```

Set in the match setup for each AI player; default zero (`#[serde(default)]`, so older configs load); `GameState::new` rejects them on a human player (`SetupError::CheatsOnHuman`). Implemented in `calculate_turn_income`, which lists the bonus as `IncomeSource::AiBonus`, and `unit_cap`. The income bonus counts toward the income that sets the unit cap and the score, as in the original (REQUIREMENTS.md §5.7, §13.3). The AI does not know it cheats: the bonuses are only state it reads like any other.

### 14.12 Policy Learning (`aok-rl`)

A learned policy plays every command itself; `aok-rl/README.md` has how to train one.

- **Environment** (`aok-rl/src/env.rs`): one match; seats are `agent` (an outside policy) or a scripted `AiPlayer`, which plays its whole turn inside. The environment runs to the next agent decision and returns it (AEC style: in self-play the agent seats take turns). An agent's turn is a sequence of single commands ending with `EndTurn`; `max_commands_per_turn` ends a turn that does not.
- **Honesty:** observations and actions come from the seat's belief state (§14.3) with the seat's own `EnemyMemory`. The actions are `legal_commands` of the belief state; one the real state refuses (something unseen in the way) is counted as a hidden refusal and left out of that turn's later decisions.
- **Observations** (`encode.rs`): categorical and numeric planes on a fixed `obs_size` grid, plus globals including the 25 features of §14.7. **Actions** (`action.rs`): each legal command as `[type, item, actor x, y, target x, y]` plus path length, costs and target HP.
- **Rewards:** ±1 for the match, optional draw reward by score share, optional potential-based shaping by the hand-written evaluation.
- **Expert:** an `AiPlayer` shadows each agent seat; its choice is found among the actions (the same command, or a move of the same unit to the same tile) for imitation, and `step(-1)` plays it.
- **Python** (`python` feature, maturin): `VecEnv` steps environments in parallel threads with the GIL released. PyTorch scripts: demonstration collection, behaviour cloning, PPO against a scripted AI or a pool of past snapshots, evaluation. The network scores each legal action from CNN features at its actor's and target's tiles (a pointer over the legal commands).
- Not built yet: running a trained policy in the game (ONNX export and a Rust `PolicyPlayer`).

### 14.13 Claude Seats (`aok-claude`)

A seat whose controller is Claude is played by Claude Code. To the engine it is a human seat (`is_ai: false`); whatever runs the match serves it:

```
Claude Code ──stdio, MCP──▶ aok-claude mcp ──TCP 127.0.0.1:47474, JSON lines──▶ Link ──▶ GameSession
 (/play skill)               (relay; .mcp.json)                                  (in the game, polled each frame)
```

- **`Link`** (`link.rs`): a non-blocking TCP server that the game polls once per frame, as it steps the AI (`GameEngine.claude_poll`). A connection says hello (protocol version, optional seat; else the first Claude seat not taken), then sends tool calls. `wait_for_turn` is held until the seat's turn, the match's end or the request's deadline (45 s; the relay asks again), so neither side blocks. Claude Code may connect before or after the match starts and reconnect at will: the seat's memory lives in the `Link`.
- **Relay** (`mcp.rs`, `aok-claude mcp`): MCP over stdio, written by hand (`initialize`, `tools/list`, `tools/call`, `ping`). It holds nothing but the connection.
- **Tools:** `wait_for_turn`, `briefing`, `map`, `inspect`, `act`, `end_turn`, `catalog` (`tools.rs`). `act` and `end_turn` are refused outside the seat's turn.

**What Claude reads** (`seat.rs`, `reach.rs`, `text.rs`) is text built from the seat's belief state (§14.3) with its own `EnemyMemory` and last-seen enemy units, so it knows what a person in the seat could know:

- The engine computes; Claude chooses. Every attack, conversion, heal, merge and relic move a unit can make this turn is simulated on the belief state (`apply_command_undoable`, then `undo`) and shown with the engine's exact preview, from the best tile. Threats are each visible enemy's full-speed reach plus its range. Build sites come from `site_valid`. LLMs are poor at counting tiles and at combat arithmetic; they never have to do either.
- Entities by id and coordinates (`u12 Knights (10,4) hills 80hp | ATK 200 DEF 200 rng 1 mv 10 | ready`). Maps have one glyph per tile and coordinate rulers, and come on request; anything precise (reachable tiles) is a list.
- Progressive detail: `briefing` every turn (forces with their best options, research and Age Up status, enemies and threats, free wheat and gold), `inspect` for one unit, building or tile, `map`, and `catalog` (a rules digest and the data tables).
- Memory across turns: the notes given to `end_turn` come back in the next briefing, with what happened since (losses, damage, the message log). They keep a long match coherent when Claude Code compacts its context.

**Orders** (`orders.rs`) are intents: `{"unit": "u12", "attack": "u40"}`, `{"unit": "u3", "build": "MILL", "at": [5, 7]}`, `{"unit": "u7", "toward": [30, 12]}`. An order that needs a move first gets it: the best tile for an attack by its preview, the nearest for the rest, the most progress for `toward` (a `DistanceField`, §14.7). Moves go through `GameSession::submit_move` and acts through `submit`, as the UI sends them, so the move rules of REQUIREMENTS.md §7.8 hold. A batch stops at the first refusal or surprise (an ambush, a loss, or new enemies in sight within 10 tiles of a unit with orders still to run) and reports the rest as not done.

**Godot:** the menu offers Claude as a seat controller; `Session` serves the seats (`claude_host`, port 47474 or `AOK_CLAUDE_PORT`) and keeps them beside a save (`<slot>.claude.json`); the match screen polls every frame, plays Claude's events, and shows its status and what it `say`s.

**Without Godot:** `aok-claude host` runs a match with scripted AIs inline and Claude seats over the port. `aok-claude autoplay` plays a seat with a fresh `claude -p` per turn: bounded context, the notes carrying the plan. Its relay runs with `--one-turn`, refusing calls after `end_turn`, so a session cannot play on into later turns; a turn counts as unplayed only while the round it started in is still open. `--log FILE` keeps each session's usage.

### 14.14 RL Seats

A seat can be played by a trained checkpoint (§14.12). To the engine it is a human seat (`is_ai: false`); the game plays its commands one per frame, as it steps an AI seat:

```
GameSession ◀── RlLink (aok-gdext/src/rl.rs) ──TCP 127.0.0.1, header line + arrays──▶ python -m aokrl.serve
                 PolicySeat builds each decision                                          (the .venv, GPU)
```

- **`PolicySeat`** (`aok-rl/src/seat.rs`): the seat's `EnemyMemory`, last-seen enemy units and belief PRNG; `decide` returns the observation and legal actions, `take` the chosen command, `refused` leaves a refused command out for the rest of the turn. `Env` builds its agent observations through the same function (`seat::view`), so a checkpoint plays in the game as it was rated (test: `a_policy_seat_sees_what_the_agent_seat_sees`).
- **Sidecar** (`aokrl/serve.py`): the game starts it on a free port; it loads each checkpoint once and samples the action, as the benchmark does. One decision is a JSON header line with the array shapes, then the arrays as bytes; the answer is `{"action": k}`, with the seconds it took and, when the turn was searched for it, why (`plan`). If it fails, the game drops it and its seats are played by hand.
- **`GameEngine`:** `rl_host(python, package_dir, seats_json)`, `rl_stop()`; `is_ai_turn` covers RL seats, and `ai_step` returns no events while the policy thinks.
- **Models** (`Assets/rl_models/models.json`): `{map, elo, file, max_rounds}` per checkpoint. Each was trained for one map and is offered only on it, at roughly 100 Elo steps; the Elo is on that map's benchmark (the scripted AIs there, Ave Hard at 1500). `max_rounds` is the round limit it was trained with, which scales the round in its observation. A full-game checkpoint (model 1) has `maps: "legacy"` in place of `map`: it is offered on every original map (`is_legacy`) that has no checkpoints of its own, in matches of `players` seats (2), with `map_max_rounds` overriding `max_rounds` per map; its Elo is on the legacy benchmark. `option_globals` (default false) says whether its observation has the match-option features.

**Godot:** the menu adds the map's checkpoints to each seat's controllers ("RL Agincourt 1831", "RL Full game 1718"); `Session` starts the sidecar with the match and keeps the seats beside a save (`<slot>.rl.json`, by file and Elo, with the round limit used). Desktop only: it needs the project's Python environment.

**Turn times:** `Session` appends one JSON line per computer turn (scripted or RL) to `ai_turns.jsonl` in the game's save folder: `day`, `player` (from 1), `by` (the checkpoint's file, or `AI`), `seconds` computing (without playback, or starting and loading the checkpoint), `orders`, `replans`, and `plans`, one entry per turn search: `reason` (`turn start`, `surprise`, `illegal`: the next planned order was no longer possible, `plan used up`), `seconds`, `after_orders`, and for a surprise the `[x, y]` tiles of the `new_units` and `new_buildings` that came into sight.

---

## 15. PRNG

```rust
pub struct PrngState {
    state: u64,
}

impl PrngState {
    pub fn from_seed(seed: u64) -> Self                  // 0 is replaced by a fixed non-zero constant
    pub fn next_u64(&mut self) -> u64                    // xorshift64 (13, 7, 17)
    pub fn pick_one(&mut self, n: u32) -> u32            // next_u64() % n: uniform in [0, n)
    pub fn roll_percent(&mut self, pct: u32) -> bool     // pick_one(100) < pct
    pub fn pick_weighted(&mut self, weights: &[u32]) -> usize  // one draw; ruin outcomes
}
```

xorshift64: period 2^64−1, integer-only. A zero state never changes, so `from_seed` never produces one. `GameState::new` seeds it from `MatchConfig.seed`. Every roll is one `next_u64` call, so the number of draws, not their meaning, fixes the sequence.

The state is part of `GameState`. Each `ActionEntry` records a `prng_snapshot` taken before the command runs.

The game PRNG is used only for ruin outcomes, conversion rolls, random events, and Market offers. The AI's generator is separate, and the AI never simulates with the game's (§14.3).

---

## 16. Performance Contracts

From REQUIREMENTS.md §16.2:

| Requirement                | Target            | Approach                                                                              |
|----------------------------|-------------------|---------------------------------------------------------------------------------------|
| Single `apply_command`     | < 16 ms           | No I/O beyond `GameSession`'s append callback (§10.2); worst case is `StartOfTurn`               |
| Pathfinding on 200×200 map | < 5 ms            | Dijkstra bounded by the unit's move points (§8.1)                                     |
| Vision recompute           | < 5 ms per team   | Sight BFS with flat bitset visibility accumulator; early exit at budget exhaustion    |
| State serialization (full) | < 5 ms            | `bincode` on `GameState`; pre-allocated buffer                                        |
| State copy                 | < 0.2 ms          | Terrain shared through an `Arc` (§5.4); dense tile grids                              |
| AI turn, Hard (§14.2)      | < 100 ms + 10 ms per own unit or building + 1 ms per visible enemy object | At most 4 × `simulate_top` simulated candidates per unit, pre-filtered by cheap tests; undo instead of copies (§14.4). Measured with `aok-sim`: 2–17 ms mean, 165 ms worst, on 40×40 two-player maps |
| One `AiPlayer::next_command` call | < 50 ms    | One unit's search, or the per-turn strategy pass, per call (§14.2)                  |

The engine is single-threaded with no async I/O. The AI targets are for a native release build; the web build is slower and spreads the AI's calls over frames (§14.2). Easy and Medium simulate fewer candidates (§14.8).

---

## 17. Out of Scope

- **Audio assets.** The engine emits `AudioEvent`s; playback is `aok-gdext`'s job.
- **Modding tooling.** Mods are data file edits; no mod UI, schema editor, or packaging.
- **Campaign editor.**
- **Player authentication.** Players join by lobby ID; no accounts or matchmaking.
- **Anti-cheat.** Clients hold full state (§12.1).
- **UI/UX design.** Scene layout, animation, art, and HUD belong to the frontend.

---

## 18. Remaining Type Definitions

### 18.1 MatchConfig

```rust
pub struct MatchConfig {
    pub match_id:          u64,
    pub seed:              u64,                // seeds the game PRNG (§15)
    pub mode:              MatchMode,
    pub map_id:            Option<MapId>,
    pub map_seed:          u64,
    pub player_configs:    Vec<PlayerConfig>,  // length 1–4; entry i is PlayerId(i)
    pub starting_age:      Age,
    pub victory_condition: VictoryCondition,
    pub blackmap:          bool,
    pub fog_of_war:        bool,
    pub heroes_enabled:    bool,
    pub civ_specials:      bool,
    pub random_events:     bool,
    pub bonus_units:       bool,               // opt-in; always false in campaigns (REQUIREMENTS.md §18 #21)
    pub garrison_bonus:    bool,               // opt-in; always false in campaigns (REQUIREMENTS.md §18 #17)
    pub building_attacks:  bool,               // opt-in: Towers, Castles, TCs fire (REQUIREMENTS.md §9.6)
    pub tc_walls:          bool,               // opt-in: Town Center walls (REQUIREMENTS.md §5.12)
    pub wrap_map:          bool,               // opt-in: east–west wrap (REQUIREMENTS.md §4.5)
    pub hero_conversion:   bool,               // opt-in: Joan converts through Command::Convert (REQUIREMENTS.md §10.4)
    pub experiments:       ExperimentFlags,
}

pub enum MatchMode {
    SinglePlayerScenario,
    Campaign { civ: CivId, mission_index: u8 },
    Hotseat,
    Online   { lobby_id: String },
}

pub struct PlayerConfig {
    pub civ:         CivId,
    pub is_ai:       bool,
    pub personality: Option<AiPersonality>,
    pub difficulty:  Option<Difficulty>,
    pub ai_cheats:   AiCheats,  // §14.11; zero unless set for an AI player
    pub team:        u8,   // 0 = FFA; shared value = allied
}

pub enum VictoryCondition {
    Conquest,
    Wonder    { rounds_required: u32 },  // 15; wins when rounds_elapsed > rounds_required
    TimeLimit { rounds: u32 },           // 25, 35 or 45 "days" in the UI
}

pub type ExperimentFlags = FlagSet<Experiment>;  // §4.1
pub enum Experiment { Naval, LastTown }
```

In every mode, a player is eliminated when they have no units, no Town Centers and no Castles, unfinished ones included (REQUIREMENTS.md §13.6); `defeated_round` is set. Elimination is checked at each round rollover and after every battle, conversion and hero-power kill; the match ends when only one team has players left, or when every player with `is_ai == false` has `defeated_round` set (REQUIREMENTS.md §13.6). A defeated player keeps its buildings (no income: `EndTurn` skips its turns) and is skipped in turn order; the frontend shows a defeated local human `full_visibility_map` (§11.4). At match end players are ranked by `defeated_round` (None highest, later rounds higher), then by `score.total` (§21); the first is the winner.

With `Experiment::LastTown` in `MatchConfig::experiments` the match also ends, in every victory condition, once only one team has a working Town Center or a Villager (`teams_with_a_town`), marking the other teams' players defeated. `use_last_town` sets it on the seed state of a new match (`Frontend::new_match`, the Claude host) unless a team starts with neither or the mission has goals. It is a flag so that saves, which replay their log, keep the rule they were played with. `aok-sim` and the RL environment call `setup_match` alone and so play without it; an RL seat's search belief drops it, since the seat rarely sees every enemy Villager.

### 18.2 CivRecord

```rust
pub struct CivRecord {
    pub id:                 CivId,
    pub hero_unit:          UnitKind,
    pub special_unit:       UnitKind,
    pub special_unit_elite: UnitKind,
    pub hero_age_stats:     BTreeMap<Age, HeroAgeStat>,  // every age (checked at load); REQUIREMENTS.md §8.2
    pub cost_modifiers:     Vec<CostModifierEntry>,
    pub resource_bonus:     ResourceBonus,
}

pub struct HeroAgeStat {
    pub atk:       u32,
    pub def:       u32,
    pub cost_food: u32,  // respawn cost in this age (REQUIREMENTS.md §8.4); Dark/Feudal never used;
                         // Mongol Castle = Castle form, not the ROM's Imperial (DIVERGENCE §18 #18)
    pub cost_gold: u32,
}

/// delta < 0 = discount; > 0 = upcharge. Magnitudes: REQUIREMENTS.md §2.2.
pub struct CostModifierEntry {
    pub target:     CostModifierTarget,
    pub food_delta: i32,
    pub gold_delta: i32,
}

pub enum CostModifierTarget {
    Unit     (UnitKind),
    Building (BuildingKind),
    Tech     (TechId),
    Type     (UnitType),
}

pub enum ResourceBonus {
    GoldIncomePct    { pct: i32 },     // Britons, Saracens: +5 on every gold building (not relics)
    FoodIncomePct    { pct: i32 },     // Franks, Japanese:  +5 on every food building
    ResearchCostFlat { delta: i32 },   // Mongols: −15, on food and on gold, per research
}
```

With `civ_specials` off, `cost_modifiers` and `resource_bonus` are ignored (REQUIREMENTS.md §13.2).

### 18.3 VisibilityMap

```rust
pub struct VisibilityMap {
    pub tiles: Vec<VisibilityState>,  // flat row-major; index = y * width + x
}

pub enum VisibilityState {
    Blackmap,   // never seen; terrain and units hidden
    FogOfWar,   // previously seen; terrain visible, units/buildings hidden
    Visible,    // currently in sight range of at least one friendly source
}
```

`GameState.visibility` holds one map per team. It starts all-Blackmap in `GameState::new` and is updated by `recompute_visibility` (§8.2). It is serialized and hashed like the rest of `GameState`: attack, conversion and placement validity depend on it, and Fog memory cannot be rebuilt from the current state. A 200×200 map is 40 KB per team. SPIES handling: §8.2 step 4.

`TeamId` is derived from `PlayerConfig.team`: players sharing a non-zero value share a `TeamId`; a player with `team == 0` (free-for-all) gets a `TeamId` of its own.

### 18.4 BattleBreakdown

Backs the pre-battle preview (REQUIREMENTS.md §9.2).

```rust
pub struct BattleBreakdown {
    pub attacker:     SideBreakdown,
    pub defender:     SideBreakdown,
    pub favorability: Favorability,
}

pub struct SideBreakdown {
    pub current_hp:    u32,
    pub predicted_hp:  u32,
    pub effective_atk: u32,                  // of its first strike; 0 if it does not strike
    pub effective_def: u32,
    pub atk_modifiers: Vec<ModifierSource>,  // §7.1, labelled terms
    pub def_modifiers: Vec<ModifierSource>,
    pub strikes_first: bool,
}

/// Which side loses less HP: Favorable for the attacker if the defender loses more.
pub enum Favorability { Favorable, Unfavorable, Even }
```

### 18.5 PendingResearch

```rust
/// Held in PlayerState.pending_research; at most one per player.
pub struct PendingResearch {
    pub kind:        PendingKind,
    pub ready_after: u32,  // round_number at submission; effect active when state.round_number > ready_after
    pub paid:        ResourceCost,  // exactly what was deducted; the CancelResearch refund (§8.6)
}

pub enum PendingKind { Tech(TechId), AgeAdvance }
```

Hero respawn is a `TrainUnit` at a Church, offered by `church_training_offer` (§8.9).

### 18.6 ResourceCost

```rust
#[derive(Clone, Copy, Default, Serialize, Deserialize)]
pub struct ResourceCost {
    pub food: u32,
    pub gold: u32,
}

impl ResourceCost {
    pub fn is_zero(self) -> bool { self.food == 0 && self.gold == 0 }
}
```

### 18.7 BuildingInstance

```rust
pub struct BuildingInstance {
    pub id:              BuildingId,
    pub kind:            BuildingKind,
    pub owner:           PlayerId,
    pub hp:              u32,                  // 0..=100; 0 = destroyed
    pub pos:             TilePos,              // top-left tile for 2×2 buildings
    pub has_relic:       bool,                 // Church only; at most one relic (REQUIREMENTS.md §10.2)
    pub market_offer:    Option<MarketOffer>,  // Some only for MARKET buildings
    pub anchor_id:       Option<BuildingId>,   // town building → its TC; Farm → its Mill (§19.2)
    pub is_complete:     bool,                 // false = unfinished: no income, training or research (§6.4)
    pub placed_this_turn:bool,                 // blocks completion in the turn of placement
    pub is_active:       bool,                 // false = inactive after its anchor was destroyed (§19.2)
    pub has_fired:       bool,                 // building attacks: fired this turn; cleared at its owner's turn start
    pub wall_level:      u8,                   // TC walls, 0..=WALL_MAX_LEVEL (3)
}

pub struct MarketOffer {
    pub units: [UnitKind; 3],
}
```

All four tiles of a 2×2 building map to the same `BuildingId` in `MapState.buildings`.

### 18.8 WonderTimer

```rust
pub struct WonderTimer {
    pub owner:          PlayerId,
    pub building_id:    BuildingId,
    pub rounds_required: u32,
    pub rounds_elapsed:  u32,  // incremented on each round rollover once the Wonder is complete
}
```

At most one per player. Rules: §20.

---

## 19. Building Construction & Capture

### 19.1 Placement Validation

`placement_valid(state, data, builder_id, kind, pos) -> Result<(), PlacementError>` is pure and called by `validate_command` and `query_build_positions`. It enforces REQUIREMENTS.md §5.4, §5.4a, §5.5, §5.7, and §17.3, plus:

- `pos` is the builder's own tile (Castle and Wonder: a chosen anchor whose footprint includes it).
- Every footprint tile is free of other units and of buildings.
- With `config.blackmap`, the anchor `pos` is not `Blackmap` in the builder's team `VisibilityMap` (REQUIREMENTS.md §5.4 rule 10); `Visible` is not required.
- The builder has `BUILD`, has not acted and is not newly trained.

Affordability is checked by the command, after placement. The build path (`BuildBuilding`) pays, places the building at 50 HP with `placed_this_turn`, sets `anchor_id` from `anchor_for`, and uses the builder's action and move.

### 19.2 Town and Mill Capture

Town buildings (including Towers) are anchored to a TC; Farms to a Mill. Rules: REQUIREMENTS.md §5.6.

```rust
// mutation/world.rs, mutation/economy.rs
fn deactivate_dependents(state: &mut GameState, data: &GameData, anchor: &BuildingInstance, events: &mut Vec<GameEvent>)
pub fn capture_dependents(state: &mut GameState, data: &GameData, anchor: BuildingId, events: &mut Vec<GameEvent>)
```

When an anchor is destroyed, `deactivate_dependents`:
1. Sets `is_active = false` and `anchor_id = None` on every own town building in the TC's 8-neighbourhood (Mill: every Farm in its 8-neighbourhood). Owners do not change.
2. For a TC with at least one deactivated building, inserts `MapState.white_flag_tiles[tile]` = the set of deactivated `BuildingId`s (its complex). For a Mill with at least one deactivated Farm, inserts `MapState.mill_flag_tiles[tile]` likewise.

When a Church is destroyed, its relic (if any) is added to `MapState.relics` on its tile, or the nearest tile without one (REQUIREMENTS.md §10.2, DIVERGENCE §18 #20; the original lets relics stack). A deactivated Church keeps its relic; it earns nothing until the Church is active again.

When a TC or Mill completes with inactive dependents around it, `capture_dependents` takes every inactive dependent (TC: 8-neighbourhood town buildings; Mill: cardinally adjacent Farms): it kills any unit of another owner standing on it, then sets `owner`, `anchor_id` and `is_active = true`. HP is unchanged. A TC or Mill that has inactive dependents (own or another player's) and completes in `StartOfTurn` does so after income (§6.4 step 5), so neither it nor the buildings it takes over earn that turn. Completed by `FinishBuilding` mid-turn, it runs `capture_dependents` at once; income starts next turn either way.

The dependents are whatever inactive buildings surround the new building, with no check of the flag or of the old anchor's position (a TC can only be on the white flag tile anyway, REQUIREMENTS.md §5.4a; a Mill may be on any wheat tile).

Flags are removed (REQUIREMENTS.md §5.6, DIVERGENCE §18 #19): a building leaves every complex set it is in when it is destroyed or reactivated (captured); a flag whose set becomes empty is removed. A TC completing on a white flag tile, or a Mill on a Mill flag tile, removes that flag after `capture_dependents`. Any other building completing with a footprint tile on a flag tile removes that flag and its set; the members keep `is_active == false`. Flags on inactive buildings are not stored: the frontend draws one on every building that is in some `white_flag_tiles` or `mill_flag_tiles` set.

### 19.3 Villager Repair

`RepairBuilding` requires `BUILD` and the builder standing on a completed, active own building below 100 HP (REQUIREMENTS.md §5.10), consumes the unit's action, sets the building to 100 HP, and charges `floor(effective_cost(Build(kind)) × (100 − hp) / 100)` per resource, including any active `PurchaseCostDelta` (REQUIREMENTS.md §5.10).

`DemolishBuilding` requires `BUILD` and the builder standing on an own building (REQUIREMENTS.md §5.11). It consumes the action, adds `floor(hp × effective_cost(Build(kind)) / 300)` per resource for every building it removes, and removes them through `destroy_building`: for a TC first the own buildings whose `anchor_id` is that TC, then the TC (`systems::building::demolition` lists them, for the command and the UI alike).

`BuildingAttack` (building attacks option, REQUIREMENTS.md §9.6) needs an own completed, active building with `attack_stat > 0` that has not fired this turn, and an enemy unit in range and in sight (`systems::combat::can_building_attack`). `resolve_building_strike` predicts the one strike, for the command, the UI and the AI alike; the apply step writes the target's HP, sets `has_fired`, scores the damage and kills the target at 0 HP. `query::building_attack_targets` lists what a building may fire at.

`UpgradeWalls` (walls option, REQUIREMENTS.md §5.12) needs an own completed Town Center below `WALL_MAX_LEVEL` and the age for the next level (`systems::building::can_upgrade_walls`); it pays `WALL_COST` and raises `wall_level`. `wall_def_pct` is the DEF term; `can_target` refuses a non-siege attacker beyond distance 1 of a walled TC (`AttackError::Walled`).

`FinishBuilding` requires `BUILD` and an unfinished building under the builder (not placed this turn); it consumes the action, sets `is_complete`, and adds 50 HP (capped at 100). TCs and Mills then run `capture_dependents`.

---

## 20. Wonder Victory Condition

Active when `MatchConfig.victory_condition == VictoryCondition::Wonder { rounds_required }`.

- **Create:** `BuildBuilding` for a Wonder inserts a `WonderTimer`.
- **Advance:** each round rollover increments `rounds_elapsed` of every Wonder that is complete; when it exceeds `rounds_required` (15), emit `MatchOver`.
- **Reset:** destruction removes the timer; damage does not (REQUIREMENTS.md §13.5). A new Wonder starts a new timer.
- **End:** every player without a qualifying Wonder, allies of its owner included, gets `defeated_round` = the current round; players are then ranked as in §18.1, so several Wonder owners passing on the same rollover are separated by score (REQUIREMENTS.md §13.6).

---

## 21. Scoring

`compute_score(state, data, player_id) -> Score` is pure. Formula and inputs: REQUIREMENTS.md §13.4.

```rust
pub struct Score {
    pub military:    u16,  // each capped at 9999
    pub economy:     u16,
    pub research:    u16,
    pub exploration: u16,
    pub total:       u16,  // (m + e + r + x) / 4
}

pub struct ScoreRecord {
    pub round: u32,    // the day the update closes: the player's own turn, or for a defeated
                       // player the rollover's previous day
    pub score: Score,
}

/// data/scoring.ron. ROM values (game file 0x732) are Q8; they are stored as numerators over 256
/// so the integer formula of REQUIREMENTS.md §13.4 is exact.
pub struct ScoreWeights {
    pub category_cap:            u16,  // 9999
    pub per_unit:                u32,  // 75 × 256, per full-HP unit of ATK + DEF 200
    pub per_military_point:      u32,  // 150 × 256 (BuildingRecord.military_score)
    pub per_military_tech:       u32,  // 68 × 256
    pub per_damage_to_unit:      u32,  // 38
    pub per_damage_to_building:  u32,  // 76
    pub per_villager:            u32,  // 183 × 256
    pub per_market:              u32,  // 320 × 256
    pub per_economy_tech:        u32,  // 111 × 256
    pub per_income:              u32,  // 128
    pub per_treasury:            u32,  // 64
    pub per_tech:                u32,  // 43392 (169.5 × 256)
    pub full_exploration:        u32,  // 7500 × 256, × the Q8 explored fraction
    pub per_ruin:                u32,  // 315 × 256
}
```

Each category is `Σ count × weight`, then `/ 256`; Exploration uses `frac = 256 × explored / map_tiles` and adds `frac × full_exploration / 256` only when `config.blackmap`. The civ tech counts as one military tech when `config.civ_specials`. `explored` is the count of non-Blackmap tiles in the team's `VisibilityMap`.

`EndTurn` sets the ending player's `score` and appends it to `score_history`. Villagers and Markets are counted live (REQUIREMENTS.md DIVERGENCE §18 #31), so the player state keeps no maxima. At each round rollover the same runs for every defeated player. `turn_income` is set when `StartOfTurn` pays income and adjusted by resource events and pickups that turn.

Empire Points are not implemented (REQUIREMENTS.md §19 #12).

---

## 22. Campaign System

Built so far for the tutorial (`Design Docs/TUTORIAL.md` §7): `aok_engine::mission` (`MissionFile`, the RON record of a mission, and `MissionRules`, carried in `MatchConfig::mission`), objectives and spawns in `mutation/mission.rs` with their progress in `GameState::mission`, scripted and dormant seats in `ai/scripted.rs`, and `MatchMode::Tutorial`. The records below are the campaign design; the tutorial's differ where TUTORIAL.md §7.1 says (players with controllers instead of `ai_configs`, more objective kinds, objectives checked for player 0), and dialog is a frontend script (TUTORIAL.md §7.3).

### 22.1 MissionConfig

One RON file per mission:

```rust
pub struct MissionConfig {
    pub id:               MissionId,
    pub campaign_civ:     CivId,
    pub mission_index:    u8,
    pub title:            String,
    pub map_id:           MapId,
    pub starting_age:     Age,
    pub initial_resources:ResourceCost,   // the only starting-resource override (REQUIREMENTS.md §13.2)
    pub starting_units:   Vec<StartingUnit>,
    pub blackmap:         bool,
    pub fog_of_war:       bool,
    pub player_civ:       CivId,
    pub ai_configs:       Vec<AiConfig>,
    pub objectives:       Vec<Objective>,
    pub bonus_objectives: Vec<Objective>,
}

pub struct StartingUnit {
    pub player_id: PlayerId,
    pub kind:      UnitKind,
    pub pos:       TilePos,  // placed at 100 HP; may act on the first turn (REQUIREMENTS.md §3.3)
}
```

### 22.2 Objectives

```rust
pub struct Objective {
    pub id:       ObjectiveId,
    pub kind:     ObjectiveKind,
    pub is_bonus: bool,
}

pub enum ObjectiveKind {
    DestroyBuilding   { owner: PlayerRole, kind: BuildingKind },
    DestroyAllUnits   { owner: PlayerRole },
    EliminatePlayer   { player_role: PlayerRole },
    BuildBuilding     { kind: BuildingKind },
    BuildWonder,
    SurviveNRounds    { rounds: u32 },
    ControlTownCenter { target_owner: PlayerRole },
    ReachAge          { age: Age },
    TrainUnit         { kind: UnitKind, count: u32 },
    DeliverRelic      { relic_tile: TilePos },
}

pub enum PlayerRole { Self_, AllEnemies, SpecificPlayer(PlayerId) }
```

`ObjectiveKind` variants are generic predicates over `&GameState`; there is no per-mission code. A mission that needs a new kind of objective adds a variant (an engine change). `SurviveNRounds` compares against `round_number`; no counter is stored.

After each mutation the engine re-evaluates objectives, emits `ObjectiveStateChanged` on a change, and emits `MatchOver` when all primary objectives hold. Bonus objectives are reported but do not end the match (in the original they scale Empire Points, which are not implemented; REQUIREMENTS.md §19 #12).

### 22.3 Dialog

Dialog lives in a separate RON file per mission, loaded only by `aok-gdext`:

```rust
pub struct MissionDialog {
    pub mission: MissionId,
    pub entries: Vec<DialogEntry>,
}

pub struct DialogEntry {
    pub trigger:  DialogTrigger,
    pub speaker:  String,
    pub text:     String,
    pub portrait: String,  // asset key; loaded by Godot
}

pub enum DialogTrigger {
    MatchStart,
    RoundStart         { round: u32 },
    ObjectiveCompleted { objective_id: ObjectiveId },
    UnitKilled         { unit_kind: UnitKind, owner: PlayerRole },
    AgeReached         { age: Age },
}
```

`aok-gdext` matches triggers against `GameEvent`s. The engine never reads dialog.

### 22.4 Campaign Progression

On mission completion `aok-gdext` updates `PlayerProfile.campaign_progress` and saves the profile. The engine does not track progression across missions.

---

## 23. Map Loading

### 23.1 MapFile Format

Maps are JSON files in `Maps/` at the repository root, one per map, written by the map tooling; the file stem is the `MapId` (`arabia.txt` → `"arabia"`). The engine does no I/O: the caller reads the file and calls `MapFile::from_json(id, text, &data)` (`data/map.rs`), which parses and validates it.

```json
{
  "description": "…",
  "is_legacy": true,                       // a map from the original game
  "map_size": "(34, 32)",                  // (width, height)
  "game_map": [["PLAINS", "HILLS", …], …], // rows, top to bottom; TerrainType names
  "resources": {"(11, 23)": "GOLD", …},    // "(x, y)" → FOOD, GOLD, RUINS, RELIC, GOAT, COINS or FISH
  "spawn_positions": [                     // one object per starting position, in no particular order
    {"(11, 11)": "VILLAGER", "(12, 10)": "MILITIA", "(12, 11)": "HERO"},
    …
  ]
}
```

A spawn entry is a `UnitKind`, a `BuildingKind`, or `HERO`. It parses to:

```rust
pub struct MapFile {
    pub id:                 MapId,
    pub description:        String,
    pub legacy:             bool,      // is_legacy
    pub width:              u16,
    pub height:             u16,
    pub tiles:              Vec<TerrainType>,  // row-major, y * width + x
    pub starting_positions: Vec<StartingPosition>,  // 2–4, file order (REQUIREMENTS.md §13.2)
    pub relics:             Vec<TilePos>,
    pub ruins:              Vec<TilePos>,
    pub pickups:            Vec<(TilePos, PickupKind)>,        // GOAT, COINS
    pub resource_tiles:     Vec<(TilePos, ResourceTileKind)>,  // FOOD → Wheat, GOLD → GoldDeposit
    pub fish:               Vec<TilePos>,  // NAVAL only; must be on NAVAL_ONLY terrain
}

pub struct StartingPosition {
    pub objects: Vec<MapObject>,  // everything placed for whoever starts here, every mode
}

pub struct MapObject {
    pub pos:  TilePos,  // building anchor for 2×2
    pub kind: MapObjectKind,
}

pub enum MapObjectKind {
    Unit(UnitKind),
    Building(BuildingKind),
    Hero,  // the owner's hero when heroes are on, else a Militia (REQUIREMENTS.md §13.2)
}

impl MapFile {
    /// 2 players on 4 positions: the best splits into opposite pairs (REQUIREMENTS.md §13.2).
    pub fn opposite_pairings(&self) -> Vec<[(usize, usize); 2]>
}
```

`TilePos { x: u16, y: u16 }`, `PickupKind` and `ResourceTileKind` live in `data/map.rs` and are shared with `MapState` (§5.4).

Validated at load (`MapError::Invalid` lists every problem): the grid is rectangular, 1–200 tiles a side and matches `map_size`; every terrain name exists; every position is on the map; resources are known kinds, FISH on `NAVAL_ONLY` terrain and the rest on land; there are 2–4 starting positions, none empty; spawned units are known kinds on land (a unit may start where its type cannot move, as two original maps do with a hero in Swamp); spawned buildings exist in this game's data, fit the terrain's `buildings_allowed` on every footprint tile (when they have a `building_category`), and Mills and Mines sit on Wheat and gold; no two units and no two buildings share a tile. A tile holds at most one resource by construction (JSON keys). Units may start on resource, Ruin and pickup tiles.

`tests/maps.rs` loads every file in `Maps/`.

### 23.2 MapState Initialization

`MapState::from_file(&MapFile)` copies terrain and pickups, relics, ruins and resource tiles; `units` and `buildings` start empty. `setup_match` (§6.1), outside campaign missions, assigns starting positions with the game PRNG before any other draw (REQUIREMENTS.md §13.2, §18 #22): with 2 players and 4 positions it draws one pair from the splits that `opposite_pairings` returns, then which player takes which end; otherwise it draws a random subset of positions, one per player, in random order (partial Fisher–Yates). In campaign missions player i takes position i. It then places each assigned position's `objects`, owned by that player (`Hero` as the civ's `hero_unit`, or `MILITIA` with heroes off): buildings completed and active at 100 HP, units at 100 HP, promoted to the starting age (REQUIREMENTS.md §3.3). Objects of unassigned positions are not placed. It sets each player's food and gold to 1500, or to the mission's `initial_resources` in a campaign mission; nothing else overrides them.

### 23.3 Procedural Maps

When `MatchConfig.map_id` is `None`, the map was generated by `data/map_gen/` from `map_seed`, with its own `PrngState` (independent of the game PRNG). `generate_json(seed, MapGenParams { width, height, players, style, roads }, data)` writes map-file JSON (the `Maps/` format), which `MapFile::from_json` loads with the same validation as any map; `generate` does both. The parameters are chosen at setup and are not part of `MatchConfig`; the generated map is part of the seed state, so saves and replays never regenerate it. Sides are 20 to 200, players 2 to 4 (one start each). Terrain rules (walkable, building categories) come from `GameData`. All arithmetic is integer: the noise is fixed-point Perlin noise.

The map is planned around town sites, the places a Town Center can go, and the ground between them:

1. **Relief.** Elevation from domain-warped fractal noise; the style pulls the edges down (coasts) or adds ridges (zero lines of a second field: mountain chains with passes). Sea, mountains and hills are cut at percentiles, so a style keeps its terrain shares at every seed and size.
2. **Water.** A priority flood (epsilon 1) from the sea and the map edge gives every land tile a strictly lower downstream neighbour; pits deeper than the style's lake depth become lakes; tiles that collect enough upstream flow become rivers. Tributaries therefore join, and every river reaches the sea or the edge. Rivers cannot be walked, so they are front lines: fords are placed on straight stretches, spaced apart.
3. **Climate.** Moisture (noise, plus nearness to water) and temperature (noise, minus height) make the driest land desert (desert hills and mountains included), the wettest low ground by water swamp, wet patches forest, the rest plains.
3b. **Landmark** (`landmarks.rs`). One deliberate feature per style, carved before the town sites so they are planned around it; the map's description names it. Highlands: a **mountain pass**, a 5-tile ridge (mountain core, hill rims) across the middle third with one or two passes paved with mountain road (mountains cost 4 and stop siege units; the road costs 1). River Valleys: a **river delta**, two extra channels from 8 tiles above the largest river's mouth to the coast on either side, along low ground, with marsh between. Continental: a **ford chain**, islands every third tile straight out to sea toward the nearest edge, joined by fords, with a Relic and a gold deposit on the last. Lakelands: a **lake causeway**, islands and fords across a lake from shore to shore. Desert: a **central valley**, a plains basin with an oasis at the centre, walled by desert mountains on two opposite sides and open on the others.
4. **Town sites.** Tiles where a Town Center fits with at least three town-building tiles around it, 8 apart (TCs need 6), most open first. Each gets a gold deposit 2–4 tiles away (on hills, made hills if needed) and a Wheat tile 2–5 away whose neighbours are made plains for Farms. Site tiles, their town-building tiles and Farm tiles are kept clear of pickups.
5. **Starts.** Maps are never symmetric. The starts are the open sites whose closest pair is farthest apart by travel, then the most even. Fairness comes from travel time: uncontested sites are balanced (each player keeps as many as the poorest) by travel-time territory. Starts are joined by land if needed (the cheapest crossing becomes fords or a land bridge); unreachable sites are dropped.
6. **Pickups and relics.** Goats, Coins and Ruins at the original's densities (per 1408 tiles: 9, 9, 18), shared between the players: two Goats near home, the rest at increasing travel distances, each item placed in every player's land at the same distance or not at all. Relics go on contested ground, about as far from two players, spaced apart.
7. **Roads** (optional). Grown from the starts to hub sites (the most open: three per player plus one per 1000 tiles): each step joins the hub cheapest to reach from the network, and a road already laid costs little to reuse, so routes merge into trunk roads. Roads cross rivers on bridges and avoid gold, Wheat, Relics and Farm tiles.

Styles: Continental (coasts, a few rivers), River Valleys (many rivers and fords), Highlands (ridges and passes), Lakelands (inland, many lakes), Desert (dry, oases). Generated maps are named from the earlier version's list of 100 names, with the style (`description`); the id is `rand_` and the seed in hex.

---

## 24. Data File Format

Static data lives in RON files under `aok-engine/data/`, one file per table, loaded and validated by `GameData::load` (§4.1). All builds embed the files with `include_str!`; there is no hot reload.

| File                | Contents                                                        | First draft         |
|---------------------|-----------------------------------------------------------------|---------------------|
| `terrain.ron`       | `TerrainRecord`s (REQUIREMENTS.md §4.2)                         | generated           |
| `units.ron`         | `UnitRecord`s (§7.5, §17.2)                                     | generated           |
| `buildings.ron`     | `BuildingRecord`s and rosters (§5.2, §5.2a)                     | generated           |
| `techs.ron`         | `TechRecord`s (§11.2, §17.5): costs, ages, buildings and effects | generated           |
| `ages.ron`          | `AgeAdvanceRecord`s (§3.2)                                      | generated           |
| `market_pools.ron`  | `MarketPool`s by age (§5.9)                                     | generated           |
| `civs.ron`          | `CivRecord`s: hero, special units, hero stats, cost deltas, resource bonus (§2, §8.2) | generated |
| `hero_powers.ron`   | `HeroPowerRecord`s per civ (§8.3)                               | by hand             |
| `matchups.ron`      | `MatchupRecord`s (§9.5)                                         | by hand             |
| `ruins.ron`         | `RuinTable`: outcome weights, rewards, follower per age (§12.2) | by hand             |
| `events.ron`        | `EventTable`: chance, first round, events (§12.1)               | by hand             |
| `scoring.ron`       | `ScoreWeights` (§13.4)                                          | by hand             |
| `library.ron`       | `Library`: the original's encyclopedia and descriptive text (below) | generated       |

Naval records (REQUIREMENTS.md §17) will live in the same files, tagged `experiment: Some(NAVAL)`, and are filtered out at load when `NAVAL` is off (§4.3).

**Bootstrap.** `tools/csv_to_ron.py` wrote the first draft of the generated tables from `Design Docs/*.csv`, keeping only rows with an `our_name` and converting ROM names to ours:

- Each hero's four ROM forms in `heroes.csv` become one `UnitRecord` plus `CivRecord.hero_age_stats`, ordered by following the promotion chain, since Joan's age tags are wrong (REQUIREMENTS.md §8.2). Minamoto gets `HERO_POWERS`, which the ROM forms lack (§7.5).
- Tech effects are parsed from `effects_decoded`. `cat=INF` and the like become `UnitType` targets (§4.2).
- The hidden civ techs (`techs.csv`, age 10) become `civs.ron`: cost deltas and the resource bonus. The Frank, Mongol and Saracen "Stables" entry becomes `STABLE` with a DIVERGENCE §18 #23 comment.
- Values not in the CSVs come from REQUIREMENTS.md: CHASM's name (the CSV leaves it unnamed), RIVER's `NAVAL_ONLY`, Monk and Elite Monk `RELIC_CAPTURE`, `convert_rate`, `heal_amount`, `military_score` and the garrison ATK values (DIVERGENCE §18 #17).
- It checks its assumptions about the CSVs as it goes, for example that every shipped unit costs the same in every age (the ROM stores a cost per age; REQUIREMENTS.md §7.5 uses one).

From then on the RON files are the source: they are edited by hand and never regenerated over (the script refuses to overwrite them without `--force`). The script is kept for reference and is not run by the build.

**Library.** `library.ron` is display text only; no rule reads it. It holds the original's "Great Library" articles (by section: units, buildings, technologies, civilizations, heroes, ages, great conquests, miscellaneous essays) and which article each unit, building, tech, civ and age shows, plus each tech's effect line and blurb, each civ's bonus line, the Age Up quotes, hero power descriptions, special ability names with descriptions, and match setting descriptions. `tools/library_to_ron.py` wrote the first draft from `Design Docs/ROM Findings/game_text.md`, whose library titles, sections and entry boundaries come from the ROM's library menu and offset index. The ROM has no ability descriptions (ours, from REQUIREMENTS.md §7.4). Load validation checks every key and article reference; the catalog sends the library to the frontend (`frontend/library_view.gd`), which shows it as a browsable library (unit and building articles with their art, civilizations with their hero), as tooltips (techs, abilities, hero powers, civs, match settings) and as "Library" / "?" buttons beside the selection and its train and research options.

**Divergences.** A value that differs from the ROM carries a `// DIVERGENCE §18 #n` comment in the RON (REQUIREMENTS.md §18).

There is no automated check of the RON against the CSVs yet (TODO.txt §4). The golden tests check the RON against REQUIREMENTS.md instead (§25.2).

**Syntax.** Unit, tech, civ and terrain names are quoted (`"KNIGHTS"`); other enums, including `BuildingKind`, are bare (`TOWN_CENTER`, `Castle`); flag sets are lists; per-age tables are maps keyed by `Age`.

### 24.1 Terrain Record

```ron
// data/terrain.ron (one entry)
(
    kind: "PLAINS",
    speed_cost: Some(2),
    sight_cost: 2,
    defense_boost: 0,
    range_boost: 0,
    sight_boost: 0,
    terrain_id: 0,
    buildings_allowed: [Farm, Mine, Castle, Other],
    special: [PLAINS_CHARGE_BONUS],
)
```

### 24.2 Unit Record

```ron
// data/units.ron (one entry)
(
    kind: "KNIGHTS",
    ages: [Castle],
    speed: 10,
    attack_range: 1,
    attack_stat: 200,
    defense_stat: 200,
    cost_food: 190,
    cost_gold: 45,
    sight: 7,
    unit_type: Cav,
    abilities: [PLAINS_CHARGE],
    promoted_unit: Some("CAVALIERS"),
    category: Cavalry,
    combat_unit: true,
    convert_rate: 0,
    heal_amount: 0,
    unconvertible: false,
    locked: false,
    is_mercenary: false,
    is_hero: false,
    bonus_unit: false,
    civ_exclusive: None,
)
```

### 24.3 Technology Record

```ron
// data/techs.ron (one entry)
(
    id: "IRON_CASTING",
    building: BLACKSMITH,
    cost_food: 250,
    cost_gold: 750,
    min_age: Castle,
    economy: false,
    effects: [
        UnitStatPct(target: AgeType(age: Castle, unit_type: Inf), stat: Atk, pct: 25),
        UnitStatPct(target: AgeType(age: Castle, unit_type: Cav), stat: Atk, pct: 25),
    ],
)
```

### 24.4 Hero Power Record

```ron
// data/hero_powers.ron (the FRANKS entry of a map keyed by civ)
"FRANKS": [
    (
        name: "Inspiration",
        condition: Always,
        effects: [HpDelta(amount: 20)],
        scope: SelfAndCardinalAdjOwn,
    ),
    (
        name: "Divine Purpose",
        condition: Always,
        effects: [HpDelta(amount: 5)],
        scope: AllOwn,
    ),
    (   // No combat effect: negative DefPct is ignored.
        name: "Blinding Faith",
        condition: HasVisibleEnemies,
        effects: [DefPct(pct: -25)],
        scope: VisibleEnemy,
    ),
    (
        name: "Weakened Resolve",
        condition: HasAdjOrDiagEnemies,
        effects: [HpDelta(amount: -25)],
        scope: AdjOrDiagEnemy,
    ),
],
```

### 24.5 Civilization Record

```ron
// data/civs.ron (one entry)
(
    id: "FRANKS",
    hero_unit: "JOAN_OF_ARC",
    special_unit: "THROWING_AXEMEN",
    special_unit_elite: "ELITE_THROWING_AXEMEN",
    hero_age_stats: {
        Dark: (atk: 200, def: 350, cost_food: 500, cost_gold: 500),
        Feudal: (atk: 250, def: 400, cost_food: 500, cost_gold: 500),
        Castle: (atk: 300, def: 450, cost_food: 750, cost_gold: 750),
        Imperial: (atk: 350, def: 500, cost_food: 1000, cost_gold: 1000),
    },
    cost_modifiers: [   // REQUIREMENTS.md §2.2
        (target: Building(STABLE), food_delta: -50, gold_delta: -50),  // DIVERGENCE §18 #23
        (target: Building(CASTLE), food_delta: -100, gold_delta: -100),
        (target: Unit("KNIGHTS"), food_delta: -10, gold_delta: -10),
        // … CAVALIERS, PALADINS, MONKS, ELITE_MONKS −10; CAMELS, HEAVY_CAMELS, HORSE_ARCHERS,
        // HEAVY_HORSE_ARCHERS, SCORPIONS, HEAVY_SCORPIONS +20
    ],
    resource_bonus: FoodIncomePct(pct: 5),
)
```

---

## 25. Testing Strategy

### 25.1 Scope

All tests run under `cargo test` with no Godot, graphics, or network.

### 25.2 Test Categories

**Unit tests** (`#[test]` in each module):
- `modifier::stack`: given known `ModifierSource` values, assert correct `effective_stat`.
- `systems::combat`: `resolve_battle` output for specific stat combos; edge cases (FIRST_STRIKE, RAPID_FIRE, FRENZY, ZEAL, NO_COUNTERATTACK, BUILDINGS_ONLY).
- `systems::movement`: pathfinding respects terrain costs, building-tile cost override, impassable tiles, enemy blocking, SCOUT on `ROUGH`.
- `systems::vision`: sight BFS accounts for `sight_cost`, `sight_boost`; SPIES reveals newly built enemy TC complexes.
- `systems::income`: income at various HP percentages, relic income ±ILLUMINATION, trade rate per improvement level.
- `systems::merge`: `merge_eligible` rejects mismatched kinds, full-HP units, non-owned units; `merge_result` HP cap; weighted `battles_entered` formula.
- `data::registry` (`tests/data_load.rs`): the production data loads; `GameData::load` rejects invalid records (each check is exercised by editing one embedded file) and filters experimental records.
- `data` tables (`tests/golden_requirements.rs`): every data table matches REQUIREMENTS.md. The tests parse the document's own tables (terrain, units, buildings, rosters and their `{TECH}` gates, Market pools, ages, civ deltas and bonuses, hero stats, techs, matchups, ruins, events, hero powers, abilities) and recompute the §13.4 score example from `scoring.ron`. Effects that the document gives only as prose are transcribed in the test next to the text they come from, and the test fails if that text changes.

**Command integration tests** — construct minimal `GameState`, submit commands via `validate_command` + `apply_command`, assert resulting state. Covers: full combat round with ribbon accumulation; age advance (prerequisites, auto-upgrade, hero stats, tech grant); research (cost deduction, pending queue, effect application next turn); building capture (TC destruction + new TC transfers connected buildings); hero power activation (one per turn, blocks attack, condition, effect, StatMod and `turn_cost_mods` cleared at EndTurn); turn income with HP-scaled buildings; unit merge (initiator removed, HP capped, weighted `battles_entered`, `has_acted = true`).

**Replay determinism tests:**

```rust
#[test]
fn replay_is_deterministic() {
    let (initial_state, commands) = load_test_fixture("fixtures/scenario_a.ron");
    let data = GameData::load_test();

    let mut session = GameSession::new(initial_state, None);
    for cmd in commands {
        session.submit(&data, cmd).unwrap();
    }
    let final_state_a = &session.state;

    let final_state_b = replay_to(&session.log, &data, session.log.entries.len());

    assert_eq!(
        bincode::serialize(final_state_a).unwrap(),
        bincode::serialize(&final_state_b).unwrap(),
    );
}
```

Maintain fixtures for at least: ruins and random events (the main users of the game PRNG), conversion chains, wonder timer, hero respawn.

**Random play** (`tests/random_play.rs`): whole matches of random commands from `legal_commands` on shipped maps, in every starting age, with extra Monks, relics and damaged units in the seed state. Every offered command must be accepted; after each one the map indexes, HP ranges and treasury caps are checked; at the end the log must replay to the same bytes and the state must survive a save round trip. A short run is part of `cargo test`; `cargo test --release -- --ignored` plays every map with up to 4 players for 40 rounds.

**Naval tests** (`NAVAL` experiment, REQUIREMENTS.md §17) — built with the naval work, not part of the core suite, and run with `GameData::load([Experiment::Naval].into())`: transport embark/disembark (including destruction with passengers), Port spawning and repair, fish income, and a naval replay fixture.

**Snapshot tests:** `insta` golden files for `BattleResult` and `TurnIncome`.

### 25.3 Test Fixtures

In `aok-engine/tests/fixtures/`:
- `minimal_state.ron` — bare-minimum `GameState` for unit tests.
- `scenario_*.ron` — starting `GameState` + `Vec<Command>` sequence for integration and replay tests.
- `*.snap` — golden output files for snapshot tests.

`GameData::load_test()` loads the production files in `aok-engine/data/` with no experiments; there is no separate test dataset.

### 25.4 Benchmarks

`aok-engine/benches/engine.rs` (criterion), on a 200×200 map with 4 players at the unit cap (40 units each) and 20 buildings each:

| Benchmark | Target (§16) | Measured (release, dev container) |
|---|---|---|
| `pathfinding/reachable_tiles`, `pathfinding/find_path` (Scout Cavalry) | < 5 ms | ~20 µs |
| `vision/recompute_one_team` (full recompute) | < 5 ms | ~0.17 ms |
| `state/clone` | < 0.2 ms | ~50 µs |
| `command/end_turn` (EndTurn + the next StartOfTurn, through `GameSession::submit`) | < 16 ms | ~50 µs |
| `command/long_move` (through `GameSession::submit`) | < 16 ms | ~45 µs |
| `command/long_move_apply_only` (`apply_command` on a fresh copy) | none | ~37 µs |
| `search/copy_and_apply` (a search step by copying: copy, then apply the long move) | none | ~87 µs |
| `search/apply_and_undo` (a search step by undo: apply the long move undoably, then undo, §6.3b) | none | ~31 µs |
| `serialize/round_trip` (bincode encode + decode) | < 5 ms | ~2.4 ms |
| `replay/backward_step_N_entries` (`replay_to` over a 20-round log) | none | ~1.1 ms per entry |

Run with `cargo bench`. `cargo clippy --all-targets` compiles the benches but does not run them. Vision is incremental (§8.2), so a move floods only the mover's old and new sight. A copy is mostly the dense tile grids (§5.4).
