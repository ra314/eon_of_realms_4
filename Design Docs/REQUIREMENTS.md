# Age of Empires: The Age of Kings — PC Clone
## Requirements Document
**Version:** 0.71  
**Status:** Draft — Updated: removed `required_tech` (unlock via UnlockUnit), removed Zone of Control, victory conditions summary aligned to manual, ruin/pickup trigger-on-stop, CAVALRY_BLOCKED tightened to cavalry only, divergences table synced with ARCHITECTURE §27

---

## 1. Introduction & Scope

### 1.1 Overview
This document defines the requirements for a PC clone of *Age of Empires: The Age of Kings* (Nintendo DS, 2006, Backbone Entertainment / Majesco Entertainment). The objective is to achieve mechanical parity with the original game while adding extensions such as online multiplayer, save-state support, replays, and an in-game message log, built on a maintainable, modular codebase.

**Target platform:** PC (Windows, Linux, macOS)  
**Backend language:** Rust (pure; no Godot dependencies)  
**Frontend / rendering engine:** Godot (GDExtension binding to Rust backend)  
**Multiplayer:** Online (dedicated server; one player acts as host) + local hotseat  

### 1.2 Scope & Extensibility Goals
The clone targets complete mechanical parity with the original DS release. The architecture is designed to accommodate the following extensions without modification to core engine logic:
- Adding new civilizations beyond the original five.
- Adding new campaign missions via external data files (no in-engine campaign editor required).
- Supporting larger maps (up to 200×200; original DS maps were at most 50×50).

Features **out of scope** for the initial version:
- Modding tooling exposed to end users.
- Audio assets (hooks are provided in the backend but remain unused until assets are sourced).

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
- A **unique hero unit** with conditional powers (see §8)
- A **unique Special Unit** trainable from Castles (see §5.2)
- A per-civilization table of **discounted** and **high-priced** units and buildings
- A **resource bonus** that persistently benefits one area of the economy or research

All per-civilization data (discounts, bonuses, hero identity, special unit) is declared in data records. Adding a new civilization requires only a new data record; no engine code changes are required.

#### Civilization Cost Deltas
Discounts and upcharges are symmetric flat deltas applied to both food and gold costs. The delta magnitude is determined by the category of the item being purchased:

| Category        | Delta (Food / Gold) |
|-----------------|---------------------|
| Units           | ±10 / ±10           |
| Siege Units     | ±20 / ±20           |
| Mills & Mines   | ±30 / ±30           |
| Town Buildings  | ±50 / ±50           |
| Castles         | ±100 / ±100         |

A listed item is discounted (subtract the delta) if it appears in the civilization's **Discounted Units and Buildings** list, and upcharged (add the delta) if it appears in the **High-priced Units and Buildings** list. Items not in either list use the base cost.

#### Resource Bonuses
The **Farming** bonus (Franks, Japanese) increases Mill and Farm food income from **50 to 55** per turn.  
The **Mining** bonus (Britons, Saracens) increases Mine gold income from **150 to 160** per turn.  
The **Technology Research Discount** bonus (Mongols) applies a flat **−15 food / −15 gold** reduction to every technology research cost.

---

## 3. Ages & Progression

### 3.1 Age Tiers
Progression follows four distinct eras:  
**Dark Age → Feudal Age → Castle Age → Imperial Age**

### 3.2 Advancement Requirements

| From Age | Techs from Current Age  | Food  | Gold  |
|----------|-------------------------|-------|-------|
| Dark     | 3                       | 500   | 500   |
| Feudal   | 7                       | 1000  | 1000  |
| Castle   | 11                      | 1500  | 1500  |

### 3.3 Auto-Upgrade on Age Advance
When a player advances to a new age, the following effects occur:
- New buildings, units, and technologies become available.
- Existing units on the field **auto-upgrade** to their age-equivalent variant (e.g., Samurai → Elite Samurai on reaching Imperial Age).
- Hero ATK and DEF stats update to the new age values (see §8.2).
- Starting a scenario in a later age grants all prior age technologies automatically.

---

## 4. Map & Grid

### 4.1 Grid Specifications
- The map is a discrete rectangular tile grid; maximum supported size is **200×200**.
- Each cell holds at most one unit and at most one building.
- The camera provides a top-down overhead view.

### 4.2 Terrain Types
All terrain is defined by a data record. No terrain-specific logic is hardcoded; all modifiers are read from the data table.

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
| `specials`          | flags   | Bitmask of special movement/combat rules                     |

**Terrain special flags** (each is a distinct bit):
- `NAVAL_ONLY` — only naval units may traverse.
- `SIEGE_BLOCKED` — siege units cannot enter.
- `CAVALRY_BLOCKED` — cavalry units cannot enter.
- `PLAINS_CHARGE_BONUS` — 
- `DESERT_CHARGE_BONUS` — 
- `WOODSMAN_BONUS` — 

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
| FOREST          | 3     | 3     | 20   | −1    | 0      | WOODSMAN_BONUS                  |
| FORD            | 3     | 2     | 20   | 0     | 0      | SIEGE_BLOCKED                   |
| SWAMP           | 3     | 3     | 20   | −1    | 0      | SIEGE_BLOCKED, CAVALRY_BLOCKED  |
| MOUNTAIN        | 4     | 3     | 40   | +1    | +4     | SIEGE_BLOCKED                   |
| DESERT_MOUNTAIN | 4     | 3     | 40   | +1    | +4     | SIEGE_BLOCKED                   |
| MOUNTAIN_ROAD   | 1     | 3     | 40   | +1    | +4     | —                               |

### 4.3 Visibility
* **Blackmap:** Tiles never seen by the player are fully hidden — no terrain, units, or buildings are rendered.
* **Fog of War:** Tiles previously seen but not currently within any friendly unit's sight range show terrain but conceal units and buildings.

Sight uses the unit's `sight` stat and the tile's `sight_cost`. Sight is recomputed at the start of each player's turn after all actions from the previous turn are resolved. Both Blackmap and Fog of War are independently togglable per scenario (scenario setup option).

### 4.4 Map Pickups
Goats and Coin Piles are map pickups. A unit captures them when it **ends its movement on (stops on)** their tile, not when merely passing through in transit — identical in mechanic to Ruins. Goats yield **+100 Food**; Coin Piles yield **+100 Gold**.

---

## 5. Buildings & Infrastructure

### 5.1 Building Record Fields

| Field               | Notes                                                                                                         |
|---------------------|---------------------------------------------------------------------------------------------------------------|
| `kind`              | Canonical building identifier (enum)                                                                          |
| `min_age`           | Earliest age at which the building can be constructed                                                         |
| `is_town_building`  | Must be placed cardinally adjacent to a Town Center; transfers ownership on TC capture                        |
| `food_income`       | Base food income per turn (at full HP; scales with `current_hp / 100`)                                        |
| `gold_income`       | Base gold income per turn (at full HP; scales with `current_hp / 100`)                                        |
| `defense_boost`     | Percentage DEF bonus granted to any unit occupying this building's tile                                       |
| `defense_stat`      | Building's own base defense strength, used when the building is targeted in combat                            |
| `cost_food`         | Base food construction cost                                                                                   |
| `cost_gold`         | Base gold construction cost                                                                                   |
| `sight`             | Vision radius; all buildings currently 7                                                                      |
| `footprint`         | Tile footprint size: 1 = 1×1, 2 = 2×2 (Castle, Wonder)                                                       |
| `building_category` | Category used for `buildings_allowed` terrain checks                                                          |
| `unit_roster`       | Units this building produces, keyed by the age at which they first become available (see §5.2a)               |

*Note: Maximum HP is a global constant (100) shared by all units and buildings. It is not stored per building.*

### 5.2 Full Building List

Here's the updated table with defense stat, cost, and sight columns added:

| Building        | Age      | Town? | Income (F/G) | DEF% | Key Functions                                           | Defense | Cost (F/G)    | Sight |
|-----------------|----------|-------|--------------|------|---------------------------------------------------------|---------|---------------|-------|
| TOWN_CENTER     | Dark     | No    | 25 / 25      | 20   | Age advancement, research, trains Villagers, trading    | 500     | 600 / 400     | 7     |
| BARRACKS        | Dark     | Yes   | 0 / 0        | 20   | Trains infantry                                         | 300     | 360 / 240     | 7     |
| STABLE          | Dark     | Yes   | 0 / 0        | 20   | Trains cavalry                                          | 300     | 360 / 240     | 7     |
| PORT            | Dark     | No    | 0 / 0        | 20   | Trains naval units; naval tech. (Experimental, see §17) | 150     | 250 / 150     | 7     |
| MILL            | Dark     | No    | 50 / 0       | 20   | Food income; enables Farms; placed on wheat             | 250     | 120 / 80      | 7     |
| FARM            | Dark     | No    | 50 / 0       | 10   | Food income; must be adjacent to Mill                   | 100     | 90 / 60       | 7     |
| MINE            | Dark     | No    | 0 / 150      | 20   | Gold income; placed on gold deposit                     | 300     | 360 / 240     | 7     |
| TOWER           | Feudal   | No    | 0 / 0        | 40   | Defensive structure near towns                          | 300     | 225 / 150     | 7     |
| ARCHERY_RANGE   | Feudal   | Yes   | 0 / 0        | 20   | Trains ranged units                                     | 300     | 360 / 240     | 7     |
| BLACKSMITH      | Feudal   | Yes   | 0 / 0        | 20   | Unlocks ground unit research                            | 300     | 360 / 240     | 7     |
| MARKET          | Feudal   | Yes   | 0 / 0        | 20   | Resource trading; trains mercenaries                    | 300     | 360 / 240     | 7     |
| CHURCH          | Castle   | Yes   | 0 / 0        | 20   | Trains Monks; relic income; hero respawn                | 300     | 450 / 300     | 7     |
| SIEGE_WORKSHOP  | Castle   | Yes   | 0 / 0        | 20   | Trains siege units                                      | 300     | 450 / 300     | 7     |
| CASTLE          | Castle   | No    | 0 / 0        | 40   | Trains Special + civ units; 2×2 footprint               | 750     | 900 / 600     | 7     |
| UNIVERSITY      | Castle   | Yes   | 0 / 0        | 20   | Advanced upgrades; defensive and engineering research   | 300     | 450 / 300     | 7     |
| WONDER          | Imperial | No    | 100 / 100    | 20   | Victory condition building; 2×2 footprint               | 1500    | 3000 / 2000   | 7     |

### 5.2a Per-Building Unit Roster

The following lists define the complete set of units each building can produce, organized by age. Only the units newly available at each age are listed; they remain available in all subsequent ages. Buildings not listed here produce no units.

**TOWN_CENTER**
- Dark Age: VILLAGER

**BARRACKS**
- Dark Age: MILITIA
- Feudal Age: MEN_AT_ARMS, SPEARMEN
- Castle Age: LONGSWORDSMEN, PIKEMEN
- Imperial Age: DOUBLE_HANDED_SWORDSMEN, ELITE_PIKEMEN, CHAMPIONS

**STABLE**
- Dark Age: SCOUT_CAVALRY
- Feudal Age: LIGHT_CAVALRY
- Castle Age: KNIGHTS, CAMELS
- Imperial Age: CAVALIERS, HEAVY_CAMELS, PALADINS

**ARCHERY_RANGE**
- Feudal Age: ARCHERS, SKIRMISHERS
- Castle Age: ELITE_SKIRMISHERS, HORSE_ARCHERS, CROSSBOWMEN
- Imperial Age: ELITE_ARCHERS, EXPERT_SKIRMISHERS, HEAVY_HORSE_ARCHERS, ARBALESTERS, HAND_CANNONEERS

**SIEGE_WORKSHOP**
- Castle Age: BATTERING_RAMS, SCORPIONS, ONAGERS
- Imperial Age: SIEGE_RAMS, HEAVY_SCORPIONS, BOMBARD_CANNONS

**CHURCH**
- Castle Age: MONKS
- Imperial Age: ELITE_MONKS

**CASTLE** *(dynamic roster — see §5.3a for full mechanic)*
- Castle Age: LONGSWORDSMEN, TREBUCHET, + 1 civ special
- Imperial Age: DOUBLE_HANDED_SWORDSMEN, TREBUCHET, + 1 civ special

**MARKET** *(mercenary pool only — see §5.9 for full mechanic)*
- Castle Age: VIKING_BERSERKERS, CHINESE_CHU_KO_NU, PERSIAN_WAR_ELEPHANTS, TURKISH_JANISSARIES, CELTIC_WOAD_RAIDERS, KNIGHTS_TEMPLAR
- Imperial Age: ELITE_VIKING_BERSERKERS, ELITE_CHINESE_CHU_KO_NU, ELITE_PERSIAN_WAR_ELEPHANTS, ELITE_TURKISH_JANISSARIES, ELITE_CELTIC_WOAD_RAIDERS, ELITE_KNIGHTS_TEMPLAR

**PORT** *(Experimental — only active when `NAVAL` flag is enabled; see §17)*
- Dark Age: FISHING_BOAT, TRANSPORT_BOAT
- Feudal Age: SAILING_SHIP
- Castle Age: BATTLE_SHIP

### 5.3 Special Unit Roster
Special units are trained at the Castle:

| Unit                                    | Civilization | Available Age     |
|-----------------------------------------|--------------|-------------------|
| Samurai / Elite Samurai                 | Japanese     | Castle / Imperial |
| Mangudai / Elite Mangudai               | Mongols      | Castle / Imperial |
| Longbowmen / Elite Longbowmen           | Britons      | Castle / Imperial |
| Throwing Axemen / Elite Throwing Axemen | Franks       | Castle / Imperial |
| Mamelukes / Elite Mamelukes             | Saracens     | Castle / Imperial |

### 5.3a Castle Training Mechanic

The Castle does not have a fixed unit roster. Its offer is assembled dynamically each time it is queried and consists of exactly the following units:

1. **Age-appropriate sword unit** — always included, regardless of civilization. This is the same unit the game spawns from Ruins at the current age (see §12.2):
   - Castle Age: LONGSWORDSMEN
   - Imperial Age: DOUBLE_HANDED_SWORDSMEN

2. **Trebuchet** — always included from Castle Age onwards.

3. **Civilization special unit** — one unit determined by the owning player's civilization and current age:

| Civilization | Castle Age        | Imperial Age           |
|--------------|-------------------|------------------------|
| Britons      | LONGBOWMEN        | ELITE_LONGBOWMEN       |
| Franks       | THROWING_AXEMEN   | ELITE_THROWING_AXEMEN  |
| Mongols      | MANGUDAI          | ELITE_MANGUDAI         |
| Saracens     | MAMELUKES         | ELITE_MAMELUKES        |
| Japanese     | SAMURAI           | ELITE_SAMURAI          |

**Civilization Specials disabled:** When the `civ_specials` flag is off (configurable per scenario; see §13.2), the single civ special is replaced by **all five** civilizations' special units for the current age. This allows players in a no-specials game to still access the full special unit pool from the Castle.

The Castle is only available from Castle Age onward, so it never offers a Dark or Feudal Age unit.

### 5.9 Market Training Mechanic

The Market does not have a fixed unit roster. Instead, it maintains a **randomly refreshed offer** of 3 units that changes dynamically during the match.

#### Offer Refresh Triggers
The Market's offer is recomputed at the start of the owning player's turn and whenever the player advances to a new age. The offer is recomputed independently for each Market a player owns.

#### Pool Construction
To build the candidate pool for a refresh, the engine collects all units that any building — other than the Town Center, Castle, Market, Church, and Port — would produce at the player's current age (using the same per-building age-to-units table defined in §5.2a). All units across those eligible buildings are merged into a single deduplicated candidate set.

**Excluded buildings and their rationale:**
- **Town Center** — Villager production is not a market commodity.
- **Castle** — Civilization specials are gated behind the Castle intentionally and are not market-tradeable.
- **Market** — Avoids self-reference.
- **Church** — Monks are a religious unit category, not a mercenary commodity.
- **Port** — Naval units cannot meaningfully be deployed from an inland Market. (Experimental; see §17.)

The six mercenary unit types (see §7.2) are eligible members of this same pool, drawn from the Market's own building roster (§5.2a). There is no separate mercenary-only pool; the random draw is over all eligible units uniformly.

#### Random Selection
Three units are sampled without replacement from the candidate pool using the match RNG. The pool is constructed from all eligible buildings' rosters regardless of whether those buildings have actually been constructed by the player, so the candidate pool is always large enough to fill all three slots.

#### Cost Surcharge
- **Mercenary units** (the six types listed in §7.2 and their elite variants): no surcharge. Their base cost already incorporates the market premium.
- **All other units** offered through the Market: **+50 gold** added to the unit's normal training cost (see §6.4).

#### Offer Persistence
The three offered units persist until the next refresh trigger (start of next turn or age-up). Purchasing one of the three offered units does not trigger a refresh of the remaining slots; the remaining two offers stay in place until the next scheduled refresh.

### 5.4 Building Placement Constraints
1. **No Town Center, no buildings.** A player with zero Town Centers may only build a Town Center. No other building may be placed until at least one Town Center is standing.
2. Target tile's `buildings_allowed` field must permit the building category.
3. Building must be available in the player's current age.
4. `is_town_building = true` buildings must be placed orthogonally adjacent to an existing Town Center.
5. Standalone buildings (Castle, Wonder, Mill, Mine, Farm, Port) do not require adjacency to a Town Center.
6. Castles and Wonders occupy a **2×2 footprint**; all four tiles must be clear and eligible.
7. Mills must be placed on wheat resource tiles; Mines on gold deposit tiles.
8. Farms may only be placed orthogonally adjacent to a Mill.

### 5.4a Town Center Placement Constraints
In addition to the general constraints above, Town Centers have the following additional rules:
- A new Town Center must be placed at least **7 tiles** from any existing Town Center or white-flag tile, measured by Manhattan distance (inclusive on both ends — both the existing TC/flag tile and the proposed TC tile count toward the 7).
- A Town Center may **not** be placed on a Wheat or Gold Deposit tile.
- A Town Center may **not** be placed on a Relic tile.
- A Town Center **may** be placed on a Ruin, Coin, or Goat tile. If it is, the consumable effect is resolved first (as if a unit had stepped on the tile), and then the building is placed.

### 5.4b Building Movement Cost Override
A tile that contains any building (regardless of terrain type) costs **1 movement point** to enter for any unit. This overrides the tile's terrain movement cost. For example, a Farm on a Forest tile costs 1 move to enter, not 3.

### 5.5 Tower Placement Rules
Towers may only be placed on the four diagonal tiles adjacent to the player's Town Center. This is a hard placement restriction.

### 5.6 Town Layout Rules & Building Capture
- The Town Center is the anchor hub.
- Town Buildings extend in the four cardinal directions from the Town Center.
- Towers occupy the four diagonal positions adjacent to the Town Center.
- Multiple Town Centers may be built; each is treated as an independent hub.
- **Capture Rule:** Destroying an enemy Town Center sets all connected town buildings to a neutral state and places a white flag on the former TC tile. Constructing a new Town Center adjacent to that complex grants ownership of all neutral connected town buildings. Destroying an enemy Mill and constructing your own grants ownership of surrounding Farms. Villagers may repair damaged buildings.
- **White flag tile:** The white flag on a destroyed TC's former tile blocks new TC construction within 7 tiles (same rule as a standing TC). The white flag disappears when all buildings in the connected complex are destroyed, or immediately if the TC had no connected town buildings at the time of destruction.
- **Neutral buildings:** Neutral (captured but unowned) town buildings produce no income, cannot be repaired, and can be attacked and destroyed by any player.

### 5.7 Building & Unit Caps
The following hard caps are enforced per player at all times:

| Cap         | Formula / Value                                                        | Notes                                          |
|-------------|------------------------------------------------------------------------|------------------------------------------------|
| Town Center | 4                                                                      | Always fixed at 4 maximum                      |
| Castle      | Equal to the number of the player's Town Centers                       | Dynamic; scales as TCs are built               |
| Port        | Equal to the Castle cap (i.e. equal to the number of Town Centers)     | Experimental; subject to change                |
| Unit        | `min(7, floor(total_eod_resources / 100))`                             | See details below                              |

**Unit cap details:**  
`total_eod_resources` is the total food and gold produced per day (end-of-day income, summed across all producing buildings, relics, and active modifiers). The unit cap grows naturally as a player's economy expands.

### 5.8 Income Scaling with Building HP
All income-producing buildings (including Fishing Boats) produce income proportional to their current HP:

$$\text{income} = \text{base\_income} \times \frac{\text{current\_hp}}{100}$$

Since max HP is always 100, `current_hp` is also the percentage of full income produced. This applies to all income buildings without exception, including the Wonder. Damaged buildings reduce their income proportionally.

---

## 6. Resources & Economy

### 6.1 Resource Types

| Resource | Source                                  | Notes                                          |
|----------|-----------------------------------------|------------------------------------------------|
| Food     | Farms, Mills, Town Centers, Wonders     | Primary training / construction / age-up cost  |
| Gold     | Mines, Town Centers, Wonders, Relics    | Primary training / research / age-up cost      |
| Goats    | Map pickup (one-time)                   | Converts to +100 Food on capture               |
| Coins    | Map pickup (one-time)                   | Converts to +100 Gold on capture               |
| Relic    | Captured by Monk; delivered to Church   | +200 gold/turn while held in a Church (§18.10) |
| Ruin     | Explored by any unit                    | Triggers a random effect (§12.2)               |
| Fish     | Gathered by Fishing Boats               | Contributes to food income (Experimental, §17) |

### 6.2 Income Model
- Income is collected at the **start of each player's turn**.
- Income = sum of all buildings' per-turn income + relic bonuses + tech modifiers.
- Damaged buildings produce income proportional to their current health (see §5.8).
- A message log entry is emitted showing total food and gold income gained each turn.

### 6.3 Resource Trading & Market Transactions
Town Centers support food ↔ gold trading. Markets improve the trade rate via TRADING / BANKING / GUILDS technologies, plus OPEN_PORTS when the `NAVAL` experiment flag is enabled (§17.5).

**Trade Rate Formula:**  
The base trade rate is **250 of the resource given up for 100 of the resource received**. Each trade-rate improvement (from TRADING, BANKING, GUILDS, and optionally OPEN_PORTS) reduces the give-up amount by 25, additively:

$$\text{give\_amount} = \text{TRADE\_RATE\_BASE} - (\text{TRADE\_REDUCTION\_PER\_LEVEL} \times \text{num\_trade\_improvements})$$

$$\text{receive\_amount} = 100$$

Where `TRADE_RATE_BASE = 250` and `TRADE_REDUCTION_PER_LEVEL = 25`.

`num_trade_improvements` is a count of how many of these technologies have been researched, tracked as `trade_improvements: u8` on `PlayerState`. OPEN_PORTS is only available when the `NAVAL` flag is enabled; in a non-naval game the maximum improvement count is 3, giving a minimum give-amount of 175.

| Improvements | Give    | Receive | Notes              |
|--------------|---------|---------|-------------------|
| 0            | 250     | 100     |                   |
| 1            | 225     | 100     |                   |
| 2            | 200     | 100     |                   |
| 3            | 175     | 100     |                   |
| 4            | 150     | 100     | NAVAL mode only   |

### 6.4 Cost Modifiers
Costs are computed as:

$$\text{final\_cost} = \text{base\_cost} + \text{civilization\_flat\_delta} - \text{tech\_flat\_reduction} - \text{hero\_power\_flat\_reduction}$$

`civilization_flat_delta` is a signed flat adjustment (negative for discounts, positive for upcharges) determined by looking up the item in the civilization's discount/upcharge lists and applying the category-specific delta defined in §2.2. Items not listed in either list have a delta of 0.

All modifier sources use the same cost-reduction system; no special-casing per source is allowed.

**Market Unit Purchases:**  
Non-mercenary units purchased through the Market cost an additional **+50 gold** over the unit's normal training cost. Mercenary units (see §7.2) do not receive this surcharge; their base cost already incorporates the market premium. See §5.9 for a full description of how the Market offer is constructed.

---

## 7. Units & Classifications

### 7.1 Unit Categories

| Category | Melee / Ranged | Notes                                         |
|----------|----------------|-----------------------------------------------|
| Infantry | Melee (range 1)| Standard                                      |
| Cavalry  | Melee (range 1)| Higher move; `is_horse = true` for some       |
| Ranged   | Ranged (≥ 2)   | Standard                                      |
| Siege    | Varies         | Blocked by Ford, Swamp, Mountain              |
| Naval    | Varies         | Ocean/River tiles only (Experimental, see §17)|
| Villager | Melee vs bldgs | BUILD and REPAIR capable                      |
| Monk     | None (melee)   | HEAL, CONVERT, RELIC_CAPTURE                  |

### 7.2 Core Unit Classifications

#### Mercenary Units
Mercenaries are a special unit category that can appear in the Market's random offer (see §5.9). Unlike regular military units, mercenaries have no dedicated production building — they are only accessible via the Market's random selection. Their base cost already incorporates the market premium, so they do **not** receive the additional +50 gold surcharge applied to non-mercenary units purchased through the Market.
- Viking Berserkers / Elite Viking Berserkers
- Chinese Chu Ko Nu / Elite Chinese Chu Ko Nu
- Persian War Elephants / Elite Persian War Elephants
- Turkish Janissaries / Elite Turkish Janissaries
- Celtic Woad Raiders / Elite Celtic Woad Raiders
- Knights Templar / Elite Knights Templar

#### Horse Units
The following units are classified as horses for purposes of technologies and abilities that specifically affect mounted units:  
Scout Cavalry, Light Cavalry, Knights, Knights Templar, Cavaliers, Paladins, Elite Knights Templar, and Richard the Lionheart.

#### Ranged Siege Units
The following units are classified as ranged siege for purposes of technologies and abilities that specifically affect ranged siege:  
Scorpions, Onagers, Trebuchet, Bombard Cannons, and Heavy Scorpions.

### 7.3 Unit Record Fields

| Field               | Notes                                                                                     |
|---------------------|-------------------------------------------------------------------------------------------|
| `name`              | Canonical unit identifier (enum)                                                          |
| `speed`             | Base move points per turn                                                                 |
| `attack_range`      | Tiles (1 = melee). This is the unit's fixed base range, not a derived value               |
| `attack_stat`       | Base attack strength (0 for heroes — their stats are age-dependent; see §8.2)             |
| `defense_stat`      | Base defense strength (0 for heroes — their stats are age-dependent; see §8.2)            |
| `cost_food`         | Base food training cost (heroes: always 750)                                              |
| `cost_gold`         | Base gold training cost (heroes: always 750)                                              |
| `sight`             | Vision radius. Default is 7 for all units. Scout Cavalry has sight 10. See §17.2 for naval unit sight values |
| `is_horse`          | True for horse cavalry (relevant to SCARES_HORSES ability)                                |
| `abilities`         | Set of SpecialAbility flags                                                               |
| `promoted_unit`     | Unit this becomes when the player advances an age (optional)                              |
| `category`          | Unit category (Infantry, Cavalry, Ranged, Siege, Naval, Villager, Monk)                  |
| `is_mercenary`      | True for mercenary units; these are only accessible via the Market and carry no surcharge |
| `is_hero`           | True for hero units; base ATK/DEF are read from CivRecord rather than this record        |
| `civ_exclusive`     | The civilization this unit belongs to, if any (heroes and special units)                 |

*Note: Maximum HP is a global constant (100) shared by all units and buildings. It is not stored per unit.*

### 7.4 Special Abilities Catalogue
Abilities are a closed enum. Combat logic queries the set; it never branches on unit type.

| Ability          | Effect                                                                              |
|------------------|-------------------------------------------------------------------------------------|
| ANTI_CAVALRY     | +83% ATK and DEF vs. Cavalry; grants FIRST_STRIKE against Cavalry                   |
| BUILDINGS_ONLY   | May only attack buildings (Implicitly suppresses counterattacks; see §15.2)         |
| BUILD            | May build and repair buildings                                                      |
| CAUSES_FEAR      | Opponent always suffers −25% ATK and DEF                                            |
| CONVERT          | May attempt to convert enemy units (20% base; see §10.3)                            |
| DESERT_CHARGE    | +33% ATK attacking units on Desert terrain that lack DESERT_CHARGE                  |
| FIRST_STRIKE     | Always strikes first, even defending; ties = both strike simultaneously             |
| FISHING_NET      | Can gather Fish resource tiles (Experimental, see §17)                              |
| FRENZY           | Attacks and counterattacks at full HP (100) regardless of actual HP                 |
| HEAL             | Heals a friendly unit for 20% HP per use                                            |
| HERO_POWERS      | Has conditional hero powers (see §8)                                                |
| IMPROVED_CONVERT | CONVERT with higher success chance (30% base; see §10.3)                            |
| IMPROVED_HEAL    | Heals 30% HP per use                                                                |
| MIN_RANGE_2      | Minimum attack range of 2 tiles (cannot attack adjacent targets)                    |
| NO_COUNTERATTACK | May not counterattack when attacked                                                 |
| NO_MOVE_AND_ATTACK| May not move and attack in the same turn                                           |
| PLAINS_CHARGE    | +33% ATK attacking units on Plains terrain that lack PLAINS_CHARGE                  |
| RAPID_FIRE       | After defender counterattacks, attacker deals a second hit                          |
| SCARES_HORSES    | +33% ATK and DEF vs. `is_horse = true` units                                        |
| SCOUT            | Mountains, Forest, Hills, Swamps, and Fords cost only 2 move points                 |
| SEASONED_VETERAN | Earns veteran ribbons at 2/4/6 battles instead of 3/6/9                             |
| SKIRMISH         | Gains FIRST_STRIKE against all melee (range = 1) attackers                          |
| TRANSPORT        | Can carry up to 2 land units across water tiles. (For complete mechanics, see §15.1)|
| UNITS_ONLY       | May only attack units, not buildings (canonical name for "ANTI_PERSONNEL")          |
| VOLLEY           | +33% ATK when own HP > 50                                                           |
| WOODSMAN         | +33% ATK and DEF when fighting in Forest terrain                                    |
| ZEAL             | Heals +20 HP after any battle against a unit (not buildings)                        |
| RELIC_CAPTURE    | May pick up relics and carry them to a Church                                       |

### 7.5 Unit Data Table

Here's the updated unit table with cost, defense, and sight data merged in:

| Unit                          | Speed | Range | ATK | DEF | Sight | Cost (Food/Gold) | is_horse | Abilities                                          | Promotes To                     | Req Tech      |
|-------------------------------|-------|-------|-----|-----|-------|------------------|----------|----------------------------------------------------|---------------------------------|---------------|
| JOAN_OF_ARC                   |   7   |   1   |  —  |  0  |   7   |   750/750        |    No    | HERO_POWERS                                        | —                               | —             |
| MINAMOTO_YOSHITSUNE           |   7   |   1   |  —  |  0  |   7   |   750/750        |    No    | HERO_POWERS, ANTI_CAVALRY                          | —                               | —             |
| GENGHIS_KHAN                  |  10   |   2   |  —  |  0  |   7   |   750/750        |    No    | HERO_POWERS, FIRST_STRIKE                          | —                               | —             |
| SALADIN                       |  10   |   1   |  —  |  0  |   7   |   750/750        |    No    | HERO_POWERS, DESERT_CHARGE, SCARES_HORSES          | —                               | —             |
| RICHARD_THE_LIONHEART         |  10   |   1   |  —  |  0  |   7   |   750/750        |   Yes    | HERO_POWERS, PLAINS_CHARGE                         | —                               | —             |
| VILLAGER                      |   7   |   1   | 50  | 50  |   7   |   100/100        |    No    | BUILD                                              | —                               | —             |
| MILITIA                       |   7   |   1   | 100 | 100 |   7   |    75/25         |    No    | —                                                  | MEN_AT_ARMS                     | —             |
| SCOUT_CAVALRY                 |  12   |   1   | 100 | 100 |  10   |   120/30         |   Yes    | SCOUT                                              | —                               | —             |
| ARCHERS                       |   7   |   3   | 150 | 100 |   7   |   105/45         |    No    | —                                                  | ELITE_ARCHERS                   | —             |
| SKIRMISHERS                   |   7   |   2   | 110 | 110 |   7   |    95/40         |    No    | SKIRMISH                                           | ELITE_SKIRMISHERS               | —             |
| LIGHT_CAVALRY                 |  10   |   1   | 150 | 150 |   7   |   140/35         |   Yes    | PLAINS_CHARGE                                      | KNIGHTS                         | —             |
| MEN_AT_ARMS                   |   7   |   1   | 150 | 150 |   7   |    95/30         |    No    | —                                                  | LONGSWORDSMEN                   | —             |
| SPEARMEN                      |   7   |   1   | 100 | 150 |   7   |   115/40         |    No    | ANTI_CAVALRY                                       | PIKEMEN                         | —             |
| CROSSBOWMEN                   |   7   |   3   | 200 | 175 |   7   |   125/50         |    No    | NO_MOVE_AND_ATTACK                                 | ARBALESTERS                     | —             |
| ELITE_SKIRMISHERS             |   7   |   2   | 150 | 150 |   7   |   125/50         |    No    | SKIRMISH                                           | EXPERT_SKIRMISHERS              | —             |
| HORSE_ARCHERS                 |  10   |   2   | 150 | 150 |   7   |   125/50         |    No    | —                                                  | HEAVY_HORSE_ARCHERS             | —             |
| LONGSWORDSMEN                 |   7   |   1   | 200 | 200 |   7   |   130/45         |    No    | —                                                  | DOUBLE_HANDED_SWORDSMEN         | —             |
| PIKEMEN                       |   7   |   1   | 150 | 200 |   7   |   160/55         |    No    | ANTI_CAVALRY                                       | ELITE_PIKEMEN                   | —             |
| KNIGHTS                       |  10   |   1   | 200 | 200 |   7   |   190/45         |   Yes    | PLAINS_CHARGE                                      | CAVALIERS                       | —             |
| CAMELS                        |  10   |   1   | 200 | 200 |   7   |   200/50         |    No    | DESERT_CHARGE, SCARES_HORSES                       | HEAVY_CAMELS                    | —             |
| SCORPIONS                     |   7   |   3   | 350 | 250 |   7   |    65/190        |    No    | NO_MOVE_AND_ATTACK, NO_COUNTERATTACK, UNITS_ONLY   | —                               | —             |
| BATTERING_RAMS                |   7   |   1   | 400 | 325 |   7   |    50/155        |    No    | NO_COUNTERATTACK, BUILDINGS_ONLY                   | —                               | —             |
| ONAGERS                       |   7   |   3   | 275 | 275 |   7   |    60/180        |    No    | NO_MOVE_AND_ATTACK, NO_COUNTERATTACK               | —                               | —             |
| MONKS                         |   9   |   1   | 50  | 150 |   7   |    50/155        |    No    | CONVERT, HEAL, RELIC_CAPTURE                       | ELITE_MONKS                     | —             |
| VIKING_BERSERKERS             |   7   |   1   | 200 | 200 |   7   |   170/105        |    No    | FRENZY                                             | ELITE_VIKING_BERSERKERS         | —             |
| CHINESE_CHU_KO_NU             |   7   |   3   | 150 | 150 |   7   |   125/105        |    No    | RAPID_FIRE, NO_MOVE_AND_ATTACK                     | ELITE_CHINESE_CHU_KO_NU         | —             |
| TURKISH_JANISSARIES           |   7   |   3   | 250 | 175 |   7   |   145/110        |    No    | NO_MOVE_AND_ATTACK                                 | ELITE_TURKISH_JANISSARIES       | —             |
| PERSIAN_WAR_ELEPHANTS         |   7   |   1   | 200 | 250 |   7   |   210/105        |    No    | CAUSES_FEAR                                        | ELITE_PERSIAN_WAR_ELEPHANTS     | —             |
| CELTIC_WOAD_RAIDERS           |   7   |   1   | 200 | 200 |   7   |   200/115        |    No    | CAUSES_FEAR                                        | ELITE_CELTIC_WOAD_RAIDERS       | —             |
| KNIGHTS_TEMPLAR               |  10   |   1   | 200 | 200 |   7   |   215/105        |   Yes    | ZEAL, PLAINS_CHARGE                                | ELITE_KNIGHTS_TEMPLAR           | —             |
| SAMURAI                       |   9   |   1   | 250 | 250 |   7   |   215/70         |    No    | SEASONED_VETERAN                                   | ELITE_SAMURAI                   | —             |
| THROWING_AXEMEN               |   7   |   1   | 225 | 250 |   7   |   210/70         |    No    | SKIRMISH, WOODSMAN                                 | ELITE_THROWING_AXEMEN           | —             |
| LONGBOWMEN                    |   7   |   3   | 225 | 150 |   7   |   185/80         |    No    | VOLLEY                                             | ELITE_LONGBOWMEN                | —             |
| MANGUDAI                      |  10   |   2   | 150 | 150 |   7   |   190/80         |    No    | FIRST_STRIKE                                       | ELITE_MANGUDAI                  | —             |
| MAMELUKES                     |  10   |   1   | 250 | 200 |   7   |   225/55         |    No    | DESERT_CHARGE, SCARES_HORSES                       | ELITE_MAMELUKES                 | —             |
| DOUBLE_HANDED_SWORDSMEN       |   7   |   1   | 250 | 250 |   7   |   175/50         |    No    | —                                                  | —                               | —             |
| ELITE_PIKEMEN                 |   7   |   1   | 200 | 250 |   7   |   215/60         |    No    | ANTI_CAVALRY                                       | —                               | —             |
| CHAMPIONS                     |   7   |   1   | 300 | 300 |   7   |   235/70         |    No    | —                                                  | —                               | ARENA         |
| ELITE_ARCHERS                 |   7   |   3   | 200 | 200 |   7   |   190/75         |    No    | —                                                  | —                               | —             |
| ARBALESTERS                   |   7   |   3   | 250 | 225 |   7   |   165/60         |    No    | NO_MOVE_AND_ATTACK                                 | —                               | —             |
| EXPERT_SKIRMISHERS            |   7   |   2   | 190 | 190 |   7   |   145/55         |    No    | SKIRMISH                                           | —                               | —             |
| HEAVY_HORSE_ARCHERS           |  10   |   2   | 200 | 200 |   7   |   165/60         |    No    | —                                                  | —                               | —             |
| HAND_CANNONEERS               |   7   |   3   | 300 | 225 |   7   |   190/75         |    No    | NO_MOVE_AND_ATTACK                                 | —                               | CHEMISTRY     |
| CAVALIERS                     |  10   |   1   | 250 | 250 |   7   |   245/50         |   Yes    | PLAINS_CHARGE                                      | —                               | —             |
| HEAVY_CAMELS                  |  10   |   1   | 250 | 250 |   7   |   260/55         |    No    | DESERT_CHARGE, SCARES_HORSES                       | —                               | —             |
| PALADINS                      |  10   |   1   | 300 | 300 |   7   |   315/65         |   Yes    | PLAINS_CHARGE                                      | —                               | SQUIRES       |
| BOMBARD_CANNONS               |   7   |   3   | 325 | 325 |   7   |    70/235        |    No    | NO_MOVE_AND_ATTACK, NO_COUNTERATTACK               | —                               | CHEMISTRY     |
| HEAVY_SCORPIONS               |   7   |   3   | 400 | 300 |   7   |    80/250        |    No    | NO_MOVE_AND_ATTACK, NO_COUNTERATTACK, UNITS_ONLY   | —                               | SIEGE_ENG     |
| SIEGE_RAMS                    |   7   |   1   | 500 | 375 |   7   |    70/230        |    No    | NO_COUNTERATTACK, BUILDINGS_ONLY                   | —                               | SIEGE_ENG     |
| TREBUCHET                     |   7   |   3   | 375 | 350 |   7   |    75/255        |    No    | MIN_RANGE_2, NO_MOVE_AND_ATTACK, NO_COUNTERATTACK  | —                               | —             |
| ELITE_MONKS                   |   9   |   1   | 50  | 200 |   7   |    60/205        |    No    | IMPROVED_CONVERT, IMPROVED_HEAL, RELIC_CAPTURE     | —                               | —             |
| ELITE_VIKING_BERSERKERS       |   7   |   1   | 250 | 250 |   7   |   220/90         |    No    | FRENZY                                             | —                               | —             |
| ELITE_CHINESE_CHU_KO_NU       |   7   |   3   | 200 | 200 |   7   |   165/85         |    No    | RAPID_FIRE, NO_MOVE_AND_ATTACK                     | —                               | —             |
| ELITE_TURKISH_JANISSARIES     |   7   |   3   | 300 | 225 |   7   |   190/100        |    No    | NO_MOVE_AND_ATTACK                                 | —                               | —             |
| ELITE_PERSIAN_WAR_ELEPHANTS   |   7   |   1   | 250 | 300 |   7   |   275/85         |    No    | CAUSES_FEAR                                        | —                               | —             |
| ELITE_CELTIC_WOAD_RAIDERS     |   7   |   1   | 250 | 250 |   7   |   260/100        |    No    | CAUSES_FEAR                                        | —                               | —             |
| ELITE_KNIGHTS_TEMPLAR         |  10   |   1   | 250 | 250 |   7   |   285/85         |   Yes    | ZEAL, PLAINS_CHARGE                                | —                               | —             |

*Hero attack stats are omitted here as they are covered in §8.2.*

*Note: The "Req Tech" column is informational. Unit unlocking is not stored on the unit record; it is expressed solely via the unlocking technology's `UnlockUnit` effect (see §11.1). For example, ARENA carries an `UnlockUnit` effect for Champions, and CHEMISTRY carries `UnlockUnit` effects for both Hand Cannoneers and Bombard Cannons.*

### 7.6 Newly Trained Unit Status
All units (including heroes retrained at a Church) enter the map at **50 HP** and are **inactive for the remainder of the turn they are trained**. They may not move, attack, or use any abilities until the start of the next turn. Being attacked during this inactive period does not activate the unit; it remains inactive until the next day. This is a property of the unit's newly trained state, not a condition of having 50 HP.

### 7.7 Veteran Status
- Units track a `battles_entered` counter. Ribbon count is always derived from this value and never stored directly.
- Default ribbon threshold: 1 ribbon per 3 battles (i.e. `ribbons = min(battles_entered / 3, 3)`). With the `SEASONED_VETERAN` ability: 1 ribbon per 2 battles.
- Maximum ribbons: 3.
- Each ribbon grants **+15% ATK and +15% DEF**.
- Ribbon bonuses are additive with all other percentage bonuses (terrain, ability, technology, hero power) before the final multiplication:

$$\text{effective\_stat} = \text{base\_stat} \times (1 + \sum \text{percentage\_modifiers})$$

### 7.9 Unit Merging
Two units of the same type, both owned by the same player (not merely the same team), and both below 100 HP, may merge. This mechanic is not present in the original game; see §18.

**Mechanic:** The player selects the initiator unit, moves it to be cardinally adjacent to the target unit, then selects the Merge action (shown alongside Attack, Build, etc.). The initiator is removed from the map. The target unit gains HP equal to the initiator's HP, capped at 100. The target unit's `has_acted` is set to true and it may not act further this turn.

**`battles_entered` after merge:** The surviving unit's battle count is the health-weighted average of both units before the merge:

$$\text{new\_battles} = \left\lfloor \frac{\text{initiator.battles\_entered} \times \text{initiator.hp} + \text{target.battles\_entered} \times \text{target.hp}}{\text{initiator.hp} + \text{target.hp}} \right\rfloor$$

This differs from the original game (which has no merge mechanic); see §18 for a full list of divergences.

### 7.8 Unit Passability
- A unit may not end its move on a tile occupied by another unit or building.
- A unit may pass through tiles occupied by friendly or allied units/buildings.
- A unit may **not** pass through tiles occupied by enemy units or enemy buildings.
- Two units can never occupy the same tile simultaneously.

---

## 8. Hero Stats & Powers

### 8.1 Hero Power Architecture
Hero powers are expressed through a general **power effect system**. Each power is a data record consisting of:
- **Activation condition:** A predicate evaluated over precomputed spatial data (`vis_en_units`, `oct_fr_units`, `is_on_tc`, `adj_fr_units`, etc.).
- **Effect:** A typed delta applied to one or more fields (HP, ATK%, DEF%, movement, range, resources) for a defined target set.
- **Scope:** The set of affected entities (self, adjacent friendly, friendly in sight, adjacent/diagonal enemy, etc.).
- **Duration:** Current turn only, unless stated otherwise.

### 8.2 Hero Combat Stats & Growth
Heroes scale automatically when the player advances to a new age:

| Hero                      | Dark ATK/DEF   | Feudal ATK/DEF | Castle ATK/DEF | Imperial ATK/DEF |
|---------------------------|----------------|----------------|----------------|------------------|
| Joan of Arc               | 200 / 350      | 250 / 400      | 300 / 450      | 350 / 500        |
| Minamoto Yoshitsune       | 160 / 315      | 200 / 360      | 240 / 405      | 280 / 450        |
| Genghis Khan              | 140 / 245      | 175 / 280      | 245 / 350      | 245 / 350        |
| Saladin                   | 180 / 280      | 225 / 320      | 270 / 360      | 315 / 400        |
| Richard the Lionheart     | 200 / 280      | 250 / 320      | 300 / 360      | 350 / 400        |

*Note: Genghis Khan's stats do not increase between the Castle and Imperial Age.*  
Heroes enter the map damaged (50 HP) and inactive on the turn they are trained, in accordance with the newly trained unit rule (§7.6).

### 8.3 Hero Power Reference

#### Joan of Arc (Franks)
| Power            | Condition                              | Effect                                        |
|------------------|----------------------------------------|-----------------------------------------------|
| Inspiration      | None                                   | Joan + cardinal adjacent units +20 HP         |
| Divine Purpose   | None                                   | All friendly units +5 HP                      |
| Blinding Faith   | Enemy units in Joan's sight            | All visible enemies −25% DEF                  |
| Weakened Resolve | Enemy units adjacent or diagonal       | Adjacent/diagonal enemies −25 HP              |

#### Minamoto no Yoshitsune (Japanese)
| Power             | Condition                           | Effect                                             |
|-------------------|-------------------------------------|----------------------------------------------------|
| Pillage           | None                                | All friendly units +50% ATK vs. Mills, Mines, Farms|
| Warrior Code      | Minamoto on a Town Center           | This turn: training cost −20 food / −20 gold       |
| Minamoto's Guard  | Friendly units cardinally adjacent  | Adjacent friendly units +33% ATK and DEF           |
| Inspiring General | None                                | Minamoto + adjacent units +15 HP                   |

#### Genghis Khan (Mongols)
| Power              | Condition                           | Effect                                          |
|--------------------|-------------------------------------|-------------------------------------------------|
| Patron of the Arts | Genghis on a Town Center            | This turn: research cost −50 food / −50 gold    |
| Nomadic Travel     | Friendly units adjacent or diagonal | Adjacent/diagonal friendly units +5 move        |
| Overwhelming Siege | Friendly units in Genghis' sight    | Friendly units in sight +33% ATK vs. buildings  |
| Mongol Terror      | Enemy units in Genghis' sight       | Enemy units in sight −25% DEF                   |

#### Saladin (Saracens)
| Power                 | Condition                               | Effect                                          |
|-----------------------|-----------------------------------------|-------------------------------------------------|
| Benefactor            | Saladin on a Town Center                | +100 gold added to treasury immediately         |
| Rain of Arrows        | Friendly ranged units in Saladin's sight| Ranged units in sight +33% ATK                  |
| Aura of Invincibility | Friendly units in Saladin's sight       | Friendly units in sight +33% DEF                |
| Hit and Run           | Friendly units cardinally adjacent      | Adjacent friendly units +2 move and +25% ATK    |

#### Richard the Lionheart (Britons)
| Power                 | Condition                               | Effect                                          |
|-----------------------|-----------------------------------------|-------------------------------------------------|
| Reckless and Fierce   | Enemy units adjacent or diagonal        | Adjacent/diagonal enemies −20 HP                |
| Superb Leader         | Friendly units in Richard's sight       | Friendly units in sight +25% ATK                |
| Recruit for the Cause | Richard on a Town Center                | This turn: training cost −20 food / −20 gold    |
| Firing Line           | Friendly ranged units in Richard's sight| Ranged units in sight +1 range                  |

### 8.4 Hero Respawn Rules
- Heroes can be retrained at any friendly Church for **750 food and 750 gold**.
- Hero respawn works exactly like training any other unit (§7.6): the hero enters the map at **50 HP**, inactive for the remainder of the turn they are trained, and becomes fully active at the start of the next turn.
- This respawn mechanic is available in single-scenario custom games and multiplayer lobby games; it is **disabled** during campaign missions.

---

## 9. Combat Resolution

### 9.1 Attack Eligibility & Targeting Constraints
- A unit may attack if it has an unused action and is not in its inactive training period (§7.6).
- A unit may move and then attack (unless it has the `NO_MOVE_AND_ATTACK` ability).
- Melee units (range = 1) can only target cardinally adjacent tiles (no diagonals).
- Ranged units can target any cell within their effective range (base range + terrain modifiers).
- **Naval targeting restriction:** Naval units may only be targeted by ranged units (attack range ≥ 2) or other naval units. Land melee units cannot initiate attacks against naval units, regardless of adjacency.

### 9.2 Pre-Battle Preview
Before committing to an attack, the player is presented with:
- Both units' current HP.
- **Predicted resultant HP** for both units post-combat.
- Effective ATK and DEF for both sides with a **complete breakdown** of active modifiers (terrain, technology, abilities, hero powers, and veteran ribbons).
- Combat advisor indicator: alternating green/red arrow icons (pointing up for favorable exchanges, down for unfavorable ones).
- An option to cancel the attack with no action cost.

### 9.3 Damage Formula & Attack Power Decay
A unit's effective ATK scales linearly with its remaining HP:

$$\text{effective\_atk} = \text{base\_atk} \times \frac{\text{current\_hp}}{\text{max\_hp}}$$

This calculation is a pure function and must be testable in isolation.

**Damage Formula:**  
The HP lost by the defender is calculated as:

$$\text{health\_lost (defender)} = \frac{\text{attacker\_effective\_atk}}{2 \times \text{defender\_effective\_def}} \times 100$$

This is applied as a percentage of the defender's max HP, clamped to the interval `[0, current_hp]`.

### 9.4 Battle Resolution Sequence
```
1. Compute attacker effective_atk and defender effective_def (incorporating modifier stack)
2. Resolve FIRST_STRIKE ordering
3. Attacker deals damage to defender
4. If defender survives and can counterattack (not suppressed by NO_COUNTERATTACK or BUILDINGS_ONLY):
   a. Recompute defender effective_atk using post-damage HP
   b. Defender deals damage to attacker
5. If attacker has RAPID_FIRE: attacker deals a second hit
6. Apply ZEAL post-battle healing if applicable
7. Remove units at 0 HP from the map
8. Emit AudioEvent and MessageLog entry for the results
```

**Modifier stack (applied additively, then multiplied against base):**
- Terrain DEF% bonus (based on occupying tile)
- Ability multipliers (`ANTI_CAVALRY`, `SCARES_HORSES`, `WOODSMAN`, `PLAINS_CHARGE`, `DESERT_CHARGE`, `CAUSES_FEAR`)
- Hero power ATK/DEF modifiers (active this turn)
- Technology bonuses (percentage bonuses from researched techs)
- Veteran bonus (+15% per ribbon, additive with other bonuses)

### 9.5 Attack Advantages & Matchup Modifiers
When a unit of type A attacks a unit of type B, a modifier is applied to the attacker's effective ATK. Unlisted combinations default to a modifier of 0.

$$\text{effective\_atk} = \text{atk} \times (1 + \text{modifier})$$

| Attacker Type   | Target Type   | Modifier  |
|-----------------|---------------|-----------|
| RANGED          | BUILDING      | −0.50     |
| CAVALRY         | INFANTRY      | +0.33     |
| CAVALRY         | RANGED        | +0.33     |
| CAVALRY         | BUILDING      | −0.50     |
| INFANTRY        | SIEGE         | +0.33     |
| INFANTRY        | BUILDING      | +0.33     |
| SIEGE           | BUILDING      | +0.50     |

Naval units have no type-based bonus or penalty against any target.

#### Tech and Ability Overrides
Specific technologies replace (rather than stack with) the base matchup modifiers:

| Tech / Ability    | Affected Units      | Matchup Changed         | New Modifier           |
|-------------------|---------------------|-------------------------|------------------------|
| FLAMING_ARROWS    | All ranged units    | RANGED vs BUILDING      | 0 (penalty removed)    |
| SAPPERS           | All infantry        | INFANTRY vs BUILDING    | +0.50 (replaces +0.33) |
| BOMBARDMENT       | Battleships         | BATTLESHIP vs BUILDING  | +0.50 (replaces base)  |

The `BALLISTICS` technology gives ranged siege units (those with base `attack_range` > 1 in their record) a flat +25% ATK bonus. This is additive with the type-advantage modifier in the ATK calculation.

### 9.6 Unit vs. Building Combat
- Units with the `UNITS_ONLY` ability cannot attack buildings.
- Units with the `BUILDINGS_ONLY` ability cannot attack units.
- Siege units serve as primary anti-building tools; research upgrades can improve the ATK of other unit categories against buildings.

---

## 10. Monks, Relics & Conversion

### 10.1 Monks & Healing Mechanics
- Monks are trained at the Church (available in Castle Age and later).
- Base healing and conversion values stack additively with technology modifiers.

**Healing Power (additive):**
- `HEAL`: 20% HP base; +5% with `REDEMPTION`; +5% with `ATONEMENT` → maximum 30% HP per action.
- `IMPROVED_HEAL`: 30% HP base; +5% with `REDEMPTION`; +5% with `ATONEMENT` → maximum 40% HP per action.

### 10.2 Relics
- Relics are static map objects. They are picked up by any Monk unit moving onto their tile.
- Carried relics are dropped on the tile if the carrying Monk is killed.
- Delivering a relic to a friendly Church grants **+200 gold/turn**.
- The `ILLUMINATION` technology increases relic income by 50% (to **300 gold/turn**).

### 10.3 Conversion Chance Calculations
Conversion range is **Manhattan distance ≤ 2** (the Monk and the target unit may be up to 2 tiles apart).

Conversion is resolved additively using the following base and tech modifiers:
- `CONVERT` (Monks): 20% base conversion chance.
- `IMPROVED_CONVERT` (Elite Monks): 30% base conversion chance.
- `FERVOR` technology: +5% conversion chance.
- `PRINTING` technology: +5% conversion chance.

**Stacking Summary:**
- Monk (`CONVERT`): 20% base + 5% FERVOR + 5% PRINTING → max 30% chance.
- Elite Monk (`IMPROVED_CONVERT`): 30% base + 5% FERVOR + 5% PRINTING → max 40% chance.

A successfully converted unit instantly joins the player's faction at full HP, retaining its full `battles_entered` count and all derived ribbons. Conversion does not reset veterancy.

---

## 11. Technology & Research

### 11.1 Research Architecture & Timing
Technologies are structured as data records. Each technology expresses its effect through typed modifier deltas (such as ATK%, DEF%, income%, flat cost reductions, or stat unlocks) scoped to a target predicate (such as unit category, building type, or age tier).

**Timing Rule:** Research is turn-delayed. The resource cost is paid on the turn research begins, and the technological effects become active at the start of the **next** turn.

### 11.2 Technology Catalogue

#### Dark Age
| Technology     | Building    | Cost (F/G) | Effect                                       |
|----------------|-------------|------------|----------------------------------------------|
| LOOM           | Town Center | 50 / 150   | All Villagers +50% DEF                       |
| TOWN_SCOUTS    | Town Center | 50 / 150   | Town Centers +4 sight                        |
| LEATHER_SOLES  | Town Center | 50 / 150   | All Villagers +1 move                        |
| WEAPONSMITHS   | Barracks    | 50 / 150   | Militia +25% ATK                             |

#### Feudal Age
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

#### Castle Age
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
| CONSCRIPTION   | Barracks       | 150 / 450   | Infantry cost −15 food / −15 gold               |
| HUSBANDRY      | Stable         | 150 / 450   | Cavalry cost −15 food / −15 gold                |
| TOURNAMENTS    | Archery Range  | 150 / 450   | Ranged cost −15 food / −15 gold                 |
| MECH_GUILD     | Siege Workshop | 150 / 450   | Siege cost −15 food / −15 gold                  |
| BANKING        | Market         | 200 / 600   | Gold income +5%; improves trade rate            |
| MERCHANTS      | Market         | 150 / 450   | All mercenaries −25 gold                        |
| REDEMPTION     | Church         | 150 / 450   | Monks/Elite Monks +5% heal amount               |
| FERVOR         | Church         | 150 / 450   | Monks/Elite Monks +5% conversion chance         |
| SANCTITY       | Church         | 150 / 450   | Monks/Elite Monks +25% DEF                      |
| MURDER_HOLES   | University     | 95 / 280    | Tower +25% DEF                                  |
| MASONRY        | University     | 150 / 450   | All buildings +5% DEF                           |

#### Imperial Age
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
| SPIES          | Castle         | 300 / 900   | All enemy Town complexes permanently sighted (§15.3) |
| GUILDS         | Market         | 300 / 900   | Gold income +5%; improves trade rate                 |
| ATONEMENT      | Church         | 250 / 750   | Monks/Elite Monks +5% heal amount                    |
| PRINTING       | Church         | 250 / 750   | Monks/Elite Monks +5% conversion chance              |
| ILLUMINATION   | Church         | 250 / 750   | Relic gold income +50%                               |
| FAITH          | Church         | 250 / 750   | Monks/Elite Monks +25% DEF                           |
| TREAD_CRANE    | University     | 250 / 750   | Building cost −10%                                   |
| SIEGE_ENG      | University     | 250 / 750   | Unlocks Imperial Age siege units                     |
| ARCHITECTURE   | University     | 250 / 750   | All buildings +5% DEF                                |
| CHEMISTRY      | University     | 250 / 750   | Unlocks Hand Cannoneers and Bombard Cannons          |
| BALLISTICS     | University     | 300 / 900   | Siege units with base `attack_range` > 1 gain +25% ATK. "Range" here refers to the unit's fixed `attack_range` field in its record, not a terrain- or ability-modified value |

---

## 12. Random Events & Ruins

### 12.1 Random Events
When the **Random Events** parameter is enabled, an event may trigger at the start of any turn. Events are expressed as data records.
These effects only apply to the active player.
Birth Boon ignores the unit_cap, and can cause the player to exceed it.

| Event             | Effect                                      |
|-------------------|---------------------------------------------|
| Gold Rush         | This turn's gold production +25%            |
| Plentiful Harvest | This turn's food production +25%            |
| Birth Boon        | Gain one Villager on every Town Center      |
| Plague            | All units lose 5 HP                         |

### 12.2 Ruin Effects
When a unit **ends its movement on (stops on)** a Ruin tile — not when merely passing through in transit — one of five outcomes is selected with equal probability. The Ruin tile is marked as explored and consumed upon resolution.

| Outcome | Effect                                                |
|---------|-------------------------------------------------------|
| COINS   | Player gains 100 gold.                                |
| GOAT    | Player gains 100 food.                                |
| DEATH   | The exploring unit loses 50 HP (can result in death). |
| TECH    | Player receives one random unresearched technology.   |
| UNIT    | Spawns a new unit adjacent to the Ruin                |

For the top 3 outcomes, the game should log the event to the player.

Tech: 
The game tries to find an unresearched tech in the current age to provide (this includes ones that are not currently accessible due to building requirements).
If there are no such techs, it continue to the the same thing in the previous age and so on.
If there are no techs available to research at all (in this manner) the game shoud log this to the player.
If a tech is researched in this manner, the game should log the name of the tech that was researched.

Unit:
The game attempts to spawn the unit adjacent to the tile of the ruin.
The unit must be placed on a tile that is not occupied by another unit or building, and also a tile that is not a water tile.
The game attempts to find such a tile by looking in a spiral starting from the ruin and growing larger on each iteration.
If there are no tiles that the unit can be placed on the game should log this to the player.
If a unit was spawned, the game should log the unit that the player received due to the ruin.
This is allowed to exceed the unit cap.

**Ruin Unit Spawning by Age:**
- **Dark Age:** Militia
- **Feudal Age:** Men at Arms
- **Castle Age:** Longswordsmen
- **Imperial Age:** Double-Handed Swordsmen

---

## 13. Game Modes & Victory Conditions

### 13.1 Campaign Mode Configuration
- Organized into five distinct campaigns (one per civilization), with 5 to 6 missions each.
- Campaign 1 (Joan of Arc / Franks) acts as the introductory tutorial.
- Mission, dialog, and objective data are loaded from external configuration files; campaign addition requires no engine changes.
- Individual mission configurations define: starting age, initial resources, win/bonus objectives, blackmap/fog of war status, AI personalities, and whether hero respawning is available.

### 13.2 Single Scenario (Freeplay) Mode
- The player configures the map, civilization, team layout, difficulty, and up to 3 AI opponents.
- Custom game parameters: Victory Condition, Starting Age, Blackmap, Fog of War, Civilization Specials (On/Off), Heroes (On/Off), and Random Events (On/Off).
- Disabling Civilization Specials removes all civ discounts, unique units, and hero bonuses.
- Starting a scenario in a later age grants all prior age technologies automatically.

**Starting State (Empire Map Mode):**
- **Heroes OFF:** 1 Villager + 2 basic units for the chosen starting age.
- **Heroes ON:** 1 Villager + 1 Hero + 1 basic unit for the chosen starting age.

*Basic unit mapping:* Dark = Militia, Feudal = Men at Arms, Castle = Longswordsmen, Imperial = Double-Handed Swordsmen.

### 13.3 AI Personalities & Difficulties
AI profiles scale across three difficulties (Easy, Medium, Hard) and three strategic templates:

| Personality | Behaviour                                                          |
|-------------|--------------------------------------------------------------------|
| Attila      | Highly aggressive; prioritises military expansion and attack       |
| Turtle      | Defensive; fortifies and builds before engaging                    |
| (Medium)    | Balanced aggression and economy                                    |

### 13.4 Scoring & Empire Points
Empire Points (EP) are awarded for completing campaign missions and single scenarios, with additional bonuses granted for optional objectives. Player profiles track two values:
- **Current EP:** Spendable in the bonus items shop for additional maps or bonus units.
- **Lifetime EP:** Determines the player's Emperor Rank (ranging from Peasant to Emperor).

Score calculations incorporate four categories to ensure balanced gameplay is rewarded:
- **Military:** Military units, buildings, research, and damage dealt.
- **Economy:** Villager count, economic technologies, income, and treasury.
- **Research:** Technologies researched.
- **Exploration:** Map tiles revealed and ruins explored.

### 13.5 Wonder Victory Condition
Building and defending a Wonder is a viable victory condition. The turn counter for a Wonder victory only **resets** if the structure is completely destroyed. Damage to the Wonder without total destruction does not pause or reset the timer.

### 13.6 Victory Conditions Summary
Three victory conditions are selectable at scenario setup, matching the original game:
- **Conquest:** Destroy every unit **and** every building of all opposing players (or teams). A player is eliminated only when they have no remaining units and no remaining buildings; holding zero Town Centers alone does not eliminate a player, since they may still rebuild. The last surviving player or team wins.
- **Wonder:** Advance to the Imperial Age, build a Wonder, and keep it standing for the required number of days (default 15). See §13.5 for timer reset behaviour.
- **Time Limit:** The scenario runs for a fixed number of days (20, 40, or 60). When the limit is reached, the player with the highest Empire Points score wins.

---

## 14. Multiplayer & Networking

### 14.1 Modes & Turn Order
- **Hotseat:** 2 to 4 players local sharing a single screen.
- **Online:** 2 to 4 players via local network or internet matchmaking.
- Turn resolution proceeds in sequential player order: Player 1 → Player 2 → Player 3 → Player 4 → repeat.

### 14.2 Online Host/Client Model
- One player acts as the **host**; other players connect using a lobby identifier.
- The host's machine runs the authoritative server instance for the session.
- Client applications submit complete turn command lists to the host. The host validates, resolves, and broadcasts the official state update. Clients only advance their local state upon receiving this authoritative broadcast.
- No player authentication is required; players join via the lobby identifier.
- **Reconnection Support:** If a client disconnects, they may reconnect to the lobby, prompting the host to transmit the current authoritative state.

### 14.3 Save States in Multiplayer
Game state is synchronized and saved automatically at the end of each turn, following the core engine save model (see §16.2). The host's machine maintains the authoritative master save. All players can resume a suspended or disconnected match by rejoining the host's lobby and loading the saved session.

---

## 15. Detailed Mechanics Clarifications

### 15.1 TRANSPORT Ability System Mechanics
The following rules govern the transport boat capacity and interactions:
- Transport boats can carry up to 2 units (of any type) across water tiles.
- Loading cargo requires the passenger unit to be cardinally adjacent to the transport boat.
- Units cannot disembark if the transport boat has already moved during the current turn.
- While embarked, units have no grid position, are removed from the map grid, and are stored inside the transport boat's payload.
- Embarked units cannot move, initiate attacks, or use abilities.
- If the transport boat is destroyed, all embarked units are destroyed instantly (no survival or ejection mechanics are present).
- The transport boat is the only valid target for attacks; carried units cannot be singled out.
- The transport boat occupies its tile as a normal unit; its passengers contribute nothing to passability.

### 15.2 BUILDINGS_ONLY Counterattack Behavior
Units with the `BUILDINGS_ONLY` ability (such as Battering Rams and Siege Rams) are only permitted to initiate attacks against target tiles containing buildings. When a `BUILDINGS_ONLY` unit is attacked by a non-building unit (such as infantry or cavalry), the standard counterattack eligibility check evaluates whether the defender could normally attack the attacker. Because the attacker is not a building, the counterattack is suppressed. No additional `NO_COUNTERATTACK` flag is required; the `BUILDINGS_ONLY` property inherently prevents counterattacks against all non-building targets.

### 15.3 SPIES Technology Visibility Behavior
The `SPIES` technology permanently and dynamically reveals:
- All enemy Town Center complexes (including those built after SPIES was researched).
- All buildings cardinally adjacent to those Town Centers.
- All enemy-owned Towers.

This visibility is recomputed each turn from the current map state. Town Center complexes constructed after the technology was researched are revealed immediately on the following turn. This is a divergence from the original game; see §18.

It does not provide visibility of enemy units, nor does it reveal standalone, non-town buildings located outside the immediate Town Center complex.

---

## 16. Non-Functional Requirements

### 16.1 Backend / Frontend Separation
- The core game engine/logic backend is written in pure Rust with no external dependencies on Godot.
- Godot interfaces with the backend exclusively using GDExtension bindings.
- The backend exposes a strictly typed API over explicitly mutated state structs.
- The Godot frontend is responsible only for rendering, playing audio cues, and translating user input into backend API calls.

### 16.2 Testability, Determinism & Performance
- **Headless Validation:** All game rules, pathfinding, and combat calculations must be testable via Rust unit tests without initializing a Godot instance or graphic context.
- **Determinism:** The engine uses integer-only arithmetic in all gameplay calculations (no floating-point variables).
- **PRNG:** Random elements resolve using a seeded pseudo-random number generator; the seed is serialized within the game state.
- **Performance targets:**
  - Full turn resolution must execute in less than 16 ms on a standard PC.
  - Pathfinding calculations for a unit on a maximum-sized map (200×200) must execute in less than 5 ms.

### 16.3 Data-Driven Design & Modifier Stack
Adding new civilizations, unit types, terrain, technologies, or abilities requires adding a new data record. No engine code modifications are permitted.
* **Modifier Stack:** All stat modifications (terrain bonuses, tech upgrades, veteran ribbons, hero powers, or active abilities) are resolved through a single, unified modifier calculation stack. There are no parallel calculation pathways.

### 16.4 Serialization & Audio Hooks
- **Serialization:** Game states must serialize to a byte-stable binary format (such as `bincode`) for network transmission and storage. A human-readable debug format (JSON or RON) must be supported.
- **Audio Hooks:** The backend does not load or play audio assets. It emits typed `AudioEvent` objects during turn resolution. The frontend subscribes to these events to play the appropriate sound effects. Hooks are defined for: unit attacks, unit deaths, building destruction, age advancement, technology completion, and hero power activation.

### 16.5 Camera Behaviour

#### Active Turn (Local Player)
The player has full camera control, with free panning across all revealed areas of the map.

#### Passive Turn (Opponent Acting)
- The camera pans to focus on the active opponent entity **only if** the target tile is currently visible to the local player (not obscured by blackmap or fog of war).
- If an action occurs in hidden territory, the camera remains stationary.
- The player can manually override the passive camera tracking at any time; this manual override remains in effect until the next opponent action is initiated.

### 16.6 Save & Load

#### Auto-Save Model
- Game progress is saved automatically and continuously; no manual save triggers are exposed.
- A new save point is written at the end of each player's turn, and is updated in real-time as individual actions are resolved within a turn.
- The system must support loading a state from the middle of a player's turn, recovering all partially completed actions.

#### Single-Player / Multiplayer Saves
- Single-player slots store serialized game state, campaign progression, unlocked maps, and the player's spendable Empire Points.
- Multiplayer matches use the identical auto-save model, with the host's machine acting as the authoritative save location.

### 16.7 Action Log & Replays
- **Action Log:** Every action taken during a match is written to a structured log file (storing Player ID, turn number, action type, targets, and resolution). The log is updated in real-time alongside the auto-save.
- **Replay System:** Completed or in-progress matches can be replayed by executing the action log sequentially from the match's seed state. The replay viewer provides a bird's-eye view, bypassing fog of war and blackmap visibility restrictions, and supports scrubbing both forward and backward through individual turns.

### 16.8 Message Log
An on-screen message log collects and displays non-blocking notifications for the player. The log is persistent across turns and can be scrolled or cleared. It records:
- Start-of-turn income summaries (food and gold gained).
- Notifications of attacks on friendly units or buildings that occurred off-screen.
- Technology research completions.
- Ruin exploration results (including notifications of failed spawns due to lack of adjacent space).
- Random event details.

---

## 17. Experimental Mode: Naval Units

### 17.1 Experiment Flag System
Experimental features are controlled via boolean flags selected during lobby/scenario setup. When the `NAVAL` flag is disabled, all ports, ships, fish, and naval technologies are excluded from the game. The base game mechanics remain unaffected by the status of these experiment flags.

### 17.2 Naval Unit Catalogue

| Unit           | Speed | Range | ATK | DEF | Sight | Cost (F/G)  | Abilities       | Promotes To  |
|----------------|-------|-------|-----|-----|-------|-------------|-----------------|--------------|
| TRANSPORT_BOAT | 4     | 1     | 0   | 100 |  8    | 50 / 75     | TRANSPORT       | —            |
| FISHING_BOAT   | 3     | 1     | 50  | 50  |  6    | 100 / 125   | FISHING_NET     | —            |
| SAILING_SHIP   | 4     | 1     | 100 | 100 |  8    | 60 / 125    | —               | BATTLE_SHIP  |
| BATTLE_SHIP    | 3     | 2     | 150 | 150 |  6    | 125 / 200   | —               | —            |

Naval units may only traverse Ocean and River tiles, and must be trained at a Port.

### 17.3 Port Building & Naval Spawning Rules
- Available starting in the **Dark Age**.
- Does not require placement adjacency to a Town Center.
- **Placement restriction:** Must be placed on a land tile cardinally adjacent to at least one water tile (Ocean or River).
- **Spawning behavior:** Trained naval units spawn directly on the Port's land tile. While on this land tile, the naval unit is **completely immobile** and cannot initiate attacks, though it can be targeted by land units. It gains full mobility and follows standard naval rules once it moves onto an adjacent water tile. Moving onto water consumes the unit's move action for that turn.
- **Port repairs:** Naval units resting on a Port tile restore **20% HP per turn** (this increases to **50% HP** once the `IMPROVED_REPAIR` technology is researched).
- The Port's standard building defense boost (+20%) applies to any unit occupying the Port tile.

### 17.4 Fish Resource Tiles
- Fish tiles are static map features placed during map generation.
- A Fishing Boat parked on a Fish tile generates **150 food per turn**. Only one boat may occupy a Fish tile at a time.
- Fish income is included in the player's end-of-turn resource total and contributes to the unit cap calculation (§5.7).

### 17.5 Naval Technologies
The following technologies are only available in the catalog when the `NAVAL` flag is enabled:

| Technology      | Age     | Cost (F/G) | Effect                                              |
|-----------------|---------|------------|-----------------------------------------------------|
| WIDE_SAILS      | Dark    | 50 / 150   | Fishing Boats and Transport Boats +2 move           |
| IMPROVED_REPAIR | Feudal  | 95 / 280   | Naval units restore 50% HP (vs. 20%) at Port        |
| OPEN_PORTS      | Feudal  | 95 / 280   | Improves trade rate (−25 to give-amount; see §6.3)  |
| BOMBARDMENT     | Castle  | 150 / 450  | Battleships +50% ATK vs. buildings                  |
| GOOD_HUNTING    | Castle  | 150 / 450  | Naval unit training cost −15 food / −15 gold        |
---

## 18. Divergences from the Original Game
This section documents intentional mechanical divergences from the original *Age of Empires: The Age of Kings* (Nintendo DS, 2006). These are deliberate design decisions, not omissions or bugs. The architecture document (§27) contains the corresponding implementation notes.

**1. Unit merging**
- Original Behaviour: Not present in the original game.
- This Implementation: Two same-kind units owned by the same player, both below 100 HP and cardinally adjacent, may merge. The initiator is removed; the target gains HP (capped at 100). See §7.9.

**2. Merge `battles_entered` transfer**
- Original Behaviour: N/A (no merge mechanic).
- This Implementation: Surviving unit's `battles_entered` is the health-weighted average of both units. See §7.9.

**3. SPIES visibility**
- Original Behaviour: Reveals a static set of enemy TC complex tiles at the moment of research. New buildings constructed afterward are not revealed.
- This Implementation: Visibility is recomputed dynamically each turn. TC complexes and Towers built after research are revealed from the following turn onward. See §15.3.

**4. Monk conversion range**
- Original Behaviour: Point-blank (range 1, cardinal adjacency only).
- This Implementation: Manhattan distance ≤ 2. See §10.3.

**5. Monk conversion chance**
- Original Behaviour: Original percentages differ from those listed here.
- This Implementation: `CONVERT`: 20% base; `IMPROVED_CONVERT`: 30% base; FERVOR +5%; PRINTING +5%. See §10.3.

**6. Naval warfare**
- Original Behaviour: Not present in the original DS game.
- This Implementation: Full naval system (Transport Boats, Fishing Boats, Sailing Ships, Battle Ships, Ports, fish tiles) implemented as an opt-in experiment flag (`NAVAL`). See §17.

**7. Converted unit veterancy**
- Original Behaviour: Converted unit may lose ribbons and battle history.
- This Implementation: Conversion fully retains `battles_entered` and derived ribbons. See §10.3.

**8. Map size**
- Original Behaviour: Original DS maps up to 50×50.
- This Implementation: Supports maps up to 200×200.

**9. Replay branching**
- Original Behaviour: Not present.
- This Implementation: The replay viewer supports branching: the player may stop a replay at any turn and take control to explore a "what-if" session. Branches can be saved and resumed.

**10. Relic income**
- Original Behaviour: Relics produce 100 gold per turn.
- This Implementation: Relics produce 200 gold per turn to improve game balance and make them more desirable strategic objectives. See §6.1.

**11. Stat calculation rounding**
- Original Behaviour: Attack, defense, income, and other stat calculations are rounded to the nearest multiple of 5.
- This Implementation: All fractional stats are floored to the nearest integer with no rounding to 5. This affects terrain bonuses, technology upgrades, veterancy multipliers, and any derived stat calculations. See §16.3.