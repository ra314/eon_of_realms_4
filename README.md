# eon_of_realms_4

A PC clone of *Age of Empires: The Age of Kings*, the 2006 Nintendo DS game by Backbone Entertainment and Majesco. The aim is mechanical parity with the original, plus online multiplayer, save states, replays and an in-game message log.

**[Play it in your browser](https://ra314.github.io/eon_of_realms_4/)**: the HTML5 build of the latest release ([downloads](https://github.com/ra314/eon_of_realms_4/releases/latest)).

> **Status: playable hotseat prototype.** The Rust engine implements the rules: every command, the turn cycle, combat, economy, research, heroes, ruins, events, victory conditions, saves, replays and host/client networking. A Godot front end now runs it: set up a match, then play it on one machine or online (one player hosts at port 47480, others join with the host's address) against other people, the AI (three personalities, three difficulties, optional cheats) or Claude, passing the turn between human players. Campaigns wait on mission data.

This is an unofficial fan project, not affiliated with or endorsed by Microsoft, Backbone Entertainment or Majesco. *Age of Empires* and *The Age of Kings* are trademarks of their owners.

## Planned features

- **Civilizations:** Britons, Franks, Mongols, Saracens and Japanese, each with a hero, a special unit, cost discounts or upcharges, and a resource bonus.
- **Ages:** Dark, Feudal, Castle and Imperial, with tech thresholds and food and gold costs to advance.
- **Map:** a tile grid of up to 200×200, with terrain that changes movement, sight and combat. The original's maps, plus generated ones in five styles, each with its own landmark (mountain pass, river delta, ford chain, lake causeway, central valley): real river networks with fords, a town site for every expansion, and fair starts by travel time.
- **Combat:** unit and building combat, siege units, and unit merging.
- **Heroes:** conditional powers based on the spatial layout around the hero.
- **Economy:** food and gold income from farms, mills, mines and other buildings. Income scales with building health.
- **Technology:** about 60 techs across four ages, with research costs and effects.
- **Ruins and random events** on the map.
- **Victory conditions** for standard games, scenarios and campaigns.
- **Multiplayer:** online play with one player acting as host, plus local hotseat. Casual only; there is no anti-cheat.
- **Replays and saves:** one serialised state format is used for saves, multiplayer auto-saves and replays.
- **Optional rules** from the original's cut content (`Design Docs/ROM Findings/cut_content.md`): Towers, Castles and Town Centers that fire, Town Center walls, Joan of Arc converting, and the garrison bonus. Also optional: a map that wraps east–west.
- **Experimental naval mode** (optional, not built yet).

## Architecture

The game logic is a pure Rust library. The Godot front end is a thin layer on top of it.

```
workspace/
├── project.godot   # the Godot project; res:// is the repository root
├── aok.gdextension # loads aok-gdext into Godot
├── Assets/         # art, fonts and sound
├── Maps/           # freeplay maps, JSON, one per file
├── frontend/       # Godot scenes and GDScript: menu, map view, HUD
├── aok-engine/     # pure Rust game logic (no Godot dependencies)
│   └── data/       # game data, one RON file per table
├── aok-gdext/      # GDExtension bridge: the GameEngine class Godot scripts call
├── aok-sim/        # headless AI-vs-AI matches: regression checks, map fairness, tuning
├── aok-rl/         # the game as an RL environment, with Python/PyTorch policy training
├── aok-claude/     # Claude as a player: text views and orders, served to Claude Code over MCP
└── tools/          # csv_to_ron.py (data bootstrap), autotile.py (terrain tile table)
```

Build and test the Rust crates with `cargo test` from the repository root.

To watch the AI play itself headlessly, for example 40 matches of Hard Attila against Medium Turtle on generated maps:

```
cargo run --release -p aok-sim -- play --map random:continental:40 --players attila:hard,turtle:medium --seeds 1..41 --max-rounds 120
```

See ARCHITECTURE.md §14.9 for the options and the JSON it writes.

To tune the AI's weights by self-play (CMA-ES against the shipped weights), see [aok-sim/README.md](aok-sim/README.md):

```
cargo run --release -p aok-sim -- tune --personality ave --generations 40 --out tune-ave
```

To train a neural-network policy that plays the whole game (imitation of the scripted AI, then PPO and self-play), see [aok-rl/README.md](aok-rl/README.md).

## Running the game

**Exports** (`export_presets.cfg` has Windows, macOS and Web presets): build `aok-gdext` in release for the target platform (the web build: see `.cargo/config.toml`), then run `godot --headless --path . --import` and `godot --headless --path . --export-release <Windows|macOS|Web> <output path>` with Godot's export templates installed. On Windows keep `aok_gdext.dll` next to `Eon of Realms.exe`; the exe is unsigned, so SmartScreen may warn the first time (More info → Run anyway). The web build is single-threaded and keeps saves in the browser's storage.

**Locally:**

1. Install [Godot 4.7.2](https://godotengine.org/download) (the standard build, not .NET; the extension needs 4.5 or later) and a Rust toolchain (1.94 or later).
2. Build the extension: `cargo build -p aok-gdext` (or `--release`; `aok.gdextension` lists both).
3. Open `project.godot` in Godot and press Play, or run `godot --path .` from the repository root.

**Windows notes for building locally:**

- Install Rust with [rustup](https://rustup.rs) and keep its default MSVC toolchain (`x86_64-pc-windows-msvc`). Its linker comes from the [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) with the "Desktop development with C++" workload.
- The build writes `target\debug\aok_gdext.dll` (or `target\release\`), the path `aok.gdextension` gives for Windows.
- Windows locks the DLL while Godot has it loaded, so close the editor or game before running `cargo build` again.

New players can start with **Tutorial** in the menu: seven short lessons and a first match against an easy AI, with an advisor whose dialogue can be skipped, and a one-page summary for players who know the genre ([`Design Docs/TUTORIAL.md`](Design%20Docs/TUTORIAL.md)).

In a match: left-click a unit or building to select it; blue tiles are moves, red attacks, green heals, gold conversions, cyan merges, orange build spots. The panel on the right lists everything else the selection can do. Tab cycles through units that can still act, Esc deselects or opens the menu, WASD or the arrow keys pan, the right or middle mouse button drags, and the wheel zooms.

### Playing against Claude

Set a seat's controller to **Claude** in the match setup, then let [Claude Code](https://claude.com/claude-code) play it from this folder:

1. `cargo build -p aok-gdext -p aok-claude`
2. Start the match in the game. The status line says it is waiting for Claude Code.
3. In a terminal in the repository root, run `claude` and type `/play`. Claude plays its turns through the `eon` MCP server (`.mcp.json`) until the match ends. It sees only what its seat can see, and what it says appears in the game.

To play without Godot: `cargo run --release -p aok-claude -- host --players claude,attila:hard`. [aok-claude/README.md](aok-claude/README.md) covers this, Claude against Claude, and a mode that starts a fresh Claude session each turn.

For screenshots and smoke tests, `godot --path . -- --autoplay --turns=10 --shot=out.png` plays turns through the UI (options in `frontend/dev/autoplay.gd`).

Key principles:

- **Stats in data, kinds in code.** Units, techs, civilizations, terrain and buildings are enums, so the compiler checks every name; their stats, costs and effects are data records loaded at startup. Balance changes are data edits; a new kind of unit or tech is an enum variant plus its record.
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
| [`Design Docs/TUTORIAL.md`](Design%20Docs/TUTORIAL.md) | The tutorial: its lessons, the advisor, advisor tips in ordinary games, missions and scripted opponents in the engine, and the frontend. |
| [`Design Docs/MANUAL.md`](Design%20Docs/MANUAL.md) | The original game's manual, used as a reference for controls and rules. |
| [`Design Docs/TODO.txt`](Design%20Docs/TODO.txt) | Open work: verifying the docs against the decompiled ROM, AI system, end-to-end test suite, automated validation against the original game, and frontend work. |
| `Design Docs/*.csv` | Game data tables (units, heroes, buildings, terrain, techs, ages) dumped from the original ROM. |
| `Design Docs/ROM Findings/` | Summary of the ROM decompilation findings that back the requirements (`ALL.md`, `T9.md`, `monks.md`). |
| `Maps/` | The freeplay maps as JSON: terrain, resources and each start's units. `is_legacy` marks maps from the original game (ARCHITECTURE.md §23.1). |
| `aok-engine/data/*.ron` | The engine's game data, generated once from the CSVs and edited by hand since (ARCHITECTURE.md §24). Golden tests keep it in line with REQUIREMENTS.md. |

The full decompilation workspace (ROM extract, the scripts that generate the CSVs, the decoded string bank and the per-topic working notes) is kept outside this repository.

## Roadmap

1. ✅ Requirements document (v1.13)
2. ✅ Architecture document (v1.45)
3. ✅ Backend implementation in Rust, correctness first (data layer, maps, state, PRNG, modifier stack, combat, movement, vision, income, the turn loop, match setup, replay and every command, ruins, random events, scoring and the Conquest, Wonder and Time Limit victories, the frontend query API, host/client networking and benchmarks done; campaign missions wait on mission data)
4. Front-end integration: Godot rendering, input and audio hooks (in progress: hotseat and online play, unit animations and random maps work)
5. ✅ AI system (playing; self-play tuning next)
6. End-to-end test suite
7. Automated validation against the original game

## Contributing

The design documents come first. Please read `Design Docs/ARCHITECTURE.md` before proposing code, since its rules (no Godot in the engine, one mutation path, determinism) are not optional.
