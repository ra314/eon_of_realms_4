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
| Data format | Protocol Buffers (proto3) used in prior Rust impl; new impl format TBD |

The backend and frontend are **strictly separated**. Godot calls into Rust via GDExtension. The Rust backend has no knowledge of Godot types, rendering, or the Godot runtime. This is the central architectural constraint that enables headless testing and deterministic replay.

---

## 3. Development Plan

The agreed sequencing is:

1. **Requirements document** (`REQUIREMENTS.md`) — ✅ complete
2. **Architecture document** — next step; defines module boundaries, data flow, state model, and API surface between backend and Godot
3. **Backend implementation** — Rust; correctness-first, no Godot integration initially
4. **Frontend integration** — Godot rendering, input, audio hooks

The architecture document should be produced before any code is written.

---

## 4. Key Architectural Principles (agreed, to be detailed in arch doc)

These are non-negotiable and must be reflected in the architecture document:

- **No hardcoded game rules.** Terrain costs, unit stats, ability sets, tech effects, hero power conditions and effects, building rosters, civ bonuses — all are declared as data records loaded at startup. Adding a new unit/terrain/tech/civ/ability = adding a data record, not editing logic.

- **Single modifier stack.** All stat mutations (terrain bonuses, ability multipliers, tech bonuses, hero power effects, veteran bonuses) route through one composable modifier system. The effective stat at any point is `base_stat × (1 + sum_of_additive_bonuses)`. No parallel ad-hoc mutation paths.

- **Pure functions over state.** Combat resolution, HP decay, pathfinding, income calculation, and cost computation are pure functions. They take state as input and return results; they do not mutate global state. This enables unit testing and deterministic replay.

- **Determinism is a hard constraint.** No floating point in game logic. Explicit seeded PRNG (seed is part of serialised state). Same initial state + same action sequence = same result on any machine. Required for online sync and replay validity.

- **Explicit state mutation.** All state changes go through a single, centralised mutation path. No scattered mutable globals.

- **Single serialisation path.** The same serialised state format is used for single-player saves, multiplayer auto-saves, and replay logs. No divergent formats.

---

## 5. Data Source: Prior Rust Implementation

The following game data was extracted from the prior Rust implementation and is canonical:

- **Tile data** — 17 terrain types with `speed_cost`, `sight_cost`, `defense_boost`, `range_boost`, `sight_boost`, `terrain_id`, `buildings_allowed`, and special rules. Fully listed in `REQUIREMENTS.md §4.2`.
- **Unit data** — ~70 units with `speed`, `attack_range`, `attack_stat`, `is_horse`, `abilities`, `promoted_unit_name`, `required_tech`. Fully listed in `REQUIREMENTS.md §5.4`.
- **Building data** — 16 buildings with income, defense boost, age availability, `is_town_building`, and per-age production rosters. Fully listed in `REQUIREMENTS.md §8.2`.
- **Tech data** — ~60 technologies across 4 ages with costs and effects. Fully listed in `REQUIREMENTS.md §11.3`.
- **Age advancement data** — tech thresholds and food/gold costs. In `REQUIREMENTS.md §10.2`.
- **Hero power conditions** — expressed as precomputed spatial predicates (`vis_en_units`, `oct_fr_units`, `adj_fr_units`, `is_on_tc`, `vis_fr_rgd_units`). In `REQUIREMENTS.md §6`.

**Data not yet ported** (defense stats, HP, and sight values per unit are not present in the proto data and remain open questions — see `REQUIREMENTS.md §24`).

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

## 7. Open Questions Requiring Resolution Before Architecture

The following items from `REQUIREMENTS.md §24` are significant enough to affect the architecture document:

| # | Question | Why It Matters |
|---|----------|----------------|
| 1 | Defense stat and HP values per unit | Needed to finalise the unit data schema |
| 4 | Naval passability vs. land units | Affects movement and targeting system design |
| 5 | Transport Boat capacity | Affects unit-on-tile cardinality rules |
| 6 | Trade rate formula | Affects the resource/economy module interface |

Items 2 and 3 (conversion stacking, veteran stacking confirmation) are modifier-system details that can be resolved during implementation without blocking the architecture.

---

## 8. Extensibility Requirements (beyond original DS parity)

The following extensions beyond the original game are explicitly planned and must be architecturally supported from day one:

| Extension | Notes |
|-----------|-------|
| Additional civilizations | Community-requested; civ data is a data record, engine is civ-agnostic |
| Additional campaign missions | Missions loaded from data files; no in-engine campaign editor required |
| Larger maps | Up to 200×200 (original DS: up to 50×50) |
| Replay system | Action log written in real time; supports forward/backward scrub |
| Message log | In-game notification feed for income, attacks, research, ruin effects |

---

## 9. Features Deferred to Later (not in initial scope)

- Audio assets (hooks provided but unused)
- Modding tooling exposed to end users
- In-engine campaign editor
- Guest/anonymous multiplayer authentication (no auth at all in initial version — players join by lobby ID)

---

## 10. Naming & Terminology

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
