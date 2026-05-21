# Age of Empires: The Age of Kings — PC Clone
## Requirements Document
**Version:** 0.6
**Status:** Draft — pending final author review

---

## 1. Overview

This document defines the requirements for a PC clone of *Age of Empires: The Age of Kings* (Nintendo DS, 2006, Backbone Entertainment / Majesco Entertainment). The goal is faithful mechanical parity with the original game, extended with online multiplayer, save-state support, replay, and a message log, built on a maintainable, AI-assisted-development-friendly codebase.

**Target platform:** PC (Windows, Linux, macOS)
**Backend language:** Rust (pure; no Godot dependencies)
**Frontend / rendering engine:** Godot (GDExtension binding to Rust backend)
**Multiplayer:** Online (dedicated server; one player acts as host) + local hotseat

---

## 2. Scope & Extensibility Goals

The clone targets full mechanical parity with the original DS release. The architecture must make the following extensions straightforward without modifying core engine logic:

- Adding new civilizations beyond the original five (community-requested feature)
- Adding new campaign missions (via data files; no in-engine campaign editor required)
- Larger maps (up to 200×200; original DS maps were at most 50×50)

Features **out of scope** for the initial version:
- Modding tooling exposed to end users
- Audio assets (hooks provided but unused until assets are sourced)

---

## 3. Civilizations

### 3.1 Playable Civilizations

| Civilization | Hero                   | Art Group        | Resource Bonus               |
|--------------|------------------------|------------------|------------------------------|
| Britons      | Richard the Lionheart  | Britons / Franks | Mining                       |
| Franks       | Joan of Arc            | Britons / Franks | Farming                      |
| Mongols      | Genghis Khan           | Mongols/Saracens | Technology Research Discount |
| Saracens     | Saladin                | Mongols/Saracens | Mining                       |
| Japanese     | Minamoto no Yoshitsune | Japanese         | Farming                      |

### 3.2 Civilization Differentiation
Each civilization has:
- A **unique hero unit** with conditional powers (see §6)
- A **unique Special Unit** trainable from Castles (see §8.3)
- A per-civilization table of **discounted** and **high-priced** units and buildings
- A **resource bonus** that persistently benefits one area of the economy or research

All per-civilization data (discounts, bonuses, hero identity, special unit) is declared in data records. Adding a new civilization requires only a new data record; no engine code changes.

---

## 4. Map & Grid

### 4.1 Grid
- The map is a discrete rectangular tile grid; maximum supported size is **200×200**
- Each cell holds at most one unit and at most one building
- The camera provides a top-down overhead view

### 4.2 Terrain Types

All terrain is defined by a data record. No terrain-specific logic may be hardcoded; all modifiers are read from the data table.

| Field               | Type    | Meaning                                                      |
|---------------------|---------|--------------------------------------------------------------|
| `type`              | enum    | Canonical terrain identifier                                 |
| `speed_cost`        | u8      | Move points consumed to enter this tile                      |
| `sight_cost`        | u8      | Sight points consumed to see through this tile               |
| `defense_boost`     | u8 (%)  | % defense bonus for unit occupying this tile                 |
| `range_boost`       | i8      | Range modifier (may be negative) for unit on this tile       |
| `sight_boost`       | u8      | Sight bonus for unit standing on this tile                   |
| `terrain_id`        | u8      | Tileset / rendering hint                                     |
| `buildings_allowed` | flags   | Bitmask of building categories permitted on this tile        |
| `specials`          | flags   | Bitmask of special movement/combat rules (see below)         |

**Terrain special flags** (each is a distinct bit):
- `NAVAL_ONLY` — only naval units may traverse
- `SIEGE_BLOCKED` — siege units cannot enter
- `CAVALRY_BLOCKED` — cavalry and siege units cannot enter (Swamp)
- `PLAINS_CHARGE_BONUS` — cavalry gain +33% ATK attacking units here without PLAINS_CHARGE
- `DESERT_CHARGE_BONUS` — camels gain +33% ATK attacking units here without DESERT_CHARGE

**Full terrain table:**

| Type            | Speed | Sight | DEF% | Range | Sight+ | Special flags                   |
|-----------------|-------|-------|------|-------|--------|---------------------------------|
| OCEAN           | 1     | 2     | 0    | 0     | 0      | NAVAL_ONLY                      |
| RIVER           | 1     | 2     | 0    | 0     | 0      | NAVAL_ONLY                      |
| ROAD            | 1     | 2     | 0    | 0     | 0      | —                               |
| PLAINS          | 2     | 2     | 0    | 0     | 0      | PLAINS_CHARGE_BONUS             |
| PLAINS_ROAD     | 1     | 2     | 0    | 0     | 0      | PLAINS_CHARGE_BONUS             |
| DESERT          | 2     | 2     | 0    | 0     | 0      | DESERT_CHARGE_BONUS             |
| DESERT_ROAD     | 1     | 2     | 0    | 0     | 0      | DESERT_CHARGE_BONUS             |
| DESERT_HILLS    | 3     | 2     | 20   | +1    | +2     | —                               |
| BRIDGE          | 2     | 2     | 40   | 0     | 0      | —                               |
| HILLS           | 3     | 2     | 20   | +1    | +2     | —                               |
| HILLS_ROAD      | 1     | 2     | 20   | +1    | +2     | —                               |
| FOREST          | 3     | 3     | 20   | −1    | 0      | —                               |
| FORD            | 3     | 2     | 20   | 0     | 0      | SIEGE_BLOCKED                   |
| SWAMP           | 3     | 3     | 20   | −1    | 0      | SIEGE_BLOCKED, CAVALRY_BLOCKED  |
| MOUNTAIN        | 4     | 3     | 40   | +1    | +4     | SIEGE_BLOCKED                   |
| DESERT_MOUNTAIN | 4     | 3     | 40   | +1    | +4     | SIEGE_BLOCKED                   |
| MOUNTAIN_ROAD   | 1     | 3     | 40   | +1    | +4     | —                               |

### 4.3 Building Placement Constraints
1. Target tile's `buildings_allowed` field must permit the building category
2. Building must be available in the player's current age
3. `is_town_building = true` buildings must be placed orthogonally adjacent to an existing Town Center
4. Standalone buildings (Castle, Wonder, Mill, Mine, Farm, Port) do not require adjacency to a Town Center
5. Castles and Wonders occupy a **2×2 footprint**; all four tiles must be clear and eligible
6. Mills must be placed on wheat resource tiles; Mines on gold deposit tiles
7. Farms may only be placed orthogonally adjacent to a Mill

### 4.4 Visibility

**Blackmap:** Tiles never seen by the player are fully hidden — no terrain, units, or buildings rendered.

**Fog of War:** Tiles previously seen but not currently within any friendly unit's sight range show terrain but conceal units and buildings.

Sight uses the unit's `sight` stat and the tile's `sight_cost`. Sight is recomputed at the start of each player's turn after all actions from the previous turn are resolved.

Both Blackmap and Fog of War are independently togglable per scenario (scenario setup option).

### 4.5 Map Pickups
Goats and Coin Piles are map pickups. Any unit moving onto their tile captures them
instantly, identical in mechanic to Ruins. Goats yield **+100 Food**; Coin Piles yield
**+100 Gold**.

---

## 5. Units

### 5.1 Unit Categories

| Category | Melee / Ranged | Notes                                         |
|----------|----------------|-----------------------------------------------|
| Infantry | Melee (range 1)| Standard                                      |
| Cavalry  | Melee (range 1)| Higher move; `is_horse = true` for some       |
| Ranged   | Ranged (≥ 2)   | Standard                                      |
| Siege    | Varies         | Blocked by Ford, Swamp, Mountain              |
| Naval    | Varies         | Ocean/River tiles only                        |
| Villager | Melee vs bldgs | BUILD and REPAIR capable                      |
| Monk     | None (melee)   | HEAL, CONVERT, RELIC_CAPTURE                  |

### 5.2 Unit Record Fields

| Field               | Notes                                                            |
|---------------------|------------------------------------------------------------------|
| `name`              | Canonical unit identifier (enum)                                 |
| `speed`             | Base move points per turn                                        |
| `attack_range`      | Tiles (1 = melee)                                                |
| `attack_stat`       | Base attack strength                                             |
| `is_horse`          | True for horse cavalry (relevant to SCARES_HORSES ability)       |
| `abilities`         | Set of SpecialAbility flags                                      |
| `promoted_unit_name`| Unit this becomes when the player advances an age (optional)     |
| `required_tech`     | Technology that must be researched before this unit can be trained|

Defense stat, HP, and sight are determined separately and are not part of the unit data proto (exact values TBD from original data).

### 5.3 Newly Trained Unit Rule
All units including heroes retrained at a Church enter the map at **50 HP** and are
**inactive for the remainder of the turn they are trained**. They may not move, attack,
or use any ability until the start of the next turn. Being attacked during the inactive
period does not grant activation — the unit remains inactive until the next day
regardless. The unit simply survives in a damaged state if it is attacked.

This is not a condition on HP. A unit at 50 HP that was trained this turn is inactive.
A unit at 50 HP that was trained on a prior turn and has since taken damage is fully
active.

### 5.4 Special Abilities

Abilities are a closed enum. Combat logic queries the set; it never branches on unit type. New abilities require only a new variant and a resolver function.

| Ability          | Effect                                                                              |
|------------------|-------------------------------------------------------------------------------------|
| ANTI_CAVALRY     | +83% ATK and DEF vs. Cavalry; grants FIRST_STRIKE against Cavalry                  |
| BUILDINGS_ONLY   | May only attack buildings                                                           |
| BUILD            | May build and repair buildings                                                      |
| CAUSES_FEAR      | Opponent always suffers −25% ATK and DEF                                           |
| CONVERT          | May attempt to convert enemy units (20% base; see §13.3)                           |
| DESERT_CHARGE    | +33% ATK attacking units on Desert terrain that lack DESERT_CHARGE                 |
| FIRST_STRIKE     | Always strikes first, even defending; ties = both strike simultaneously             |
| FISHING_NET      | Can gather Fish resource tiles                                                      |
| FRENZY           | Attacks and counterattacks at full HP (100) regardless of actual HP                 |
| HEAL             | Heals a friendly unit for 20% HP per use                                           |
| HERO_POWERS      | Has conditional hero powers (see §6)                                               |
| IMPROVED_CONVERT | CONVERT with higher success chance (30% base; see §13.3)                           |
| IMPROVED_HEAL    | Heals 30% HP per use                                                               |
| MIN_RANGE_2      | Minimum attack range of 2 tiles (cannot attack adjacent targets)                   |
| NO_COUNTERATTACK | May not counterattack when attacked                                                 |
| NO_MOVE_AND_ATTACK| May not move and attack in the same turn                                           |
| PLAINS_CHARGE    | +33% ATK attacking units on Plains terrain that lack PLAINS_CHARGE                 |
| RAPID_FIRE       | After defender counterattacks, attacker deals a second hit                          |
| SCARES_HORSES    | +33% ATK and DEF vs. `is_horse = true` units                                       |
| SCOUT            | Mountains, Forest, Hills, Swamps, and Fords cost only 2 move points                |
| SEASONED_VETERAN | Earns veteran ribbons at 2/4/6 battles instead of 3/6/9                            |
| SKIRMISH         | Gains FIRST_STRIKE against all melee (range = 1) attackers                         |
| TRANSPORT        | Can carry up to 2 units (any type) per boat across water tiles. Loading requires the boarding unit to be on a cardinally adjacent tile. Units may not disembark if the Transport Boat has already moved that turn. Carried units have no tile position — they are removed from the map and stored inside the boat. Carried units cannot move, attack, or use any ability while embarked. If the boat is destroyed, all carried units are destroyed with it (no survival mechanic exists currently; if future techs or abilities grant survival, they would apply here). The boat itself is the only valid attack target; carried units cannot be targeted individually. The boat exerts Zone of Control and occupies its tile as a normal unit; carried units contribute nothing to ZoC or passability. |
| UNITS_ONLY       | May only attack units, not buildings (canonical name for "ANTI_PERSONNEL")          |
| VOLLEY           | +33% ATK when own HP > 100 (relevant for FRENZY interactions)                      |
| WOODSMAN         | +33% ATK and DEF when fighting in Forest terrain                                   |
| ZEAL             | Heals +20 HP after any battle against a unit (not buildings)                        |
| RELIC_CAPTURE    | May pick up relics and carry them to a Church                                       |

### 5.5 Unit Data Table

All units, their base stats, abilities, and promotion chains:

| Unit                     | Speed | Range | ATK  | is_horse | Abilities                              | Promotes To              | Req Tech    |
|--------------------------|-------|-------|------|----------|----------------------------------------|--------------------------|-------------|
| JOAN_OF_ARC              | 7     | 1     | —    | No       | HERO_POWERS                            | —                        | —           |
| MINAMOTO_YOSHITSUNE      | 7     | 1     | —    | No       | HERO_POWERS, ANTI_CAVALRY              | —                        | —           |
| GENGHIS_KHAN             | 10    | 2     | —    | No       | HERO_POWERS, FIRST_STRIKE              | —                        | —           |
| SALADIN                  | 10    | 1     | —    | No       | HERO_POWERS, DESERT_CHARGE, SCARES_HORSES | —                     | —           |
| RICHARD_THE_LIONHEART    | 10    | 1     | —    | Yes      | HERO_POWERS, PLAINS_CHARGE             | —                        | —           |
| VILLAGER                 | 7     | 1     | 50   | No       | BUILD                                  | —                        | —           |
| MILITIA                  | 7     | 1     | 100  | No       | —                                      | MEN_AT_ARMS              | —           |
| SCOUT_CAVALRY            | 12    | 1     | 100  | Yes      | SCOUT                                  | —                        | —           |
| ARCHERS                  | 7     | 3     | 150  | No       | —                                      | ELITE_ARCHERS            | —           |
| SKIRMISHERS              | 7     | 2     | 110  | No       | SKIRMISH                               | ELITE_SKIRMISHERS        | —           |
| LIGHT_CAVALRY            | 10    | 1     | 150  | Yes      | PLAINS_CHARGE                          | KNIGHTS                  | —           |
| MEN_AT_ARMS              | 7     | 1     | 150  | No       | —                                      | LONGSWORDSMEN            | —           |
| SPEARMEN                 | 7     | 1     | 100  | No       | ANTI_CAVALRY                           | PIKEMEN                  | —           |
| CROSSBOWMEN              | 7     | 3     | 200  | No       | NO_MOVE_AND_ATTACK                     | ARBALESTERS              | —           |
| ELITE_SKIRMISHERS        | 7     | 2     | 150  | No       | SKIRMISH                               | EXPERT_SKIRMISHERS       | —           |
| HORSE_ARCHERS            | 10    | 2     | 150  | No       | —                                      | HEAVY_HORSE_ARCHERS      | —           |
| LONGSWORDSMEN            | 7     | 1     | 200  | No       | —                                      | DOUBLE_HANDED_SWORDSMEN  | —           |
| PIKEMEN                  | 7     | 1     | 150  | No       | ANTI_CAVALRY                           | ELITE_PIKEMEN            | —           |
| KNIGHTS                  | 10    | 1     | 200  | Yes      | PLAINS_CHARGE                          | CAVALIERS                | —           |
| CAMELS                   | 10    | 1     | 200  | No       | DESERT_CHARGE, SCARES_HORSES           | HEAVY_CAMELS             | —           |
| SCORPIONS                | 7     | 3     | 350  | No       | NO_MOVE_AND_ATTACK, NO_COUNTERATTACK, UNITS_ONLY | —             | —           |
| BATTERING_RAMS           | 7     | 1     | 400  | No       | NO_COUNTERATTACK, BUILDINGS_ONLY       | —                        | —           |
| ONAGERS                  | 7     | 3     | 275  | No       | NO_MOVE_AND_ATTACK, NO_COUNTERATTACK   | —                        | —           |
| MONKS                    | 9     | 1     | 50   | No       | CONVERT, HEAL, RELIC_CAPTURE           | ELITE_MONKS              | —           |
| VIKING_BERSERKERS        | 7     | 1     | 200  | No       | FRENZY                                 | ELITE_VIKING_BERSERKERS  | —           |
| CHINESE_CHU_KO_NU        | 7     | 3     | 150  | No       | RAPID_FIRE, NO_MOVE_AND_ATTACK         | ELITE_CHINESE_CHU_KO_NU  | —           |
| TURKISH_JANISSARIES      | 7     | 3     | 250  | No       | NO_MOVE_AND_ATTACK                     | ELITE_TURKISH_JANISSARIES| —           |
| PERSIAN_WAR_ELEPHANTS    | 7     | 1     | 200  | No       | CAUSES_FEAR                            | ELITE_PERSIAN_WAR_ELEPHANTS | —        |
| CELTIC_WOAD_RAIDERS      | 7     | 1     | 200  | No       | CAUSES_FEAR                            | ELITE_CELTIC_WOAD_RAIDERS| —           |
| KNIGHTS_TEMPLAR          | 10    | 1     | 200  | Yes      | ZEAL, PLAINS_CHARGE                    | ELITE_KNIGHTS_TEMPLAR    | —           |
| SAMURAI                  | 9     | 1     | 250  | No       | SEASONED_VETERAN                       | ELITE_SAMURAI            | —           |
| THROWING_AXEMEN          | 7     | 1     | 225  | No       | SKIRMISH, WOODSMAN                     | ELITE_THROWING_AXEMEN    | —           |
| LONGBOWMEN               | 7     | 3     | 225  | No       | VOLLEY                                 | ELITE_LONGBOWMEN         | —           |
| MANGUDAI                 | 10    | 2     | 150  | No       | FIRST_STRIKE                           | ELITE_MANGUDAI           | —           |
| MAMELUKES                | 10    | 1     | 250  | No       | DESERT_CHARGE, SCARES_HORSES           | ELITE_MAMELUKES          | —           |
| DOUBLE_HANDED_SWORDSMEN  | 7     | 1     | 250  | No       | —                                      | —                        | —           |
| ELITE_PIKEMEN            | 7     | 1     | 200  | No       | ANTI_CAVALRY                           | —                        | —           |
| CHAMPIONS                | 7     | 1     | 300  | No       | —                                      | —                        | ARENA       |
| ELITE_ARCHERS            | 7     | 3     | 200  | No       | —                                      | —                        | —           |
| ARBALESTERS              | 7     | 3     | 250  | No       | NO_MOVE_AND_ATTACK                     | —                        | —           |
| EXPERT_SKIRMISHERS       | 7     | 2     | 190  | No       | SKIRMISH                               | —                        | —           |
| HEAVY_HORSE_ARCHERS      | 10    | 2     | 200  | No       | —                                      | —                        | —           |
| HAND_CANNONEERS          | 7     | 3     | 300  | No       | NO_MOVE_AND_ATTACK                     | —                        | CHEMISTRY   |
| CAVALIERS                | 10    | 1     | 250  | Yes      | PLAINS_CHARGE                          | —                        | —           |
| HEAVY_CAMELS             | 10    | 1     | 250  | No       | DESERT_CHARGE, SCARES_HORSES           | —                        | —           |
| PALADINS                 | 10    | 1     | 300  | Yes      | PLAINS_CHARGE                          | —                        | SQUIRES     |
| BOMBARD_CANNONS          | 7     | 3     | 325  | No       | NO_MOVE_AND_ATTACK, NO_COUNTERATTACK   | —                        | CHEMISTRY   |
| HEAVY_SCORPIONS          | 7     | 3     | 400  | No       | NO_MOVE_AND_ATTACK, NO_COUNTERATTACK, UNITS_ONLY | —          | SIEGE_ENG   |
| SIEGE_RAMS               | 7     | 1     | 500  | No       | NO_COUNTERATTACK, BUILDINGS_ONLY       | —                        | SIEGE_ENG   |
| TREBUCHET                | 7     | 3     | 375  | No       | MIN_RANGE_2, NO_MOVE_AND_ATTACK, NO_COUNTERATTACK | —         | SIEGE_ENG   |
| ELITE_MONKS              | 9     | 1     | 50   | No       | IMPROVED_CONVERT, IMPROVED_HEAL, RELIC_CAPTURE | —           | —           |
| ELITE_VIKING_BERSERKERS  | 7     | 1     | 250  | No       | FRENZY                                 | —                        | —           |
| ELITE_CHINESE_CHU_KO_NU  | 7     | 3     | 200  | No       | RAPID_FIRE, NO_MOVE_AND_ATTACK         | —                        | —           |
| ELITE_TURKISH_JANISSARIES| 7     | 3     | 300  | No       | NO_MOVE_AND_ATTACK                     | —                        | —           |
| ELITE_PERSIAN_WAR_ELEPHANTS | 7  | 1     | 250  | No       | CAUSES_FEAR                            | —                        | —           |
| ELITE_CELTIC_WOAD_RAIDERS| 7     | 1     | 250  | No       | CAUSES_FEAR                            | —                        | —           |
| ELITE_KNIGHTS_TEMPLAR    | 10    | 1     | 250  | Yes      | ZEAL, PLAINS_CHARGE                    | —                        | —           |
| ELITE_SAMURAI            | 9     | 1     | 300  | No       | SEASONED_VETERAN                       | —                        | —           |
| ELITE_THROWING_AXEMEN    | 7     | 1     | 275  | No       | SKIRMISH, WOODSMAN                     | —                        | —           |
| ELITE_LONGBOWMEN         | 7     | 3     | 275  | No       | VOLLEY                                 | —                        | —           |
| ELITE_MANGUDAI           | 10    | 2     | 200  | No       | FIRST_STRIKE                           | —                        | —           |
| ELITE_MAMELUKES          | 10    | 1     | 300  | No       | DESERT_CHARGE, SCARES_HORSES           | —                        | —           |
| TRANSPORT_BOAT           | 4     | 1     | 0    | No       | TRANSPORT                              | —                        | —           |
| FISHING_BOAT             | 3     | 1     | 50   | No       | FISHING_NET                            | —                        | —           |
| SAILING_SHIP             | 4     | 1     | 100  | No       | —                                      | BATTLE_SHIP              | —           |
| BATTLE_SHIP              | 3     | 2     | 150  | No       | —                                      | —                        | —           |

*Hero ATK stats are not listed as they are not used for normal combat; heroes use their powers in place of or in addition to combat.*

### 5.6 Attack Power Decay
A unit's effective ATK scales linearly with remaining HP:
```
effective_atk = base_atk × (current_hp / max_hp)
```
This is a pure function and must be unit-testable in isolation.

### 5.7 Veteran Status
- Up to 3 ribbons; default rate = 1 ribbon per 3 battles (SEASONED_VETERAN = 1 per 2 battles)
- Each ribbon grants **+15% ATK and +15% DEF**
- Bonuses are additive before the final multiplication:
  ```
  effective_stat = base_stat × (1 + sum_of_all_percentage_bonuses)
  ```
  Example: +25% tech bonus and −10% debuff = `base × 1.15`
- Ribbon bonuses are additive with all other percentage bonuses (terrain, ability, tech, hero power). No bonus source uses multiplicative stacking; all percentage modifiers add together into a single sum before the final multiplication.

### 5.8 Unit Passability & Zone of Control
- A unit may not end its move on a tile occupied by another unit or building
- A unit may pass through tiles occupied by friendly or allied units/buildings
- A unit may **not** pass through tiles occupied by enemy units or enemy buildings
- Two units can never occupy the same tile simultaneously

### 5.9 Hero Combat Stats
Heroes have ATK and DEF stats that scale automatically with the player's current age,
identical in timing to the auto-upgrade rule for regular units (§10.3). The canonical
values are:

| Hero | Dark ATK/DEF | Feudal ATK/DEF | Castle ATK/DEF | Imperial ATK/DEF |
|---|---|---|---|---|
| Joan of Arc | 200 / 350 | 250 / 400 | 300 / 450 | 350 / 500 |
| Minamoto Yoshitsune | 160 / 315 | 200 / 360 | 240 / 405 | 280 / 450 |
| Genghis Khan | 140 / 245 | 175 / 280 | 245 / 350 | 245 / 350 |
| Saladin | 180 / 280 | 225 / 320 | 270 / 360 | 315 / 400 |
| Richard the Lionheart | 200 / 280 | 250 / 320 | 300 / 360 | 350 / 400 |

Note: Genghis Khan's stats do not increase between Castle and Imperial Age.

Heroes follow the same 50 HP / inactive-on-train rule as all other units (§5.3).

---

## 6. Hero Powers

### 6.1 Architecture
Hero powers are expressed through a general **power effect system**. Each power is a data record with:
- **Activation condition:** A predicate over precomputed spatial data (`vis_en_units`, `oct_fr_units`, `is_on_tc`, `adj_fr_units`, etc.)
- **Effect:** A typed delta applied to one or more fields (HP, ATK%, DEF%, move, range, resource amount) for a defined target set
- **Scope:** The set of affected entities (self, adjacent friendly, all friendly in sight, adjacent+diagonal enemy, etc.)
- **Duration:** Current turn only unless stated otherwise

The effect system must be able to express without case-specific code:
- Area HP drain or heal (adjacent, diagonal, or all-in-sight)
- Percentage ATK/DEF multiplier (applied to friendly or enemy, scoped by sight or adjacency)
- Flat movement bonus to a target set
- Flat range bonus to a target set (e.g. Firing Line)
- Flat resource addition (e.g. Benefactor)
- Same-turn training cost discount (e.g. Warrior Code)
- Same-turn research cost discount (e.g. Patron of the Arts)

### 6.2 Hero Power Reference

**Joan of Arc (Franks)**
| Power            | Condition                              | Effect                                        |
|------------------|----------------------------------------|-----------------------------------------------|
| Inspiration      | None                                   | Joan + cardinal adjacent units +20 HP         |
| Divine Purpose   | None                                   | All friendly units +5 HP                      |
| Blinding Faith   | Enemy units in Joan's sight            | All visible enemies −25% DEF                  |
| Weakened Resolve | Enemy units adjacent or diagonal       | Adjacent/diagonal enemies −25 HP              |

**Minamoto no Yoshitsune (Japanese)**
| Power             | Condition                           | Effect                                             |
|-------------------|-------------------------------------|----------------------------------------------------|
| Pillage           | None                                | All friendly units +50% ATK vs. Mills, Mines, Farms|
| Warrior Code      | Minamoto on a Town Center           | This turn: training cost −20 food / −20 gold       |
| Minamoto's Guard  | Friendly units cardinally adjacent  | Adjacent friendly units +33% ATK and DEF           |
| Inspiring General | None                                | Minamoto + adjacent units +15 HP                   |

**Genghis Khan (Mongols)**
| Power              | Condition                           | Effect                                          |
|--------------------|-------------------------------------|-------------------------------------------------|
| Patron of the Arts | Genghis on a Town Center            | This turn: research cost −50 food / −50 gold    |
| Nomadic Travel     | Friendly units adjacent or diagonal | Adjacent/diagonal friendly units +5 move        |
| Overwhelming Siege | Friendly units in Genghis' sight    | Friendly units in sight +33% ATK vs. buildings  |
| Mongol Terror      | Enemy units in Genghis' sight       | Enemy units in sight −25% DEF                   |

**Saladin (Saracens)**
| Power                 | Condition                               | Effect                                          |
|-----------------------|-----------------------------------------|-------------------------------------------------|
| Benefactor            | Saladin on a Town Center                | +100 gold added to treasury immediately         |
| Rain of Arrows        | Friendly ranged units in Saladin's sight| Ranged units in sight +33% ATK                  |
| Aura of Invincibility | Friendly units in Saladin's sight       | Friendly units in sight +33% DEF               |
| Hit and Run           | Friendly units cardinally adjacent      | Adjacent friendly units +2 move and +25% ATK   |

**Richard the Lionheart (Britons)**
| Power                 | Condition                               | Effect                                          |
|-----------------------|-----------------------------------------|-------------------------------------------------|
| Reckless and Fierce   | Enemy units adjacent or diagonal        | Adjacent/diagonal enemies −20 HP               |
| Superb Leader         | Friendly units in Richard's sight       | Friendly units in sight +25% ATK               |
| Recruit for the Cause | Richard on a Town Center                | This turn: training cost −20 food / −20 gold   |
| Firing Line           | Friendly ranged units in Richard's sight| Ranged units in sight +1 range                 |

### 6.3 Hero Respawn
- Heroes can be retrained at any friendly Church for **750 food and 750 gold**
- The hero returns at full HP on the **next turn**
- Available in single scenarios and multiplayer; **not** in campaign missions

### 6.4 Unit Categories
Several mechanics target specific categories of units. The canonical membership of each
category is defined in code and reproduced here for reference.

#### Mercenary Units
Mercenaries are trained exclusively at the Market (including their elite variants).
They cost the standard unit price plus a 50g premium.

| Standard | Elite |
|---|---|
| Viking Berserkers | Elite Viking Berserkers |
| Chinese Chu Ko Nu | Elite Chinese Chu Ko Nu |
| Persian War Elephants | Elite Persian War Elephants |
| Turkish Janissaries | Elite Turkish Janissaries |
| Celtic Woad Raiders | Elite Celtic Woad Raiders |
| Knights Templar | Elite Knights Templar |

#### Horse Units
The following units are classified as horses for purposes of techs and abilities that
specifically affect mounted units:
Scout Cavalry, Light Cavalry, Knights, Knights Templar, Cavaliers, Paladins,
Elite Knights Templar, Richard the Lionheart.

#### Ranged Siege Units
The following units are classified as ranged siege for purposes of techs and abilities
that specifically affect ranged siege:
Scorpions, Onagers, Trebuchet, Bombard Cannons, Heavy Scorpions.

---

## 7. Combat

### 7.1 Attack Eligibility
- A unit may attack if it has not used its action this turn and is not in its inactive
training period (see §5.3)
- A unit may move then attack (unless NO_MOVE_AND_ATTACK)
- Melee (range = 1): cardinal adjacent targets only (no diagonal)
- Ranged: any target within effective range (base + terrain range bonus)

**Naval targeting restriction:** Naval units may only be targeted by ranged units
(attack_range ≥ 2) or other naval units. Land melee units may never initiate attacks
against naval units regardless of adjacency.

### 7.2 Pre-Battle Preview
The player sees:
- Both units' current HP
- **Predicted resultant HP** for both units after the exchange
- Effective ATK and DEF for both sides with a **full breakdown** of each modifier contributing to that value (terrain bonus, tech bonuses, ability bonuses, hero power modifiers, veteran bonus)
- Combat advisor prediction: alternating green/red arrow display (up = favourable, down = unfavourable)
- Cancel option with no penalty

### 7.3 Damage Formula
```
health_lost (defender) = (attacker_effective_atk / (2 × defender_effective_def)) × 100
```
Applied as a percentage of the defender's HP. Clamped to [0, current_hp].

### 7.4 Battle Resolution Sequence
```
1. Compute attacker effective_atk and defender effective_def (see modifier stack below)
2. Resolve FIRST_STRIKE ordering
3. Attacker deals damage to defender
4. If defender survives and can counterattack (not NO_COUNTERATTACK):
   a. Recompute defender effective_atk with post-damage HP
   b. Defender deals damage to attacker
5. If attacker has RAPID_FIRE: attacker deals a second hit
6. Apply ZEAL post-battle healing if applicable
7. Remove units at 0 HP from the map
8. Emit AudioEvent and MessageLog entry for the result
```

**Modifier stack (applied additively, then multiplied against base):**
- Terrain DEF% bonus (occupying tile)
- Ability multipliers (ANTI_CAVALRY, SCARES_HORSES, WOODSMAN, PLAINS_CHARGE, DESERT_CHARGE, CAUSES_FEAR)
- Hero power ATK/DEF modifiers (active this turn)
- Technology bonuses (percentage bonuses from researched techs)
- Veteran bonus (+15% per ribbon, additive with other bonuses)

**Special ability interactions:**
- FRENZY: attacker's effective ATK uses HP = 100, ignoring actual HP
- FIRST_STRIKE: reverses turn order for that combatant; both-FIRST_STRIKE = simultaneous
- SKIRMISH: grants FIRST_STRIKE only against melee (range = 1) attackers
- NO_COUNTERATTACK: defender does not get step 4
- MIN_RANGE_2: unit cannot target cardinal adjacent tiles

### 7.5 Unit vs. Building Combat
- UNITS_ONLY units cannot attack buildings
- BUILDINGS_ONLY units cannot attack units
- Most other units can attack either
- Siege units are the primary anti-building tool; tech can improve ATK vs. buildings for other categories
- Damaged buildings reduce their income proportionally to remaining HP percentage

### 7.6 Attack Advantages
When a unit of type A attacks a unit of type B, an advantage modifier is applied to
the attacker's effective ATK. Missing entries are 0 (no modifier). The modifier is
expressed as a multiplier delta applied additively to the base ATK:

$$\text{effective\_atk} = \text{atk} \times (1 + \text{modifier})$$

| Attacker Type | Target Type | Modifier |
|---|---|---|
| RANGED | BUILDING | −0.50 |
| CAVALRY | INFANTRY | +0.33 |
| CAVALRY | RANGED | +0.33 |
| CAVALRY | BUILDING | −0.50 |
| INFANTRY | SIEGE | +0.33 |
| INFANTRY | BUILDING | +0.33 |
| SIEGE | BUILDING | +0.50 |

All other attacker/target type combinations have a modifier of 0. NAVAL units have no
entries in this table and receive no type-based bonus or penalty against any target.

#### Tech and Ability Overrides
Some techs **replace** (not stack with) the base modifier for a specific matchup:

| Tech / Ability | Affected Units | Matchup Changed | New Modifier |
|---|---|---|---|
| FLAMING_ARROWS | All ranged units | RANGED vs BUILDING | 0 (penalty removed) |
| SAPPERS | All infantry | INFANTRY vs BUILDING | +0.50 (replaces +0.33) |
| BOMBARDMENT | Battleships | BATTLESHIP vs BUILDING | +0.50 (replaces base) |

BALLISTICS gives ranged siege units a flat +25% ATK bonus. This is additive with the
type-advantage modifier in the same ATK calculation.

### 7.7 Counterattack Rules — add note on BUILDINGS_ONLY

#### BUILDINGS_ONLY and Counterattacks
Units with the `BUILDINGS_ONLY` ability (e.g. Battering Ram, Siege Ram) can only
initiate attacks against BUILDING-type targets. When such a unit is attacked, the
counterattack eligibility check evaluates whether the `BUILDINGS_ONLY` unit *could
normally attack* the attacker. Since the attacker is not a building, the counterattack
is suppressed. No additional `NO_COUNTERATTACK` flag is required — `BUILDINGS_ONLY`
alone implicitly prevents counterattacks against all non-building attackers.
---

## 8. Buildings

### 8.1 Building Record Fields
- Name, available age, HP, defense_boost, vision radius
- `food_income` / `gold_income` per turn (at full HP; scales with HP%)
- `is_town_building` flag
- List of `produced_units` per age
- Purpose description

### 8.2 Full Building List
| Building        | Age     | Town? | Income (F/G) | DEF% | Key Functions                                          |
|-----------------|---------|-------|--------------|------|--------------------------------------------------------|
| TOWN_CENTER     | Dark    | No    | 25 / 25      | 20   | Age advancement, research, trains Villagers, trading   |
| BARRACKS        | Dark    | Yes   | 0 / 0        | 20   | Trains infantry                                        |
| STABLE          | Dark    | Yes   | 0 / 0        | 20   | Trains cavalry                                         |
| PORT            | Dark    | No    | 0 / 0        | 20   | Trains naval units; naval tech. **Experimental** — only available when Naval mode is enabled (see §25). |
| MILL            | Dark    | No    | 50 / 0       | 20   | Food income; enables Farms; placed on wheat            |
| FARM            | Dark    | No    | 50 / 0       | 10   | Food income; must be adjacent to Mill                  |
| MINE            | Dark    | No    | 0 / 150      | 20   | Gold income; placed on gold deposit                    |
| TOWER           | Feudal  | No    | 0 / 0        | 40   | Defensive structure near towns                         |
| ARCHERY_RANGE   | Feudal  | Yes   | 0 / 0        | 20   | Trains ranged units                                    |
| BLACKSMITH      | Feudal  | Yes   | 0 / 0        | 20   | Unlocks ground unit research                           |
| MARKET          | Feudal  | Yes   | 0 / 0        | 20   | Resource trading; trains mercenaries                   |
| CHURCH          | Castle  | Yes   | 0 / 0        | 20   | Trains Monks; relic income; hero respawn               |
| SIEGE_WORKSHOP  | Castle  | Yes   | 0 / 0        | 20   | Trains siege units                                     |
| CASTLE          | Castle  | No    | 0 / 0        | 40   | Trains Special + civ units; 2×2 footprint              |
| UNIVERSITY      | Imperial| Yes   | 0 / 0        | 20   | Late-game upgrades                                     |
| WONDER          | Imperial| No    | 100 / 100    | 20   | Victory condition building; 2×2 footprint              |

### 8.3 Special Unit Roster

| Unit                   | Civilization | Available Age |
|------------------------|--------------|---------------|
| Samurai / Elite Samurai             | Japanese  | Castle / Imperial |
| Mangudai / Elite Mangudai           | Mongols   | Castle / Imperial |
| Longbowmen / Elite Longbowmen       | Britons   | Castle / Imperial |
| Throwing Axemen / Elite Throwing Axemen | Franks | Castle / Imperial |
| Mamelukes / Elite Mamelukes         | Saracens  | Castle / Imperial |

### 8.4 Building Capture
- Destroying an enemy Town Center and constructing your own grants ownership of connected town buildings
- Destroying an enemy Mill and constructing your own grants ownership of surrounding Farms
- Villagers repair damaged buildings

### 8.5 Town Layout Rules
- Town Center is the anchor hub
- Town Buildings extend in the four cardinal directions from the Town Center
- Towers occupy the four diagonal positions adjacent to the Town Center
- Multiple Town Centers may be built; each is an independent hub

### 8.6 Building & Unit Caps

The following hard caps are enforced per player at all times:

| Cap         | Formula / Value                                                        | Notes                                          |
|-------------|------------------------------------------------------------------------|------------------------------------------------|
| Town Center | 4                                                                      | Always fixed at 4 maximum                     |
| Castle      | Equal to the number of the player's Town Centers                       | Dynamic; scales as TCs are built               |
| Port        | Equal to the Castle cap (i.e. equal to the number of Town Centers)    | Experimental; subject to change                |
| Unit        | `max(7, floor(total_eod_resources / 100))`                            | See below                                      |

**Unit cap detail:**
`total_eod_resources` is the total food **and** gold produced per day (end-of-day
income, summed across all producing buildings, relics, and active modifiers).
The unit cap therefore grows naturally as a player's economy expands.

The Port cap mirrors the Castle cap because both are bounded by Town Center count.
This is flagged as potentially subject to revision as the Naval experimental mode matures.

### 8.7 Income Scaling — new subsection

### Income Scaling with Building HP
All income-producing buildings (including Fishing Boats) produce income proportional
to their current HP:

$$\text{income} = \text{base\_income} \times \frac{\text{current\_hp}}{100}$$

Since max HP is always 100, `current_hp` is also the percentage of full income
produced. This applies to all income buildings without exception, including the Wonder.

### 8.8 Tower placement clarification — new subsection

### Tower placement
Towers may only be placed on the four diagonal tiles adjacent to
the player's Town Center. This is a hard placement restriction, not a convention.

---

## 9. Resources & Economy

### 9.1 Resource Types

| Resource | Source                                  | Notes                                          |
|----------|-----------------------------------------|------------------------------------------------|
| Food     | Farms, Mills, Town Centers, Wonders     | Primary training / construction / age-up cost  |
| Gold     | Mines, Town Centers, Wonders, Relics    | Primary training / research / age-up cost      |
| Goats    | Map pickup (one-time)                   | Converts to +100 Food on capture               |
| Coins    | Map pickup (one-time)                   | Converts to +100 Gold on capture               |
| Relic    | Captured by Monk; delivered to Church   | +200 gold/turn while held in a Church          |
| Ruin     | Explored by any unit                    | Triggers a random effect (see §12)             |
| Fish     | Gathered by Fishing Boats               | Contributes to food income                     |

Fish tiles are static map objects. A Fishing Boat earns **150 food per turn** while
parked on a Fish tile. Only one Fishing Boat may occupy a Fish tile at a time.
Fish is an **experimental resource** and is only present when the Naval experimental
mode is enabled (see §25).

### 9.2 Income Model
- Income is collected at the **start of each player's turn**
- Income = sum of all buildings' per-turn income + relic bonuses + tech modifiers
- Damaged buildings produce income proportional to `current_hp / max_hp`
- A message log entry is emitted showing total food and gold income gained each turn

### 9.3 Resource Trading
- Town Centers support food ↔ gold trading.
- Markets improve the trade rate via TRADING / BANKING / GUILDS technologies.

**Trade Rate Formula**

The base trade rate is **250 of the resource given up for 100 of the resource received**.
Each trade-rate improvement (from TRADING, OPEN_PORTS, BANKING, GUILDS) reduces the
give-up amount by 25, additively:

```
give_amount = TRADE_RATE_BASE − (TRADE_REDUCTION_PER_LEVEL × num_trade_improvements)
receive_amount = 100
```

Where `TRADE_RATE_BASE = 250` and `TRADE_REDUCTION_PER_LEVEL = 25`.

| Improvements | Give | Receive |
|--------------|------|---------|
| 0            | 250  | 100     |
| 1            | 225  | 100     |
| 2            | 200  | 100     |
| 3            | 175  | 100     |
| 4            | 150  | 100     |

### 9.4 Cost Modifiers

 Costs are computed as:
```
 final_cost = base_cost
            × civilization_multiplier
            − tech_flat_reduction
            − hero_power_flat_reduction (turn-scoped)
 ```
 All modifier sources use the same cost-reduction system; no special casing per source.

 **Market Unit Purchases**
 Units purchased through the Market cost an additional **+50 gold** over the unit's normal
 training cost. This surcharge does not apply to mercenary units, whose cost already
 incorporates this premium.

---

## 10. Ages & Progression

### 10.1 Age Tiers
**Dark → Feudal → Castle → Imperial**

### 10.2 Advancement Requirements

| From Age | Cumulative Technologies | Food  | Gold  |
|----------|-------------------------|-------|-------|
| Dark     | 3                       | 500   | 500   |
| Feudal   | 7                       | 1000  | 1000  |
| Castle   | 11                      | 1500  | 1500  |

### 10.3 Advancement Effects
- New buildings, units, and technologies become available
- Existing units on the field **auto-upgrade** to their age-equivalent variant
- Starting in a later age grants all prior age technologies automatically

### 10.3 Auto-Upgrade on Age Advance

This applies to all units including special units (e.g. Samurai → Elite Samurai on
reaching Imperial Age) and heroes (whose ATK/DEF stats update to the new age values
per §5.X).

---

## 11. Technology Research

### 11.1 Architecture
Technologies are data records; no tech-specific code is permitted. Each technology expresses its effect as one or more typed modifier deltas (ATK%, DEF%, income%, flat cost reduction, stat unlock, etc.) scoped to a target predicate (unit category, building type, age tier).

### 11.2 Timing
Research is **turn-delayed**: cost paid this turn, effect active from the start of the **next** turn.

### 11.3 Technology Catalogue

**Dark Age**
| Technology     | Building    | Cost (F/G) | Effect                                       |
|----------------|-------------|------------|----------------------------------------------|
| LOOM           | Town Center | 50 / 150   | All Villagers +50% DEF                       |
| TOWN_SCOUTS    | Town Center | 50 / 150   | Town Centers +4 sight                        |
| LEATHER_SOLES  | Town Center | 50 / 150   | All Villagers +1 move                        |
| WEAPONSMITHS   | Barracks    | 50 / 150   | Militia +25% ATK                             |
| WIDE_SAILS     | Port        | 50 / 150   | Fishing Boats and Transport Boats +2 move    |

**Feudal Age**
| Technology     | Building      | Cost (F/G)  | Effect                                         |
|----------------|---------------|-------------|------------------------------------------------|
| TOWN_WATCH     | Town Center   | 95 / 280    | TC +20% DEF, +2 sight                          |
| WHEELBARROW    | Town Center   | 125 / 375   | Building cost −10%                             |
| HORSE_COLLAR   | Mill          | 95 / 280    | Food income +10%                               |
| ADV_MINING     | Mine          | 95 / 280    | Mine income +15%                               |
| SCALE_MAIL     | Blacksmith    | 95 / 280    | Age 2 Infantry +25% DEF                        |
| SCALE_BARDING  | Blacksmith    | 95 / 280    | Age 2 Cavalry +25% DEF                         |
| FLETCHING      | Blacksmith    | 95 / 280    | Age 2 Ranged +25% ATK                          |
| PADDED_ARMOR   | Blacksmith    | 95 / 280    | Age 2 Ranged +25% DEF                          |
| FORGING        | Blacksmith    | 155 / 470   | Age 2 Infantry and Cavalry +25% ATK            |
| TRACKING       | Barracks      | 95 / 280    | All Infantry +2 sight                          |
| CARTOGRAPHY    | Market        | 95 / 280    | All units +2 sight                             |
| TRADING        | Market        | 95 / 280    | Improves trade rate                            |
| COINAGE        | Market        | 125 / 375   | Gold income +10%                               |
| IMPROVED_REPAIR| Port          | 95 / 280    | Naval units restore 50% HP (vs. 20%) at Port   |
| OPEN_PORTS     | Port          | 95 / 280    | Improves trade rate                            |

**Castle Age**
| Technology     | Building       | Cost (F/G)  | Effect                                          |
|----------------|----------------|-------------|-------------------------------------------------|
| TOWN_PATROL    | Town Center    | 150 / 450   | TC +20% DEF, +2 sight                           |
| HAND_CART      | Town Center    | 150 / 450   | Building cost −10%                              |
| HEAVY_PLOW     | Mill           | 150 / 450   | Food income +10%                                |
| SHAFT_MINING   | Mine           | 150 / 450   | Mine income +15%                                |
| CHAIN_MAIL     | Blacksmith     | 150 / 450   | Age 3 Infantry +25% DEF                         |
| CHAIN_BARDING  | Blacksmith     | 150 / 450   | Age 3 Cavalry +25% DEF                          |
| BODKIN_ARROW   | Blacksmith     | 150 / 450   | Age 3 Ranged +25% ATK                           |
| LEATHER_ARMOR  | Blacksmith     | 150 / 450   | Age 3 Ranged +25% DEF                           |
| IRON_CASTING   | Blacksmith     | 250 / 750   | Age 3 Infantry and Cavalry +25% ATK             |
| CONSCRIPTION   | Barracks       | 150 / 450   | Infantry cost −15 food / −15 gold              |
| HUSBANDRY      | Stable         | 150 / 450   | Cavalry cost −15 food / −15 gold               |
| TOURNAMENTS    | Archery Range  | 150 / 450   | Ranged cost −15 food / −15 gold                |
| MECH_GUILD     | Siege Workshop | 150 / 450   | Siege cost −15 food / −15 gold                 |
| BANKING        | Market         | 200 / 600   | Gold income +5%; improves trade rate            |
| MERCHANTS      | Market         | 150 / 450   | All mercenaries −25 gold                       |
| REDEMPTION     | Church         | 150 / 450   | Monks/Elite Monks +5% heal amount                    |
| FERVOR         | Church         | 150 / 450   | Monks/Elite Monks +5% conversion chance              |
| SANCITY        | Church         | 150 / 450   | Monks/Elite Monks +25% DEF                      |
| MURDER_HOLES   | University     | 95 / 280    | Tower +25% DEF                                  |
| MASONRY        | University     | 150 / 450   | All buildings +5% DEF                          |
| BOMBARDMENT    | Port           | 150 / 450   | Battleships +50% ATK vs. buildings             |
| GOOD_HUNTING   | Port           | 150 / 450   | Naval unit cost −15 food / −15 gold            |

**Imperial Age**
| Technology     | Building       | Cost (F/G)  | Effect                                               |
|----------------|----------------|-------------|------------------------------------------------------|
| CROP_ROTATION  | Mill           | 250 / 750   | Food income +10%                                     |
| PLATE_MAIL     | Blacksmith     | 250 / 750   | Age 4 Infantry +25% DEF                              |
| PLATE_BARDING  | Blacksmith     | 250 / 750   | Age 4 Cavalry +25% DEF                               |
| BRACERS        | Blacksmith     | 250 / 750   | Age 4 Ranged +25% ATK                                |
| RING_ARMOR     | Blacksmith     | 250 / 750   | Age 4 Ranged +25% DEF                                |
| BLAST_FURNACE  | Blacksmith     | 625 / 975   | Age 4 Infantry and Cavalry +25% ATK                  |
| ARENA          | Barracks       | 250 / 750   | Unlocks Champions                                    |
| SQUIRES        | Stable         | 250 / 750   | Unlocks Paladins                                     |
| FLAMING_ARROWS | Archery Range  | 300 / 900   | Ranged units no longer penalised vs. buildings       |
| SAPPERS        | Castle         | 300 / 900   | All Infantry +50% ATK vs. buildings                  |
| HOARDINGS      | Castle         | 250 / 750   | Castle +35% DEF                                      |
| SPIES          | Castle         | 300 / 900   | All enemy Town complexes permanently sighted         |
| GUILDS         | Market         | 300 / 900   | Gold income +5%; improves trade rate                 |
| ATONEMENT      | Church         | 250 / 750   | Monks/Elite Monks +25% DEF                           |
| PRINTING       | Church         | 250 / 750   | Monks/Elite Monks +5% conversion chance              |
| ILLUMINATION   | Church         | 250 / 750   | Relic gold income +50%                               |
| FAITH          | Church         | 250 / 750   | Monks/Elite Monks +25% DEF                           |
| TREAD_CRANE    | University     | 250 / 750   | Building cost −10%                                   |
| SIEGE_ENG      | University     | 250 / 750   | Unlocks Imperial Age siege units                     |
| ARCHITECTURE   | University     | 250 / 750   | All buildings +5% DEF                               |
| CHEMISTRY      | University     | 250 / 750   | Unlocks Hand Cannoneers and Bombard Cannons          |
| BALLISTICS     | University     | 300 / 900   | Siege units with range > 1 gain +25% ATK             |

---

## 12. Random Events & Ruins

### 12.1 Random Events
When the **Random Events** option is enabled, a random event may occur each turn. Events are expressed as data records (condition, effect delta). Current event table:

| Event             | Effect                                      |
|-------------------|---------------------------------------------|
| Gold Rush         | This turn's gold production +25%            |
| Plentiful Harvest | This turn's food production +25%            |
| Birth Boon        | Gain one Villager on every Town Center      |
| Plague            | All units lose 5 HP                         |

### 12.2 Ruin Effects
When any unit moves onto a Ruin tile, a random effect is drawn with equal probability from the following five outcomes. The Ruin is consumed (marked as explored) after resolution.

| Outcome | Effect                                                                                                          |
|---------|-----------------------------------------------------------------------------------------------------------------|
| COINS   | Player gains 100 gold                                                                                           |
| GOAT    | Player gains 100 food                                                                                           |
| DEATH   | The unit that landed on the Ruin loses 50 HP (may die)                                                          |
| TECH    | Player gains one random unresearched technology. Priority: current age first, then descend to previous ages. If no techs are available, log a clear message to the player and grant nothing. |
| UNIT    | A new unit is spawned adjacent to the Ruin (tile found by outward spiral search). Unit type is determined by the player's current age (see table below). If no valid adjacent tile exists, log a clear message and grant nothing. |

**Ruin unit by age:**

| Age      | Unit Spawned            |
|----------|-------------------------|
| Dark     | Militia                 |
| Feudal   | Men at Arms             |
| Castle   | Longswordsmen           |
| Imperial | Double-Handed Swordsmen |

---

## 13. Monks, Relics & Conversion

### 13.1 Monks
- Trained at Church (Castle Age+)
- Abilities: CONVERT, HEAL, RELIC_CAPTURE
- Elite Monks: IMPROVED_CONVERT, IMPROVED_HEAL, RELIC_CAPTURE

**Healing amounts (additive):**
- HEAL: 20% HP base; +5% with REDEMPTION; +5% with ATONEMENT → max 30%
- IMPROVED_HEAL: 30% HP base; +5% with REDEMPTION; +5% with ATONEMENT → max 40%

**Conversion chance (additive):**
- CONVERT: 20% base; +5% with FERVOR; +5% with PRINTING → max 30%
- IMPROVED_CONVERT: 30% base; +5% with FERVOR; +5% with PRINTING → max 40%

### 13.2 Relics
- Static map objects; picked up by a Monk moving onto the tile
- Carried by the Monk; drops on the tile if the Monk is killed
- Delivering a relic to a friendly Church grants **200 gold/turn**
- ILLUMINATION tech increases relic income by 50% (to 300 gold/turn)

### 13.3 Conversion
- **Monks (CONVERT):** 20% base conversion chance
- **Elite Monks (IMPROVED_CONVERT):** 30% base conversion chance
- **FERVOR tech:** +5% conversion chance
- **PRINTING tech:** +5% conversion chance
- All conversion bonuses stack additively:
  - Monks (CONVERT): 20% base; +5% FERVOR; +5% PRINTING → max 30%
  - Elite Monks (IMPROVED_CONVERT): 30% base; +5% FERVOR; +5% PRINTING → max 40%
- A successfully converted unit joins the player at full HP

---

## 14. Scoring

### 14.1 Empire Points
- Earned from campaign mission and scenario completion
- Bonus Goals award additional EP
- Profile tracks **current EP** (spendable) and **lifetime EP** (determines Emperor Rank: Peasant → Emperor)
- Spent in the Bonus Items Shop on bonus units or additional maps

| Category    | Factors                                                                        |
|-------------|--------------------------------------------------------------------------------|
| Military    | Military units, buildings, military technologies, damage dealt to enemies      |
| Economy     | Villager count, economic technologies, income, treasury                        |
| Research    | Technologies researched                                                        |
| Exploration | Map tiles revealed, ruins explored                                             |

Total score rewards a balanced empire; it is not a simple sum.

---

## 15. Campaign Mode

### 15.1 Structure
- Five sections (one per civilization), 5–6 missions each
- Section 1 (Joan of Arc / Franks) = tutorial
- Mission and section data is loaded from files; adding missions requires no engine changes

### 15.2 Mission Configuration
Each mission defines: starting age and state, win/bonus objectives, fog/blackmap flags, AI config, and whether hero respawn is available.

### 15.X Victory — Wonder Condition

### Victory — Wonder Condition
The turn counter for the Wonder victory condition only **resets** when the Wonder
building is destroyed. Damage to the Wonder without destruction does not pause or
reset the counter.

---

## 16. Single Scenario (Freeplay) Mode

- Player selects map, civilization, up to 3 AI opponents, teams, and options
- Options: Victory Condition, Starting Age, Blackmap, Fog of War, Civilization Specials, Heroes, Random Events
- Starting in a later age grants all prior ages' technologies automatically
- Civilization Specials OFF: all civilizations equal (no discounts or hero bonuses)
- Heroes OFF: heroes are not present as starting units

### 16.1 Starting State (Empire Map Mode)
When Heroes is OFF: player starts with **1 Villager + 2 basic units** for the starting age.
When Heroes is ON: player starts with **1 Villager + 1 Hero + 1 basic unit** for the starting age.

Basic unit by starting age: Dark = Militia, Feudal = Men at Arms, Castle = Longswordsmen, Imperial = Double-Handed Swordsmen.

---

## 17. AI (Single Player)

### 17.1 Personalities (3 personalities × 3 difficulties = 9 configurations)

| Personality | Behaviour                                                          |
|-------------|--------------------------------------------------------------------|
| Attila      | Highly aggressive; prioritises military expansion and attack       |
| Turtle      | Defensive; fortifies and builds before engaging                    |
| (Medium)    | Balanced aggression and economy                                    |

Difficulties: Easy, Medium, Hard.

---

## 18. Multiplayer

### 18.1 Modes

| Mode       | Players | Network                     |
|------------|---------|-----------------------------|
| Hotseat    | 2–4     | Local (shared screen)       |
| Online     | 2–4     | Internet (dedicated server) |

### 18.2 Turn Order
Fixed player-number order: 1 → 2 → 3 → 4 → repeat.

### 18.3 Online Multiplayer
- One player is the **host**; others join the host's lobby
- Host's game instance is the authoritative server for the session
- Clients submit their complete turn to the host; host validates and broadcasts the result
- Clients advance state only from the broadcast result
- No authentication required; players join by entering the host's lobby identifier

**Reconnection:** Disconnected player may rejoin; host sends current authoritative state.

### 18.4 Save States (Multiplayer)
- Game state is auto-saved continuously; see §20 for the full save model

---

## 19. Camera Behaviour

### 19.1 Active Turn (Local Player)
Full camera control; free pan across revealed map.

### 19.2 Passive Turn (Opponent Acting)
- Camera pans smoothly to the acting entity **only if** the tile is visible to the local player (not blackmap, not fog-of-war)
- Hidden actions: camera does not move; no information revealed
- Player may manually override at any time; the override persists until the next opponent action

---

## 20. Save & Load

### 20.1 Auto-Save Model
- The game saves **automatically and continuously**; no manual save trigger required
- A new save record is created at the end of each player's turn
- The save is also updated **in real time** as the player makes their actions within a turn
- It must be possible to **load a save from the middle of a player's turn** (restoring the partial turn state)

### 20.2 Single-Player
- Multiple named save slots
- Save data: complete serialised game state, Empire Points balance, campaign progress, unlocked maps

### 20.3 Multiplayer
- Same auto-save model; the host's machine maintains the authoritative save
- All players can resume by rejoining the host's lobby and loading the saved session

### 20.4 Save Format
- Binary, byte-stable, versioned (format version field required; migration functions for breaking changes)
- Human-readable debug representation available (JSON or RON)

---

## 21. Action Log & Replay System

### 21.1 Action Log
Every action taken by any player is appended to a structured log:
- Player ID, turn number, action type, target(s), result
- The log is written in real time alongside the auto-save
- The log is persisted with the save file

### 21.2 Replay System
- Any completed (or in-progress) game session can be replayed from its action log
- Replay provides a **bird's-eye view** with full map visibility (no fog/blackmap)
- Supports **scrubbing forward and backward** through individual player actions
- Used both casually (post-game review) and for debugging (reproducible issue investigation)
- The replay system reconstructs state by applying logged actions to the initial state; it does not store per-frame snapshots

---

## 22. Message Log

A persistent in-game message log is displayed to the player. It records:
- Income summary at the start of each turn (food gained, gold gained)
- Friendly units or buildings that were attacked while the player was not watching
- Research completion notifications
- Ruin effect outcomes (including failure messages)
- Random event notifications
- Ruin unit spawn failures (no valid tile found)

The player can scroll through the log, read earlier entries, and clear notifications. The log is non-blocking (the player does not need to dismiss it to continue play).

---

## 23. Non-Functional Requirements

### 23.1 Backend / Frontend Separation
- Backend is pure Rust with zero Godot dependencies
- Godot calls the backend exclusively via GDExtension
- Backend exposes a typed API over explicitly mutated state structs
- Frontend is responsible only for rendering, audio cues, and input translation

### 23.2 Testability
- All game rules exercisable through Rust unit tests with no Godot runtime
- Integration tests run headless in CI
- Combat resolution, HP-decay, and pathfinding are each independently unit-testable

### 23.3 Determinism
- Identical initial state + identical action sequence = identical output on any platform
- Integer arithmetic only in game logic (no floating point)
- Explicit seeded PRNG; seed is part of serialised state

### 23.4 Data-Driven Design
All of the following are declared as data records, not code:
- Terrain types (with flags/modifiers)
- Unit stats and ability sets
- Building definitions and production rosters
- Technology catalogue (typed modifier deltas)
- Hero power definitions (condition predicate + typed effect)
- Civilization bonus/penalty tables
- Random event and ruin outcome tables

Adding a new civilization, unit type, terrain, technology, or hero ability = adding a data record.

### 23.5 Modifier System
All stat mutations (terrain, abilities, techs, hero powers, veteran bonuses) route through a **single modifier stack**. No parallel ad-hoc mutation paths.

### 23.6 Serialisation
- Byte-stable binary format (e.g. `bincode`) for storage and network
- Format version field; migration functions per breaking change
- Debug text representation available

### 23.7 Performance
- Full turn resolution < 16 ms on a mid-range modern PC (non-blocking render thread)
- Pathfinding for one unit on a 200×200 map < 5 ms

### 23.8 Audio (Hooks Only)
- Backend emits typed `AudioEvent` values in turn results
- Frontend subscribes; no assets required for initial implementation
- Hook surfaces: unit attack, unit death, building destroyed, age advance, research complete, hero power use

---

## 24. Experimental Mode: Naval Units

### 24.1 Overview
Naval units are **not part of the base game**. Their inclusion is controlled by an
**experiment flag** selected at game setup. When the Naval flag is disabled, Ports,
naval units, naval technologies, and Fish tiles are completely absent from the game.
All base-game behaviour is unaffected by whether the flag is on or off.

### 24.2 Experiment Flag System
Experiment flags are boolean options presented at game setup (single scenario and
multiplayer lobby). Each flag independently enables or disables a self-contained
feature bundle. The set of available flags is data-driven; adding a new experimental
feature requires only a new flag entry and the associated data records.

| Flag       | Feature bundle enabled                                            |
|------------|-------------------------------------------------------------------|
| NAVAL      | Ports, naval units, naval technologies, Fish resource tiles       |

### 24.3 Naval Units

| Unit           | Speed | Range | ATK | DEF | Abilities       | Promotes To  |
|----------------|-------|-------|-----|-----|-----------------|--------------|
| TRANSPORT_BOAT | 4     | 1     | 0   | 100 | TRANSPORT       | —            |
| FISHING_BOAT   | 3     | 1     | 50  | 50  | FISHING_NET     | —            |
| SAILING_SHIP   | 4     | 1     | 100 | 100 | —               | BATTLE_SHIP  |
| BATTLE_SHIP    | 3     | 2     | 150 | 150 | —               | —            |

Naval units may only traverse Ocean and River tiles. They may only be trained at a
Port. Naval units may only be targeted by ranged units or other naval units.

### 24.4 Fish Resource
- Fish tiles are static map objects placed at map-generation time
- A Fishing Boat earns **150 food per turn** while parked on a Fish tile
- Only one Fishing Boat may occupy a Fish tile at a time
- Fish income is included in the end-of-day resource total used to compute the unit cap

### 24.5 Port Building
- Available from the **Dark Age**
- Does **not** require adjacency to a Town Center (standalone building)
- Port cap = Castle cap = number of player Town Centers (maximum 4); subject to revision
- **Placement:** The Port is a standalone building (no Town Center adjacency required).
  It must be placed on a land tile that is cardinally adjacent to a water tile (Ocean or
  River). It does not need to be within town bounds.
- **Naval unit spawning:** When a naval unit is trained at a Port, it spawns on the land
  tile of the Port itself. While on the land tile it is **completely immobile** — it
  cannot move to any adjacent tile. It cannot attack any unit while on the land tile.
  It can be attacked by land units while on the land tile. It becomes mobile and follows
  normal naval movement rules as soon as it moves onto an adjacent water tile (which
  counts as its move action for that turn).
- **Defense boost:** The Port's `defense_boost` of +20% applies to any unit occupying
  the Port tile using the standard building defense boost mechanic. Since only naval
  units occupy the Port tile in practice, this is effectively a naval-unit buff.
- **Repair income:** Naval units resting at a Port restore **20% HP per turn**
  (50% with IMPROVED_REPAIR tech).

### 24.6 Naval Technologies
All naval technologies require a Port and are experimental (only researchable when the
NAVAL flag is enabled). They appear in the standard technology catalogue (§11.3) with an
**[Experimental]** marker.

| Technology      | Age     | Cost (F/G) | Effect                                              |
|-----------------|---------|------------|-----------------------------------------------------|
| WIDE_SAILS      | Dark    | 50 / 150   | Fishing Boats and Transport Boats +2 move           |
| IMPROVED_REPAIR | Feudal  | 95 / 280   | Naval units restore 50% HP (vs. 20%) at Port        |
| OPEN_PORTS      | Feudal  | 95 / 280   | Improves trade rate (−25 to give-amount; see §9.3)  |
| BOMBARDMENT     | Castle  | 150 / 450  | Battleships +50% ATK vs. buildings                  |
| GOOD_HUNTING    | Castle  | 150 / 450  | Naval unit training cost −15 food / −15 gold        |

### 24.X SPIES tech clarification

**SPIES:** Permanently reveals all enemy Town Centers, all buildings cardinally
adjacent to those Town Centers, and all Towers belonging to the enemy. Does not
reveal units or non-town buildings outside the town complex.

---