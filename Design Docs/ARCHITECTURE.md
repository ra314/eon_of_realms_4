# Age of Empires: The Age of Kings — PC Clone
## Architecture Document
**Version:** 1.0  
**Status:** Draft  
**Companion documents:** `REQUIREMENTS.md` v0.61, `BACKGROUND.md`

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
17. [Open Questions](#17-open-questions)
18. [Out of Scope](#18-out-of-scope)

---

## 1. Guiding Principles

These constraints govern every design decision and are non-negotiable. They arise directly from the failure modes of previous implementation attempts and from the requirements in §16.

**No hardcoded game rules.** Terrain movement costs, unit stats, ability sets, tech effects, hero power conditions and effects, building production rosters, civilization bonuses — all are declared as data records loaded at startup. Adding a new unit, terrain type, technology, civilization, or ability means adding a data record, not editing logic. No `match unit_kind { ... }` branches in combat, movement, or income code.

**Single modifier stack.** Every stat mutation (terrain bonuses, ability matchups, tech bonuses, hero power effects, veteran ribbons, type-advantage modifiers) routes through one composable system. The effective stat at any moment is `base × (1 + Σ additive_pct_bonuses)`. There are no parallel mutation paths.

**Pure functions over state.** Combat resolution, HP decay, pathfinding, income calculation, and cost computation are pure functions. They take state and data as input and return results; they do not mutate shared state. This enables full unit-test coverage with no Godot context and supports deterministic replay.

**Single mutation path.** All state changes go through one entry point: `apply_command`. No function outside `mutation/` may write to `GameState`.

**Determinism is a hard constraint.** No floating-point arithmetic anywhere in game logic. The PRNG is seeded and the seed is part of serialized state. Same initial state + same command sequence = identical result on any machine, required for online sync and replay validity.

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
│   ├── movement.rs       # find_path(), reachable_tiles(), zone_of_control()
│   ├── vision.rs         # recompute_visibility(), sight_budget_bfs()
│   ├── combat.rs         # resolve_battle(), preview_battle(), build_battle_breakdown()
│   ├── income.rs         # calculate_turn_income()
│   ├── tech.rs           # tech_cost(), tech_eligible(), apply_pending_research()
│   ├── age.rs            # age_advance_eligible(), auto_upgrade_units()
│   ├── hero.rs           # precompute_hero_context(), evaluate_power_condition()
│   ├── conversion.rs     # resolve_conversion(), conversion_chance()
│   ├── ruin.rs           # resolve_ruin(), ruin_unit_for_age()
│   ├── building.rs       # placement_valid(), capture_connected_buildings()
│   ├── scoring.rs        # calculate_empire_points()
│   └── ai/
│       ├── mod.rs
│       ├── eval.rs       # static position evaluation
│       └── personality.rs # Attila, Turtle, Balanced decision trees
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
│   ├── log.rs            # ActionLogEntry, ActionLog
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
    pub terrain:     HashMap<TerrainType, TerrainRecord>,
    pub units:       HashMap<UnitKind, UnitRecord>,
    pub buildings:   HashMap<BuildingKind, BuildingRecord>,
    pub techs:       HashMap<TechId, TechRecord>,
    pub civs:        HashMap<CivId, CivRecord>,
    pub hero_powers: HashMap<CivId, Vec<HeroPowerRecord>>,  // index = power slot (0..3)
    pub age_advance: [AgeAdvanceRecord; 3],                 // Dark→Feudal, Feudal→Castle, Castle→Imperial
    pub ruin_units:  [UnitKind; 4],                         // indexed by Age (0 = Dark)
    pub events:      Vec<RandomEventRecord>,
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
        const PLAINS_CHARGE_BONUS = 0b00001000;
        const DESERT_CHARGE_BONUS = 0b00010000;
    }
}
```

**UnitRecord** captures the per-unit data from the proto source (§7.3, §7.5):

```rust
pub struct UnitRecord {
    pub speed:              u8,
    pub attack_range:       u8,
    pub attack_stat:        u32,   // 0 for heroes (stat is age-dependent; see CivRecord)
    pub defense_stat:       u32,   // TBD: see §17 open questions
    pub hp_max:             u32,   // TBD: see §17 open questions
    pub sight:              u8,    // TBD: see §17 open questions
    pub is_horse:           bool,
    pub abilities:          AbilityFlags,
    pub promoted_unit:      Option<UnitKind>,
    pub required_tech:      Option<TechId>,
    pub category:           UnitCategory,   // Infantry, Cavalry, Ranged, Siege, Naval, Villager, Monk
    pub is_mercenary:       bool,
    pub is_hero:            bool,
    pub civ_exclusive:      Option<CivId>,  // Some(civ) for special units and heroes
}
```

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
    UnitStatPct  { target: UnitTargetPredicate, stat: StatKind, pct: i32 },
    IncomePct    { target: IncomeTargetPredicate, pct: i32 },
    FlatIncome   { target: IncomeTargetPredicate, amount: i32 },
    CostFlat     { target: CostTargetPredicate, food_delta: i32, gold_delta: i32 },
    BuildCostPct { pct: i32 },
    TradeRateImprovement,
    SightBonus   { target: SightTargetPredicate, delta: u8 },
    UnlockUnit   { unit: UnitKind },
    SpiesEffect,          // special case: handled by vision system
    MatchupOverride { attacker_cat: UnitCategory, target_cat: AttackTargetKind, new_pct: i32 },
}
```

No system code ever matches on `TechId`. The engine reads `TechEffect` variants and routes them to the appropriate subsystem. Adding a technology that fits an existing `TechEffect` variant requires zero engine changes.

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
    HasAdjOrDiagEnemies,
    HasAdjacentFriendlies,
    HasOctFriendlies,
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
}

pub enum PowerScope {
    SelfOnly,
    SelfAndCardinalAdjFriendly,
    AllFriendly,
    VisibleFriendly,
    VisibleFriendlyRanged,
    OctFriendly,               // 8-tile adjacency
    AdjOrDiagEnemy,
    VisibleEnemy,
}
```

### 4.3 Experiment Flags

Features gated by experiment flags (currently only `NAVAL`) are excluded from `GameData` collections when the flag is off. The `DataLoader` filters them at load time. No runtime flag checks are scattered in system code.

---

## 5. State Model

### 5.1 GameState

`GameState` is the single root of all mutable match state. It must be `Serialize + Deserialize` (via serde) in its entirety. Every field that affects deterministic game resolution must live here.

```rust
pub struct GameState {
    pub match_id:              u64,
    pub config:                MatchConfig,
    pub prng:                  PrngState,
    pub turn_number:           u32,
    pub active_player:         PlayerId,
    pub phase:                 TurnPhase,
    pub players:               [PlayerState; 4],
    pub map:                   MapState,
    pub units:                 HashMap<UnitId, UnitInstance>,
    pub buildings:             HashMap<BuildingId, BuildingInstance>,
    pub pending_research:      Vec<PendingResearch>,     // cost paid; effect applies next turn
    pub pending_hero_respawns: Vec<PendingRespawn>,
    pub wonder_timers:         HashMap<PlayerId, WonderTimer>,
    pub action_log:            ActionLog,
    pub message_log:           Vec<MessageLogEntry>,
    pub hero_power_activations: HashMap<UnitId, Vec<u8>>, // hero_id → list of activated power indices this turn
}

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
    pub researched_techs: HashSet<TechId>,
    pub visibility:      VisibilityMap,      // [[VisibilityState; MAP_MAX]; MAP_MAX]
    pub unit_cap:        u32,                // cached; recomputed on income events
    pub tc_count:        u8,                 // cached; updated on build/destroy
    pub trade_improvements: u8,             // count of trade-rate-improving techs researched
    pub is_eliminated:   bool,
    pub is_ai:           bool,
}
```

### 5.3 UnitInstance

```rust
pub struct UnitInstance {
    pub id:           UnitId,
    pub kind:         UnitKind,
    pub owner:        PlayerId,
    pub hp:           u32,             // 0..=100
    pub pos:          Option<TilePos>, // None when embarked
    pub ribbons:      u8,              // 0..=3
    pub battles:      u8,              // battle count toward next ribbon
    pub has_moved:    bool,
    pub has_acted:    bool,
    pub is_newly_trained: bool,        // inactive on the turn it was trained (§7.6)
    pub carried_relic: bool,
    pub transport_passengers: Vec<UnitId>,  // non-empty only on TRANSPORT units
    pub embarked_in:  Option<UnitId>,  // set when inside a transport
}
```

### 5.4 MapState

```rust
pub struct MapState {
    pub width:    u16,
    pub height:   u16,
    pub tiles:    Vec<TerrainType>,                         // flat [y * width + x]
    pub units:    HashMap<TilePos, UnitId>,                 // spatial index
    pub buildings: HashMap<TilePos, BuildingId>,
    pub relics:   HashSet<TilePos>,
    pub ruins:    HashSet<TilePos>,
    pub pickups:  HashMap<TilePos, PickupKind>,             // Goat, Coin
    pub fish:     HashSet<TilePos>,                         // experimental
}
```

`MapState.tiles` is the only representation of terrain. All terrain queries go through `data.terrain[&map.tiles[pos]]`. There are no terrain-specific code paths.

---

## 6. Command Pipeline

### 6.1 The Command Enum

All legal player actions are variants of a single enum. This is the complete input surface of the backend.

```rust
pub enum Command {
    MoveUnit         { unit_id: UnitId, path: Vec<TilePos> },
    Attack           { attacker_id: UnitId, target: AttackTarget },
    UseAbility       { unit_id: UnitId, ability: Ability, target: AbilityTarget },
    ActivateHeroPower { hero_id: UnitId, power_index: u8 },
    BuildBuilding    { builder_id: UnitId, kind: BuildingKind, pos: TilePos },
    RepairBuilding   { builder_id: UnitId, target_id: BuildingId },
    TrainUnit        { building_id: BuildingId, kind: UnitKind },
    StartResearch    { building_id: BuildingId, tech_id: TechId },
    TradeResources   { player_id: PlayerId, give: ResourceKind, receive: ResourceKind },
    EmbarkUnit       { unit_id: UnitId, transport_id: UnitId },
    DisembarkUnit    { unit_id: UnitId, target_pos: TilePos },
    BeginAgeAdvance  { player_id: PlayerId },
    BuyFromMarket    { player_id: PlayerId, kind: UnitKind, target_building_id: BuildingId },
    EndTurn          { player_id: PlayerId },
}

pub enum AttackTarget { Unit(UnitId), Building(BuildingId) }
pub enum AbilityTarget { Unit(UnitId), Building(BuildingId), Tile(TilePos), None }
```

Commands are `Serialize + Deserialize`. They are the unit of the action log and the unit of network transmission.

### 6.2 Validation

`validate_command(state, data, cmd) -> Result<(), CommandError>` is a pure function that checks all preconditions before any mutation occurs. It must be called before `apply_command`. Validation is exhaustive: it covers ownership, action availability, range checks, tech prerequisites, resource sufficiency, placement constraints, ZoC rules, and ability eligibility. Validation never mutates state.

The Godot frontend calls the validation path before showing any action as available in the UI, ensuring the UI cannot surface illegal actions.

### 6.3 The Single Mutation Entry Point

```rust
pub fn apply_command(
    state: GameState,
    data: &GameData,
    cmd: &Command,
) -> Result<(GameState, Vec<GameEvent>), CommandError>
```

This is the **only function that produces a new `GameState`**. It:

1. Re-validates the command (double-check; validation may also be called separately for UI queries)
2. Applies all state mutations
3. Produces a `Vec<GameEvent>` (audio cues, message log entries, visibility updates)
4. Appends the command and PRNG snapshot to the action log
5. Writes the auto-save (via a callback; the engine itself does not perform I/O)
6. Returns the new `(GameState, Vec<GameEvent>)`

`apply_command` takes `GameState` by value, which makes it explicit that the previous state is consumed. Callers hold the new state after each call. This pattern makes state history trivially composable and keeps the mutation path unambiguous.

No function outside `mutation/apply.rs` may return a modified `GameState`.

### 6.4 Turn Lifecycle

On each player's turn the following sequence of `apply_command` calls occurs (some are internal, not player-initiated):

```
1. apply_command(StartOfTurn { player_id })   ← internal; applies income, pending research, fog update
2. [player submits N Commands of their choice, in any order]
3. apply_command(EndTurn { player_id })        ← player-submitted; runs cleanup, advances active_player
```

`StartOfTurn` is generated by the engine, not submitted by the player. It applies turn-start income, resolves `pending_research` whose delay has expired, applies random events (if enabled), recomputes visibility, and emits income message log entries.

---

## 7. Modifier Stack

### 7.1 ModifierSource

All sources of stat modification are expressed as a single enum:

```rust
pub enum ModifierSource {
    TerrainDef       { pct: i32 },           // from occupying tile's defense_boost
    TerrainRange     { delta: i32 },          // from occupying or target tile's range_boost
    AbilityMatchup   { pct: i32 },            // ANTI_CAVALRY, SCARES_HORSES, CAUSES_FEAR,
                                               // PLAINS_CHARGE, DESERT_CHARGE, WOODSMAN
    TypeAdvantage    { pct: i32 },            // cavalry vs. infantry, siege vs. building, etc.
    TechBonus        { pct: i32 },            // from a researched TechEffect::UnitStatPct
    HeroPowerBonus   { pct: i32 },            // from a HeroPowerEffect active this turn
    VeteranBonus     { ribbons: u8 },         // each ribbon contributes +15%
    FrenzyOverride,                           // FRENZY: substitute hp=100 for effective_atk calc
    VolleyBonus      { pct: i32 },            // VOLLEY: +33% if own hp > 100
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

/// Returns the effective defense stat for a unit at its current tile.
pub fn effective_def(
    state:   &GameState,
    data:    &GameData,
    unit_id: UnitId,
) -> u32
```

Both functions call `collect_modifiers(...)` → `ModifierSource` list, then:

```
effective_stat = base_stat × current_hp / max_hp    (HP decay for ATK only)
effective_stat = effective_stat × (1 + Σ pct_modifiers / 100)
```

All arithmetic is integer. Percentage sums are accumulated as `i32`, and only the final multiplication and division are performed in a determined order to avoid intermediate overflow. Negative total modifiers are clamped so the result is never below 1.

The `collect_modifiers` function is a pure query over `GameState` and `GameData`. It does not mutate anything and is the same function called by `resolve_battle` and by `preview_battle`. The preview and the resolution are therefore guaranteed to agree.

### 7.3 Type-Advantage Matchup

The matchup table from §9.5 is declared as a data record (loaded from the same data files), not hardcoded in `collect_modifiers`. The `MatchupOverride` tech effect in `TechRecord` replaces a specific row in this table for the player who has researched the technology.

### 7.4 Cost Calculation

```
final_cost = floor(base_cost × civ_multiplier) − tech_flat_reductions − hero_power_flat_reductions
```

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

pub fn zone_of_control_tiles(
    state: &GameState, player_id: PlayerId,
) -> HashSet<TilePos>
```

**Algorithm:** A* with an integer priority queue (no floating point). Edge weights are `TerrainRecord.speed_cost` read from `GameData`. The `SCOUT` ability overrides specific terrain costs (Mountain, Forest, Hills, Swamp, Ford → cost 2). Tiles occupied by enemy units or enemy buildings are impassable. A unit may pass through friendly-occupied tiles but not end its move there.

For `reachable_tiles`, the result is memoized within a single turn on `UnitId` (stored in a local cache passed by the caller, not in `GameState`). This avoids repeated A* on pathfinding queries triggered by UI hover.

**ZoC:** Zone of Control is not a movement blocker in this game (units may enter and exit enemy-adjacent tiles freely, per §7.8). ZoC is listed here for completeness; the only constraint is that a unit cannot end its move on an occupied tile.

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
4. Apply the SPIES technology permanently-revealed set (stored in `PlayerState`; set once when SPIES is researched).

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
2. Resolve FIRST_STRIKE ordering (attacker goes first unless defender has FIRST_STRIKE; ties = simultaneous).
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
    pub vis_en_units:     Vec<UnitId>,
    pub vis_fr_units:     Vec<UnitId>,
    pub vis_fr_rgd_units: Vec<UnitId>,
    pub oct_en_units:     Vec<UnitId>,    // 8-tile adjacency
    pub oct_fr_units:     Vec<UnitId>,
    pub adj_fr_units:     Vec<UnitId>,    // 4-tile cardinal adjacency
    pub is_on_tc:         bool,
}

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

Hero power effects are applied by translating `PowerEffect` variants into delta values and submitting them through `apply_command`. The `ActivateHeroPower` command handler in `mutation/apply.rs` calls `precompute_hero_context` → `power_condition_met` → `power_affected_units` → applies effects to the returned unit list.

Hero power ATK/DEF modifiers active this turn are stored in `GameState.hero_power_activations` so that `collect_modifiers` can include them in subsequent combat queries during the same turn.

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

Income is the sum of: all building `food_income` and `gold_income` values (scaled by `current_hp / 100`, using integer arithmetic), relic income from Churches holding relics (base 200g/turn, 300g with ILLUMINATION), and tech income multipliers accumulated through `TechEffect::IncomePct` records.

The unit cap is recomputed after income is applied:
`unit_cap = max(7, total_eod_resources / 100)` where `total_eod_resources` is the total food + gold income per turn (pre-tax, all sources).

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

Research is turn-delayed: `StartResearch` deducts the cost and adds a `PendingResearch` entry. `apply_pending_research` (called in `StartOfTurn`) resolves entries that have been pending for one full turn and returns the effects to apply. Effects are then dispatched through `apply_command` entries.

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

Age advancement applies `auto_upgrade_list` by replacing each existing unit's `kind` with its promoted variant, updating ATK/DEF/stats from the new `UnitRecord`, and retaining HP, ribbon, and position. Hero stats are updated to the new age's values from `CivRecord.hero_age_stats`.

---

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
    RandomEvent    { event: RandomEventKind },
    HeroRespawnReady { civ: CivId },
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

Auto-save is triggered by the I/O callback registered with the engine at startup (provided by the `aok-gdext` layer). The callback receives the serialized `GameState` bytes after every `apply_command` invocation. The engine itself performs no I/O.

The host in a multiplayer session stores the authoritative save. The save includes the full `ActionLog` alongside `GameState`, enabling replay from any save point.

### 10.3 What Is Saved

A save file is a `SaveFile` struct:

```rust
pub struct SaveFile {
    pub format_version: u32,
    pub match_config:   MatchConfig,
    pub state:          GameState,      // complete serialized state
    pub action_log:     ActionLog,      // full command history with PRNG snapshots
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

```rust
pub struct ActionLogEntry {
    pub sequence:      u32,       // monotonically increasing across the whole match
    pub turn:          u32,
    pub player:        PlayerId,
    pub command:       Command,
    pub prng_snapshot: PrngState, // PRNG state immediately before any random resolution in this command
}

pub struct ActionLog {
    pub seed_state:  GameState,       // state at match start (turn 0)
    pub entries:     Vec<ActionLogEntry>,
}
```

**Forward replay:**

```rust
pub fn replay_to_turn(
    log:    &ActionLog,
    data:   &GameData,
    target_turn: u32,
) -> GameState
```

Re-executes all `ActionLogEntry.command` values sequentially against the seed state, restoring `PrngState` from the snapshot before each entry that uses randomness. Returns the `GameState` at the start of `target_turn`.

**Backward scrub:** There is no reverse execution path. Scrubbing backward re-replays from the seed state to `(target_turn − 1)`. For large matches, the replay viewer may cache `GameState` snapshots every N turns (N = 10) to bound the re-replay cost.

**Replay viewer fog bypass:** The replay viewer calls `full_visibility_map()` instead of reading `PlayerState.visibility`. The `VisibilityMap` passed to Godot for rendering is always fully revealed when in replay mode. The underlying `GameState` remains unmodified.

---

## 12. Networking

### 12.1 Model

One player acts as host. The host's machine runs a `MatchServer` instance alongside the `aok-engine`. Other players run `aok-engine` in a read-only display role, advancing their local state only upon receiving authoritative updates from the host.

```
Client                         Host
  |                              |
  |--- SubmitTurnCommands -----→ |   (client sends complete turn command list at EndTurn)
  |                              |   apply_commands() in sequence
  |←-- TurnResolved ----------- |   broadcast new state + events
  |                              |
```

Clients do not speculatively apply commands. The UI may show pending animations, but state is not advanced until the `TurnResolved` broadcast is received. This keeps the host as the sole authority with no conflict resolution needed.

### 12.2 Protocol Messages

```rust
pub enum ClientMessage {
    JoinLobby     { lobby_id: String, player_name: String },
    SubmitCommand { turn: u32, command: Command },
    RequestState,                      // on reconnect
}

pub enum ServerMessage {
    LobbyJoined   { player_id: PlayerId, state: Vec<u8> },
    CommandAck    { sequence: u32 },
    TurnResolved  { new_state: Vec<u8>, events: Vec<GameEvent> },
    StateSnapshot { state: Vec<u8> },  // response to RequestState on reconnect
    PlayerEliminated { player_id: PlayerId },
    MatchOver     { winner: Option<PlayerId> },
}
```

State in network messages is always the full bincode-serialized `GameState`. No delta encoding in the initial version; the state is small enough for full transmission on every turn boundary.

### 12.3 Determinism & Verification

Because all arithmetic is integer and the PRNG seed is in `GameState`, the host and clients will always agree on state given the same command sequence. The host is the only machine that calls `apply_command`; clients reconstruct their display state from the broadcast `GameState`. No floating-point divergence can occur.

---

## 13. GDExtension Boundary

### 13.1 Design

The `aok-gdext` crate exposes a single Godot class, `GameEngine`, that holds a `Box<GameState>` and a `Arc<GameData>`. All Godot interaction routes through this class.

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

The AI lives entirely in `systems/ai/`. It is a system like any other: it queries state and data, produces a sequence of `Command` values, and returns them. The caller (turn loop) submits these commands through the same `apply_command` path as a human player's commands.

```rust
pub fn generate_ai_turn(
    state:       &GameState,
    data:        &GameData,
    player_id:   PlayerId,
    personality: AiPersonality,
    difficulty:  Difficulty,
) -> Vec<Command>
```

This is a pure function. The AI uses a seeded view of the PRNG (read-only, no state mutation) for any stochastic decision-making. The generated commands are deterministic given the same state and PRNG seed.

### 14.2 Personalities

Three profiles as specified in §13.3: `Attali` (aggressive), `Turtle` (defensive), `Balanced`. Each personality is a priority-weighted decision tree evaluated over the current game state. Difficulty (`Easy`, `Medium`, `Hard`) scales the quality of the evaluation function (search depth and heuristic accuracy) rather than changing the rules.

AI command generation must complete within the 16ms turn resolution budget. On maximum map sizes, this budget is shared with all other per-turn computation.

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

The PRNG state is part of `GameState` and is serialized with it. Every command that uses the PRNG records a `PrngState` snapshot in its `ActionLogEntry` before consumption. Replay uses these snapshots to restore the PRNG state before re-executing random-resolution commands, ensuring identical outcomes.

PRNG is used only for: ruin outcome selection, conversion success rolls, and random event selection. No other game logic uses randomness.

---

## 16. Performance Contracts

These are hard requirements from §16.2:

| Requirement | Target | Implementation approach |
|---|---|---|
| Full turn resolution | < 16 ms | Batch all `apply_command` calls for a turn; no per-command I/O |
| Pathfinding on 200×200 map | < 5 ms | A* with integer priority queue; `reachable_tiles` uses Dijkstra-style BFS with early exit at move budget |
| Vision recompute | < 5 ms per player | Sight BFS with a flat bitset visibility accumulator; early exit when budget exhausted |
| State serialization (full) | < 5 ms | `bincode` on `GameState`; pre-allocated buffer |
| AI turn generation | < 16 ms shared with turn resolution | Depth-limited search; configurable by difficulty |

All measurements are on a single-threaded workload. No async I/O or threading is used in the engine core. The `aok-gdext` layer may offload `generate_ai_turn` to a thread pool, but the engine itself is single-threaded and the state is `!Send` within a turn.

---

## 17. Open Questions

These correspond to the items in `REQUIREMENTS.md §24` that remain unresolved and have implications for the architecture. The architecture is designed to accommodate their resolution without structural changes.

**Q1: Unit HP, defense stat, and sight values.** The current `UnitRecord` definition includes `defense_stat`, `hp_max`, and `sight` fields with placeholder values. Once the canonical values are sourced, they are populated in the data records. No engine code changes are required.

**Q4: Naval passability for land units.** The requirements (§9.1) specify that land melee units cannot initiate attacks against naval units regardless of adjacency; only ranged land units and other naval units may target them. This is implemented via a targeting eligibility check in `validate_command`. The remaining open sub-question — whether land units can physically enter water tiles in any scenario — is resolved: they cannot (`NAVAL_ONLY` terrain flag blocks all non-naval units in the movement system).

**Q5: Transport boat capacity.** Resolved by §15.1: capacity is 2 units. `UnitInstance.transport_passengers: Vec<UnitId>` is capped at 2 in validation.

**Q6: Trade rate formula.** Fully specified in §6.3 and implemented in `effective_cost`. The formula is a data-driven lookup over `PlayerState.trade_improvements`.

**Modifier stacking for conversion and veteran status.** These are purely additive over values declared in `TechRecord` and `UnitRecord`. No architecture change needed; they are implementation details within `systems/conversion.rs` and `mutation/apply.rs`.

---

## 18. Out of Scope

The following are noted here to prevent scope creep in the architecture:

- **Audio assets.** `AudioEvent` values are emitted; the `aok-gdext` layer maps them to asset playback. No audio asset loading, format handling, or mixing logic exists in either crate.
- **Modding tooling.** The data-driven architecture makes the game moddable by editing data files. No in-engine modding UI, schema editor, or mod packaging tooling is provided in the initial version.
- **In-engine campaign editor.** Campaigns are loaded from data files. The editor that produces those files is out of scope.
- **Player authentication.** Players join online matches by lobby ID. No account system, authentication, or matchmaking service is part of this scope.
- **UI/UX design.** Scene layout, animation curves, art assets, and HUD design are frontend concerns outside this document.
