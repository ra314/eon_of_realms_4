# Age of Empires: The Age of Kings — PC Clone
## Requirements Document
**Version:** 0.72 | **Status:** Draft

**Companion documents:** `ARCHITECTURE.md` v1.5, `BACKGROUND.md`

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

---

## 2. Civilizations

### 2.1 Playable Civilizations

| Civilization | Hero                   | Art Group        | Resource Bonus               |
|--------------|------------------------|------------------|------------------------------|
| Britons      | Richard the Lionheart  | Britons / Franks | Mining                       |
| Franks       | Joan of Arc            | Britons / Franks | Farming                      |
| Mongols      | Genghis Khan           | Mongols/Saracens | Technology Research Discount |
| Saracens     | Saladin                | Mongols/Saracens | Mining                       |
| Japanese     | Minamoto no Yoshitsune | Japanese         | Farming                      |

### 2.2 Civilization Differentiation
Each civilization has:
- A unique hero unit with conditional powers (§8).
- A unique special unit trainable from Castles (§5.3).
- Per-civilization cost discounts and upcharges.
- A resource bonus (see below).

All per-civilization data is declared in data records. Adding a civilization requires only a new data record.

#### Cost Deltas
Discounts and upcharges are symmetric flat deltas applied to both food and gold:

| Category       | Delta (Food / Gold) |
|----------------|---------------------|
| Units          | ±10 / ±10           |
| Siege Units    | ±20 / ±20           |
| Mills & Mines  | ±30 / ±30           |
| Town Buildings | ±50 / ±50           |
| Castles        | ±100 / ±100         |

An item in a civ's **Discounted** list has the delta subtracted; in its **High-priced** list, added. Other items use base cost. Siege Units are Scorpions, Onagers, and Bombard Cannons; Town Buildings are those with `is_town_building` (§5.1).

| Civilization | Discounted                                                                                     | High-priced                                                                     |
|--------------|------------------------------------------------------------------------------------------------|---------------------------------------------------------------------------------|
| Britons      | ARCHERY_RANGE, CHURCH, CROSSBOWMEN, ARBALESTERS, LONGSWORDSMEN, DOUBLE_HANDED_SWORDSMEN, CHAMPIONS | CAMELS, HORSE_ARCHERS, ONAGERS, BOMBARD_CANNONS                                 |
| Franks       | STABLE, CASTLE, KNIGHTS, CAVALIERS, PALADINS, MONKS                                            | CAMELS, HORSE_ARCHERS, SCORPIONS                                                |
| Mongols      | STABLE, BLACKSMITH, SCOUT_CAVALRY, LIGHT_CAVALRY, HORSE_ARCHERS                                | KNIGHTS, CAVALIERS, PALADINS, CROSSBOWMEN, ARBALESTERS, HAND_CANNONEERS         |
| Saracens     | STABLE, MARKET, LIGHT_CAVALRY, HORSE_ARCHERS, ONAGERS, BOMBARD_CANNONS                         | KNIGHTS, CAVALIERS, PALADINS, LONGSWORDSMEN, DOUBLE_HANDED_SWORDSMEN, CHAMPIONS |
| Japanese     | MILL, MINE, SPEARMEN, PIKEMEN, CROSSBOWMEN, ARBALESTERS, HAND_CANNONEERS                       | CAMELS, KNIGHTS, CAVALIERS, PALADINS                                            |

Source: MANUAL.md, Civilizations. Whether elite/heavy variants inherit these is open (§19).

#### Resource Bonuses
- **Farming** (Franks, Japanese): Mill and Farm food income 50 → 55/turn.
- **Mining** (Britons, Saracens): Mine gold income 150 → 160/turn.
- **Technology Research Discount** (Mongols): −15 food / −15 gold on every tech research.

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

Only techs whose `min_age` matches the player's **current age** count toward the threshold.

### 3.3 Effects on Advance
- New buildings, units, and techs become available.
- A unit with a `promoted_unit` becomes that unit once the player reaches the promoted unit's `age` (§7.3). Example: Archers (Feudal) stay Archers in the Castle Age and become Elite Archers in the Imperial Age. HP and `battles_entered` carry over.
- Hero ATK/DEF update to new age values (§8.2).
- Starting a scenario in a later age grants all prior-age techs automatically.

---

## 4. Map & Grid

### 4.1 Grid Specifications
- Discrete rectangular tile grid; max 200×200.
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

**Special flags:** `NAVAL_ONLY`, `SIEGE_BLOCKED`, `CAVALRY_BLOCKED`, `PLAINS_CHARGE_BONUS`, `DESERT_CHARGE_BONUS`, `WOODSMAN_BONUS`, `ROUGH` (SCOUT units pay at most 2 to enter).

**Full terrain table:**

| Type            | Speed | Sight | DEF% | Range | Sight+ | Special flags                         |
|-----------------|-------|-------|------|-------|--------|---------------------------------------|
| OCEAN           | 1     | 2     | 0    | 0     | 0      | NAVAL_ONLY                            |
| RIVER           | 1     | 2     | 0    | 0     | 0      | NAVAL_ONLY                            |
| ROAD            | 1     | 2     | 0    | 0     | 0      | —                                     |
| PLAINS          | 2     | 2     | 0    | 0     | 0      | PLAINS_CHARGE_BONUS                   |
| PLAINS_ROAD     | 1     | 2     | 0    | 0     | 0      | PLAINS_CHARGE_BONUS                   |
| DESERT          | 2     | 2     | 0    | 0     | 0      | DESERT_CHARGE_BONUS                   |
| DESERT_ROAD     | 1     | 2     | 0    | 0     | 0      | DESERT_CHARGE_BONUS                   |
| DESERT_HILLS    | 3     | 2     | 20   | +1    | +2     | ROUGH                                 |
| BRIDGE          | 2     | 2     | 40   | 0     | 0      | —                                     |
| HILLS           | 3     | 2     | 20   | +1    | +2     | ROUGH                                 |
| HILLS_ROAD      | 1     | 2     | 20   | +1    | +2     | —                                     |
| FOREST          | 3     | 3     | 20   | −1    | 0      | WOODSMAN_BONUS, ROUGH                 |
| FORD            | 3     | 2     | 20   | 0     | 0      | SIEGE_BLOCKED, ROUGH                  |
| SWAMP           | 3     | 3     | 20   | −1    | 0      | SIEGE_BLOCKED, CAVALRY_BLOCKED, ROUGH |
| MOUNTAIN        | 4     | 3     | 40   | +1    | +4     | SIEGE_BLOCKED, ROUGH                  |
| DESERT_MOUNTAIN | 4     | 3     | 40   | +1    | +4     | SIEGE_BLOCKED, ROUGH                  |
| MOUNTAIN_ROAD   | 1     | 3     | 40   | +1    | +4     | —                                     |

### 4.3 Visibility
- **Blackmap:** Never-seen tiles; terrain and units both hidden.
- **Fog of War:** Previously-seen tiles; terrain visible, units/buildings hidden.

Sight is computed via each unit's `sight` stat and tile `sight_cost`. Recomputed at the start of each player's turn and after every action that moves, adds, or removes a friendly unit or building. Both blackmap and fog of war are independently togglable per scenario.

### 4.4 Map Pickups
Goats (+100 Food) and Coin Piles (+100 Gold) trigger when a unit **stops** on their tile — not when passing through. Same trigger mechanic as Ruins (§12.2).

---

## 5. Buildings & Infrastructure

### 5.1 Building Record Fields

| Field               | Notes                                                                         |
|---------------------|-------------------------------------------------------------------------------|
| `kind`              | Canonical identifier (enum)                                                   |
| `min_age`           | Earliest age available                                                        |
| `is_town_building`  | Must be placed cardinally adjacent to a TC; transfers ownership on TC capture |
| `food_income`       | Base food/turn at full HP; scales with `current_hp / 100`                     |
| `gold_income`       | Base gold/turn at full HP; scales with `current_hp / 100`                     |
| `defense_boost`     | % DEF bonus for any unit occupying this tile                                  |
| `defense_stat`      | Building's own base defense strength                                          |
| `cost_food`         | Base food construction cost                                                   |
| `cost_gold`         | Base gold construction cost                                                   |
| `sight`             | Vision radius; all buildings currently 7                                      |
| `footprint`         | 1 = 1×1, 2 = 2×2 (Castle, Wonder)                                            |
| `building_category` | For `buildings_allowed` terrain checks                                        |
| `unit_roster`       | Units produced, keyed by the age they first become available                  |

Max HP is a global constant (100) shared by all units and buildings — not stored per building.

### 5.2 Full Building List

| Building       | Age      | Town? | Income (F/G) | DEF% | Defense | Cost (F/G)  | Key Functions                                          |
|----------------|----------|-------|--------------|------|---------|-------------|--------------------------------------------------------|
| TOWN_CENTER    | Dark     | No    | 25 / 25      | 20   | 500     | 600 / 400   | Age advance, research, trains Villagers, trading       |
| BARRACKS       | Dark     | Yes   | 0 / 0        | 20   | 300     | 360 / 240   | Trains infantry                                        |
| STABLE         | Dark     | Yes   | 0 / 0        | 20   | 300     | 360 / 240   | Trains cavalry                                         |
| PORT           | Dark     | No    | 0 / 0        | 20   | 150     | 250 / 150   | Trains naval units; naval tech (Experimental, §17)     |
| MILL           | Dark     | No    | 50 / 0       | 20   | 250     | 120 / 80    | Food income; enables Farms; placed on wheat            |
| FARM           | Dark     | No    | 50 / 0       | 10   | 100     | 90 / 60     | Food income; must be adjacent to Mill                  |
| MINE           | Dark     | No    | 0 / 150      | 20   | 300     | 360 / 240   | Gold income; placed on gold deposit                    |
| TOWER          | Feudal   | No    | 0 / 0        | 40   | 300     | 225 / 150   | Defensive structure near towns                         |
| ARCHERY_RANGE  | Feudal   | Yes   | 0 / 0        | 20   | 300     | 360 / 240   | Trains ranged units                                    |
| BLACKSMITH     | Feudal   | Yes   | 0 / 0        | 20   | 300     | 360 / 240   | Unlocks ground unit research                           |
| MARKET         | Feudal   | Yes   | 0 / 0        | 20   | 300     | 360 / 240   | Resource trading; trains mercenaries                   |
| CHURCH         | Castle   | Yes   | 0 / 0        | 20   | 300     | 450 / 300   | Trains Monks; relic income; hero respawn               |
| SIEGE_WORKSHOP | Castle   | Yes   | 0 / 0        | 20   | 300     | 450 / 300   | Trains siege units                                     |
| CASTLE         | Castle   | No    | 0 / 0        | 40   | 750     | 900 / 600   | Trains special + civ units; 2×2 footprint              |
| UNIVERSITY     | Castle   | Yes   | 0 / 0        | 20   | 300     | 450 / 300   | Advanced upgrades; defensive and engineering research  |
| WONDER         | Imperial | No    | 100 / 100    | 20   | 1500    | 3000 / 2000 | Victory condition building; 2×2 footprint              |

### 5.2a Per-Building Unit Roster
Units newly available at each age; remain available in all subsequent ages.

**TOWN_CENTER:** Dark — VILLAGER

**BARRACKS:** Dark — MILITIA; Feudal — MEN_AT_ARMS, SPEARMEN; Castle — LONGSWORDSMEN, PIKEMEN; Imperial — DOUBLE_HANDED_SWORDSMEN, ELITE_PIKEMEN, CHAMPIONS

**STABLE:** Dark — SCOUT_CAVALRY; Feudal — LIGHT_CAVALRY; Castle — KNIGHTS, CAMELS; Imperial — CAVALIERS, HEAVY_CAMELS, PALADINS

**ARCHERY_RANGE:** Feudal — ARCHERS, SKIRMISHERS; Castle — ELITE_SKIRMISHERS, HORSE_ARCHERS, CROSSBOWMEN; Imperial — ELITE_ARCHERS, EXPERT_SKIRMISHERS, HEAVY_HORSE_ARCHERS, ARBALESTERS, HAND_CANNONEERS

**SIEGE_WORKSHOP:** Castle — BATTERING_RAMS, SCORPIONS, ONAGERS; Imperial — SIEGE_RAMS, HEAVY_SCORPIONS, BOMBARD_CANNONS

**CHURCH:** Castle — MONKS; Imperial — ELITE_MONKS

**CASTLE:** Dynamic roster — see §5.3a.

**MARKET** (mercenary pool only — see §5.9): Castle — VIKING_BERSERKERS, CHINESE_CHU_KO_NU, PERSIAN_WAR_ELEPHANTS, TURKISH_JANISSARIES, CELTIC_WOAD_RAIDERS, KNIGHTS_TEMPLAR; Imperial — elite variants of each.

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
The Castle's offer is assembled dynamically each time it is queried. It always contains exactly:
1. **Age-appropriate sword unit:** Castle Age → LONGSWORDSMEN; Imperial Age → DOUBLE_HANDED_SWORDSMEN.
2. **Trebuchet** (always included from Castle Age onwards).
3. **Civilization special unit** for the current age (see §5.3 table).

When `civ_specials` is off: the single civ special is replaced by all five civilizations' special units for the current age.

### 5.4 Building Placement Constraints
1. A player with zero Town Centers may only place a Town Center.
2. Target tile's `buildings_allowed` must permit the building category.
3. Building must be available at the player's current age.
4. `is_town_building = true` buildings must be cardinally adjacent to an existing friendly TC.
5. Standalone buildings (Castle, Wonder, Mill, Mine, Farm, Port) do not require TC adjacency.
6. Castles and Wonders occupy a 2×2 footprint; all four tiles must be clear and eligible.
7. Mills must be placed on wheat resource tiles; Mines on gold deposit tiles.
8. Farms may only be placed cardinally adjacent to a Mill.

### 5.4a Town Center Placement Constraints
In addition to the constraints in §5.4:
- Minimum 7 tiles from any existing TC or white-flag tile (Manhattan distance, inclusive on both ends).
- May not be placed on Wheat, Gold Deposit, or Relic tiles.
- May be placed on Ruin, Coin, or Goat tiles; if so, the consumable effect resolves first, then the building is placed.

### 5.4b Building Movement Cost Override
Any tile containing a building costs **1 movement point** to enter, regardless of underlying terrain.

### 5.4c Construction
A new building appears at **50 HP** and is non-operational until the start of its owner's next turn: it cannot train, research, trade, or produce income. It becomes operational before that turn's income is collected.

### 5.5 Tower Placement Rules
Towers may only be placed on the four diagonal tiles adjacent to the player's Town Center.

### 5.6 Town Layout, Capture, and Neutral Building Rules
- The Town Center is the anchor hub. Town Buildings extend cardinally from it; Towers occupy its four diagonals. Multiple TCs may be built; each is an independent hub.

**Capture:** Destroying an enemy TC sets all connected town buildings to neutral and places a white flag on the former TC tile. Building a new TC adjacent to a neutral complex transfers ownership of all connected neutral buildings.

**White flag tile:** Blocks new TC construction within 7 tiles. Disappears when all buildings in its former complex are destroyed, or immediately if the TC had no connected town buildings at destruction.

**Neutral buildings:** Produce no income, cannot be repaired, can be attacked and destroyed by any player.

**Mill-Farm capture:** When a Mill is destroyed, surrounding Farms become neutral. Building a new Mill on the same wheat tile transfers adjacent Farms to the new Mill's owner.

**Relic in a neutral Church:** The relic remains in place and may be recovered by any Monk.

**Tower defense:** Each Tower gives +25% DEF to every town building in its complex that is cardinally adjacent to it.

### 5.7 Building & Unit Caps

| Cap         | Value / Formula                            |
|-------------|--------------------------------------------|
| Town Center | 4 (fixed)                                  |
| Castle      | Equal to player's current TC count         |
| Port        | Equal to Castle cap (Experimental, §17)    |
| Unit        | `min(7, floor(total_eod_resources / 100))` |

`total_eod_resources` = total food + gold income per turn across all sources.

### 5.8 Income Scaling with Building HP
All income-producing buildings (including Fishing Boats) scale income proportionally:

```
income = base_income × (current_hp / 100)
```

Applies without exception, including the Wonder.

### 5.9 Market Training Mechanic
The Market presents a randomly refreshed offer of 3 units.

**Refresh triggers:** Start of the owning player's turn; on age advance. Purchasing a unit does not refresh the remaining slots.

**Pool construction:** All units producible at the player's current age from any building except Town Center, Castle, Market, Church, and Port — plus the six mercenary types from the Market's own roster (§5.2a). The pool is static per age (precomputed at startup).

**Selection:** 3 units sampled without replacement from the pool using the game PRNG.

**Cost surcharge:** Non-mercenary units purchased via the Market cost an additional +50 gold. Mercenary units (§7.2) are exempt. Cost path: §6.4.

### 5.10 Repair
A unit with `BUILD` repairs a friendly building to 100 HP in one action. The cost scales with missing HP; formula TBD (§19).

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
Town Centers support food ↔ gold trading. The Market improves the trade rate via TRADING / BANKING / GUILDS (and OPEN_PORTS when NAVAL is enabled, §17.5).

**Trade rate formula:**

```
give_amount = 250 − (25 × num_trade_improvements)
receive_amount = 100
```

| Improvements | Give | Receive | Notes      |
|--------------|------|---------|------------|
| 0            | 250  | 100     |            |
| 1            | 225  | 100     |            |
| 2            | 200  | 100     |            |
| 3            | 175  | 100     |            |
| 4            | 150  | 100     | NAVAL only |

### 6.4 Cost Modifiers

Percentage reductions apply first, then flat deltas:

```
discounted = base_cost × (100 − pct_reduction) / 100
final_cost = max(0, discounted + civilization_flat_delta + market_surcharge
                    − tech_flat_reduction − hero_power_flat_reduction − civ_research_discount)
```

| Term                        | Source                                                         |
|-----------------------------|----------------------------------------------------------------|
| `pct_reduction`             | Buildings only: WHEELBARROW, HAND_CART, TREAD_CRANE (10% each) |
| `civilization_flat_delta`   | §2.2; 0 for unlisted items                                     |
| `market_surcharge`          | +50 gold for non-mercenaries bought at a Market (§5.9)         |
| `tech_flat_reduction`       | CONSCRIPTION, HUSBANDRY, TOURNAMENTS, MECH_GUILD, MERCHANTS, GOOD_HUNTING |
| `hero_power_flat_reduction` | Warrior Code, Recruit for the Cause, Patron of the Arts (§8.3) |
| `civ_research_discount`     | Mongols, research only: 15 / 15 (§2.2)                         |

Computed per resource; integer division floors.

---

## 7. Units & Classifications

### 7.1 Unit Categories

| Category | Melee / Ranged  | Notes                                      |
|----------|-----------------|--------------------------------------------|
| Infantry | Melee (range 1) | Standard                                   |
| Cavalry  | Melee (range 1) | Higher move; `is_horse = true` for some    |
| Ranged   | Ranged (≥ 2)    | Standard                                   |
| Siege    | Varies          | Blocked by Ford, Swamp, Mountain           |
| Naval    | Varies          | Ocean/River tiles only (Experimental, §17) |
| Villager | Melee vs bldgs  | BUILD and REPAIR capable                   |
| Monk     | None (melee)    | HEAL, CONVERT, RELIC_CAPTURE               |

### 7.2 Special Unit Classifications

**Mercenaries** — accessible only via the Market's random offer (§5.9); no surcharge on purchase:
Viking Berserkers / Elite, Chinese Chu Ko Nu / Elite, Persian War Elephants / Elite, Turkish Janissaries / Elite, Celtic Woad Raiders / Elite, Knights Templar / Elite.

**Horse units** (for abilities and techs affecting mounted units): Scout Cavalry, Light Cavalry, Knights, Knights Templar, Cavaliers, Paladins, Elite Knights Templar, Richard the Lionheart.

**Ranged siege units** (for abilities and techs affecting ranged siege): Scorpions, Onagers, Trebuchet, Bombard Cannons, Heavy Scorpions.

### 7.3 Unit Record Fields

| Field           | Notes                                                                                     |
|-----------------|-------------------------------------------------------------------------------------------|
| `name`          | Canonical identifier (enum)                                                               |
| `age`           | Age the unit first becomes available (§5.2a, §5.3); used by age-scoped techs and promotion |
| `speed`         | Base move points/turn                                                                     |
| `attack_range`  | Tiles (1 = melee). Fixed base range; never derived at runtime                             |
| `attack_stat`   | Base ATK (0 for heroes — age-dependent; see §8.2)                                         |
| `defense_stat`  | Base DEF (0 for heroes — age-dependent; see §8.2)                                         |
| `cost_food`     | Base food training cost (heroes: always 750)                                              |
| `cost_gold`     | Base gold training cost (heroes: always 750)                                              |
| `sight`         | Vision radius. Default 7; Scout Cavalry 10. Naval units: see §17.2                       |
| `is_horse`      | True for horse cavalry (relevant to SCARES_HORSES)                                        |
| `abilities`     | Set of Ability flags                                                                      |
| `promoted_unit` | Unit kind this becomes on age advance (optional)                                          |
| `category`      | Infantry, Cavalry, Ranged, Siege, Naval, Villager, Monk                                   |
| `is_mercenary`  | True for mercenary units; Market-only access, no surcharge                                |
| `is_hero`       | True for heroes; base ATK/DEF read from CivRecord                                         |
| `civ_exclusive` | Owning civilization for heroes and special units                                          |

Max HP is a global constant (100) — not stored per unit.

### 7.4 Special Abilities Catalogue

| Ability            | Effect                                                                              |
|--------------------|-------------------------------------------------------------------------------------|
| ANTI_CAVALRY       | +83% ATK and DEF vs. Cavalry; grants FIRST_STRIKE against Cavalry                  |
| BUILDINGS_ONLY     | May only attack buildings; therefore never counterattacks (§9.1)                    |
| BUILD              | May build and repair buildings                                                      |
| CAUSES_FEAR        | Opponent suffers −25% ATK and DEF                                                   |
| CONVERT            | May attempt to convert enemy units (not heroes); 20% base (§10.3)                  |
| DESERT_CHARGE      | +33% ATK attacking units on Desert terrain lacking DESERT_CHARGE                   |
| FIRST_STRIKE       | Always strikes first; ties = simultaneous exchange (§9.4)                          |
| FISHING_NET        | Can gather Fish resource tiles (Experimental, §17)                                 |
| FRENZY             | ATK and counterattack calculated at full HP (100) regardless of actual HP          |
| HEAL               | Heals a friendly unit for 20% HP per use                                           |
| HERO_POWERS        | Has conditional hero powers (§8)                                                   |
| IMPROVED_CONVERT   | CONVERT with 30% base chance (§10.3)                                               |
| IMPROVED_HEAL      | Heals 30% HP per use                                                               |
| MIN_RANGE_2        | Cannot attack adjacent targets                                                     |
| NO_COUNTERATTACK   | May not counterattack when attacked                                                 |
| NO_MOVE_AND_ATTACK | May not move and attack in the same turn                                            |
| PLAINS_CHARGE      | +33% ATK attacking units on Plains terrain lacking PLAINS_CHARGE                   |
| RELIC_CAPTURE      | May pick up relics and carry them to a Church                                      |
| RAPID_FIRE         | After defender counterattacks, attacker deals a second hit                         |
| SCARES_HORSES      | +33% ATK and DEF vs. `is_horse = true` units                                       |
| SCOUT              | Pays at most 2 move points to enter `ROUGH` tiles (§4.2)                           |
| SEASONED_VETERAN   | Earns veteran ribbons at 2/4/6 battles instead of 3/6/9                            |
| SKIRMISH           | Gains FIRST_STRIKE against all melee (range = 1) attackers                         |
| TRANSPORT          | Carries up to 2 land units across water tiles (§15.1)                              |
| UNITS_ONLY         | May only attack units, not buildings                                               |
| VOLLEY             | +33% ATK when own HP > 50                                                          |
| WOODSMAN           | +33% ATK and DEF in Forest terrain                                                 |
| ZEAL               | Heals +20 HP after any battle against a unit (not buildings)                       |

### 7.5 Unit Data Table

| Unit                        | Speed | Range | ATK | DEF | Sight | Cost (F/G) | is_horse | Abilities                                         | Promotes To                 |
|-----------------------------|-------|-------|-----|-----|-------|------------|----------|---------------------------------------------------|-----------------------------|
| JOAN_OF_ARC                 | 7     | 1     | —   | —   | 7     | 750/750    | No       | HERO_POWERS                                       | —                           |
| MINAMOTO_YOSHITSUNE         | 7     | 1     | —   | —   | 7     | 750/750    | No       | HERO_POWERS, ANTI_CAVALRY                         | —                           |
| GENGHIS_KHAN                | 10    | 2     | —   | —   | 7     | 750/750    | No       | HERO_POWERS, FIRST_STRIKE                         | —                           |
| SALADIN                     | 10    | 1     | —   | —   | 7     | 750/750    | No       | HERO_POWERS, DESERT_CHARGE, SCARES_HORSES         | —                           |
| RICHARD_THE_LIONHEART       | 10    | 1     | —   | —   | 7     | 750/750    | Yes      | HERO_POWERS, PLAINS_CHARGE                        | —                           |
| VILLAGER                    | 7     | 1     | 50  | 50  | 7     | 100/100    | No       | BUILD                                             | —                           |
| MILITIA                     | 7     | 1     | 100 | 100 | 7     | 75/25      | No       | —                                                 | MEN_AT_ARMS                 |
| SCOUT_CAVALRY               | 12    | 1     | 100 | 100 | 10    | 120/30     | Yes      | SCOUT                                             | —                           |
| ARCHERS                     | 7     | 3     | 150 | 100 | 7     | 105/45     | No       | —                                                 | ELITE_ARCHERS               |
| SKIRMISHERS                 | 7     | 2     | 110 | 110 | 7     | 95/40      | No       | SKIRMISH                                          | ELITE_SKIRMISHERS           |
| LIGHT_CAVALRY               | 10    | 1     | 150 | 150 | 7     | 140/35     | Yes      | PLAINS_CHARGE                                     | KNIGHTS                     |
| MEN_AT_ARMS                 | 7     | 1     | 150 | 150 | 7     | 95/30      | No       | —                                                 | LONGSWORDSMEN               |
| SPEARMEN                    | 7     | 1     | 100 | 150 | 7     | 115/40     | No       | ANTI_CAVALRY                                      | PIKEMEN                     |
| CROSSBOWMEN                 | 7     | 3     | 200 | 175 | 7     | 125/50     | No       | NO_MOVE_AND_ATTACK                                | ARBALESTERS                 |
| ELITE_SKIRMISHERS           | 7     | 2     | 150 | 150 | 7     | 125/50     | No       | SKIRMISH                                          | EXPERT_SKIRMISHERS          |
| HORSE_ARCHERS               | 10    | 2     | 150 | 150 | 7     | 125/50     | No       | —                                                 | HEAVY_HORSE_ARCHERS         |
| LONGSWORDSMEN               | 7     | 1     | 200 | 200 | 7     | 130/45     | No       | —                                                 | DOUBLE_HANDED_SWORDSMEN     |
| PIKEMEN                     | 7     | 1     | 150 | 200 | 7     | 160/55     | No       | ANTI_CAVALRY                                      | ELITE_PIKEMEN               |
| KNIGHTS                     | 10    | 1     | 200 | 200 | 7     | 190/45     | Yes      | PLAINS_CHARGE                                     | CAVALIERS                   |
| CAMELS                      | 10    | 1     | 200 | 200 | 7     | 200/50     | No       | DESERT_CHARGE, SCARES_HORSES                      | HEAVY_CAMELS                |
| SCORPIONS                   | 7     | 3     | 350 | 250 | 7     | 65/190     | No       | NO_MOVE_AND_ATTACK, NO_COUNTERATTACK, UNITS_ONLY  | —                           |
| BATTERING_RAMS              | 7     | 1     | 400 | 325 | 7     | 50/155     | No       | NO_COUNTERATTACK, BUILDINGS_ONLY                  | —                           |
| ONAGERS                     | 7     | 3     | 275 | 275 | 7     | 60/180     | No       | NO_MOVE_AND_ATTACK, NO_COUNTERATTACK              | —                           |
| MONKS                       | 9     | 1     | 50  | 150 | 7     | 50/155     | No       | CONVERT, HEAL, RELIC_CAPTURE                      | ELITE_MONKS                 |
| VIKING_BERSERKERS           | 7     | 1     | 200 | 200 | 7     | 170/105    | No       | FRENZY                                            | ELITE_VIKING_BERSERKERS     |
| CHINESE_CHU_KO_NU           | 7     | 3     | 150 | 150 | 7     | 125/105    | No       | RAPID_FIRE, NO_MOVE_AND_ATTACK                    | ELITE_CHINESE_CHU_KO_NU     |
| TURKISH_JANISSARIES         | 7     | 3     | 250 | 175 | 7     | 145/110    | No       | NO_MOVE_AND_ATTACK                                | ELITE_TURKISH_JANISSARIES   |
| PERSIAN_WAR_ELEPHANTS       | 7     | 1     | 200 | 250 | 7     | 210/105    | No       | CAUSES_FEAR                                       | ELITE_PERSIAN_WAR_ELEPHANTS |
| CELTIC_WOAD_RAIDERS         | 7     | 1     | 200 | 200 | 7     | 200/115    | No       | CAUSES_FEAR                                       | ELITE_CELTIC_WOAD_RAIDERS   |
| KNIGHTS_TEMPLAR             | 10    | 1     | 200 | 200 | 7     | 215/105    | Yes      | ZEAL, PLAINS_CHARGE                               | ELITE_KNIGHTS_TEMPLAR       |
| SAMURAI                     | 9     | 1     | 250 | 250 | 7     | 215/70     | No       | SEASONED_VETERAN                                  | ELITE_SAMURAI               |
| THROWING_AXEMEN             | 7     | 1     | 225 | 250 | 7     | 210/70     | No       | SKIRMISH, WOODSMAN                                | ELITE_THROWING_AXEMEN       |
| LONGBOWMEN                  | 7     | 3     | 225 | 150 | 7     | 185/80     | No       | VOLLEY                                            | ELITE_LONGBOWMEN            |
| MANGUDAI                    | 10    | 2     | 150 | 150 | 7     | 190/80     | No       | FIRST_STRIKE                                      | ELITE_MANGUDAI              |
| MAMELUKES                   | 10    | 1     | 250 | 200 | 7     | 225/55     | No       | DESERT_CHARGE, SCARES_HORSES                      | ELITE_MAMELUKES             |
| DOUBLE_HANDED_SWORDSMEN     | 7     | 1     | 250 | 250 | 7     | 175/50     | No       | —                                                 | —                           |
| ELITE_PIKEMEN               | 7     | 1     | 200 | 250 | 7     | 215/60     | No       | ANTI_CAVALRY                                      | —                           |
| CHAMPIONS                   | 7     | 1     | 300 | 300 | 7     | 235/70     | No       | —                                                 | —                           |
| ELITE_ARCHERS               | 7     | 3     | 200 | 200 | 7     | 190/75     | No       | —                                                 | —                           |
| ARBALESTERS                 | 7     | 3     | 250 | 225 | 7     | 165/60     | No       | NO_MOVE_AND_ATTACK                                | —                           |
| EXPERT_SKIRMISHERS          | 7     | 2     | 190 | 190 | 7     | 145/55     | No       | SKIRMISH                                          | —                           |
| HEAVY_HORSE_ARCHERS         | 10    | 2     | 200 | 200 | 7     | 165/60     | No       | —                                                 | —                           |
| HAND_CANNONEERS             | 7     | 3     | 300 | 225 | 7     | 190/75     | No       | NO_MOVE_AND_ATTACK                                | —                           |
| CAVALIERS                   | 10    | 1     | 250 | 250 | 7     | 245/50     | Yes      | PLAINS_CHARGE                                     | —                           |
| HEAVY_CAMELS                | 10    | 1     | 250 | 250 | 7     | 260/55     | No       | DESERT_CHARGE, SCARES_HORSES                      | —                           |
| PALADINS                    | 10    | 1     | 300 | 300 | 7     | 315/65     | Yes      | PLAINS_CHARGE                                     | —                           |
| BOMBARD_CANNONS             | 7     | 3     | 325 | 325 | 7     | 70/235     | No       | NO_MOVE_AND_ATTACK, NO_COUNTERATTACK              | —                           |
| HEAVY_SCORPIONS             | 7     | 3     | 400 | 300 | 7     | 80/250     | No       | NO_MOVE_AND_ATTACK, NO_COUNTERATTACK, UNITS_ONLY  | —                           |
| SIEGE_RAMS                  | 7     | 1     | 500 | 375 | 7     | 70/230     | No       | NO_COUNTERATTACK, BUILDINGS_ONLY                  | —                           |
| TREBUCHET                   | 7     | 3     | 375 | 350 | 7     | 75/255     | No       | MIN_RANGE_2, NO_MOVE_AND_ATTACK, NO_COUNTERATTACK | —                           |
| ELITE_MONKS                 | 9     | 1     | 50  | 200 | 7     | 60/205     | No       | IMPROVED_CONVERT, IMPROVED_HEAL, RELIC_CAPTURE   | —                           |
| ELITE_VIKING_BERSERKERS     | 7     | 1     | 250 | 250 | 7     | 220/90     | No       | FRENZY                                            | —                           |
| ELITE_CHINESE_CHU_KO_NU     | 7     | 3     | 200 | 200 | 7     | 165/85     | No       | RAPID_FIRE, NO_MOVE_AND_ATTACK                    | —                           |
| ELITE_TURKISH_JANISSARIES   | 7     | 3     | 300 | 225 | 7     | 190/100    | No       | NO_MOVE_AND_ATTACK                                | —                           |
| ELITE_PERSIAN_WAR_ELEPHANTS | 7     | 1     | 250 | 300 | 7     | 275/85     | No       | CAUSES_FEAR                                       | —                           |
| ELITE_CELTIC_WOAD_RAIDERS   | 7     | 1     | 250 | 250 | 7     | 260/100    | No       | CAUSES_FEAR                                       | —                           |
| ELITE_KNIGHTS_TEMPLAR       | 10    | 1     | 250 | 250 | 7     | 285/85     | Yes      | ZEAL, PLAINS_CHARGE                               | —                           |

Hero ATK/DEF: §8.2. Tech-gated units are unlocked by the tech's `UnlockUnit` effect, not by a field on the unit: ARENA → Champions; SQUIRES → Paladins; CHEMISTRY → Hand Cannoneers, Bombard Cannons; SIEGE_ENG → Siege Rams, Heavy Scorpions.

### 7.6 Newly Trained Unit Status
All units, including heroes retrained at a Church, enter the map at **50 HP** and cannot move, attack, or use abilities until their owner's next turn. Being attacked does not change this.

### 7.7 Veteran Status
- `battles_entered` is tracked per unit; ribbon count is always derived, never stored: `ribbons = min(battles_entered / threshold, 3)`.
- Default threshold: 3 battles per ribbon. With `SEASONED_VETERAN`: 2 battles per ribbon.
- Each ribbon grants **+15% ATK and +15% DEF**, additive with all other percentage bonuses before final multiplication.

### 7.8 Unit Passability
- A unit may not end its move on a tile occupied by another unit or building.
- A unit may pass through friendly-occupied tiles but not enemy-occupied tiles.
- Two units can never occupy the same tile simultaneously.

### 7.9 Unit Merging
Two same-kind units owned by the same player (not just the same team), both below 100 HP and cardinally adjacent, may merge. Not present in the original game; see §18.

**Mechanic:** The player moves the initiator adjacent to the target, then selects Merge. The initiator is removed; the target gains HP (capped at 100). The target's `has_acted` is set to true.

**`battles_entered` after merge (health-weighted average):**

```
new_battles = floor(
    (initiator.battles_entered × initiator.hp + target.battles_entered × target.hp)
    / (initiator.hp + target.hp)
)
```

---

## 8. Hero Stats & Powers

### 8.1 Hero Power Architecture
Each hero power is a data record with:
- **Condition:** Predicate over precomputed spatial context.
- **Effect:** Typed delta (HP, ATK%, DEF%, move, range, resources, training/research cost).
- **Scope:** Affected entity set (self, adjacent friendly, visible friendly, adjacent enemy, etc.).
- **Duration:** Until the end of the current turn. HP and resource effects apply once, at activation.

**Activation:** A hero may activate one power per turn. Activation uses the hero's action: the hero may move first, but cannot attack or use another ability that turn. Every power is activated, including those with condition None. The affected units are fixed at activation.

### 8.2 Hero Combat Stats & Growth
Stats update automatically on age advance:

| Hero                  | Dark ATK/DEF | Feudal ATK/DEF | Castle ATK/DEF | Imperial ATK/DEF |
|-----------------------|--------------|----------------|----------------|------------------|
| Joan of Arc           | 200 / 350    | 250 / 400      | 300 / 450      | 350 / 500        |
| Minamoto Yoshitsune   | 160 / 315    | 200 / 360      | 240 / 405      | 280 / 450        |
| Genghis Khan          | 140 / 245    | 175 / 280      | 245 / 350      | 245 / 350        |
| Saladin               | 180 / 280    | 225 / 320      | 270 / 360      | 315 / 400        |
| Richard the Lionheart | 200 / 280    | 250 / 320      | 300 / 360      | 350 / 400        |

*Genghis Khan's stats do not increase between Castle and Imperial Age.*

### 8.3 Hero Power Reference

**Joan of Arc (Franks)**

| Power            | Condition                        | Effect                                |
|------------------|----------------------------------|---------------------------------------|
| Inspiration      | None                             | Joan + cardinal adjacent units +20 HP |
| Divine Purpose   | None                             | All friendly units +5 HP              |
| Blinding Faith   | Enemy units in sight             | All visible enemies −25% DEF          |
| Weakened Resolve | Enemy units adjacent or diagonal | Adjacent/diagonal enemies −25 HP      |

**Minamoto no Yoshitsune (Japanese)**

| Power             | Condition                      | Effect                                               |
|-------------------|--------------------------------|------------------------------------------------------|
| Pillage           | None                           | All friendly units +50% ATK vs. Mills, Mines, Farms  |
| Warrior Code      | Minamoto on a Town Center      | This turn: training cost −20 food / −20 gold         |
| Guard             | Friendlies cardinally adjacent | Adjacent friendly units +33% ATK and DEF             |
| Inspiring General | None                           | Minamoto + adjacent units +15 HP                     |

**Genghis Khan (Mongols)**

| Power              | Condition                       | Effect                                         |
|--------------------|---------------------------------|------------------------------------------------|
| Patron of the Arts | Genghis on a Town Center        | This turn: research cost −50 food / −50 gold   |
| Nomadic Travel     | Friendlies adjacent or diagonal | Adjacent/diagonal friendly units +5 move       |
| Overwhelming Siege | Friendlies in sight             | Friendly units in sight +33% ATK vs. buildings |
| Mongol Terror      | Enemies in sight                | Enemy units in sight −25% DEF                  |

**Saladin (Saracens)**

| Power                 | Condition                      | Effect                                       |
|-----------------------|--------------------------------|----------------------------------------------|
| Benefactor            | Saladin on a Town Center       | +100 gold to treasury immediately            |
| Rain of Arrows        | Friendly ranged units in sight | Ranged units in sight +33% ATK               |
| Aura of Invincibility | Friendly units in sight        | Friendly units in sight +33% DEF             |
| Hit and Run           | Friendlies cardinally adjacent | Adjacent friendly units +2 move and +25% ATK |

**Richard the Lionheart (Britons)**

| Power                 | Condition                       | Effect                                       |
|-----------------------|---------------------------------|----------------------------------------------|
| Reckless and Fierce   | Enemies adjacent or diagonal    | Adjacent/diagonal enemies −20 HP             |
| Superb Leader         | Friendly units in sight         | Friendly units in sight +25% ATK             |
| Recruit for the Cause | Richard on a Town Center        | This turn: training cost −20 food / −20 gold |
| Firing Line           | Friendly ranged units in sight  | Ranged units in sight +1 range               |

### 8.4 Hero Respawn Rules
- Retrained at any friendly Church for **750 food / 750 gold**.
- Enters per §7.6.
- **Disabled during campaign missions.**

---

## 9. Combat Resolution

### 9.1 Attack Eligibility
- A unit may attack if it has an unused action and is not in its inactive training period (§7.6). Each unit has one action per turn: attack, ability use, hero power, build, repair, or merge.
- Buildings never attack or counterattack.
- A unit may move and then attack unless it has `NO_MOVE_AND_ATTACK`.
- Melee units (range 1): cardinal targets only (no diagonals).
- Ranged units: any cell within effective range.
- **Naval targeting restriction:** Naval units may only be targeted by ranged units (range ≥ 2) or other naval units.

### 9.2 Pre-Battle Preview
Before committing to an attack, the player sees:
- Both units' current HP and predicted HP after combat.
- Effective ATK and DEF breakdown (terrain, tech, abilities, hero powers, veteran ribbons).
- Combat advisor icon (favorable/unfavorable).
- Option to cancel with no action cost.

### 9.3 Damage Formula
Effective ATK scales with HP:

```
effective_atk = base_atk × (current_hp / max_hp)
```

Damage dealt to the defender:

```
health_lost = (attacker_effective_atk / (2 × defender_effective_def)) × 100
```

Computed as `(atk × 100) / (2 × def)` and clamped to `[0, defender.current_hp]`. All arithmetic is integer; division floors. Stats are not rounded to multiples of 5.

### 9.4 Battle Resolution Sequence

```
1. Compute attacker effective_atk and defender effective_def
2. Resolve FIRST_STRIKE ordering
3. Attacker deals damage to defender
4. If defender survives and counterattack is not suppressed:
   a. Recompute defender effective_atk using post-damage HP
   b. Defender deals damage to attacker
5. If attacker has RAPID_FIRE: attacker deals a second hit
6. Apply ZEAL post-battle healing if applicable
7. Remove units at 0 HP from the map
8. Emit AudioEvent and MessageLog entry
```

**FIRST_STRIKE ordering:** A unit strikes first if it has `FIRST_STRIKE` unconditionally, or conditionally (`ANTI_CAVALRY` vs Cavalry; `SKIRMISH` vs melee attackers). Attacker goes first unless the defender has first strike and the attacker does not. If both have it, neither has the advantage (simultaneous exchange).

**Modifier stack** (additive, then multiplied against base): terrain DEF%, ability multipliers, hero power ATK/DEF mods, tech bonuses, veteran bonus (+15% per ribbon).

### 9.5 Attack Advantages & Matchup Modifiers

```
effective_atk = atk × (1 + modifier)
```

| Attacker Type | Target Type | Modifier |
|---------------|-------------|----------|
| RANGED        | BUILDING    | −0.50    |
| CAVALRY       | INFANTRY    | +0.33    |
| CAVALRY       | RANGED      | +0.33    |
| CAVALRY       | BUILDING    | −0.50    |
| INFANTRY      | SIEGE       | +0.33    |
| INFANTRY      | BUILDING    | +0.33    |
| SIEGE         | BUILDING    | +0.50    |

Naval units have no type-based bonus or penalty. Unlisted combinations default to 0.

**Tech overrides:**

| Tech           | Affected Units | Matchup Changed        | New Modifier        |
|----------------|----------------|------------------------|---------------------|
| FLAMING_ARROWS | All ranged     | RANGED vs BUILDING     | 0 (penalty removed) |
| SAPPERS        | All infantry   | INFANTRY vs BUILDING   | +0.50               |
| BOMBARDMENT    | Battleships    | BATTLESHIP vs BUILDING | +0.50               |

`BALLISTICS` gives ranged siege (base `attack_range` > 1; terrain and hero range bonuses ignored) +25% ATK, additive with the type-advantage modifier.

---

## 10. Monks, Relics & Conversion

### 10.1 Monks & Healing
Monks trained at Church (Castle Age+). Values stack additively with tech modifiers.

**Healing per use:**
- `HEAL`: 20% base; +5% REDEMPTION; +5% ATONEMENT → max 30%.
- `IMPROVED_HEAL`: 30% base; +5% REDEMPTION; +5% ATONEMENT → max 40%.

### 10.2 Relics
- Static map objects; picked up by any Monk moving onto their tile.
- Dropped on the carrier's tile if the Monk is killed.
- Held in a Church: **+200 gold/turn** (divergence from original; see §18).
- `ILLUMINATION` tech: increases relic income to **300 gold/turn**.

### 10.3 Conversion
**Range:** Manhattan distance ≤ 2 (divergence from original; see §18).

**Chance (additive):**
- `CONVERT`: 20% base; +5% FERVOR; +5% PRINTING → max 30%.
- `IMPROVED_CONVERT`: 30% base; +5% FERVOR; +5% PRINTING → max 40%.

A successfully converted unit joins the player's faction at full HP, retaining all `battles_entered` and derived ribbons (divergence; see §18).

---

## 11. Technology & Research

### 11.1 Architecture & Timing
Technologies are data records. Each effect is a typed modifier delta scoped to a target predicate. Adding a tech that fits an existing effect variant requires no engine changes.

**Timing:** Cost paid when research begins; effects become active at the start of the **following turn**.

### 11.2 Technology Catalogue

#### Dark Age

| Technology    | Building    | Cost (F/G) | Effect                 |
|---------------|-------------|------------|------------------------|
| LOOM          | Town Center | 50 / 150   | All Villagers +50% DEF |
| TOWN_SCOUTS   | Town Center | 50 / 150   | Town Centers +4 sight  |
| LEATHER_SOLES | Town Center | 50 / 150   | All Villagers +1 move  |
| WEAPONSMITHS  | Barracks    | 50 / 150   | Militia +25% ATK       |

#### Feudal Age

| Technology    | Building     | Cost (F/G) | Effect                              |
|---------------|--------------|------------|-------------------------------------|
| TOWN_WATCH    | Town Center  | 95 / 280   | TC +20% DEF, +2 sight               |
| WHEELBARROW   | Town Center  | 125 / 375  | Building cost −10%                  |
| HORSE_COLLAR  | Mill         | 95 / 280   | Food income +10%                    |
| ADV_MINING    | Mine         | 95 / 280   | Mine income +15%                    |
| SCALE_MAIL    | Blacksmith   | 95 / 280   | Age 2 Infantry +25% DEF             |
| SCALE_BARDING | Blacksmith   | 95 / 280   | Age 2 Cavalry +25% DEF              |
| FLETCHING     | Blacksmith   | 95 / 280   | Age 2 Ranged +25% ATK               |
| PADDED_ARMOR  | Blacksmith   | 95 / 280   | Age 2 Ranged +25% DEF               |
| FORGING       | Blacksmith   | 155 / 470  | Age 2 Infantry and Cavalry +25% ATK |
| TRACKING      | Barracks     | 95 / 280   | All Infantry +2 sight               |
| CARTOGRAPHY   | Market       | 95 / 280   | All units +2 sight                  |
| TRADING       | Market       | 95 / 280   | Improves trade rate                 |
| COINAGE       | Market       | 125 / 375  | Gold income +10%                    |

#### Castle Age

| Technology    | Building       | Cost (F/G) | Effect                               |
|---------------|----------------|------------|--------------------------------------|
| TOWN_PATROL   | Town Center    | 150 / 450  | TC +20% DEF, +2 sight                |
| HAND_CART     | Town Center    | 150 / 450  | Building cost −10%                   |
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
| MERCHANTS     | Market         | 150 / 450  | All mercenaries −25 gold             |
| REDEMPTION    | Church         | 150 / 450  | Monks/Elite Monks +5% heal amount    |
| FERVOR        | Church         | 150 / 450  | Monks/Elite Monks +5% conversion     |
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
| FLAMING_ARROWS | Archery Range  | 300 / 900  | Ranged vs BUILDING modifier removed (see §9.5)                                                      |
| SAPPERS        | Castle         | 300 / 900  | Infantry vs BUILDING modifier becomes +0.50 (see §9.5)                                              |
| HOARDINGS      | Castle         | 250 / 750  | Castle +35% DEF                                                                                     |
| SPIES          | Castle         | 300 / 900  | All enemy TC complexes and Towers permanently sighted (§15.2)                                       |
| GUILDS         | Market         | 300 / 900  | Gold income +5%; improves trade rate                                                                |
| ATONEMENT      | Church         | 250 / 750  | Monks/Elite Monks +5% heal amount                                                                   |
| PRINTING       | Church         | 250 / 750  | Monks/Elite Monks +5% conversion                                                                    |
| ILLUMINATION   | Church         | 250 / 750  | Relic gold income +50%                                                                              |
| FAITH          | Church         | 250 / 750  | Monks/Elite Monks +25% DEF                                                                          |
| TREAD_CRANE    | University     | 250 / 750  | Building cost −10%                                                                                  |
| SIEGE_ENG      | University     | 250 / 750  | Unlocks Imperial Age siege units                                                                    |
| ARCHITECTURE   | University     | 250 / 750  | All buildings +5% DEF                                                                               |
| CHEMISTRY      | University     | 250 / 750  | Unlocks Hand Cannoneers and Bombard Cannons                                                         |
| BALLISTICS     | University     | 300 / 900  | Ranged siege +25% ATK (see §9.5)                                                                    |

---

## 12. Random Events & Ruins

### 12.1 Random Events
When enabled, every player receives one random event at the start of each of their turns, rolled independently per player. Effects apply to that player only. Birth Boon ignores the unit cap.

| Event             | Effect                                 |
|-------------------|----------------------------------------|
| Gold Rush         | This turn's gold production +25%       |
| Plentiful Harvest | This turn's food production +25%       |
| Birth Boon        | Gain one Villager on every Town Center |
| Plague            | All units lose 5 HP; units at 0 HP die |

### 12.2 Ruin Effects
Triggered when a unit **stops** on a Ruin tile (not when passing through). The tile is consumed on resolution. One of five outcomes selected with equal probability. All outcomes are logged to the message log.

| Outcome | Effect                                      |
|---------|---------------------------------------------|
| COINS   | +100 gold                                   |
| GOAT    | +100 food                                   |
| DEATH   | Exploring unit loses 50 HP (may die)        |
| TECH    | Receive one unresearched technology         |
| UNIT    | Spawn a new unit adjacent to the Ruin       |

**TECH selection:** Search for an unresearched tech in the player's current age first (including techs with unmet building prerequisites). If none found, descend through prior ages. If no tech is available at any age, log this to the player. Log the tech name if one is granted.

**UNIT spawning:** Spawn `ruin_unit_for_age(player.age)` on a non-water, non-occupied tile adjacent to the ruin, searching outward in a spiral. If no valid tile exists, log this to the player. Spawning may exceed the unit cap.

**Ruin unit by age:** Dark — Militia; Feudal — Men at Arms; Castle — Longswordsmen; Imperial — Double-Handed Swordsmen.

---

## 13. Game Modes & Victory Conditions

### 13.1 Campaign Mode
- Five campaigns (one per civilization), 5–6 missions each.
- Campaign 1 (Franks / Joan of Arc) is the introductory tutorial.
- Mission, dialog, and objective data are external data files. Adding a campaign requires no engine changes unless it needs a new objective type.
- Per-mission config defines: starting age, initial resources, win/bonus objectives, blackmap/fog status, AI personalities, and whether hero respawning is enabled.

### 13.2 Single Scenario (Freeplay) Mode
**Configurable options:** Map, civilization, team layout, difficulty, up to 3 AI opponents, victory condition, starting age, blackmap, fog of war, civilization specials (on/off), heroes (on/off), random events (on/off).

**`civ_specials = false`:** Removes civ cost discounts/upcharges and special-unit exclusivity (all five civ specials become available to all players from the Castle). Does **not** remove heroes, hero stats, or hero powers. `heroes_enabled` is an independent orthogonal flag.

**Starting state (Empire Map Mode):**

| Heroes setting | Starting units                                      |
|----------------|-----------------------------------------------------|
| OFF            | 1 Villager + 2 basic units for starting age         |
| ON             | 1 Villager + 1 Hero + 1 basic unit for starting age |

*Basic unit mapping:* Dark = Militia; Feudal = Men at Arms; Castle = Longswordsmen; Imperial = Double-Handed Swordsmen.

### 13.3 AI Personalities & Difficulties
Three difficulties (Easy, Medium, Hard) × three personalities:

| Personality | Behaviour                                  |
|-------------|---------------------------------------------|
| Attila      | Aggressive; prioritises military expansion  |
| Turtle      | Defensive; fortifies before engaging        |
| Ave         | Balanced aggression and economy             |

### 13.4 Scoring & Empire Points
Points awarded on mission and scenario completion, plus optional objective bonuses.

**Profile tracks:** Current EP (spendable in bonus shop for maps/units) and Lifetime EP (determines Emperor Rank: Peasant → Emperor).

**Score categories:** Military (units/buildings/techs, cumulative damage dealt), Economy (Villager count, economic buildings/techs, income, treasury), Research (technologies researched, weighted by cost tier; bonus per age reached), Exploration (tiles out of Blackmap, ruins explored).

### 13.5 Wonder Victory Timer
The timer resets **only** if the Wonder is completely destroyed. Damage without destruction does not pause or reset the timer.

### 13.6 Victory Conditions

| Condition  | Win condition                                                                                            |
|------------|----------------------------------------------------------------------------------------------------------|
| Conquest   | Destroy every unit **and** building of all opposing players. Zero TCs alone does not eliminate a player. |
| Wonder     | Advance to Imperial Age, build a Wonder, keep it standing for the required number of days (default 15).  |
| Time Limit | Fixed duration (20, 40, or 60 days). Highest Empire Points when the limit is reached wins.               |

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
Permanently and dynamically reveals (recomputed each turn from current map state):
- All enemy Town Center complexes (TC tile + all cardinally adjacent town buildings).
- All enemy-owned Towers.

Buildings constructed after SPIES was researched are included from the following turn. Does not reveal enemy units or standalone non-town buildings outside TC complexes. Divergence from original; see §18.

---

## 16. Non-Functional Requirements

### 16.1 Backend/Frontend Separation
- Core engine: pure Rust, no Godot dependencies.
- Godot interfaces via GDExtension only.
- Backend exposes a strictly typed API over explicitly mutated state structs.
- Frontend: rendering, audio, and input translation only — no game logic.

### 16.2 Testability, Determinism & Performance
- All game rules, pathfinding, and combat must be testable via Rust unit tests with no Godot instance.
- Integer-only arithmetic throughout (no floating point).
- PRNG is seeded; seed is serialized with game state.
- **Performance targets:** any single command resolves in < 16 ms; pathfinding on a 200×200 map < 5 ms. AI turn time has no target yet.

### 16.3 Data-Driven Design
Adding new civilizations, units, terrain, techs, or abilities requires only a new data record — no engine code changes. All stat modifications resolve through a single unified modifier stack; no parallel calculation paths.

### 16.4 Serialization & Audio Hooks
- Game states serialize to byte-stable binary (`bincode`) for network and storage; human-readable debug format (JSON or RON) also supported.
- The backend emits typed `AudioEvent` objects; the frontend subscribes for audio playback. Events cover: unit attacks, unit deaths, building destruction, age advance, tech completion, hero power activation.

### 16.5 Camera Behaviour

**Active turn (local player):** Full free pan over revealed areas.

**Passive turn (opponent acting):** Camera pans to the active entity only if the target tile is visible to the local player. If the action is in hidden territory, camera stays. The player can override passive tracking at any time; override persists until the next opponent action.

### 16.6 Save & Load

**Auto-save:** Written after every action; no manual save. Loading restores the exact mid-turn state.

**Single-player saves:** Serialized game state + campaign progression + unlocked maps + current Empire Points.

**Multiplayer:** Identical auto-save model; host's machine is the authoritative save location.

### 16.7 Action Log & Replays
- Every action is written to a structured log (player ID, turn, action type, targets, resolution), updated in real-time alongside auto-save.
- Completed and in-progress matches can be replayed from the seed state. The replay viewer provides a bird's-eye view (fog/blackmap bypassed) and supports scrubbing forward and backward. From any replay point the player may branch into a live session (§18 #9).

### 16.8 Message Log
Persistent on-screen log, scrollable and clearable. Records: start-of-turn income summaries, off-screen attacks on friendly units/buildings, tech research completions, ruin exploration results (including failure messages), and random event details.

---

## 17. Experimental Mode: Naval Units

### 17.1 Experiment Flag
When `NAVAL` is disabled, all Ports, ships, fish tiles, and naval technologies are excluded. Base mechanics are unaffected.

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

Intentional mechanical differences from *Age of Empires: The Age of Kings* (Nintendo DS, 2006).

| #  | Topic                  | Original                                               | This implementation                                                              | See   |
|----|------------------------|--------------------------------------------------------|----------------------------------------------------------------------------------|-------|
| 1  | Unit merging           | Not present                                            | Same-kind, same-player, both below 100 HP, cardinally adjacent units may merge   | §7.9  |
| 2  | Merge battle history   | N/A                                                    | Surviving unit's `battles_entered` is the health-weighted average of both        | §7.9  |
| 3  | SPIES visibility       | Static reveal at research time; new buildings excluded | Dynamic; recomputed each turn; buildings built after research are included        | §15.2 |
| 4  | Monk conversion range  | Range 1 (cardinal adjacency only)                      | Manhattan distance ≤ 2                                                           | §10.3 |
| 5  | Monk conversion chance | Different original percentages                         | CONVERT 20% base; IMPROVED_CONVERT 30% base; FERVOR +5%; PRINTING +5%           | §10.3 |
| 6  | Naval warfare          | Not present                                            | Full naval system as opt-in experiment flag                                      | §17   |
| 7  | Converted unit ribbons | May lose ribbons/battle history                        | Conversion fully retains `battles_entered` and derived ribbons                   | §10.3 |
| 8  | Map size               | ≤50×50                                                 | Up to 200×200                                                                    | §4.1  |
| 9  | Replay branching       | Not present                                            | Player may branch into a live session from any replay point                      | §16.7 |
| 10 | Relic income           | 100 gold/turn                                          | 200 gold/turn (balance improvement)                                              | §10.2 |
| 11 | Stat rounding          | Rounded to nearest multiple of 5                       | Floored to nearest integer; no rounding to 5                                     | §9.3  |

---

## 19. Open Questions

To verify against the original game (emulator) or decide.

| #  | Question                                                                                                                                  | Current assumption                     |
|----|-------------------------------------------------------------------------------------------------------------------------------------------|----------------------------------------|
| 1  | Repair cost formula (§5.10).                                                                                                              | Proportional to missing HP             |
| 2  | Do Archers change stats in the Castle Age (§3.3)?                                                                                         | No; they promote at Imperial           |
| 3  | Do elite/heavy variants (ELITE_PIKEMEN, HEAVY_CAMELS, HEAVY_HORSE_ARCHERS, ELITE_MONKS, HEAVY_SCORPIONS, SIEGE_RAMS) inherit civ deltas (§2.2)? | No                                     |
| 4  | Tower DEF bonus (§5.6): +25% per adjacent Tower, or +25% flat for one or more?                                                           | Per Tower                              |
| 5  | Random events (§12.1): independent per player, or guaranteed different across players in the same round?                                 | Independent                            |
| 6  | Does a new building produce income at the start of the owner's next turn (§5.4c)?                                                        | Yes, at 50% (50 HP)                    |
| 7  | Several base costs in `Discounts/Unit Discount Research.csv` differ from §7.5 (e.g. Camels 210/60 vs 200/50, Champions 250/85 vs 235/70). Which is correct? | §7.5                                   |
