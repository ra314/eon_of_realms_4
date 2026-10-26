# Age of Empires: The Age of Kings — PC Clone
## Tutorial Design
**Version:** 1.0 | **Status:** Proposed; not implemented

**Companion documents:** `REQUIREMENTS.md`, `ARCHITECTURE.md` (§22 Campaign System), `ROM Findings/game_text.md` (the original's tutorial lines, ids 1049–1774)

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

A new player should be able to open the game, choose **Tutorial**, and in about an hour know enough to play and finish a freeplay match against an Easy AI.

**Taught:** the controls (camera, selection, moving, undo, confirming, Tab, End Day), terrain, Blackmap and Fog of War, combat and the battle preview, unit types and counters, heroes and hero powers, building a town, income, training, the unit cap, repair, research, advancing an age, the Market and trading, Monks and relics, merging, siege, capturing towns and Farms, and the victory conditions.

**Not taught** (players find these in the setup menu, the Great Library or `README.md`):

- The garrison bonus (REQUIREMENTS.md §18 #17) and the naval mode (§17), as asked.
- The other optional rules: building attacks (§9.6), Town Center walls (§5.12), Joan's conversion (§10.4), the wrapping map (§4.5), bonus units (§5.2a). Every lesson plays with them off.
- Random events (§12.1). They are off in every lesson so each lesson plays the same way every time; the final match turns them on and the advisor explains the first one that fires (§6).
- Hotseat, online play, Claude seats, saves and replays.
- Civilization differences beyond a one-line mention. The lessons play as the Franks with Joan of Arc, as the original's tutorial did.

The original's tutorial was the first Franks campaign (REQUIREMENTS.md §13.1): a story mission series with an advisor who offers to explain each topic as it comes up. This design keeps that advisor and reuses its lines where they still hold, but splits the teaching into short, self-contained lessons, so a player can replay one topic without replaying a campaign, and the real campaigns stay free to be story missions.

---

## 2. Principles

- **Learn by doing.** Every lesson is a real match on the real engine. The player issues every command; the tutorial never plays a turn for them.
- **Soft guidance, never hard locks.** The frontend never decides what is legal (ARCHITECTURE.md §13.1), and the tutorial does not either: it never hides or disables an action the engine offers. It points at the next step, and if the player does something else, the advisor adapts (as the original's *"So, you've decided to build a Town Upgrade building before finding a source of income? It's not the order I would suggest, but…"*, line 1298). A lesson whose objectives the player can no longer meet offers a restart.
- **One idea at a time.** Each step introduces at most one new control or rule, then gives the player something to do with it.
- **Short.** Core lessons take 5–10 minutes and 3–6 days. Advisor text is at most two sentences per box.
- **Skippable.** Every lesson can be played from the menu at any time; completion unlocks nothing that matters. Advisor boxes can be skipped, and a lesson's explanations can be turned off to play it as a plain scenario.
- **Deterministic.** Each lesson has a fixed seed, fixed starting state and scripted opponents, so the battle previews, the enemy's moves and the advisor's timing are the same for every player, and each lesson can be tested headlessly (§8).
- **Data, not code.** Lessons are missions in the campaign format (ARCHITECTURE.md §22): a map, a `MissionConfig`, objectives and a dialog file. Adding or changing a lesson is a data edit.
- **Truthful to this game.** Text describes this clone's rules, not the original's where they differ (§7.6 lists the original lines that must not be reused).

---

## 3. Structure

Five core lessons cover what the TODO item asks for (controls, gathering, building, training, combat, advancing an age). Two advanced lessons cover the rest of the core rules. A final guided match ties them together.

| # | Lesson | Teaches | Age | Days | Wins when |
|---|--------|---------|-----|------|-----------|
| 1 | The Road to Chinon | Camera, selecting, moving, undo, confirm, Tab, End Day, terrain move costs, Blackmap, Fog of War, sight from high ground, pickups | Dark | 3–4 | Joan reaches the castle gate |
| 2 | Bandits on the Road | Attacking, the battle preview, counterattacks, damage scaling with HP, ranged attacks, terrain defense, unit types and counters, the hero, ribbons | Feudal | 3–5 | Every bandit is defeated, Joan alive |
| 3 | A Town Is Born | Villagers, the Town Center, construction, Mills, Farms, Mines, income, trading | Dark | 4–5 | TC, Mill, 2 Farms and Mine are built |
| 4 | Call to Arms | Town buildings, training, newly trained units, the unit cap, Villager training, raids, repair | Dark | 5–6 | Raiders defeated |
| 5 | A New Age | Research, the one-research-per-day rule, cancelling, the Age Up requirements, promotion, new buildings, the Market, Towers | Dark → Feudal | 5–6 | Feudal Age reached and a Feudal building built |
| 6 | The Maid's Gifts *(advanced)* | Hero powers, Monks (heal, convert), relics, merging | Castle | 4–6 | Relic delivered, patrol defeated |
| 7 | Taking Beaugency *(advanced)* | Siege units, Tower defense, destroying a TC, white flags, capturing a town and Farms | Castle | 5–7 | The enemy town is captured |
| 8 | Your First Campaign | Everything, in a full match against Easy Turtle, with milestones and tips | Dark | 30–60 | Conquest |

Lessons unlock in order 1 → 5, then 6, 7 and 8 together. The unlock is advice, not a gate: a **Play any lesson** toggle in the Tutorial menu unlocks all.

**Menu.** The main menu gains a **Tutorial** button above **New Game**. On the first launch (no profile, §7.5), the menu shows a one-line banner, *"New to Eon of Realms? Start the tutorial."*, with **Start** and **Dismiss**. The Tutorial screen lists the lessons with a tick for each one completed, its length, and a one-line summary.

**Ending a lesson.** On winning: a results card with the objectives ticked, the bonus objectives, and **Next lesson** / **Replay** / **Tutorial menu**. On failing (Joan dies, or the lesson becomes impossible, §7.3): the advisor says what went wrong in one line, then **Retry from the start** / **Retry from this morning** (the auto-save at the start of the current day, ARCHITECTURE.md §10.2) / **Tutorial menu**.

---

## 4. The Advisor

### 4.1 Who

Jean de Metz, Joan's companion in the original campaign, speaks to "Joan" (the player) in lessons 1–7. In the final match he speaks to the player by title ("my lord"). A portrait asset key per speaker; enemy taunts (lines 1191, 1377) use the enemy commander's portrait.

### 4.2 Advisor box

A panel at the bottom left of the map, above the message log, that never covers the side panel or the top bar:

```
┌──────────────────────────────────────────────────────────┐
│ [portrait]  Jean de Metz                                 │
│             To attack, move next to an enemy. Diagonals  │
│             don't count.                                 │
│                                   [Explain]  [Next ▸]    │
└──────────────────────────────────────────────────────────┘
```

- **Next** (or Space/Enter) advances; the map stays fully usable while the box is open, except during a *modal* line (§4.4).
- **Explain** appears on an *offer* line (the original's *"Would you like me to explain Terrain for you?"*). It plays the topic's detail lines; **Next** skips them. The detail is also kept under the topic's name in a **Help** list in the game menu (Esc), so it can be read again (the original's *"Do you want me to repeat that?"*).
- **Hide** (×) collapses the box to a small portrait button; the current step's hint stays in the status line.
- Text is plain, with control names in bold and game terms capitalised the way the HUD writes them (**End Day**, Town Center, Fog of War).

### 4.3 Coach marks

A step can point at things:

- **Tiles:** a pulsing outline on one or more tiles, plus an arrow at the map edge pointing to it when it is off screen. The camera pans to it once when the step starts (REQUIREMENTS.md §16.5 behaviour otherwise unchanged).
- **HUD controls:** a pulsing outline around a top-bar button (End Day, Age Up, Trade, Scores, Next Unit), a side-panel action button (by its command type, e.g. the first `BuildBuilding` with kind `MILL`), or a panel (the top bar's food and gold, the message log, the battle preview).

Coach marks clear when the step's condition is met or the step is skipped.

### 4.4 Steps

A lesson's script is a list of steps. Each step has a **when** (the trigger that starts it), the lines to say, optional coach marks, and an optional **until** (the condition that completes it and starts the next step). A step without **until** completes when its last line is dismissed. A *modal* step dims the map and blocks input until dismissed; it is used only for lesson intros and the results (one per lesson at most otherwise).

Alongside the main sequence, a lesson has **reactive steps**: they fire once when their trigger is seen at any time (the player damaged a unit, the player tried to end the day with units still ready, a unit was killed). They interrupt nothing: if a main step is showing, a reactive one queues behind it.

**Nudges.** If a main step's **until** has not been met after the player has made a set number of other commands, or tried to end the day, the advisor repeats the hint once in other words (the original's *"Why aren't you Training units? Do you need me to explain Training again?"*, line 1093). Ending the day is never blocked; a step only notes it.

**Skipping ahead.** If a step's **until** is already true when it would start (the player built the Mill before being asked), the step is skipped and, when the script provides one, an acknowledgement line plays instead (*"I see you've already begun Training military units. Nevertheless…"*, line 1092).

---

## 5. Lessons

Each lesson lists its map, setup, objectives and script. Script lines in quotes are the advisor's; a number in brackets is the original line the text comes from, rewritten for mouse and keyboard where needed. Unquoted beats are summaries to be written up in the dialog file. Maps are hand-made, small (≤ 26 × 18), point-of-interest dense, and live in `Maps/tutorial/` (§7.4). Sketches are indicative.

Opponents are **scripted** (§7.2) unless stated: their units *Hold* (never move; counterattack only, as any unit does), *Guard* (attack any player unit in range without moving) or *Advance* (walk to a target and attack what they meet).

### Lesson 1 — The Road to Chinon

**Teaches:** panning (WASD, arrows, right/middle drag), zoom (wheel), selecting (left click), the blue move tiles and path, move costs by terrain, Undo Move, Confirm, units greying out, Tab, End Day, the enemy's turn, Blackmap, Fog of War, sight from hills, the side panel's terrain info, Goats and Coins.

**Map** (24 × 12): a road from Joan's camp in the west to Chinon's gate in the east. North of the road, forest and a hill; south, swamp and a ford over a river. A Goat in a forest clearing and Coins on the hill, one tile off the best route each. Chinon's gate is a friendly Castle (owned by a passive ally, team shared with the player) in the east, 3 days' road travel away for Joan.

```
  ~~~~~~~~ FFFF  HH  FFFF          ~~~~~~
  J  M     ====================== ==  [C]
  M  ~~~~ SSSS   ~~~~ford~~~       ~~~~~~
```

**Setup:** Franks, Dark Age, Joan + 2 Militia. Blackmap and Fog of War on. The player's ally owns Chinon (it keeps the player's team in the match and shows them a building that is theirs to reach). One dormant enemy player with a single Militia far off the road in the Blackmap behind the river (a hint for lesson 2; it never moves).

**Objectives:** *Bring Joan to Chinon's gate* (`ReachArea`, the two tiles in front of the Castle). *Joan must survive* (`UnitSurvives`). **Bonus:** *Pick up the Goat and the Coins.*

**Script:**

1. *Intro (modal).* "Joan, the Dauphin awaits you at Chinon. Let's go, the road starts here." A two-line introduction of the screen: the map, the top bar (day, age, food, gold, units), the side panel.
2. *Camera.* "Look around: **W A S D** or the **arrow keys** pan, the **mouse wheel** zooms, and you can drag with the **right mouse button**." Until: the camera moved and zoomed.
3. *Select.* Coach mark on Joan. "**Left-click** your unit to select it. The blue tiles show how far it can move." [1482–1483] Until: Joan selected.
4. *Move.* "Click a blue tile to move there. The arrow shows the path." [1499–1500] Coach mark on a road tile 3 east. Until: Joan moved.
5. *Undo and confirm.* Coach mark on **Undo Move**. "Changed your mind? **Undo Move** puts Joan back. When you're happy, **Confirm**, or just select another unit." [1495–1496] Until: a move confirmed.
6. *Grey.* "Once a unit has done its part for the day it turns grey, and can't act again until tomorrow." [1463–1464]
7. *Terrain cost.* Select a Militia beside the forest. "Notice how much less ground it covers in the forest. Roads cost 1 move point a tile, plains 2, forest and hills 3." [1457–1458] **Explain** → terrain detail (move cost, defense, range, sight; hover any tile to see it in the side panel) [1538–1546].
8. *Tab.* "Press **Tab** to jump to a unit that can still act." Until: every unit is grey, or the player pressed End Day.
9. *End Day.* Coach mark on **End Day**. "When everyone has moved, **End Day**. Your enemies make their moves, then a new day begins." [1466–1470] Until: the next day starts.
10. *Blackmap (on day 2, first time Blackmap is in view).* "The darkness ahead is the Blackmap: land no one has seen yet. Your units push it back as they move." [1512–1513, 1518–1519] **Explain** → Fog of War: "Ground you've seen but can't see now is in Fog of War. You see the land, but not who is standing on it." [1515–1516, 1524]
11. *High ground.* Coach mark on the hill. "A unit on a hill sees further. Try it." [1507–1508, 1517] Until: a unit stands on the hill (reveals the Coins).
12. *Pickups (reactive, first time a Goat or Coins is in sight).* "A stray Goat! Stop a unit on it for 100 food. Coins give 100 gold." (REQUIREMENTS.md §4.4)
13. *The river (reactive, a unit selected next to the river).* "Rivers can only be crossed at fords and bridges."
14. *Arrival.* Joan reaches the gate: "You ride well for a peasant." [1474] Win.

### Lesson 2 — Bandits on the Road

**Teaches:** the red attack tiles, cardinal adjacency, the battle preview, attacker strikes first, counterattack, damage scaling with HP, ranged units and no counterattack beyond range, terrain defense, unit categories and counters (Spearmen vs Cavalry, Cavalry vs Archers and Infantry, Infantry vs buildings and siege), the hero as a unit to protect, the enemy's turn and the message log's attack messages, veteran ribbons.

**Map** (20 × 14): a road through a valley. Bandit Militia hold the forest edge north of the road; a bandit Archer on a hill; two bandit Scout Cavalry on the open plains to the south; a bandit camp (a Barracks, for the Infantry-vs-buildings beat) at the east end.

**Setup:** Franks, Feudal Age (so Archers and Spearmen exist; Joan uses her Feudal stats). Player: Joan, 2 Men-at-Arms, 2 Archers, 1 Spearmen, 1 Scout Cavalry. No Blackmap; Fog of War on. Bandits (an enemy player): 3 Militia (Guard), 1 Archer on the hill (Guard), 2 Scout Cavalry (Advance toward the player's Archers from day 2), Barracks. Units are placed so that each beat below has an obvious first target.

**Objectives:** *Defeat every bandit* (`DestroyAllUnits`). *Joan must survive.* **Bonus:** *Burn the bandit camp* (`DestroyBuilding`). *Lose no units.*

**Script:**

1. *Intro (modal).* "Joan, stay back! Burgundian thugs have been spotted ahead… but these soldiers will fight for you." [1592–1593, 1647]
2. *First attack.* Coach marks on a Man-at-Arms and the Militia it can reach. "Move a unit next to an enemy, beside it, not diagonally, and the enemy turns red." [1589, 1670] Until: an attack preview opened.
3. *Preview.* Coach mark on the battle preview. "Before you commit, I show you how the fight should go: your unit on the left, theirs on the right, with each side's Health after the battle." [1597–1598, 1673] **Explain** → terrain, technology and abilities are counted [1557–1559]. Until: the attack confirmed.
4. *Counterattack.* "The attacker strikes first, then the defender strikes back, unless it's out of range or already beaten." [1563–1564, 1575–1577]
5. *Health matters.* "A unit hits as hard as its Health allows. A weakened enemy is half the threat." [1584–1586]
6. *Ranged.* Coach mark on an Archer and the Militia on the forest edge 2 tiles away. "Archers can hit from 2 or 3 tiles away, and a sword can't answer from there." [1572–1573] Until: an Archer attack from range ≥ 2.
7. *Terrain defense (reactive, first preview against a unit on forest or a hill).* "That one is in the forest: the trees give it 20% more Defense. Hills do too, and Archers on a hill shoot one tile further." [1526–1527]
8. *Enemy turn (reactive, the first time a player unit is attacked).* Coach mark on the message log. "They strike back on their turn. The log tells you who was attacked."
9. *Cavalry (day 2, the Scout Cavalry advance).* "Riders, coming for your Archers! Spearmen carry long poles that stop horses: they strike first and hit harder against Cavalry." [1689–1690] **Explain** → the four categories and their counters [1611–1633].
10. *The hero (reactive, Joan selected for the first time, or an enemy can reach her).* "Joan, you lead, but you're no less mortal. If you fall, all is lost." [1582]
11. *Ribbons (reactive, the first unit to reach 3 battles).* "That unit has seen three battles and earned a ribbon: it now fights 15% harder." (REQUIREMENTS.md §7.7)
12. *Buildings (when the bandit camp is in sight).* "Swordsmen are good at tearing down walls; Archers and Cavalry barely scratch them." [1615, 1622, 1631]
13. *Victory.* "Excellent work, Joan! Let's move on!" [1588, 1649]

### Lesson 3 — A Town Is Born

**Teaches:** Villagers, the Build list, Town Center placement (terrain, distance from other towns, not on resources), construction (unfinished at 50 HP, the Villager stays, done next morning, **Finish Building**), the treasury, income at the start of the day, Mills on Wheat, Farms beside the Mill, Mines on gold, Town Center income, the message log's income line, trading at the Town Center.

**Map** (22 × 16): a valley with a marked good Town Center site on open plains, Wheat with plains on all sides 3 tiles west of it, a gold deposit on a hill 4 tiles north-east, Coins near the river.

**Setup:** Franks, Dark Age, 3 Villagers + Joan; 1500 food / 1000 gold (enough for TC 600/400, Mill 120/80, 2 Farms 180/120 and Mine 360/240, leaving 240/160 for a trade). No enemies near; a dormant enemy far east behind mountains.

**Objectives:** *Build a Town Center* (`BuildBuilding { kind: TOWN_CENTER, count: 1 }`). *Build a Mill and 2 Farms.* *Build a Mine.* All completed, not merely placed. **Bonus:** *Earn 175 food and 175 gold a day* (`IncomeAtLeast`, met by exactly the planned buildings at full HP: TC 25/25, Mill 50, 2 Farms 100, Mine 150).

**Script:**

1. *Intro (modal).* "Wars cost dearly, Joan, in gold as well as lives. Before we can raise an army we need a town." [1283–1284]
2. *Treasury.* Coach mark on food and gold. "This is our treasury. Right now nothing is coming in." [1085–1086]
3. *Town Center.* Coach marks on a Villager and the marked site. "A town begins when a Villager builds a Town Center. Move a Villager to the marked spot, then choose **Town Center** under Build." [1250, 1244] **Explain** → TC rules: plains, hills, desert or forest; not on Wheat, gold or a relic; at least 6 tiles from any other Town Center [1242–1243, 1219–1220]. Until: a TC placed.
4. *Wrong spot (reactive, the Build list shows Town Center unavailable).* The engine's reason is shown as a toast already; the advisor adds the rule behind it once.
5. *Construction.* "It takes a full day to build, and the Villager must stay on it until morning. An unfinished building is easy to knock down." [1245–1246] Until: End Day.
6. *TC done (day 2).* "Our Town Center is up. It trains Villagers, researches, trades, and gives a little food and gold each day." [1248–1249, 1282]
7. *Wheat and gold.* Coach marks on the Wheat and the gold. "Here's a field of ripe wheat… and here's a rich vein of gold." [1271–1272] "A Villager can build a Mill on the Wheat and a Mine on the gold." [1278] Until: a Mill and a Mine placed.
8. *Farms (day 3, Mill complete).* Coach marks on the plains beside the Mill. "Farms go on the plains right beside a Mill. Each one adds to its harvest." [1264–1266] Until: 2 Farms placed.
9. *Villager moved off (reactive, a site left unfinished at day start).* "The Villager left before finishing. Send a Villager back onto the site and choose **Finish Building**." (REQUIREMENTS.md §5.4c)
10. *Income (first morning with income).* Coach mark on the message log's income line and the treasury. "Every morning each Mill, Farm, Mine and Town Center adds to the treasury." [1262–1263] "Damaged buildings earn less, so keep them repaired." [1163]
11. *Trading (once all objectives but the bonus are met, or the player tries to build without enough of one resource).* Coach mark on **Trade**. "Short of one resource? A Town Center trades: 250 of one for 100 of the other. A Market trades better." (REQUIREMENTS.md §6.3)
12. *Victory.* "Now you've started a town and are ready to collect income!" [1258]

### Lesson 4 — Call to Arms

**Teaches:** town buildings go beside the Town Center, what each building trains (the side panel and the Library link), training (cost, the building's tile must be free, the unit appears at half Health and waits a day), Villager training, the unit cap and how income raises it, a raid, attacks on buildings, Farm income falling with damage, repair.

**Map** (22 × 16): the town from lesson 3, already built (TC, Mill, 2 Farms, Mine), with open tiles beside the TC. Raiders enter from a forest track in the north-east.

**Setup:** Franks, Dark Age. Player: TC, Mill, 2 Farms, Mine; 2 Villagers, Joan, 1 Militia (5 units; cap 7 at this income). 900 food / 700 gold. Raiders (an enemy player): spawn on day 3 morning, or the morning after the first unit is trained, whichever is later (§7.2): 2 Militia + 1 Scout Cavalry, Advance toward the nearest Farm, then the Mill.

**Objectives:** *Build a Barracks.* *Train 2 Militia* (`TrainUnit`). *Defeat the raiders.* **Bonus:** *Lose no buildings.* *Train a Villager.*

**Script:**

1. *Intro (modal).* "Now you're ready to raise an army." [1077]
2. *Town buildings.* Coach marks on the four tiles beside the TC. "Barracks and Stables go on the tiles right beside a Town Center: north, south, east or west." [1304–1305, 1309–1310] Until: a Barracks placed.
3. *What it trains (day 2, Barracks complete).* "Each building trains its own units: foot soldiers at the Barracks, Cavalry at the Stable, Villagers at the Town Center." [1094–1096] Coach mark on the side panel's training list and the Library link.
4. *Training.* "Select the Barracks and choose a unit. It costs food and gold." [1097–1098] Until: a unit trained.
5. *Newly trained.* "New recruits arrive at half Health and need a day to form up. Tomorrow, move them off the Barracks, or it can't train again." [1091] (REQUIREMENTS.md §7.6)
6. *Blocked (reactive, the training list is unavailable because the tile is occupied).* "Something is standing on the Barracks. Move it off to train."
7. *Unit cap (reactive, the cap is reached, or the `UnitCapWarning` message).* Coach mark on the top bar's Units count. "That's our Unit Cap: the most units we can command. It grows with our income." [1080–1081, 1084] **Explain** → 7 below 725 food+gold a day, +1 for each 125 more (REQUIREMENTS.md §5.7).
8. *Villagers (with the cap explanation, or on day 3).* "More Villagers mean more builders. The Town Center trains them." [1096]
9. *Raid (raiders spawn).* Coach mark on the raiders' entry point. "Raiders, heading for our Farms!"
10. *Damage (reactive, the first own building damaged).* "This building has been damaged! A damaged Farm brings in less food." [1152, 1163]
11. *Repair (after the raiders are dealt with or on the next player turn).* Coach marks on a Villager and the damaged building. "Move a Villager onto the building and choose **Repair**. It costs part of the building's price." [1165–1168] **Explain** → **Demolish** returns a little of the cost [1153–1154].
12. *Victory.* "Well done. Our town can defend itself."

### Lesson 5 — A New Age

**Teaches:** research (where it is chosen, the cost, done next morning, one at a time), cancelling the same day for a full refund, the techs a building opens, the Age Up requirements (3 Dark Age techs, 500 food, 500 gold), Age Up using the research for the day, promotion, new buildings in the Feudal Age, the Market's better trade rate, Towers.

**Map:** the lesson 4 town with a Barracks.

**Setup:** Franks, Dark Age. Player: TC, Barracks, Mill, 3 Farms, Mine; 2 Villagers, Joan, 2 Militia. 800 food / 1100 gold (3 Dark techs 150/450, Age Up 500/500, a Market 360/240 needs a day's income on top). No enemies near.

**Objectives:** *Reach the Feudal Age* (`ReachAge`). *Build an Archery Range, Blacksmith or Market.* **Bonus:** *Reach the Feudal Age by day 5.*

**Script:**

1. *Intro (modal).* "A wise general can use technology to win a war, rather than just brute strength." [1328]
2. *Research.* Coach marks on the TC and its research list. "Select the Town Center to see what it can research. Each building opens its own technologies." [1322–1323] Until: a research started.
3. *Timing.* Coach mark on the top bar's research line. "Research is done at the start of our next day, and we can study only one thing at a time." [1324, 1339]
4. *Cancel.* "Picked the wrong one? You can cancel today and get every coin back." (REQUIREMENTS.md §11.1)
5. *Effect (next morning, research done).* "Loom is done. Look at a Villager: its Defense is higher." [1325]
6. *Age requirements.* Coach mark on **Age Up** (disabled, with its reason as tooltip). "To advance to the Feudal Age we need three Dark Age technologies, 500 food and 500 gold." [1356–1357] Until: 3 Dark techs researched.
7. *Age Up.* Coach mark on **Age Up**. "We're ready. Advancing takes the day's research, and is done tomorrow morning." [1358, 1369] Until: Age Up chosen.
8. *New age (next morning).* "Welcome to the Feudal Age! Our Militia are now Men-at-Arms, and new buildings are open to us." [1349, 1360] Coach mark on a promoted unit.
9. *New buildings.* "The Archery Range trains Archers, the Blacksmith improves our soldiers, the Market trades at a better rate." [1290, 1306] Until: one built.
10. *Towers (when a Tower is in the build list).* "Towers stand on the corners of a town. Each one makes the town buildings beside it 25% harder to destroy." [1145–1147, 1303] (No mention of units inside Towers: that is the garrison bonus.)
11. *Victory.* "The Castle Age will need seven Feudal technologies, and much more gold. But that is for another day."

### Lesson 6 — The Maid's Gifts *(advanced)*

**Teaches:** hero powers (one a day, uses the hero's action, conditions and who is affected), Monks healing and converting, relics (Capture Relic, Donate Relic, the Church's +200 gold), merging two damaged units, a hero's death (lost in missions; retrained at a Church in freeplay).

**Map** (20 × 14): Joan's camp and a Church in a village; a relic in a swamp to the south-east; an English patrol between.

**Setup:** Franks, Castle Age. Player: TC, Church, 2 Monks, Joan, 2 Longswordsmen at 45 and 40 HP side by side, 2 Archers, 1 Knight. English patrol: 2 Longswordsmen and 1 Knight (Guard), and 1 Crossbowmen that advances on day 2.

**Objectives:** *Bring the relic to the Church* (`DeliverRelic`). *Defeat the patrol.* *Joan must survive.* **Bonus:** *Convert an enemy unit* (`ConvertUnit`).

**Script:**

1. *Intro (modal).* "Joan, your powers are awakened." [1728] "They cost nothing, but using one takes your action for the day." [1730]
2. *Powers.* Coach mark on Joan's Hero Powers section. "Each day you may use one power. Some need the right moment: Weakened Resolve needs an enemy beside you." [1736–1737] **Explain** → Inspiration (+20 Health to Joan and her neighbours), Divine Purpose (+5 Health to every unit), Weakened Resolve (−25 Health to enemies around her). Blinding Faith is not explained (it has no effect, REQUIREMENTS.md §8.3).
3. *Merge.* Coach marks on the two damaged Longswordsmen. "Two damaged units of the same kind can merge into one strong one. Their Health is added, up to 100." [1062–1067] Until: a merge.
4. *Heal.* "Monks heal a friendly unit beside them, 20 Health a day." [1760, 1769–1771] Until: a heal.
5. *Convert (patrol in range).* "A Monk can also try to win an enemy to our side, from up to 2 tiles away, better from beside it. It's always a gamble, and heroes and Monks can never be converted." [1762–1765] The mission seed is chosen so the solution's attempt (§8) succeeds; if the player's attempt fails, a reactive line says it was a gamble and to try again tomorrow.
6. *Relic (relic in sight).* "It's the sacred relic! Only Monks may carry it." [1438, 1448] "Stand a Monk on it and choose **Capture Relic**, then **Donate Relic** at our Church." [1449–1452] Until: delivered.
7. *Tithe (next morning).* "The faithful give 200 gold each day to a Church that houses a relic." [1453]
8. *Hero lost (reactive, failure).* "Joan has fallen." In freeplay the advisor tip (§6) says a Church can retrain a fallen hero.
9. *Victory.*

### Lesson 7 — Taking Beaugency *(advanced)*

**Teaches:** siege units (Battering Rams hit only buildings; Scorpions only units; Onagers both; many cannot attack after moving), Infantry's bonus against buildings, Tower defense, destroying a Town Center (its town buildings stop working; a white flag), capturing a town by building a TC on the flag, capturing Farms by replacing the Mill, units on captured buildings are lost.

**Map** (24 × 16): the player's siege camp in the west; English Beaugency in the east: TC, Barracks, Stable, a Tower on one corner, Mill with 3 Farms; a garrison.

**Setup:** Franks, Castle Age. Player: Joan, 2 Battering Rams, 1 Scorpion, 3 Longswordsmen, 2 Crossbowmen, 2 Villagers; 1500 / 1500. English: 2 Longswordsmen, 1 Pikemen, 1 Crossbowmen (Guard), plus buildings.

**Objectives:** *Capture Beaugency* (`ControlTownCenter`). *Joan must survive.* **Bonus:** *Capture the Farms.*

**Script:**

1. *Intro (modal).* "The enemy town lies near! It is far better to control a town than to destroy it." [1393, 1411]
2. *Siege.* "Siege engines are built for one task. Rams only batter buildings; Scorpions only shoot men." [1118–1123] **Explain** → no attack after moving for some [1112].
3. *Clear the defenders.* "Defeat the defenders first, so they can't hit the Rams." [1180]
4. *Tower (first preview against a building beside the Tower).* "The Tower makes the buildings beside it 25% tougher. Knock it down first, or accept the longer siege."
5. *TC falls.* "Their Town Center is down. A white flag marks it, and the buildings around it have stopped working." [1402–1403, 1413]
6. *Capture.* Coach mark on the flag. "Build our own Town Center on the flag and every building around it is ours. Any enemy standing on them is lost." [1405–1406, 1414–1416] Until: TC built on the flag (completed next morning).
7. *Farms.* "Farms work the same way: destroy the Mill, then build ours on the Wheat." [1396–1399, 1407–1409]
8. *Victory.* "Capturing towns and Farms can very quickly give you the advantage in war." [1400]

### Lesson 8 — Your First Campaign

A full freeplay match with the advisor on.

**Setup:** a fixed 32 × 32 map (hand-made or a pinned generated seed, two starts), the standard start (Villager, Joan, Militia; 1500 / 1500), Conquest, heroes and civ specials on, random events on, Blackmap and Fog of War on. The opponent is **AI Easy, Turtle** (defensive, so the player has room to build), no cheats.

**Milestones,** shown in an Objectives panel (a collapsible list under the top bar), ticked as met and never required; they show the shape of a good opening:

1. Build a Town Center (by day 2).
2. Build a Mill and a Mine.
3. Build a Barracks.
4. Research three Dark Age technologies.
5. Reach the Feudal Age.
6. Find the enemy's town.
7. Defeat the enemy (the actual victory condition).

**Script:** an intro explaining the victory conditions ("Conquest: defeat every enemy. A player is out when they have no units, no Town Centers and no Castles. Other games may be won by a Wonder or by the score at a time limit."), the Scores button, and the Library. After that, only advisor tips (§6) and a line at each milestone.

---

## 6. Advisor Tips in Ordinary Games

The same advisor, outside the tutorial: when something happens for the first time, he offers a short explanation. This keeps the tutorial short (rarer topics are taught when they come up) and is the original's model (*"Would you like me to explain X?"*).

- A setup-menu checkbox **Advisor tips**, on by default until the player has finished lesson 5 or turned it off. Per-seat in hotseat: only seats with it on see tips; tips show for human seats only.
- Each tip fires at most once per profile (§7.5). **Don't show tips** in the box turns them all off; the game menu's **Help** list holds every tip seen.
- A tip never shows during an AI's or Claude's turn, and at most one per player action.

| Tip | Trigger (seen in the view or events) | Says |
|-----|--------------------------------------|------|
| First TC | Day 1, the player has no TC | Build a Town Center with your Villager; you collect no income without one. [1229] |
| Idle research | 3 days with no research while one is affordable | One research a day; unused days are lost. [1334] |
| Age Up ready | Age Up becomes available | Ages, requirements, research slot. [1356–1358] |
| Unit cap | `UnitCapWarning` | Cap and income. [1100–1101] |
| Ruin | First Ruin explored | Ruins give a random reward or surprise. |
| Random event | First `RandomEvent` message | That events happen, and this one's effect. |
| Relic seen | First relic in sight | Only Monks carry relics. [1442] |
| White flag | First white flag in sight | Capture rule. [1402–1405] |
| Mill flag | First Mill flag in sight | Farm capture. [1407–1409] |
| Building damaged | First own building below 100 HP at day start | Income falls; repair. [1163–1166] |
| Merge available | First merge target offered | Merging. [1071–1074] |
| Hero lost | Own hero killed in freeplay | Retrain at a Church in the Castle Age (REQUIREMENTS.md §8.4). |
| Market | First Market completed | Better trade rate; hires units. [1130–1132] |
| Castle Age | Castle Age reached | Castles: unique units, one per Town Center. [1184, 1194] |
| Wonder | Imperial Age in a Wonder game | Wonder victory. [1431–1436] |
| Enemy sighted | First enemy unit in sight | Their turn comes after yours; look at their unit's stats before attacking. |

---

## 7. Technical Design

The tutorial is the first user of the campaign system (ARCHITECTURE.md §22), which is designed but not built. It needs the parts of §22 below, a few additions, and new frontend code. Nothing here changes a game rule.

### 7.1 Missions and objectives (engine)

- **`MissionConfig`** as in §22.1, plus:
  - `ally_configs`: a passive ally (lesson 1's Chinon), as an `AiConfig` on the player's team.
  - `options`: the `MatchConfig` flags the mission fixes (heroes, civ specials, random events, Blackmap, Fog of War); the optional rules are always off.
  - `seed`: the game PRNG seed, fixed per mission (conversions, Market offers and ruins are then the same every time).
  - `unit_cap`: an optional fixed cap (REQUIREMENTS.md §5.7 allows a scenario to fix it); unused by these lessons but cheap.
- **Objectives** (§22.2) evaluated after each mutation, with `ObjectiveStateChanged` and `MatchOver`. Additions:
  - `ReachArea { area: Vec<TilePos>, unit: UnitFilter }`: an own unit matching the filter stands in the area. `UnitFilter` = `Hero` | `Kind(UnitKind)` | `Any`.
  - `UnitSurvives { unit: UnitFilter }`: a *failure* objective: when it stops holding, the mission is lost (`MatchOver { winner: enemy }`). The original's *"If you fall in battle, this Goal will no longer be achievable"* (line 1200).
  - `BuildBuilding { kind, count }`: `count` added (completed buildings owned).
  - `IncomeAtLeast { food, gold }`: the player's current per-day income (the same figure the unit cap uses, REQUIREMENTS.md §5.7).
  - `ResearchTech { tech }` and `ConvertUnit { count }`, small predicates over state and a per-player counter (`conversions` is a new `PlayerState` counter; the score already counts some of these, ARCHITECTURE.md §21).
  - `ObjectiveKind` stays generic over `&GameState`; no per-lesson code.
- **Match end in missions.** In a mission the match ends on objectives only: when all primary objectives hold (win), or when a `UnitSurvives` fails (loss). Elimination still marks players defeated (REQUIREMENTS.md §13.6), but the "one team left" ending does not apply, so lesson 3 does not end on day 1 because the dormant enemy has nothing in reach, and lesson 2 does not end before the bonus is decided. (A change to §13.6 for missions; freeplay is unaffected.)

### 7.2 Scripted opponents (engine)

The existing AI (ARCHITECTURE.md §14) plays to win and would make lessons unpredictable. Missions get a second controller kind:

```rust
pub enum AiConfig {
    Full     { personality: AiPersonality, difficulty: Difficulty, cheats: AiCheats },
    Scripted { groups: Vec<ScriptedGroup> },   // every unit not in a group holds
    Dormant,                                     // ends its turn at once
}

pub struct ScriptedGroup {
    pub units:     Vec<TilePos>,      // the group's units, by starting tile (or by spawn)
    pub behaviour: Behaviour,
    pub from_round: u32,              // holds until this round
}

pub enum Behaviour {
    Hold,                             // never acts (still counterattacks)
    Guard,                            // attacks the best target in range without moving
    Advance { to: Vec<TilePos> },     // moves toward the first target still standing; attacks what it can reach
}
```

`Guard` and `Advance` choose their target with the existing tactics scorer (`ai/tactics.rs`) restricted to the group's units, so the code is a thin layer over §14. Commands go through `apply_command` like any player's.

**Spawns:** `MissionConfig.spawns: Vec<Spawn { when: SpawnWhen, player, units: Vec<(UnitKind, TilePos)>, group: Option<Behaviour> }>`, with `SpawnWhen = RoundStart(u32) | ObjectiveMet(ObjectiveId) | Any(Vec<SpawnWhen>) | All(Vec<SpawnWhen>)`. Lesson 4's raid is `All[RoundStart(3), ObjectiveMet(train_one)]` at the start of the spawning player's turn. A spawn is a mutation applied by the turn system at turn start (one mutation path, ARCHITECTURE.md §6.3), recorded in the action log like other turn-start effects, so replays and saves hold. Units spawn at 100 HP, on the nearest free tile when the listed one is taken.

### 7.3 Dialog and steps (data, served by aok-gdext, run by the frontend)

The dialog file of §22.3 becomes a lesson script:

```rust
pub struct LessonScript {
    pub mission: MissionId,
    pub speakers: Vec<Speaker>,            // id, name, portrait asset key
    pub steps:    Vec<Step>,               // the main sequence, in order
    pub reactive: Vec<Step>,               // each fires at most once
}

pub struct Step {
    pub id:     String,
    pub when:   Trigger,                   // main steps: also "after the previous step"
    pub lines:  Vec<Line>,                 // speaker id + text; text may name controls in **bold**
    pub offer:  Option<Offer>,             // the "Explain" topic: title + detail lines
    pub marks:  Vec<Mark>,                 // Tiles(Vec<TilePos>) | Control(ControlId) | Action(command type, kind)
    pub until:  Option<Trigger>,
    pub nudge:  Option<Vec<Line>>,         // said once if `until` is slow to come (§4.4)
    pub already:Option<Vec<Line>>,         // said instead if `until` already holds
    pub modal:  bool,
}

pub enum Trigger {
    // from engine events and the view (GameEvent, §9)
    MatchStart, RoundStart(u32), ObjectiveMet(ObjectiveId), AgeReached(Age),
    UnitKilled { owner: PlayerRole, kind: Option<UnitKind> }, BuildingDamaged { owner: PlayerRole },
    ResearchStarted, ResearchDone, Message(MessageKindName), InSight(SightTarget),
    // from the frontend
    CameraMoved, CameraZoomed, Selected(SelectFilter), PreviewOpened, Submitted(CommandType),
    ActionOffered(ActionKind), ActionRefused(CommandType), EndDayPressed, AllUnitsDone,
    // combinators
    All(Vec<Trigger>), Any(Vec<Trigger>),
}
```

- The file lives beside the mission (`aok-engine/data/missions/tutorial/NN_name.script.ron`) so tests can check it (§8), but the engine never reads it. `aok-gdext` loads it and exposes it as JSON: `get_lesson_script(mission_id) -> String`.
- **The frontend matches every trigger**, engine and UI alike, since it already receives every `GameEvent` from `submit_command`, `ai_step` and the view. This replaces §22.3's "aok-gdext matches triggers"; the trigger set is a superset of §22.3's `DialogTrigger`.
- Step state (which step, which reactive steps have fired) belongs to the frontend. It is kept beside the save (`<slot>.tutorial.json`, the same pattern as Claude seats in `session.gd`), so loading the morning auto-save resumes the script at that morning's step.
- `InSight` is evaluated on the view after each refresh; the rest come from events or UI callbacks.

### 7.4 Maps

Lesson maps are ordinary map files (ARCHITECTURE.md §23.1) in `Maps/tutorial/`. `Session.list_maps()` reads only `Maps/`, so they stay out of the freeplay list; `tests/maps.rs` is extended to load `Maps/tutorial/` too. Each lesson map has exactly as many starting positions as the mission has players; in missions player *i* takes position *i* (§23.2).

### 7.5 Frontend

New and changed scripts:

| File | What |
|------|------|
| `frontend/tutorial/tutorial_menu.gd` | The lesson list (§3), progress ticks, Play any lesson. |
| `frontend/tutorial/advisor.gd` | The advisor box, Explain, Hide, the Help list (§4.2). |
| `frontend/tutorial/coach.gd` | Tile marks on the board (drawn in `board.gd`'s overlay pass), control marks on the HUD, the off-screen arrow (§4.3). |
| `frontend/tutorial/director.gd` | Runs a lesson script: matches triggers, advances steps, nudges, saves step state (§7.3). Also runs advisor tips (§6) in ordinary games, from a built-in tip script. |
| `frontend/session.gd` | `start_mission(id)`; `profile` load/save. |
| `frontend/game/game.gd`, `hud.gd` | Emit the UI signals the director listens for (`camera_moved`, `selected`, `preview_opened`, `submitted`, `end_day_pressed`, `action_refused`); register HUD controls by id for marks; results cards for missions (§3); an Objectives panel. |
| `frontend/menu/menu.gd` | The Tutorial button, the first-launch banner, the Advisor tips checkbox. |

`game.gd` and `hud.gd` gain only signals and the objectives panel; they hold no tutorial logic.

**Profile:** `user://profile.json`: `{ "tutorial": { "completed": ["01_road", …], "tips_enabled": true, "tips_seen": ["unit_cap", …], "first_launch_done": true } }`, the `PlayerProfile` of ARCHITECTURE.md §22.4 in its first form. On the web build `user://` is browser storage, as saves already are.

### 7.6 Text

- Lesson text is written fresh for mouse and keyboard, drawing on the original's lines (cited by id above). The original's control references (A button, stylus, X button, top screen, Empire Menu) are rewritten for this UI.
- **Lines not to reuse,** because this game differs:
  - Resting (1169–1178): units do not heal on buildings here (cut in the original too, `ROM Findings/cut_content.md` §4a.8).
  - Units in Towers gaining defense (1148) and anything else about garrisoning: the garrison bonus is out of scope.
  - Blinding Faith lowering Defense (1738): it has no effect (REQUIREMENTS.md §8.3).
  - Hero powers needing a Church or Wonder (1741): no shipped power has that condition.
  - Empire Points, Bonus Items, Mission Goals in the Empire Menu (1196–1216), the Empire Review (1370–1392) and the Mini-Map (1697–1716): this frontend has none of these screens (the Scores board and the top bar stand in for the Empire Review).
  - Mercenaries costing "slightly more" (1139): the surcharge is +50 gold (REQUIREMENTS.md §5.9).
- All advisor text lives in the script files, not in GDScript, so it can be edited and, later, translated.

---

## 8. Testing

- **Lesson solutions** (`aok-engine/tests/tutorial.rs`): each lesson has a solution, a list of commands that wins it, kept beside the mission (`NN_name.solution.ron`). The test sets the mission up, plays the solution (the scripted sides play through their controller), and asserts: the mission is won by the expected day; no primary objective is met before the solution's last relevant command; each bonus objective in the solution is met. A rule change that breaks a lesson fails this test.
- **No dead ends:** for each lesson, the random-play harness (`tests/random_play.rs`) plays 200 random games for 15 days and asserts that every game ends in a win, a loss by `UnitSurvives`, or a state where the objectives can still be met (enough resources or income for the remaining buildings; enemies still reachable). It finds lessons a player can make unwinnable without losing, which then need a loss condition or an advisor restart offer.
- **Script checks** (same file): every trigger, mark and offer in a script refers to an objective, unit kind, building kind, tile or control that exists; every tile mark is on the map; every speaker has a portrait key.
- **Autoplay:** `godot --path . -- --autoplay --mission=tutorial/01_road --shot=out.png` plays a lesson's solution through the UI (frontend/dev/autoplay.gd) and captures the advisor and coach marks for review.
- **Playtests:** each core lesson is timed with people new to the game; target 5–10 minutes, no one stuck for more than a minute without the nudge appearing.

---

## 9. Implementation Order

1. Engine: `MissionConfig`, objectives (§22.2 plus §7.1), mission match end, `Dormant` and `Scripted` controllers, spawns. Tests with a toy mission.
2. aok-gdext: `new_mission`, `get_lesson_script`, objective state in the view.
3. Frontend: director, advisor box, coach marks, objectives panel, results cards, profile, Tutorial menu.
4. Lessons 1–3 (maps, missions, scripts, solutions), playtest, adjust.
5. Lessons 4–5, then 8.
6. Advisor tips (§6).
7. Lessons 6–7.

Steps 1–2 are also the campaign system's foundation; the campaigns later reuse all of it.

---

## 10. Open Questions

1. **Lesson 1's Chinon as an ally.** A passive ally keeps the player from owning the destination. Alternatively the gate is a plain tile marker drawn by the frontend. The ally is more natural on the map but needs allies in missions; the marker needs nothing.
2. **Voice and sound.** The original's advisor is text only. A short "advisor speaks" sound per box (as the notification sound) is assumed; voice is out of scope.
3. **Hotseat tips.** Per-seat tips (§6) assume each seat has its own profile; with one profile on one machine they are per-machine. Acceptable for now.
4. **Lesson 8's map.** A hand-made map is easier to tune for a fair, readable first game; a pinned generated seed shows players the random maps they will mostly play. Decide at step 5 after playtests.
