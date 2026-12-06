# The DS AI (Attila / Ave / Turtle), from the ROM

Source: arm9 decompilation in `../Decomp` (see its `notes/`). Addresses are arm9 RAM.
Player record: +0x4380 gold income, +0x4384 gold, +0x4388 food income, +0x438c food, +0x4390 age (1 = Dark).
Q8 = fixed point, 256 = 1.0.

## 1. Classes and per-turn pipeline

`AIManager` (one per AI player; RTTI `9AIManager`), turn driver `FUN_02170dec`, a state machine
spread over frames:

| state | call | what |
|---|---|---|
| 1 | `FUN_02161908` (InfoManager) | prepare influence/attackability maps ("prepare info time") |
| 2 | `FUN_0215c474`, `FUN_0214cd04`, `FUN_0214d210` | info, **market trading**, **strategy rules** |
| 3 | `FUN_021564c8` (AIResourceManager) | **age up / choose and execute resource-tree items** |
| 4 | `FUN_02146b28` (TacticalManager) | **projects: unit moves and attacks** |
| 5 | `FUN_02156198` | train units |
| 6 | | end turn |

AIManager fields: +4 AIResourceManager, +8 StrategyManager, +0xc TacticalManager, +0x10 player id,
+0x1c personality block (copied with `FUN_0214a90c`).

## 2. Personalities (data)

Table at arm9 0x0219e7b8: 9 × `{name, sdbm(name), game file}`. Files are property trees (game file id →
data file via the u32 pair table at 0x2197730 - 0x72c*8). Loader `FUN_0216f2cc`.

| key | field | Att1 | Att2 | Att3 | Ave1 | Ave2 | Ave3 | Tur1 | Tur2 | Tur3 |
|---|---|---|---|---|---|---|---|---|---|---|
| bca178bb | +0x20 **aggression** (Q8) | 256 | 256 | 256 | 128 | 128 | 128 | 51 | 64 | 89 |
| 31a7c76f | +0x24 **skill** (Q8; rises with difficulty) | 102 | 153 | 230 | 153 | 204 | 256 | 256 | 256 | 256 |
| dd3be10a | tact+0xd9 bool: sites (§5a). Set: flags rebuilt only once explored, resource sites may be unexplored; clear (Easy): the reverse | 0 | 1 | 1 | 0 | 1 | 1 | 0 | 1 | 1 |
| bcde71b1 | tact+0xd8 bool: Hard sees Wonders and relics through fog (else only explored relics) | 0 | 0 | 1 | 0 | 0 | 1 | 0 | 0 | 1 |
| 17e99d5d | +0xa8 cheat: income bonus | 0 | 10 | 20 | 0 | 10 | 20 | 0 | 10 | 20 |
| 433ea1c2 | +0xaa cheat: unit-cap bonus | 0 | 1 | 3 | 0 | 1 | 3 | 0 | 1 | 3 |
| 439a6384 | per-age {a,b,c} Q8 (only age-slot 0 given: 89, 76, 76) | | | | | | | | | |
| likes (91cd6f87) Military | +0x78 | 4 | 4 | 4 | 1 | 1 | 1 | 1 | 1 | 1 |
| Economic | +0x7c | 2 | 2 | 2 | 1 | 1 | 1 | 3 | 3 | 3 |
| Improvement (07d01ebb) | +0x80 | 1 | 1 | 1 | 1 | 1 | 1 | 3 | 3 | 3 |
| Aggressive | +0x84 | 5 | 5 | 5 | 1 | 1 | 1 | 1 | 1 | 1 |
| Defensive | +0x88 | 1 | 1 | 1 | 1 | 1 | 1 | 5 | 5 | 5 |
| Infantry / Ranged / Cavalry / Siege / Monk | +0x8c..+0x9c | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |

The like slots are matched by tag hash (table 0x0219fc54): Military, Economic, 07d01ebb, Aggressive,
Defensive, b9f2ae79 (INF), be5a3847 (RGD), b6f14e50 (CAV), 8973a685 (SIEGE), 0d84dd8c (Monk).

**Favourite class**: at load, `r = rand % 5`; if r != 4 the favourite is slot 5+r (INF/RGD/CAV/SIEGE,
1/5 each) and that like gets +1; 1/5 of games have no favourite (`FUN_02171608` returns 0).

`SetAICheatsCommand` is posted with (+0xa8, +0xaa): the AI's income bonus (player +0x4558, added to
both incomes, never below 0; `Player::ComputeIncome` 0x020ff94c) and unit cap bonus (+0x455a).

## 3. Resource tree (economy)

Root file `66c1032d` (game file 0x731) = `{load Army, load Building, load Research, AgeUp}`; the loads
are game files 0x72e `3c5a1988` (Army), 0x72f `6b2f80bf` (Building), 0x730 `e95cb7a6` (Research).
(`0296276b` is an older combined tree, not used by the AI turn.)

Every node has a weight `w` (+8, Q8) set by strategy, a score (+0x1c) and `p` (+0xc = score / parent score).
`FUN_02155034(node, w)` sets w (clamped 0..256) and rescales the siblings so the group still sums to 256;
`FUN_02154fdc(node, f)` = set(w × f).

Per turn, before strategy (`FUN_021704ac`): Army 0.4, Building 0.3, Research 0.3, AgeUp 0 (table
`FUN_02190288`; the per-age personality slots are never used past slot 0); Hero 0.5, Mercenary 0.047,
Support 0.047; each unit class group (INF cc9bf7bd, CAV 59fe3c3a, RGD abb3c017, SIEGE dbec8c9d, Monk) =
0.4 × like(class) / Σ likes(INF,RGD,CAV,SIEGE,Monk).
Then `FUN_0216f868`: each building leaf's score is computed (`FUN_02151b70`) and its w = score / group sum;
the groups (food = Mill+Farm, ResourceBuilding = Mine+food, Army_Building, research buildings
Blacksmith+University) get w = group sum / total.

Building score (`FUN_02151b70`) = base `8026e6e6` + 2 if the building's tag is the favourite class +
`48b0809c` if the player owns none. Building data (`6b2f80bf`):

| building | base | if none owned | max | tag |
|---|---|---|---|---|
| TownCenter | 10 | | (TC cap) | |
| Tower | 2 | | | |
| Wonder | 5 | | 1 | |
| Mine | 15 | | | |
| Mill | 9 | | | |
| Farm | 6 | | | |
| Barracks | 5 | | 5 | INF |
| Archery_Range | 5 | | 5 | RGD |
| Stable | 2 | | 5 | CAV |
| Siege_Workshop | 5 | | 5 | SIEGE |
| Church | 5 | 5 | 3 | |
| Castle | 4 | 7 | 4 (castle cap) | |
| Market | 4 | 5 | 3 | |
| Blacksmith | 10 | | 1 | |
| University | 8 | | 1 | |

Research score (`FUN_02150aa8`) = base `8026e6e6` + Σ benefits + Σ over tags (like[tag]; for the four class
tags only +2 when it is the favourite). A benefit (`2df23d50`) was meant to add `mult × count(object) / div`,
but the leaf ctor (`ResearchTreeLeaf::ctor` 0x021511f4) reads the object under key 42d8bb23 while the data
uses 13ac2e7f, so the object is always 0 and each benefit adds just `mult` (**ROM bug**). Picked at random
weighted by score among researches currently possible (`FUN_02154180`).

### Choosing (`FUN_0214f3c4`, `FUN_0214f754`, `FUN_02154334`)
Up to N picks per turn: N = 10 if the age-up reserve is affordable (or no reserve), else 2. While the
reserve is not affordable, picks stop once their total cost ≥ (gold income + food income) / 2.
Each pick is a random walk from the root:
- a node's forced requests (`FUN_021545d0`, list +0x44) come first (first unblocked one);
- Root while the age-up reserve is not affordable → Army only;
- the food group → Farm, or Mill when Farm is blocked;
- Research → weighted by research score;
- otherwise weighted random over children by `w×100/256`, ×4 for an Army_Building child, Monk or SIEGE
  group whose p = 0 (none owned yet).
A leaf is kept only if `FUN_02152fd4` passes: age, required building present and free, required research,
unit cap, per-type maximum / TC / Castle / Wonder caps, civ, not locked, a build site exists.
Blocked subtrees: Building when villagers ≤ queued builds; Army when at unit cap; Research when the
player cannot research now.

### Age up (`FUN_021564c8` state 0)
If eligible (techs done), reserve the next age's food/gold; age up as soon as affordable (the market is used
to cover a shortfall, `FUN_02156a64`).

### Market (`FUN_0214cd04`)
Only when food or gold ≥ 800 and not both > 1200: sell the larger in 100s while it exceeds the other by 400.

Correction to the market rule (`FUN_0214cd04`, verified in the disassembly): it computes food/gold (Q8). Only when
food ≥ 801 or gold ≥ 801, and not both > 1200. The gold→food branch needs that ratio < 0, so it is dead code.
The live branch: if food/gold > 2.0 and food > 800, buy 100 gold at a time while food > gold + 400 and food > 800.

## 4. InfoManager counters and maps
`FUN_0215c474`: count[owner][category] over all objects, category = obj+0x54 (0 INF, 1 RGD, 2 CAV,
3 SIEGE, 4 BUILDING). Used by research scores (benefit objects INF/RGD/CAV/SIEGE), strategy and tactics.
`FUN_02160430` (per player, at turn start): for each live combat unit but Villagers, ships and trade carts, every
tile it can strike this turn (`FUN_020ddefc`: reach with full move points, plus range) gets
max(ATK × HP) in map +0x128; melee units also in +0x12c. Choke point (`FUN_020cdcdc(unit, tile)`): blocked
both E and W, or N and S, or NW with any of E/SE/S/NE/SW, or NE with any of W/SW/S/NW/SE; blocked = the unit
cannot enter (move cost outside 1..5) or terrain id 2 (Mountains) or 5 (Swamp). A first test against map points
(map +0x2e0, hash bebed10c; unit-kind blockers from campaign map files) has no equivalent here.

## 5. Strategy rules (`FUN_0214d210`, each turn after the base weights)
In order (w = node weight; ×f = `FUN_02154fdc`; "request X" = forced pick of X at the next walk unless
one is queued or under construction):
1. No Town Center: request TownCenter (unless one is being built) and stop.
2. Gold income and food income both ≤ 250: ResourceBuilding ×1.5; Research w = 0 unless
   rand%100 ≤ Research's pick value (w×100/256, about 30).
3. Both incomes < 601: if no Barracks/Range/Stable/Workshop and both incomes > 200, request Army_Building;
   with none of them also Church, Market, Blacksmith/University w = 0; < 3 of them → Tower w = 0;
   < 4 → Wonder w = 0.
4. Maximums (node +0x28): Villagers 4 (unit cap ≤ 16) / 5 (≤ 25) / 6; Monks 5.
5. No site for a Barracks (`FUN_0215f5ac`), no TC being built and no TC request: TownCenter ×3.
6. Food income ≤ 200: request the food group (Farm/Mill) unless a Farm or Mill is queued.
7. Own building count < 10: Building ×(2 − count/10).
8. Gold income + food income < 1200: ResourceBuilding ×(2 − sum/1200).
9. Gold income ≤ 100: request Mine.
10. Either income > 250: Mine w = food/(food+gold) (stock share: more food → more Mines).
11. world+0xf4 < 8 (read as the day/round): ResourceBuilding ×1.05^(8 − n).
12. At unit cap, cap not fixed, cap < 40: request ResourceBuilding, TownCenter ×3.
13. Wonder victory (world+0xfc == 1): if a Wonder is possible and none is being built, request it
    when both incomes > 300 or stocks cover its cost.
14. Wonder being built: reserve its cost + 500; else a Castle being built: reserve + 300.
15. Standing (`FUN_0214c8bc`): +8 = own military score / the leader's, +0xc = own economy score / the
    leader's (leader = the enemy with the highest military + economy). Economy ≤ ½ × military:
    ResourceBuilding ×1.3, Support ×1.3; military ≤ ½ × economy: Army ×1.3, Army_Building ×1.3.
16. Aggression > 0.8: Army ×1.3, Army_Building ×1.3, Support ×0.9, Tower ×0.1.
    Aggression < 0.4: ResourceBuilding ×1.4, Support ×1.2, Tower ×2.
17. Incomes both > 600 or stocks both > 2000: no Castle yet → Castle ×2 (when not building a Wonder).
18. Stocks both < 1200 and incomes both < 350: Castle w = 0.
19. Town Centers ×2 when gold ≥ 1201 and food ≥ 1001, or when we have fewer TCs (+ being built) than the
    leading enemy.
20. Enemy cavalry (sum over enemies) > own Spearman+Pikeman+Elite_Pikeman: infantry ×1.5, Spearman ×2,
    request Barracks if none.
21. No enemy has a building: Battering_Ram w = 0.
22. Rebuild on flags. world+0x2c8 is the list of placeables (`Placeable::Create` 0x020c5c08: WHEAT 0,
    GOLD 1, RELIC 2, RUINS 3, SHEEP 4, GOLDBAG 5, **TOWNFLAG 6**, **MILLFLAG 7**, BUILDINGFLAG 8,
    FARMFLAG 9). A TOWNFLAG is dropped where a Town Center is destroyed (`TownCenter::OnDestroyed`
    0x020d24d4), a MILLFLAG where a Mill is (`ResourceBuilding::OnDestroyed` 0x020d2ed8). For each, in
    list order, of any owner: TOWNFLAG, with no TC BUILD project, no TC request and rule 5 not fired
    this turn: if a villager in no project (unit +0xb4 = 0) is within 15 tiles (Manhattan), request
    TownCenter. MILLFLAG, with no Mill BUILD project or request: likewise request Mill, and stop.

## 5a. Sites (`FUN_0215cf20`, the BUILD project's site chooser; `FUN_0215f5ac`, "has a site")
`FUN_0215f5ac(kind, player)`: Town Center, Castle, Wonder → always. Mill/Mine → a WHEAT/GOLD placeable not
claimed by a project (`FUN_02147da4`) with no building. Others → a placeable tile (`Player::CanPlaceBuilding`)
on an offset of an own Town Center (Farm: own Mill); offsets are the 4 cardinals, the 4 diagonals for a Tower.

`FUN_0215cf20(out, kind, villager)`, the reference tile being the villager's:
- TC / Mill: first the TOWNFLAGs / MILLFLAGs (dd3be10a set: explored ones only). A flag is chosen when the
  villager stands on it or has a path of 1–19 steps (`FUN_02161c60`) and no other BUILD project is on it.
- TC: candidates are the tiles the villager reaches this turn (`FUN_020d17b0` → `FUN_01ffc290`, flood order)
  that are placeable and at least 7 from the Town Center (any owner) nearest the villager. Score = number of
  cardinal directions d (paired with diagonal e: W–NW, E–NE, N–SE, S–SW) where c+d, c+2d and c+e hold no
  WHEAT or MILLFLAG, and c+d has no building, allows "other" buildings (terrain +0x1f), is not dangerous for
  the villager and holds no WHEAT, GOLD or MILLFLAG (`FUN_020e6004` = placeable of a type at a tile). The
  first best wins; 4 stops the search.
- Mill / Mine: WHEAT / GOLD placeables (dd3be10a clear: explored only), not claimed, no building, no other
  BUILD project; the nearest to the villager that is not dangerous, else the nearest. (A test for an adjacent
  Farm with HP < 0 is dead code.)
- Castle / Wonder: reachable tiles that are placeable; for each, the loop over own live TCs/Mills sets the
  result to the candidate whatever the distance test says, so the result is the **last** placeable reachable
  tile (if the player has a TC or Mill).
- Others: Farm → own Mills' cardinals; Tower → own TCs' diagonals; the rest → own TCs' cardinals. In bounds
  (`FUN_0215c0e0`), placeable; the nearest not dangerous, else the nearest.

Danger (`FUN_020cf444(unit, tile)`): Σ over enemy-team players of their threat map (§4) at the tile >
unit DEF (+0x84) × HP / 10.

## 5b. Villager projects (TacticalManager `FUN_0214851c`, states 0–6, one per frame)
Projects (factory `FUN_0216f170`): 0 MOVE, 2 BATTLE, 3 PROTECT, 4 BUILD, 5 CAPTURE, 6 CAPTURE_RELIC,
8 REPAIR (1 and 7 are not implemented). A unit's project is at unit +0xb4.
- State 0: free lists of own units in no project: villagers (+0x1c0), Monks (+0x194), the rest but trade carts
  and ships (+0x168). A Monk in a battle project carrying a relic gets a CAPTURE_RELIC project to an own
  Church without a relic.
- State 1: every BUILD/CAPTURE/REPAIR project without a live villager: with no site, the first free villager
  is attached just to choose one (§5a); with a site, the free villager nearest it (Manhattan,
  `FUN_0215c2d8`) joins; a Mine/Mill project still without a site takes the first free villager.
- State 2: the attack decision (§6).
- State 3: free Monks: while no CAPTURE_RELIC project exists, the relic (placeable type 2, not carried)
  with the shortest path (≤ 40 steps; explored only unless bcde71b1) gets a CAPTURE_RELIC project; with no
  relic, the free Monks join the PROTECT project.
- State 4 (`FUN_0214a9d4`): each own building that is unfinished, or finished with HP ≤ 99 and a repair the
  player can pay, without a REPAIR project, gets one with the nearest free villager that has a path.
- State 5, each free villager: (a) on a WHEAT/GOLD/MILLFLAG tile: if the age-up reserve and the Mill/Mine are
  affordable, a BUILD project there; else nothing. (b) Else the first tile it reaches this turn that is not
  dangerous, where it can place a Farm and no BUILD project is: a BUILD Farm project. (c) Else the nearest
  GOLD/WHEAT/MILLFLAG/GOLDBAG/SHEEP/RUINS with no building or unit on it within Manhattan 10 and path ≤ 50
  (`FUN_020cd98c`; a MILLFLAG wins at once): a BUILD Mill/Mine project if it reaches it this turn and can pay,
  else a MOVE project toward it.
- BuildProject update (`FUN_02159d84`): a TC/Wonder/Castle at its cap ends; a TC/Mill site with a building
  ends; a site that is unset, not placeable by the villager, built on or dangerous is chosen again (none: the
  project ends); the villager walks there (`FUN_021570d8`; it cannot and cannot build: the project ends) and
  posts BuildCommand when it stands on the site and can pay.

## 6. Attack decision (`FUN_0214851c` state 2)
Five battle projects + one home project (a battle project with +0x10c clear; §9).
- A battle project whose members (HP > threshold) are < 4 and fewer than the enemies around it is disbanded.
- strength(team) = Σ (unit+0x80 + HP) over combat units that are not Villagers.
- Attack when own strength > 1.2 × enemy strength. Otherwise: attack if the AI has no buildings
  (outside missions: no villagers and no buildings); with fewer than 3 buildings never (this rule is
  skipped in campaign missions, world+0xf0 == 1); else attack with probability aggression
  (rand%100 < aggr×100/256).
- Wonder victory: attack when the highest-progress Wonder (visible; Hard AI sees through fog) is an enemy's.
- Even when attacking, wait while own healthy military < min(enemy military, 4 + 6×(1 − aggression)).
  The factor reads personality +0x20 (aggression; the copy `FUN_0214a90c` of AIManager +0x1c, field +4),
  not skill: an earlier reading of this note had skill. Own units counted: HP > 30, and in a project or
  HP > 90; enemy units: HP > 30, all of them (not fog-limited).
- The attacking project is picked at random 0..4 when none is active or the active one has > 10 members.
- Free military: HP below the project's threshold → protect project; else → the chosen project (attack)
  or protect. Monks likewise, except the first one is kept for relics while < 2 relic projects exist.

## 7. Battle projects and unit decisions
Project types (`FUN_02157030` names): 0 MOVE, 1 GROUP_MOVE, 2 BATTLE, 3 PROTECT, 4 BUILD, 5 CAPTURE,
6 CAPTURE_RELIC, 7 FINISH_BUILD, 8 REPAIR. Project HP thresholds (ctor `FUN_0216e5d8`): +0xfc = 30 (low),
+0x100 = 90 (healthy).

Battle mode (`FUN_0216d78c`): attack when own strength > enemy strength × (1.5 − aggression), else 10%
attack / 90% regroup at the gathering point (full rule in §9). The factor is aggression (+0x20, read as
field +4 of the `FUN_0214a90c` copy at sp+0xcc, `ldr [sp,#0xd0]`), not skill as first noted.

Retreat (`FUN_02168e58`): a unit at HP ≤ 30 (battle) or < 90 (protect, gathering) retreats unless the enemy
team's strength < its HP × attack ("decided not to get heal") or the nearest enemy cannot reach it ("seems safe
nearby"). It goes to the nearest reachable own Church/healing building not occupied, else the nearest own
building, else away from the leader.

Attack score (`FUN_0216613c`, per attacker × target, from the tile it would strike from; simulated with
`Combat::ResolveBattle`):
- s = dmg_dealt × (target+0x80 + target cost) − dmg_taken × (attacker cost);
- attacker would die: s −= 5×cost + 1000, and −5000 more unless the project is in gather mode;
- no damage dealt: −99999 (never);
- +200000 for a priority target (Wonder in Wonder-victory games);
- s ≤ 0: stop here;
- target is a ranged combat unit: ×3, unless the attacker is ranged and own melee map (+0x12c) at the target > 2500;
- target is a building or a Villager (not priority): ×0.1;
- ranged attacker with no reachable tile within its range of itself (`FUN_02161050`, `FUN_020d12e8`): ÷5;
  a project with priority targets (+0xac) returns −99999 for any other building or Villager;
- target dies: building +5000 (+99999 for siege), unit +30 × target cost;
- target in a choke point: ×5 for its tile and for each cardinal neighbour that is one (`FUN_020cdcdc`);
- a Farm with a Mill on a cardinal neighbour: −500 if the attacker's side can strike the Mill this turn
  (map +0x128); a town building (not TC/Wonder/Castle/Mill/Mine) with a TC on a cardinal neighbour: 0 if the
  side can strike the TC; with no such Mill/TC (an inactive building): −99999 while the enemy has a unit or
  a Town Center, else −50000; TC and Mill ×3;
- Monk carrying a relic ×10; Villager on an unfinished building ×10;
- finally s > 0: building with HP < 90 → +8000, else + rand % 8000.

Target choice (`FUN_021682d8`): the best score above −99999, i.e. any target it can damage, even at a loss;
a hero declines targets scoring below −8000.

Unit update in a battle project (`FUN_0216aa98`): retreat (§7), a Monk's own logic, move toward the goal, then
attack the best target; with none, a hero uses a power: `HeroPower::AIChoosePower(hero, attacking)`
0x020d8250 returns the first usable power, except that when the project is not attacking it skips "enemy"
powers and "friendly" powers with an attack bonus (record +0x18c type, +0x192 att).

Monk in a battle project (`FUN_02167d9c`): heal the nearest member with HP < 20, else < 50; else, in an
attacking battle project (not PROTECT), convert the enemy of the project with the largest HP × cost; else heal
the nearest member with HP < 90.

## 8. The port (`aok-engine/src/ai/ds/`)
Personalities `DsAttila`, `DsAve`, `DsTurtle` (menu: "Attila (DS original)"…; CLI: `attila-ds`…). This game's
own AIs keep their behaviour; the menu shows them as "Attila-Eon"… The difficulty picks the ROM file
(Easy = 1, Medium = 2, Hard = 3). The ROM's cheats (+0/10/20 income, +0/1/3 unit cap) always apply to a DS
seat, on top of the match setup's (`PlayerConfig::effective_ai_cheats`).

Like the ROM, the port reads the whole state for its economy; it checks exploration only where the ROM does
(relics, flags, resource sites). Its army knows only the enemies it can see, except at Hard (`FUN_0216d00c`). Modules: `data` (§2–3 tables), `info` (§4 maps, danger, choke points, path steps), `economy`
(§3, §5 including rule 22), `sites` (§5a), `mod` (§5b projects, turn order), `tactics` (§6–7).

Ported as decoded: personality data and flags, favourite class, resource tree (data and weights), strategy rules
1–22, picking, age-up reserve with Market top-up, the Market rule, the cheats, the site chooser and site test,
villager projects (BUILD, REPAIR, MOVE; free villagers to resources, Farms and pickups), CAPTURE_RELIC, the
five battle groups and the home group with their targets, break-ups, leader, destination and exploring (§9),
the attack decision (§6), battle mode, the attack score (with choke points and the Farm/town-building rules),
target thresholds, retreat (§9), the Monk's heal/convert order and the hero-power chooser.
Approximated (our engine differs): unit movement uses this game's pathfinding; a Monk's "project members" are
the own units within its reach; a Wonder's progress (+0x5c) is taken as complete first, then rounds counted,
then HP; flags and placeables are taken in tile order (the ROM's list is in creation order); the map-point
choke test has no equivalent; a ranged attacker always has a tile to shoot
from (its strikes are scored from tiles it reaches), so the ÷5 never applies; a villager project that makes no
progress for 6 rounds is dropped (the ROM retries; in missions the port keeps it too).

## 9. Battle groups, unit orders and campaign missions (world +0xf0 == 1)
**Seats.** `Player::SetType` (`0x0210119c`) gives every AI seat an AIManager; `AIManager::ctor`
(`0x021717b4`) sets personality table[0] = Attila1 (Attila, Easy). Only the SetPersonality action (6,
`0x020c7a60`; maps 2790030a–c only) changes it. Joan seats 1+ are therefore `Ai(DsAttila, Easy)`.

**Script orders** (`Script::RunAction` `0x020c9f44`) become TacticalManager projects of priority 10. The AI
hands out only units in no project (unit +0xb4 == 0), and adding a unit to a project takes it out of its old
one (`0x0216e1a4`).

| Action | Queue / exec | Project |
|---|---|---|
| 0xf `AiMove` | `0x020c6e9c` / `0x020c6d34` | New GROUP_MOVE (battle type 1) to a point; arg3 == 0 sets +8: each unit is released after one update |
| 0x11 `AiAttack` | `0x020c6ad0` / `0x020c692c` | BATTLE (type 2) found by tag or made; group B's objects become priority targets; ends when the last dies (`0x0216de34`) |
| 0x13 `AiGuard` | `0x020c6620` / `0x020c63f8` | PROTECT of the first live object tagged B (+0x114); AI owners only; ends when it dies (`0x02165184`) |
| 0x14 `AiGuardPoint` | `0x020c6348` / `0x020c6124` | PROTECT of a point (+0x118) |
| 0x15 `AiBuild` | `0x020c5f48` | BUILD: the group's first unit, a kind, a site |

Ending a project frees its members (vt+0x18, `0x0216dfc0`). 0x2a `SetFocus` only moves the camera
(player +0x4554).

**BattleProject::Update** (`0x0216d78c`). State 0 picks the mode: type 1 gathers; the home project (+0x10c
clear) attacks only when an own building is threatened (`FUN_0216cc1c`); else attack if an enemy
stands where own melee units can strike (+0xd8 list); else if own > enemy × (384 − aggression)/256; else if an
own building has EnemyThreatAt > 10; else if a member is threatened (`FUN_0216cb4c`) and own > enemy × (307 −
aggression)/256 (`DAT_0216dd48`); else 10% attack. State 2: with known enemies (`0x0216d00c`: alive and visible; Hard sees
through fog) or type 1, gather heads for the destination and attack runs AttackMode; with none, the units
explore (`0x0216af4c`: the nearest of five remembered sightings not in view (`0x0214b22c`, filled by
`0x0214b0c4`, 5-tile spacing); else `FUN_020cc778`: with tact +0xd9 set (Medium, Hard) nothing, else of the
tiles the unit reaches this turn the farthest never explored, else the farthest not in view, else the
farthest; the path is cut short before an enemy unit or building (tile status 2/3, `0x0215c5a8`)).

**Groups** (`FUN_0214b494`): five BATTLE projects (+0xb8..+0xc8, priority 3, +0x10c = 1) and a home project
(+0xcc, priority 6, +0x10c = 0). Groups 1–4 each may hold a target building (+0x110): `FUN_02145ecc` gives a
newly revealed enemy building (`FUN_020ee574`; at Hard also one built out of sight, `FUN_0214621c`) to the
last group among 1–4 with none, unless any group's target is within 6 tiles; it is cleared when the
building is destroyed (`FUN_0216de34`) or turns friendly. State 2 of `FUN_0214851c` each turn: empty the
home group; break up any group with < 4 members of HP > 30 that are also fewer than its known enemy units of
HP > 30 (not Villagers), and if it was the attack group (+0xfa) do not attack this turn; the attack decision
(§6); when attacking with no attack group or one of > 10, pick `rand % 5`, group 0 if that one has no target;
units in no project go to the attack group (HP ≥ 90, when attacking) or home. Monks likewise, the first held
back for relics while < 2 CAPTURE_RELIC projects.

**Leader** (`FUN_0216cf1c`, recomputed on every `FUN_0216cfdc`): the last member with HP > 30 and more than 5
move points left (+0xf7), else the first member.

**Destination** (`0x0216bb7c`, per member as it acts): the leader's tile when the leader has moved (+0xf9) or
acted (+0xc7), or when no own unit with ATK > 50 that has not moved stands within 3 tiles of it; else the
nearest known enemy unit that is not a Villager, else the known enemy the list scan keeps (a closer one, or
any one while the pick is a building); a priority target that is visible (any, at Hard) overrides; with
none, the group's target building (+0x110); else the leader's tile. Its non-mission branches (fewer than 6
buildings, Wonder) are skipped.

**Attack score** with priority targets: +200000 on a listed target; −99999 on unlisted buildings and villagers.

**Guard** (`InterceptUpdate` `0x02164bf4`): retreat; Monks their own logic; each known enemy combat unit the
member can strike is skipped if it cannot strike the point, is no nearer the point than the member, and the
detour is over 5; score ×10 if it can strike the point, ×5 if nearer; the last above −99999 is attacked
(constant `0xfffe7961`). Else at HP < 30 AttackMode, else back to the point.

**Retreat** (`0x02168e58`), characters = heroes and the C_ units (`FUN_020cc5b4`): a side with no buildings
does not retreat unless the unit is a character in a mission; a character retreats at HP ≤ 49 attacking, and in
a mission at HP ≤ 69 when its project has ≤ 3 members; "decided not to get heal" does not apply to characters.

**Elsewhere:** attack decision (§6) attacks with no buildings and skips the "< 3 buildings" rule; no Wonder
logic; no heroes trained (`0x02150360`); a BUILD project is not ended when the builder cannot reach or cannot
build (`0x02159d84`), only by the seat's can't-build switch (player +0x43b5).

**Port** (`script.rs` `ScriptProject`, `mutation/script.rs`, `ai/ds/mod.rs` `assign_groups`,
`member_commands`, `ai/ds/tactics.rs` `group_plan`, `project_plan`, `leader`, `project_destination`,
`attack_decision`, `guard_commands`, `explore_commands`). The groups run in every DS game; only the branches
the ROM gates on world +0xf0 differ. A GROUP_MOVE with release
frees its units at the seat's turn end: the ROM frees each after its first update, which comes to the same.
Left out: the leader test's +0xe4 / +0xf0 bit 2 (unknown, taken as true / clear); a save holds no AI state (it is the action
log), so on load `ai::catch_up` plays each DS AI along the log, which rebuilds its memory exactly (projects,
groups and targets, sightings), as the ROM's save does (`TacticalManager::Load`); a seat another controller
had for a while gets a fresh AI.
