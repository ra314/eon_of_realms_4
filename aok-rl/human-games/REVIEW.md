# Human games against the RL model: review

Phase 0 of `aok-rl/PLAN-superhuman.md`: the user plays 3 games against the strongest shipped model 1, Claude reviews them.

**Files.** Each game is the game's autosave (`<map>_<date-time>.aok`, the whole action log) and `.rl.json` (which seat the model played). To re-read one:

    cargo build --offline --release -p aok-rl --example replay_dump
    target/release/examples/replay_dump aok-rl/human-games/GAME.aok > GAME.jsonl

`replay_dump` (`aok-rl/examples/replay_dump.rs`) replays the log and writes every command with its events, and both players' state after every turn (age, food, gold, income, techs, score, units and buildings by kind). Not yet added: the model's own value estimate and action probabilities at its decisions (needs the RL env to load an action log).

## Game 1: Germania, 2026-11-23 (`germania_2026-11-23T23-31-46`)

**Settings:** 1v1, Conquest, Dark Age start, fog of war **off**, no optional rules. User: Britons, player 1, moves first. Model: `model1-2002.pt` (Elo 2002 on the legacy benchmark), Franks, player 2.

**Result:** the user won on day 21. The save ends at day 21 with no outcome because the win came mid-turn and the game then only autosaved when a turn passed (fixed in `d51484e`); only the user's final turn is missing. (`germania_2026-11-23T23-29-08` is an earlier start, abandoned on day 4.)

### How it went

| Day | User | Model |
|---|---|---|
| 4 | 4 villagers, mine, 2 mills, farm; income +350 | 2 villagers; income +200 |
| 7 | income +800; militia kill the model's first villager | income +300 |
| 10 | income +1,300; builds a **forward Town Center 4 tiles from the model's**, demolishes the old one | 5 villagers, income +500 |
| 11–17 | one militia camps by the model's Town Center and kills a villager almost every turn; Feudal on day 11; stable, barracks, Men-at-Arms | trains a villager every turn into the camped militia; attacks the forward TC with villagers |
| 15–17 | Men-at-Arms destroy the model's Town Center (day 17) | |
| 17–20 | | one Man-at-Arms left, idle for 3 days next to the user's undefended villagers and 23 farms |

Losses: the model lost **11 villagers and 1 militia**; the user lost 1 villager. Score at day 20: 1,989 to 981.

### The user's view (2026-11-23)

- **Main cause: the model did not push economic development hard enough.** Economy is the key to winning this game. If the enemy rushes while you build you have to pivot, but that is a separate point.
- **Economic buildings are also military assets.** Units standing on them get a defence bonus and heal; they raise the unit cap; and they let you replace lost troops. Building out the economy builds defensive bases at the same time.
- **Claim the far resources.** Resources farther from your spawn are the most contested, so building on them matters, but without over-extending.
- **The model's militia wandered off** into the mountains at the map edge for no clear reason.

Replay check of the last point: militia unit 5 walked west from the Town Center (9, 2) on day 1 and reached the corner, columns 0–1 (mountain), by day 7. It shuffled there until day 17, about 8 tiles from where the user's militia was killing its villagers, and never came back to fight. Possible causes (not yet tested): the exploration part of the score reward paying for visiting tiles, or the survival bonus favouring a safe tile; either way, a unit worth 1 of its 3 early fighters was out of the game.

### Claude's conclusions

Ranked by the user's assessment: economy first.

1. **Too little economy (the main cause; see the user's view).** Day 2: researched Loom and traded food for gold twice, leaving 15 food; day 3 traded back for food. One villager until day 4, two until day 8, against the user's four by day 4. Research came before expansion all game (Loom, Leather Soles, Town Scouts, Wheelbarrow, Advanced Mining, Horse Collar), with 5 farms to the user's 23. The game was lost on economy by day 7 (income 800 vs 300), before any real fighting. It barely built on resources away from its spawn: everything sat within about 6 tiles of its Town Center until a mill and farm 13 tiles out on days 13–14, too late, while the user spread mills, farms and mines across the map and then put a second Town Center at the front.
2. **It feeds villagers to a camped raider.** From day 11 to 17 the user's militia sat by the model's Town Center, and the model trained a villager there every turn (7 in a row), each killed the next turn. It never trained militia, never built a barracks, and never attacked the raider with its own Man-at-Arms. Fog was off: it could see the militia all along. The `threat_to_me` plane carries this, so this is likely a gap in training rather than missing input: the scripted AIs it trained against do not camp next to a Town Center and pick off villagers.
3. **No answer to a forward Town Center.** It attacked the user's new Town Center with villagers (two died) instead of building an army while the TC was undefended.
4. **Passive once lost.** After losing its Town Center, its last Man-at-Arms stood still for three days instead of raiding the user's undefended villagers and farms. This fits the reward: a loss pays −1 + survival bonus × rounds survived, so hiding the last unit to last longer is what the reward asks for. Raiding risks the unit and ends the game sooner.

### What this points to in the plan

- **Economy first.** This is the gap to close. Things to check and try:
  - Measure it: income by day 5, 10 and 15, and the number of resource sites held, for the model, the scripted AIs and the user, on the same maps. If the scripted AIs also build slowly, the model learned it from them (behaviour cloning) and the scripted pool never punished it.
  - Opponents that expand hard: a scripted personality, or a league exploiter, that grabs the far resources and out-produces the model. Losing to it is the training signal that today's pool lacks.
  - Reward: the score's research and exploration parts may pay more per turn than villagers and farms do. A win-probability potential (Phase 1, item 3) would not reward research for its own sake.
  - Input: the network may not know that buildings give defence, healing and unit cap. These are rules, not map features; the unit and building stat planes could carry them (`NETWORK.md`).

- **Phase 1, item 3 (reward):** drop the survival bonus. It pays for hiding when lost (point 4), and draws already net positive.
- **Phase 4 (exploiters), moved earlier:** points 1 and 3 are exploits a human found in one game. An exploiter trained against the model, or the user's positions used as start states (Phase 1, item 4: start from day 10–11 of this game), targets them directly. A scripted "raider" personality that camps by the enemy Town Center would be a cheap first exploiter.
- **Opening (point 2):** check whether the scripted AIs open better than this. If they do, the model has drifted from its cloned start, and the critic or reward is pulling it toward research (score) over villagers.
- **Benchmark gap:** 2002 against the scripted AIs did not predict this. The scripted pool lacks these strategies, so Phase 0's human games are needed, as planned.
