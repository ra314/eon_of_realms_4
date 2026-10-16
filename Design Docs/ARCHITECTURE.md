# Age of Empires: The Age of Kings — PC Clone
## Architecture Document
**Version:** 1.4 | **Status:** Draft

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
17. [Out of Scope](#17-out-of-scope)
18. [Remaining Type Definitions](#18-remaining-type-definitions)
19. [Building Construction & Capture](#19-building-construction--capture)
20. [Wonder Victory Condition](#20-wonder-victory-condition)
21. [Scoring & Empire Points](#21-scoring--empire-points)
22. [Campaign System](#22-campaign-system)
23. [Map Loading](#23-map-loading)
24. [Data File Format](#24-data-file-format)
25. [Testing Strategy](#25-testing-strategy)

---

## 1. Guiding Principles

Non-negotiable constraints. They exist because prior implementation attempts broke them.

**No hardcoded game rules.** Terrain costs, unit stats, abilities, tech effects, hero powers, building rosters, civ bonuses — all are data records loaded at startup. Adding a unit, terrain type, tech, civ, or ability means adding a data record, not editing logic.

**Single modifier stack.** All stat and resource mutations share one `ModifierSource` enum and one set of composition functions. Three query surfaces cover the full domain: `effective_atk`/`effective_def` (combat stats), `calculate_turn_income` (income), and `effective_cost` (training/research costs). Each calls `collect_modifiers` over the same `ModifierSource` enum.

**Pure functions over state.** Combat, pathfinding, income, and cost computation are pure functions: take state + data as input, return results, no shared-state mutation. This enables full unit-test coverage without Godot and supports deterministic replay.

**Single mutation path.** All state changes go through `apply_command`. Nothing outside `mutation/` may write to `GameState`.

**Determinism is a hard constraint.** No floating-point arithmetic anywhere in game logic. PRNG is seeded and the seed is part of serialized state. Same initial state + same command sequence = identical result on any machine. All map-based collections use `BTreeMap`/`BTreeSet` for deterministic iteration order.

**Single serialization path.** The same `GameState` struct is used for single-player saves, multiplayer auto-saves, and replay seed states.

**Strict backend/frontend separation.** `aok-engine` has zero knowledge of Godot. `aok-gdext` is the only code that touches Godot APIs. All inter-crate communication crosses a flat, serializable boundary.

---

## 2. Crate Structure

```
workspace/
├── aok-engine/         # Pure Rust game logic library (no Godot deps)
└── aok-gdext/          # GDExtension bridge (depends on aok-engine + godot-rust)
```

`aok-engine` is a library crate. All game tests live here and run without Godot.

`aok-gdext` contains only binding glue: exposes Godot-visible classes, translates Godot input into `Command` values, deserializes backend output, drives the Godot scene tree. No game logic here.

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
│   ├── ruin.rs           # resolve_ruin(), ruin_unit_for_age()
│   ├── building.rs       # placement_valid(), capture_connected_buildings(),
│   │                     # castle_training_offer(), refresh_market_offer()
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
└── bridge.rs             # Godot class registration, input → Command translation,
                          # event → Godot signal dispatch
```

---

## 4. Data Layer

### 4.1 GameData

`GameData` is the single owner of all static game records. Constructed once at startup from RON files (potentially embedded via `include_str!`), fully validated, then passed as `&GameData` into every system function. Never mutated after initialization.

```rust
pub struct GameData {
    pub terrain:      BTreeMap<TerrainType, TerrainRecord>,
    pub units:        BTreeMap<UnitKind, UnitRecord>,
    pub buildings:    BTreeMap<BuildingKind, BuildingRecord>,
    pub techs:        BTreeMap<TechId, TechRecord>,
    pub civs:         BTreeMap<CivId, CivRecord>,
    pub hero_powers:  BTreeMap<CivId, Vec<HeroPowerRecord>>,  // index = power slot (0..3)
    pub age_advance:  [AgeAdvanceRecord; 3],                  // Dark→Feudal, Feudal→Castle, Castle→Imperial
    pub ruin_units:   [UnitKind; 4],                          // indexed by Age (0 = Dark)
    pub events:       Vec<RandomEventRecord>,
    pub market_pools: [Vec<UnitKind>; 4],  // indexed by Age (0 = Dark); precomputed at load time.
                                           // Each pool lists all units eligible for Market offers
                                           // at that age. Static per age; never rebuilt at runtime.
}
```

Validation at load: range bounds on all numeric fields, cross-reference integrity (every `promoted_unit_name` refers to an existing `UnitKind`, every tech in a building's research list exists, every hero power scope refers to valid ability flags).

### 4.2 Key Record Definitions

**TerrainRecord** — terrain data per REQUIREMENTS.md §4.2:

```rust
pub struct TerrainRecord {
    pub speed_cost:        u8,
    pub sight_cost:        u8,
    pub defense_boost:     u8,   // percentage points
    pub range_boost:       i8,   // may be negative
    pub sight_boost:       u8,
    pub terrain_id:        u8,   // rendering hint
    pub buildings_allowed: BuildingCategoryFlags,
    pub special:           TerrainSpecialFlags,
}

bitflags! {
    pub struct TerrainSpecialFlags: u8 {
        const NAVAL_ONLY          = 0b00000001;
        const SIEGE_BLOCKED       = 0b00000010;
        const CAVALRY_BLOCKED     = 0b00000100;
        /// Gate for PLAINS_CHARGE ability.
        const PLAINS_CHARGE_BONUS = 0b00001000;
        /// Gate for DESERT_CHARGE ability.
        const DESERT_CHARGE_BONUS = 0b00010000;
        /// Gate for WOODSMAN ability (+33% ATK and DEF in Forest).
        /// Applied to the tile occupied by the unit for both ATK and DEF.
        const WOODSMAN_BONUS      = 0b00100000;
    }
}
```

**UnitRecord** — unit data per REQUIREMENTS.md §7.3 and §7.5:

```rust
pub struct UnitRecord {
    pub speed:        u8,
    pub attack_range: u8,    // fixed base range; never derived at runtime
    pub attack_stat:  u32,   // 0 for heroes (age-dependent; see CivRecord)
    pub defense_stat: u32,   // 0 for heroes (age-dependent; see CivRecord)
    pub cost_food:    u32,
    pub cost_gold:    u32,
    pub sight:        u8,    // default 7; Scout Cavalry 10; naval: see REQUIREMENTS §17.2
    pub is_horse:     bool,
    pub abilities:    AbilityFlags,
    pub promoted_unit:Option<UnitKind>,
    pub category:     UnitCategory,  // Infantry, Cavalry, Ranged, Siege, Naval, Villager, Monk
    pub is_mercenary: bool,
    pub is_hero:      bool,
    pub civ_exclusive:Option<CivId>,
}
```

All units share a single fixed max HP:

```rust
pub const MAX_HP: u32 = 100;
```

Unit unlocking is **not** stored on the unit. It is expressed solely via the unlocking tech's `TechEffect::UnlockUnit` effect; there is no `required_tech` field.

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
    pub sight:             u8,     // all buildings currently 7
    pub footprint:         u8,     // 1 = 1×1, 2 = 2×2
    pub building_category: BuildingCategory,
    pub unit_roster:       BuildingRoster,
}

/// Units a building can produce, keyed by the age they first become available.
/// Only newly-unlocked units listed per age; they remain available in later ages.
pub struct BuildingRoster {
    pub by_age: HashMap<Age, Vec<UnitKind>>,
}
```

The Castle's `unit_roster` is not read from `BuildingRoster`; it is assembled dynamically by `castle_training_offer` (§8.9). The Market's offer is likewise not a static roster; it is constructed by `refresh_market_offer` (§8.10). All other buildings read directly from `BuildingRecord.unit_roster`.

**TechRecord:**

```rust
pub struct TechRecord {
    pub id:        TechId,
    pub building:  BuildingKind,
    pub cost_food: u32,
    pub cost_gold: u32,
    pub min_age:   Age,
    pub effects:   Vec<TechEffect>,
}

pub enum TechEffect {
    UnitStatPct     { target: UnitTargetPredicate, stat: StatKind, pct: i32 },
    BuildingStatPct { target: BuildingTargetPredicate, stat: StatKind, pct: i32 },
    IncomePct       { target: IncomeTargetPredicate, pct: i32 },
    FlatIncome      { target: IncomeTargetPredicate, amount: i32 },
    CostFlat        { target: CostTargetPredicate, food_delta: i32, gold_delta: i32 },
    BuildCostPct    { pct: i32 },
    TradeRateImprovement,
    SightBonus      { target: SightTargetPredicate, delta: u8 },
    UnlockUnit      { unit: UnitKind },
    SpiesEffect,    // handled by vision system (see §18.3)
}

pub enum CostTargetPredicate {
    Category    (UnitCategory),
    IsMercenary,              // used by MERCHANTS: all mercenaries −25 gold
    SpecificUnit (UnitKind),
}

pub enum BuildingTargetPredicate {
    SpecificKind (BuildingKind),
    All,
}
```

No system code ever matches on `TechId`. The engine reads `TechEffect` variants and routes them to the appropriate subsystem. Techs that modify type-advantage matchups (FLAMING_ARROWS, SAPPERS, BOMBARDMENT) are expressed as `UnitStatPct` entries; see REQUIREMENTS.md §9.5.

**HeroPowerRecord:**

```rust
pub struct HeroPowerRecord {
    pub condition: PowerCondition,
    pub effects:   Vec<PowerEffect>,
    pub scope:     PowerScope,
    pub duration:  PowerDuration,  // CurrentTurnOnly | Persistent
}

pub enum PowerCondition {
    Always,
    HasVisibleEnemies,
    HasAdjOrDiagEnemies,      // enemy in the 8 immediately surrounding tiles
    HasAdjacentFriendlies,    // friendly in the 4 cardinal tiles
    HasAdjDiagFriendlies,     // friendly in the 8 immediately surrounding tiles
    HasVisibleFriendlyRanged,
    IsOnTownCenter,
    HasVisibleFriendlies,
}

pub enum PowerEffect {
    HpDelta                   { amount: i32 },
    AtkPct                    { pct: i32 },
    DefPct                    { pct: i32 },
    MoveDelta                 { delta: i32 },
    RangeDelta                { delta: i32 },
    ResourceDelta             { food: i32, gold: i32 },
    TrainCostDelta            { food: i32, gold: i32 },
    ResearchCostDelta         { food: i32, gold: i32 },
    AtkVsBuildingsPct         { pct: i32 },
    AtkVsResourceBuildingsPct { pct: i32 },  // Minamoto's Pillage: +ATK vs Mills, Mines, Farms
}

pub enum PowerScope {
    SelfOnly,
    SelfAndCardinalAdjFriendly,
    CardinalAdjFriendly,
    AllFriendly,
    VisibleFriendly,
    VisibleFriendlyRanged,
    AdjDiagFriendly,   // 8 immediately surrounding friendlies, hero excluded
    AdjOrDiagEnemy,    // 8 immediately surrounding enemies
    VisibleEnemy,
}
```

### 4.3 Experiment Flags

Features gated by experiment flags (currently only `NAVAL`) are excluded from `GameData` collections when the flag is off. `DataLoader` filters at load time. No runtime flag checks in system code.

---

## 5. State Model

### 5.1 GameState

`GameState` is the single root of all mutable match state. Must be `Serialize + Deserialize` in its entirety. Every field affecting deterministic game resolution lives here. `ActionLog` is explicitly **not** a field of `GameState`; it is held alongside `GameState` by `GameEngine` (§13.1) and `SaveFile` (§10.3).

```rust
pub struct GameState {
    pub config:           MatchConfig,
    pub prng:             PrngState,    // game PRNG (ruin/conversion/random events only); see §15
    pub round_number:     u32,          // starts at 1; incremented in EndTurn when active_player wraps
    pub active_player:    PlayerId,
    pub phase:            TurnPhase,
    pub players:          [PlayerState; 4],
    pub map:              MapState,
    pub units:            BTreeMap<UnitId, UnitInstance>,
    pub buildings:        BTreeMap<BuildingId, BuildingInstance>,
    pub next_unit_id:     u32,          // monotonic; advanced by alloc_unit_id()
    pub next_building_id: u32,          // monotonic; advanced by alloc_building_id()
    pub pending_research: Vec<PendingResearch>,
    pub wonder_timers:    BTreeMap<PlayerId, WonderTimer>,
    pub message_log:      Vec<MessageLogEntry>,
}
```

`config.match_id` is the match identifier; not duplicated here. Transient hero-power effects are stored as TTL'd `StatMod`s on affected `UnitInstance`s (§5.3 and §8.4).

**Deterministic ID allocation.** `next_unit_id` and `next_building_id` are the sole source of fresh IDs. Both start at `1` (0 is reserved as sentinel).

```rust
pub fn alloc_unit_id(state: &mut GameState) -> UnitId {
    let id = UnitId(state.next_unit_id);
    state.next_unit_id += 1;
    id
}
// alloc_building_id is analogous
```

```rust
pub enum TurnPhase {
    Income,      // start-of-turn income applied (resolved immediately; not player-visible)
    Planning,    // player is submitting commands
    Resolution,  // host is resolving (online only; local = instant)
    EndOfTurn,   // cleanup, pending research applied, fog updated
}
```

`MatchConfig` holds immutable setup parameters: player count, starting age, map seed, victory condition, experiment flags, civ assignments, difficulty, and boolean toggles for fog/blackmap/heroes/random events/civ specials.

### 5.2 PlayerState

```rust
pub struct PlayerState {
    pub id:                 PlayerId,
    pub civ:                CivId,
    pub age:                Age,
    pub food:               u32,
    pub gold:               u32,
    pub researched_techs:   BTreeSet<TechId>,
    #[serde(skip, default)]
    pub visibility:         VisibilityMap,  // not serialized; rebuilt by StartOfTurn
    pub unit_cap:           u32,            // cached; recomputed on income events
    pub tc_count:           u8,             // cached; updated on build/destroy
    pub trade_improvements: u8,
    pub is_eliminated:      bool,
    pub is_ai:              bool,
    pub damage_dealt:       u32,  // cumulative; Military score
    pub tiles_revealed:     u32,  // cumulative tiles out of Blackmap; Exploration score
    pub ruins_explored:     u8,   // Exploration score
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
    pub battles_entered:      u8,
    pub has_moved:            bool,
    pub has_acted:            bool,
    pub is_newly_trained:     bool,
    pub carried_relic:        bool,
    pub transport_passengers: Vec<UnitId>,
    pub embarked_in:          Option<UnitId>,
    pub stat_mods:            Vec<StatMod>,
}

/// Temporary stat modifier attached to a unit (e.g. from a transient hero power).
/// Attached at activation; expired by the end-of-turn lifecycle step.
/// `source` is baked in at activation — no re-derivation from GameData at combat time.
pub struct StatMod {
    pub atk_pct:     i32,
    pub def_pct:     i32,
    pub move_delta:  i32,
    pub range_delta: i32,
    pub source:      ModifierSource,  // for BattleBreakdown label
    pub expires:     ModExpiry,
}

pub enum ModExpiry {
    EndOfCurrentTurn,
    AfterTurns(u32),
}
```

Ribbon count is always derived: `ribbons = min(battles_entered / threshold, 3)`. Never stored directly.

### 5.4 MapState

```rust
pub struct MapState {
    pub width:            u16,
    pub height:           u16,
    pub tiles:            Vec<TerrainType>,                   // flat [y * width + x]
    pub units:            BTreeMap<TilePos, UnitId>,           // spatial index
    pub buildings:        BTreeMap<TilePos, BuildingId>,
    pub relics:           BTreeSet<TilePos>,
    pub ruins:            BTreeSet<TilePos>,
    pub pickups:          BTreeMap<TilePos, PickupKind>,       // one-time, consumed on use
    pub resource_tiles:   BTreeMap<TilePos, ResourceTileKind>, // permanent
    pub fish:             BTreeSet<TilePos>,                   // experimental
    pub white_flag_tiles: BTreeMap<TilePos, BuildingId>,       // former TC tile → destroyed TC's BuildingId
}

pub enum PickupKind       { Goat, Coin }
pub enum ResourceTileKind { Wheat, GoldDeposit }
```

`MapState.tiles` is the only terrain representation. All terrain queries go through `data.terrain[&map.tiles[pos]]`. No terrain-specific code paths.

---

## 6. Command Pipeline

### 6.1 The Command Enum

All legal player actions are variants of a single enum. Engine-generated steps use the separate `InternalCommand` type.

```rust
pub enum Command {
    MoveUnit         { unit_id: UnitId, path: Vec<TilePos> },
    Attack           { attacker_id: UnitId, target: AttackTarget },
    UseAbility       { unit_id: UnitId, ability: Ability, target: AbilityTarget },
    ActivateHeroPower{ hero_id: UnitId, power_index: u8 },
    BuildBuilding    { builder_id: UnitId, kind: BuildingKind, pos: TilePos },
    RepairBuilding   { builder_id: UnitId, target_id: BuildingId },
    TrainUnit        { building_id: BuildingId, kind: UnitKind },
    StartResearch    { building_id: BuildingId, tech_id: TechId },
    TradeResources   { player_id: PlayerId, give: ResourceKind, receive: ResourceKind },
    EmbarkUnit       { unit_id: UnitId, transport_id: UnitId },
    DisembarkUnit    { unit_id: UnitId, target_pos: TilePos },
    BeginAgeAdvance  { player_id: PlayerId },
    MergeUnit        { initiator_id: UnitId, target_id: UnitId },
    EndTurn          { player_id: PlayerId },
}

pub enum AttackTarget  { Unit(UnitId), Building(BuildingId) }
pub enum AbilityTarget { Unit(UnitId), Building(BuildingId), Tile(TilePos), None }

pub enum InternalCommand {
    MatchInit,
    StartOfTurn { player_id: PlayerId },
}

pub enum EngineCommand {
    Player(Command),
    Internal(InternalCommand),
}
```

Commands are `Serialize + Deserialize`. They are the unit of the action log and the unit of network transmission.

### 6.2 Validation

`validate_command(state, data, cmd) -> Result<(), CommandError>` is a pure function that checks all preconditions before any mutation. Covers: ownership, action availability, range checks, tech prerequisites, resource sufficiency, placement constraints, and ability eligibility. Never mutates state.

**Double-call contract:** `validate_command` is called twice per player command by design. The first call (frontend UI or network layer) is advisory — gates UI presentation. The second call is inside `apply_command` and is authoritative. The re-validation must never be removed as a performance optimisation; it guards against stale UI state corrupting game state.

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

1. Re-validates the command (for `EngineCommand::Player`). `EngineCommand::Internal` steps are not subject to player-command validation.
2. Applies all state mutations.
3. Produces `Vec<GameEvent>` (audio cues, message log entries, visibility updates).
4. Appends the `EngineCommand` + PRNG snapshot to `log` as an `ActionEntry`.
5. Appends that `ActionEntry` to the save file via a registered I/O callback (append-only; the engine never re-serializes full state per command — see §10.2).
6. Returns `(GameState, Vec<GameEvent>)`.

`apply_command` takes `GameState` by value; the previous state is consumed. No function outside `mutation/apply.rs` may return a modified `GameState`.

### 6.4 Turn Lifecycle

Each player's turn is a sequence of `apply_command` calls:

```
1. apply_command(Internal(StartOfTurn { player_id }))
       ← engine-generated; income, pending research, action-flag reset, fog update
2. [player submits N Player(Command::...) in any order]
3. apply_command(Player(Command::EndTurn { player_id }))
       ← player-submitted; cleanup, expire StatMods, advance active_player
```

**`StartOfTurn`** applies turn-start income, resolves `pending_research` whose delay has expired, applies random events (if enabled), recomputes visibility, emits income message log entries, and resets per-turn unit action state for the active player: `has_moved` and `has_acted` cleared to `false`; `is_newly_trained` cleared.

**`EndTurn`** expires `StatMod`s (`EndOfCurrentTurn` removed; `AfterTurns(n)` decremented; removed at 0), then advances `active_player` (skipping eliminated players). If the next non-eliminated player has a lower index than the current player (turn order wrapped), `round_number` is incremented. This is robust to mid-game eliminations.

---

## 7. Modifier Stack

### 7.1 ModifierSource

```rust
pub enum ModifierSource {
    TerrainDef        { pct: i32 },
    BuildingOccupied  { pct: i32 },  // unit on building tile: uses building.defense_boost
                                      // instead of terrain DEF (mutually exclusive with TerrainDef)
    TerrainRange      { delta: i32 },
    AbilityMatchup    { pct: i32 },  // ANTI_CAVALRY, SCARES_HORSES, CAUSES_FEAR,
                                      // PLAINS_CHARGE, DESERT_CHARGE, WOODSMAN
    TypeAdvantage     { pct: i32 },
    TechBonus         { pct: i32 },
    BuildingTechBonus { pct: i32 },  // BuildingStatPct tech effects
    AdjacentTower     { count: u8 }, // town buildings: +25% DEF per cardinal allied Tower
    HeroPowerBonus    { pct: i32 },  // stored as StatMod.source; see §5.3
    VeteranBonus      { ribbons: u8 },
    FrenzyOverride,                  // FRENZY: substitute hp=100 for effective_atk
    VolleyBonus       { pct: i32 },  // VOLLEY: +33% if own hp > 50
}
```

### 7.2 Effective Stat Calculation

```rust
/// Effective attack stat incorporating all modifier sources.
pub fn effective_atk(
    state:       &GameState,
    data:        &GameData,
    unit_id:     UnitId,
    target:      Option<&AttackTarget>,
    hp_override: Option<u32>,  // for counterattack recalculation post-damage
) -> u32

/// Effective defense stat for a unit or building.
/// `opponent` required for matchup-based DEF modifiers (ANTI_CAVALRY, SCARES_HORSES, CAUSES_FEAR).
///
/// Building DEF: base_def × (1 + Σ pct_modifiers)
///   pct_modifiers = BuildingStatPct tech effects + AdjacentTower bonuses (town buildings only).
///   Buildings are never affected by ability matchup modifiers or terrain DEF.
///
/// Unit DEF on a building tile:
///   Uses building.defense_boost instead of terrain DEF.
///   All other unit DEF modifiers (abilities, tech, StatMods, veterans) apply normally.
pub fn effective_def(
    state:    &GameState,
    data:     &GameData,
    target:   &AttackTarget,
    opponent: Option<&AttackTarget>,
) -> u32
```

Both functions call `collect_modifiers(...)` → `ModifierSource` list, then:

```
effective_stat = base_stat × current_hp / MAX_HP    (HP decay for ATK only; DEF does not decay)
effective_stat = effective_stat × (1 + Σ pct_modifiers / 100)
```

For heroes, `base_stat` is read from `CivRecord.hero_age_stats[current_age]` (§18.2), not from `UnitRecord` (which holds 0). For buildings, `base_stat` is `BuildingRecord.defense_stat`.

All arithmetic is integer. Percentage sums accumulate as `i32`; final multiplication in a determined order. Negative total modifiers clamped so result is never below 1.

`collect_modifiers` is pure. It reads each unit's `stat_mods` (§5.3), so transient hero-power effects are read off the unit rather than re-derived from `GameData` at combat time. `preview_battle` and `resolve_battle` call the same path — preview and resolution are guaranteed to agree.

### 7.3 Type-Advantage Matchup

The matchup table from REQUIREMENTS.md §9.5 is a data record, not hardcoded in `collect_modifiers`. Techs that modify matchup modifiers (FLAMING_ARROWS, SAPPERS, BOMBARDMENT) are expressed as `TechEffect::UnitStatPct` entries with the delta that achieves the target modifier when summed with the base.

### 7.4 Cost Calculation

```
final_cost = max(0, base_cost + civilization_flat_delta − tech_flat_reductions − hero_power_flat_reductions − civ_research_discount)
```

`civilization_flat_delta`: signed flat adjustment from the civ's discount/upcharge table; see REQUIREMENTS.md §2.2 for delta magnitudes.

`civ_research_discount`: applies only to Research costs. If `CivRecord.resource_bonus` is `ResearchCostFlat { delta }` (Mongols), the absolute value of `delta` (15) is subtracted from both food and gold before clamping.

Subtraction is saturating: clamped to 0 per-resource.

All cost modification sources run through a single `effective_cost(state, data, player_id, cost_kind, base: ResourceCost) -> ResourceCost`. No cost computation occurs outside this path.

---

## 8. Systems — Pure Functions

Each system is a module of pure functions taking `&GameState` (and `&GameData`) and returning computed results. None call `apply_command` or mutate state. The caller converts system outputs into commands applied via `apply_command`.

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

**Algorithm:** A* with integer priority queue. Edge weight priority order per tile:

1. If tile contains any building: cost **1**, regardless of terrain.
2. Else if unit has `SCOUT` and terrain is Mountain, Forest, Hills, Swamp, or Ford: cost **2**.
3. Else: `TerrainRecord.speed_cost`.

Tiles occupied by enemy units or buildings are impassable. A unit may pass through friendly-occupied tiles but not stop there.

`TerrainSpecialFlags` category bars applied in the A* neighbor check: `NAVAL_ONLY` bars non-naval units; `SIEGE_BLOCKED` bars Siege; `CAVALRY_BLOCKED` bars Cavalry. Naval units cannot leave a `NAVAL_ONLY` tile to a non-`NAVAL_ONLY` tile (except the Port land-tile spawn/move rule in REQUIREMENTS.md §17.3).

`reachable_tiles` results are memoized within a single turn on `UnitId` (local cache in the caller, not in `GameState`).

**Tile-effect timing:** Ruin, Goat, and Coin tile effects trigger only when a unit **stops** on the tile.

### 8.2 Vision System (`systems/vision.rs`)

```rust
pub fn recompute_visibility(
    state: &GameState, data: &GameData,
    player_id: PlayerId,
) -> VisibilityMap
```

Algorithm:

1. Clone the player's `VisibilityMap`. Downgrade `Visible` → `FogOfWar`. `Blackmap` stays `Blackmap`.
2. Collect all friendly sight sources (units + buildings with vision radius).
3. For each source, run sight-budget BFS: each step consumes `TerrainRecord.sight_cost`. Tiles within budget → `Visible`.
4. Apply SPIES visibility (§18.3): if player has researched SPIES, mark all enemy TC complex tiles (TC + cardinally adjacent town buildings) and all enemy-owned Tower tiles as `Visible`. Derived fresh from current `MapState` every call.

Called by `StartOfTurn`. Result replaces `PlayerState.visibility`.

The replay viewer calls `full_visibility_map(state) -> VisibilityMap` (all tiles `Visible`) for bird's-eye view.

### 8.3 Combat System (`systems/combat.rs`)

```rust
pub struct BattleInput<'a> {
    pub attacker_id: UnitId,
    pub defender_id: UnitId,
    pub state:       &'a GameState,
    pub data:        &'a GameData,
}

pub struct BattleResult {
    pub attacker_hp_delta:  i32,
    pub defender_hp_delta:  i32,
    pub attacker_new_hp:    u32,
    pub defender_new_hp:    u32,
    pub attacker_killed:    bool,
    pub defender_killed:    bool,
    pub ribbon_earned:      Option<UnitId>,
    pub modifier_breakdown: BattleBreakdown,
    pub audio_events:       Vec<AudioEvent>,
}

pub fn resolve_battle(input: &BattleInput) -> BattleResult
pub fn preview_battle(input: &BattleInput) -> BattleResult  // identical logic; no side effects
```

Resolution sequence follows REQUIREMENTS.md §9.4. Damage formula: `(atk × 100) / (2 × def)` (avoids truncation loss from the naive form).

### 8.4 Hero System (`systems/hero.rs`)

```rust
pub struct HeroPrecompute {
    pub vis_en_units:      Vec<UnitId>,  // enemies in sight range
    pub vis_fr_units:      Vec<UnitId>,  // friendlies in sight range
    pub vis_fr_rgd_units:  Vec<UnitId>,  // friendly ranged units in sight
    pub adj_diag_en_units: Vec<UnitId>,  // enemies in 8 immediately surrounding tiles
    pub adj_diag_fr_units: Vec<UnitId>,  // friendlies in 8 immediately surrounding tiles
    pub adj_fr_units:      Vec<UnitId>,  // friendlies in 4 cardinal tiles
    pub is_on_tc:          bool,
}
// "adj_diag" = the 8 orthogonally- and diagonally-adjacent tiles at range 1, NOT an 8-tile radius.

pub fn precompute_hero_context(state: &GameState, hero_id: UnitId) -> HeroPrecompute
pub fn power_condition_met(precompute: &HeroPrecompute, condition: &PowerCondition) -> bool
pub fn power_affected_units(
    state: &GameState, precompute: &HeroPrecompute,
    scope: &PowerScope, hero_id: UnitId,
) -> Vec<UnitId>
```

`precompute_hero_context` runs once per hero per activation turn. All condition checks are then O(1) predicate lookups.

The `ActivateHeroPower` handler in `mutation/apply.rs` calls `precompute_hero_context` → `power_condition_met` → `power_affected_units` to resolve the affected set **once at activation**. Effects applied:

- **Instantaneous effects** (`HpDelta`, `ResourceDelta`, flat cost deltas): applied immediately, nothing stored.
- **Transient stat effects** (`AtkPct`, `DefPct`, `MoveDelta`, `RangeDelta`, etc.): a `StatMod` (§5.3) is pushed onto each affected unit, with `expires` from `PowerDuration`.

The affected set is fixed at activation (snapshot semantics). `collect_modifiers` reads `stat_mods` directly from each unit. StatMods are expired by `EndTurn` (§6.4).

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

Income is the sum of: building `food_income` and `gold_income` (scaled by `current_hp / 100`), relic income from Churches holding relics (base 200g/turn, 300g with ILLUMINATION), `TechEffect::IncomePct` multipliers, and civ resource bonuses from `CivRecord.resource_bonus`.

**Income stacking order (replace-then-multiply):**
1. **Replace:** If a civ flat bonus applies to a building, substitute its flat value for the base income in `BuildingRecord`.
2. **Scale by HP:** Multiply the replaced value by `current_hp / 100`.
3. **Apply percentage techs:** `income_after_pct = hp_scaled × (1 + Σ pct / 100)`.

This order is canonical, implemented once in `calculate_turn_income`, not overridable by data.

When NAVAL is enabled: for each friendly `UnitInstance` with `FISHING_NET` on a `MapState.fish` tile, +150 food is added (scaled by the boat's `current_hp / 100`).

Unit cap recomputed after income: `unit_cap = min(7, total_eod_resources / 100)`.

### 8.6 Research System (`systems/tech.rs`)

```rust
pub fn tech_is_eligible(state: &GameState, data: &GameData, player_id: PlayerId, tech_id: TechId) -> bool
pub fn tech_cost(state: &GameState, data: &GameData, player_id: PlayerId, tech_id: TechId) -> ResourceCost
pub fn apply_pending_research(state: &GameState, data: &GameData, player_id: PlayerId) -> Vec<TechEffect>
```

`StartResearch` deducts cost and adds `PendingResearch` with `ready_after = current round_number`. `apply_pending_research` (called in `StartOfTurn`) resolves entries where `state.round_number > entry.ready_after`. In multiplayer, research completes at the start of the researching player's next turn in the following round.

### 8.7 Age Advance (`systems/age.rs`)

```rust
pub fn age_advance_eligible(state: &GameState, data: &GameData, player_id: PlayerId) -> bool
pub fn auto_upgrade_list(
    state: &GameState, data: &GameData, player_id: PlayerId, new_age: Age,
) -> Vec<(UnitId, UnitKind)>
```

`age_advance_eligible` checks the player has researched at least the required number of techs **from their current age** (not cumulatively). Thresholds: 3 from Dark, 7 from Feudal, 11 from Castle (REQUIREMENTS.md §3.2).

`auto_upgrade_list` replaces each unit's `kind` with its promoted variant, retaining HP, ribbons, and position. Hero stats update from `CivRecord.hero_age_stats`. All Market offers refreshed immediately after age state is updated (§8.10).

### 8.8 Unit Merge System (`systems/merge.rs`)

```rust
pub fn merge_eligible(state: &GameState, initiator_id: UnitId, target_id: UnitId) -> bool

pub fn merge_result(initiator: &UnitInstance, target: &UnitInstance) -> MergeResult

pub struct MergeResult {
    pub surviving_id: UnitId,  // always the target
    pub new_hp:       u32,     // min(initiator.hp + target.hp, 100)
    pub new_battles:  u8,      // health-weighted average; see REQUIREMENTS.md §7.9
}
```

**Eligibility:** Same `UnitKind`, same player (not just same team), both `hp < 100`, initiator `has_acted = false` (may have moved), initiator cardinally adjacent to target.

**Post-merge:** Target's `has_acted = true`. Initiator's `UnitId` removed from game. Ribbons re-derived from `battles_entered` after merge.

### 8.9 Castle Training Offer (`systems/building.rs`)

```rust
pub fn castle_training_offer(
    state: &GameState, data: &GameData, owner: PlayerId,
) -> Vec<UnitKind>
```

Assembled dynamically; always contains exactly:
1. Age-appropriate sword unit (LONGSWORDSMEN at Castle Age, DOUBLE_HANDED_SWORDSMEN at Imperial).
2. TREBUCHET (always included from Castle Age).
3. If `MatchConfig.civ_specials = true`: the civ's special unit for the current age. If `false`: all five civs' special units for the current age.

`civ_specials = false` removes cost discounts/upcharges and special-unit exclusivity only. Heroes, hero stats, and hero powers are **not** affected. `heroes_enabled` is an independent orthogonal flag.

Called by `validate_command` (for `TrainUnit` from a Castle), by `query_train_options`, and by the `TrainUnit` apply path. Pure; no stored state on `BuildingInstance`.

### 8.10 Market Training Offer (`systems/building.rs`)

The Market offer is stateful and stored on `BuildingInstance`:

```rust
pub struct MarketOffer {
    pub units: [UnitKind; 3],
}
```

`MarketOffer` is part of serialized `GameState`.

The candidate pool is **static per age**, precomputed at startup in `GameData.market_pools`. Populated by `GameData::load` for each age: all units any building (excluding TC, Castle, Market, Church, Port) produces at that age, plus mercenary units from the Market's own roster. Deduplicated and sorted for deterministic indexing.

```rust
pub fn refresh_market_offer(
    state: &GameState, data: &GameData, owner: PlayerId, prng: &mut PrngState,
) -> MarketOffer
```

Samples 3 units without replacement from `data.market_pools[player.age]`. Called in `StartOfTurn` for every Market the player owns, and in `BeginAgeAdvance` resolution.

Purchasing a unit does not trigger a refresh. The +50 gold surcharge for non-mercenaries is applied inside `effective_cost` when the cost context indicates a Market building.

### 8.11 Ruin Resolution (`systems/ruin.rs`)

```rust
pub fn resolve_ruin(
    state: &GameState, data: &GameData, unit_id: UnitId, prng: &mut PrngState,
) -> RuinOutcome

pub fn ruin_unit_for_age(age: Age) -> UnitKind
```

One of five equally probable outcomes via the game PRNG. Ruin tile consumed regardless of outcome.

```rust
pub enum RuinOutcome {
    Coins,
    Goat,
    Death,
    Tech  { granted: Option<TechId> },   // None if none available
    Unit  { spawned: Option<UnitKind> },  // None if no valid tile
}
```

See REQUIREMENTS.md §12.2 for tech selection logic, unit-spawning spiral, and logging requirements.

---

## 9. Event System

```rust
pub enum GameEvent {
    Audio(AudioEvent),
    Message(MessageLogEntry),
    VisibilityUpdate     { player_id: PlayerId, map: VisibilityMap },
    UnitDied             { unit_id: UnitId },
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
}

pub struct MessageLogEntry {
    pub turn: u32,
    pub kind: MessageKind,
}

pub enum MessageKind {
    TurnIncome       { food: u32, gold: u32 },
    AttackOnFriendly { attacker_owner: PlayerId, target_id: UnitId, off_screen: bool },
    ResearchDone     { tech_id: TechId },
    RuinExplored     { outcome: RuinOutcome },
    RandomEvent      { event: RandomEventKind },
    BuildingCaptured { building_id: BuildingId, new_owner: Option<PlayerId> },
    UnitCapWarning,
}
```

`apply_command` returns `Vec<GameEvent>`. The `aok-gdext` bridge iterates this list and dispatches to Godot signals. The backend never calls into Godot.

---

## 10. Serialization & Save Model

### 10.1 Formats

`GameState` derives `serde::Serialize + serde::Deserialize`. Two targets:
- **`bincode`** — byte-stable binary; used for saves, network transmission, replay seed storage.
- **`serde_json` or `ron`** — human-readable; debug and development only.

A `format_version: u32` tag is prepended to every saved blob. A migration path is defined before first public release.

### 10.2 Auto-Save Model

Append-only. An I/O callback is registered with the engine at startup (provided by `aok-gdext`). After every `apply_command`, the engine hands the callback **only the single `ActionEntry` just produced** (the `EngineCommand` + PRNG snapshot), which is appended to the save file. The engine never re-serializes the full `GameState` per command and performs no I/O itself.

The full state is reconstructed by replaying the `ActionLog` from its seed state on load (§11.2). The host in a multiplayer session owns the authoritative save.

### 10.3 What Is Saved

```rust
pub struct SaveFile {
    pub format_version: u32,
    pub match_config:   MatchConfig,
    pub action_log:     ActionLog,  // seed state + appended commands with PRNG snapshots
}
```

Single-player slots additionally bundle:

```rust
pub struct PlayerProfile {
    pub current_ep:        u32,
    pub lifetime_ep:       u32,
    pub campaign_progress: HashMap<CivId, u8>,  // mission index reached per campaign
    pub unlocked_maps:     HashSet<MapId>,
}
```

`PlayerProfile` is stored in a separate save slot from `SaveFile`, serialized independently via `bincode`.

---

## 11. Replay System

### 11.1 ActionLog Structure

```rust
pub struct ActionEntry {
    pub sequence:      u32,        // monotonically increasing across the match
    pub turn:          u32,
    pub player:        PlayerId,
    pub command:       EngineCommand,
    pub prng_snapshot: PrngState,  // game-PRNG state before any random resolution
}

pub struct ActionLog {
    pub seed_state: GameState,     // state at match start (turn 0)
    pub entries:    Vec<ActionEntry>,
}
```

### 11.2 Forward and Backward Scrubbing

Both directions reconstruct state by re-executing `apply_command` from the seed state. Backward scrubbing re-executes from the seed to the earlier target rather than inverting individual mutations.

```rust
pub fn replay_to_turn(
    log: &ActionLog, data: &GameData, target_turn: u32,
) -> GameState
```

This is O(N²) over command count in the worst case. Caching `GameState` snapshots at regular intervals to speed up backward scrubbing is **explicitly out of scope**: it requires a second serialization path, complicates the save model, and increases memory pressure. The benchmark in §25.4 validates that O(N²) re-execution is acceptable in practice. If the benchmark is ever violated, the fix is to reduce command count or optimize `apply_command`, not to introduce snapshot caching.

### 11.3 Branching Replay

At any scrub point, the player may branch into a live "what-if" session:

1. Scrub to the branch point (entry index N, state S).
2. Truncate `ActionLog.entries` to the first N entries.
3. Current `GameState` = S. Player takes control; new entries appended from N onward.

A branch has the same structure as a normal match log: `(seed_state, Vec<ActionEntry>)`. No additional format needed. Branches can be saved, resumed, and themselves branched from.

### 11.4 Replay Viewer Fog Bypass

The replay viewer calls `full_visibility_map()` instead of reading `PlayerState.visibility`. The underlying `GameState` is unmodified.

---

## 12. Networking

### 12.1 Model

One player acts as host. The host runs a `MatchServer` alongside `aok-engine`. All players maintain a full authoritative `GameState`. The host validates and applies each client command, then broadcasts it. Clients apply it independently. All machines converge to identical state via determinism; the state itself is not transmitted per command.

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
    SubmitCommand { turn: u32, command: Command },
    RequestResync,
}

pub enum ServerMessage {
    LobbyJoined      { player_id: PlayerId, state: Vec<u8> },  // full state on join only
    CommandBroadcast { sequence: u32, command: Command },
    StateHash        { turn: u32, hash: u64 },
    StateSnapshot    { state: Vec<u8> },                        // response to RequestResync
    PlayerEliminated { player_id: PlayerId },
    MatchOver        { winner: Option<PlayerId> },
}
```

Full `GameState` is only transmitted on initial join and on resync.

### 12.3 Determinism & Desync Detection

The host broadcasts a `StateHash` at the end of every turn (xxHash of bincode-serialized `GameState`). Clients hash their local state and compare. On mismatch, the client sends `RequestResync`. Each player's `VisibilityMap` is excluded from the hash (derived state; see §18.3).

---

## 13. GDExtension Boundary

### 13.1 Design

`aok-gdext` exposes a single Godot class, `GameEngine`, holding `Box<GameState>`, `ActionLog`, and `Arc<GameData>`. `ActionLog` is owned here — separate from `GameState` — so that `GameState` serialization never re-serializes match history (§10.2).

**Boundary contract:** No Godot type crosses into `aok-engine`; no `aok-engine` type with Godot dependencies crosses out. Communication uses `PackedByteArray` (bincode) for complex structs and primitives for simple values.

### 13.2 Exposed API

```gdscript
# Initialization
func new_match(config_bytes: PackedByteArray) -> void
func load_match(save_bytes: PackedByteArray) -> void

# Command submission
func submit_command(command_bytes: PackedByteArray) -> Dictionary  # {ok: bool, error: String}

# Queries (read-only; return serialized structs)
func query_reachable_tiles(unit_id: int) -> PackedByteArray
func query_attack_targets(unit_id: int) -> PackedByteArray
func query_battle_preview(attacker: int, target_bytes: PackedByteArray) -> PackedByteArray
func query_build_positions(builder_id: int, kind_id: int) -> PackedByteArray
func query_hero_powers(hero_id: int) -> PackedByteArray

# State access
func get_state_snapshot() -> PackedByteArray
func get_visibility_map(player_id: int) -> PackedByteArray

# Event polling
func poll_events() -> Array[Dictionary]
```

**Godot signals emitted by `GameEngine`:**
`unit_died(unit_id)`, `building_destroyed(building_id)`, `audio_event(event)`, `message_log_entry(entry)`, `visibility_updated(player_id)`, `turn_started(player_id)`, `match_over(winner_player_id)`

### 13.3 Rendering Responsibility

The Godot frontend is solely responsible for: rendering tiles/units/buildings from state snapshots, playing audio on `audio_event`, displaying the message log, animating movement and combat, and translating input into `Command` structs passed to `submit_command`. The frontend computes no game logic.

---

## 14. AI Module

### 14.1 Structure

The AI lives in `systems/ai/` and operates like a human player: one command at a time, observing state after each.

```rust
/// Returns the next command the AI wants to submit, or None (equivalent to EndTurn).
pub fn next_ai_command(
    state:       &GameState,
    data:        &GameData,
    player_id:   PlayerId,
    personality: AiPersonality,
    difficulty:  Difficulty,
) -> Option<Command>
```

Each call is a pure function over `GameState`. The caller submits via `apply_command`, receives new `GameState`, calls again until `None`.

The AI uses its **own PRNG**, separate from the game PRNG. Seeded deterministically at the start of the AI's turn from `match_id`, `round_number`, and `player_id`. Ephemeral: not stored in `GameState`, not recorded in `ActionLog`. Replay re-applies the AI's resulting `Command`s from the log without re-running AI logic.

### 14.2 Personalities

Three profiles per REQUIREMENTS.md §13.3: `Attila` (aggressive), `Turtle` (defensive), `Ave` (balanced). Difficulty scales evaluation quality (search depth and heuristic accuracy), not the rules. Each `next_ai_command` call must complete within the 16ms full-turn resolution budget.

---

## 15. PRNG

```rust
pub struct PrngState {
    seed: u64,
}

impl PrngState {
    pub fn from_seed(seed: u64) -> Self
    pub fn next_u64(&mut self) -> u64            // xorshift64
    pub fn roll_chance(&mut self, pct_x100: u32) -> bool
    pub fn pick_one(&mut self, n: u32) -> u32    // uniform in [0, n)
}
```

Algorithm: xorshift64 — period 2^64−1, no floating point, trivially serializable.

The PRNG state is part of `GameState` and serialized with it. Every command that consumes randomness records a `PrngState` snapshot in `ActionEntry.prng_snapshot`. Replay uses these snapshots to restore the PRNG state before re-executing random-resolution commands.

PRNG is used **only** for: ruin outcome selection, conversion success rolls, and random event selection. The AI's tie-breaking PRNG is a separate ephemeral generator (§14.1).

---

## 16. Performance Contracts

Hard requirements from REQUIREMENTS.md §16.2:

| Requirement                | Target            | Approach                                                                              |
|----------------------------|-------------------|---------------------------------------------------------------------------------------|
| Full turn resolution       | < 16 ms           | Batch all `apply_command` calls for a turn; no per-command I/O                        |
| Pathfinding on 200×200 map | < 5 ms            | A* with integer priority queue; `reachable_tiles` uses Dijkstra BFS with early exit  |
| Vision recompute           | < 5 ms per player | Sight BFS with flat bitset visibility accumulator; early exit at budget exhaustion    |
| State serialization (full) | < 5 ms            | `bincode` on `GameState`; pre-allocated buffer                                        |
| AI turn generation         | < 16 ms (shared)  | Depth-limited search; configurable by difficulty                                      |

Single-threaded. No async I/O or threading in engine core.

---

## 17. Out of Scope

- **Audio assets.** `AudioEvent` values are emitted; `aok-gdext` maps them to asset playback. No audio loading or mixing in either crate.
- **Modding tooling.** Data-driven architecture supports modding via data file edits. No in-engine modding UI, schema editor, or mod packaging.
- **In-engine campaign editor.** Campaigns are loaded from data files; the editor is out of scope.
- **Player authentication.** Players join via lobby ID. No account system or matchmaking service.
- **UI/UX design.** Scene layout, animation curves, art assets, and HUD design are frontend concerns.

---

## 18. Remaining Type Definitions

### 18.1 MatchConfig

```rust
pub struct MatchConfig {
    pub match_id:          u64,
    pub mode:              MatchMode,
    pub map_id:            Option<MapId>,
    pub map_seed:          u64,
    pub player_configs:    Vec<PlayerConfig>,  // length 1–4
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
    pub player_id:   PlayerId,
    pub civ:         CivId,
    pub is_ai:       bool,
    pub personality: Option<AiPersonality>,
    pub difficulty:  Option<Difficulty>,
    pub team:        u8,   // 0 = FFA; shared value = allied
}

pub enum VictoryCondition {
    Conquest,
    Wonder    { turns_required: u32 },
    TimeLimit { days: u32 },
}

bitflags! {
    pub struct ExperimentFlags: u8 {
        const NAVAL = 0b00000001;
    }
}
```

Under `Conquest`, a player is eliminated when they have **no remaining units and no remaining buildings**. Zero Town Centers alone does not eliminate a player. `EndTurn` skips eliminated players when advancing `active_player`.

### 18.2 CivRecord

Adding a new civilization requires only a new `CivRecord` data file; no engine changes.

```rust
pub struct CivRecord {
    pub id:                 CivId,
    pub hero_unit:          UnitKind,
    pub special_unit:       UnitKind,
    pub special_unit_elite: UnitKind,
    pub hero_age_stats:     [HeroAgeStat; 4],       // indexed by Age (0 = Dark)
    pub cost_modifiers:     Vec<CostModifierEntry>,
    pub resource_bonus:     ResourceBonus,
}

pub struct HeroAgeStat {
    pub atk: u32,
    pub def: u32,
}

/// Flat cost delta for a specific training or construction target.
/// delta < 0 = discount; delta > 0 = upcharge.
/// Delta magnitudes per category: see REQUIREMENTS.md §2.2.
pub struct CostModifierEntry {
    pub target:     CostModifierTarget,
    pub food_delta: i32,
    pub gold_delta: i32,
}

pub enum CostModifierTarget {
    Unit     (UnitKind),
    Building (BuildingKind),
    Tech     (TechId),
    Category (UnitCategory),
}

pub enum ResourceBonus {
    MineIncomeFlat   { amount: u32 },  // Britons, Saracens: 150 → 160
    FarmIncomeFlat   { amount: u32 },  // Franks, Japanese:   50 →  55
    ResearchCostFlat { delta: i32 },   // Mongols: −15 food / −15 gold per research
}
```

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

`VisibilityMap` is a field of `PlayerState` but is **not serialized** (`#[serde(skip, default)]`). Always initialized as all-Blackmap at `MatchInit`; fully reconstructed by `StartOfTurn` calls during replay. Excluded from `StateHash` (§12.3).

SPIES (once researched) causes `recompute_visibility` to dynamically include all enemy TC complex tiles (TC tile + cardinally adjacent town buildings) and all enemy-owned Tower tiles as `Visible`. Derived fresh each call; no static `HashSet<TilePos>` stored. Buildings constructed after SPIES was researched are included automatically. Divergence from original; see REQUIREMENTS.md §18.

### 18.4 BattleBreakdown

Powers the pre-battle preview UI (REQUIREMENTS.md §9.2). Because `preview_battle` and `resolve_battle` share the same code path, the preview and resolution are guaranteed to agree.

```rust
pub struct BattleBreakdown {
    pub attacker:     SideBreakdown,
    pub defender:     SideBreakdown,
    pub is_favorable: Favorability,
}

pub struct SideBreakdown {
    pub current_hp:    u32,
    pub predicted_hp:  u32,
    pub effective_atk: u32,
    pub effective_def: u32,
    pub modifiers:     Vec<ModifierLine>,
    pub strikes_first: bool,
}

pub struct ModifierLine {
    pub label:   ModifierLabel,
    pub atk_pct: i32,
    pub def_pct: i32,
}

pub enum Favorability { Favorable, Unfavorable, Even }

pub enum ModifierLabel {
    Terrain,
    Ability    (Ability),
    TypeAdvantage,
    Technology (TechId),
    HeroPower,
    Veteran    { ribbons: u8 },
}
```

### 18.5 PendingResearch

```rust
pub struct PendingResearch {
    pub player_id:   PlayerId,
    pub tech_id:     TechId,
    pub ready_after: u32,  // round_number at submission; effect active when state.round_number > ready_after
}
```

Hero respawn uses a standard `TrainUnit { building_id: church_id, kind: hero_kind }` command (REQUIREMENTS.md §8.4). No separate pending structure.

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
    pub held_relics:     u8,                   // Church only
    pub market_offer:    Option<MarketOffer>,  // Some only for MARKET buildings
    pub connected_tc_id: Option<BuildingId>,   // for is_town_building = true buildings:
                                               // the TC this building was placed adjacent to.
                                               // Set at construction; cleared when the TC is
                                               // destroyed. Used by capture_connected_buildings.
}

pub struct MarketOffer {
    pub units: [UnitKind; 3],
}
```

For 2×2 buildings (Castle, Wonder), `pos` is the top-left corner. All four tiles are registered in `MapState.buildings` pointing to the same `BuildingId`. `placement_valid` must test all four footprint tiles.

### 18.8 WonderTimer

```rust
pub struct WonderTimer {
    pub owner:          PlayerId,
    pub building_id:    BuildingId,
    pub turns_required: u32,
    pub turns_elapsed:  u32,  // incremented at start of owner's turn when Wonder is intact
}
```

At most one `WonderTimer` per player in `GameState.wonder_timers`. See §20 for full resolution logic.

---

## 19. Building Construction & Capture

### 19.1 Placement Validation

`placement_valid(state, data, player_id, kind, pos) -> Result<(), PlacementError>` enforces the constraint set from REQUIREMENTS.md §5.4, §5.4a, §5.4b, and §5.5:

1. No TC → may only place a TC.
2. Each footprint tile must have `buildings_allowed` matching the building category.
3. `min_age` must be ≤ player's current age.
4. `is_town_building = true` buildings: at least one footprint tile must be cardinally adjacent to an existing friendly TC tile.
5. Towers: only on the four diagonal tiles of the player's TC.
6. Mills on Wheat resource tiles; Mines on GoldDeposit tiles; Farms cardinally adjacent to a friendly Mill.
7. Ports on a land tile cardinally adjacent to at least one `NAVAL_ONLY` tile (requires `NAVAL` flag).
8. All footprint tiles free of existing units and buildings.
9. Player has sufficient resources (via `effective_cost`).
10. Building caps (TC = 4; Castle = TC count; Port = TC count) not exceeded.

**Additional TC constraints (per REQUIREMENTS.md §5.4a):** minimum 7 tiles from any existing TC or white-flag tile (Manhattan distance, inclusive); may not be placed on Wheat, GoldDeposit, or Relic tiles; may be placed on Ruin/Coin/Goat tiles (consumable effect resolves first).

`placement_valid` is pure. Called by both `validate_command` and `query_build_positions`.

### 19.2 Town Capture

When a TC is destroyed, `capture_connected_buildings` runs:

```rust
fn capture_connected_buildings(
    state:           &mut GameState,
    data:            &GameData,
    destroyed_tc_id: BuildingId,
    new_owner:       Option<PlayerId>,
)
```

1. Find all `BuildingInstance`s with `connected_tc_id == Some(destroyed_tc_id)`.
2. Set their owner to `None` (neutral) and `connected_tc_id` to `None`.
3. When a new TC is built adjacent to any tile in that neutral complex, ownership of still-neutral buildings transfers; their `connected_tc_id` is set to the new TC's `BuildingId`.

**White flag:** The former TC tile is added to `MapState.white_flag_tiles` (maps tile → destroyed TC's `BuildingId`). Disappears when all buildings with the matching `connected_tc_id` are destroyed, or immediately if the TC had no connected town buildings. The stored `BuildingId` is used to check this condition without rescanning adjacency.

**Neutral buildings:** Produce no income; cannot be repaired; can be attacked/destroyed by any player; cannot be built on.

**Relic in neutral Church:** Relic remains; recoverable by any Monk.

Mill-Farm capture follows the same logic: when a Mill is destroyed, surrounding Farms go neutral; building a new Mill on the same wheat tile transfers adjacent Farms.

### 19.3 Villager Repair

`RepairBuilding` is only valid for units with the `BUILD` ability. Each use restores a fixed amount of HP (global constant, initially 20 HP per action). Repair consumes the unit's action. A building cannot be repaired above 100 HP.

---

## 20. Wonder Victory Condition

Active when `MatchConfig.victory_condition == VictoryCondition::Wonder { turns_required }`.

**Timer creation:** When `BuildBuilding` is processed for a Wonder and the Wonder victory condition is active, a `WonderTimer` entry is created in `GameState.wonder_timers`.

**Timer advance:** At `StartOfTurn` for the Wonder owner, if the Wonder is intact (hp > 0), `turns_elapsed` is incremented. If `turns_elapsed == turns_required`, `MatchOver` is emitted.

**Timer reset:** Damage without destruction does not reset the timer (REQUIREMENTS.md §13.5). When a Wonder is destroyed (HP = 0), the `WonderTimer` is removed. Building a new Wonder creates a fresh timer.

**Multiple players:** First player to reach `turns_required` wins. Simultaneous completion: lower `PlayerId` wins (deterministic, no PRNG).

---

## 21. Scoring & Empire Points

`calculate_empire_points(state, data, player_id) -> EmpirePoints` is a pure function. See REQUIREMENTS.md §13.4 for the four score categories and their composition.

```rust
pub struct EmpirePoints {
    pub military:    u32,
    pub economy:     u32,
    pub research:    u32,
    pub exploration: u32,
    pub total:       u32,
    pub breakdown:   ScoreBreakdown,
}
```

Weights and multipliers are constants in `systems/scoring.rs`. `damage_dealt` on `PlayerState` feeds Military score (incremented after each combat). `tiles_revealed` and `ruins_explored` feed Exploration score.

At match end, `EmpirePoints.total` is added to `PlayerProfile.current_ep` and `PlayerProfile.lifetime_ep`.

---

## 22. Campaign System

### 22.1 MissionConfig

Campaign missions are loaded from RON files at startup. Each file is a `MissionConfig`:

```rust
pub struct MissionConfig {
    pub id:               MissionId,
    pub campaign_civ:     CivId,
    pub mission_index:    u8,
    pub title:            String,
    pub map_id:           MapId,
    pub starting_age:     Age,
    pub initial_resources:ResourceCost,
    pub starting_units:   Vec<StartingUnit>,
    pub blackmap:         bool,
    pub fog_of_war:       bool,
    pub hero_respawn:     bool,
    pub player_civ:       CivId,
    pub ai_configs:       Vec<AiConfig>,
    pub objectives:       Vec<Objective>,
    pub bonus_objectives: Vec<Objective>,
    pub dialog:           Vec<DialogEntry>,
}

pub struct StartingUnit {
    pub player_id: PlayerId,
    pub kind:      UnitKind,
    pub pos:       TilePos,
    pub hp:        u32,  // scenario author sets this; default is 50 (REQUIREMENTS.md §7.6)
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
    SurviveNTurns     { turns: u32 },
    ControlTownCenter { target_owner: PlayerRole },
    ReachAge          { age: Age },
    TrainUnit         { kind: UnitKind, count: u32 },
    DeliverRelic      { relic_tile: TilePos },
    Custom            { condition_id: String },
}

pub enum PlayerRole { Self_, AllEnemies, SpecificPlayer(PlayerId) }
```

Objective condition logic is bespoke per-mission code in `aok-engine`, dispatched by mission identifier. `ObjectiveKind` variants are reusable predicates over `&GameState`; `Custom` dispatches to a mission-specific hook. `SurviveNTurns` compares `state.round_number` against its threshold — no internal progress counter stored.

After relevant state mutations, the engine re-evaluates active objectives, emits `ObjectiveStateChanged` when a status flips, and emits `MatchOver` when all primary objectives are satisfied. Bonus objectives contribute to `EmpirePoints` but do not end the match.

### 22.3 Dialog

```rust
pub struct DialogEntry {
    pub trigger:  DialogTrigger,
    pub speaker:  String,
    pub text:     String,
    pub portrait: String,  // asset key; loaded by Godot
}

pub enum DialogTrigger {
    MatchStart,
    TurnStart          { turn: u32 },
    ObjectiveCompleted { objective_id: ObjectiveId },
    UnitKilled         { unit_kind: UnitKind, owner: PlayerRole },
    AgeReached         { age: Age },
    Custom             { condition_id: String },
}
```

Dialog presentation is frontend-only. The dialog table lives in `aok-gdext` and is never passed into `aok-engine`. The engine handles objective evaluation and emits events; dialog is a UI concern.

### 22.4 Campaign Progression

`PlayerProfile.campaign_progress: HashMap<CivId, u8>` stores the highest unlocked mission index per campaign. On completion, `aok-gdext` increments the entry and persists the profile. The engine has no awareness of campaign progression across missions.

---

## 23. Map Loading

### 23.1 MapFile Format

```rust
pub struct MapFile {
    pub id:                 MapId,
    pub width:              u16,
    pub height:             u16,
    pub tiles:              Vec<TerrainType>,
    pub starting_positions: Vec<(PlayerId, TilePos)>,
    pub relics:             Vec<TilePos>,
    pub ruins:              Vec<TilePos>,
    pub pickups:            Vec<(TilePos, PickupKind)>,
    pub resource_tiles:     Vec<(TilePos, ResourceTileKind)>,
    pub fish:               Vec<TilePos>,  // NAVAL only; must be on NAVAL_ONLY terrain
}
```

Validated at load: positions in bounds, no overlapping special tiles, starting positions on `buildings_allowed` terrain, `fish` tiles on `NAVAL_ONLY` terrain.

### 23.2 MapState Initialization

`MapState::from_file(file: &MapFile) -> MapState`: copies `tiles`; initializes `units` and `buildings` as empty; populates `relics`, `ruins`, `pickups`, `resource_tiles`, `fish`. `starting_positions` is consumed by `MatchInit` to place each player's initial TC and starting units; not stored in `MapState`.

### 23.3 Procedural Maps

When `MatchConfig.map_id` is `None`, a map is generated from `map_seed` by a deterministic procedural algorithm (seeded separately from the game PRNG) in `data/map_gen.rs`. Produces a `MapFile`-equivalent struct in memory and follows the same validation path.

---

## 24. Data File Format

All static game data is stored as RON files in `aok-engine/data/`. Loaded by `GameData::load(path: &Path)`. Development builds can reload data at runtime; production builds embed via `include_str!`.

### 24.1 Terrain Record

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

### 24.2 Unit Record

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

### 24.3 Technology Record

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

### 24.4 Hero Power Record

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

### 24.5 Civilization Record

```ron
// data/civs/franks.ron
(
    id: FRANKS,
    hero_unit: JOAN_OF_ARC,
    special_unit: THROWING_AXEMEN,
    special_unit_elite: ELITE_THROWING_AXEMEN,
    hero_age_stats: [
        (atk: 200, def: 350),
        (atk: 250, def: 400),
        (atk: 300, def: 450),
        (atk: 350, def: 500),
    ],
    cost_modifiers: [
        (target: Unit(THROWING_AXEMEN),       food_delta: -10, gold_delta: -10),
        (target: Unit(ELITE_THROWING_AXEMEN), food_delta: -10, gold_delta: -10),
    ],
    resource_bonus: FarmIncomeFlat(amount: 55),
)
```

---

## 25. Testing Strategy

### 25.1 Philosophy

All game logic lives in pure functions in `aok-engine`. All tests run with `cargo test` — no Godot, no graphics, no network. First-class requirement, not an afterthought.

### 25.2 Test Categories

**Unit tests** (`#[test]` in each module):
- `modifier::stack`: given known `ModifierSource` values, assert correct `effective_stat`.
- `systems::combat`: `resolve_battle` output for specific stat combos; edge cases (FIRST_STRIKE, RAPID_FIRE, FRENZY, ZEAL, NO_COUNTERATTACK, BUILDINGS_ONLY).
- `systems::movement`: pathfinding respects terrain costs, building-tile cost override, impassable tiles, enemy blocking, SCOUT ability.
- `systems::vision`: sight BFS accounts for `sight_cost`, `sight_boost`; SPIES reveals newly built enemy TC complexes.
- `systems::income`: income at various HP percentages, relic income ±ILLUMINATION, trade rate per improvement level.
- `systems::merge`: `merge_eligible` rejects mismatched kinds, full-HP units, non-owned units; `merge_result` HP cap; weighted `battles_entered` formula.
- `data::registry`: `GameData::load` validates cross-references and rejects invalid records.

**Command integration tests** — construct minimal `GameState`, submit commands via `validate_command` + `apply_command`, assert resulting state. Covers: full combat round with ribbon accumulation; age advance (prerequisites, auto-upgrade, hero stats, tech grant); research (cost deduction, pending queue, effect application next turn); building capture (TC destruction + new TC transfers connected buildings); transport embark/disembark (including destruction with passengers); hero power activation (context precompute, condition, effect, StatMod attach, expiry); turn income with HP-scaled buildings; unit merge (initiator removed, HP capped, weighted `battles_entered`, `has_acted = true`).

**Replay determinism tests:**

```rust
#[test]
fn replay_is_deterministic() {
    let (initial_state, commands) = load_test_fixture("fixtures/scenario_a.ron");
    let data = GameData::load_test();

    let mut state = initial_state.clone();
    let mut log = ActionLog::new(initial_state.clone());
    for cmd in &commands {
        let (new_state, _events) = apply_command(state, &mut log, &data, cmd).unwrap();
        state = new_state;
    }
    let final_state_a = state;

    let final_state_b = replay_to_turn(&log, &data, u32::MAX);

    assert_eq!(
        bincode::serialize(&final_state_a).unwrap(),
        bincode::serialize(&final_state_b).unwrap(),
    );
}
```

Several fixtures covering different paths (naval, conversion chains, wonder timer, hero respawn) should be maintained.

**Snapshot tests** use `insta` (or equivalent) to serialize `BattleResult` and `TurnIncome` outputs and compare against committed golden files.

### 25.3 Test Fixtures

In `aok-engine/tests/fixtures/`:
- `minimal_state.ron` — bare-minimum `GameState` for unit tests.
- `scenario_*.ron` — starting `GameState` + `Vec<Command>` sequence for integration and replay tests.
- `*.snap` — golden output files for snapshot tests.

`GameData::load_test()` loads from `aok-engine/data/` (canonical data files), not a separate test dataset. Tests run against production data.

### 25.4 Benchmarks

In `aok-engine/benches/`:
- `pathfinding.rs` — `find_path` and `reachable_tiles` on 200×200; must remain < 5 ms.
- `turn_resolution.rs` — full `EndTurn` cycle with realistic unit count; must remain < 16 ms.
- `vision_recompute.rs` — `recompute_visibility` for all players on 200×200.
- `serialize.rs` — round-trip `bincode` encode/decode of a realistic `GameState`.
- `backward_scrub.rs` — reconstruct state by re-executing the log for a match of 100 total commands, validating that O(N²) backward scrubbing (§11.2) is acceptable in practice.

Benchmarks run with `cargo bench`; results committed to CI artifacts to detect regressions.
