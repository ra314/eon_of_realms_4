# eon_of_realms_4

A PC clone of *Age of Empires: The Age of Kings*, the 2006 Nintendo DS game by Backbone Entertainment and Majesco. The aim is mechanical parity with the original, plus online multiplayer, save states, replays and an in-game message log.

> **Status: backend implementation started.** The requirements and architecture are written. The engine crate so far has the game data and map loaders, the match state and its save format, the PRNG, and the modifier stack (effective ATK, DEF, range and costs). No turn or command runs yet, and nothing here is playable.

This is an unofficial fan project, not affiliated with or endorsed by Microsoft, Backbone Entertainment or Majesco. *Age of Empires* and *The Age of Kings* are trademarks of their owners.

## Planned features

- **Civilizations:** Britons, Franks, Mongols, Saracens and Japanese, each with a hero, a special unit, cost discounts or upcharges, and a resource bonus.
- **Ages:** Dark, Feudal, Castle and Imperial, with tech thresholds and food and gold costs to advance.
- **Map:** a tile grid of up to 200×200, with terrain that changes movement, sight and combat.
- **Combat:** unit and building combat, siege units, and unit merging.
- **Heroes:** conditional powers based on the spatial layout around the hero.
- **Economy:** food and gold income from farms, mills, mines and other buildings. Income scales with building health.
- **Technology:** about 60 techs across four ages, with research costs and effects.
- **Ruins and random events** on the map.
- **Victory conditions** for standard games, scenarios and campaigns.
- **Multiplayer:** online play with one player acting as host, plus local hotseat. Casual only; there is no anti-cheat.
- **Replays and saves:** one serialised state format is used for saves, multiplayer auto-saves and replays.
- **Experimental naval mode** (optional).

## Planned architecture

The game logic will be a pure Rust library. The Godot front end will be a thin layer on top of it.

```
workspace/
├── Maps/         # freeplay maps, JSON, one per file
├── aok-engine/   # Pure Rust game logic (no Godot dependencies)
│   └── data/     # game data, one RON file per table
├── aok-gdext/    # GDExtension bridge to Godot (input, rendering, scene tree); not created yet
└── tools/        # csv_to_ron.py: one-off bootstrap of the RON data from the ROM CSVs
```

Build and test with `cargo test` from the repository root.

Key principles:

- **Data-driven.** Terrain, units, abilities, techs, hero powers, buildings and civilizations are data records loaded at startup. Adding one should not mean editing logic.
- **One modifier stack.** All stat and cost changes go through a single modifier system.
- **Pure functions over state.** Combat, pathfinding, income and cost calculations take state in and return results without changing anything.
- **Single mutation path.** Every state change goes through `apply_command`.
- **Determinism.** No floating-point arithmetic in game logic, except one float32 step that reproduces the original's stat rounding exactly. The seeded PRNG is part of the saved state, so the same start and commands always give the same result.
- **Testable without Godot.** All game logic will run under `cargo test`, with no graphics or network.

## Documentation

| Document | Contents |
|---|---|
| [`Design Docs/REQUIREMENTS.md`](Design%20Docs/REQUIREMENTS.md) | Full requirements: civilizations, ages, map, units, heroes, combat, technology, victory conditions, multiplayer and divergences from the original. |
| [`Design Docs/ARCHITECTURE.md`](Design%20Docs/ARCHITECTURE.md) | Crate and module layout, state model, command pipeline, modifier stack, event system, serialisation, replays, networking, the Godot boundary, AI module, PRNG and testing strategy. |
| [`Design Docs/BACKGROUND.md`](Design%20Docs/BACKGROUND.md) | Project history, technology choices, development plan, and the data carried over from an earlier attempt. |
| [`Design Docs/MANUAL.md`](Design%20Docs/MANUAL.md) | The original game's manual, used as a reference for controls and rules. |
| [`Design Docs/TODO.txt`](Design%20Docs/TODO.txt) | Open work: verifying the docs against the decompiled ROM, AI system, end-to-end test suite, and automated validation against the original game. |
| `Design Docs/*.csv` | Game data tables (units, heroes, buildings, terrain, techs, ages) dumped from the original ROM. |
| `Design Docs/ROM Findings/` | Summary of the ROM decompilation findings that back the requirements (`ALL.md`, `T9.md`, `monks.md`). |
| `Maps/` | The freeplay maps as JSON: terrain, resources and each start's units. `is_legacy` marks maps from the original game (ARCHITECTURE.md §23.1). |
| `aok-engine/data/*.ron` | The engine's game data, generated once from the CSVs and edited by hand since (ARCHITECTURE.md §24). Golden tests keep it in line with REQUIREMENTS.md. |

The full decompilation workspace (ROM extract, the scripts that generate the CSVs, the decoded string bank and the per-topic working notes) is kept outside this repository.

## Roadmap

1. ✅ Requirements document (v1.13)
2. ✅ Architecture document (v1.44)
3. Backend implementation in Rust, correctness first, with no Godot integration (in progress: data layer, maps, state, PRNG, modifier stack, combat, movement, vision, income, the turn loop, match setup, replay and every command, ruins, random events, scoring and the Conquest, Wonder and Time Limit victories, the frontend query API, host/client networking and benchmarks done; campaign missions wait on mission data)
4. Front-end integration: Godot rendering, input and audio hooks
5. AI system
6. End-to-end test suite
7. Automated validation against the original game

## Contributing

The design documents come first. Please read `Design Docs/ARCHITECTURE.md` before proposing code, since its rules (no Godot in the engine, one mutation path, determinism) are not optional.
