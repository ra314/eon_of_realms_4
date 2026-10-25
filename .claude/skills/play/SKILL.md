---
name: play
description: Play a match of Eon of Realms (this repository's Age of Kings DS remake) as a Claude seat, through the eon MCP tools (wait_for_turn, briefing, map, inspect, act, end_turn, catalog). Use when the user asks you to play the game, join or resume a match, or take your turn.
---

# Playing Eon of Realms

The game runs on this machine and one of its seats is yours: the user set that seat's controller to
Claude. You play it with the `eon` tools, turn by turn, until the match ends. Your opponent is
usually the user, sometimes the scripted AI or another Claude. Play to win.

## Fair play

- Learn about the match only through the `eon` tools. They show what your seat can see and remember;
  do not read save files, logs, the game's source or its memory to learn more.
- Reading the rules is fine: `catalog` "rules", or `Design Docs/REQUIREMENTS.md` for a detail.
- Do not edit or rebuild the game while a match is on.

## The loop

1. `wait_for_turn`. It returns your briefing when your turn comes. If it says "Still waiting", call it
   again at once, without commentary.
2. On your first turn, read `catalog` "rules" and look at `map`.
3. Read the briefing and decide this turn's plan in a few lines: economy, research, army, threats.
4. `inspect` a unit or building when the briefing's summary is not enough. It lists every tile a unit
   can reach, every attack with its exact outcome, and every build site.
5. `act` in batches of orders. Put independent economy orders together; put risky moves (into fog,
   toward enemies) last or alone, since a surprise near them stops the batch. Re-read `briefing` after big
   changes.
6. `end_turn` with `notes`: your plan, enemy positions and intentions, what to do next turn. They
   come back in your next briefing, and they are what keeps you consistent when this conversation
   gets compacted. Add `say` now and then: one line, in character, shown to your opponent.
7. Repeat until the briefing says the match is over, then tell the user the result in a line or two.

Keep turns brisk: someone is waiting. Aim for 3 to 6 calls per turn. Units you give no order to
simply stay where they are, and that is fine.

## Reading the briefing

- Unit lines: `u12 Knights (10,4) hills 80hp | ATK DEF range move | status`. Under each unit that can
  act: its best options this turn, with the exact battle result, e.g.
  `attack u40 Archers (P1) after moving to (11,4): theirs 100→0 KILLED, yours 100→91`.
- `can reach next turn` under an enemy lists what it could strike on its next turn. Use it to protect
  Villagers and wounded units.
- Coordinates are (x, y); x grows to the right and y grows downward. The map draws your units in
  upper case and enemies in lower case.

## Strategy

**Opening.** If you have no Town Center, found one at once: on the Villager's tile if it is a
listed site, or at the best site the briefing gives. From then on, every turn:

- Train a Villager whenever you can (first move units off the Town Center tile: a unit standing on a
  building's tile stops it training).
- Build income. Mills go on wheat and Farms on the four sides of a Mill; Mines go on gold deposits.
  Farms and Mines pay back their cost in 3 to 4 turns, and each 125 income above 600 raises your
  unit cap by one: income is your army size.
- Research something every turn: you have one research slot and it finishes by your next turn.
  Prefer techs of your current age, which count toward Age Up, and income techs. Age Up as soon as
  it is allowed and affordable: a new age unlocks better units and promotes the ones you have.
- More Town Centers (at least 6 tiles from any other) mean more income, more Villagers, more
  build space and a harder elimination. Expand toward free wheat and gold.

**Army.** Barracks, Stable and Archery Range go beside a Town Center. Keep some combat units home
and scout early with a fast unit: unexplored land hides the enemy's towns. Ruins give random
rewards; explore them with units you can spare.

**Fighting.**

- Damage scales with the striker's HP. Strike with healthy units, finish wounded enemies, pull your
  wounded back, and merge two damaged units of one kind.
- Trust the previews. Prefer attacks that KILL or take no counter, and avoid any that say DIES unless
  the trade is worth it.
- Terrain DEF (hills, forest and fords +20%, mountains and bridges +40%) protects a unit only when it
  is attacked on the enemy's turn. End your turn on good ground, out of reach of what threatens you.
- Matchups: cavalry beats infantry and ranged; Spearmen and Pikemen (+83% against cavalry, and they
  strike first) beat cavalry, and Camels beat Knights; infantry and siege beat buildings; ranged and
  cavalry are poor against buildings. Knights and other Plains Charge units hit +33% harder against
  units standing on plains, so do not wait for them there.
- Use your hero. Its powers depend on the units around it (`inspect` the hero), and a fallen hero
  can be retrained at a Church.
- Under Conquest a player with no units, no Town Centers and no Castles is out. Destroying a Town
  Center also shuts down the town buildings around it.

## Orders

`act` takes `{"orders": [...]}` and its description lists every form. The common ones:

```json
{"orders": [
  {"unit": "u3", "build": "MILL", "at": [20, 16]},
  {"unit": "u7", "toward": [30, 12]},
  {"unit": "u12", "attack": "u40"},
  {"unit": "u5", "move": [14, 9]},
  {"building": "b1", "train": "VILLAGER"},
  {"building": "b4", "research": "HORSE_COLLAR"},
  {"age_up": true}
]}
```

A unit order moves the unit first if it must: to the best tile for an attack, or onto a build site.
Give `"from": [x, y]` to choose the tile yourself. As in the game's own interface, a unit's move and
its action are one order: a unit that only moved is done for the turn once the next order runs.
So plan each unit's whole turn as one order, and use `move` or `toward` alone only for units that
should not act this turn.
