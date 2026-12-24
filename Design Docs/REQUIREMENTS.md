# Age of Empires: The Age of Kings — PC Clone
## Requirements Document
**Version:** 1.19 | **Status:** Complete; revised as implementation finds gaps

**Companion documents:** `ARCHITECTURE.md` v1.52, `BACKGROUND.md`

---

## Table of Contents

1. [Introduction & Scope](#1-introduction--scope)
2. [Civilizations](#2-civilizations)
3. [Ages & Progression](#3-ages--progression)
4. [Map & Grid](#4-map--grid)
5. [Buildings & Infrastructure](#5-buildings--infrastructure)
6. [Resources & Economy](#6-resources--economy)
7. [Units & Classifications](#7-units--classifications)
8. [Hero Stats & Powers](#8-hero-stats--powers)
9. [Combat Resolution](#9-combat-resolution)
10. [Monks, Relics & Conversion](#10-monks-relics--conversion)
11. [Technology & Research](#11-technology--research)
12. [Random Events & Ruins](#12-random-events--ruins)
13. [Game Modes & Victory Conditions](#13-game-modes--victory-conditions)
14. [Multiplayer & Networking](#14-multiplayer--networking)
15. [Detailed Mechanics Clarifications](#15-detailed-mechanics-clarifications)
16. [Non-Functional Requirements](#16-non-functional-requirements)
17. [Experimental Mode: Naval Units](#17-experimental-mode-naval-units)
18. [Divergences from the Original Game](#18-divergences-from-the-original-game)
19. [Open Questions](#19-open-questions)

---

## 1. Introduction & Scope

### 1.1 Overview
PC clone of *Age of Empires: The Age of Kings* (Nintendo DS, 2006, Backbone Entertainment / Majesco Entertainment). Target: mechanical parity with the original plus online multiplayer, save-state support, replays, and an in-game message log.

**Platform:** PC (Windows, Linux, macOS)
**Backend:** Rust (pure; no Godot dependencies)
**Frontend:** Godot (GDExtension binding to Rust backend)
**Multiplayer:** Online (one player acts as host) + local hotseat

### 1.2 Scope & Extensibility Goals
- New civilizations: add a data record, no engine changes.
- New campaign missions: external data files, no engine changes.
- Map size: up to 200×200 (original DS: ≤50×50).

**Out of scope (initial version):** end-user modding tooling; audio assets (hooks defined but unused until assets are sourced).

### 1.3 Terminology
- **Turn:** one player's action phase.
- **Round:** one turn for every non-eliminated player, in turn order. The original game and the UI call a round a **day**; durations in days (§13.6) are rounds.
- **Own:** owned by the same player.
- **Allied:** on the same team, owned by a different player.
- **Friendly:** own or allied, i.e. on the same team. A player with no team is a team of one.
- **Enemy:** on a different team.

---

## 2. Civilizations

### 2.1 Playable Civilizations

| Civilization | Hero                   | Art Group        | Resource Bonus               |
|--------------|------------------------|------------------|------------------------------|
| Britons      | Richard the Lionheart  | Britons / Franks | Gold income +5%              |
| Franks       | Joan of Arc            | Britons / Franks | Food income +5%              |
| Mongols      | Genghis Khan           | Mongols/Saracens | Technology Research Discount |
| Saracens     | Saladin                | Mongols/Saracens | Gold income +5%              |
| Japanese     | Minamoto no Yoshitsune | Japanese         | Food income +5%              |

### 2.2 Civilization Differentiation
Each civilization has:
- A unique hero unit with conditional powers (§8).
- A unique special unit trainable from Castles (§5.3).
- Per-civilization cost discounts and upcharges.
- A resource bonus (see below).

All per-civilization data is declared in data records. Adding a civilization requires only a new data record.

#### Cost Deltas
Discounts and upcharges are flat deltas applied equally to food and gold. In the original each civilization gets them from a hidden civ tech granted at game start (`techs.csv`, age 10). The sizes depend on the item:

| Item                                    | Discount (Food / Gold) | Upcharge (Food / Gold) |
|-----------------------------------------|------------------------|------------------------|
| Units                                   | −10 / −10              | +20 / +20              |
| Buildings                               | per building (below)   | none                   |

| Civilization | Discounted                                                                                                          | High-priced                                                                        |
|--------------|---------------------------------------------------------------------------------------------------------------------|------------------------------------------------------------------------------------|
| Britons      | ARCHERY_RANGE (−50), CHURCH (−50), LONGSWORDSMEN, DOUBLE_HANDED_SWORDSMEN, CHAMPIONS, CROSSBOWMEN, ARBALESTERS      | HORSE_ARCHERS, HEAVY_HORSE_ARCHERS, CAMELS, HEAVY_CAMELS, ONAGERS, BOMBARD_CANNONS |
| Franks       | STABLE (−50), CASTLE (−100), KNIGHTS, CAVALIERS, PALADINS, MONKS, ELITE_MONKS                          | CAMELS, HEAVY_CAMELS, HORSE_ARCHERS, HEAVY_HORSE_ARCHERS, SCORPIONS, HEAVY_SCORPIONS |
| Mongols      | STABLE (−50), BLACKSMITH (−75), SCOUT_CAVALRY, LIGHT_CAVALRY, HORSE_ARCHERS, HEAVY_HORSE_ARCHERS       | KNIGHTS, CAVALIERS, PALADINS, CROSSBOWMEN, ARBALESTERS, HAND_CANNONEERS             |
| Saracens     | MARKET (−50), STABLE (−50), LIGHT_CAVALRY, HORSE_ARCHERS, HEAVY_HORSE_ARCHERS, ONAGERS, BOMBARD_CANNONS | KNIGHTS, CAVALIERS, PALADINS, LONGSWORDSMEN, DOUBLE_HANDED_SWORDSMEN, CHAMPIONS    |
| Japanese     | MILL (−30), MINE (−30), SPEARMEN, PIKEMEN, ELITE_PIKEMEN, CROSSBOWMEN, ARBALESTERS, HAND_CANNONEERS                | CAMELS, HEAVY_CAMELS, KNIGHTS, CAVALIERS, PALADINS                                 |

Source: `techs.csv` (civ techs). Only the items listed get a delta. Upgraded variants are listed explicitly where they get one; unlisted line members get none (e.g. Briton and Saracen Militia / Men at Arms, Briton Archers and Skirmishers). Promotion on age advance is free, so a delta matters only when a unit is bought.

**STABLE:** the Frank, Mongol and Saracen civ techs name a building type "Stables", which does not exist, so their −50 Stable discount has no effect in the original (the Stable costs 360 / 240 for everyone). Here the discount applies as intended: those three civilizations pay 310 / 190. (DIVERGENCE §18 #23)

Civ deltas add to the same per-item totals as tech reductions (§6.4).

#### Resource Bonuses
- **Food income +5%** (Franks, Japanese): +5 percentage points on the food income of every building (§5.8). Full-HP results: Farm and Mill 50 → 55, Town Center 25 → 30, Wonder 100 → 105.
- **Gold income +5%** (Britons, Saracens): +5 percentage points on the gold income of every building, not relics (§5.8). Full-HP results: Mine 150 → 160, Town Center 25 → 30, Wonder 100 → 105.
- **Technology Research Discount** (Mongols): −15 food / −15 gold on every tech research, clamped at 0. Age advancement is not discounted.

---

## 3. Ages & Progression

### 3.1 Age Tiers
Dark Age → Feudal Age → Castle Age → Imperial Age

### 3.2 Advancement Requirements

| From Age | Techs from Current Age | Food | Gold |
|----------|------------------------|------|------|
| Dark     | 3                      | 500  | 500  |
| Feudal   | 7                      | 1000 | 1000 |
| Castle   | 11                     | 1500 | 1500 |

Only techs whose `min_age` matches the player's **current age** count toward the threshold. Hidden civ techs (§2.2) never count. Source: `ages.csv`. Age advancement costs are never discounted (the Mongol research discount and Patron of the Arts apply to techs only).

### 3.3 Effects on Advance
**Timing:** advancing works like research (§11.1), as in the original, where Age Up is a research record. The player pays when they choose Age Up at a Town Center; the new age and every effect below take hold at the start of their next turn. Until then the player stays in the current age. Age Up uses the player's one research per turn (§11.1), so no tech can be started in the same turn unless it is cancelled first (full refund, §11.1).

- New buildings, units, and techs become available.
- Promotion: on advancing to age N, each unit with a `promoted_unit` becomes that unit if its own `age` set (§7.3) contains age N−1 but not age N. Promotion is instant and free, at most one step per advance, and the next step is tested against the new unit's ages. Example: Archers (Feudal and Castle) stay Archers in the Castle Age and become Elite Archers in the Imperial Age. HP and `battles_entered` carry over; ATK, DEF, range, move, sight and abilities become the new unit's. Units placed by a scenario that starts in a later age are promoted the same way, age by age.
- Units placed at match start (freeplay starting units, scenario and mission units) start at 100 HP and may act on their owner's first turn. §7.6 applies only to trained units (the original sets 50 HP only in its paid-training path).
- Hero ATK/DEF update to new age values (§8.2).
- Starting a scenario in a later age grants all prior-age techs automatically.

---

## 4. Map & Grid

### 4.1 Grid Specifications
- Discrete rectangular tile grid; max 200×200. (DIVERGENCE §18 #8)
- Each cell holds at most one unit and at most one building.
- Top-down overhead camera.

### 4.2 Terrain Types
All terrain is defined by data records. No terrain-specific logic is hardcoded.

| Field               | Type   | Meaning                                        |
|---------------------|--------|------------------------------------------------|
| `type`              | enum   | Canonical terrain identifier                   |
| `speed_cost`        | u8     | Move points consumed entering this tile        |
| `sight_cost`        | u8     | Sight points consumed looking through this tile|
| `defense_boost`     | u8 (%) | % DEF bonus for occupying unit                 |
| `range_boost`       | i8     | Range modifier (may be negative)               |
| `sight_boost`       | u8     | Sight bonus for unit standing here             |
| `terrain_id`        | u8     | Tileset / rendering hint                       |
| `buildings_allowed` | flags  | Building categories permitted                  |
| `specials`          | flags  | Special movement/combat rules                  |

**Special flags:** `NAVAL_ONLY` (no land unit may enter), `IMPASSABLE` (no unit may enter), `SIEGE_BLOCKED`, `CAVALRY_BLOCKED` (CAV units only; horse archers are RGD and may enter), `PLAINS_CHARGE_BONUS`, `DESERT_CHARGE_BONUS`, `WOODSMAN_BONUS`, `ROUGH` (a SCOUT unit's move cost on this tile is 2, replacing the terrain's Speed).

**Full terrain table:**

| Type            | Speed | Sight | DEF% | Range | Sight+ | Buildings | Special flags                         |
|-----------------|-------|-------|------|-------|--------|-----------|---------------------------------------|
| PLAINS          | 2     | 2     | 0    | 0     | 0      | FMCO      | PLAINS_CHARGE_BONUS                   |
| DESERT          | 2     | 2     | 0    | 0     | 0      | MCO       | DESERT_CHARGE_BONUS                   |
| MOUNTAIN        | 4     | 3     | 40   | +1    | +4     | MC        | SIEGE_BLOCKED, ROUGH                  |
| HILLS           | 3     | 2     | 20   | +1    | +2     | MCO       | ROUGH                                 |
| FOREST          | 3     | 3     | 20   | −1    | 0      | CO        | WOODSMAN_BONUS, ROUGH                 |
| SWAMP           | 3     | 3     | 20   | −1    | 0      | —         | SIEGE_BLOCKED, CAVALRY_BLOCKED, ROUGH |
| OCEAN           | —     | 2     | −1   | −1    | 0      | —         | NAVAL_ONLY                            |
| RIVER           | —     | 2     | 0    | 0     | 0      | —         | NAVAL_ONLY                            |
| CHASM           | —     | 2     | 0    | 0     | 0      | —         | IMPASSABLE                            |
| FORD            | 3     | 2     | 20   | 0     | 0      | —         | SIEGE_BLOCKED                         |
| PLAINS_ROAD     | 1     | 2     | 0    | 0     | 0      | MCO       | PLAINS_CHARGE_BONUS                   |
| DESERT_ROAD     | 1     | 2     | 0    | 0     | 0      | MCO       | DESERT_CHARGE_BONUS                   |
| HILLS_ROAD      | 1     | 2     | 20   | +1    | +2     | MCO       | —                                     |
| MOUNTAIN_ROAD   | 1     | 3     | 40   | +1    | +4     | MC        | —                                     |
| BRIDGE          | 2     | 2     | 40   | 0     | 0      | —         | —                                     |
| DESERT_HILLS    | 3     | 2     | 20   | +1    | +2     | MCO       | —                                     |
| DESERT_MOUNTAIN | 4     | 3     | 40   | +1    | +4     | MC        | SIEGE_BLOCKED                         |

Source: `terrain.csv`, in ROM id order. Speed — = no land unit may enter. Buildings lists the categories allowed on the tile: F Farm, M Mine, C Castle, O other buildings. Mills and Mines also need a wheat or gold resource tile (§5.4). OCEAN stores −1 for DEF% and Range; no land unit can stand there. Range applies only to units whose range is at least 2 (§9.1). A tile with a building costs 1 to enter (§5.4b), which also lets siege units enter SIEGE_BLOCKED tiles that hold a building.

### 4.3 Visibility
- **Blackmap:** Never-seen tiles; terrain and units both hidden.
- **Fog of War:** Previously-seen tiles; terrain visible, units/buildings hidden. Goats, Coins and Ruins show as the team last saw them: one taken out of the team's sight still shows until the team sees its tile again. Relics show only in sight (Monks carry them).

Sight is computed via each unit's `sight` stat and tile `sight_cost`. Recomputed at the start of each player's turn and after every action that moves, adds, or removes a friendly unit or building. Both blackmap and fog of war are independently togglable per scenario. Movement treats only visible enemies as obstacles (§7.8).

Visibility belongs to the **team**, as in the original: allies see everything any of their units and buildings see, and share Blackmap/Fog memory. A player with no team is a team of one.

### 4.4 Map Pickups
Goats (+100 Food) and Coin Piles (+100 Gold) trigger when a unit **stops** on their tile — not when passing through — and its move is kept (§7.8). Same trigger mechanic as Ruins (§12.2).

### 4.5 Wrapping Map (option)
With the wrap-map match option (off by default; DIVERGENCE §18 #29) the map is a cylinder: column 0 and the last column are neighbours, so a unit leaving the left edge comes out on the right. Rows do not wrap.

- Every distance is taken the shorter way round: movement, attack, heal, convert and building-fire range, sight, Town Center spacing, adjacency rules (merging, Tower and town-building placement, TC complexes, wall bonuses) and hero power areas.
- A 2×2 footprint (Castle, Wonder) never straddles the seam: it cannot be anchored on column 0.
- The front end draws the map repeated side by side, so the far edge shows past each edge and the camera pans round without end.
- Maps are not changed for it: start fairness on shipped and generated maps assumes flat edges.

---

## 5. Buildings & Infrastructure

### 5.1 Building Record Fields

| Field               | Notes                                                                         |
|---------------------|-------------------------------------------------------------------------------|
| `kind`              | Canonical identifier (enum)                                                   |
| `min_age`           | Earliest age available                                                        |
| `is_town_building`  | Must be placed adjacent to an own completed TC (cardinally; Towers diagonally); captured with the TC (§5.6) |
| `food_income`       | Base food/turn at full HP; scales with `current_hp / 100`                     |
| `gold_income`       | Base gold/turn at full HP; scales with `current_hp / 100`                     |
| `defense_boost`     | % DEF bonus for any unit occupying this tile                                  |
| `defense_stat`      | Building's own base defense strength                                          |
| `cost_food`         | Base food construction cost                                                   |
| `cost_gold`         | Base gold construction cost                                                   |
| `sight`             | Vision radius (§5.2)                                                          |
| `footprint`         | 1 = 1×1, 2 = 2×2 (Castle, Wonder)                                            |
| `building_category` | For `buildings_allowed` terrain checks                                        |
| `unit_roster`       | Units produced, keyed by the age they first become available                  |

Max HP is a global constant (100) shared by all units and buildings — not stored per building.

### 5.2 Full Building List

| Building       | Age      | Town? | Income (F/G) | DEF% | Defense | Cost (F/G)  | Sight | Key Functions                                          |
|----------------|----------|-------|--------------|------|---------|-------------|-------|--------------------------------------------------------|
| TOWN_CENTER    | Dark     | No    | 25 / 25      | 20   | 500     | 600 / 400   | 7     | Age advance, research, trains Villagers, trading       |
| BARRACKS       | Dark     | Yes   | 0 / 0        | 20   | 300     | 360 / 240   | 5     | Trains infantry                                        |
| STABLE         | Dark     | Yes   | 0 / 0        | 20   | 300     | 360 / 240   | 7     | Trains cavalry                                         |
| PORT           | Dark     | No    | 0 / 0        | 20   | 150     | 250 / 150   | —     | Trains naval units; naval tech (Experimental, §17)     |
| MILL           | Dark     | No    | 50 / 0       | 20   | 250     | 120 / 80    | 5     | Food income; enables Farms; placed on wheat            |
| FARM           | Dark     | No    | 50 / 0       | 10   | 100     | 90 / 60     | 3     | Food income; must be adjacent to Mill                  |
| MINE           | Dark     | No    | 0 / 150      | 20   | 300     | 360 / 240   | 5     | Gold income; placed on gold deposit                    |
| TOWER          | Feudal   | Yes*  | 0 / 0        | 40   | 300     | 225 / 150   | 7     | Defensive structure near towns                         |
| ARCHERY_RANGE  | Feudal   | Yes   | 0 / 0        | 20   | 300     | 360 / 240   | 5     | Trains ranged units                                    |
| BLACKSMITH     | Feudal   | Yes   | 0 / 0        | 20   | 300     | 360 / 240   | 5     | Unlocks ground unit research                           |
| MARKET         | Feudal   | Yes   | 0 / 0        | 20   | 300     | 360 / 240   | 5     | Resource trading (§6.3); trains mercenaries            |
| CHURCH         | Castle   | Yes   | 0 / 0        | 20   | 300     | 450 / 300   | 5     | Trains Monks; relic income; hero respawn               |
| SIEGE_WORKSHOP | Castle   | Yes   | 0 / 0        | 20   | 300     | 450 / 300   | 5     | Trains siege units                                     |
| CASTLE         | Castle   | No    | 0 / 0        | 40   | 750     | 900 / 600   | 7     | Trains special + civ units; 2×2 footprint              |
| UNIVERSITY     | Castle   | Yes   | 0 / 0        | 20   | 300     | 450 / 300   | 5     | Advanced upgrades; defensive and engineering research  |
| WONDER         | Imperial | No    | 100 / 100    | 20   | 1500    | 3000 / 2000 | 5     | Victory condition building; 2×2 footprint              |

Source: `buildings.csv`. \* Towers are town buildings placed diagonally to a TC (§5.5); all other town buildings are placed orthogonally.

### 5.2a Per-Building Unit Roster
Units each building can train in each age. A unit listed in one age is not automatically available in later ones. `{TECH}` = also needs that tech (§7.5).

| Building       | Dark          | Feudal                      | Castle                                                | Imperial                                                                    |
|----------------|---------------|-----------------------------|-------------------------------------------------------|-----------------------------------------------------------------------------|
| TOWN_CENTER    | VILLAGER      | VILLAGER                    | VILLAGER                                              | VILLAGER                                                                    |
| BARRACKS       | MILITIA       | MEN_AT_ARMS, SPEARMEN       | LONGSWORDSMEN, PIKEMEN                                | DOUBLE_HANDED_SWORDSMEN, CHAMPIONS {ARENA}, ELITE_PIKEMEN                   |
| STABLE         | SCOUT_CAVALRY | SCOUT_CAVALRY, LIGHT_CAVALRY | SCOUT_CAVALRY, KNIGHTS, CAMELS                       | SCOUT_CAVALRY, CAVALIERS, PALADINS {SQUIRES}, HEAVY_CAMELS                  |
| ARCHERY_RANGE  | —             | ARCHERS, SKIRMISHERS        | ARCHERS, CROSSBOWMEN, ELITE_SKIRMISHERS, HORSE_ARCHERS | ELITE_ARCHERS, ARBALESTERS, EXPERT_SKIRMISHERS, HEAVY_HORSE_ARCHERS, HAND_CANNONEERS {CHEMISTRY} |
| SIEGE_WORKSHOP | —             | —                           | SCORPIONS, BATTERING_RAMS, ONAGERS                    | SCORPIONS, HEAVY_SCORPIONS {SIEGE_ENG}, BATTERING_RAMS, SIEGE_RAMS {SIEGE_ENG}, ONAGERS, BOMBARD_CANNONS {SIEGE_ENG + CHEMISTRY} |
| CHURCH         | —             | —                           | MONKS                                                 | ELITE_MONKS                                                                 |
| CASTLE         | —             | —                           | see §5.3a                                             | see §5.3a                                                                   |
| MARKET         | —             | hire offers (§5.9)          | hire offers (§5.9)                                    | hire offers (§5.9)                                                          |

Source: ROM training lists and unit age masks. Blacksmith, University, Mill, Farm, Mine, Tower and Wonder train nothing. Heroes are in no training list; a Church also offers the owner's dead hero (§8.4).

**Bonus units** (only with the bonus-units match option, §13.2; DIVERGENCE §18 #21): the original's eight bonus units, added to the rosters above (ROM training lists, `ROM Findings/ALL.md`):

| Building       | Feudal       | Castle                             | Imperial                                               |
|----------------|--------------|------------------------------------|--------------------------------------------------------|
| BARRACKS       | —            | SWISS_PIKEMEN                      | DOPPLEHANDERS                                          |
| STABLE         | —            | KNIGHTS_OF_THE_ROUND               | —                                                      |
| ARCHERY_RANGE  | WELSH_BOWMEN | WELSH_BOWMEN, GENOESE_CROSSBOWMEN  | —                                                      |
| SIEGE_WORKSHOP | —            | —                                  | DARK_RAM {SIEGE_ENG}, MONS_MEG {SIEGE_ENG + CHEMISTRY} |
| CASTLE         | —            | —                                  | DOPPLEHANDERS, WAR_WOLF {SIEGE_ENG} (§5.3a)            |

They are available to every civilization, get no civ deltas and are not in any Market pool.

**PORT** (Experimental, §17): Dark — FISHING_BOAT, TRANSPORT_BOAT; Feudal — SAILING_SHIP; Castle — BATTLE_SHIP

### 5.3 Special Unit Roster

| Civ      | Castle Age Unit | Imperial Age Unit     |
|----------|-----------------|-----------------------|
| Japanese | Samurai         | Elite Samurai         |
| Mongols  | Mangudai        | Elite Mangudai        |
| Britons  | Longbowmen      | Elite Longbowmen      |
| Franks   | Throwing Axemen | Elite Throwing Axemen |
| Saracens | Mamelukes       | Elite Mamelukes       |

### 5.3a Castle Training Mechanic
The Castle's offer is assembled dynamically each time it is queried. It contains:
1. **Age-appropriate sword unit:** Castle Age → LONGSWORDSMEN; Imperial Age → DOUBLE_HANDED_SWORDSMEN.
2. **Trebuchet:** Imperial Age only, after SIEGE_ENG.
3. **Civilization special unit** for the current age (see §5.3 table).
4. **Bonus units** (bonus-units option only, §5.2a): Imperial Age only, DOPPLEHANDERS and, after SIEGE_ENG, WAR_WOLF.

When `civ_specials` is off: the single civ special is replaced by all five civilizations' special units for the current age.

### 5.4 Building Placement Constraints
1. A player with zero Town Centers may only place a Town Center.
2. Target tile's `buildings_allowed` must permit the building category: F for Farms, M for Mines, C for Castles, O for every other building, Town Centers included (so no TC on Mountains, `ROM Findings/ALL.md` 5a). Mills and Towers have no terrain check: the ROM's placement rules for them name none (a Mill needs only a wheat tile, a Tower only a TC diagonal; §19 #20).
3. Building must be available at the player's current age.
4. `is_town_building = true` buildings must be cardinally adjacent to an own completed TC (Towers: diagonally, §5.5). Every other building except a TC needs at least one own completed TC somewhere.
5. Standalone buildings (Castle, Wonder, Mill, Mine, Farm, Port) do not require TC adjacency.
6. Castles and Wonders occupy a 2×2 footprint; all four tiles must be clear and eligible.
7. Mills must be placed on wheat resource tiles; Mines on gold deposit tiles.
8. Farms may only be placed cardinally adjacent to an own completed Mill.
9. A building is placed on the builder's own tile (Castles and Wonders: on a chosen anchor).
10. When Blackmap is on, the anchor tile must be out of the builder's team's Blackmap (explored, §4.3). It need not be currently visible. Only the anchor is checked, as in the original (`Player::CanPlaceBuilding`, `ROM Findings/T9.md` #21); in practice this matters only for Castle and Wonder anchors.

### 5.4a Town Center Placement Constraints
Where only the spacing below rules out a Town Center, the builder is still offered it: choosing it says that it is too close and flashes the tiles ruled out by the Town Centers and white flags the player knows of.

In addition to the constraints in §5.4:
- Manhattan distance ≥ 6 from every live TC of any player.
- Manhattan distance ≥ 6 from every white-flag tile, or exactly on one (§5.6).
- May not be placed on Wheat, Gold Deposit, or Relic tiles.
- May be placed on Ruin, Coin, or Goat tiles; if so, the consumable effect resolves first, then the building is placed.

### 5.4b Building Movement Cost Override
Any tile containing a building costs **1 movement point** to enter, regardless of underlying terrain.

### 5.4c Construction
A new building appears at **50 HP**, unfinished. The full cost is paid at placement. An unfinished building cannot train, research, trade, or produce income.

At the start of its owner's next turn, before income is collected, the building is completed if a Villager is still standing on it (any footprint tile for 2×2): it gains +50 HP (capped at 100) and earns income that same turn. Exception: a TC or Mill with inactive dependents around it (§5.6: inactive town buildings on the 8 tiles around a TC, or inactive Farms cardinally adjacent to a Mill, whoever owns them) completes **after** income is collected, then captures or reactivates them. Neither it nor those buildings earn that turn; they first earn at the next turn start. If no Villager is on it, it stays unfinished. A Villager standing on it can then complete it with **Finish Building** (one action, any later turn: +50 HP, capped at 100); it earns from the next turn start. Damage taken while unfinished is kept.

### 5.5 Tower Placement Rules
Towers may only be placed on the four diagonal tiles adjacent to the player's Town Center.

### 5.6 Town Layout, Capture, and Neutral Building Rules
- The Town Center is the anchor hub. Town Buildings extend cardinally from it; Towers occupy its four diagonals. Multiple TCs may be built; each is an independent hub.

**Capture:** When a TC is destroyed, the owner's town buildings (including Towers) on the 8 tiles around it become **inactive**: still owned, but they produce nothing and cannot train. If any building was affected, a white flag is placed on the TC tile. When any player completes a new TC on the flag tile, every inactive town building on the 8 tiles around it passes to that player and becomes active again; HP is unchanged. A unit of any other player (allies included) standing on a captured building is killed. Mines, Mills, Farms, Castles and Wonders are never deactivated or captured this way. Rebuilding your own TC on your own flag reactivates your buildings. Completion timing at turn start: §5.4c.

**White flag tile:** Blocks new TC construction at distance 1–5 (a TC may be built on the flag tile itself). The buildings deactivated when the TC was destroyed form its former **complex**. If none was deactivated, no flag is placed. The flag is removed when a TC is completed on it, or when no building of its complex is still inactive (each has been destroyed or captured). If any other building is completed with a footprint tile on the flag tile (e.g. a Castle), the flag is removed and the buildings of its complex lose their flags: they stay inactive (§5.6 rules for inactive buildings) and can no longer be captured, since no TC can be built there. (DIVERGENCE §18 #19)

**Inactive (neutral) buildings:** A building becomes inactive only when the TC or Mill it depends on is destroyed. Inactive buildings produce no income, cannot be repaired, even by their owner (§5.10), and can be attacked and destroyed by any player.

**Mill-Farm capture:** When a Mill is destroyed, the Farms on the 8 tiles around it become inactive and a Mill flag is placed on the Mill's tile. Completing a Mill on any wheat tile transfers every inactive Farm cardinally adjacent to it to the new Mill's owner, by the same rules as TC capture. (A TC captures whatever inactive town buildings surround it in the same way; the spacing rule of §5.4a means it can only do so on the white flag tile.)

**Map markers:** the player sees a white flag on each white flag tile, a Mill flag on each Mill flag tile, and a flag on every inactive building (Farms included) that still belongs to a flag's complex. A Mill flag is placed only if the destroyed Mill deactivated at least one Farm; those Farms are its complex. It is removed when a Mill is completed on it, or when no Farm of its complex is still inactive (destroyed, or captured by another Mill). If any other building is completed on the Mill flag tile, the Mill flag is removed and its Farms lose their flags; they stay inactive, and a Mill completed next to one still captures it (§5.6 Mill-Farm capture). (DIVERGENCE §18 #19)

**Relic in a neutral Church:** The relic remains in place and earns nothing (DIVERGENCE §18 #20). No Monk can take it out; it is freed only when the Church is destroyed (§10.2). If the Church is reactivated or captured, the relic earns for the Church's owner again.

**Tower defense:** Each completed, active Tower gives +25% DEF to every building cardinally adjacent to it in the same town complex, whatever the owner of either. A town complex is the 3×3 around a live Town Center (the TC and its 8 neighbours). Buildings outside a complex, such as Castles, Wonders, Mills, Mines and Farms, get no Tower bonus. (DIVERGENCE §18 #25) There is no cap. Towers sit on the TC's diagonals and town buildings on its cardinals, so in normal play a town building touches at most two Towers (+50%).

### 5.7 Building & Unit Caps

| Cap         | Value / Formula                            |
|-------------|--------------------------------------------|
| Town Center | 4; 3 in a 4-player game                    |
| Castle      | Player's number of completed TCs           |
| Wonder      | 1                                          |
| Port        | Equal to Castle cap (Experimental, §17)    |
| Unit        | `clamp(7 + trunc((income − 600) / 125) + cap_bonus, 7, max_cap)` |

Other buildings have no cap. A scenario may override any cap. Unfinished buildings count toward their cap. Losing TCs never removes existing Castles.

`income` = the player's food income + gold income per turn (§6.2), AI income bonus included; `cap_bonus` = the AI unit cap bonus, 0 unless set (§13.3). `max_cap` = 40, or 30 when the game has 4 players. So the cap is 7 below 725 income and rises by one per further 125. A scenario may fix a player's cap instead. Every unit counts, including Villagers, Monks and heroes.

### 5.8 Income Scaling with Building HP
All income-producing buildings (including Fishing Boats) scale income with HP, then round up to a multiple of 5:

```
b      = base_income
b      = b + floor(b × type_pct / 100)       // Mines: ADV_MINING / SHAFT_MINING; Farms and Mills: none in the shipped data
b      = b + floor(b × resource_pct / 100)   // food or gold income techs and civ bonus (§2.2, §11.2), summed as points
income = round_up_to_5(floor(b × current_hp / 100))
```

Applies without exception, including the Wonder. Unfinished or inactive buildings (§5.4c, §5.6) produce 0. Only Town Centers and Wonders (food and gold), Farms and Mills (food), Mines (gold) and relics (§10.2) produce income. Example: a full-HP Mine with ADV_MINING and +5% gold: 150 → 172 → 180.

### 5.9 Market Training Mechanic
From the Feudal Age, each Market presents a randomly refreshed offer of 3 units.

**Refresh triggers:** At the end of the owner's turn (so every turn brings a new offer); on age advance; when the Market is completed (so it can hire on the turn it completes); when the Market becomes active again (§5.6); at match start, for Markets placed by a scenario. Loading a save restores the offers instead of re-rolling them. (DIVERGENCE §18 #14) Purchasing a unit does not refresh the remaining slots.

**Pools:** fixed per age (ROM Market data, `buildings.csv`):

| Age      | Regular pool                                                                                                                                                                         | Mercenary pool (chance per draw) |
|----------|--------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------|----------------------------------|
| Feudal   | MEN_AT_ARMS, SPEARMEN, ARCHERS, SKIRMISHERS, SCOUT_CAVALRY, LIGHT_CAVALRY                                                                                                             | none (0%)                        |
| Castle   | LONGSWORDSMEN, PIKEMEN, ARCHERS, CROSSBOWMEN, ELITE_SKIRMISHERS, HORSE_ARCHERS, SCOUT_CAVALRY, KNIGHTS, CAMELS, SCORPIONS, BATTERING_RAMS, ONAGERS                                      | the six mercenaries (25%)        |
| Imperial | DOUBLE_HANDED_SWORDSMEN, CHAMPIONS, ELITE_PIKEMEN, ELITE_ARCHERS, ARBALESTERS, EXPERT_SKIRMISHERS, HEAVY_HORSE_ARCHERS, HAND_CANNONEERS, SCOUT_CAVALRY, CAVALIERS, PALADINS, HEAVY_CAMELS, HEAVY_SCORPIONS, SIEGE_RAMS, BOMBARD_CANNONS, TREBUCHET | the six elite mercenaries (25%) |

**Selection:** for each of the 3 slots, draw from the mercenary pool with the listed chance, otherwise from the regular pool; pick uniformly without replacement within the refresh, using the game PRNG. Market offers ignore civ restrictions and tech locks; only age and affordability are checked.

**Cost surcharge:** Every unit hired at a Market, mercenaries included, costs an additional +50 gold (+25 with MERCHANTS). No food surcharge. Cost path: §6.4.

### 5.10 Repair
A unit with `BUILD` standing on a completed, active own building below 100 HP repairs it to 100 HP in one action. Allied buildings cannot be repaired. Inactive buildings (§5.6) cannot be repaired; this is from play. `Villager::CanRepair` itself has no activity check (`ROM Findings/T9.md` #11), so the block is presumably in the action-availability code, which was not traced. Cost per resource, linear in missing HP and rounded down:

```
repair_cost = floor(build_cost × (100 − current_hp) / 100)
```

`build_cost` is the building's current construction price for that player (§6.4): base cost plus civ delta, minus tech reductions and any active Warrior Code / Recruit for the Cause discount. The player must afford both resources.

### 5.11 Demolish
A unit with `BUILD` standing on an own building (any footprint tile) can demolish it as its action. The building is removed at once and the player gets back, per resource, rounded down (`Building::Demolish` 0x020caa7c):

```
refund = floor(current_hp × build_cost / 300)
```

`build_cost` is the same current price as for repair (§5.10), so the refund rises on age-up and civ discounts lower it. At 100 HP that is a third of the cost; at 50 HP a sixth. Example, a 360 food / 240 gold Barracks: 120 food / 80 gold at 100 HP, 60 / 40 at 50 HP.

- **A Town Center takes its dependents along:** the own town buildings anchored to it (including its Towers) are refunded by the same formula and removed with it (`Building::GetDependents` 0x020db24c). Since none is left behind, no white flag is placed.
- Demolishing any other anchor is an ordinary removal: a Mill's Farms become inactive under a Mill flag (§5.6), and a Church drops its relic.
- Unfinished and inactive own buildings can be demolished; allied buildings cannot. Whether the original allows either was not traced.
- The tutorial (lines 1153–1154): "You will recoup some of the building costs when you demolish a building, but not much."

### 5.12 Town Center Walls (option)
With the Town Center walls match option (off by default; DIVERGENCE §18 #28; the original's unfinished "Build Walls" / "Upgrade Walls", §18.1) an own completed Town Center can buy wall levels, as a player action that uses no unit:

| Level | Button | Needs | Cost (F/G) |
|-------|--------|-------|------------|
| 1 | Build Walls | Feudal Age | 225 / 150 |
| 2 | Upgrade Walls | Castle Age | 225 / 150 |
| 3 | Upgrade Walls | Imperial Age | 225 / 150 |

The price is flat (the ROM has one food and one gold price field, never filled in), the same as a Tower, and no civ discount applies. Several levels may be bought in one turn once the age allows. Walls stay with the TC until it is destroyed or demolished; repairs do not touch them.

- **DEF:** +25% per level to the Town Center itself, and to every own building among the 8 neighbours of a walled TC's tile except Mills, Mines and Farms (as the ROM's wall-bonus hook: `TC vtable+0xa8` added in `Combat::GetDefenseBonusPct`, `ROM Findings/ALL.md` T2 term 8). Several walled TCs add up. §9.4.
- **Range:** a walled Town Center (level ≥ 1) can be attacked only from a tile at distance 1, except by SIEGE units, which keep their full range (the ROM forced every attacker of a walled TC to range 1; siege is exempted here so Trebuchets and Onagers still have a use). §9.1.
- The AI buys the next level when it is defending home, or otherwise when it has 600 food and gold to spare beyond its reserve.

---

## 6. Resources & Economy

### 6.1 Resource Types

| Resource | Source                               | Notes                                          |
|----------|--------------------------------------|------------------------------------------------|
| Food     | Farms, Mills, Town Centers, Wonders  | Primary training / construction / age-up cost  |
| Gold     | Mines, Town Centers, Wonders, Relics | Primary training / research / age-up cost      |
| Goat     | Map pickup (one-time)                | +100 Food on capture                           |
| Coin     | Map pickup (one-time)                | +100 Gold on capture                           |
| Relic    | Captured by Monk; delivered to Church| +200 gold/turn while held in a Church (§10.2)  |
| Ruin     | Explored by any unit                 | Triggers a random effect (§12.2)               |
| Fish     | Gathered by Fishing Boats            | Food income (Experimental, §17)                |

### 6.2 Income Model
- Collected at the **start of each player's turn**.
- Sum of all building per-turn incomes + relic bonuses + tech modifiers.
- Damaged buildings scale income per §5.8.
- Income is reported via message log each turn.

### 6.3 Resource Trading
Food ↔ gold trading is offered by Town Centers and Markets: the player must own at least one completed Town Center or completed, active Market (`ROM Findings/T9.md` #15). Each trade receives exactly **100** of the chosen resource and pays the other at the current rate. To trade more, the player repeats the trade; there is no per-turn limit and no unit or building action is used. Owning a completed, active Market improves the rate once (however many Markets), and so does each of TRADING / BANKING / GUILDS (and OPEN_PORTS when NAVAL is enabled, §17.5). Both directions use the same rate; there is no fee.

**Trade rate formula:**

```
give_amount = 250 − (25 × num_trade_improvements)      // per 100 received
receive_amount = 100
```

The original computes the price as `floor(rate × amount / 256)` with `rate = 640 − 64 × num_trade_improvements`; with the fixed amount of 100 this is the give amount above.

| Improvements          | Give | Receive | Notes      |
|-----------------------|------|---------|------------|
| 0 (no Market)         | 250  | 100     |            |
| 1 (Market)            | 225  | 100     |            |
| 2 (+ TRADING)         | 200  | 100     |            |
| 3 (+ BANKING)         | 175  | 100     |            |
| 4 (+ GUILDS)          | 150  | 100     |            |
| 5 (+ OPEN_PORTS)      | 125  | 100     | NAVAL only |

### 6.4 Cost Modifiers

There are no percentage cost reductions. Every modifier is a flat amount, computed per resource:

```
unit / building:  final_cost = max(0, base_cost + civilization_flat_delta + market_surcharge
                                      − tech_flat_reduction − hero_power_flat_reduction)
research:         final_cost = max(0, base_cost − civ_research_discount − hero_power_research_discount)
```

| Term                           | Source                                                                         |
|--------------------------------|--------------------------------------------------------------------------------|
| `base_cost`                    | §7.5, §5.2, §11.2; heroes: §8.4                                                |
| `civilization_flat_delta`      | §2.2; 0 for unlisted items                                                     |
| `market_surcharge`             | Gold only, for every unit hired at a Market: 50, or 25 with MERCHANTS (§5.9)   |
| `tech_flat_reduction`          | CONSCRIPTION (INF), HUSBANDRY (CAV), TOURNAMENTS (RGD), MECH_GUILD (SIEGE): 15 / 15 each; WHEELBARROW, HAND_CART, TREAD_CRANE: table below, each; GOOD_HUNTING (§17) |
| `hero_power_flat_reduction`    | Warrior Code, Recruit for the Cause: 20 / 20 (§8.3)                            |
| `civ_research_discount`        | Mongols: 15 / 15 (§2.2)                                                        |
| `hero_power_research_discount` | Patron of the Arts: 50 / 50 (§8.3)                                             |

Building cost reduction of WHEELBARROW, HAND_CART and TREAD_CRANE (food / gold, per tech):

| Buildings                                                                          | Reduction  |
|------------------------------------------------------------------------------------|------------|
| TOWN_CENTER, CASTLE                                                                | 60 / 40    |
| BARRACKS, STABLE, ARCHERY_RANGE, MARKET, BLACKSMITH, UNIVERSITY, SIEGE_WORKSHOP, CHURCH, MINE | 35 / 25 |
| TOWER                                                                              | 20 / 10    |
| MILL                                                                               | 10 / 10    |
| FARM                                                                               | 10 / 5     |
| WONDER                                                                             | 300 / 200  |

Every final cost is clamped at 0, separately for food and gold. The original clamps research costs but not unit and building costs. (DIVERGENCE §18 #24) Only one purchase can go below 0 with the shipped data: Scout Cavalry (120 / 30) for the Britons or Japanese in the Castle or Imperial Age, with HUSBANDRY (−15 / −15) and the hero's Recruit for the Cause or Warrior Code active (−20 / −20), which costs 85 food and 0 gold instead of −5 gold. Without a hero-power discount nothing goes below 0. The price is computed for the player whose turn it is. Age advancement costs (§3.2) take no modifiers.

---

## 7. Units & Classifications

### 7.1 Unit Categories

| Category | Melee / Ranged  | Notes                                      |
|----------|-----------------|--------------------------------------------|
| Infantry | Melee (range 1) | Standard                                   |
| Cavalry  | Melee (range 1) | Higher move; blocked by Swamp              |
| Ranged   | Ranged (≥ 2)    | Standard; includes horse archers           |
| Siege    | Varies          | Blocked by Ford, Swamp, Mountain, Desert Mountain |
| Naval    | Varies          | Ocean/River tiles only (Experimental, §17) |
| Villager | Melee vs bldgs  | BUILD and REPAIR capable; INF for combat   |
| Monk     | None (melee)    | HEAL, CONVERT, RELIC_CAPTURE; INF for combat |

The combat category (`unit_type`, §7.3) of every unit is the Type column of §7.5.

### 7.2 Special Unit Classifications

**Mercenaries** — accessible only via the Market's random offer (§5.9); the Market surcharge applies:
Viking Berserkers / Elite, Chinese Chu Ko Nu / Elite, Persian War Elephants / Elite, Turkish Janissaries / Elite, Celtic Woad Raiders / Elite, Knights Templar / Elite.

**Ranged siege units** (BALLISTICS): Scorpions, Onagers, Trebuchet, Bombard Cannons, Heavy Scorpions.

### 7.3 Unit Record Fields

| Field           | Notes                                                                                     |
|-----------------|-------------------------------------------------------------------------------------------|
| `name`          | Canonical identifier (enum)                                                               |
| `age`           | Ages in which the unit is available (§5.2a, §5.3); used by promotion (§3.3)               |
| `speed`         | Base move points/turn                                                                     |
| `attack_range`  | Tiles (1 = melee). Fixed base range; never derived at runtime                             |
| `attack_stat`   | Base ATK (0 for heroes — age-dependent; see §8.2)                                         |
| `defense_stat`  | Base DEF (0 for heroes — age-dependent; see §8.2)                                         |
| `cost_food`     | Base food training cost (heroes: per age, §8.2)                                           |
| `cost_gold`     | Base gold training cost (heroes: per age, §8.2)                                           |
| `sight`         | Vision radius. Default 7; Scout Cavalry 10. Naval units: see §17.2                       |
| `unit_type`     | Combat category for §9.5: INF, RGD, CAV or SIEGE (Villagers and Monks are INF)            |
| `abilities`     | Set of Ability flags                                                                      |
| `promoted_unit` | Unit kind this becomes on age advance (optional)                                          |
| `category`      | Infantry, Cavalry, Ranged, Siege, Naval, Villager, Monk                                   |
| `is_mercenary`  | True for mercenary units; Market-only access (§5.9)                                       |
| `is_hero`       | True for heroes; base ATK/DEF read from CivRecord                                         |
| `civ_exclusive` | Owning civilization for heroes and special units                                          |

Max HP is a global constant (100) — not stored per unit.

### 7.4 Special Abilities Catalogue

| Ability            | Effect                                                                              |
|--------------------|-------------------------------------------------------------------------------------|
| ANTI_CAVALRY       | +83% ATK and DEF vs. CAV units; first strike against CAV attackers (§9.4)          |
| BUILDINGS_ONLY     | May only attack buildings; therefore never counterattacks (§9.1)                    |
| BUILD              | May build and repair buildings                                                      |
| CAUSES_FEAR        | Opposing units suffer −25% DEF; any striker (buildings included) suffers −25% ATK against this unit |
| CONVERT            | May attempt to convert enemy units (not heroes); chance per §10.3                  |
| DESERT_CHARGE      | +33% ATK on its own attack strike (not on counters) vs. a unit standing on DESERT or DESERT_ROAD that lacks DESERT_CHARGE |
| FIRST_STRIKE       | First strike over units without FIRST_STRIKE (§9.4); when both have it, the attacker strikes first |
| FISHING_NET        | Can gather Fish resource tiles (Experimental, §17)                                 |
| FRENZY             | Every strike (attack and counter) is computed as if at full HP (100); no ATK/DEF bonus |
| HEAL               | Heals an adjacent friendly unit for 20 HP per use (§10.1)                          |
| HERO_POWERS        | Has conditional hero powers (§8)                                                   |
| IMPROVED_CONVERT   | CONVERT at the Elite Monk base rate (§10.3)                                        |
| IMPROVED_HEAL      | Heals 30 HP per use (§10.1)                                                        |
| MIN_RANGE_2        | Cannot attack adjacent targets                                                     |
| NO_COUNTERATTACK   | May not counterattack when attacked                                                 |
| NO_MOVE_AND_ATTACK | May not move and attack in the same turn                                            |
| PLAINS_CHARGE      | +33% ATK on its own attack strike (not on counters) vs. a unit standing on PLAINS or PLAINS_ROAD that lacks PLAINS_CHARGE |
| RELIC_CAPTURE      | May capture relics and donate them to a Church (Capture Relic / Donate Relic, §10.2) |
| RAPID_FIRE         | Strikes a second time: after the counter, or straight after the first strike if there is no counter; lost if the defender strikes first (§9.4) |
| SCARES_HORSES      | +33% ATK and DEF vs. units with PLAINS_CHARGE                                      |
| SCOUT              | Move cost on `ROUGH` tiles is 2 (§4.2)                                             |
| SEASONED_VETERAN   | Earns veteran ribbons at 2/4/6 battles instead of 3/6/9                            |
| SKIRMISH           | First strike over range-1 attackers that lack FIRST_STRIKE (§9.4); no ATK/DEF bonus |
| TRANSPORT          | Carries up to 2 land units across water tiles (§15.1)                              |
| UNITS_ONLY         | May only attack units, not buildings                                               |
| VOLLEY             | +33% ATK while own HP ≥ 50 (HP at the start of the battle)                         |
| WOODSMAN           | +33% ATK when the defender stands on FOREST: the target (unit or building) when attacking, itself when countering. +33% DEF against a unit when the defending unit stands on FOREST (`ROM Findings/ALL.md` T2 claim 11) |
| ZEAL               | Heals +15 HP after a battle (§9.4 step 5)                                          |

### 7.5 Unit Data Table

| Unit                        | Speed | Range | ATK | DEF | Sight | Cost (F/G) | Type  | Abilities                                         | Promotes To                 |
|-----------------------------|-------|-------|-----|-----|-------|------------|-------|---------------------------------------------------|-----------------------------|
| JOAN_OF_ARC                 | 7     | 1     | —   | —   | 7     | §8.2       | INF   | HERO_POWERS                                       | —                           |
| MINAMOTO_YOSHITSUNE         | 7     | 1     | —   | —   | 7     | §8.2       | INF   | HERO_POWERS, ANTI_CAVALRY                         | —                           |
| GENGHIS_KHAN                | 10    | 2     | —   | —   | 7     | §8.2       | RGD   | HERO_POWERS, FIRST_STRIKE                         | —                           |
| SALADIN                     | 10    | 1     | —   | —   | 7     | §8.2       | CAV   | HERO_POWERS, DESERT_CHARGE, SCARES_HORSES         | —                           |
| RICHARD_THE_LIONHEART       | 10    | 1     | —   | —   | 7     | §8.2       | CAV   | HERO_POWERS, PLAINS_CHARGE                        | —                           |
| VILLAGER                    | 7     | 1     | 50  | 50  | 7     | 100/100    | INF   | BUILD                                             | —                           |
| MILITIA                     | 7     | 1     | 100 | 100 | 7     | 75/25      | INF   | —                                                 | MEN_AT_ARMS                 |
| SCOUT_CAVALRY               | 12    | 1     | 100 | 100 | 10    | 120/30     | CAV   | SCOUT                                             | —                           |
| ARCHERS                     | 7     | 3     | 150 | 100 | 7     | 105/45     | RGD   | —                                                 | ELITE_ARCHERS               |
| SKIRMISHERS                 | 7     | 2     | 110 | 110 | 7     | 95/40      | RGD   | SKIRMISH                                          | ELITE_SKIRMISHERS           |
| LIGHT_CAVALRY               | 10    | 1     | 150 | 150 | 7     | 140/35     | CAV   | PLAINS_CHARGE                                     | KNIGHTS                     |
| MEN_AT_ARMS                 | 7     | 1     | 150 | 150 | 7     | 95/30      | INF   | —                                                 | LONGSWORDSMEN               |
| SPEARMEN                    | 7     | 1     | 100 | 150 | 7     | 115/40     | INF   | ANTI_CAVALRY                                      | PIKEMEN                     |
| CROSSBOWMEN                 | 7     | 3     | 200 | 175 | 7     | 125/50     | RGD   | NO_MOVE_AND_ATTACK                                | ARBALESTERS                 |
| ELITE_SKIRMISHERS           | 7     | 2     | 150 | 150 | 7     | 125/50     | RGD   | SKIRMISH                                          | EXPERT_SKIRMISHERS          |
| HORSE_ARCHERS               | 10    | 2     | 150 | 150 | 7     | 125/50     | RGD   | —                                                 | HEAVY_HORSE_ARCHERS         |
| LONGSWORDSMEN               | 7     | 1     | 200 | 200 | 7     | 130/45     | INF   | —                                                 | DOUBLE_HANDED_SWORDSMEN     |
| PIKEMEN                     | 7     | 1     | 150 | 200 | 7     | 160/55     | INF   | ANTI_CAVALRY                                      | ELITE_PIKEMEN               |
| KNIGHTS                     | 10    | 1     | 200 | 200 | 7     | 190/45     | CAV   | PLAINS_CHARGE                                     | CAVALIERS                   |
| CAMELS                      | 10    | 1     | 200 | 200 | 7     | 200/50     | CAV   | DESERT_CHARGE, SCARES_HORSES                      | HEAVY_CAMELS                |
| SCORPIONS                   | 7     | 3     | 350 | 250 | 7     | 65/190     | SIEGE | NO_COUNTERATTACK, NO_MOVE_AND_ATTACK, UNITS_ONLY  | —                           |
| BATTERING_RAMS              | 7     | 1     | 400 | 325 | 7     | 50/155     | SIEGE | BUILDINGS_ONLY, NO_COUNTERATTACK                  | —                           |
| ONAGERS                     | 7     | 3     | 275 | 275 | 7     | 60/180     | SIEGE | NO_COUNTERATTACK, NO_MOVE_AND_ATTACK              | —                           |
| MONKS                       | 9     | 1     | 50  | 150 | 7     | 50/155     | INF   | CONVERT, HEAL, RELIC_CAPTURE                      | ELITE_MONKS                 |
| VIKING_BERSERKERS           | 7     | 1     | 200 | 200 | 7     | 170/55     | INF   | FRENZY                                            | ELITE_VIKING_BERSERKERS     |
| CHINESE_CHU_KO_NU           | 7     | 3     | 150 | 150 | 7     | 125/55     | RGD   | NO_MOVE_AND_ATTACK, RAPID_FIRE                    | ELITE_CHINESE_CHU_KO_NU     |
| TURKISH_JANISSARIES         | 7     | 3     | 250 | 175 | 7     | 145/60     | RGD   | NO_MOVE_AND_ATTACK                                | ELITE_TURKISH_JANISSARIES   |
| PERSIAN_WAR_ELEPHANTS       | 7     | 1     | 200 | 250 | 7     | 210/55     | CAV   | CAUSES_FEAR                                       | ELITE_PERSIAN_WAR_ELEPHANTS |
| CELTIC_WOAD_RAIDERS         | 9     | 1     | 200 | 200 | 7     | 200/65     | INF   | CAUSES_FEAR                                       | ELITE_CELTIC_WOAD_RAIDERS   |
| KNIGHTS_TEMPLAR             | 10    | 1     | 200 | 200 | 7     | 215/55     | CAV   | PLAINS_CHARGE, ZEAL                               | ELITE_KNIGHTS_TEMPLAR       |
| SAMURAI                     | 9     | 1     | 250 | 250 | 7     | 215/70     | INF   | SEASONED_VETERAN                                  | ELITE_SAMURAI               |
| THROWING_AXEMEN             | 7     | 1     | 225 | 250 | 7     | 210/70     | INF   | SKIRMISH, WOODSMAN                                | ELITE_THROWING_AXEMEN       |
| LONGBOWMEN                  | 7     | 3     | 225 | 150 | 7     | 185/80     | RGD   | VOLLEY                                            | ELITE_LONGBOWMEN            |
| MANGUDAI                    | 10    | 2     | 150 | 150 | 7     | 190/80     | RGD   | FIRST_STRIKE                                      | ELITE_MANGUDAI              |
| MAMELUKES                   | 10    | 1     | 250 | 200 | 7     | 225/55     | CAV   | DESERT_CHARGE, SCARES_HORSES                      | ELITE_MAMELUKES             |
| DOUBLE_HANDED_SWORDSMEN     | 7     | 1     | 250 | 250 | 7     | 190/65     | INF   | —                                                 | —                           |
| ELITE_PIKEMEN               | 7     | 1     | 200 | 250 | 7     | 230/75     | INF   | ANTI_CAVALRY                                      | —                           |
| CHAMPIONS                   | 7     | 1     | 300 | 300 | 7     | 250/85     | INF   | —                                                 | —                           |
| ELITE_ARCHERS               | 7     | 3     | 200 | 200 | 7     | 205/90     | RGD   | —                                                 | —                           |
| ARBALESTERS                 | 7     | 3     | 250 | 225 | 7     | 180/75     | RGD   | NO_MOVE_AND_ATTACK                                | —                           |
| EXPERT_SKIRMISHERS          | 7     | 2     | 190 | 190 | 7     | 160/70     | RGD   | SKIRMISH                                          | —                           |
| HEAVY_HORSE_ARCHERS         | 10    | 2     | 200 | 200 | 7     | 180/75     | RGD   | —                                                 | —                           |
| HAND_CANNONEERS             | 7     | 3     | 300 | 225 | 7     | 205/90     | RGD   | NO_MOVE_AND_ATTACK                                | —                           |
| CAVALIERS                   | 10    | 1     | 250 | 250 | 7     | 260/65     | CAV   | PLAINS_CHARGE                                     | —                           |
| HEAVY_CAMELS                | 10    | 1     | 250 | 250 | 7     | 275/70     | CAV   | DESERT_CHARGE, SCARES_HORSES                      | —                           |
| PALADINS                    | 10    | 1     | 300 | 300 | 7     | 330/80     | CAV   | PLAINS_CHARGE                                     | —                           |
| BOMBARD_CANNONS             | 7     | 3     | 325 | 325 | 7     | 85/250     | SIEGE | NO_COUNTERATTACK, NO_MOVE_AND_ATTACK              | —                           |
| HEAVY_SCORPIONS             | 7     | 3     | 400 | 300 | 7     | 95/265     | SIEGE | NO_COUNTERATTACK, NO_MOVE_AND_ATTACK, UNITS_ONLY  | —                           |
| SIEGE_RAMS                  | 7     | 1     | 500 | 375 | 7     | 85/245     | SIEGE | BUILDINGS_ONLY, NO_COUNTERATTACK                  | —                           |
| TREBUCHET                   | 7     | 3     | 375 | 350 | 7     | 90/270     | SIEGE | MIN_RANGE_2, NO_COUNTERATTACK, NO_MOVE_AND_ATTACK | —                           |
| ELITE_MONKS                 | 9     | 1     | 50  | 200 | 7     | 75/220     | INF   | IMPROVED_CONVERT, IMPROVED_HEAL, RELIC_CAPTURE    | —                           |
| ELITE_VIKING_BERSERKERS     | 7     | 1     | 250 | 250 | 7     | 235/80     | INF   | FRENZY                                            | —                           |
| ELITE_CHINESE_CHU_KO_NU     | 7     | 3     | 200 | 200 | 7     | 180/75     | RGD   | NO_MOVE_AND_ATTACK, RAPID_FIRE                    | —                           |
| ELITE_TURKISH_JANISSARIES   | 7     | 3     | 300 | 225 | 7     | 205/90     | RGD   | NO_MOVE_AND_ATTACK                                | —                           |
| ELITE_PERSIAN_WAR_ELEPHANTS | 7     | 1     | 250 | 300 | 7     | 290/75     | CAV   | CAUSES_FEAR                                       | —                           |
| ELITE_CELTIC_WOAD_RAIDERS   | 9     | 1     | 250 | 250 | 7     | 275/90     | INF   | CAUSES_FEAR                                       | —                           |
| ELITE_KNIGHTS_TEMPLAR       | 10    | 1     | 250 | 250 | 7     | 300/75     | CAV   | PLAINS_CHARGE, ZEAL                               | —                           |
| ELITE_SAMURAI               | 9     | 1     | 300 | 300 | 7     | 295/100    | INF   | SEASONED_VETERAN                                  | —                           |
| ELITE_THROWING_AXEMEN       | 7     | 1     | 275 | 300 | 7     | 295/95     | INF   | SKIRMISH, WOODSMAN                                | —                           |
| ELITE_LONGBOWMEN            | 7     | 3     | 275 | 200 | 7     | 260/110    | RGD   | VOLLEY                                            | —                           |
| ELITE_MANGUDAI              | 10    | 2     | 200 | 200 | 7     | 265/110    | RGD   | FIRST_STRIKE                                      | —                           |
| ELITE_MAMELUKES             | 10    | 1     | 300 | 250 | 7     | 310/75     | CAV   | DESERT_CHARGE, SCARES_HORSES                      | —                           |
| WELSH_BOWMEN ‡              | 7     | 3     | 175 | 125 | 7     | 145/60     | RGD   | —                                                 | ELITE_ARCHERS               |
| GENOESE_CROSSBOWMEN ‡       | 7     | 3     | 225 | 200 | 7     | 170/70     | RGD   | NO_MOVE_AND_ATTACK                                | ARBALESTERS                 |
| SWISS_PIKEMEN ‡             | 7     | 1     | 175 | 225 | 7     | 185/60     | INF   | ANTI_CAVALRY                                      | ELITE_PIKEMEN               |
| KNIGHTS_OF_THE_ROUND ‡      | 10    | 1     | 225 | 225 | 7     | 210/55     | CAV   | PLAINS_CHARGE                                     | —                           |
| DOPPLEHANDERS ‡             | 7     | 1     | 275 | 275 | 7     | 220/75     | INF   | —                                                 | —                           |
| DARK_RAM ‡                  | 7     | 1     | 525 | 400 | 7     | 95/275     | SIEGE | BUILDINGS_ONLY, NO_COUNTERATTACK                  | —                           |
| MONS_MEG ‡                  | 7     | 3     | 350 | 350 | 7     | 100/300    | SIEGE | NO_COUNTERATTACK, NO_MOVE_AND_ATTACK              | —                           |
| WAR_WOLF ‡                  | 7     | 3     | 400 | 375 | 7     | 100/305    | SIEGE | MIN_RANGE_2, NO_COUNTERATTACK, NO_MOVE_AND_ATTACK | —                           |

‡ Bonus unit: trainable only with the bonus-units option (§5.2a, DIVERGENCE §18 #21). Source: `units.csv` (ROM unit registry and per-unit data files). Costs are base costs, before civ deltas and techs (§6.4). Type is the combat category used by §9.5: INF, RGD (ranged), CAV or SIEGE. Hero ATK/DEF and costs: §8.2. Each hero is one record here; the ROM stores four forms (§8.2). The ROM's Minamoto forms lack the Hero Powers ability bit although his powers are defined and used; HERO_POWERS is set for him here.

Tech-gated units are unlocked by the tech's `UnlockUnit` effect, not by a field on the unit. A gated unit needs 2 unlock points; a full unlock gives 2, a half unlock 1: ARENA → Champions; SQUIRES → Paladins; CHEMISTRY → Hand Cannoneers (full), Bombard Cannons (half); SIEGE_ENG → Siege Rams, Heavy Scorpions, Trebuchet, War Wolf, Dark Ram (full), Bombard Cannons, Mons Meg (half); CHEMISTRY also half-unlocks Mons Meg. Bombard Cannons and Mons Meg therefore need both CHEMISTRY and SIEGE_ENG.

### 7.6 Newly Trained Unit Status
All units, including heroes retrained at a Church, enter the map on the training building's tile at **50 HP** and cannot move, attack, or use abilities until their owner's next turn. Being attacked does not change this, but it does counterattack: a counter is not an action (the ROM's counter check has no readiness test). At the start of the owner's next turn a newly trained unit that is still alive gains +50 HP (capped at 100). Until then it cannot be healed or converted. A building cannot train while a unit stands on its tile.

### 7.7 Veteran Status
- `battles_entered` is tracked per unit; ribbon count is always derived, never stored: `ribbons = min(battles_entered / threshold, 3)`.
- Default threshold: 3 battles per ribbon. With `SEASONED_VETERAN`: 2 battles per ribbon.
- Each ribbon grants **+15% ATK and +15% DEF**, additive with all other percentage bonuses before final multiplication.

### 7.8 Unit Passability
- A unit moves at most once per turn, up to its move points; points it does not use are lost. It can act (attack, build, use an ability or a power) only at the end of its move, or on its own tile without moving, which forgoes the move. The one exception is a move power (Nomadic Travel, Hit and Run, §8.1): it refills the move points, so a unit that has moved but not acted can move again.
- Moving and acting are one order. A moved unit's order ends when its player confirms the move (`Wait`), acts, or selects something else; it then cannot act this turn. A unit that has not moved may also stay where it is: its player confirms it on its own tile (the Confirm button, or selecting its tile again when no building is under it), which sends `Wait` and ends its turn. Selecting something else leaves an unmoved unit free to move or act later. Until then the player may undo the move, also after opening and cancelling an attack preview, and the map does not show what the unit sees from its new tile, nor the tile itself if the player did not already see it (its terrain, Defense and Sight, and the actions it would offer there stay hidden; the unit is drawn over the fog): the move reveals the map when it is kept, so a unit cannot attack an enemy its own move uncovered. On such a tile the player may Confirm, Undo Move, or Keep Move, which keeps the move (no undo) and reveals without ending the unit's turn, so it can still act. A Ruin, Goat or Coin on its new tile is explored or taken only when the move is kept, before the act that keeps it (the original waits until the unit is done, `CompleteActionsCommand`); if the Ruin takes the unit, that act does not happen. A move stopped by an ambush cannot be undone and reveals at once. Selecting a unit that is done for the turn briefly shows how far it would reach with its full speed.
- A unit may not end its move on a tile occupied by another unit or by an enemy building. It may end on a friendly building (a Villager on its building site, a hero on its Town Center).
- A unit may pass through tiles occupied by friendly units (allies included) but not enemy-occupied tiles.
- Movement knows only the enemies its team can see (§4.3): an enemy unit or building on a tile not currently Visible to the mover's team does not block a planned path or the reachable-tile display. Human and AI players path the same way.
- **Ambush stop:** when a move reaches a tile that holds an enemy unit or building, the unit stops on the last tile before it that it may end on (stepping back past tiles held by friendly units). Its turn is over: its remaining move points are lost and it cannot attack or use an action. As in the original (`ROM Findings/T9.md` #10; the loss of move points and action is from play).
- Two units can never occupy the same tile simultaneously.

### 7.9 Unit Merging
Two same-kind units owned by the same player (not just the same team), both below 100 HP and cardinally adjacent, may merge. (DIVERGENCE §18 #1)

**Mechanic:** The player moves the initiator adjacent to the target, then selects Merge. The initiator is removed; the target gains HP (capped at 100). The target's `has_acted` is set to true. The merge uses the initiator's action, so a newly trained initiator cannot merge; a Transport carrying units cannot merge. If the initiator carries a relic, the target takes it, or it drops on the initiator's tile if the target already carries one (§10.2).

**`battles_entered` after merge (health-weighted average):** (DIVERGENCE §18 #2)

```
new_battles = floor(
    (initiator.battles_entered × initiator.hp + target.battles_entered × target.hp)
    / (initiator.hp + target.hp)
)
```

---

### 7.10 Resting on Buildings
At the start of its owner's turn, a unit standing on a completed, active building (§5.4c, §5.6), whoever owns the building, regains **20 HP** (capped at 100). Units trained last turn do not: they become ready later in the same turn start (§7.6). Resting is automatic; there is no Rest action. Together with the building's DEF bonus for the unit on its tile (`defense_boost`, §5.4), it makes buildings the place to hold and recover. (`Unit::AutoRestHeal` 0x020d0958 → `WorldObj::AddHP(unit, 20)`, called from `Player::BeginTurn` before newly trained units become ready; the manual Rest button's condition `Unit::CanRest` 0x020d040c always fails. `ROM Findings/cut_content.md` §4a.8.)

## 8. Hero Stats & Powers

### 8.1 Hero Power Architecture
Each hero power is a data record with:
- **Condition:** Predicate over precomputed spatial context.
- **Effect:** Typed delta (HP, ATK%, DEF%, move, range, resources, training/research cost).
- **Scope:** Affected entity set (self, adjacent own, visible own, adjacent enemy, etc.).
- **Duration:** Until the end of the owner's current turn. HP and resource effects apply once, at activation. Cost discounts last while the power is active and apply to any number of purchases that turn.

**Activation:** A hero may activate one power per turn. Activation uses the hero's action: the hero may move first, but cannot attack or use another ability that turn, and a hero that has attacked cannot activate a power. Every power is activated, including those with condition None. The affected units are fixed at activation.

A power can be activated only if its condition holds at the hero's current tile and, for powers that affect units, at least one unit is in scope. Rules for all powers (from the ROM):
- **Scopes:** *adjacent* = the 4 orthogonal tiles; *adjacent or diagonal* = the 8 surrounding tiles; *in sight* = the hero's sight tiles. These exclude the hero. *Hero + adjacent* includes the hero; *all own units* covers the whole map, the hero included.
- Powers that help affect **own** units only; allies are not affected (§1.3). Powers that hurt affect **enemy** units. Buildings are never affected.
- ATK, DEF and range effects are **assigned**, not added: a power overwrites the previous hero-power values on its targets. Negative ATK and DEF values have no effect in combat (§9.4).
- Move effects set the unit's bonus and refill its move points to `speed + bonus`, so a unit that has already moved but not acted can move again.
- *On a Town Center* means the hero stands on its owner's live, completed Town Center at activation; at purchase time the hero must still stand on one. An unfinished Town Center does not count.

### 8.2 Hero Combat Stats & Growth
In the original each hero is four per-age unit records (forms) with stored stats (`heroes.csv`), chained by the promotion rule of §3.3. The forms differ only in ATK, DEF, stored cost and age tag. This implementation keeps one unit record per hero and stores ATK/DEF per age: a hero always uses the stats for its owner's current age, including a hero placed by a scenario or retrained (§8.4).

| Hero                  | Dark ATK/DEF | Feudal ATK/DEF | Castle ATK/DEF | Imperial ATK/DEF |
|-----------------------|--------------|----------------|----------------|------------------|
| Joan of Arc           | 200 / 350    | 250 / 400      | 300 / 450 *    | 350 / 500 *      |
| Minamoto Yoshitsune   | 160 / 315    | 200 / 360      | 240 / 405      | 280 / 450        |
| Genghis Khan          | 140 / 245    | 175 / 280      | 210 / 315      | 245 / 350        |
| Saladin               | 180 / 280    | 225 / 320      | 270 / 360      | 315 / 400        |
| Richard the Lionheart | 200 / 280    | 250 / 320      | 300 / 360      | 350 / 400        |

\* In the original, Joan's Feudal, Castle and Imperial forms are all tagged with the Imperial Age only, so the promotion rule (§3.3) turns her Dark form into the Feudal one and she stays at 250 / 400 for the rest of the game. Here hero stats follow the owner's age, so Joan gains stats every age like the other heroes. (DIVERGENCE §18 #13)

Stored cost of each form (food / gold): Dark 500 / 500, Feudal 500 / 500, Castle 750 / 750, Imperial 1000 / 1000, for every hero. Heroes appear in no building's training list; the Castle and Imperial costs are the respawn price (§8.4). Heroes can only be retrained at a Church (§8.4), which needs the Castle Age, so the Dark and Feudal costs can never apply.

### 8.3 Hero Power Reference
Source: `heroes.csv`. Powers are the same in all four ROM forms of a hero.

**Joan of Arc (Franks)**

| Power            | Condition                        | Effect                                |
|------------------|----------------------------------|---------------------------------------|
| Inspiration      | None                             | Joan + adjacent units +20 HP          |
| Divine Purpose   | None                             | All own units +5 HP              |
| Blinding Faith   | Enemy units in sight             | No effect (stored −25% DEF is ignored) |
| Weakened Resolve | Enemy units adjacent or diagonal | Adjacent/diagonal enemies −25 HP      |

**Minamoto no Yoshitsune (Japanese)**

| Power             | Condition                      | Effect                                               |
|-------------------|--------------------------------|------------------------------------------------------|
| Pillage           | None                           | All own units +50% ATK vs. Mills, Mines, Farms  |
| Warrior Code      | Minamoto on a Town Center      | This turn: unit, building and repair cost −20 food / −20 gold |
| Minamoto's Guard  | Own units cardinally adjacent | Adjacent own units +33% ATK and DEF             |
| Inspiring General | None                           | Minamoto + adjacent units +15 HP                     |

**Genghis Khan (Mongols)**

| Power              | Condition                       | Effect                                         |
|--------------------|---------------------------------|------------------------------------------------|
| Patron of the Arts | Genghis on a Town Center        | This turn: research cost −50 food / −50 gold (clamped at 0) |
| Nomadic Travel     | Own units adjacent or diagonal | Adjacent/diagonal own units +5 move and move points refilled |
| Overwhelming Siege | Own units in sight             | Own units in sight +33% ATK vs. buildings |
| Mongol Terror      | Enemies in sight                | No effect (stored −25% DEF is ignored)         |

**Saladin (Saracens)**

| Power                 | Condition                      | Effect                                       |
|-----------------------|--------------------------------|----------------------------------------------|
| Benefactor            | Saladin on a Town Center       | +100 gold to treasury immediately (cap 999,999) |
| Rain of Arrows        | Own ranged units in sight | RGD units in sight +33% ATK                  |
| Aura of Invincibility | Own units in sight        | Own units in sight +33% DEF             |
| Hit and Run           | Own units cardinally adjacent | Adjacent own units +2 move (move points refilled) and +25% ATK |

**Richard the Lionheart (Britons)**

| Power                 | Condition                       | Effect                                       |
|-----------------------|---------------------------------|----------------------------------------------|
| Reckless and Fierce   | Enemies adjacent or diagonal    | Adjacent/diagonal enemies −20 HP             |
| Superb Leader         | Own units in sight         | Own units in sight +25% ATK             |
| Recruit for the Cause | Richard on a Town Center        | This turn: unit, building and repair cost −20 food / −20 gold |
| Firing Line           | Own ranged units in sight  | RGD units in sight +1 range                  |

### 8.4 Hero Respawn Rules
The manual calls this "healing" a defeated hero at a Church. In the original it is the Church's "Heal Hero" action, an ordinary training order (`Church::GetActionFlags`, `ROM Findings/T9.md` #5).

- A player has at most one hero.
- A completed, active own Church offers the player's hero for training when heroes are on (§13.2), the game is **not** a campaign mission, the player owns no living hero (an embarked hero counts as alive), and the Church can train (its tile is free, §7.6). There is no other setting: respawn is always available in freeplay, hotseat and online games and never in campaign missions.
- **Cost:** the stored cost of the hero form for the owner's current age: Castle 750 food / 750 gold, Imperial 1000 / 1000 (§8.2). A Church needs the Castle Age, so the Dark and Feudal costs never apply. The cost goes through §6.4 like any unit: category cost techs (e.g. CONSCRIPTION for Joan and Minamoto, HUSBANDRY for Saladin and Richard, TOURNAMENTS for Genghis) apply; no civ lists a hero, so there is no civ delta. Warrior Code and Recruit for the Cause never apply, since they need the hero standing on a Town Center.
- Enters per §7.6 (50 HP, +50 HP on the owner's next turn), with current-age stats (§8.2). Counts toward the unit cap; the purchase is refused at the cap.
- In the original a Mongol Castle-age respawn (and a Mongol freeplay start in the Castle Age) gives Genghis's Imperial form, at 1000 / 1000 and 245 / 350, because of a data error in its form table. Here he comes back like every other hero, at 750 / 750 and 210 / 315. (DIVERGENCE §18 #18)

---

## 9. Combat Resolution

### 9.1 Attack Eligibility
- A unit may attack if it has an unused action and is not in its inactive training period (§7.6). Each unit has one action per turn: attack, ability use, hero power, build, repair, or merge.
- Buildings never counterattack, and attack only with the building-attacks option (§9.6).
- A unit may move and then attack unless it has `NO_MOVE_AND_ATTACK`.
- A unit can target a cell at Manhattan distance ≤ its effective range. Range 1 means cardinal targets only. As in the original (`Unit::GetAttackRange`):
  ```
  base = attack_range + hero range bonus (§8.3)
  if base == 1: range = 1                               // melee ignores terrain
  else:         range = base + range modifier of the tile it stands on (§4.2)
                      + 1 if the garrison option is on and it stands on a completed Tower or Castle (DIVERGENCE §18 #17)
  ```
  So melee units never gain range on Hills or Mountains nor lose it in Forest or Swamp.
- A Town Center with walls (§5.12) can be targeted only from distance 1, except by SIEGE units.
- A unit standing on a building shields it: while any of the building's tiles holds a unit, the building cannot be targeted and the unit is the only target there. So a `BUILDINGS_ONLY` unit (e.g. a ram) cannot attack a building with a unit on it.
- `MIN_RANGE_2` units cannot target distance 1. Targets must be enemy, alive and on a tile visible to the striker's team (§4.3).
- A melee (range 1) CAV or SIEGE unit cannot attack a unit on a tile it could not enter (e.g. CAV into Swamp). This does not stop it counterattacking.
- **Naval targeting restriction:** Naval units may only be targeted by ranged units (range ≥ 2) or other naval units.

### 9.2 Pre-Battle Preview
Before committing to an attack, the player sees:
- Both units' current HP and predicted HP after combat.
- Effective ATK and DEF breakdown (terrain, tech, abilities, hero powers, veteran ribbons).
- Combat advisor icon (favorable/unfavorable).
- Option to cancel with no action cost.

### 9.3 Damage Formula
Each strike first computes the striker's effective ATK and the target's effective DEF from the modifier stack (§9.4):

```
r              = f32(100 + total_pct) / 100.0          // float32
v              = r × f32(base_stat)                    // float32
effective_stat = trunc(f64(v) + 0.5)                   (negative results become 0)
```

This is the original's float32 arithmetic, reproduced exactly. It is the only floating-point step in the game rules (§16.2). Because values like 1.05 are not exact in float32, some .5 cases come out 1 lower than exact rounding: base 50 with +5% gives 52, not 53.

Damage dealt by one strike:

```
damage = max(1, floor(effective_atk × striker_hp / (2 × effective_def)))
```

`striker_hp` is the striker's HP at that point of the battle (0–100; max HP is always 100). A striker with `FRENZY` uses 100. A striker at 0 HP deals 0 damage. At full HP this is `(atk × 100) / (2 × def)`. DEF does not scale with HP.

Damage is not clamped to the target's HP. The target's HP is floored at 0 after the battle instead. All other arithmetic is integer; the damage division floors. (The original computes damage in double precision; for every reachable ATK, DEF and HP that equals the integer formula above.) Stats are never rounded to multiples of 5 (the original does not do this; only income and relic gold round to 5, §5.8, §10.2).

### 9.4 Battle Resolution Sequence
HP values are tracked locally during the battle and written back at the end.

```
1. canCounter = defender is a unit
                and defender can target the attacker (range, MIN_RANGE_2, UNITS_ONLY / BUILDINGS_ONLY; §9.1)
                and defender lacks NO_COUNTERATTACK
2. If not canCounter:
       attacker strikes (attacker's pre-battle HP)
       if attacker has RAPID_FIRE: attacker strikes again (pre-battle HP)
3. Else if the defender has first strike over the attacker and the attacker has none over the defender:
       defender strikes (defender's pre-battle HP)
       if attacker HP >= 0: attacker strikes back (attacker's reduced HP)
       (no RAPID_FIRE second hit in this case)
4. Else:
       attacker strikes (attacker's pre-battle HP)
       if defender HP >= 0: defender counterattacks (defender's reduced HP)
       if attacker HP >= 0 and attacker has RAPID_FIRE: attacker strikes again (attacker's HP after the counter)
5. ZEAL: +15 HP (capped at 100) to a surviving ZEAL defender that is a unit, and to a surviving ZEAL attacker if canCounter was true
6. Floor HP at 0; remove units at 0 HP from the map
7. Both participants' battles_entered += 1 (§7.7)
8. Emit AudioEvent and MessageLog entry
```

The RAPID_FIRE second hit is made even if the defender is already at 0 HP.

**First strike:** unit A has first strike over unit B if A has `FIRST_STRIKE` and B does not; or A has `SKIRMISH`, B's range is 1 and B lacks `FIRST_STRIKE`; or A has `ANTI_CAVALRY` and B is CAV. Only the defender's first strike changes the order. If both have first strike over each other, the attacker strikes first.

**Modifier stack:** each stat uses one percentage total, summed as plain integers and applied once (§9.3).

ATK % of the striker:
- type advantage (§9.5);
- ability bonuses (§7.4) and the target's `CAUSES_FEAR` (−25, which also applies to a building striker);
- research bonuses for the striker's category and type, plus research bonuses vs buildings when the target is a building;
- veteran bonus (+15 per ribbon, §7.7);
- hero power ATK bonuses, only if positive (§8.1);
- random-event omen (§12.1);
- garrison bonus, only when the match option is on (§13.2): the striker is a unit standing on a completed Tower (+25), Castle (+25) or Town Center (+10), whoever owns it and whether or not it is active. It applies to every strike the unit makes from there, attacks and counterattacks, against units and buildings. (DIVERGENCE §18 #17)

DEF % of the target:
- 0 in total when the striker is not a combat unit: Villagers, Monks and Elite Monks (§19 #18);
- otherwise: type advantage from the target's side, only when the striker is a unit (§9.5); ability bonuses (§7.4); research; veteran bonus; hero power DEF bonuses, only if positive; random-event omen;
- units only, and only when the target's owner is **not** the player whose turn it is: the location bonus. This is the terrain DEF% of the target's tile, replaced by the DEF% of a completed, active building on that tile (any owner) when that value is above 0. An unfinished or inactive building leaves the terrain DEF in place (`ROM Findings/ALL.md` T1 claim 5). A unit of the active player that is countered gets no terrain or building DEF;
- buildings only: +25 per completed Tower orthogonally adjacent to it (§5.6);
- buildings only, with the walls option: +25 per wall level of the Town Center itself, or of each own TC among the 8 neighbours of a town building (§5.12). (In the original this "wall bonus" is always 0, §18.1.)

### 9.5 Attack Advantages & Matchup Modifiers

The modifier is added to the striker's ATK % (§9.4); here it is written as a fraction. Attacker Type is the striker's `unit_type`; Target Type is the target's, or BUILDING for any building.

The same table gives DEF: a unit adds the modifier for (its own type vs the striker's type) to its DEF %, when the striker is a unit. For example, a CAV unit gets +33% ATK and +33% DEF against INF and RGD units, on attack and on counter. Buildings get no type DEF bonus, and building strikers no type ATK bonus.

| Attacker Type | Target Type | Modifier |
|---------------|-------------|----------|
| RANGED        | BUILDING    | −0.50    |
| CAVALRY       | INFANTRY    | +0.33    |
| CAVALRY       | RANGED      | +0.33    |
| CAVALRY       | BUILDING    | −0.50    |
| INFANTRY      | SIEGE       | +0.33    |
| INFANTRY      | BUILDING    | +0.33    |
| SIEGE         | BUILDING    | +0.50    |

Naval units have no type-based bonus or penalty. Unlisted combinations default to 0. Source: ROM type table; INF includes Villagers, Monks, Joan and Minamoto; RGD includes all horse archers, Mangudai and Genghis; CAV includes Camels, Mamelukes, War Elephants, Saladin and Richard (§7.5).

**Tech overrides:**

| Tech           | Affected Units | Matchup Changed        | New Modifier        |
|----------------|----------------|------------------------|---------------------|
| FLAMING_ARROWS | All ranged     | RANGED vs BUILDING     | 0 (+0.50 research bonus vs buildings cancels the −0.50) |
| SAPPERS        | All infantry   | INFANTRY vs BUILDING   | +0.50 (+0.17 research bonus vs buildings) |
| BOMBARDMENT    | Battleships    | BATTLESHIP vs BUILDING | +0.50               |

`BALLISTICS` gives Onagers, Scorpions, Heavy Scorpions, Bombard Cannons and Trebuchets (and the bonus units Mons Meg and War Wolf, §5.2a) +25% ATK, additive with the type-advantage modifier.

### 9.6 Building Attacks (option)
With the building-attacks match option (off by default; DIVERGENCE §18 #27; the original's unreferenced `DefensiveBuilding::CanTarget` / `Strike`, §18.1) Towers, Castles and Town Centers fire at enemy units.

| Building | ATK | Range |
|----------|-----|-------|
| Tower | 100 | 3 |
| Castle | 150 | 3 |
| Town Center | 75 | 3 |

Range 3 is the ROM's `attack_range` for all three; the ROM stores no ATK (its `attack_bonus` is 0), so the values are our own, set below a same-age archer since the shot is free and never countered.

- **Once per turn**, as an action of the building (the ROM's "fired" flag); it uses no unit and does not stop the building training or researching. The flag clears at the owner's turn start.
- **Eligible:** the building is completed, active and above 0 HP. The target is an enemy **unit** (never a building), alive, on the map, on a tile visible to the building's team, within range of any footprint tile (Manhattan, terrain does not change it).
- **Damage:** one strike, `max(1, ATK × building HP / (2 × DEF))` as §9.3, so a damaged building fires weaker. ATK gets no modifiers. DEF is the target's DEF against no striker: research, veteran, positive hero-power DEF, omen and the location bonus of its tile, but no type advantage or ability terms. No counterattack, no ribbon progress for the target. The damage counts toward the owner's damage-to-units score (§13.4) and the target's owner gets an "attacked" message.
- A unit garrisoned on the building fires separately with its own attack (and the garrison bonus, if on).
- The AI fires each building first in its turn, at the target losing the most worth (a kill counts double).

---

## 10. Monks, Relics & Conversion

### 10.1 Monks & Healing
Monks trained at Church (Castle Age+). Healing is a flat HP amount (max HP is 100). REDEMPTION and ATONEMENT each add 15% of the base amount:

```
heal = base + floor(base × tech_pct / 100)       // tech_pct = 0, 15 or 30
```

| Healer                    | No tech | One of REDEMPTION / ATONEMENT | Both |
|---------------------------|---------|-------------------------------|------|
| `HEAL` (Monk, base 20)    | 20      | 23                            | 26   |
| `IMPROVED_HEAL` (Elite Monk, base 30) | 30 | 34                    | 39   |

A Monk heals once per turn, using its action. The target must be a friendly unit (allies included, §1.3), not the Monk itself, at Manhattan distance ≤ 1, below 100 HP, and not trained this turn.

### 10.2 Relics
- Static map objects. Moving onto or through a relic's tile does nothing.
- **Capture Relic** (a Monk action; units with `RELIC_CAPTURE`): the Monk takes the relic lying on its own tile (distance 0). A Monk carries at most one relic; Capture Relic is not offered while it carries one. (DIVERGENCE §18 #20) Standing on a Church's tile, it can also take the relic out of an **active own** Church; the original does not allow this. (DIVERGENCE §18 #15) A relic in an inactive Church cannot be taken out by anyone until the Church is destroyed (as in the original: a housed relic is held by the Church and only the Church's destruction releases it, `ROM Findings/T9.md` #12).
- **Donate Relic** (a Monk action): a Monk carrying a relic puts it into the Church it is standing on (distance 0) if that Church is its own, completed and active, and holds no relic. (DIVERGENCE §18 #20)
- Each action uses the Monk's action for the turn.
- **A Church holds at most one relic.**
- If the carrier is killed, the relic drops on its tile; if the Church holding it is destroyed, the relic drops on the Church's tile. A relic that would land on a tile already holding one goes to the nearest tile without one. (DIVERGENCE §18 #20)
- A converted Monk keeps its relic, which changes sides with it (§10.3).
- Held in an own active Church: **+200 gold/turn** per relic. (DIVERGENCE §18 #10) A relic in an inactive or unfinished Church earns nothing. (DIVERGENCE §18 #20)
- `ILLUMINATION` tech: +50% relic gold, i.e. **300 gold/turn** per relic.
- Relic gold is summed over all housed relics, then rounded up to a multiple of 5. It is not scaled by the Church's HP and not affected by gold income techs or civ bonuses (§5.8).
- A relic carried by a Monk earns nothing but gives that Monk +15 conversion chance (§10.3).

### 10.3 Conversion
**Range:** Manhattan distance ≤ 2.

**Targets:** an enemy unit (not same team) that is alive, on a tile visible to the Monk's team, and not trained this turn. Heroes, Monks, Elite Monks, the six mercenaries, the five civ special units and their elite forms cannot be converted (`unconvertible` in `units.csv`). A Monk makes one conversion attempt per turn, using its action.

**Chance** (original formula):

```
chance = base + floor(base × tech_pct / 100)       // tech_pct: +10 FERVOR, +10 PRINTING
       + 15 if the target is at distance 1
       − 20 if the target's age set (§7.3) includes the Imperial Age
       − 10 if the target is a Champion, Paladin, Trebuchet or Hand Cannoneer (also the War Wolf bonus unit)
       + 15 if the Monk carries a relic
success if PRNG % 100 < chance                      // roll fixed when the order is issued
```

`base` is the converting unit's `convert_rate`: 20 for Monks (`CONVERT`), 40 for Elite Monks (`IMPROVED_CONVERT`). Each tech adds 10% of base: Monk 20 → 22 → 24, Elite Monk 40 → 44 → 48. The age set includes every age bit the unit has ever had, so a unit promoted into an Imperial form counts, as does any unit available in all ages (e.g. Villagers, Scout Cavalry). Source: `ROM Findings/monks.md`.

A successfully converted unit joins the player's faction keeping its current HP, `battles_entered` and derived ribbons. It is done for the turn and acts on its new owner's next turn. From then on it uses its new owner's research and civ bonuses. Conversion ignores the unit cap; a carried relic changes sides with the unit.

### 10.4 Joan of Arc's Conversion (option)
With the hero-conversion match option (off by default; DIVERGENCE §18 #30; the original's unreachable `Hero::CanConvert` / `TryConvert`, §18.1) Joan of Arc can try to convert an enemy unit like a Monk, as her action for the turn. No other hero converts: only Joan's files carry a conversion chance.

- **Range:** orthogonally adjacent only (distance 1).
- **Targets:** as §10.3, and also no SIEGE units (`Hero::CanConvert`). Heroes, Monks and the civ unique units are already unconvertible.
- **Chance:** the §10.3 formula from `base = 45` (her ROM `convert_rate`), without Monk research and without the relic term. Since the target is always adjacent that is 60%, 40% against a unit with the Imperial Age in its age set, 10 less against the hard targets.
- **Cost:** her action, which also ends her move, like any Monk conversion. The original queued an End Day first, so an attempt would have ended the player's whole turn; that is dropped here.
- The AI considers it like a Monk's conversion, scored by its expected gain.

---

## 11. Technology & Research

### 11.1 Architecture & Timing
Technologies are data records. Each effect is a typed modifier delta scoped to a target predicate. Adding a tech that fits an existing effect variant requires no engine changes.

**Timing:** Cost paid when research begins; effects become active at the start of the **following turn**.

**One research per turn:** a player can have one research pending at a time, tech or Age Up (§3.3), as in the original (a single pending-research slot per player). Since it completes at the next turn start, this is one research per turn. A tech granted by a Ruin (§12.2) completes instantly and does not use the slot.

**Cancel and swap:** during the turn it was chosen, the player may cancel the pending research, tech or Age Up. The refund is exactly the food and gold that were paid for it, and the slot is free again, so another tech or Age Up can be chosen that turn. Choosing a different tech is a cancel followed by a new choice. Techs: `ResearchDB::CancelPendingResearch` (`ROM Findings/T9.md` #13); Age Up: from play.

No money can be gained this way:
- The refund is the recorded amount paid, never a recomputed price. Discounts (Mongol, Patron of the Arts) are refunded at the discounted price.
- A research can be cancelled at most once; the slot is empty afterwards.
- Cancelling is possible only in the turn the research was chosen, before it completes and before any of its effects apply. Age Up pays its cost and has no other effect until it completes (§3.3).
- Treasury caps apply to the refund as to any gain (999,999).

**Age-scoped effects:** an effect written "Age N" applies only while the researching player is in Age N. It stops applying when the player advances (e.g. SCALE_MAIL helps Infantry only during the Feudal Age; CHAIN_MAIL takes over in the Castle Age).

Source: `techs.csv`. Research costs are reduced by the Mongol civ discount and Patron of the Arts and clamped at 0 (§6.4).

### 11.2 Technology Catalogue

#### Dark Age

| Technology    | Building    | Cost (F/G) | Effect                 |
|---------------|-------------|------------|------------------------|
| LOOM          | Town Center | 50 / 150   | All Villagers +50% DEF |
| TOWN_SCOUTS   | Town Center | 50 / 150   | Town Centers +4 sight  |
| LEATHER_SOLES | Town Center | 50 / 150   | All Villagers +1 move  |
| WEAPONSMITHS  | Barracks    | 50 / 150   | Age 1 Infantry +25% ATK |

#### Feudal Age

| Technology    | Building     | Cost (F/G) | Effect                              |
|---------------|--------------|------------|-------------------------------------|
| TOWN_WATCH    | Town Center  | 95 / 280   | TC +20% DEF, +2 sight               |
| WHEELBARROW   | Town Center  | 125 / 375  | Building cost reduced (flat, §6.4) |
| HORSE_COLLAR  | Mill         | 95 / 280   | Food income +10%                    |
| ADV_MINING    | Mine         | 95 / 280   | Mine income +15%                    |
| SCALE_MAIL    | Blacksmith   | 95 / 280   | Age 2 Infantry +25% DEF             |
| SCALE_BARDING | Blacksmith   | 95 / 280   | Age 2 Cavalry +25% DEF              |
| FLETCHING     | Blacksmith   | 95 / 280   | Age 2 Ranged +25% ATK               |
| PADDED_ARMOR  | Blacksmith   | 95 / 280   | Age 2 Ranged +25% DEF               |
| FORGING       | Blacksmith   | 155 / 470  | Age 2 Infantry and Cavalry +25% ATK |
| TRACKING      | Barracks     | 95 / 280   | All Infantry +2 sight               |
| CARTOGRAPHY   | Market       | 95 / 280   | INF, RGD, CAV, SIEGE units +1 sight |
| TRADING       | Market       | 95 / 280   | Improves trade rate                 |
| COINAGE       | Market       | 125 / 375  | Gold income +10%                    |

#### Castle Age

| Technology    | Building       | Cost (F/G) | Effect                               |
|---------------|----------------|------------|--------------------------------------|
| TOWN_PATROL   | Town Center    | 150 / 450  | TC +20% DEF, +2 sight                |
| HAND_CART     | Town Center    | 150 / 450  | Building cost reduced (flat, §6.4) |
| HEAVY_PLOW    | Mill           | 150 / 450  | Food income +10%                     |
| SHAFT_MINING  | Mine           | 150 / 450  | Mine income +15%                     |
| CHAIN_MAIL    | Blacksmith     | 150 / 450  | Age 3 Infantry +25% DEF              |
| CHAIN_BARDING | Blacksmith     | 150 / 450  | Age 3 Cavalry +25% DEF               |
| BODKIN_ARROW  | Blacksmith     | 150 / 450  | Age 3 Ranged +25% ATK                |
| LEATHER_ARMOR | Blacksmith     | 150 / 450  | Age 3 Ranged +25% DEF                |
| IRON_CASTING  | Blacksmith     | 250 / 750  | Age 3 Infantry and Cavalry +25% ATK  |
| CONSCRIPTION  | Barracks       | 150 / 450  | Infantry cost −15 food / −15 gold    |
| HUSBANDRY     | Stable         | 150 / 450  | Cavalry cost −15 food / −15 gold     |
| TOURNAMENTS   | Archery Range  | 150 / 450  | Ranged cost −15 food / −15 gold      |
| MECH_GUILD    | Siege Workshop | 150 / 450  | Siege cost −15 food / −15 gold       |
| BANKING       | Market         | 200 / 600  | Gold income +5%; improves trade rate |
| MERCHANTS     | Market         | 150 / 450  | Market hire surcharge −25 gold (§5.9) |
| REDEMPTION    | Church         | 150 / 450  | Monks/Elite Monks heal +15% of base (§10.1) |
| FERVOR        | Church         | 150 / 450  | Monks/Elite Monks conversion +10% of base (§10.3) |
| SANCTITY      | Church         | 150 / 450  | Monks/Elite Monks +25% DEF           |
| MURDER_HOLES  | University     | 95 / 280   | Tower +25% DEF                       |
| MASONRY       | University     | 150 / 450  | All buildings +5% DEF                |

#### Imperial Age

| Technology     | Building       | Cost (F/G) | Effect                                                                                              |
|----------------|----------------|------------|-----------------------------------------------------------------------------------------------------|
| CROP_ROTATION  | Mill           | 250 / 750  | Food income +10%                                                                                    |
| PLATE_MAIL     | Blacksmith     | 250 / 750  | Age 4 Infantry +25% DEF                                                                             |
| PLATE_BARDING  | Blacksmith     | 250 / 750  | Age 4 Cavalry +25% DEF                                                                              |
| BRACERS        | Blacksmith     | 250 / 750  | Age 4 Ranged +25% ATK                                                                               |
| RING_ARMOR     | Blacksmith     | 250 / 750  | Age 4 Ranged +25% DEF                                                                               |
| BLAST_FURNACE  | Blacksmith     | 625 / 975  | Age 4 Infantry and Cavalry +25% ATK                                                                 |
| ARENA          | Barracks       | 250 / 750  | Unlocks Champions                                                                                   |
| SQUIRES        | Stable         | 250 / 750  | Unlocks Paladins                                                                                    |
| FLAMING_ARROWS | Archery Range  | 300 / 900  | Ranged +50% ATK vs buildings, cancelling the RANGED vs BUILDING −0.50 (see §9.5) |
| SAPPERS        | Castle         | 300 / 900  | Infantry +17% ATK vs buildings, so INFANTRY vs BUILDING totals +0.50 (see §9.5) |
| HOARDINGS      | Castle         | 250 / 750  | Castle +35% DEF                                                                                     |
| SPIES          | Castle         | 300 / 900  | Enemy Town Centers permanently sighted (§15.2)                |
| GUILDS         | Market         | 300 / 900  | Gold income +5%; improves trade rate                                                                |
| ATONEMENT      | Church         | 250 / 750  | Monks/Elite Monks heal +15% of base (§10.1) |
| PRINTING       | Church         | 250 / 750  | Monks/Elite Monks conversion +10% of base (§10.3) |
| ILLUMINATION   | Church         | 250 / 750  | Relic gold income +50%                                                                              |
| FAITH          | Church         | 250 / 750  | Monks/Elite Monks +25% DEF                                                                          |
| TREAD_CRANE    | University     | 250 / 750  | Building cost reduced (flat, §6.4); the original's AI never researches it, ours may (DIVERGENCE §18 #26) |
| SIEGE_ENG      | University     | 250 / 750  | Unlocks Heavy Scorpions, Siege Rams, Trebuchets; half-unlocks Bombard Cannons (§7.5) |
| ARCHITECTURE   | University     | 250 / 750  | All buildings +5% DEF                                                                               |
| CHEMISTRY      | University     | 250 / 750  | Unlocks Hand Cannoneers; half-unlocks Bombard Cannons (§7.5) |
| BALLISTICS     | University     | 300 / 900  | Onagers, Scorpions, Heavy Scorpions, Bombard Cannons, Trebuchets (and the bonus units Mons Meg and War Wolf) +25% ATK (see §9.5) |

---

## 12. Random Events & Ruins

### 12.1 Random Events
When enabled, a random event may fire at the start of any player's turn, human or AI, in single player, hotseat and online games, rolled independently per player: from Day 3, with a 12% chance per turn. There are none in campaign missions. The effect applies to that player only. (DIVERGENCE §18 #16: the original never gives AI players random events.)

When an event fires, one of 10 events is picked with equal odds (10% each):

| Event             | Effect                                                                   |
|-------------------|--------------------------------------------------------------------------|
| Drought           | Food −50% of this turn's food income                                     |
| Bountiful Harvest | Food +50% of this turn's food income                                     |
| Fools Gold        | Gold −50% of this turn's gold income                                     |
| Gold Rush         | Gold +50% of this turn's gold income                                     |
| Happy Serfs       | Food and gold +25% of this turn's income of each                         |
| Rebel Serfs       | Food and gold −25% of this turn's income of each                         |
| Birth Boom        | One Villager on every own completed Town Center (nearest free tile if occupied), at 100 HP and able to act this turn; ignores the unit cap |
| Plague            | Every own unit (heroes and Villagers included) loses 5 HP; units at 0 HP die |
| Good Omen         | +5% ATK and +5% DEF for that player's units until its next turn starts   |
| Ill Omen          | −5% ATK and −5% DEF for that player's units until its next turn starts   |

Resource events are one-time changes to the stockpile, truncated toward zero, with the stockpile floored at 0. Omen values are added to the ATK and DEF % sums (§9.4) and replace, not add to, an earlier omen. An omen lasts until that player's next turn starts, so it also applies when the player's units are attacked during other players' turns.

### 12.2 Ruin Effects
Triggered when a unit **stops** on a Ruin tile (not when passing through) and its move is kept (§7.8). Each ruin triggers once, for the first unit to stop on it. One of five outcomes is selected by weight. All outcomes are logged to the message log.

| Outcome                | Weight | Effect                                           |
|------------------------|--------|--------------------------------------------------|
| Stored Food            | 35%    | +200 food                                        |
| Hidden Gold            | 35%    | +200 gold                                        |
| A Loyal Follower       | 10%    | Spawn a free unit for the player (below)         |
| Wisdom of the Ancients | 5%     | Receive one free technology (below)              |
| Unit Lost!             | 15%    | The exploring unit is killed (heroes included)   |

**TECH selection:** pick uniformly among techs the player could research now: not yet researched, `age` ≤ the player's current age, prerequisites done. Cost and required building are ignored. The tech completes instantly. If there is no candidate, or the player already has a research or Age Up pending (§11.1), the ruin rolls another outcome instead. (Implemented as one draw with Wisdom's weight set to 0, which has the same odds.) Log the tech name if one is granted.

**UNIT spawning:** Spawn `ruin_unit_for_age(player.age)` at the nearest free tile to the exploring unit (no unit, no other player's building, terrain the unit can enter), searching outward in Manhattan rings, at 100 HP and able to act this turn (not subject to §7.6). If no valid tile exists, log this to the player. Spawning may exceed the unit cap.

**Ruin unit by age:** Dark — Militia; Feudal — Men at Arms; Castle — Longswordsmen; Imperial — Longswordsmen.

---

## 13. Game Modes & Victory Conditions

### 13.1 Campaign Mode
- Five campaigns (one per civilization), 5–6 missions each.
- Campaign 1 (Franks / Joan of Arc) is the introductory tutorial.
- Mission, dialog, and objective data are external data files. Adding a campaign requires no engine changes unless it needs a new objective type.
- Per-mission config defines: starting age, initial resources, win/bonus objectives, blackmap/fog status and AI personalities. Hero respawn is never available in campaign missions (§8.4).

### 13.2 Single Scenario (Freeplay) Mode
**Configurable options:** Map, civilization, team layout, difficulty, up to 3 AI opponents, victory condition, starting age, blackmap, fog of war, civilization specials (on/off), heroes (on/off), random events (on/off), bonus units (on/off, default off; §5.2a, DIVERGENCE §18 #21), garrison bonus (on/off, default off; ATK §9.4, range §9.1, DIVERGENCE §18 #17), building attacks (on/off, default off; §9.6, DIVERGENCE §18 #27), Town Center walls (on/off, default off; §5.12, DIVERGENCE §18 #28), wrapping map (on/off, default off; §4.5, DIVERGENCE §18 #29), Joan's conversion (on/off, default off; §10.4, DIVERGENCE §18 #30). Campaign missions always play with the garrison bonus and bonus units off.

**`civ_specials = false`:** No civ techs are granted. This removes civ cost discounts/upcharges, the resource bonuses (§2.2) and special-unit exclusivity (all five civ specials become available to all players from the Castle). Does **not** remove heroes, hero stats, or hero powers. `heroes_enabled` is an independent orthogonal flag.

**Starting state (Empire Map Mode):**

| Heroes setting | Starting units                                      |
|----------------|-----------------------------------------------------|
| OFF            | 1 Villager + 2 basic units for starting age         |
| ON             | 1 Villager + 1 Hero + 1 basic unit for starting age |

*Basic unit mapping:* Dark = Militia; Feudal = Men at Arms; Castle = Longswordsmen; Imperial = Double-Handed Swordsmen.

**Map start layouts:** each map file (`Maps/`, ARCHITECTURE.md §23) lists, for every starting position, each starting unit and building on its own tile. The standard layout is three tiles: a Villager, a Militia and a hero tile. The hero tile gets the owner's hero when heroes are on, otherwise a Militia. Militia are promoted to the starting age (§3.3), so this gives the table above. A map may list other starts; its list is used as written. Of the shipped files, the three `rand_*` maps (made for this clone) start 2 Villagers, 3 Militia and a hero tile, `bastion` (also new) a Town Center, 2 Villagers and 4 Scout Cavalry, `proving_grounds` (also new, for testing combat alone) the same 17-unit Castle Age army on each side of a point-symmetric map, and the historical maps armies (below). Start tiles may hold a resource, Ruin, Goat or Coin tile; its effect waits until a unit stops there. A unit may start on terrain its type cannot enter (two original maps put the hero tile in Swamp, where Richard and Saladin cannot move); it can move off normally.

**Starting resources:** 1500 food and 1500 gold per player (the original's player constructor). Only campaign missions may set their own; a freeplay map cannot (`ROM Findings/T9.md` #17).

**Starting buildings:** setup creates no buildings; players start with no Town Center. The Villager may build the first Town Center (§5.4 rule 1) on any turn; nothing forces it on turn 1. A map's starting position may come with pre-placed units and buildings, in every mode; the player assigned to that position gets them, and those of unused positions are not placed (DIVERGENCE §18 #22). (Of the original's 35 freeplay maps, three pre-place objects: two bonus-shop maps give Castles and armies to two players, one gives a Barracks, Stable, Blacksmith, Tower and an army to a third. In the shipped map files, `agincourt` and `hastings` give both players an army and no Castles, and `hannibals_crossing` gives player 2 a Barracks, Stable, Blacksmith, Tower and an army; see §19 #17.) Pre-placed buildings are completed and active at 100 HP, except on the tiles a map file lists in `unfinished`: those start unfinished at 50 HP (§5.4c), so they work for nothing until a Villager completes them, and no town building depends on them. A map file may also set `idle_buildings`: its pre-placed buildings then still work for the units on them (DEF bonus, resting §7.10) but train and research nothing. `hannibals_crossing` does both: its defender's camp is a half-built Town Center (in place of the original Tower) with an idle Barracks, Stable and Blacksmith, so the defender holds and heals in its buildings, cannot replace its army, and is eliminated only once its Town Center falls too (§13.6); it also sets `hold_out`, so the defender wins if it is still standing when day 100 ends (§13.6) (DIVERGENCE §18 #33). Pre-placed units follow §3.3 (100 HP, promoted to the starting age, may act on the first turn).

**Start positions:** a map has 2 to 4 starting positions, at least as many as players, in no particular order (most original 4-position maps list opposite starts as the 1st and 2nd, and the 3rd and 4th). Outside campaign missions they are assigned at match start with the game PRNG (DIVERGENCE §18 #22):
- 2 players on a 4-position map: the two players start opposite each other, found from the map's geometry. Each position's anchor is the centre of the box around its start tiles. Of the three ways to split the 4 positions into two pairs, keep the one whose closer pair is farthest apart (Manhattan distance between anchors), then the one with the larger total distance; if several splits tie on both, keep them all. One pair of the kept splits is drawn at random, then which player takes which end;
- otherwise (3 players, 4 players, or 2 players on a 2- or 3-position map): a random set of positions, one per player, in random order.
- A map file may set `fixed_positions`: player *i* then always starts at position *i*, and who moves first each day is drawn at random instead (otherwise player 1 moves first). The three set pieces do: on `agincourt` seat 1 leads the cavalry army, on `hastings` the Norman invaders, on `hannibals_crossing` the elephants; seat 2 has the other side (DIVERGENCE §18 #22).

In campaign missions the mission fixes which player starts where.

### 13.3 AI Personalities & Difficulties
Three difficulties (Easy, Medium, Hard) × three personalities:

| Personality | Behaviour                                  |
|-------------|---------------------------------------------|
| Attila      | Aggressive; prioritises military expansion  |
| Turtle      | Defensive; fortifies before engaging        |
| Ave         | Balanced aggression and economy             |

The match setup also offers the **original DS AIs** (Attila, Ave, Turtle; this game's own three are listed as Attila-Eon, Ave-Eon, Turtle-Eon). They are ported from the ROM's AI code and data (aok-engine/src/ai/ds; ROM Findings/AI.md), with the same three difficulties. Like the original they read the whole game state (fog of war does not hide anything from them, except where the ROM itself checks exploration: relics, rebuild flags and resource sites), and they always get the ROM's own cheats for their difficulty (Easy none, Medium +10 income and +1 unit cap, Hard +20 and +3), on top of any cheats set in the match setup. The rest of this section is about this game's own AI.

The AI is built for strength, not to imitate the original's AI (DIVERGENCE §18 #26). Difficulty changes how widely and how cleanly it searches, and how diligently it runs its economy, never the rules (ARCHITECTURE.md §14.8). Each seat is set to Human or AI (Easy, Medium, Hard) with a personality in the match setup.

- **Same rules as a human.** The AI issues ordinary commands, one at a time, through the same validation.
- **Fog of war honest.** It decides only from what a human of its team could know: nothing about enemy units or buildings out of sight beyond what it saw earlier, and nothing about future random outcomes (conversion rolls, Ruins, random events, Market offers).
- **Cheats (optional).** Each AI player can be given an income bonus and a unit cap bonus in the match setup, as in the original's `SetAICheatsCommand`. Both default to 0 and are set per AI player:
  - *income bonus:* added to both food income and gold income at the start of each of the player's turns. A negative bonus larger than an income sets that income to 0. It counts toward the income that sets the unit cap (§5.7) and toward the score (§13.4).
  - *unit cap bonus:* added to the unit cap before the clamp to 7..`max_cap` (§5.7).

### 13.4 Scoring
Each player has a score in four categories, Military (M), Economy (E), Research (R) and Exploration (X), and a total. It follows the original (`Score::Update`, `ROM Findings/T9.md` #1), except that Economy counts the Villagers and Markets the player has now, not the most it has had (DIVERGENCE §18 #31), and Military counts each unit by its strength, not as a flat 75 (DIVERGENCE §18 #32). There is no age bonus and techs are not weighted by cost.

**When:** a player's score is recomputed at the end of their own turn; a defeated player's (whose turns are skipped) at each day rollover. Ranking (§13.6) uses each player's latest score. Every recomputed score is also kept as a per-player history, dated by the day it closes (for a defeated player's rollover update, the day just ended).

**Display:** the HUD's Scores button shows every player's latest score by category, opponents' included, and a graph of one chosen category (Total by default) per player over the days; a day with more than one update shows its last. The results screen shows the same table, in ranking order, and graph.

**Formula** (all integer; each division floors):

```
M = strength×75/200 + mil_buildings×150 + mil_techs×68 + (damage_to_units×38 + damage_to_buildings×76) / 256
E = villagers×183 + markets×320 + eco_techs×111 + (turn_income×128 + (food + gold)×64) / 256
R = (all_techs × 339) / 2                                   // 169.5 per tech
X = (blackmap ? ((256 × explored_tiles / map_tiles) × 7500) / 256 : 0) + ruins×315
each of M, E, R, X = min(value, 9999)
total = (M + E + R + X) / 4                                  // max 9999
```

"A balanced empire scores best" (manual) comes only from the per-category cap; the total is a plain average.

| Input | Meaning |
|---|---|
| `strength` | Sum over own live units (Villagers, Monks and the hero included) of (ATK + DEF) × HP / 100, with the unit record's base ATK and DEF (a hero's for its owner's current age, §8.2) and no modifiers. A full-HP Militia (100 / 100) counts 200, so 75 like every unit in the original; a full-HP Knight 150, a Villager 37.5, a Militia at 50 HP 37.5 |
| `mil_buildings` | Own live buildings, finished or not: Barracks, Archery Range, Stable, Siege Workshop, Blacksmith 1 each; Castle 2; all others (Towers included) 0 |
| `eco_techs` | Completed techs with the economy flag: WHEELBARROW, HAND_CART, TREAD_CRANE, ADV_MINING, SHAFT_MINING, HORSE_COLLAR, HEAVY_PLOW, CROP_ROTATION, HUSBANDRY, TRADING, COINAGE, BANKING, MERCHANTS, GUILDS, ILLUMINATION (`techs.csv` `flag_ba9a6bfe`) |
| `mil_techs` | All other completed techs, plus 1 for the hidden civ tech when civilization specials are on (§2.2) |
| `all_techs` | `eco_techs + mil_techs`. Techs from Ruins and techs granted by a later starting age count; Age Up does not |
| `damage_to_units`, `damage_to_buildings` | Cumulative HP the player's units took from enemy units / buildings in battle: target HP before minus after (so overkill does not count), plus any ZEAL heal. The attacker's owner is credited for its strikes (by target kind), the defender's owner for its counterattacks (always units). Hero power and Plague damage do not count |
| `villagers`, `markets` | Own live Villagers / Markets at the update (Markets finished or not) |
| `turn_income` | This turn's food + gold income (§6.2), plus this turn's random resource events (§12.1) and Goat / Coin pickups. Ruin rewards, Benefactor and trades do not count |
| `food + gold` | The treasury at the update |
| `explored_tiles` | Tiles out of Blackmap for the player's **team** (§4.3); `map_tiles` = width × height. Counted only when Blackmap is on |
| `ruins` | Ruins explored by the player's units |

Example: 10 units, 6 Militia and 4 Villagers, all at full HP; Barracks, Stable and Castle; 5 military techs; 300 damage to units; 1 Market; 3 economic techs; income 400; treasury 1000; 8 techs; half the map explored; 2 ruins → M 1584, E 1835, R 1356, X 4380, total 2288.

**Empire Points** (EP, the profile currency and Emperor Rank) are not implemented for now (§19 #12). They do not depend on the score.

### 13.5 Wonder Victory Timer
The timer starts when construction completes and counts day rollovers. The Wonder wins once it has stood for more than 15 days (on the 16th rollover). The timer resets **only** if the Wonder is completely destroyed. Damage without destruction does not pause or reset the timer.

### 13.6 Victory Conditions

| Condition  | Win condition                                                                                            |
|------------|----------------------------------------------------------------------------------------------------------|
| Conquest   | Be the last team standing (below). |
| Wonder     | Advance to Imperial Age, build a Wonder, keep it standing for more than 15 days (§13.5).                 |
| Time Limit | Fixed duration (25, 35, or 45 days). The game ends at the day rollover where the day number passes the limit, won by the highest score. |

In every mode the last team standing also wins at once (DIVERGENCE §18 #34). The other rules follow the original (`GameRules::CheckVictory`):
- **Standing:** a team stands while it has a working (completed and active) Town Center or a Villager; its other units and buildings, Wonders included, do not count. It is checked at the same moments as elimination, in every mode. While two or more other teams stand, a team with neither plays on with what it has, and stands again if it gets one. As soon as one team is left, the game ends and every player of the others is marked defeated that day. If no team stands, elimination decides. **Exception:** if any team starts the match with neither (the battle maps, Hannibal's Crossing), only elimination applies; so it does in missions won by goals.
- **Elimination** is checked at every day rollover and after every battle, conversion and hero-power kill, in every mode. A player is eliminated when they have no units, no Town Centers and no Castles (unfinished TCs and Castles count; other buildings, Wonders included, do not), and records the day it happened. The game ends in every mode once only one team has players left, **or once every human player is eliminated**, even if several AI teams remain; the remaining players are then ranked as below. A match with no human player at all (the AI-vs-AI runner, ARCHITECTURE.md §14.9) ends only when one team is left. (The original gates the second case on an unidentified flag, `world+0x140`, `ROM Findings/T9.md` #19; here it always applies.)
- **Defeated players:** their turns are skipped for the rest of the match. Their remaining buildings stay on the map under their ownership: they earn nothing and do nothing, and any player can attack and destroy them. A defeated human sees the whole map from then on (the original reveals it).
- **Wonder:** when a Wonder passes 15 days, the game ends and every player who does not own such a Wonder is marked defeated that day, the Wonder owner's allies included.
- **Holding out:** a map file may name a starting position that wins by holding out (`hold_out`, §13.2): if the game is still on when the given number of days has ended and the player who started there is not eliminated, the game ends at that day rollover and every other player is marked defeated that day. `hannibals_crossing`'s camp (position 2) wins this way after 100 days, in any victory condition: a draw-like stalemate is a loss for the elephants (DIVERGENCE §18 #33). The match screen shows the day as "Day N of 100" (its tooltip states the rule) and states the rule as the match opens; the map description says it too. Only maps with `hold_out` have this limit.
- **Ranking at game end:** players are sorted by the day they were defeated (never defeated ranks highest), then by their latest score (§13.4). The first player wins. Scores are per player; teammates' scores are not combined.

---

## 14. Multiplayer & Networking

### 14.1 Modes & Turn Order
- **Hotseat:** 2–4 players local, single screen.
- **Online:** 2–4 players via local network or internet.
- Turn order: Player 1 → Player 2 → Player 3 → Player 4 → repeat.

### 14.2 Online Host/Client Model
- One player acts as host; others connect via a lobby ID.
- The host's machine runs the authoritative server instance.
- Clients submit commands to the host. The host validates, applies, and broadcasts the command. Clients apply the broadcast locally.
- No player authentication required.
- **Reconnection:** Client may rejoin and request the current authoritative state snapshot from the host.

### 14.3 Save States in Multiplayer
State is auto-saved after every action (§16.6). The host's machine is the authoritative save. All players can resume by rejoining the host's lobby.

### 14.4 Limitations
Multiplayer is for casual play, not competition. There is no anti-cheat: every client holds the full game state, so fog of war and blackmap can be bypassed by inspecting client memory.

---

## 15. Detailed Mechanics Clarifications

### 15.1 TRANSPORT Mechanics
- Capacity: 2 units of any type.
- Loading requires the passenger to be cardinally adjacent to the transport.
- Units cannot disembark if the transport has already moved this turn.
- Embarked units have no grid position; they cannot move, attack, or use abilities.
- If the transport is destroyed, all embarked units are destroyed instantly.
- The transport is the only valid attack target; carried units cannot be singled out.

### 15.2 SPIES Technology Visibility
Permanently and dynamically reveals to the researcher's team (§4.3), recomputed each turn from current map state:
- All enemy Town Center complexes (TC tile + all cardinally adjacent town buildings).
- All enemy-owned Towers.

Buildings constructed after SPIES was researched are included as soon as they are placed. Does not reveal enemy units or standalone non-town buildings outside TC complexes. (DIVERGENCE §18 #3)

---

## 16. Non-Functional Requirements

### 16.1 Backend/Frontend Separation
- Core engine: pure Rust, no Godot dependencies.
- Godot interfaces via GDExtension only.
- Backend exposes a strictly typed API over explicitly mutated state structs.
- Frontend: rendering, audio, and input translation only — no game logic.

### 16.2 Testability, Determinism & Performance
- All game rules, pathfinding, and combat must be testable via Rust unit tests with no Godot instance.
- Integer-only arithmetic, with one exception: the effective ATK/DEF step (§9.3) uses float32 to match the original exactly. It uses only IEEE-754 add, multiply, divide and conversions, which give bit-identical results on every supported platform, so determinism holds.
- PRNG is seeded; seed is serialized with game state.
- **Performance targets:** any single command resolves in < 16 ms; pathfinding on a 200×200 map < 5 ms. A Hard AI turn takes < 100 ms + 10 ms per own unit or building + 1 ms per visible enemy object, on a native release build; Easy and Medium search less. The AI's work per call is bounded, so the frontend stays responsive while it plays (ARCHITECTURE.md §14.2, §16).

### 16.3 Data-Driven Design
The kinds of civilization, unit, terrain, tech and building are fixed by the game and are enums in the engine; their stats, costs and effects are data records, so a balance change is a data edit and a new kind is an enum variant plus its record. All stat modifications resolve through a single unified modifier stack; no parallel calculation paths.

### 16.4 Serialization & Audio Hooks
- Game states serialize to byte-stable binary (`bincode`) for network and storage; human-readable debug format (JSON or RON) also supported.
- The backend emits typed `AudioEvent` objects; the frontend subscribes for audio playback. Events cover: unit attacks, unit deaths, building destruction, age advance, tech completion, hero power activation, Monk heals, and conversions that succeed or fail.

### 16.5 Camera Behaviour

**Active turn (local player):** Full free pan over revealed areas.

**Passive turn (opponent acting):** Camera pans to the active entity only if the target tile is visible to the local player. If the action is in hidden territory, camera stays. The player can override passive tracking at any time; override persists until the next opponent action.

### 16.6 Save & Load

**Auto-save:** Written after every action; no manual save. Loading restores the exact mid-turn state.

**Single-player saves:** Serialized game state + campaign progression + unlocked maps.

**Multiplayer:** Identical auto-save model; host's machine is the authoritative save location.

### 16.7 Action Log & Replays
- Every action is written to a structured log (player ID, turn, action type, targets, resolution), updated in real-time alongside auto-save.
- Completed and in-progress matches can be replayed from the seed state. The replay viewer provides a bird's-eye view (fog/blackmap bypassed) and supports scrubbing forward and backward. From any replay point the player may branch into a live session. (DIVERGENCE §18 #9)

### 16.8 Message Log
Persistent on-screen log, scrollable and clearable. Records: start-of-turn income summaries, off-screen attacks on own units/buildings, tech research completions, ruin exploration results (including failure messages), and random event details.

---

## 17. Experimental Mode: Naval Units

### 17.1 Experiment Flag
When `NAVAL` is disabled, all Ports, ships, fish tiles, and naval technologies are excluded. Base mechanics are unaffected. (DIVERGENCE §18 #6)

### 17.2 Naval Unit Catalogue

| Unit           | Speed | Range | ATK | DEF | Sight | Cost (F/G) | Abilities   | Promotes To |
|----------------|-------|-------|-----|-----|-------|------------|-------------|-------------|
| TRANSPORT_BOAT | 4     | 1     | 0   | 100 | 8     | 50 / 75    | TRANSPORT   | —           |
| FISHING_BOAT   | 3     | 1     | 50  | 50  | 6     | 100 / 125  | FISHING_NET | —           |
| SAILING_SHIP   | 4     | 1     | 100 | 100 | 8     | 60 / 125   | —           | BATTLE_SHIP |
| BATTLE_SHIP    | 3     | 2     | 150 | 150 | 6     | 125 / 200  | —           | —           |

Naval units traverse Ocean and River tiles only; trained at a Port.

### 17.3 Port Building & Naval Spawning Rules
- Available from Dark Age. No TC adjacency required.
- **Placement:** Must be on a land tile cardinally adjacent to at least one water tile.
- **Spawning:** Trained naval units spawn on the Port's land tile. While there, the unit is immobile and cannot attack, but can be targeted by land units. It gains full naval mobility once it moves onto an adjacent water tile (consumes the move action for that turn).
- **Port repairs:** Naval units on a Port tile restore **20% HP/turn** (50% with `IMPROVED_REPAIR`).
- Standard building defense boost (+20%) applies to any unit on the Port tile.

### 17.4 Fish Resource Tiles
- Static map features.
- A Fishing Boat parked on a Fish tile: **+150 food/turn** (scales with boat HP per §5.8).
- One boat per fish tile. Fish income contributes to the unit cap calculation (§5.7).

### 17.5 Naval Technologies

| Technology      | Age    | Cost (F/G) | Effect                                             |
|-----------------|--------|------------|----------------------------------------------------|
| WIDE_SAILS      | Dark   | 50 / 150   | Fishing Boats and Transport Boats +2 move          |
| IMPROVED_REPAIR | Feudal | 95 / 280   | Naval units restore 50% HP at Port (vs. 20%)       |
| OPEN_PORTS      | Feudal | 95 / 280   | Improves trade rate (−25 to give-amount; see §6.3) |
| BOMBARDMENT     | Castle | 150 / 450  | Battleships +50% ATK vs. buildings (see §9.5)      |
| GOOD_HUNTING    | Castle | 150 / 450  | Naval unit training cost −15 food / −15 gold       |

---

## 18. Divergences from the Original Game

Intentional mechanical differences from *Age of Empires: The Age of Kings* (Nintendo DS, 2006). Everything not listed here should match the original. Each rule that diverges is tagged `(DIVERGENCE §18 #n)` where it is defined; search for `DIVERGENCE` to find them all.

| #  | Topic                  | Original                                               | This implementation                                                              | See   |
|----|------------------------|--------------------------------------------------------|----------------------------------------------------------------------------------|-------|
| 1  | Unit merging           | Not present                                            | Same-kind, same-player, both below 100 HP, cardinally adjacent units may merge   | §7.9  |
| 2  | Merge battle history   | N/A                                                    | Surviving unit's `battles_entered` is the health-weighted average of both        | §7.9  |
| 3  | SPIES visibility       | Live vision of the 3×3 tiles around every enemy TC, kept up to date; TCs placed after the research are included at placement; no other buildings | Dynamic; recomputed each turn; TC complexes and all enemy Towers; buildings built after research are included as soon as they are placed | §15.2 |
| 6  | Naval warfare          | Not present                                            | Full naval system as opt-in experiment flag                                      | §17   |
| 8  | Map size               | ≤50×50                                                 | Up to 200×200                                                                    | §4.1  |
| 9  | Replay branching       | Not present                                            | Player may branch into a live session from any replay point                      | §16.7 |
| 10 | Relic income           | 100 gold/turn per relic (150 with ILLUMINATION)        | 200 gold/turn per relic, 300 with ILLUMINATION (balance improvement)             | §10.2 |
| 13 | Joan of Arc promotion  | Feudal, Castle and Imperial forms all tagged Imperial-only, so a Joan promoted from the Dark Age stops at her Feudal form (250 / 400); a Joan respawned or started in the Castle / Imperial Age gets that age's form | Hero stats follow the owner's age; Joan gains stats every age (300 / 450 Castle, 350 / 500 Imperial) | §8.2 |
| 14 | Market offers on load  | Re-rolled when a save is loaded (offers are not saved) | Restored exactly; loading replays the action log (§16.6) | §5.9 |
| 15 | Relic removal          | A relic in a Church, active or not, stays there until the Church is destroyed | A Monk may capture the relic from an own active Church; from an inactive Church, as in the original, it cannot | §10.2 |
| 16 | Random events for AI   | Human players only; in wireless games only the host rolls, for its own player, so wireless clients never get events | Every player, AI included, in every non-campaign game | §12.1 |
| 17 | Garrison bonus         | ATK bonus always 0 and building range bonus never read: an unfinished feature (§18.1) | Optional match setting, off by default: +25% ATK from a Tower or Castle, +10% from a TC; +1 range for units with range ≥ 2 on a Tower or Castle (the ROM's `attack_range_bonus`) | §9.1, §9.4 |
| 18 | Genghis Khan Castle form | The respawn / starting-hero table gives the Mongols Genghis's Imperial form in the Castle Age (1000 / 1000, 245 / 350) | Castle form like every other hero (750 / 750, 210 / 315) | §8.4 |
| 19 | Flag removal           | White flag: removed when any building completes on its tile, or when a building next to it is destroyed and none of its 8 neighbours still holds a flag (any inactive building, Mill flag or white flag). Mill flag: removed only when a building completes on its tile, never because its Farms are gone | Each flag tracks its own complex (the buildings its anchor's destruction deactivated) and is removed when its anchor is rebuilt on it or no complex member is still inactive. Another building completed on the flag tile removes the flag and the flags of its complex (those buildings stay inactive) | §5.6 |
| 20 | Relics and inactive Churches | A relic earns in any own Church, even unfinished or inactive; Donate needs only an own Church with an empty slot; dropped relics stack on one tile; a Monk already carrying a relic can capture another (outcome untraced) | Relics earn and can be donated only in an own completed, active Church; a dropped relic goes to the nearest tile without one; a Monk carries at most one relic | §10.2 |
| 21 | Bonus units            | Eight bonus units, locked until unlocked in the player profile (Empire Points shop, §19 #12) | Available to every player when the bonus-units match option is on (off by default and in campaigns); no profile unlock | §5.2a |
| 22 | Start positions        | Start positions are shuffled among the players; pre-placed map objects belong to a player slot (not traced whether they follow the shuffle) | Pre-placed objects belong to a starting position and go to whoever starts there; with 2 players on a 4-position map the two starts are an opposite pair, chosen from the map's geometry. The set pieces fix each seat's side (`fixed_positions`) and draw who moves first instead | §13.2 |
| 23 | Stable civ discount    | Franks, Mongols and Saracens get no Stable discount: their civ techs name a nonexistent "Stables" type | −50 / −50 on the Stable for those three civilizations (310 / 190) | §2.2 |
| 24 | Negative purchase costs | Unit, building and repair costs are not clamped (`WorldObj::GetFoodCost` / `GetGoldCost` subtract every discount); what a purchase at a negative price does is untraced | Each resource of the final cost is clamped at 0, like research costs | §6.4 |
| 25 | Tower DEF bonus        | +25% DEF to every orthogonally adjacent building, whatever its kind | Only buildings in the Tower's town complex (the 3×3 around a live TC) | §5.6 |
| 26 | AI                     | Project-based AI; never researches TREAD_CRANE; uses a hero's first usable power in file order (`HeroPower::AIChoosePower`) | Own AI, built for strength: any tech, powers chosen on their merits, fog of war honest; the original's cheats kept as an option | §13.3 |
| 27 | Building attacks       | Towers, Castles and TCs store `attack_range = 3` and have targeting and strike code that nothing calls: buildings never fire (§18.1) | Optional match setting, off by default: once per turn each fires at an enemy unit within 3 tiles (ATK 100 / 150 / 75, our own values) | §9.6 |
| 28 | Town Center walls      | Debug-only "Build Walls" / "Upgrade Walls" buttons, never offered; price and bonus fields never filled in (§18.1) | Optional match setting, off by default: three levels (Feudal / Castle / Imperial) at 225 / 150 each, +25% DEF per level to the TC and its town buildings; only siege attacks a walled TC from range | §5.12 |
| 29 | Wrapping map           | Not present                                            | Optional match setting, off by default: the map wraps east–west | §4.5 |
| 30 | Joan's conversion      | Joan stores a 45% conversion chance and has conversion code (adjacent targets; the attempt ends the player's turn) that nothing reaches (§18.1) | Optional match setting, off by default: Joan converts an adjacent enemy unit as her action, at the Monk formula from base 45; the turn goes on | §10.4 |
| 31 | Economy score          | Counts the highest number of Villagers and Markets the player has had (running maxima, `ROM Findings/T9.md` #1), so losing them costs nothing | Counts the Villagers and Markets the player has now, so losses lower the score | §13.4 |
| 32 | Military score         | 75 per live unit, whatever its kind or HP: a Militia counts as much as a Paladin, and a unit at 1 HP as much as one at 100 | 75 × (base ATK + DEF) / 200 × HP / 100 per unit: a full-HP Militia 75, a Knight 150, a Paladin 225 | §13.4 |
| 33 | Hannibal's Crossing    | The map file gives the defender a finished Tower, Barracks, Stable and Blacksmith, all working: with the starting 1500 food and gold it trains replacements and researches, and it is eliminated with its last unit. (ROM tracing found this camp on a third player; not checked, §19 #17) | The legacy map file is modified: the Tower is replaced by a half-built Town Center (`unfinished`), and the Barracks, Stable and Blacksmith are idle (`idle_buildings`): units on them rest and get their DEF bonus, but they train and research nothing. The defender cannot replace its army and is eliminated only once its Town Center falls too. The defender also wins if it is still standing when day 100 ends (`hold_out`): a stalemate is a loss for the elephants, where the original lets the game run on. The sides are fixed by seat (`fixed_positions`, #22): seat 1 always plays the elephants, seat 2 the camp, so each side can have its own trained AI | §13.2, §13.6 |
| 34 | Last team standing     | A player is out with no units, no Town Centers and no Castles | In every victory condition, the last team with a working Town Center or a Villager wins; maps where a team starts with neither keep the original's rule. Saves from before the change replay by the original's rule | §13.6 |


### 18.1 Unused Content in the Original
Present in the ROM but unreachable or inert in the shipped game. Not implemented here unless noted. These are not divergences: the original never uses them either.

| Content | In the ROM | Status here |
|---|---|---|
| Elite Light Cavalry | Unit record (Imperial, 150 / 150, cost 195 / 50). No building, Market list or promotion leads to it: Light Cavalry promotes to Knights. | Not implemented |
| Garrison ATK bonus | A unit attacking from a completed Tower, Castle or TC gets ATK % = `floor((attack_bonus + stat7) × (100 + stat8) / 100)`. `attack_bonus` is 0 for all three and stats 7 / 8 appear in no data file, so it is always 0. It is the only wired part of an unfinished "attack building" feature, with the building range bonus (below) and unreferenced Tower / Castle shooting code. | Optional match setting, off by default, with our own values (§9.4, DIVERGENCE §18 #17) |
| Building shots | `DefensiveBuilding::CanTarget` / `Strike` / `ComputeStrike` (built, idle, enemy target in range; one strike through the normal damage code, then a "fired" flag), in no vtable and never called. Tower, Castle and TC store `attack_range = 3`. | Optional match setting, off by default, with our own ATK values (§9.6, DIVERGENCE §18 #27) |
| Building range bonus | Tower and Castle store `attack_range_bonus = 1` (TC 0); its only reader is a getter that nothing calls. Also dead: a walled TC forcing attackers to range 1 (TC walls, below). | Part of the optional garrison bonus (§9.1, DIVERGENCE §18 #17) |
| "On a Church or Wonder" hero power condition | A power condition exists for a hero standing on an own Church or Wonder; none of the five heroes uses it. | Not implemented |
| TC walls | Debug-only "Build Walls" / "Upgrade Walls" buttons that the UI never offers. Each purchase would add TC `+0x130` (never written) to the DEF % of the TC and its town buildings, and force attackers of a walled TC to range 1. Always 0 in the shipped game. | Optional match setting, off by default, with our own price, bonus and age gates; siege exempt from the range rule (§5.12, DIVERGENCE §18 #28) |
| Hero conversion | Joan's files store `convert_rate = 45` and heroes have conversion code (`Hero::TryConvert` first queues an End Day), but no action or AI path reaches it. Heroes never convert. | Optional match setting for Joan, off by default; costs her action, not the turn (§10.4, DIVERGENCE §18 #30) |
| "Upgrade" command | An unlocalised menu action that promotes a unit for free, with no age check; looks like a debug command. | Not implemented |
| Terrain `specials` key | Stored per terrain but never read; the terrain flag `0dce6960` is false on all 17 terrains. | Not implemented |

---

## 19. Open Questions

To verify against the original game (emulator) or decide. Resolved rows are removed; numbers are not reused.

| # | Question | Current assumption |
|---|----------|--------------------|
| 12 | **Empire Points (future feature).** Not implemented for now. The original (`ROM Findings/T9.md` #1): EP are paid at game end only to a local human, and do not depend on score. Missions: 50 × 1.0 / 1.5 / 2.0 / 2.5 for 0–3 bonus goals, +100 when that civ's campaign is complete, +500 more when all five are; a replay pays only the improvement in bonus goals. Other games: table [player count][AI count][rank]: 2p {100,0} {50,0}; 3p {150,50,0} {100,50,0} {75,50,0}; 4p {200,100,50,0} {150,75,50,0} {150,75,50,0} {100,50,50,0}. The guard `GetPlayer(winner)` is passed a team id in Conquest; reading it as "the human's team won" fits the tables (test: 2p vs 1 AI → 50 EP; 4p vs 3 AIs → 100 EP). Lifetime EP set the Emperor Rank (12 ranks at 0, 200, 400, 600, 900, 1200, 1500, 2000, 2500, 3000, 3500, 4000); current EP are spent in the bonus shop (maps, and bonus units, which are a match option here, §18 #21). | No EP, no profile ranks, no shop |
| 16 | **Tech and civ targets by combat type.** The ROM aims category techs and civ deltas at a category id (`cat=INF` in `techs.csv`), which this implementation reads as the unit's combat type (§7.5 Type column). So Villagers, Monks, Joan and Minamoto count as Infantry for CONSCRIPTION, WEAPONSMITHS, SCALE_MAIL and the other Infantry techs (§8.4 already relies on this for hero respawn costs). Not checked in the emulator whether, for example, SCALE_MAIL raises a Villager's DEF. | Category techs apply by combat type, Villagers and Monks included |
| 17 | **Pre-placed objects in the map files.** ROM tracing found three freeplay maps that pre-place objects, two of them giving Castles and armies (§13.2). The shipped `Maps/` files have no Castles: `agincourt` and `hastings` give armies only, and `hannibals_crossing` matches the Barracks, Stable, Blacksmith, Tower and army but on player 2 of a 2-player map, not a third player. Not checked whether the map files or the ROM finding is wrong. | The map files are used as written; `hannibals_crossing`'s Tower is replaced by a half-built Town Center (`unfinished`) and its other buildings are idle (`idle_buildings`, §13.2): units on them rest and get their DEF bonus, but they train and research nothing |
| 18 | **Which units are not combat units.** The ROM gives no DEF % bonus against a striker that is not a `CombatUnit` (type-flag bit 1; `ROM Findings/ALL.md` T1 claim 3). The CSVs do not record each unit's class: every row carries `CombatUnit` fields, the Villager's included. §9.4 names the Villager as the example; Monks are listed as non-fighting (§7.1). | Villagers, Monks and Elite Monks are not combat units (`combat_unit: false` in `units.ron`); every other unit is |
| 19 | **Omens on buildings.** The ROM adds the owner's event value to every DEF sum, buildings included (`world+0x138[owner]`, T1 claim 3), but §12.1 gives the omen to the player's units only. | Units only |
| 20 | **Terrain for Mills and Towers.** `buildings.csv` gives the Mill only a wheat-tile rule and the Tower only a TC-diagonal rule, with no terrain flag, so here they ignore terrain (§5.4). But the TC rule in `ROM Findings/ALL.md` 5a lists "terrain other_buildings_allowed" among the *generic* checks of `Player::CanPlaceBuilding`, which may apply to every building. Not traced whether Mills and Towers pass through that check. | Mills and Towers have no terrain check; Town Centers need other_buildings_allowed |
