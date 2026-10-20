# Background & Context
## Age of Empires: The Age of Kings — PC Clone

This document captures context that is not in `REQUIREMENTS.md` and is needed to work effectively on this project in a new conversation.

---

## 1. Project History

This is the **third implementation** of this game clone. The previous two attempts taught important lessons:

- **First attempt:** Did not reach parity with the original
- **Second attempt:** Reached close parity but proved unmaintainable — adding new features consistently broke existing code. This was developed pre-AI and without sufficient architectural discipline.
- **Third attempt:** A Rust implementation that got further but is being superseded by this project. Some data (tile data, hero ability conditions, unit data, building data, tech data) was copy-pasted from that Rust implementation and is the source of the proto-format data in the requirements document.

The goal this time is to do it properly: data-driven, modular, testable, and AI-development-friendly.

---

## 2. Technology Stack

| Layer       | Technology                                    |
|-------------|-----------------------------------------------|
| Backend     | Rust (pure; zero Godot dependencies)          |
| Frontend    | Godot (GDExtension binding to Rust)           |
| Networking  | Dedicated server; host player acts as server  |
| Serialisation | `bincode` (binary, byte-stable) + RON/JSON for debug |
| Data format | RON, one file per table (`ARCHITECTURE.md` §24); the prior Rust impl used Protocol Buffers (proto3) |

The backend and frontend are **strictly separated**. Godot calls into Rust via GDExtension. The Rust backend has no knowledge of Godot types, rendering, or the Godot runtime. This is the central architectural constraint that enables headless testing and deterministic replay.

---

## 3. Development Plan

The agreed sequencing is:

1. **Requirements document** (`REQUIREMENTS.md`) — ✅ complete
2. **Architecture document** (`ARCHITECTURE.md`) — ✅ complete; defines module boundaries, data flow, state model, and API surface between backend and Godot
3. **Backend implementation** — in progress; Rust, correctness-first, no Godot integration initially. Done so far: the Cargo workspace, CI, the data layer (`GameData` loaded from `aok-engine/data/*.ron`, with golden tests against REQUIREMENTS.md), the map loader, the state types and save format, the PRNG and the modifier stack
4. **Frontend integration** — in progress; Godot rendering, input, audio hooks. Done so far: the `aok-gdext` bridge, the Godot project (`project.godot`, `frontend/`) with match setup, the autotiled map, fog, units and buildings, every unit, building and player action, battle preview, hotseat hand-off, message log, results and saves, unit animations, and procedural maps ported from the earlier version

The requirements were verified against the decompiled ROM before implementation (`TODO.txt` §1).

---

## 4. Key Architectural Principles (agreed, to be detailed in arch doc)

These are non-negotiable and must be reflected in the architecture document:

- **No hardcoded game rules.** Terrain costs, unit stats, ability sets, tech effects, hero power conditions and effects, building rosters, civ bonuses — all are declared as data records loaded at startup. Adding a new unit/terrain/tech/civ/ability = adding a data record, not editing logic.

- **Single modifier stack.** All stat mutations (terrain bonuses, ability multipliers, tech bonuses, hero power effects, veteran bonuses) route through one composable modifier system. The effective stat at any point is `base_stat × (1 + sum_of_additive_bonuses)`. No parallel ad-hoc mutation paths.

- **Pure functions over state.** Combat resolution, HP decay, pathfinding, income calculation, and cost computation are pure functions. They take state as input and return results; they do not mutate global state. This enables unit testing and deterministic replay.

- **Determinism is a hard constraint.** No floating point in game logic, except the float32 effective-stat step that reproduces the original exactly (`REQUIREMENTS.md` §9.3). Explicit seeded PRNG (seed is part of serialised state). Same initial state + same action sequence = same result on any machine. Required for online sync and replay validity.

- **Explicit state mutation.** All state changes go through a single, centralised mutation path. No scattered mutable globals.

- **Single serialisation path.** The same serialised state format is used for single-player saves, multiplayer auto-saves, and replay logs. No divergent formats.

---

## 5. Data Source: Prior Rust Implementation

The following game data was extracted from the prior Rust implementation. It is meant to match the original NDS game. Intentional differences are tagged `DIVERGENCE` and listed in `REQUIREMENTS.md §18`. All of it has since been checked against the decompiled ROM and corrected where it differed (`TODO.txt` §1.1).

- **Tile data** — 17 terrain types with `speed_cost`, `sight_cost`, `defense_boost`, `range_boost`, `sight_boost`, `terrain_id`, `buildings_allowed`, and special rules. Now in `REQUIREMENTS.md §4.2`.
- **Unit data** — ~70 units with `speed`, `attack_range`, `attack_stat`, `is_horse`, `abilities`, `promoted_unit_name`, `required_tech`. Now in `REQUIREMENTS.md §7.5`.
- **Building data** — 16 buildings with income, defense boost, age availability, `is_town_building`, and per-age production rosters. Now in `REQUIREMENTS.md §5.1`–`§5.2a`.
- **Tech data** — ~60 technologies across 4 ages with costs and effects. Now in `REQUIREMENTS.md §11.2`.
- **Age advancement data** — tech thresholds and food/gold costs. Now in `REQUIREMENTS.md §3.2`.
- **Hero power conditions** — expressed as precomputed spatial predicates (`vis_en_units`, `oct_fr_units`, `adj_fr_units`, `is_on_tc`, `vis_fr_rgd_units`). Now `PowerCondition` in `ARCHITECTURE.md §4.2` and `HeroPrecompute` in §8.4; rules in `REQUIREMENTS.md §8`.

**Data added since** (absent from the proto data): per-unit defense and sight (`REQUIREMENTS.md §7.5`); max HP is a global constant of 100 (§7.3). The ported unit costs turned out to include Castle Age cost-tech discounts; they were replaced with the ROM's base costs (`units.csv`, `TODO.txt` §1.1).

---

## 6. Spatial Precompute Model (from prior impl)

Hero power eligibility in the prior Rust implementation was computed from a `precompute` struct that captured spatial relationships before the power list was evaluated. The key fields were:

| Field               | Meaning                                                         |
|---------------------|-----------------------------------------------------------------|
| `vis_en_units`      | Enemy units within the hero's sight range                       |
| `vis_fr_units`      | Friendly units within the hero's sight range                    |
| `vis_fr_rgd_units`  | Friendly ranged units within the hero's sight range             |
| `oct_en_units`      | Enemy units in the 8-tile octant (cardinal + diagonal adjacency)|
| `oct_fr_units`      | Friendly units in the 8-tile octant                             |
| `adj_fr_units`      | Friendly units in the 4-tile cardinal adjacency                 |
| `is_on_tc`          | Whether the hero is currently standing on a Town Center tile    |

This precompute pattern should be preserved in the new architecture. The power condition system evaluates predicates over this struct rather than scanning the map at condition-check time.

---

## 7. Extensibility Requirements (beyond original DS parity)

The following extensions beyond the original game are explicitly planned and must be architecturally supported from day one:

| Extension | Notes |
|-----------|-------|
| Additional civilizations | Community-requested; civ data is a data record, engine is civ-agnostic |
| Additional campaign missions | Missions loaded from data files; no in-engine campaign editor required |
| Larger maps | Up to 200×200 (original DS: up to 50×50) |
| Replay system | Action log written in real time; supports forward/backward scrub |
| Message log | In-game notification feed for income, attacks, research, ruin effects |

---

## 8. Features Deferred to Later (not in initial scope)

- Audio assets (hooks provided but unused)
- Modding tooling exposed to end users
- In-engine campaign editor
- Guest/anonymous multiplayer authentication (no auth at all in initial version — players join by lobby ID)

---

## 9. Naming & Terminology

| Term | Meaning |
|------|---------|
| Empire Map Mode | The freeplay / single scenario mode (as opposed to campaign) |
| Town Building | A building that must be placed adjacent to a Town Center (`is_town_building = true`) |
| Special Unit | The civilization-unique unit trainable from Castles |
| Blackmap | Tiles never seen — fully hidden |
| Fog of War | Tiles seen before but not currently visible — terrain shown, units hidden |
| Basic Unit | The starting age-appropriate infantry unit (Militia / Men at Arms / Longswordsmen / Double-Handed Swordsmen) |
| Oct adjacency | The 8-tile octant (cardinal + diagonal); used in hero power conditions |
| Adj adjacency | The 4-tile cardinal adjacency only |
| Vis / in sight | Within a unit's sight budget range |
| Turn-delayed research | Cost paid this turn; effect active from the start of the next turn |
| Auto-save | Continuous save; updated in real time during a turn, not only at turn boundaries |
