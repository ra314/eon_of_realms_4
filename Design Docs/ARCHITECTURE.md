# Age of Empires: The Age of Kings — PC Clone
## Architecture Document
**Version:** 1.4  
**Status:** Draft — Updated: internal command type, append-only save + re-execution scrubbing (OutcomeDelta removed), effective_def opponent parameter, hero base stats + conditional first strike, TTL stat mods, movement passability flags, engine-side campaign objectives, victory conditions aligned to manual, scoring accumulators, cost-underflow clamp, pickup/resource-tile split, separate AI PRNG, required_tech removed, ZoC removed, per-unit hp_max removed; WOODSMAN_BONUS terrain flag, BuildingRecord defense/cost/sight fields, unit cost fields, Castle dynamic roster, Market random offer mechanic, ruin outcome logging detail, civ_specials MatchConfig flag, divergences #10 (relic income) and #11 (stat rounding); deterministic ID counters (next_unit_id / next_building_id) added to GameState with alloc_unit_id / alloc_building_id helpers; action_log removed from GameState — it is now held separately alongside GameState, passed into apply_command, and owned by GameEngine and SaveFile; income stacking order specified (replace-then-multiply: flat civ bonus substitutes base value, then HP-scale, then IncomePct multipliers); civ_specials=false definition reconciled (removes cost modifiers and special-unit exclusivity only; heroes and hero powers unaffected; heroes_enabled is an independent orthogonal flag); mutual FIRST_STRIKE resolution specified (simultaneous pre-damage exchange, counterattack step skipped, RAPID_FIRE/ZEAL still apply to survivors)  
**Companion documents:** `REQUIREMENTS.md` v0.71, `BACKGROUND.md`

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
17. [Open Questions](#17-open-questions) DELETED
18. [Out of Scope](#18-out-of-scope)
19. [Remaining Type Definitions](#19-remaining-type-definitions)
20. [Building Construction & Capture](#20-building-construction--capture)
21. [Wonder Victory Condition](#21-wonder-victory-condition)
22. [Scoring & Empire Points](#22-scoring--empire-points)
23. [Campaign System](#23-campaign-system)
24. [Map Loading](#24-map-loading)
25. [Data File Format](#25-data-file-format)
26. [Testing Strategy](#26-testing-strategy)

---

## 1. Guiding Principles

These constraints govern every design decision and are non-negotiable. They arise directly from the failure modes of previous implementation attempts and from the requirements in §16.

**No hardcoded game rules.** Terrain movement costs, unit stats, ability sets, tech effects, hero power conditions and effects, building production rosters, civilization bonuses — all are declared as data records loaded at startup. Adding a new unit, terrain type, technology, civilization, or ability means adding a data record, not editing logic. No `match unit_kind { ... }` branches in combat, movement, or income code.

**Single modifier stack.** All stat and resource mutations share one composable `ModifierSource` enum and a single set of composition functions — no parallel mutation paths. Three query surfaces cover the full domain: `effective_atk`/`effective_def` (combat stat modifiers), `calculate_turn_income` (income modifiers — `IncomePct`, `FlatIncome`, civ bonuses, HP scaling), and `effective_cost` (training/research cost modifiers — `CostFlat`, civ discount/premium table, hero power flat reductions). Each query calls `collect_modifiers` over the same `ModifierSource` enum; they differ only in which variant subsets are relevant.

**Pure functions over state.** Combat resolution, HP decay, pathfinding, income calculation, and cost computation are pure functions. They take state and data as input and return results; they do not mutate shared state. This enables full unit-test coverage with no Godot context and supports deterministic replay.

**Single mutation path.** All state changes go through one entry point: `apply_command`. No function outside `mutation/` may write to `GameState`.

**Determinism is a hard constraint.** No floating-point arithmetic anywhere in game logic. The PRNG is seeded and the seed is part of serialized state. Same initial state + same command sequence = identical result on any machine, required for online sync and replay validity. All map-based collections use `BTreeMap`/`BTreeSet` to guarantee deterministic iteration order for serialization and PRNG consumption.

**Single serialization path.** The same `GameState` struct is used for single-player saves, multiplayer auto-saves, and replay seed states. No divergent formats or shadow structs.

**Strict backend/frontend separation.** The `aok-engine` crate has zero knowledge of Godot types, the Godot runtime, rendering, or audio assets. The `aok-gdext` crate is the only code that touches Godot APIs. All inter-crate communication crosses a flat, serializable boundary.

---

## 2. Crate Structure

```
workspace/
├── aok-engine/         # Pure Rust game logic library (no Godot deps)
└── aok-gdext/          # GDExtension bridge (depends on aok-engine + godot-rust)
```

`aok-engine` is a library crate. It can be compiled and tested entirely independently of Godot. All game tests live here.

`aok-gdext` contains only binding glue: it exposes Godot-visible classes, translates Godot input events into `Command` values, deserializes backend output, and drives the Godot scene tree. It contains no game logic.

---

## 3. Module Layout

```
aok-engine/src/
├── data/
│   ├── mod.rs
│   ├── terrain.rs        # TerrainRecord, TerrainType, TerrainFlags
│   ├── unit.rs           # UnitRecord, UnitKind, Ability (bitflags)
│   ├── building.rs       # BuildingRecord, BuildingKind, BuildingFlags
│   ├── tech.rs           # TechRecord, TechId, TechEffect
│   ├── civ.rs            # CivRecord, CivId, CostModifierTable
│   ├── hero_power.rs     # HeroPowerRecord, PowerCondition, PowerEffect, PowerScope
│   ├── age.rs            # AgeAdvanceRecord
│   └── registry.rs       # GameData — the single owned collection of all records
├── state/
│   ├── mod.rs
│   ├── game_state.rs     # GameState (root), TurnPhase, MatchConfig, ExperimentFlags
│   ├── player_state.rs   # PlayerState: resources, age, techs, unit cap, visibility
│   ├── map_state.rs      # MapState: 2D grid of TileState
│   ├── unit_state.rs     # UnitInstance: id, kind, owner, hp, pos, ribbons, status
│   └── building_state.rs # BuildingInstance: id, kind, owner, hp, pos
├── modifier/
│   ├── mod.rs
│   ├── source.rs         # ModifierSource enum
│   └── stack.rs          # collect_modifiers(), effective_stat(), effective_cost()
├── systems/
│   ├── movement.rs       # find_path(), reachable_tiles(), path_movement_cost()
│   ├── vision.rs         # recompute_visibility(), sight_budget_bfs()
│   ├── combat.rs         # resolve_battle(), preview_battle(), build_battle_breakdown()
│   ├── income.rs         # calculate_turn_income()
│   ├── tech.rs           # tech_cost(), tech_eligible(), apply_pending_research()
│   ├── age.rs            # age_advance_eligible(), auto_upgrade_units()
│   ├── hero.rs           # precompute_hero_context(), evaluate_power_condition()
│   ├── conversion.rs     # resolve_conversion(), conversion_chance()
│   ├── merge.rs          # merge_eligible(), merge_result()
│   ├── ruin.rs           # resolve_ruin(), ruin_unit_for_age(); see §8.11
│   ├── building.rs       # placement_valid(), capture_connected_buildings(), castle_training_offer(), refresh_market_offer()
│   ├── scoring.rs        # calculate_empire_points()
│   └── ai/
│       ├── mod.rs
│       ├── eval.rs       # static position evaluation
│       └── personality.rs # Attila, Turtle, Ave decision trees
├── command/
│   ├── mod.rs
│   ├── types.rs          # Command enum
│   ├── validate.rs       # validate_command() -> Result<(), CommandError>
│   └── error.rs          # CommandError enum
├── mutation/
│   └── apply.rs          # apply_command() — the single state mutation entry point
├── events/
│   ├── mod.rs
│   ├── audio.rs          # AudioEvent enum
│   └── message.rs        # MessageLogEntry, MessageKind
├── replay/
│   ├── log.rs            # ActionEntry, ActionLog
│   └── playback.rs       # replay_to_turn()
├── net/
│   ├── protocol.rs       # ClientMessage, ServerMessage
│   └── server.rs         # MatchServer
└── serial/
    ├── save.rs           # bincode encode/decode wrappers
    └── debug.rs          # JSON / RON helpers

aok-gdext/src/
└── bridge.rs             # Godot class registration, input → Command translation, event → Godot signal dispatch
```

---

## 4. Data Layer

### 4.1 GameData

`GameData` is the single owner of all static game records. It is constructed once at startup from data files (RON format, potentially embedded via `include_str!`), fully validated, and then passed as a shared reference `&GameData` into every system function. It is never mutated after initialization.

```rust
pub struct GameData {
    pub terrain:      BTreeMap<TerrainType, TerrainRecord>,
    pub units:        BTreeMap<UnitKind, UnitRecord>,
    pub buildings:    BTreeMap<BuildingKind, BuildingRecord>,
    pub techs:        BTreeMap<TechId, TechRecord>,
    pub civs:         BTreeMap<CivId, CivRecord>,
    pub hero_powers:  BTreeMap<CivId, Vec<HeroPowerRecord>>,  // index = power slot (0..3)
    pub age_advance:  [AgeAdvanceRecord; 3],                 // Dark→Feudal, Feudal→Castle, Castle→Imperial
    pub ruin_units:   [UnitKind; 4],                         // indexed by Age (0 = Dark)
    pub events:       Vec<RandomEventRecord>,
    pub market_pools: [Vec<UnitKind>; 4],                    // indexed by Age (0 = Dark); precomputed at
                                                              // load time. Each pool lists all units eligible
                                                              // for Market offers at that age (non-TC/Castle/
                                                              // Market/Church/Port building rosters + mercenaries).
                                                              // Static per age; never rebuilt at runtime.
}
```

Validation at load time checks: range bounds on all numeric fields, cross-reference integrity (e.g. every `promoted_unit_name` refers to an existing `UnitKind`, every tech in a building's research list exists, every hero power scope refers to valid ability flags).

### 4.2 Key Record Definitions

**TerrainRecord** maps directly from the table in §4.2:

```rust
pub struct TerrainRecord {
    pub speed_cost:       u8,
    pub sight_cost:       u8,
    pub defense_boost:    u8,      // percentage points
    pub range_boost:      i8,      // may be negative
    pub sight_boost:      u8,
    pub terrain_id:       u8,      // rendering hint
    pub buildings_allowed: BuildingCategoryFlags,
    pub special:          TerrainSpecialFlags,
}

bitflags! {
    pub struct TerrainSpecialFlags: u8 {
        const NAVAL_ONLY          = 0b00000001;
        const SIEGE_BLOCKED       = 0b00000010;
        const CAVALRY_BLOCKED     = 0b00000100;
        /// Attacker and defender ATK bonuses for PLAINS_CHARGE ability are applied only when
        /// the *target* tile has this flag. Checked in collect_modifiers under AbilityMatchup.
        const PLAINS_CHARGE_BONUS = 0b00001000;
        /// Same gate for DESERT_CHARGE ability (Camels, Saladin, Mamelukes, Heavy Camels).
        const DESERT_CHARGE_BONUS = 0b00010000;
        /// Gate for WOODSMAN ability (+33% ATK and DEF when fighting in Forest terrain).
        /// Applied to the tile occupied by the unit when computing both ATK and DEF modifiers.
        const WOODSMAN_BONUS      = 0b00100000;
    }
}
```

**UnitRecord** captures the per-unit data from the proto source (§7.3, §7.5):

```rust
pub struct UnitRecord {
    pub speed:              u8,
    pub attack_range:       u8,    // fixed base range from the unit record; never derived at runtime
    pub attack_stat:        u32,   // 0 for heroes (stat is age-dependent; see CivRecord)
    pub defense_stat:       u32,   // 0 for heroes (stat is age-dependent; see CivRecord)
    pub cost_food:          u32,   // base food training cost (heroes: always 750)
    pub cost_gold:          u32,   // base gold training cost (heroes: always 750)
    pub sight:              u8,
    // Default sight is 7 for all units. Scout Cavalry has sight 10.
    // Naval units: Transport Boat 8, Fishing Boat 6, Sailing Ship 8, Battle Ship 6.
    // (See REQUIREMENTS §7.5 and §17.2 for the complete table.)
    pub is_horse:           bool,
    pub abilities:          AbilityFlags,
    pub promoted_unit:      Option<UnitKind>,
    pub category:           UnitCategory,   // Infantry, Cavalry, Ranged, Siege, Naval, Villager, Monk
    pub is_mercenary:       bool,
    pub is_hero:            bool,
    pub civ_exclusive:      Option<CivId>,  // Some(civ) for special units and heroes
}
```

All units share a single fixed maximum HP defined as a global constant; there is no per-unit `hp_max`:

```rust
pub const MAX_HP: u32 = 100;
```

Unit unlocking is **not** stored on the unit. It is expressed solely via the unlocking technology's `TechEffect::UnlockUnit` effect (see §4.2 `TechEffect`); there is no `required_tech` field.

**BuildingRecord** captures the per-building static data matching the table in §5.2:

```rust
pub struct BuildingRecord {
    pub kind:             BuildingKind,
    pub min_age:          Age,
    pub is_town_building: bool,
    pub food_income:      u32,
    pub gold_income:      u32,
    pub defense_boost:    u8,         // percentage points added to occupying unit DEF
    pub defense_stat:     u32,        // building HP pool base (shared max HP = 100 applies)
    pub cost_food:        u32,
    pub cost_gold:        u32,
    pub sight:            u8,         // vision radius; all buildings currently 7
    pub footprint:        u8,         // 1 = 1×1, 2 = 2×2 (Castle, Wonder)
    pub building_category: BuildingCategory,  // for buildings_allowed terrain checks
    pub unit_roster:      BuildingRoster,     // which units this building produces (see below)
}

/// Defines the units a building can produce, keyed by the age at which they first become
/// available. Only newly-unlocked units are listed per age; they remain available in all
/// subsequent ages.
pub struct BuildingRoster {
    pub by_age: HashMap<Age, Vec<UnitKind>>,
}
```

The Castle's `unit_roster` is **not** read from `BuildingRoster`; it is assembled dynamically at query time by `castle_training_offer` (§8.9). The Market's offer is likewise not a static roster; it is constructed by `refresh_market_offer` (§8.10). For all other buildings the roster is read directly from `BuildingRecord.unit_roster`.

**TechRecord** expresses its effect through a typed enum so the engine never needs to branch on tech names:

```rust
pub struct TechRecord {
    pub id:           TechId,
    pub building:     BuildingKind,
    pub cost_food:    u32,
    pub cost_gold:    u32,
    pub min_age:      Age,
    pub effects:      Vec<TechEffect>,
}

pub enum TechEffect {
    UnitStatPct     { target: UnitTargetPredicate, stat: StatKind, pct: i32 },
    BuildingStatPct { target: BuildingTargetPredicate, stat: StatKind, pct: i32 },
    // Used by: HOARDINGS (Castle +35% DEF), MASONRY/ARCHITECTURE (all buildings +5% DEF),
    //          MURDER_HOLES (Tower +25% DEF), TOWN_WATCH/TOWN_PATROL (TC DEF and sight),
    //          SANCTITY/ATONEMENT/FAITH (Monks — targeted as units via UnitStatPct).
    IncomePct       { target: IncomeTargetPredicate, pct: i32 },
    FlatIncome      { target: IncomeTargetPredicate, amount: i32 },
    CostFlat        { target: CostTargetPredicate, food_delta: i32, gold_delta: i32 },
    BuildCostPct    { pct: i32 },
    TradeRateImprovement,
    SightBonus      { target: SightTargetPredicate, delta: u8 },
    UnlockUnit      { unit: UnitKind },
    SpiesEffect,          // special case: handled by vision system (see §19.3)
}

/// Predicate scoping which units a CostFlat or UnitStatPct tech effect applies to.
pub enum CostTargetPredicate {
    Category    (UnitCategory),   // all units of the given category
    IsMercenary,                  // all units with UnitRecord.is_mercenary = true
                                  // (used by MERCHANTS: all mercenaries −25 gold)
    SpecificUnit (UnitKind),
}

/// Predicate scoping which buildings a BuildingStatPct effect applies to.
pub enum BuildingTargetPredicate {
    SpecificKind (BuildingKind),  // e.g. HOARDINGS targets Castle only
    All,                          // e.g. MASONRY and ARCHITECTURE target all buildings
}
```

No system code ever matches on `TechId`. The engine reads `TechEffect` variants and routes them to the appropriate subsystem. Adding a technology that fits an existing `TechEffect` variant requires zero engine changes. Techs that modify type-advantage matchups (FLAMING_ARROWS, SAPPERS, BOMBARDMENT) are expressed as `UnitStatPct` entries with the appropriate delta; see §7.3.

**HeroPowerRecord:**

```rust
pub struct HeroPowerRecord {
    pub condition: PowerCondition,
    pub effects:   Vec<PowerEffect>,
    pub scope:     PowerScope,
    pub duration:  PowerDuration,   // CurrentTurnOnly | Persistent
}

pub enum PowerCondition {
    Always,
    HasVisibleEnemies,
    HasAdjOrDiagEnemies,       // at least one enemy in the 8 immediately surrounding tiles (range-1, all directions)
    HasAdjacentFriendlies,     // at least one friendly in the 4 cardinal tiles
    HasAdjDiagFriendlies,      // at least one friendly in the 8 immediately surrounding tiles (range-1, all directions)
    HasVisibleFriendlyRanged,
    IsOnTownCenter,
    HasVisibleFriendlies,
}

pub enum PowerEffect {
    HpDelta       { amount: i32 },      // direct HP change (may be negative)
    AtkPct        { pct: i32 },         // percentage modifier
    DefPct        { pct: i32 },
    MoveDelta     { delta: i32 },
    RangeDelta    { delta: i32 },
    ResourceDelta { food: i32, gold: i32 },
    TrainCostDelta { food: i32, gold: i32 },
    ResearchCostDelta { food: i32, gold: i32 },
    AtkVsBuildingsPct { pct: i32 },
    AtkVsResourceBuildingsPct { pct: i32 },  // +ATK vs Mills, Mines, Farms (Minamoto's Pillage)
}

pub enum PowerScope {
    SelfOnly,
    SelfAndCardinalAdjFriendly,   // hero + cardinal-adjacent friendly (e.g. Joan's Inspiration, Minamoto's Inspiring General)
    CardinalAdjFriendly,          // cardinal-adjacent friendly only, hero excluded (e.g. Saladin's Hit and Run, Minamoto's Guard)
    AllFriendly,
    VisibleFriendly,
    VisibleFriendlyRanged,
    AdjDiagFriendly,              // the 8 immediately surrounding friendly units, hero excluded (e.g. Genghis's Nomadic Travel)
    AdjOrDiagEnemy,               // the 8 immediately surrounding enemy units
    VisibleEnemy,
}
```

### 4.3 Experiment Flags

Features gated by experiment flags (currently only `NAVAL`) are excluded from `GameData` collections when the flag is off. The `DataLoader` filters them at load time. No runtime flag checks are scattered in system code.

---

## 5. State Model

### 5.1 GameState

`GameState` is the single root of all mutable match state. It must be `Serialize + Deserialize` (via serde) in its entirety. Every field that affects deterministic game resolution must live here. The `ActionLog` is explicitly **not** a field of `GameState`; it is held alongside `GameState` by `GameEngine` (§13.1) and `SaveFile` (§10.3), so that serializing `GameState` never re-serializes match history — see §10.2.

```rust
pub struct GameState {
    pub config:                MatchConfig,
    pub prng:                  PrngState,    // the GAME PRNG (ruin/conversion/random events only); see §15
    pub round_number:          u32,          // incremented in EndTurn when active_player wraps back to a
                                             // lower index; starts at 1. Used by TimeLimit, SurviveNTurns,
                                             // PendingResearch, and DialogTrigger::TurnStart.
    pub active_player:         PlayerId,
    pub phase:                 TurnPhase,
    pub players:               [PlayerState; 4],
    pub map:                   MapState,
    pub units:                 BTreeMap<UnitId, UnitInstance>,
    pub buildings:             BTreeMap<BuildingId, BuildingInstance>,
    pub next_unit_id:          u32,          // monotonic counter; advanced by alloc_unit_id()
    pub next_building_id:      u32,          // monotonic counter; advanced by alloc_building_id()
    pub pending_research:      Vec<PendingResearch>,     // cost paid; effect applies next turn
    pub wonder_timers:         BTreeMap<PlayerId, WonderTimer>,
    pub message_log:           Vec<MessageLogEntry>,
}
```

The match identifier is available via `config.match_id` and is not duplicated here. Transient hero-power effects are no longer tracked in a central activation registry; they are stored as TTL'd `StatMod`s on the affected `UnitInstance`s (see §5.3 and §8.4).

**Deterministic ID allocation.** `next_unit_id` and `next_building_id` are the sole source of fresh identifiers. The two helper functions below are the only call sites; no other code may construct a `UnitId` or `BuildingId` from a counter:

```rust
/// Returns a fresh UnitId and advances the counter. Called inside apply_command
/// whenever a unit enters play (TrainUnit, ruin UNIT spawn, Birth Boon).
pub fn alloc_unit_id(state: &mut GameState) -> UnitId {
    let id = UnitId(state.next_unit_id);
    state.next_unit_id += 1;
    id
}

/// Similar for buildings.
```

Both counters start at `1` in a freshly initialised `GameState` (IDs begin at 1; 0 is reserved as a sentinel).

```rust
pub enum TurnPhase {
    Income,          // start-of-turn income applied (not a player-visible phase; resolved immediately)
    Planning,        // player is submitting commands
    Resolution,      // host is resolving (online only; local = instant)
    EndOfTurn,       // cleanup, pending research applied, fog updated
}
```

`MatchConfig` holds immutable setup parameters: player count, starting age, map seed, victory condition, experiment flags, civ assignments, difficulty, and the boolean toggles for fog/blackmap/heroes/random events/civ specials.

### 5.2 PlayerState

```rust
pub struct PlayerState {
    pub id:              PlayerId,
    pub civ:             CivId,
    pub age:             Age,
    pub food:            u32,
    pub gold:            u32,
    pub researched_techs: BTreeSet<TechId>,
    #[serde(skip, default)]
    pub visibility:      VisibilityMap,      // [[VisibilityState; MAP_MAX]; MAP_MAX]; not serialized — always initialized as all-Blackmap and recomputed by StartOfTurn
    pub unit_cap:        u32,                // cached; recomputed on income events
    pub tc_count:        u8,                 // cached; updated on build/destroy
    pub trade_improvements: u8,             // count of trade-rate-improving techs researched
    pub is_eliminated:   bool,
    pub is_ai:           bool,
    pub damage_dealt:    u32,                // cumulative; Military score (incremented after each combat)
    pub tiles_revealed:  u32,                // cumulative tiles taken out of Blackmap; Exploration score
    pub ruins_explored:  u8,                 // Exploration score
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
    pub battles_entered:      u8,               // ribbon count is derived: battles_entered / threshold
    pub has_moved:            bool,
    pub has_acted:            bool,
    pub is_newly_trained:     bool,             // inactive on the turn it was trained (§7.6)
    pub carried_relic:        bool,
    pub transport_passengers: Vec<UnitId>,      // non-empty only on TRANSPORT units
    pub embarked_in:          Option<UnitId>,   // set when inside a transport
    pub stat_mods:            Vec<StatMod>,      // active temporary modifiers (e.g. transient hero powers)
}

/// A temporary stat modifier attached to a unit (e.g. from a transient hero
/// power). The affected-unit set is resolved once at activation and a StatMod is
/// pushed onto each affected unit; it expires per `expires`. Because these live
/// on the unit, they are part of serialized `GameState` and the determinism hash.
///
/// `source` carries the `ModifierSource` variant that `collect_modifiers` will
/// return when it reads this `StatMod` during a combat query. For hero-power stat
/// effects this is always `ModifierSource::HeroPowerBonus { pct }`, which the
/// `build_battle_breakdown` helper then labels in the pre-battle preview UI.
/// No re-derivation from `GameData` occurs at combat time; the variant (and its
/// `pct` payload) is baked in at activation.
pub struct StatMod {
    pub atk_pct:     i32,
    pub def_pct:     i32,
    pub move_delta:  i32,
    pub range_delta: i32,
    pub source:      ModifierSource,   // for the BattleBreakdown label
    pub expires:     ModExpiry,
}

pub enum ModExpiry {
    EndOfCurrentTurn,   // single-turn powers
    AfterTurns(u32),    // countdown; decremented in the end-of-turn lifecycle step
}
```

Ribbon count is always derived from `battles_entered`: `ribbons = min(battles_entered / threshold, 3)`, where `threshold` is 3 normally and 2 for units with `SEASONED_VETERAN`. Ribbons are never stored directly.

### 5.4 MapState

```rust
pub struct MapState {
    pub width:            u16,
    pub height:           u16,
    pub tiles:            Vec<TerrainType>,                    // flat [y * width + x]
    pub units:            BTreeMap<TilePos, UnitId>,            // spatial index
    pub buildings:        BTreeMap<TilePos, BuildingId>,
    pub relics:           BTreeSet<TilePos>,
    pub ruins:            BTreeSet<TilePos>,
    pub pickups:          BTreeMap<TilePos, PickupKind>,        // Goat, Coin (one-time, consumed on use)
    pub resource_tiles:   BTreeMap<TilePos, ResourceTileKind>,  // Wheat, GoldDeposit (permanent)
    pub fish:             BTreeSet<TilePos>,                    // experimental
    pub white_flag_tiles: BTreeMap<TilePos, BuildingId>,        // former TC tile → the BuildingId of the TC
                                                               // that originally stood there. Retained after
                                                               // TC destruction so that capture_connected_buildings
                                                               // can identify the correct neutral complex by
                                                               // matching connected_tc_id, rather than relying
                                                               // on adjacency BFS (which is ambiguous when two
                                                               // nearby TCs have both been destroyed).
}

pub enum PickupKind { Goat, Coin }

pub enum ResourceTileKind { Wheat, GoldDeposit }
```

`MapState.tiles` is the only representation of terrain. All terrain queries go through `data.terrain[&map.tiles[pos]]`. There are no terrain-specific code paths.

---

## 6. Command Pipeline

### 6.1 The Command Enum

All legal player actions are variants of a single enum. This is the complete **player-submitted** input surface of the backend; engine-generated steps use the separate `InternalCommand` type defined below.

```rust
pub enum Command {
    MoveUnit          { unit_id: UnitId, path: Vec<TilePos> },
    Attack            { attacker_id: UnitId, target: AttackTarget },
    UseAbility        { unit_id: UnitId, ability: Ability, target: AbilityTarget },
    ActivateHeroPower { hero_id: UnitId, power_index: u8 },
    BuildBuilding     { builder_id: UnitId, kind: BuildingKind, pos: TilePos },
    RepairBuilding    { builder_id: UnitId, target_id: BuildingId },
    TrainUnit         { building_id: BuildingId, kind: UnitKind },
    StartResearch     { building_id: BuildingId, tech_id: TechId },
    TradeResources    { player_id: PlayerId, give: ResourceKind, receive: ResourceKind },
    EmbarkUnit        { unit_id: UnitId, transport_id: UnitId },
    DisembarkUnit     { unit_id: UnitId, target_pos: TilePos },
    BeginAgeAdvance   { player_id: PlayerId },
    MergeUnit         { initiator_id: UnitId, target_id: UnitId },
    EndTurn           { player_id: PlayerId },
}

pub enum AttackTarget { Unit(UnitId), Building(BuildingId) }
pub enum AbilityTarget { Unit(UnitId), Building(BuildingId), Tile(TilePos), None }

// The `Command` enum above is the player-submitted input surface ONLY.
// Engine-generated steps use a separate internal type:
pub enum InternalCommand {
    MatchInit,                            // builds the initial GameState from MatchConfig
    StartOfTurn { player_id: PlayerId },
}

// apply_command accepts either a player command or an engine-internal one:
pub enum EngineCommand {
    Player(Command),
    Internal(InternalCommand),
}
```

Commands are `Serialize + Deserialize`. They are the unit of the action log and the unit of network transmission.

### 6.2 Validation

`validate_command(state, data, cmd) -> Result<(), CommandError>` is a pure function that checks all preconditions before any mutation occurs. Validation is exhaustive: it covers ownership, action availability, range checks, tech prerequisites, resource sufficiency, placement constraints, and ability eligibility. Validation never mutates state.

**Double-call contract:** `validate_command` is called twice per player command by design. The first call is made by the caller (the Godot frontend for UI queries, or the network layer for online games) and is advisory — it gates what the UI surfaces to the player. The second call is made inside `apply_command` itself and is the authoritative check; if it fails, `apply_command` returns an error and no mutation occurs. The re-validation inside `apply_command` must never be removed as a performance optimisation. This ensures that bugs in the calling layer (e.g. the frontend presenting a stale reachability result) cannot corrupt state.

The Godot frontend calls the validation path before showing any action as available in the UI, ensuring the UI cannot surface illegal actions.

### 6.3 The Single Mutation Entry Point

```rust
pub fn apply_command(
    state: GameState,
    log:   &mut ActionLog,
    data:  &GameData,
    input: &EngineCommand,
) -> Result<(GameState, Vec<GameEvent>), CommandError>
```

This is the **only function that produces a new `GameState`**. It:

1. **Re-validates the command** (for `EngineCommand::Player`). This is intentional: `validate_command` is called twice per player command by design — once by the caller (frontend UI query or network layer) and once here. The re-validation inside `apply_command` is the **authoritative check**; the earlier call is advisory only and must not be removed as a performance optimisation. `EngineCommand::Internal` steps are engine-generated and are not subject to player-command validation.
2. Applies all state mutations
3. Produces a `Vec<GameEvent>` (audio cues, message log entries, visibility updates)
4. Appends the `EngineCommand` and its PRNG snapshot to `log` as an `ActionEntry`
5. Appends that same `ActionEntry` to the save file via the registered I/O callback (append-only; the engine itself performs no I/O and never re-serializes full state per command — see §10.2)
6. Returns the new `(GameState, Vec<GameEvent>)`

`apply_command` takes `GameState` by value, which makes it explicit that the previous state is consumed. Callers hold the new state after each call. This pattern makes state history trivially composable and keeps the mutation path unambiguous.

No function outside `mutation/apply.rs` may return a modified `GameState`.

### 6.4 Turn Lifecycle

On each player's turn the following sequence of `apply_command` calls occurs (some are internal, not player-initiated):

```
1. apply_command(EngineCommand::Internal(StartOfTurn { player_id }))
       ← engine-generated; income, pending research, action-flag reset, fog update
2. [player submits N EngineCommand::Player(Command::...) of their choice, in any order]
3. apply_command(EngineCommand::Player(Command::EndTurn { player_id }))
       ← player-submitted; runs cleanup, expires turn-scoped StatMods, advances active_player
```

`MatchInit` and `StartOfTurn` are `EngineCommand::Internal` values generated by the engine. `EndTurn` and every other player action are `EngineCommand::Player(Command::...)`.

`StartOfTurn` applies turn-start income, resolves `pending_research` whose delay has expired, applies random events (if enabled), recomputes visibility, emits income message log entries, and **resets per-turn unit action state for the active player's units**: `has_moved` and `has_acted` are cleared to `false`, and `is_newly_trained` is cleared so that units trained on the previous turn become active.

`EndTurn` cleanup **expires StatMods**: every `StatMod` with `ModExpiry::EndOfCurrentTurn` is removed, and every `ModExpiry::AfterTurns(n)` is decremented (removed when it reaches 0). It then advances `active_player`, skipping eliminated players. If the next non-eliminated player has a lower index than the player who just ended their turn (i.e. the turn order wrapped around), `round_number` is incremented. This is robust to mid-game eliminations: each increment happens exactly once per full rotation of whoever is still alive, with no dependence on a headcount that changes over time.

---

## 7. Modifier Stack

### 7.1 ModifierSource

All sources of stat modification are expressed as a single enum:

```rust
pub enum ModifierSource {
    TerrainDef        { pct: i32 },           // from occupying tile's defense_boost (units only)
    BuildingOccupied  { pct: i32 },           // unit standing on a building tile: uses building.defense_boost
                                               // instead of terrain DEF (mutually exclusive with TerrainDef)
    TerrainRange      { delta: i32 },          // from occupying or target tile's range_boost
    AbilityMatchup    { pct: i32 },            // ANTI_CAVALRY, SCARES_HORSES, CAUSES_FEAR,
                                               // PLAINS_CHARGE, DESERT_CHARGE, WOODSMAN
    TypeAdvantage     { pct: i32 },            // cavalry vs. infantry, siege vs. building, etc.
    TechBonus         { pct: i32 },            // from a researched TechEffect::UnitStatPct
    BuildingTechBonus { pct: i32 },            // from a researched TechEffect::BuildingStatPct (buildings only)
    AdjacentTower     { count: u8 },           // town buildings: +25% DEF per cardinally-adjacent allied Tower
    HeroPowerBonus    { pct: i32 },            // from a HeroPowerEffect active this turn;
                                               // stored as StatMod.source on each affected unit
                                               // at activation (see §5.3). collect_modifiers reads
                                               // UnitInstance.stat_mods and yields this variant
                                               // directly; build_battle_breakdown uses it as the
                                               // label in the pre-battle preview UI.
    VeteranBonus      { ribbons: u8 },         // each ribbon contributes +15%
    FrenzyOverride,                            // FRENZY: substitute hp=100 for effective_atk calc
    VolleyBonus       { pct: i32 },            // VOLLEY: +33% if own hp > 50
}
```

### 7.2 Effective Stat Calculation

```rust
/// Returns the effective attack stat, incorporating all modifier sources.
pub fn effective_atk(
    state:      &GameState,
    data:       &GameData,
    unit_id:    UnitId,
    target:     Option<&AttackTarget>,
    hp_override: Option<u32>,              // used for counterattack recalculation post-damage
) -> u32

/// Returns the effective defense stat for a unit or building at its current tile, against a
/// specific opponent. The opponent is required for matchup-based DEF modifiers
/// (ANTI_CAVALRY +83% DEF vs Cavalry, SCARES_HORSES +33% DEF vs horses,
/// CAUSES_FEAR -25% DEF imposed by the opponent).
///
/// **Building DEF rules:**
/// Buildings do not benefit from terrain modifiers. Instead, a building's effective DEF is:
///   `base_def × (1 + Σ pct_modifiers)`
/// where pct_modifiers include:
/// - `BuildingStatPct` tech effects targeting that building (e.g. HOARDINGS, MASONRY, ARCHITECTURE,
///   MURDER_HOLES, TOWN_WATCH, TOWN_PATROL)
/// - For town buildings specifically: +25% DEF per cardinally-adjacent allied Tower
///   (`TOWER_ADJACENT_DEF_BOOST = 0.25`). This bonus stacks additively with tech bonuses.
/// Buildings are never affected by ability matchup modifiers (ANTI_CAVALRY, SCARES_HORSES,
/// CAUSES_FEAR, WOODSMAN) or terrain DEF bonuses.
///
/// **Unit DEF rules (when the unit is standing on a building tile):**
/// A unit standing on a building tile uses the building's `defense_boost` value as its terrain
/// modifier instead of the tile's terrain DEF bonus. All other unit DEF modifiers (abilities,
/// tech, StatMods, veterans) apply normally.
pub fn effective_def(
    state:    &GameState,
    data:     &GameData,
    target:   &AttackTarget,   // AttackTarget::Unit or AttackTarget::Building
    opponent: Option<&AttackTarget>,
) -> u32
```

Both ATK functions call `collect_modifiers(...)` → `ModifierSource` list, then:

```
effective_stat = base_stat × current_hp / MAX_HP    (HP decay for ATK only; DEF does not decay with HP)
effective_stat = effective_stat × (1 + Σ pct_modifiers / 100)
```

The `base_stat` is `UnitRecord.attack_stat` / `UnitRecord.defense_stat` for ordinary units. For units with `is_hero = true`, both fields are 0 in `UnitRecord`; their base ATK and DEF are instead read from `CivRecord.hero_age_stats[current_age]` (see §19.2). For buildings, `base_stat` is `BuildingRecord.defense_stat`.

All arithmetic is integer. Percentage sums are accumulated as `i32`, and only the final multiplication and division are performed in a determined order to avoid intermediate overflow. Negative total modifiers are clamped so the result is never below 1.

The `collect_modifiers` function is a pure query over `GameState` and `GameData`. It does not mutate anything and is the same function called by `resolve_battle` and by `preview_battle`. The preview and the resolution are therefore guaranteed to agree. Among the sources it collects are each unit's stored `StatMod`s (§5.3), so transient hero-power effects are read off the unit rather than re-derived from `GameData` at query time.

### 7.3 Type-Advantage Matchup

The matchup table from §9.5 is declared as a data record (loaded from the same data files), not hardcoded in `collect_modifiers`. Tech effects that modify matchup modifiers (e.g. FLAMING_ARROWS, SAPPERS) are expressed as `TechEffect::UnitStatPct` entries with the appropriate delta value that achieves the target modifier when summed with the base. For example, FLAMING_ARROWS sets RANGED vs BUILDING from −50% to 0% by contributing a +50% `UnitStatPct` entry scoped to that matchup pairing. No special "replace" logic is needed in `collect_modifiers`; the sum naturally produces the correct result.

### 7.4 Cost Calculation

```
final_cost = max(0, base_cost + civilization_flat_delta − tech_flat_reductions − hero_power_flat_reductions − civ_research_discount)
```

`civilization_flat_delta` is a signed flat adjustment (negative for discounts, positive for upcharges) determined by looking up the item in the civilization's discount/upcharge lists and applying the category-specific delta defined in §2.2 of REQUIREMENTS.md. Items not listed in either list have a delta of 0.

`civ_research_discount` applies only when `cost_kind` is Research: if `CivRecord.resource_bonus` is `ResearchCostFlat { delta }` (Mongols), the absolute value of `delta` (15) is subtracted from both food and gold components before clamping. This is checked inside `effective_cost` alongside the other modifier sources.

Subtraction is saturating: the per-resource result is clamped to a minimum of 0 so the `u32` fields of `ResourceCost` can never underflow.

All sources of cost modification (civ discount/premium table, tech flat reductions, hero power flat reductions) run through a single `effective_cost(state, data, player_id, cost_kind, base: ResourceCost) -> ResourceCost` function. No cost computation occurs outside this path.

---

## 8. Systems — Pure Functions

Each system is a module of pure functions. They take `&GameState` (and `&GameData`) as input and return computed results. None of them call `apply_command` or mutate state. The caller is responsible for converting system outputs into commands that are then applied via `apply_command`.

### 8.1 Movement System (`systems/movement.rs`)

```rust
pub fn find_path(
    state: &GameState, data: &GameData,
    unit_id: UnitId, target: TilePos,
) -> Option<Vec<TilePos>>

pub fn reachable_tiles(
    state: &GameState, data: &GameData,
    unit_id: UnitId,
) -> Vec<TilePos>

pub fn path_movement_cost(
    state: &GameState, data: &GameData,
    unit_id: UnitId, path: &[TilePos],
) -> u32
```

**Algorithm:** A* with an integer priority queue (no floating point). Edge weights are determined by the following priority order for a given tile:

1. If the tile contains any building (friendly, enemy, or neutral), movement cost is **1**, regardless of terrain.
2. Otherwise, if the unit has the `SCOUT` ability and the terrain is Mountain, Forest, Hills, Swamp, or Ford, movement cost is **2**.
3. Otherwise, cost is `TerrainRecord.speed_cost` from `GameData`.

Tiles occupied by enemy units or enemy buildings are impassable. A unit may pass through friendly-occupied tiles but not end its move there.

In addition, a tile is impassable to a unit when the tile's `TerrainSpecialFlags` bar that unit's category:

- `NAVAL_ONLY` tiles are impassable to non-naval units; naval units, conversely, cannot move off a `NAVAL_ONLY` tile onto a non-`NAVAL_ONLY` tile (except the Port land-tile spawn/move rule in REQUIREMENTS §17.3).
- `SIEGE_BLOCKED` tiles are impassable to `Siege` units.
- `CAVALRY_BLOCKED` tiles are impassable to `Cavalry` units.

These category bars are applied in the A* neighbor check in addition to the enemy-occupied impassability rule above.

For `reachable_tiles`, the result is memoized within a single turn on `UnitId` (stored in a local cache passed by the caller, not in `GameState`). This avoids repeated A* on pathfinding queries triggered by UI hover.

**Tile-effect timing:** Ruin, Goat, and Coin tile effects trigger **only when a unit ends its movement on (stops on) the tile**, never when a tile is merely passed through in transit along a multi-tile path.

### 8.2 Vision System (`systems/vision.rs`)

```rust
pub fn recompute_visibility(
    state: &GameState, data: &GameData,
    player_id: PlayerId,
) -> VisibilityMap
```

Algorithm:

1. Clone the player's current `VisibilityMap`. Downgrade all `Visible` tiles to `FogOfWar`. `Blackmap` tiles remain `Blackmap`.
2. Collect all sources of sight for the player: every friendly unit (sight from `UnitRecord.sight` + terrain `sight_boost` at their position) and every building with a vision radius.
3. For each source, run a sight-budget BFS outward from the source tile. Each step consumes `TerrainRecord.sight_cost` from the budget. All tiles touched within budget are marked `Visible`.
4. Apply SPIES visibility: if the player has researched SPIES, query the current `MapState` to locate all enemy Town Center complex tiles (the TC tile plus all cardinally adjacent town buildings) and all enemy-owned Tower tiles, and mark them `Visible`. This is derived fresh from current map state on every call — no static set is stored. Town Center complexes and Towers built after SPIES was researched are therefore included automatically. See §19.3 and REQUIREMENTS §15.3.

`recompute_visibility` is called by the `StartOfTurn` internal command handler. The resulting map replaces `PlayerState.visibility`.

The replay viewer calls a variant `full_visibility_map(state) -> VisibilityMap` that marks all tiles `Visible` for its bird's-eye view.

### 8.3 Combat System (`systems/combat.rs`)

```rust
pub struct BattleInput<'a> {
    pub attacker_id: UnitId,
    pub defender_id: UnitId,    // or defender_building_id
    pub state:       &'a GameState,
    pub data:        &'a GameData,
}

pub struct BattleResult {
    pub attacker_hp_delta:        i32,
    pub defender_hp_delta:        i32,
    pub attacker_new_hp:          u32,
    pub defender_new_hp:          u32,
    pub attacker_killed:          bool,
    pub defender_killed:          bool,
    pub ribbon_earned:            Option<UnitId>,  // which unit, if any, earned a ribbon
    pub modifier_breakdown:       BattleBreakdown, // for the pre-battle preview UI
    pub audio_events:             Vec<AudioEvent>,
}

pub fn resolve_battle(input: &BattleInput) -> BattleResult
pub fn preview_battle(input: &BattleInput) -> BattleResult   // identical logic; no side effects implied
```

The sequence in `resolve_battle` follows §9.4 exactly:

1. Compute `attacker_effective_atk` and `defender_effective_def` via `modifier::stack`.
2. Resolve FIRST_STRIKE ordering. A unit strikes first if it has the `FIRST_STRIKE` ability, or conditionally: `ANTI_CAVALRY` grants FIRST_STRIKE when its opponent is in the `Cavalry` category, and `SKIRMISH` grants FIRST_STRIKE when its opponent is a melee unit (`attack_range == 1`). The attacker goes first unless the defender has (conditional or unconditional) first strike and the attacker does not; if both sides have it, we proceed as if neither side has a first strike advantage.
3. Attacker deals `damage = (attacker_effective_atk / (2 × defender_effective_def)) × 100` to defender, clamped to `[0, defender.hp]`.
4. If defender survives and counterattack is not suppressed (`NO_COUNTERATTACK` absent and `BUILDINGS_ONLY` absent when attacker is not a building):
   a. Recompute `defender_effective_atk` using post-damage HP.
   b. Defender deals damage to attacker.
5. If attacker has `RAPID_FIRE`, attacker deals a second hit using current HP.
6. Apply `ZEAL` post-battle healing if applicable.
7. Determine unit deaths (hp = 0). Ribbon progress is tracked in the result but applied in `apply_command`.

Damage formula uses integer arithmetic throughout. The division `(atk / (2 × def)) × 100` is computed as `(atk × 100) / (2 × def)` to avoid truncation loss.

### 8.4 Hero System (`systems/hero.rs`)

```rust
pub struct HeroPrecompute {
    pub vis_en_units:      Vec<UnitId>,   // enemy units within the hero's sight range
    pub vis_fr_units:      Vec<UnitId>,   // friendly units within the hero's sight range
    pub vis_fr_rgd_units:  Vec<UnitId>,   // friendly ranged units (attack_range ≥ 2) within sight
    pub adj_diag_en_units: Vec<UnitId>,   // enemy units in the 8 tiles immediately surrounding the hero (range-1 adjacency, all directions)
    pub adj_diag_fr_units: Vec<UnitId>,   // friendly units in the 8 tiles immediately surrounding the hero
    pub adj_fr_units:      Vec<UnitId>,   // friendly units in the 4 cardinal tiles immediately adjacent to the hero
    pub is_on_tc:          bool,
}
// Note: "adj_diag" means the 8 orthogonally- and diagonally-adjacent tiles at range 1,
// NOT units within an 8-tile radius. This matches the PowerCondition::HasAdjOrDiagEnemies /
// HasAdjDiagFriendlies and PowerScope::AdjOrDiagEnemy / AdjDiagFriendly semantics used
// in hero power records.

pub fn precompute_hero_context(state: &GameState, hero_id: UnitId) -> HeroPrecompute

pub fn power_condition_met(
    precompute: &HeroPrecompute,
    condition:  &PowerCondition,
) -> bool

pub fn power_affected_units(
    state:      &GameState,
    precompute: &HeroPrecompute,
    scope:      &PowerScope,
    hero_id:    UnitId,
) -> Vec<UnitId>
```

`precompute_hero_context` runs once per hero per activation turn. All power condition checks (`power_condition_met`) are then O(1) predicate lookups over the precomputed struct. No map scanning occurs during condition evaluation.

The `ActivateHeroPower` command handler in `mutation/apply.rs` calls `precompute_hero_context` → `power_condition_met` → `power_affected_units` to resolve the affected-unit set **once, at activation**. It then applies the power's effects to that set:

- **Instantaneous effects** (`HpDelta`, `ResourceDelta`, and the flat cost-delta effects) are applied immediately and store nothing further.
- **Transient stat effects** (`AtkPct`, `DefPct`, `MoveDelta`, `RangeDelta`, `AtkVsBuildingsPct`, `AtkVsResourceBuildingsPct`) are applied by pushing a `StatMod` (§5.3) onto each affected unit, with `expires` set from the power's `PowerDuration` (`CurrentTurnOnly` → `ModExpiry::EndOfCurrentTurn`; `Persistent` → `ModExpiry::AfterTurns(n)`).

Because the affected set is fixed at activation by attaching the `StatMod`s then, the effect does not change as units move during the turn (snapshot-at-activation semantics). `collect_modifiers` simply reads each unit's stored `stat_mods`; there is no central activation registry to consult, and no re-derivation of power effects from `GameData` at combat time. StatMods are expired by the end-of-turn lifecycle step (§6.4).

### 8.5 Income System (`systems/income.rs`)

```rust
pub struct TurnIncome {
    pub food:     u32,
    pub gold:     u32,
    pub sources:  Vec<IncomeSource>,  // for message log breakdown
}

pub fn calculate_turn_income(
    state:     &GameState,
    data:      &GameData,
    player_id: PlayerId,
) -> TurnIncome
```

Income is the sum of: all building `food_income` and `gold_income` values (scaled by `current_hp / 100`, using integer arithmetic), relic income from Churches holding relics (base 200g/turn, 300g with ILLUMINATION), tech income multipliers accumulated through `TechEffect::IncomePct` records, and civilization resource bonuses from `CivRecord.resource_bonus` (`FarmIncomeFlat` applied to Mill and Farm buildings, `MineIncomeFlat` applied to Mine buildings; see §19.2).

**Income stacking order — flat civ bonuses vs. percentage tech multipliers.** For any building whose income is affected by both a civilization flat bonus and one or more `TechEffect::IncomePct` multipliers, the following fixed order applies:

1. **Replace:** Substitute the flat civ value for the building's base `food_income` or `gold_income` in `BuildingRecord`. For example, if the Franks' `FarmIncomeFlat(55)` applies to Mills and Farms, each such building starts with an income of 55 (not the base 50 recorded in `BuildingRecord`).
2. **Scale by HP:** Multiply the replaced value by `current_hp / 100` (integer, as normal).
3. **Apply percentage techs:** Apply `TechEffect::IncomePct` multipliers additively to the HP-scaled result: `income_after_pct = hp_scaled × (1 + Σ pct / 100)`.

A civ that has both a flat bonus and researched a +10% income tech therefore computes, for a full-HP Mill: `55 × 1.10 = 60` (integer: `55 × 110 / 100 = 60`), not `50 × 1.10 + 5 = 60` nor `50 × 1.10 = 55`. The replace-then-multiply order is the canonical rule; it is implemented once in `calculate_turn_income` and is not overridable by data.

When the `NAVAL` experiment flag is enabled, Fishing Boat income is also included: for each friendly `UnitInstance` whose `UnitRecord.abilities` includes `FISHING_NET` and whose current tile is in `MapState.fish`, **150 food** is added to the player's income. This income is scaled by the Fishing Boat's own `current_hp / 100` (consistent with §5.8), contributing to both the total income sum and the unit cap calculation.

The unit cap is recomputed after income is applied:
`unit_cap = min(7, total_eod_resources / 100)` where `total_eod_resources` is the total food + gold income per turn (pre-tax, all sources).

### 8.6 Research System (`systems/tech.rs`)

```rust
pub fn tech_is_eligible(
    state:     &GameState,
    data:      &GameData,
    player_id: PlayerId,
    tech_id:   TechId,
) -> bool

pub fn tech_cost(
    state:     &GameState,
    data:      &GameData,
    player_id: PlayerId,
    tech_id:   TechId,
) -> ResourceCost

pub fn apply_pending_research(
    state:     &GameState,
    data:      &GameData,
    player_id: PlayerId,
) -> Vec<TechEffect>   // effects to apply at turn start
```

Research is turn-delayed: `StartResearch` deducts the cost and adds a `PendingResearch` entry with `ready_after` set to the current `round_number`. `apply_pending_research` (called in `StartOfTurn`) resolves entries where `state.round_number > entry.ready_after` and returns the effects to apply. Effects are then dispatched through `apply_command` entries. In a multiplayer game this means research completes at the start of the researching player's next turn in the following round — at most one full rotation of all players after submission.

### 8.7 Age Advance (`systems/age.rs`)

```rust
pub fn age_advance_eligible(
    state:     &GameState,
    data:      &GameData,
    player_id: PlayerId,
) -> bool

pub fn auto_upgrade_list(
    state:     &GameState,
    data:      &GameData,
    player_id: PlayerId,
    new_age:   Age,
) -> Vec<(UnitId, UnitKind)>   // (unit to upgrade, new kind)
```

`age_advance_eligible` checks that the player has researched at least the required number of technologies **from their current age** (not cumulatively across all ages) and has sufficient food and gold. The threshold per age transition is defined in `AgeAdvanceRecord` (3 techs from Dark Age to advance to Feudal, 7 from Feudal to Castle, 11 from Castle to Imperial). Only technologies whose `TechRecord.min_age` matches the player's current age are counted toward the threshold.

Age advancement applies `auto_upgrade_list` by replacing each existing unit's `kind` with its promoted variant, updating ATK/DEF/stats from the new `UnitRecord`, and retaining HP, ribbon, and position. Hero stats are updated to the new age's values from `CivRecord.hero_age_stats`. All Market offers owned by the player are refreshed immediately after the age state is updated (see §8.10).

### 8.8 Unit Merge System (`systems/merge.rs`)

Unit merging allows two units of the same `UnitKind`, both owned by the same player and both below 100 HP, to combine into one. This is a divergence from the original game; see REQUIREMENTS §18.

```rust
pub fn merge_eligible(
    state:        &GameState,
    initiator_id: UnitId,
    target_id:    UnitId,
) -> bool

pub fn merge_result(
    initiator: &UnitInstance,
    target:    &UnitInstance,
) -> MergeResult

pub struct MergeResult {
    pub surviving_id:       UnitId,           // always the target
    pub new_hp:             u32,              // min(initiator.hp + target.hp, 100)
    pub new_battles:        u8,               // weighted average (see formula below)
}
```

**Eligibility:** Both units must have the same `UnitKind`, be owned by the same player (not just the same team), both have `hp < 100`, the initiator must not yet have acted (`has_acted = false`; it may have already moved), and the initiator must be cardinally adjacent to the target. The typical sequence is `MoveUnit` (sets `has_moved = true`, `has_acted` remains `false`) followed by `MergeUnit`.

**Merge mechanic:** The player selects the initiator unit, moves it to be cardinally adjacent to the target, then selects the Merge action (displayed alongside Attack, Build, etc.). The initiator is removed from the map. The target gains HP up to a maximum of 100.

**`battles_entered` formula:** The surviving unit's battle count is the health-weighted average of both units:

```
new_battles = floor(
    (initiator.battles_entered * initiator.hp + target.battles_entered * target.hp)
    / (initiator.hp + target.hp)
)
```

This differs from the original game, where the target retains its own `battles_entered` unchanged.

**Post-merge state:** The target unit's `has_acted` is set to `true` (it may not act further this turn). The initiator's `UnitId` is removed from the game. Ribbons are re-derived from `battles_entered` after the merge.

---

### 8.9 Castle Training Offer (`systems/building.rs`)

The Castle does not have a static unit roster. Each time the player queries what the Castle can train, `castle_training_offer` assembles it dynamically:

```rust
pub fn castle_training_offer(
    state:   &GameState,
    data:    &GameData,
    owner:   PlayerId,
) -> Vec<UnitKind>
```

The offer always contains exactly:
1. The age-appropriate sword infantry unit (`LONGSWORDSMEN` at Castle Age, `DOUBLE_HANDED_SWORDSMEN` at Imperial Age).
2. `TREBUCHET` (always included from Castle Age onwards).
3. If `MatchConfig.civ_specials` is `true`: the civilization's special unit for the current age (looked up from `CivRecord`). If `civ_specials` is `false`: all five civilizations' special units for the current age.

**`civ_specials` flag — authoritative definition.** When `MatchConfig.civ_specials` is `false`, the following are removed: civilization cost discounts and cost upcharges (all entries in `CivRecord.cost_modifiers`), and the civilization's unique special unit exclusivity (it becomes available to all players via the Castle, as described in point 3 above). The following are **not** removed: hero units (they remain trainable from their civilization's Town Center), hero base stats (`CivRecord.hero_age_stats`), and hero powers (`HeroPowerRecord` entries). In other words, `civ_specials = false` levels the economic and unit-roster plane but does not touch heroes. This resolves any apparent conflict with documentation that says civs become "completely equal" — that phrase refers only to cost and roster symmetry, not to hero capabilities.

**`heroes_enabled` interaction.** `MatchConfig.heroes_enabled` is an independent flag. When `heroes_enabled` is `false`, hero units cannot be trained and have no powers regardless of `civ_specials`. When `heroes_enabled` is `true` and `civ_specials` is `false`, heroes are fully active (their powers apply normally) — hero powers are **not** a "civ bonus" gated by `civ_specials`. The two flags are orthogonal and may be set independently.

This function is called by `validate_command` (for `TrainUnit` from a Castle), by the query path (`query_train_options`), and by the `TrainUnit` apply path to confirm the unit is in the current offer before training. It is pure and requires no stored state on the `BuildingInstance`.

### 8.10 Market Training Offer (`systems/building.rs`)

The Market presents a **randomly refreshed offer** of 3 units. Unlike the Castle, the offer is stateful — it persists across commands and must be stored.

#### Offer storage

The active offer is stored on `BuildingInstance`:

```rust
pub struct BuildingInstance {
    // ... (existing fields) ...
    pub market_offer: Option<MarketOffer>,  // Some only for MARKET buildings
}

pub struct MarketOffer {
    pub units: [UnitKind; 3],   // the three offered units for this turn
}
```

`MarketOffer` is part of serialized `GameState` and is therefore deterministic across saves and network peers.

#### Pool construction

The candidate pool for Market offers is **static per age** and is precomputed once at startup, stored in `GameData`:

```rust
pub struct GameData {
    // ... existing fields ...
    pub market_pools: [Vec<UnitKind>; 4],  // indexed by Age (0 = Dark); computed at load time
}
```

`market_pools` is populated by `GameData::load`: for each age, it collects all units that any building — excluding Town Center, Castle, Market, Church, and Port — would produce at that age (using `BuildingRecord.unit_roster`). Mercenary units (`UnitRecord.is_mercenary = true`) are appended from the Market's own roster. The resulting pool is deduplicated and sorted for deterministic indexing.

The pool is fully determined by the data files, never by runtime state. It does not vary by player, civilization, or which buildings have been constructed. Rebuilding it at runtime (per-turn or on age-up) would always produce the same result; computing it once at load time and reading a slice from `GameData` is strictly correct and requires no runtime allocation.

`refresh_market_offer` samples from `data.market_pools[player.age as usize]` directly.

#### Offer refresh

```rust
pub fn refresh_market_offer(
    state:  &GameState,
    data:   &GameData,
    owner:  PlayerId,
    prng:   &mut PrngState,
) -> MarketOffer
```

Three units are sampled without replacement from the pool using the game PRNG. `refresh_market_offer` is called in two places inside `apply_command`:
- At the start of the owning player's turn (`StartOfTurn`), for every Market that player owns.
- When the player advances to a new age (`BeginAgeAdvance` resolution), immediately after the age state is updated, for every Market that player owns.

Purchasing a unit from the Market does **not** trigger a refresh of the remaining two slots.

#### Cost surcharge

Market purchases use the standard `TrainUnit { building_id, kind }` command, where `building_id` is the specific Market. `validate_command` checks that the requested unit kind appears in that Market's current `MarketOffer`. The cost surcharge (+50 gold for non-mercenary units) is applied inside `effective_cost` when the cost context indicates a Market building. Mercenary units (`UnitRecord.is_mercenary = true`) never receive the surcharge. See §7.4 for the cost calculation path.

### 8.11 Ruin Resolution (`systems/ruin.rs`)

```rust
pub fn resolve_ruin(
    state:  &GameState,
    data:   &GameData,
    unit_id: UnitId,
    prng:   &mut PrngState,
) -> RuinOutcome

pub fn ruin_unit_for_age(age: Age) -> UnitKind
```

One of five equally probable outcomes is selected via the game PRNG. The ruin tile is consumed (removed from `MapState.ruins`) regardless of outcome.

```rust
pub enum RuinOutcome {
    Coins,                           // +100 gold
    Goat,                            // +100 food
    Death,                           // exploring unit loses 50 HP (may die)
    Tech { granted: Option<TechId> }, // Some(id) if a tech was granted; None if none available
    Unit { spawned: Option<UnitKind> }, // Some(kind) if a unit was placed; None if no valid tile
}
```

**Tech selection:** The engine searches for an unresearched technology in the exploring player's current age first (including techs with unmet building prerequisites), then prior ages in descending order. If no unresearched tech exists across all ages, `granted` is `None`.

**Unit spawning:** The engine attempts to place a unit of `ruin_unit_for_age(player.age)` on a non-water, non-occupied tile adjacent to the ruin. It searches outward in a spiral from the ruin until a valid tile is found or the search is exhausted. If no valid tile exists, `spawned` is `None`.

The `RuinOutcome` value is wrapped in a `MessageLogEntry` of kind `RuinExplored` so the player sees the result. For `Tech` and `Unit` outcomes the log message includes the specific tech name or unit kind granted, or a "nothing available" note when `granted`/`spawned` is `None`.

## 9. Event System

Backend output is expressed as typed events. The `GameEvent` type is the union of all outgoing signals:

```rust
pub enum GameEvent {
    Audio(AudioEvent),
    Message(MessageLogEntry),
    VisibilityUpdate { player_id: PlayerId, map: VisibilityMap },
    UnitDied         { unit_id: UnitId },
    BuildingDestroyed { building_id: BuildingId },
    UnitConverted    { unit_id: UnitId, new_owner: PlayerId },
    AgeAdvanced      { player_id: PlayerId, new_age: Age },
    ResearchCompleted { player_id: PlayerId, tech_id: TechId },
    TurnStarted      { player_id: PlayerId },
    TurnEnded        { player_id: PlayerId },
    ObjectiveStateChanged { objective_id: ObjectiveId, satisfied: bool },
    MatchOver        { winner: Option<PlayerId> },
}

pub enum AudioEvent {
    UnitAttack      { attacker_kind: UnitKind },
    UnitDeath       { unit_kind: UnitKind },
    BuildingDestroy { building_kind: BuildingKind },
    AgeAdvance,
    ResearchComplete,
    HeroPowerActivate { civ: CivId, power_index: u8 },
}

pub struct MessageLogEntry {
    pub turn:    u32,
    pub kind:    MessageKind,
}

pub enum MessageKind {
    TurnIncome     { food: u32, gold: u32 },
    AttackOnFriendly { attacker_owner: PlayerId, target_id: UnitId, off_screen: bool },
    ResearchDone   { tech_id: TechId },
    RuinExplored   { outcome: RuinOutcome },
    // RuinOutcome variants carry enough detail for a useful log entry:
    //   Coins/Goat/Death: always logged
    //   Tech: logged with the tech id that was granted, or a "no techs available" note
    //   Unit: logged with the unit kind that was spawned, or a "no valid tile" note
    RandomEvent    { event: RandomEventKind },
    BuildingCaptured { building_id: BuildingId, new_owner: Option<PlayerId> },
    UnitCapWarning,
}
```

`apply_command` returns `Vec<GameEvent>`. The `aok-gdext` bridge iterates this list and dispatches to Godot signals, which drive UI updates, animation triggers, audio playback, and message log appends. The backend never calls into Godot.

---

## 10. Serialization & Save Model

### 10.1 Formats

`GameState` derives `serde::Serialize + serde::Deserialize`. Two format targets:

- **`bincode`** — byte-stable binary; used for save files, network transmission, and replay seed storage. Deterministic byte layout (no field reordering).
- **`serde_json` or `ron`** — human-readable; used for debug output and development inspection only. Not used in production save paths.

A version tag `format_version: u32` is prepended to every saved blob. A migration path is defined before the first public release.

### 10.2 Auto-Save Model

Auto-save is append-only. An I/O callback is registered with the engine at startup (provided by the `aok-gdext` layer). After every `apply_command` invocation, the engine hands the callback **only the single `ActionEntry` just produced** (the `EngineCommand` plus its PRNG snapshot), which the callback appends to the save file. The engine never re-serializes the full `GameState` per command and performs no I/O itself.

The full state is never stored in the live save; it is reconstructed by replaying the appended `ActionLog` from its seed state (§11.2). Because every applied command — including engine-internal `StartOfTurn`/`MatchInit` — is appended in order, loading mid-turn recovers partially completed turns exactly. The host in a multiplayer session owns the authoritative save (the append-only `ActionLog`), enabling replay from any point.

### 10.3 What Is Saved

A save file is a `SaveFile` struct. It stores no live `GameState`; state is reconstructed by replaying `action_log` from its seed state on load:

```rust
pub struct SaveFile {
    pub format_version: u32,
    pub match_config:   MatchConfig,
    pub action_log:     ActionLog,      // seed state + appended commands with PRNG snapshots
}
```

Single-player slots additionally bundle a `PlayerProfile`:

```rust
pub struct PlayerProfile {
    pub current_ep:        u32,
    pub lifetime_ep:       u32,
    pub campaign_progress: HashMap<CivId, u8>,   // mission index reached per campaign
    pub unlocked_maps:     HashSet<MapId>,
}
```

---

## 11. Replay System

### 11.1 ActionLog Structure

Each entry in the action log records the `EngineCommand` that was applied and the PRNG snapshot taken immediately before any random resolution in that command. Entries are not self-contained state diffs; both forward and backward navigation reconstruct state by re-executing the log from the seed state (§11.2).

```rust
pub struct ActionEntry {
    pub sequence:      u32,         // monotonically increasing across the whole match
    pub turn:          u32,
    pub player:        PlayerId,
    pub command:       EngineCommand, // player Command or engine InternalCommand
    pub prng_snapshot: PrngState,   // game-PRNG state immediately before any random resolution
}

pub struct ActionLog {
    pub seed_state: GameState,      // state at match start (turn 0)
    pub entries:    Vec<ActionEntry>,
}
```

### 11.2 Forward and Backward Scrubbing

**Forward and backward scrubbing both reconstruct state by re-executing `apply_command` from the seed state.** `replay_to_turn(log, data, target)` re-applies the logged `EngineCommand` sequence (using each entry's `prng_snapshot` to restore the game PRNG) from the seed up to the target index. Backward scrubbing re-executes from the seed to the earlier target rather than inverting individual mutations — there is no per-mutation inverse to maintain.

```rust
pub fn replay_to_turn(
    log:         &ActionLog,
    data:        &GameData,
    target_turn: u32,
) -> GameState
```

This is O(N²) over the command count in the worst case (each backward step may re-execute from the seed). This cost is accepted as a deliberate design decision. **Caching `GameState` snapshots at regular intervals to speed up backward scrubbing is explicitly out of scope**: it would require a second serialization path running in parallel with the action log, complicate the save model, and increase memory pressure — costs that are not justified given realistic match lengths. The benchmark in §26.4 validates that the O(N²) re-execution time is acceptable in practice, and that benchmark is the only guard on this property. If it is ever violated, the correct fix is to reduce command count or optimise `apply_command`, not to introduce snapshot caching.

### 11.3 Branching Replay

The replay viewer supports branching: at any point during replay scrubbing, the player may branch into a live "what-if" session. Branching works as follows:

1. Scrub forward or backward to the desired branch point (entry index N, state S).
2. Truncate `ActionLog.entries` to the first N entries.
3. The current `GameState` becomes S. The player takes control and new `ActionEntry` records are appended from N onward as normal.

A branch is fully represented as `(original_seed_state, Vec<ActionEntry>)` — identical in structure to a normal match log. No additional snapshot format is needed. Branched sessions can be saved, resumed, and themselves branched from. Forward replay (including branch creation) re-executes `apply_command` from the seed state, so `replay_to_turn` remains the canonical way to reconstruct state at any point.

### 11.4 Replay Viewer Fog Bypass

The replay viewer calls `full_visibility_map()` instead of reading `PlayerState.visibility`. The `VisibilityMap` passed to Godot for rendering is always fully revealed when in replay mode. The underlying `GameState` remains unmodified.

---

## 12. Networking

### 12.1 Model

One player acts as host. The host's machine runs a `MatchServer` instance alongside `aok-engine`. All players — including the host — maintain a full authoritative `GameState` and call `apply_command` locally. The host is the sole validator: it receives commands from clients, validates them, applies them, and broadcasts the command to all other clients who then apply it independently. Because the engine is fully deterministic, all machines converge to identical state without transmitting the state itself.

```
Client                         Host
  |                              |
  |--- SubmitCommand ----------→ |   validate + apply locally
  |                              |   broadcast Command to all other clients
  |←-- CommandBroadcast -------- |
  |    apply locally             |
```

This means clients can run the battle preview UI and all read-only queries locally without any round-trip to the host. The host's `apply_command` result is authoritative; if a client's local application were to diverge, the hash check (§12.3) will detect it.

### 12.2 Protocol Messages

```rust
pub enum ClientMessage {
    JoinLobby      { lobby_id: String, player_name: String },
    SubmitCommand  { turn: u32, command: Command },
    RequestResync,                       // on reconnect or detected desync
}

pub enum ServerMessage {
    LobbyJoined       { player_id: PlayerId, state: Vec<u8> },  // full state on join only
    CommandBroadcast  { sequence: u32, command: Command },       // apply this command locally
    StateHash         { turn: u32, hash: u64 },                  // periodic integrity check
    StateSnapshot     { state: Vec<u8> },                        // response to RequestResync
    PlayerEliminated  { player_id: PlayerId },
    MatchOver         { winner: Option<PlayerId> },
}
```

Full `GameState` is only transmitted on initial join and on resync. All other messages transmit only `Command` values.

### 12.3 Determinism & Desync Detection

Because all arithmetic is integer and the PRNG seed is part of `GameState`, the same command sequence applied to the same initial state will always produce identical results on every machine.

To detect silent divergence (caused by bugs, not network issues), the host broadcasts a `StateHash` message at the end of every turn. The hash is a fast non-cryptographic hash (e.g. `xxHash`) of the bincode-serialized `GameState`. Each client independently hashes its local state at the same point and compares. On mismatch, the client sends `RequestResync` and the host responds with a full `StateSnapshot`. Resync is a recovery path, not a normal operation; its occurrence should be logged for debugging.

Each player's `VisibilityMap` is excluded from the `StateHash` and is not serialized (§19.3). It is always derived by re-running `recompute_visibility` from unit/building positions and the SPIES research flag. Any divergence in the inputs that produce visibility will already show up in the hash through the underlying state fields.

---

## 13. GDExtension Boundary

### 13.1 Design

The `aok-gdext` crate exposes a single Godot class, `GameEngine`, that holds a `Box<GameState>`, a `ActionLog`, and an `Arc<GameData>`. The `ActionLog` is owned here — separate from `GameState` — so that `GameState` serialization never includes the append-only log (see §10.2). All Godot interaction routes through this class.

The boundary contract: **no Godot type crosses into `aok-engine`; no `aok-engine` type with Godot dependencies crosses out**. Communication uses `PackedByteArray` (serialized with bincode) for complex structs and primitive types for simple values.

### 13.2 Exposed API

```gdscript
# On the Godot side, GameEngine is a GDExtension class.

# Initialization
func new_match(config_bytes: PackedByteArray) -> void
func load_match(save_bytes: PackedByteArray) -> void

# Command submission
func submit_command(command_bytes: PackedByteArray) -> Dictionary  # {ok: bool, error: String}

# Queries (read-only; return serialized structs)
func query_reachable_tiles(unit_id: int) -> PackedByteArray        # Vec<TilePos>
func query_attack_targets(unit_id: int) -> PackedByteArray         # Vec<AttackTarget>
func query_battle_preview(attacker: int, target_bytes: PackedByteArray) -> PackedByteArray  # BattleResult
func query_build_positions(builder_id: int, kind_id: int) -> PackedByteArray  # Vec<TilePos>
func query_hero_powers(hero_id: int) -> PackedByteArray            # Vec<HeroPowerAvailability>

# State access
func get_state_snapshot() -> PackedByteArray    # full GameState for UI rendering
func get_visibility_map(player_id: int) -> PackedByteArray

# Event polling (called by Godot each frame or after submit_command)
func poll_events() -> Array[Dictionary]         # Vec<GameEvent> decoded to Godot Dictionaries
```

Godot signals emitted by `GameEngine` (driven by polled events):
- `unit_died(unit_id: int)`
- `building_destroyed(building_id: int)`
- `audio_event(event: Dictionary)`
- `message_log_entry(entry: Dictionary)`
- `visibility_updated(player_id: int)`
- `turn_started(player_id: int)`
- `match_over(winner_player_id: int)`

### 13.3 Rendering Responsibility

The Godot frontend is solely responsible for: rendering tiles, units, and buildings using the state snapshot; playing audio on `audio_event` signals; displaying the message log; animating movement and combat; and translating mouse/keyboard input into `Command` structs that are serialized and passed to `submit_command`. The frontend never computes game logic.

---

## 14. AI Module

### 14.1 Structure

The AI lives entirely in `systems/ai/`. It operates like a human player: it makes decisions one command at a time, observing the state after each command before deciding the next. This is necessary because later decisions (e.g. which unit to attack with) depend on the results of earlier ones (e.g. where units ended up after moving).

The AI driver loop in `apply_command`'s caller calls `next_ai_command` repeatedly until it returns `None` (meaning the AI has chosen to end its turn):

```rust
/// Returns the next command the AI wants to submit, given the current state.
/// Returns None when the AI is done for this turn (equivalent to EndTurn).
pub fn next_ai_command(
    state:       &GameState,
    data:        &GameData,
    player_id:   PlayerId,
    personality: AiPersonality,
    difficulty:  Difficulty,
) -> Option<Command>
```

Each call to `next_ai_command` is a pure function over the current `GameState`. It evaluates the position, selects one action, and returns it. The caller submits it via `apply_command`, receives the new `GameState`, and calls `next_ai_command` again with the updated state. This loop continues until `None` is returned or `EndTurn` is submitted.

The AI uses its **own PRNG**, entirely separate from the game PRNG (`GameState.prng`, which is reserved for ruin/conversion/random-event resolution — see §15). The AI PRNG is seeded once at the start of the AI's turn from a deterministic function of the current game state (e.g. `match_id`, `round_number`, and `player_id`) and is then advanced normally across that turn's decisions, so repeated tie-breaks within a turn differ. It is ephemeral: it is not stored in `GameState` and not recorded in the `ActionLog`. Replay does not re-run the AI — it re-applies the AI's resulting `Command`s from the log — so AI decisions remain deterministic without ever touching the game PRNG sequence.

### 14.2 Personalities

Three profiles as specified in §13.3: `Attila` (aggressive), `Turtle` (defensive), `Ave`. Each personality is a priority-weighted decision tree evaluated over the current game state. Difficulty (`Easy`, `Medium`, `Hard`) scales the quality of the evaluation function (search depth and heuristic accuracy) rather than changing the rules.

Each call to `next_ai_command` must complete within a time budget compatible with the 16ms full turn resolution target. On maximum map sizes this budget is shared with all other per-turn computation.

---

## 15. PRNG

```rust
pub struct PrngState {
    seed: u64,
}

impl PrngState {
    pub fn from_seed(seed: u64) -> Self
    pub fn next_u64(&mut self) -> u64           // xorshift64
    pub fn roll_chance(&mut self, pct_x100: u32) -> bool  // true if roll < pct_x100 / 10000
    pub fn pick_one(&mut self, n: u32) -> u32   // uniform in [0, n)
}
```

Algorithm: xorshift64 — period 2^64−1, no floating point, trivially serializable.

The PRNG state is part of `GameState` and is serialized with it. Every command that uses the PRNG records a `PrngState` snapshot in its `ActionEntry.prng_snapshot` before consumption. Replay uses these snapshots to restore the PRNG state before re-executing random-resolution commands, ensuring identical outcomes.

PRNG is used only for: ruin outcome selection, conversion success rolls, and random event selection. No other game logic uses randomness. This `PrngState` is the **game PRNG**; the AI's tie-breaking PRNG is a separate, ephemeral generator that is not part of `GameState` (see §14.1).

---

## 16. Performance Contracts

These are hard requirements from §16.2:

| Requirement                | Target                              | Implementation approach                                                                                  |
|----------------------------|-------------------------------------|----------------------------------------------------------------------------------------------------------|
| Full turn resolution       | < 16 ms                             | Batch all `apply_command` calls for a turn; no per-command I/O                                           |
| Pathfinding on 200×200 map | < 5 ms                              | A* with integer priority queue; `reachable_tiles` uses Dijkstra-style BFS with early exit at move budget |
| Vision recompute           | < 5 ms per player                   | Sight BFS with a flat bitset visibility accumulator; early exit when budget exhausted                    |
| State serialization (full) | < 5 ms                              | `bincode` on `GameState`; pre-allocated buffer                                                           |
| AI turn generation         | < 16 ms shared with turn resolution | Depth-limited search; configurable by difficulty                                                         |

All measurements are on a single-threaded workload. No async I/O or threading is used in the engine core. 

---

## 18. Out of Scope

The following are noted here to prevent scope creep in the architecture:

- **Audio assets.** `AudioEvent` values are emitted; the `aok-gdext` layer maps them to asset playback. No audio asset loading, format handling, or mixing logic exists in either crate.
- **Modding tooling.** The data-driven architecture makes the game moddable by editing data files. No in-engine modding UI, schema editor, or mod packaging tooling is provided in the initial version.
- **In-engine campaign editor.** Campaigns are loaded from data files. The editor that produces those files is out of scope.
- **Player authentication.** Players join online matches by lobby ID. No account system, authentication, or matchmaking service is part of this scope.
- **UI/UX design.** Scene layout, animation curves, art assets, and HUD design are frontend concerns outside this document.

---

## 19. Remaining Type Definitions

This section fills in the concrete types that are referenced throughout the document but not yet fully defined.

### 19.1 MatchConfig

```rust
pub struct MatchConfig {
    pub match_id:          u64,
    pub mode:              MatchMode,
    pub map_id:            Option<MapId>,          // None = procedurally generated from map_seed
    pub map_seed:          u64,
    pub player_configs:    Vec<PlayerConfig>,      // length 1–4
    pub starting_age:      Age,
    pub victory_condition: VictoryCondition,
    pub blackmap:          bool,
    pub fog_of_war:        bool,
    pub heroes_enabled:    bool,
    pub civ_specials:      bool,
    pub random_events:     bool,
    pub experiments:       ExperimentFlags,
}

pub enum MatchMode {
    SinglePlayerScenario,
    Campaign { civ: CivId, mission_index: u8 },
    Hotseat,
    Online   { lobby_id: String },
}

pub struct PlayerConfig {
    pub player_id: PlayerId,
    pub civ:       CivId,
    pub is_ai:     bool,
    pub personality: Option<AiPersonality>,  // required when is_ai = true
    pub difficulty:  Option<Difficulty>,
    pub team:        u8,                     // 0 = FFA; shared value = allied
}

pub enum VictoryCondition {
    Conquest,                  // destroy all of every enemy's units AND buildings
    Wonder { turns_required: u32 },
    TimeLimit { days: u32 },   // game ends when round_number exceeds days (checked at the
                               // turn-order wrap in EndTurn); highest Empire Points wins (20/40/60)
}

bitflags! {
    pub struct ExperimentFlags: u8 {
        const NAVAL = 0b00000001;
    }
}
```

Under `Conquest`, a player is **eliminated when they have no remaining units and no remaining buildings** (consistent with the manual's conquest rule); having zero Town Centers alone does not eliminate a player, since they may still hold units and rebuild. `PlayerState.is_eliminated` is set when this condition is met, and `EndTurn` skips eliminated players when advancing `active_player`. The match is won by the last surviving player (or team) under `Conquest`, by `Wonder` completion (§21), or by highest `EmpirePoints` at the `TimeLimit`.

### 19.2 CivRecord

`CivRecord` is the complete declaration of a civilization. Adding a new civilization means adding a new `CivRecord` data file; no engine code changes are needed.

```rust
pub struct CivRecord {
    pub id:                 CivId,
    pub hero_unit:          UnitKind,
    pub special_unit:       UnitKind,
    pub special_unit_elite: UnitKind,
    pub hero_age_stats:     [HeroAgeStat; 4],       // indexed by Age (0 = Dark)
    pub cost_modifiers:     Vec<CostModifierEntry>, // per-unit/building discounts and premiums
    pub resource_bonus:     ResourceBonus,
}

pub struct HeroAgeStat {
    pub atk: u32,
    pub def: u32,
}

/// A flat cost delta applied to a specific training or construction target.
/// delta < 0 = discount (subtract from base cost); delta > 0 = upcharge (add to base cost).
/// The delta magnitude is determined by item category (see REQUIREMENTS.md §2.2).
pub struct CostModifierEntry {
    pub target:      CostModifierTarget,
    pub food_delta:  i32,
    pub gold_delta:  i32,
}

pub enum CostModifierTarget {
    Unit     (UnitKind),
    Building (BuildingKind),
    Tech     (TechId),
    Category (UnitCategory),
}

/// Persistent economy bonus applied to a player's income or research costs.
pub enum ResourceBonus {
    MineIncomeFlat   { amount: u32 },   // Britons, Saracens: Mine gold income 150 → 160/turn
    FarmIncomeFlat   { amount: u32 },   // Franks, Japanese: Mill/Farm food income 50 → 55/turn
    ResearchCostFlat { delta: i32 },    // Mongols: −15 food / −15 gold on every tech research
}
```

The category-specific delta magnitudes (e.g. Units ±10/±10, Castles ±100/±100) are declared in REQUIREMENTS.md §2.2 and drive the values stored in `food_delta` / `gold_delta` on each `CostModifierEntry`.

### 19.3 VisibilityMap

```rust
pub struct VisibilityMap {
    /// Flat row-major array: index = y * map_width + x.
    /// Dimensions match MapState (width × height).
    pub tiles: Vec<VisibilityState>,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VisibilityState {
    Blackmap,   // never seen; terrain and units both hidden
    FogOfWar,   // previously seen; terrain visible, units/buildings hidden
    Visible,    // currently within sight range of at least one friendly source
}
```

`VisibilityMap` is a field of `PlayerState` but is **not serialized** (`#[serde(skip, default)]`). It is always initialized as all-Blackmap at `MatchInit` and is fully reconstructed during replay by the `StartOfTurn` calls that invoke `recompute_visibility`. Because it is derived state, it is also excluded from the `StateHash` (§12.3). The `SPIES` technology, once researched, causes `recompute_visibility` to dynamically include all enemy Town Center complex tiles (the TC tile itself, all cardinally adjacent town buildings, and all enemy-owned Towers) as permanently `Visible`, regardless of sight range. This is computed fresh each time `recompute_visibility` runs, so Town Center complexes built after SPIES was researched are also revealed. No static `HashSet<TilePos>` is stored; SPIES visibility is always derived from the current map state. This is a divergence from the original game; see REQUIREMENTS §18.

### 19.4 BattleBreakdown

The `BattleBreakdown` struct powers the pre-battle preview UI (§9.2). Because `preview_battle` and `resolve_battle` share the same logic path, the preview and the resolution are guaranteed to agree.

```rust
pub struct BattleBreakdown {
    pub attacker:     SideBreakdown,
    pub defender:     SideBreakdown,
    pub is_favorable: Favorability,
}

pub struct SideBreakdown {
    pub current_hp:    u32,
    pub predicted_hp:  u32,    // HP after combat; 0 = killed
    pub effective_atk: u32,
    pub effective_def: u32,
    pub modifiers:     Vec<ModifierLine>,
    pub strikes_first: bool,
}

pub struct ModifierLine {
    pub label:   ModifierLabel,   // human-readable tag for the UI
    pub atk_pct: i32,             // 0 if not affecting ATK
    pub def_pct: i32,             // 0 if not affecting DEF
}

/// Coarse favorability signal for the combat advisor (§9.2).
pub enum Favorability {
    Favorable,     // attacker kills defender and survives
    Unfavorable,   // attacker dies or takes disproportionate damage
    Even,
}

pub enum ModifierLabel {
    Terrain,
    Ability    (Ability),
    TypeAdvantage,
    Technology (TechId),
    HeroPower,
    Veteran    { ribbons: u8 },
}
```

### 19.5 PendingResearch

```rust
pub struct PendingResearch {
    pub player_id:  PlayerId,
    pub tech_id:    TechId,
    pub ready_after: u32,    // round_number at submission time; effect becomes active when
                             // state.round_number > ready_after (i.e. the following round)
}
```

Hero respawn does not require a separate pending structure. It is handled by a standard `TrainUnit { building_id: church_id, kind: hero_kind }` command (see REQUIREMENTS §8.4). The Church validates that the player's hero is not currently on the map and that hero respawn is enabled for the current game mode. The hero enters play at 50 HP and inactive, per §7.6.

### 19.6 ResourceCost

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

`ResourceCost` is used for training costs, research costs, building costs, and age-advance costs throughout the engine. It is never stored as a float.

### 19.7 BuildingInstance

```rust
pub struct BuildingInstance {
    pub id:              BuildingId,
    pub kind:            BuildingKind,
    pub owner:           PlayerId,
    pub hp:              u32,          // 0..=100; 0 = destroyed
    pub pos:             TilePos,      // top-left tile for 2×2 buildings
    pub held_relics:     u8,           // count of relics currently stored here (Church only)
    pub market_offer:    Option<MarketOffer>,  // Some only for MARKET buildings; refreshed each turn
    pub connected_tc_id: Option<BuildingId>,  // for is_town_building = true buildings: the Town Center
                                              // this building was placed adjacent to. Set at construction
                                              // time; set to None when the owning TC is destroyed and the
                                              // building becomes neutral. Used by capture_connected_buildings
                                              // to identify the correct complex without relying on BFS
                                              // over ownership (which breaks if two nearby TCs have both
                                              // been destroyed and left neutral buildings adjacent to each other).
}

pub struct MarketOffer {
    pub units: [UnitKind; 3],   // the three units currently on offer
}
```

For 2×2 buildings (Castle, Wonder), `pos` is the top-left corner. All four tiles of the footprint are registered in `MapState.buildings` pointing to the same `BuildingId`. Queries on any of the four tiles resolve to the same `BuildingInstance`. The occupancy check in `placement_valid` must test all four tiles of the footprint.

### 19.8 WonderTimer

```rust
pub struct WonderTimer {
    pub owner:           PlayerId,
    pub building_id:     BuildingId,
    pub turns_required:  u32,
    pub turns_elapsed:   u32,   // incremented at start of owner's turn when Wonder is intact
}
```

There can be at most one `WonderTimer` per player in `GameState.wonder_timers`. The timer is only created when the owner has the Wonder victory condition selected. See §21 for the full resolution logic.

---

## 20. Building Construction & Capture

### 20.1 Placement Validation

`placement_valid(state, data, player_id, kind, pos) -> Result<(), PlacementError>` enforces the full constraint set from §5.4 and §5.5:

1. **No Town Center, no buildings.** If the player currently has zero Town Centers (including the white-flag neutral state after TC destruction), they may not build any building except a Town Center.
2. Each tile in the footprint (1×1 or 2×2) must have `buildings_allowed` flags that include the building's category. The category is looked up from `BuildingRecord`.
3. The building's `min_age` must be ≤ the player's current age.
4. For `is_town_building = true` buildings, at least one tile in the footprint must be cardinally adjacent to an existing friendly Town Center tile.
5. Towers may only be placed on the four diagonal tiles of the player's Town Center (§5.5). The validation checks both the diagonal constraint and that the tile is unoccupied.
6. Mills must be placed on a `resource_tiles` tile of kind `Wheat`. Mines must be placed on a `resource_tiles` tile of kind `GoldDeposit`. Farms must be cardinally adjacent to a friendly Mill.
7. Ports must be placed on a land tile cardinally adjacent to at least one `NAVAL_ONLY` tile. Enabled only when `ExperimentFlags::NAVAL` is set.
8. All footprint tiles must be free of existing units and buildings.
9. The player must have sufficient resources (via `effective_cost`).
10. Building caps (Town Center cap = 4, Castle cap = TC count, Port cap = TC count) must not be exceeded.

**Town Center additional constraints:**
- A new Town Center must be at least 7 tiles from any existing Town Center or white-flag tile, measured by Manhattan distance (inclusive on both ends — the existing TC/flag tile and the proposed TC tile both count toward the 7).
- A Town Center may not be placed on a resource tile (`Wheat`, `GoldDeposit`).
- A Town Center may not be placed on a `relics` tile.
- It may be placed on Ruin, Coin, or Goat tiles; if it is, the consumable effect is resolved first (as if a unit stepped on the tile), then the building is placed.

`placement_valid` is a pure function over `&GameState` and `&GameData`. It is called both by `validate_command` (pre-mutation check) and by `query_build_positions` (to enumerate all valid positions for the UI).

### 20.2 Town Capture

When a Town Center is destroyed, the `apply_command` handler for unit attacks runs `capture_connected_buildings` after recording the destruction:

```rust
fn capture_connected_buildings(
    state:     &mut GameState,
    data:      &GameData,
    destroyed_tc_id: BuildingId,
    new_owner: Option<PlayerId>,  // None = neutral/abandoned
)
```

The algorithm:

1. Scan all `BuildingInstance`s whose `connected_tc_id == Some(destroyed_tc_id)`. This is the complete connected town complex — no BFS over ownership is needed, and the result is unambiguous even when neutral buildings from multiple previously destroyed TCs are adjacent to each other.
2. All buildings in that set have their owner set to `None` (neutral) and their `connected_tc_id` set to `None`.
3. If a new Town Center of a different player is subsequently built adjacent to any tile in that complex (handled in the `BuildBuilding` apply path), ownership of all still-neutral buildings whose `connected_tc_id` was `None` and whose tile is reachable in the complex transfers to the new Town Center's owner. At that point their `connected_tc_id` is set to the new TC's `BuildingId`.

**White flag state:** When a Town Center is destroyed, its former tile is added to `MapState.white_flag_tiles: HashMap<TilePos, BuildingId>`, mapping the tile position to the destroyed TC's `BuildingId`. The white flag tile:
- Counts as an existing Town Center for the purposes of the 7-tile TC placement distance rule (no new TC may be placed within 7 tiles of a white flag tile).
- Produces no income and cannot be repaired or owned.
- Disappears when all buildings that had `connected_tc_id == Some(destroyed_tc_id)` are destroyed. If the TC had no connected town buildings at the time of destruction, the white flag entry is removed immediately.
- The stored `BuildingId` in `white_flag_tiles` is used to check the disappearance condition without rescanning adjacency.

**Neutral building rules (between TC destruction and new TC construction):**
- Neutral town buildings produce no income for any player.
- Any unit (including enemies) may attack and destroy neutral buildings.
- No player may repair neutral buildings.
- No player may build on a tile occupied by a neutral building.

**Relic in a neutral Church:** If a Church holding a relic becomes neutral, the relic remains in place. It may be recovered by any Monk that destroys the Church (the Church collapses to a tile, dropping the relic there, from which any Monk may pick it up).

Mill-to-Farm ownership follows the same logic: when a Mill is destroyed, surrounding Farms become neutral. When a new Mill is built on the same wheat tile, adjacent Farms transfer to the new Mill's owner.

Building ownership transfer emits a `MessageLogEntry` of kind `BuildingCaptured` so the affected player sees the notification.

### 20.3 Villager Repair

The `RepairBuilding` command is only valid for units with the `BUILD` ability. Each use of the ability restores a fixed amount of HP (defined in `GameData` as a global constant, initially 20 HP per action). Repair consumes the unit's action for the turn. A building cannot be repaired above its maximum HP (100). Repaired buildings immediately update their income contribution.

---

## 21. Wonder Victory Condition

A Wonder victory is active when `MatchConfig.victory_condition == VictoryCondition::Wonder { turns_required }`.

**Timer creation:** When `apply_command` processes `BuildBuilding` for a Wonder, if the Wonder victory condition is active, a `WonderTimer` entry is created in `GameState.wonder_timers` for the building's owner.

**Timer advance:** At the start of the Wonder owner's turn (inside `StartOfTurn`), if the Wonder is intact (hp > 0), `turns_elapsed` is incremented. If `turns_elapsed == turns_required`, the match ends with that player as the winner and a `MatchOver` event is emitted.

**Timer reset:** When a Wonder is damaged but not destroyed, the timer is **not** reset (§13.5). When a Wonder is destroyed (HP reaches 0), the `WonderTimer` for that player is removed entirely. If the player subsequently builds a new Wonder, a fresh timer is created.

**Multiple players:** Each player may have at most one Wonder and one `WonderTimer`. The first player to tick their timer to completion wins. In the case of simultaneous completion (two players reach `turns_required` on the same turn), the player with the lower `PlayerId` is the tiebreaker. This is deterministic and requires no PRNG roll.

---

## 22. Scoring & Empire Points

### 22.1 Score Categories

`calculate_empire_points(state, data, player_id) -> EmpirePoints` is a pure function called at match end (and optionally at turn boundaries for display). It aggregates across four categories from §13.4:

```rust
pub struct EmpirePoints {
    pub military:    u32,
    pub economy:     u32,
    pub research:    u32,
    pub exploration: u32,
    pub total:       u32,
    pub breakdown:   ScoreBreakdown,  // for the post-match screen
}
```

**Military** (`military`): units trained (weighted by unit ATK), buildings constructed, technologies researched that are military in scope (Blacksmith, Barracks, Stable, Archery Range, Siege Workshop), and total damage dealt (tracked in a `damage_dealt: u32` accumulator on `PlayerState`, incremented in `apply_command` after each combat resolution).

**Economy** (`economy`): Villager count at match end, economic buildings owned (Mill, Mine, Farm, Market), economic technologies researched, total income per turn (food + gold), and current treasury (food + gold).

**Research** (`research`): Count of technologies researched, weighted by their cost tier. Age advancement itself contributes a fixed bonus per age reached above Dark.

**Exploration** (`exploration`): Count of tiles transitioned out of Blackmap status (tracked as `tiles_revealed: u32` on `PlayerState`), ruins explored (tracked as `ruins_explored: u8`).

The weights and multipliers within each category are declared as constants in `systems/scoring.rs`. Changing the scoring formula requires only changing those constants.

### 22.2 Empire Points & Player Profile

At the conclusion of a match, `EmpirePoints.total` is added to `PlayerProfile.current_ep` and `PlayerProfile.lifetime_ep`. Lifetime EP is never spent and determines the player's Emperor Rank. Current EP is spent in the bonus shop (maps, starting units) and decrements when spent.

The `PlayerProfile` is stored in a separate save slot from `SaveFile` and is never part of `GameState`. It is serialized independently using the same `bincode` path.

---

## 23. Campaign System

### 23.1 MissionConfig

Campaign missions are loaded from RON files at startup, not embedded in the binary (except for test fixtures). Each file is a `MissionConfig`:

```rust
pub struct MissionConfig {
    pub id:                 MissionId,
    pub campaign_civ:       CivId,
    pub mission_index:      u8,            // 0-based; campaign display order
    pub title:              String,
    pub map_id:             MapId,
    pub starting_age:       Age,
    pub initial_resources:  ResourceCost,
    pub starting_units:     Vec<StartingUnit>,  // overrides default scenario starting state
    pub blackmap:           bool,
    pub fog_of_war:         bool,
    pub hero_respawn:       bool,          // §8.4: disabled during campaign missions
    pub player_civ:         CivId,
    pub ai_configs:         Vec<AiConfig>,
    pub objectives:         Vec<Objective>,
    pub bonus_objectives:   Vec<Objective>,
    pub dialog:             Vec<DialogEntry>,
}

pub struct AiConfig {
    pub player_id:   PlayerId,
    pub civ:         CivId,
    pub personality: AiPersonality,
    pub difficulty:  Difficulty,
    pub team:        u8,
}

pub struct StartingUnit {
    pub player_id: PlayerId,
    pub kind:      UnitKind,
    pub pos:       TilePos,
    pub hp:        u32,   // starting HP for this unit. The conventional default is 50 (per §7.6),
                          // but scenario designers may set any value in [1, 100]. The engine does
                          // not clamp or override this field; it is the scenario author's
                          // responsibility to set a value appropriate for the mission.
}
```

### 23.2 Objectives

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
    SurviveNTurns     { turns: u32 },
    ControlTownCenter { target_owner: PlayerRole },
    ReachAge          { age: Age },
    TrainUnit         { kind: UnitKind, count: u32 },
    DeliverRelic      { relic_tile: TilePos },
    /// Escape hatch for unique mission events; condition_id is matched by
    /// a lookup in an optional mission-specific condition hook table.
    Custom { condition_id: String },
}

pub enum PlayerRole {
    Self_,
    AllEnemies,
    SpecificPlayer(PlayerId),
}
```

Objective **condition logic is bespoke per-mission code compiled into `aok-engine`**, dispatched by the mission identifier in `MatchConfig` (`MatchMode::Campaign { mission_index, .. }`) and evaluated against `&GameState`. This keeps campaign objectives flexible — a mission may express creative, civilization-themed win conditions in code — while win detection stays in the engine, never in the frontend. The `ObjectiveKind` variants above are a library of common reusable conditions that mission code may evaluate as pure predicates over `&GameState`; `Custom { condition_id }` dispatches to a mission-specific hook for anything bespoke. No objective stores internal progress (`SurviveNTurns` simply compares `state.round_number` against its threshold, making it player-count-agnostic).

A generic system owns each objective's **display text** and **done/not-done boolean status**. After relevant state mutations the engine re-evaluates the active mission's objectives, emits `ObjectiveStateChanged { objective_id, satisfied }` when a status flips, and emits `MatchOver` when all primary objectives are satisfied. Bonus objectives are checked independently; satisfying them adds to `EmpirePoints` but does not end the match.

### 23.3 Dialog

```rust
pub struct DialogEntry {
    pub trigger:  DialogTrigger,
    pub speaker:  String,
    pub text:     String,
    pub portrait: String,   // asset key; loaded by Godot
}

pub enum DialogTrigger {
    MatchStart,
    TurnStart { turn: u32 },        // fires when state.round_number == turn (checked at round boundary)
    ObjectiveCompleted { objective_id: ObjectiveId },
    UnitKilled { unit_kind: UnitKind, owner: PlayerRole },
    AgeReached { age: Age },
    Custom     { condition_id: String },
}
```

Dialog presentation is frontend-only: when the engine emits `TurnStarted` or `ObjectiveStateChanged` events, the Godot layer checks the `MissionConfig.dialog` table for matching triggers and presents the dialog. The engine never pauses for dialog; that is a UI concern. The **dialog table** lives in the `aok-gdext` layer and is never passed into `aok-engine`. The engine does, however, receive the mission identifier and the objective metadata (id, display text, `is_bonus`) it needs to dispatch per-mission condition code, report objective status via `ObjectiveStateChanged`, and emit `MatchOver`. Objective evaluation is an engine responsibility; dialog is not.

### 23.4 Campaign Progression

`PlayerProfile.campaign_progress: HashMap<CivId, u8>` stores the highest unlocked mission index per campaign. On mission completion, the `aok-gdext` layer increments the profile entry and persists the profile. The engine itself has no awareness of campaign progression; it only resolves individual matches.

---

## 24. Map Loading

### 24.1 MapFile Format

Maps are stored as RON files. A `MapFile` is loaded at match start and translated into `MapState`.

```rust
pub struct MapFile {
    pub id:                MapId,
    pub width:             u16,
    pub height:            u16,
    pub tiles:             Vec<TerrainType>,           // flat row-major; length = width × height
    pub starting_positions: Vec<(PlayerId, TilePos)>, // suggested Town Center tile per player
    pub relics:            Vec<TilePos>,
    pub ruins:             Vec<TilePos>,
    pub pickups:           Vec<(TilePos, PickupKind)>,       // Goat, Coin (one-time)
    pub resource_tiles:    Vec<(TilePos, ResourceTileKind)>, // Wheat, GoldDeposit (permanent)
    pub fish:              Vec<TilePos>,               // experimental; populated only when NAVAL
}
```

`MapFile` is validated at load time: all tile positions must be within bounds, no two non-empty special tiles may overlap, starting positions must be on `buildings_allowed` terrain, and `fish` tiles must be on `NAVAL_ONLY` terrain.

### 24.2 MapState Initialization

`MapState::from_file(file: &MapFile) -> MapState` is a pure constructor:

1. Copy `tiles` directly.
2. Initialize `units` and `buildings` as empty `HashMap`s.
3. Populate `relics`, `ruins`, `pickups`, `resource_tiles`, and `fish` from the file.
4. The `starting_positions` field is consumed by the match-start logic (part of `apply_command` for `MatchInit`) to place each player's initial Town Center and starting units; it is not stored in `MapState`.

### 24.3 Procedural Maps

When `MatchConfig.map_id` is `None`, a map is generated from `map_seed` using a deterministic procedural algorithm (seeded separately from the game PRNG). The generator produces a `MapFile`-equivalent struct in memory and follows the same validation path. The procedural generator is in `data/map_gen.rs` and has no state of its own.

---

## 25. Data File Format

All static game data is stored as RON files in `aok-engine/data/`. They are loaded by `GameData::load(path: &Path)` at startup. Development builds can reload data at runtime without restarting; production builds embed the data via `include_str!` for distribution.

Below are representative examples of the RON schema for each record type. These are the authoritative serialized forms; the Rust structs derive `serde::Deserialize` to accept them directly.

### 25.1 Terrain Record

```ron
// data/terrain/plains.ron
(
    type: PLAINS,
    speed_cost: 2,
    sight_cost: 2,
    defense_boost: 0,
    range_boost: 0,
    sight_boost: 0,
    terrain_id: 3,
    buildings_allowed: "ALL",
    special: ["PLAINS_CHARGE_BONUS"],
)
```

### 25.2 Unit Record

```ron
// data/units/knights.ron
(
    kind: KNIGHTS,
    speed: 10,
    attack_range: 1,
    attack_stat: 200,
    defense_stat: 200,
    cost_food: 190,
    cost_gold: 45,
    sight: 7,
    is_horse: true,
    abilities: ["PLAINS_CHARGE"],
    promoted_unit: Some(CAVALIERS),
    category: Cavalry,
    is_mercenary: false,
    is_hero: false,
    civ_exclusive: None,
)
```

### 25.3 Technology Record

```ron
// data/techs/iron_casting.ron
(
    id: IRON_CASTING,
    building: BLACKSMITH,
    cost_food: 250,
    cost_gold: 750,
    min_age: Castle,
    effects: [
        UnitStatPct(
            target: AgeCategoryTarget(age: 3, category: Infantry),
            stat: Atk,
            pct: 25,
        ),
        UnitStatPct(
            target: AgeCategoryTarget(age: 3, category: Cavalry),
            stat: Atk,
            pct: 25,
        ),
    ],
)
```

### 25.4 Hero Power Record

```ron
// data/hero_powers/joan_of_arc.ron
[
    (   // power 0: Inspiration
        condition: Always,
        effects: [HpDelta(amount: 20)],
        scope: SelfAndCardinalAdjFriendly,
        duration: CurrentTurnOnly,
    ),
    (   // power 1: Divine Purpose
        condition: Always,
        effects: [HpDelta(amount: 5)],
        scope: AllFriendly,
        duration: CurrentTurnOnly,
    ),
    (   // power 2: Blinding Faith
        condition: HasVisibleEnemies,
        effects: [DefPct(pct: -25)],
        scope: VisibleEnemy,
        duration: CurrentTurnOnly,
    ),
    (   // power 3: Weakened Resolve
        condition: HasAdjOrDiagEnemies,
        effects: [HpDelta(amount: -25)],
        scope: AdjOrDiagEnemy,
        duration: CurrentTurnOnly,
    ),
]
```

### 25.5 Civilization Record

```ron
// data/civs/franks.ron
(
    id: FRANKS,
    hero_unit: JOAN_OF_ARC,
    special_unit: THROWING_AXEMEN,
    special_unit_elite: ELITE_THROWING_AXEMEN,
    hero_age_stats: [
        (atk: 200, def: 350),   // Dark
        (atk: 250, def: 400),   // Feudal
        (atk: 300, def: 450),   // Castle
        (atk: 350, def: 500),   // Imperial
    ],
    cost_modifiers: [
        // example entries; full table TBD in data file
        (target: Unit(THROWING_AXEMEN),      food_delta: -10, gold_delta: -10),
        (target: Unit(ELITE_THROWING_AXEMEN), food_delta: -10, gold_delta: -10),
    ],
    resource_bonus: FarmIncomeFlat(amount: 55),   // 50 → 55 food/turn
)
```

---

## 26. Testing Strategy

### 26.1 Philosophy

Because all game logic lives in pure functions in `aok-engine`, all tests can be run with `cargo test` — no Godot instance, no graphics context, no network. This is a first-class requirement, not an afterthought.

### 26.2 Test Categories

**Unit tests** (`#[test]` in each module) cover individual pure functions in isolation:

- `modifier::stack`: given a known set of `ModifierSource` values, assert the correct `effective_stat` result.
- `systems::combat`: assert `resolve_battle` output for specific attacker/defender stat combinations, including edge cases (FIRST_STRIKE ordering, RAPID_FIRE second hit, FRENZY HP override, ZEAL healing, NO_COUNTERATTACK suppression, BUILDINGS_ONLY counterattack suppression).
- `systems::movement`: assert that pathfinding respects terrain costs, building-on-tile cost override (cost 1 regardless of terrain), impassable tiles, enemy unit blocking, and ability-based cost overrides (SCOUT).
- `systems::vision`: assert that sight BFS correctly accounts for `sight_cost` terrain, `sight_boost` on elevated terrain, and that SPIES dynamically reveals newly built enemy TC complexes.
- `systems::income`: assert income calculation for buildings at various HP percentages, relic income with and without ILLUMINATION, and trade rate at each improvement level.
- `systems::merge`: assert `merge_eligible` rejects mismatched kinds, full-HP units, and allied (non-owned) units; assert `merge_result` HP cap at 100; assert weighted `battles_entered` formula for several HP/battle combinations.
- `data::registry`: assert that `GameData::load` validates cross-references and rejects invalid records.

**Command integration tests** construct a minimal `GameState`, submit a sequence of `Command` values through `validate_command` + `apply_command`, and assert the resulting state. These test end-to-end flows:

- Full combat round including ribbon accumulation.
- Age advancement: prerequisite check, auto-upgrade of all units, hero stat update, tech grant for prior ages.
- Research: cost deduction, pending queue, effect application on the following turn.
- Building capture: destroying a TC and placing a new one transfers connected town buildings; white flag tile blocks new TC within 7 tiles.
- Transport embark/disembark cycle including destruction of transport with passengers.
- Hero power activation: precompute context, condition evaluation, effect application; for transient stat powers, a `StatMod` is attached to each affected unit at activation and is read by subsequent combat queries, then expired at end of turn.
- Turn income at start of turn including damage-scaled building income.
- Unit merge: initiator removed, target gains HP (capped at 100), `battles_entered` weighted average applied, surviving unit `has_acted = true`.

**Replay determinism tests** are the highest-confidence correctness check:

```rust
#[test]
fn replay_is_deterministic() {
    let (initial_state, commands) = load_test_fixture("fixtures/scenario_a.ron");
    let data = GameData::load_test();

    // Play through via apply_command
    let mut state = initial_state.clone();
    let mut log = ActionLog::new(initial_state.clone());
    for cmd in &commands {
        // apply_command takes &mut log and appends the ActionEntry internally
        let (new_state, _events) = apply_command(state, &mut log, &data, cmd).unwrap();
        state = new_state;
    }
    let final_state_a = state;

    // Replay from the log
    let final_state_b = replay_to_turn(&log, &data, u32::MAX);

    assert_eq!(
        bincode::serialize(&final_state_a).unwrap(),
        bincode::serialize(&final_state_b).unwrap(),
    );
}
```

Several fixtures covering different game paths (naval units, conversion chains, wonder timer, hero respawn) should be maintained.

**Snapshot tests** use `insta` (or a similar golden-file crate) to serialize `BattleResult` and `TurnIncome` outputs for specific scenarios and compare against committed golden files. These catch unintended behavior changes during refactors.

### 26.3 Test Fixtures

Test fixtures live in `aok-engine/tests/fixtures/` as RON files:

- `minimal_state.ron` — bare-minimum `GameState` for unit tests that need a valid state.
- `scenario_*.ron` — a starting `GameState` plus a `Vec<Command>` sequence, used for integration and replay tests.
- Golden output files for snapshot tests (`*.snap`).

`GameData::load_test()` loads from `aok-engine/data/` (the canonical data files), not from a separate test-only data set. Tests run against production data. This ensures the data validation path is exercised in every test run.

### 26.4 Benchmarks

Performance benchmarks live in `aok-engine/benches/`:

- `pathfinding.rs` — `find_path` and `reachable_tiles` on a 200×200 map with various unit positions; must remain under 5 ms.
- `turn_resolution.rs` — a full `EndTurn` apply cycle with a realistic unit count; must remain under 16 ms.
- `vision_recompute.rs` — `recompute_visibility` for all players on a populated 200×200 map.
- `serialize.rs` — round-trip `bincode` encode/decode of a realistic `GameState`.
- `backward_scrub.rs` — measure the time to reconstruct state by re-executing the log for a match of 100 total commands, validating that O(N²) backward scrubbing (§11.2) is acceptable in practice.

Benchmarks are run with `cargo bench` and results are committed to CI artifacts to detect regressions.