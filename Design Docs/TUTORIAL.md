# Age of Empires: The Age of Kings — PC Clone
## Tutorial Design
**Version:** 1.1 | **Status:** Proposed; not implemented

**Companion documents:** `REQUIREMENTS.md`, `ARCHITECTURE.md` (§22 Campaign System)

---

## Table of Contents

1. [Goals & Scope](#1-goals--scope)
2. [Principles](#2-principles)
3. [Structure](#3-structure)
4. [The Advisor](#4-the-advisor)
5. [Lessons](#5-lessons)
6. [Advisor Tips in Ordinary Games](#6-advisor-tips-in-ordinary-games)
7. [Technical Design](#7-technical-design)
8. [Testing](#8-testing)
9. [Implementation Order](#9-implementation-order)
10. [Open Questions](#10-open-questions)

---

## 1. Goals & Scope

Teach every mechanic of the base game, quickly enough that a new player finishes the core lessons in about half an hour and a strategy veteran in about ten minutes. Afterwards the player can win a freeplay match against an Easy AI.

**Taught:** camera and controls, moving, terrain, Blackmap and Fog of War, pickups and Ruins, combat and the battle preview, unit types and counters, ribbons, heroes and hero powers, Town Centers, construction, income, trading, town buildings, training, the unit cap, repair and demolish, research, advancing an age, the Market and hiring, Towers, Monks, relics, conversion, merging, siege, Castles, capturing towns and Farms, and the victory conditions.

**Not taught** (found in the setup menu and the Great Library):

- The garrison bonus (REQUIREMENTS.md §18 #17) and the naval mode (§17).
- The other optional rules: building attacks, Town Center walls, Joan's conversion, the wrapping map, bonus units. They are off in every lesson.
- Hotseat, online play, Claude seats, saves and replays.

The tutorial is not a remake of the original's tutorial campaign. It borrows its setting (Joan of Arc, the Franks) and nothing else. Text describes this game's rules.

---

## 2. Principles

- **Learn by doing.** Every lesson is a real match on the real engine. The player issues every command.
- **Concise.** One line per advisor box, about 20 words at most. Details go behind **More**, never in the main line.
- **Skippable at every level.** A single key skips a line, a button skips a lesson's dialogue, and veterans can skip whole lessons (§3.2). No dialogue ever blocks play.
- **Soft guidance, no locks.** The frontend never decides what is legal (ARCHITECTURE.md §13.1), and the tutorial does not either. It points at the next step; it never hides or disables an action.
- **One idea per step.** Each step introduces one control or rule and gives the player something to do with it.
- **Deterministic.** Fixed seeds, fixed starts and scripted opponents, so every player sees the same lesson and each lesson can be tested headlessly (§8).
- **Data, not code.** Lessons are missions in the campaign format (ARCHITECTURE.md §22). Changing a lesson is a data edit.

---

## 3. Structure

### 3.1 Lessons

| # | Lesson | Teaches | Age | Days | Wins when |
|---|--------|---------|-----|------|-----------|
| 1 | The Road to Chinon | Camera, select, move, undo, confirm, Tab, End Day, terrain costs, Blackmap, Fog of War, high ground, Goats, Coins, Ruins | Dark | 3 | Joan reaches Chinon |
| 2 | Bandits | Attacking, battle preview, counterattacks, damage scaling with HP, ranged attacks, terrain defense, unit counters, the hero, ribbons | Feudal | 3–4 | Every bandit is defeated |
| 3 | A Town | Villagers, Town Center placement, construction, Mill, Farms, Mine, income, trading | Dark | 4 | TC, Mill, 2 Farms and Mine built |
| 4 | Call to Arms | Town buildings, training, newly trained units, Villagers, the unit cap, a raid, repair, demolish | Dark | 5 | Raiders defeated |
| 5 | A New Age | Research, cancelling, Age Up, promotion, Feudal buildings, Market trade and hiring, Towers | Dark → Feudal | 5 | Feudal Age and a Feudal building |
| 6 | Faith *(advanced)* | Hero powers, Monks (heal, convert), relics, merging | Castle | 4–5 | Relic in the Church, patrol defeated |
| 7 | Siege *(advanced)* | Siege units, Tower defense, Castles and unique units, destroying a TC, white flags, capturing a town and Farms | Castle | 5–6 | Enemy town captured |
| 8 | First Match | Everything, on High Pass against Easy Turtle, with a milestone checklist; victory conditions | Dark | 30+ | Conquest |

Lessons 1–5 are the core. All lessons are open from the start; ticks show which are done. The Tutorial screen suggests the next one.

### 3.2 Paths through the tutorial

On first opening the Tutorial screen, one question:

> **Have you played turn-based strategy games before?** · **New to them** · **Yes, show me what's different**

- **New to them:** full lessons, advisor on.
- **Yes:** the advisor runs in **brief mode** (§4.3) and the screen leads with **Rules at a glance**: one page, under a minute to read, of what this game does differently from most of the genre:
  - One move and then one action per unit per day; a moved unit cannot act after selecting another.
  - Melee attacks need a side-by-side enemy; diagonals don't count. Attackers strike first; damage scales with the striker's health.
  - Income arrives at the start of your day, from buildings only; damaged buildings earn less.
  - Buildings take a day to build, and the Villager must stay on the site.
  - Town buildings go beside a Town Center; Towers on its corners.
  - One research a day, finished next morning; Age Up uses it.
  - The unit cap grows with income.
  - New units arrive at half health and act next day.

  Each line links to the lesson that covers it. A veteran can read this, play lesson 8, and use advisor tips (§6) for the rest.

The answer can be changed on the Tutorial screen at any time.

### 3.3 Menu and lesson end

- The main menu gains **Tutorial** above **New Game**. The first launch shows a dismissible banner: *"New here? Try the tutorial."*
- Each lesson opens with a card: its title, one line on what it teaches, its objectives, and **Start** / **Start without advisor**.
- **Win:** objectives ticked, then **Next** / **Replay** / **Menu**.
- **Lose** (Joan dies, or a lesson can no longer be won): one line on why, then **Retry** / **Retry from this morning** (the day's auto-save, ARCHITECTURE.md §10.2) / **Menu**.

---

## 4. The Advisor

### 4.1 Box

One advisor, Joan's captain, in a small panel at the bottom left of the map. It never covers the side panel or the top bar, and the map stays usable while it is open.

```
┌───────────────────────────────────────────────────┐
│ [portrait] Move next to an enemy to attack.       │
│            Diagonals don't count.  [More] [▸] [»] │
└───────────────────────────────────────────────────┘
```

- **▸** (or Space, Enter, or a click on the box) shows the next line.
- **More** appears only when a step has detail. The detail is one to three lines, read on demand.
- **»** (or Shift+Space) skips the rest of the lesson's dialogue. Objectives and coach marks stay, so the lesson becomes a plain checklist.
- **×** hides the box until the next step.
- Completing a step's task skips its remaining lines. Doing something before being asked skips that step silently.
- Every line seen is kept in the game menu's **Help** list.

### 4.2 Coach marks

A step can point at tiles (a pulsing outline, with an edge arrow when off screen) or at a HUD control (an outline around a button or panel). The camera pans to a tile mark once when the step starts. Marks clear when the step completes.

### 4.3 Brief mode

For veterans (§3.2) and anyone who toggles it in the game menu: steps marked *basic* are dropped (camera, selection, End Day and other genre conventions), and the rest show their line only, without waiting for the task. A lesson in brief mode is mostly its objective list with a line where this game's rules are unusual.

### 4.4 Steps

A lesson script is a list of steps. Each has a trigger that starts it, one or two lines, optional **More** lines, optional coach marks, and an optional condition that completes it. Some steps are *reactive*: they fire once, whenever their trigger is seen (the first time a unit is damaged, the unit cap is reached). If a step's task is slow to come, the advisor repeats its hint once in other words. Ending the day is never blocked.

---

## 5. Lessons

Lines in quotes are the advisor's text, final or near-final. Steps marked *(basic)* are dropped in brief mode. Maps are hand-made, at most 24 × 16, in `Maps/tutorial/` (§7.4). Opponents are scripted (§7.2): units *Hold* (never act, but counterattack), *Guard* (attack what is in range without moving) or *Advance* (walk to a target and attack what they meet).

### Lesson 1 — The Road to Chinon

**Map** (24 × 12): a road from Joan's camp in the west to Chinon in the east. Forest and a hill north of the road, swamp and a river with a ford to the south. A Goat and Coins one tile off the road; a Ruin on the hill.

**Setup:** Franks, Dark Age; Joan and 2 Militia. Blackmap and Fog of War on. Chinon is a Castle owned by a **dormant allied player** on the player's team (§7.1). A dormant enemy has one Militia far behind the river, out of reach; it keeps the match from ending and hints at lesson 2. The mission seed makes the Ruin give gold.

**Objectives:** Bring Joan next to Chinon. Joan must survive. *Bonus:* collect the Goat, the Coins and the Ruin.

**Steps:**

1. *(basic)* "Pan with WASD or the arrow keys, or drag with the right mouse button. Zoom with the wheel." Until: camera moved.
2. *(basic)* Mark Joan. "Click Joan. Blue tiles show where she can move." Until: Joan selected.
3. *(basic)* "Click a blue tile to move." Until: Joan moved.
4. "Undo Move takes it back. Confirm, or selecting another unit, makes it final." Until: a move confirmed.
5. "Each unit gets one move and one action a day. Grey units are done." *More:* "A unit can act only where its move ends, or instead of moving."
6. Mark a forest tile. "Roads cost 1 move point, plains 2, forest and hills 3. Hover a tile to see its stats." *More:* "Terrain also changes defense, sight and archers' range."
7. *(basic)* "Tab selects the next unit that can still act." 
8. *(basic)* Mark **End Day**. "End Day when you're done. The enemy moves, then a new day starts." Until: day 2.
9. Day 2. "Black is unexplored. Grey haze is Fog of War: you see the land, but not the units on it."
10. Mark the hill. "Hills add sight. Mountains add more." Until: a unit on the hill.
11. *Reactive, first pickup in sight:* "Stop on a Goat for 100 food, on Coins for 100 gold."
12. *Reactive, Ruin in sight:* "Ruins hold a random reward, or a surprise. Stop a unit on one to explore it."
13. *Reactive, unit selected beside the river:* "Rivers are crossed only at fords and bridges."
14. Win: "Chinon. Well ridden."

### Lesson 2 — Bandits

**Map** (20 × 14): a valley road. Bandit Militia on the forest edge north of the road, a bandit Archer on a hill, 2 bandit Scout Cavalry on the plains south, a bandit Barracks at the east end.

**Setup:** Franks, Feudal Age. Joan, 2 Men-at-Arms, 2 Archers, 1 Spearman, 1 Scout Cavalry. Fog of War on, no Blackmap. Bandits: Militia and Archer *Guard*; Scout Cavalry *Advance* on the player's Archers from day 2.

**Objectives:** Defeat every bandit. Joan must survive. *Bonus:* destroy the Barracks; lose no units.

**Steps:**

1. Mark a Man-at-Arms and its target. "Move next to an enemy: it turns red. Diagonals don't count." Until: preview opened.
2. Mark the preview. "The preview shows both units' health after the fight. Check it before every attack." *More:* "It counts terrain, technology, abilities and ribbons. Cancelling costs nothing." Until: attack done.
3. "The attacker strikes first, then the defender strikes back."
4. "Units hit as hard as their health allows. A wounded enemy is a weak one."
5. Mark an Archer. "Archers shoot from 2 or 3 tiles. Melee units can't strike back from there." Until: a ranged attack.
6. *Reactive, preview against a unit on forest or hills:* "Forest and hills give defenders +20% defense. Archers on hills get +1 range."
7. *Reactive, first own unit attacked:* Mark the message log. "The log lists attacks on your units during the enemy's turn."
8. Day 2, Scout Cavalry advance. "Cavalry beat archers and infantry. Spearmen beat cavalry, and strike first against them." *More:* "Infantry are good against buildings and siege. Each unit's abilities are in the side panel."
9. *Reactive, Joan selected:* "Joan is your hero: strong, but if she falls, the lesson is lost."
10. *Reactive, first ribbon:* "Three battles earn a ribbon: +15% attack and defense. Up to three."
11. *Reactive, Barracks in sight:* "Swordsmen wreck buildings; archers and cavalry barely scratch them."

### Lesson 3 — A Town

**Map** (22 × 16): open plains for a Town Center (marked), Wheat 3 tiles west with plains around it, gold on a hill 4 tiles north-east.

**Setup:** Franks, Dark Age; 3 Villagers and Joan; 1500 food, 1000 gold. That buys a TC (600/400), Mill (120/80), 2 Farms (180/120) and a Mine (360/240), with 240/160 left for one trade. A dormant enemy far east, behind mountains.

**Objectives:** Build a Town Center. Build a Mill and 2 Farms. Build a Mine. *Bonus:* earn 175 food and 175 gold a day.

**Steps:**

1. Mark a Villager and the site. "Villagers build. Start with a Town Center: move a Villager to the marked spot, then choose it under Build." *More:* "Not on Mountains, Wheat or gold, and at least 6 tiles from any other Town Center." Until: TC placed.
2. "Buildings take a day. The Villager must stay on the site until morning." Until: day 2.
3. *Reactive, a site unfinished at day start because its Villager left:* "Move a Villager back on and choose Finish Building."
4. Mark the Wheat and the gold. "A Mill goes on Wheat, a Mine on gold." Until: both placed.
5. Day 3. Mark the plains beside the Mill. "Farms go on plains next to a Mill." Until: 2 Farms placed.
6. First income. Mark the treasury and the log's income line. "Income arrives each morning: Mines give gold, Mills and Farms food, the Town Center a little of both."
7. Mark **Trade**. "Short of one resource? Trade 250 of one for 100 of the other. A Market gives a better rate."
8. *Reactive, a Build entry unavailable:* the engine's reason is already shown as a toast; the advisor adds nothing unless it is a rule not yet taught.

### Lesson 4 — Call to Arms

**Map:** lesson 3's town, already built, with open tiles beside the TC. Raiders enter from a forest track in the north-east.

**Setup:** Franks, Dark Age. TC, Mill, 2 Farms, Mine; 2 Villagers, Joan, 1 Militia (5 units; cap 7). 900 food, 700 gold. Raiders: 2 Militia and 1 Scout Cavalry spawn on day 3, or the morning after the first unit is trained if later; they *Advance* on the nearest Farm, then the Mill.

**Objectives:** Build a Barracks. Train 2 Militia. Defeat the raiders. *Bonus:* lose no buildings; train a Villager.

**Steps:**

1. Mark the four tiles beside the TC. "Barracks and Stables go right beside a Town Center: north, south, east or west." Until: Barracks placed.
2. Day 2. "Select the Barracks to train. Units cost food and gold." Until: a unit trained.
3. "New units arrive at half health and act next day. Move them off so the building can train again."
4. *Reactive, training blocked by a unit on the building:* "Move the unit off the Barracks to train."
5. *Reactive, cap reached:* Mark the top bar's Units count. "That's your unit cap. It rises with income." *More:* "7 units below 725 food and gold a day, then +1 for every 125 more."
6. Day 3 or with the cap step. "The Town Center trains Villagers."
7. Raiders spawn. Mark their entry. "Raiders, heading for the Farms."
8. *Reactive, first own building damaged:* "Damaged buildings earn less."
9. After the raid. Mark a Villager and the damaged building. "Stand a Villager on it and choose Repair. It costs part of the building's price." *More:* "Demolish removes your own building and refunds a little."

### Lesson 5 — A New Age

**Map:** lesson 4's town with a Barracks.

**Setup:** Franks, Dark Age. TC, Barracks, Mill, 3 Farms, Mine; 2 Villagers, Joan, 2 Militia. 800 food, 1100 gold: three Dark techs (150/450) and Age Up (500/500), with a day's income needed on top for a Feudal building.

**Objectives:** Reach the Feudal Age. Build an Archery Range, Blacksmith or Market. *Bonus:* Feudal Age by day 5.

**Steps:**

1. Mark the TC's research list. "Buildings offer research. Pick one." Until: research started.
2. Mark the top bar's research line. "One research at a time. It finishes next morning."
3. "Changed your mind? Cancel today for a full refund."
4. Next morning. "Loom is done: Villagers have more defense now."
5. Mark **Age Up**. "Advancing needs three Dark Age technologies, 500 food and 500 gold." *More:* "Feudal to Castle needs seven Feudal technologies and 1000 of each; Castle to Imperial, eleven and 1500." Until: 3 techs done.
6. "Age Up takes the day's research slot, and finishes next morning." Until: Age Up chosen.
7. Feudal Age. Mark a promoted unit. "Units upgrade with the age: Militia are now Men-at-Arms. New buildings are open." Until: a Feudal building placed.
8. *Reactive, Market completed:* "The Market trades at a better rate and hires units: three new offers each day, at +50 gold."
9. *Reactive, Tower in the Build list:* "Towers go on a Town Center's corners. Each gives the town buildings beside it +25% defense."

### Lesson 6 — Faith *(advanced)*

**Map** (20 × 14): a village with a Church; a relic in a swamp to the south-east; an English patrol between.

**Setup:** Franks, Castle Age. TC, Church; Joan, 2 Monks, 2 Longswordsmen at 45 and 40 HP side by side, 2 Archers, 1 Knight. English: 2 Longswordsmen and 1 Knight *Guard*; 1 Crossbowman *Advances* on day 2. The seed makes the solution's conversion succeed (§8).

**Objectives:** Put the relic in the Church. Defeat the patrol. Joan must survive. *Bonus:* convert an enemy.

**Steps:**

1. Mark Joan's Hero Powers. "Heroes have powers: one a day, in place of attacking. Some need the right moment." *More:* "Inspiration: +20 HP to Joan and her neighbours. Divine Purpose: +5 HP to all your units. Weakened Resolve: −25 HP to enemies around her."
2. Mark the two Longswordsmen. "Two damaged units of the same kind can merge. Health adds up, to 100." Until: merged.
3. "Monks heal a unit beside them by 20 a day." Until: a heal.
4. Patrol in range. "Monks can also convert enemies within 2 tiles. It's a gamble; heroes and Monks can't be converted."
5. *Reactive, a failed conversion:* "No luck. Try again tomorrow, from closer if you can."
6. Relic in sight. "Only Monks carry relics. Stand on it, Capture Relic, then Donate Relic at your Church." Until: delivered.
7. Next morning. "A relic in a Church brings in 200 gold a day."

### Lesson 7 — Siege *(advanced)*

**Map** (24 × 16): the player's camp in the west; an English town in the east: TC, Barracks, Stable, a Tower on one corner, Mill with 3 Farms, a garrison.

**Setup:** Franks, Castle Age. Player: Castle, Joan, 2 Battering Rams, 1 Scorpion, 3 Longswordsmen, 2 Crossbowmen, 2 Villagers; 1500 food, 1500 gold. English: 2 Longswordsmen, 1 Pikeman, 1 Crossbowman *Guard*.

**Objectives:** Capture the English town. Joan must survive. *Bonus:* capture the Farms.

**Steps:**

1. Mark the Castle. "Castles train your civilization's unique unit. You can have one per Town Center." *More:* "The Franks' is the Throwing Axeman."
2. "Rams hit only buildings, Scorpions only units. Many siege units can't attack after moving."
3. "Clear the defenders before they reach your Rams."
4. *Reactive, preview against a building beside the Tower:* "The Tower gives its neighbours +25% defense. Take it down first."
5. TC destroyed. Mark the white flag. "With the Town Center gone, the town has stopped working. Build your own Town Center on the flag and the town is yours." *More:* "Enemy units on captured buildings are lost." Until: TC built on the flag.
6. "Farms work the same way: destroy the Mill, build yours on the Wheat."

### Lesson 8 — First Match

**Map:** **High Pass** (`Maps/high_pass.txt`, 18 × 18, from the original game): two starts in opposite corners, grassy fields, and a range of highlands between them crossed by one central road. Small enough to find the enemy in a few days, with a single obvious front.

**Setup:** standard freeplay start (Villager, Joan, Militia; 1500 food, 1500 gold), player in the north-west start. Conquest; heroes, civ specials, random events, Blackmap and Fog of War on. Opponent: **AI Easy, Turtle**, no cheats. This is a freeplay match in all but the advisor, so the map file is unchanged; the lesson only fixes the seat and the seed.

**Milestones** (a collapsible checklist under the top bar; ticked as met, never required): Town Center by day 2 · Mill and Mine · Barracks · three Dark Age technologies · Feudal Age · find the enemy town · defeat the enemy.

**Steps:**

1. "Defeat the enemy: they're out when they have no units, Town Centers or Castles. The checklist shows a good opening." *More:* "Other games can be won by keeping a Wonder standing for 15 days, or by score at a time limit. Each civilization has its own hero, unique unit and bonuses: see the Library."
2. After that, advisor tips (§6) only, plus a line at each milestone.

---

## 6. Advisor Tips in Ordinary Games

Outside the tutorial the advisor explains a topic the first time it comes up, in one line. Rarer mechanics are taught here instead of in a lesson.

- Setup-menu checkbox **Advisor tips**: on until the player finishes lesson 5 or turns it off. Human seats only; never during an AI or Claude turn; at most one per player action.
- Each tip shows once per profile. **Don't show tips** in the box turns them off. Seen tips are in the game menu's **Help** list.

| Trigger | Tip |
|---------|-----|
| Day 1, no Town Center | "Build a Town Center first: no income without one." |
| 3 days without research while one is affordable | "One research a day; unused days are lost." |
| Age Up available | "You can advance an age: select a Town Center." |
| `UnitCapWarning` | "Unit cap reached. More income raises it." |
| First Ruin explored | "Ruins give a random reward or surprise." |
| First random event | "Random events change a day's income or more. This one: …" |
| First relic in sight | "Only Monks can carry relics, to a Church for 200 gold a day." |
| First white flag in sight | "A fallen town. Build a Town Center on the flag to take it." |
| First Mill flag in sight | "Build a Mill on the Wheat to take these Farms." |
| First own building damaged | "Damaged buildings earn less. Villagers can repair them." |
| First merge offered | "Two damaged units of the same kind can merge." |
| Own hero killed in freeplay | "A Church can retrain your hero in the Castle Age." |
| Castle Age reached | "Castles train unique units, one Castle per Town Center." |
| Imperial Age in a Wonder game | "A Wonder standing 15 days wins the game." |

---

## 7. Technical Design

The tutorial is the first user of the campaign system (ARCHITECTURE.md §22), designed but not built. It needs the parts below. No game rule changes.

### 7.1 Missions and objectives (engine)

- **`MissionConfig`** (§22.1), plus:
  - `allies`: players on the human's team with their own controller (lesson 1's Chinon is a `Dormant` ally owning one Castle). Allies already exist in freeplay (`PlayerConfig.team`); missions just place them.
  - `options`: the `MatchConfig` flags the mission fixes (heroes, civ specials, random events, Blackmap, Fog of War). Optional rules are always off.
  - `seed`: the game PRNG seed.
  - `map_id`: any map in `Maps/` or `Maps/tutorial/`. Lesson 8 uses `high_pass`.
- **Objectives** (§22.2) evaluated after each mutation, with `ObjectiveStateChanged` and `MatchOver`. Additions:
  - `ReachArea { area: Vec<TilePos>, unit: UnitFilter }`, with `UnitFilter = Hero | Kind(UnitKind) | Any`.
  - `UnitSurvives { unit: UnitFilter }`: a failure objective; when it stops holding, the mission is lost.
  - `BuildBuilding { kind, count }`: `count` added; counts completed buildings.
  - `IncomeAtLeast { food, gold }`: current per-day income (the unit cap's figure, REQUIREMENTS.md §5.7).
  - `ConvertUnit { count }`, from a new per-player `conversions` counter.
- **Match end in missions:** a mission ends only when all primary objectives hold (win) or a `UnitSurvives` fails (loss). Elimination still marks players defeated, but "one team left" does not end it. Lesson 8 is a freeplay match and ends normally.

### 7.2 Scripted opponents (engine)

```rust
pub enum AiConfig {
    Full     { personality: AiPersonality, difficulty: Difficulty, cheats: AiCheats },
    Scripted { groups: Vec<ScriptedGroup> },  // units in no group hold
    Dormant,                                    // ends its turn at once
}

pub struct ScriptedGroup {
    pub units:      Vec<TilePos>,  // by starting tile, or the spawn that made them
    pub behaviour:  Behaviour,
    pub from_round: u32,           // holds until then
}

pub enum Behaviour { Hold, Guard, Advance { to: Vec<TilePos> } }
```

`Guard` and `Advance` pick targets with the existing tactics scorer (`ai/tactics.rs`) restricted to the group. Their commands go through `apply_command`.

**Spawns:** `MissionConfig.spawns: Vec<Spawn { when, player, units: Vec<(UnitKind, TilePos)>, behaviour }>`, with `when = RoundStart(u32) | ObjectiveMet(ObjectiveId) | All(..) | Any(..)`. Applied by the turn system at the spawning player's turn start (one mutation path, ARCHITECTURE.md §6.3), so saves and replays hold. Units spawn at 100 HP on the nearest free tile.

### 7.3 Lesson scripts (data, run by the frontend)

The dialog file of §22.3 becomes a lesson script, one per mission, in `aok-engine/data/missions/tutorial/NN_name.script.ron`:

```rust
pub struct Step {
    pub id:     String,
    pub when:   Trigger,             // main steps default to "after the previous step"
    pub line:   String,              // one line, ≤ ~20 words
    pub more:   Vec<String>,         // optional detail, ≤ 3 lines
    pub marks:  Vec<Mark>,           // Tiles(Vec<TilePos>) | Control(ControlId) | Action(command type, kind)
    pub until:  Option<Trigger>,
    pub nudge:  Option<String>,      // said once if `until` is slow
    pub basic:  bool,                // dropped in brief mode (§4.3)
    pub reactive: bool,              // fires once, whenever `when` is seen
}

pub enum Trigger {
    // engine events and the view
    MatchStart, RoundStart(u32), ObjectiveMet(ObjectiveId), AgeReached(Age),
    UnitKilled { owner: PlayerRole }, BuildingDamaged { owner: PlayerRole },
    ResearchStarted, ResearchDone, Message(MessageKindName), InSight(SightTarget),
    // the frontend
    CameraMoved, Selected(SelectFilter), PreviewOpened, Submitted(CommandType),
    ActionOffered(ActionKind), ActionRefused(CommandType), EndDayPressed,
    All(Vec<Trigger>), Any(Vec<Trigger>),
}
```

- The engine never reads scripts. `aok-gdext` loads one and serves it as JSON (`get_lesson_script(mission_id)`).
- The frontend matches every trigger: it already receives every `GameEvent` and the view. This replaces §22.3's "aok-gdext matches triggers".
- Script progress is kept beside the save (`<slot>.tutorial.json`, like the Claude seats file in `session.gd`), so retrying from the morning resumes at that morning's step.
- The tips of §6 are a built-in script run in ordinary games.

### 7.4 Maps

Lesson maps 1–7 are ordinary map files (ARCHITECTURE.md §23.1) in `Maps/tutorial/`, outside the freeplay list (`Session.list_maps()` reads only `Maps/`). `tests/maps.rs` also loads `Maps/tutorial/`. Lesson 8 uses `Maps/high_pass.txt` as is.

### 7.5 Frontend

| File | What |
|------|------|
| `frontend/tutorial/tutorial_menu.gd` | Lesson list, ticks, the genre question, Rules at a glance (§3). |
| `frontend/tutorial/advisor.gd` | Advisor box: next, More, skip dialogue, hide, Help list, brief mode (§4). |
| `frontend/tutorial/coach.gd` | Tile marks (drawn in `board.gd`'s overlay pass), HUD control marks, edge arrows. |
| `frontend/tutorial/director.gd` | Runs a script: matches triggers, advances steps, nudges, saves progress; runs tips in ordinary games. |
| `frontend/session.gd` | `start_mission(id)`; profile load and save. |
| `frontend/game/game.gd`, `hud.gd` | Signals the director listens for (`camera_moved`, `selected`, `preview_opened`, `submitted`, `end_day_pressed`, `action_refused`); HUD controls registered by id; objectives panel; mission result cards. No tutorial logic. |
| `frontend/menu/menu.gd` | Tutorial button, first-launch banner, Advisor tips checkbox. |

**Profile** (`user://profile.json`, the first form of ARCHITECTURE.md §22.4's `PlayerProfile`): `{ "tutorial": { "completed": [...], "veteran": false, "brief": false, "tips_enabled": true, "tips_seen": [...] } }`.

All advisor text lives in the script files, not in GDScript.

---

## 8. Testing

- **Solutions** (`aok-engine/tests/tutorial.rs`): each lesson 1–7 has a command list that wins it (`NN_name.solution.ron`). The test plays it, with the scripted sides playing through their controllers, and asserts the win by the expected day and the bonus objectives the solution aims for. A rule change that breaks a lesson fails here.
- **No dead ends:** the random-play harness (`tests/random_play.rs`) plays each lesson 200 times for 15 days and asserts each game is won, lost by `UnitSurvives`, or still winnable (enough resources or income for the remaining objectives; enemies reachable).
- **Script checks:** every trigger, mark and objective reference exists; every tile mark is on the map; every line is at most 25 words and every **More** at most 3 lines.
- **Autoplay:** `godot --path . -- --autoplay --mission=tutorial/01_road --shot=out.png` plays a solution through the UI (`frontend/dev/autoplay.gd`) for screenshots.
- **Playtests:** a new player finishes lessons 1–5 in about 30 minutes, a veteran in brief mode in about 10.

---

## 9. Implementation Order

1. Engine: `MissionConfig`, objectives (§7.1), mission match end, `Dormant` and `Scripted` controllers, spawns; tests with a toy mission.
2. aok-gdext: `new_mission`, `get_lesson_script`, objective state in the view.
3. Frontend: director, advisor box, coach marks, objectives panel, result cards, profile, Tutorial menu with Rules at a glance.
4. Lessons 1–3, playtest, adjust.
5. Lessons 4, 5 and 8.
6. Advisor tips.
7. Lessons 6 and 7.

Steps 1–2 are the campaign system's foundation; the campaigns reuse them.

---

## 10. Open Questions

1. **Sound.** A short sound per advisor box (like the notification sound) is assumed; voice is out of scope.
2. **Hotseat tips.** Tips are per profile, so per machine, not per seat. Acceptable for now.
