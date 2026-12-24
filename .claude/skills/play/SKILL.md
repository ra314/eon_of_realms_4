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
simply stay where they are, and that is fine. Decide fast: think about a turn for a few lines,
not a few paragraphs. The previews already did the arithmetic; pick from them.

**Avoid failed orders.** A failed order stops the whole batch and costs a call. Before you order a
build or an attack, check that the briefing or `inspect` lists it as possible *this turn*. If a
build site is not listed under a Villager, it is out of reach: send the Villager with `toward`, or
pick a listed site. Several attackers may need the same few tiles next to a target: give the
first attacker a `"from"` tile that leaves a free tile for the next one. Hills cost 3, mountains
4, roads 1, so a unit in rough ground moves only one or two tiles.

## Reading the briefing

- Unit lines: `u12 Knights (10,4) hills 80hp | ATK DEF range move | status`. Under each unit that can
  act: its best options this turn, with the exact battle result, e.g.
  `attack u40 Archers (P1) after moving to (11,4): theirs 100→0 KILLED, yours 100→91`.
- `can reach next turn` under an enemy lists what it could strike on its next turn. Use it to protect
  Villagers and wounded units.
- Coordinates are (x, y); x grows to the right and y grows downward. The map draws your units in
  upper case and enemies in lower case.

## Strategy

**Opening.** If you have no Town Center, found one at once. Look at `map` first: the Villager's
own tile is not always good. Prefer a listed site with high "resources" that sits on plains or
road, with wheat within 2 to 3 tiles. A town ringed by hills and mountains slows every Villager
for the whole game. Accept a site one turn's walk away if it is clearly better.

**Check the four sides before you found a Town Center.** Every town building (Barracks, Stable,
Archery Range, Blacksmith, Market, Church, Siege Workshop, University) must touch a Town Center
on a side, so a Town Center has at most four building slots for the whole game. Read the four
side tiles on the `map`: each should be plains, desert or road. A side on mountain, water or a
chasm is lost, and so is a side on wheat or gold: it can hold only a Mill or Mine, which takes
the slot. Wheat and gold belong 2 to 3 tiles away, not touching. A Town Center with only two
usable sides cannot hold a Barracks, a Stable *and* a Blacksmith or Market, and without those
you run out of techs for Age Up (Feudal needs 7). Reject such a site even if its "resources"
score is higher.

**Plan the town's four slots** as soon as it stands: Barracks first, then Stable or Archery
Range, then Blacksmith and Market (their techs count toward Age Up). If the slots run out,
a second Town Center is the fix: found it early (about round 8 to 10), not when you are
already stuck.

**Food first.** Food runs out first: Villagers, Farms, Mines and military all cost food, and you
start with only 1500. The first income building should be a **Mill**, then **Farms** on all four
of its sides, then Mines. Typical costs (check `inspect` for your civ): Mill about 120f/80g, Farm
about 90f/60g (50 food per turn: it pays back in 2 turns), Mine about 360f/240g (150 gold per
turn). Do not buy food at the 250:100 trade rate except to finish an Age Up or save a key build.

**Unit cap.** The cap is 7 while total income is below 725, then +1 per 125 more. Your starting
Villager, two Militia and four trained Villagers fill it. Once at the cap, a Villager can no
longer be trained, so put every spare resource into income buildings until the cap grows.
Plan for this: by the time you reach 7 units you want about 4 Farms and 2 Mines started.
Balance food and gold: if gold piles up while food runs short, the next build is a Mill or
Farm, not another Mine. Every trade at 250:100 means income was built in the wrong order.
Pick up goats (+100) and ruins with spare units early: in the first ten rounds they are worth
as much as a Farm.

From then on, every turn:

- Train a Villager whenever the cap allows (first move units off the Town Center tile: a unit
  standing on a building's tile stops it training).
- Build income. Mills go on wheat and Farms on the four sides of a Mill; Mines go on gold deposits.
  Each 125 income above 600 raises your unit cap by one: income is your army size. An idle
  Villager is a wasted turn: every Villager should be walking to or placing a building.
- Research something every turn: you have one research slot and it finishes by your next turn.
  Prefer techs of your current age, which count toward Age Up, and income techs. Age Up as soon as
  it is allowed and affordable: a new age unlocks better units and promotes the ones you have.
- More Town Centers (at least 6 tiles from any other) mean more income, more Villagers, more
  build space and a harder elimination. Expand toward free wheat and gold.

**Army.** Barracks, Stable and Archery Range go beside a Town Center. Build a Barracks early
(by about round 5, once the first Farms are up): its units are cheap (Men at Arms about 95f/30g,
Spearmen about 115f/40g), and it is the answer to the early raids every opponent sends. Watch the
enemy's buildings in the briefing: a Stable means cavalry within two turns, so have Spearmen ready.
Keep some combat units home and scout early with a fast unit: unexplored land hides the enemy's
towns. Ruins give random rewards; explore them with units you can spare.

**Match the enemy's army, not just one threat.** Count the enemy's units by type each turn
and keep your army comparable in size: an opponent who out-trains you two to one wins every
exchange regardless of matchups. Spearmen alone lose to Archers and Skirmishers; Archers are
hunted by cavalry (Light Cavalry, Scouts) or Skirmishers, so build a Stable or Archery Range
by the time the enemy has an Archery Range. A mixed enemy needs a mixed answer.

**Archers out-range you.** An Archer (range 3, 4 on hills) can hit any unit within its
`can reach next turn` list without taking a counter. Do not end a turn standing in range of
several Archers with melee units that cannot reach them: two healthy Spearmen can die in one
enemy turn that way. Either kill the Archers this turn, or step back out of their reach and
let them come to you.

**Villagers are not soldiers.** Use them to finish an enemy that will die from the hit, or to hit
buildings that do not counter. Otherwise keep them building: a Villager that fights loses HP and
the turn it could have spent placing a Farm, and a Farm is worth more than a few points of damage.

**Fighting.**

- Damage scales with the striker's HP. Strike with healthy units, finish wounded enemies, pull your
  wounded back, and merge two damaged units of one kind.
- Trust the previews. Prefer attacks that KILL or take no counter, and avoid any that say DIES unless
  the trade is worth it.
- Commit to kills. Chip damage that leaves an enemy alive is mostly wasted: the wounded enemy
  retreats or strikes back. Before attacking, add up this turn's previews from every unit that can
  reach the target; if together they kill it, attack in the order that does (strongest first, so
  later strikers face a weaker counter). If they cannot, hit a building that does not counter, or
  hold good ground instead.
- A wounded unit next to a healthy enemy dies on the enemy's turn. After your attacks, check the
  `can reach next turn` lines: pull units under about 40 HP out of reach or onto a building.
  Do this a turn early: a unit deep in rough ground or enemy land may need two turns to get home.
  Veterans (ribbons) are worth more than a few points of damage to a building; do not leave one
  alone in enemy territory.
- Terrain DEF (hills, forest and fords +20%, mountains and bridges +40%) protects a unit only when it
  is attacked on the enemy's turn. End your turn on good ground, out of reach of what threatens you.
- Matchups: cavalry beats infantry and ranged; Spearmen and Pikemen (+83% against cavalry, and they
  strike first) beat cavalry, and Camels beat Knights; infantry and siege beat buildings; ranged and
  cavalry are poor against buildings. Knights and other Plains Charge units hit +33% harder against
  units standing on plains, so do not wait for them there.
- Use your hero. Its powers depend on the units around it (`inspect` the hero), and a fallen hero
  can be retrained at a Church.
- In every victory mode the match is won by the last team with a working Town Center or a Villager (the briefing says if
  the match uses the older rule: no units, Town Centers or Castles). Destroying a Town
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
