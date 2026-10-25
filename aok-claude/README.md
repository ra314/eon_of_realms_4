# aok-claude

Claude as a player. A seat whose controller is Claude is played by [Claude Code](https://claude.com/claude-code) through MCP tools. Design: ARCHITECTURE.md §14.13.

```
Claude Code ──stdio, MCP──▶ aok-claude mcp ──TCP 127.0.0.1:47474──▶ the game (or aok-claude host)
```

The game serves the seat on a local port and polls it every frame. Claude Code starts the relay from `.mcp.json`. The `/play` skill (`.claude/skills/play/SKILL.md`) tells Claude how to play a turn.

## Playing against Claude in the game

```
cargo build -p aok-gdext -p aok-claude
```

1. In the match setup, set a seat's controller to **Claude**. Start the match.
2. In the repository root, run `claude` and type `/play`.

Claude Code may start before or after the match. It can also stop and reconnect: the seat's notes and memory stay in the game. A save remembers which seats are Claude's (`<slot>.claude.json` beside the save). While Claude plays, the status line under the top bar says so; what Claude says appears below it.

The first time, Claude Code asks you to trust the project's MCP server. `.claude/settings.json` then allows the `eon` tools without a prompt on every call.

## The tools

| Tool | What it does |
|---|---|
| `wait_for_turn` | Blocks until the seat's turn (in 45 s rounds), then returns the briefing |
| `briefing` | Round, treasury and income, research and Age Up status, every unit with its best options this turn (attacks with exact previews), buildings and what they train, research to start, enemies in sight and what they can reach next turn, remembered enemies, free wheat and gold |
| `map` | ASCII map with coordinate rulers and a legend; explored area or a region |
| `inspect` | One unit (every reachable tile, every attack, conversion and heal with its outcome, build sites, hero powers), building (training and research with costs and reasons) or tile |
| `act` | A batch of orders by intent: `attack u40`, `build MILL at [5,7]`, `toward [30,12]`, `train VILLAGER`… |
| `end_turn` | Ends the turn; `notes` come back next turn, `say` is shown in the game |
| `catalog` | Rules digest, units, buildings, techs, terrain, civs, or one name |

Everything is built from the seat's belief state: Claude sees what a person in its seat could see, and remembers enemy buildings and units it saw.

## Without Godot

Play against the scripted AI from the terminal, with the turns printed:

```
cargo run --release -p aok-claude -- host --players claude,attila:hard --map arabia
# then, in another terminal in the repository root:
claude        # and type /play
```

`host` takes the same `--map`, `--age`, `--victory` and `--options` as `aok-sim play`, plus `--seed`, `--max-rounds` and `--save FILE` (a save the game can load). Players are `claude[:civ]` or an aok-sim seat such as `turtle:hard:mongols`.

**Claude against Claude:** name two Claude seats (`--players claude,claude`, or two Claude seats in the game) and run `/play` in two Claude Code sessions. Each takes a free seat; `AOK_CLAUDE_SEAT=2 claude` picks one.

## A fresh session each turn

```
cargo run --release -p aok-claude -- autoplay [--seat N] [--model M] [--log FILE]
```

`autoplay` waits for the seat's turn, then runs `claude -p` for that one turn and waits again. Each turn starts from a clean context; the turn's notes carry the plan to the next. This keeps the cost per turn flat over a long match, and no tokens are spent while the other players take their turns. If a session stops before `end_turn`, `autoplay` tries once more and then ends the turn itself. The relay it starts refuses every call after `end_turn` (`mcp --one-turn`), so one session plays one turn. `--log FILE` appends each session's `claude -p` JSON result (token usage, cost, tool calls) as one line.

## Settings

- Port: 47474. Set `AOK_CLAUDE_PORT` for both the game and Claude Code to change it.
- The game and the relay must be built from the same source; a version mismatch is reported when Claude connects.
- `cargo test -p aok-claude --test peek -- --ignored --nocapture` prints what Claude reads in an opening position, in a mid-game one (`peek_midgame`, `ROUNDS=40`) and from the catalog: the place to start when tuning the views.
