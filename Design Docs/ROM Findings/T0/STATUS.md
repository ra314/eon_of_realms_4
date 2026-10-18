# T0 status: AoK DS game-data dump

All six CSVs are generated from ROM data by `findings/T0/gen/py/gen.py`. Run it from the repo root: `python3 -I findings/T0/gen/py/gen.py`. Helpers in the same folder: `tree.py` (property-tree parser and sdbm names), `reg.py` (unit registry), `strs.py` (string-bank decoder), `dumpf.py` (dump one data file), `lit.py` (decomp with literal-pool values substituted), `keyrefs.py` (find code that references a hash), `brute_sdbm.py`. `gen/allstrings.txt` is the decoded language-0 string bank (`id<TAB>text`). The previous session's `scratchpad/py/gen.py` was copied here and extended. Values are raw stored values. No external sources were used.

**Location:** the six CSVs have since been moved to `Design Docs/` (`units.csv`, `heroes.csv`, `buildings.csv`, `terrain.csv`, `techs.csv`, `ages.csv`). `gen.py` still writes to `findings/T0` in the original workspace layout.

## Table status

| table | state |
|---|---|
| units.csv | COMPLETE. 101 non-building registry entries |
| heroes.csv | COMPLETE. 21 rows: 5 heroes × 4 per-age forms, plus Joan1_Tutorial |
| buildings.csv | COMPLETE. 15 buildings |
| terrain.csv | COMPLETE. 17 terrain types |
| techs.csv | COMPLETE. 64 research records. All names are resolved, including the 5 civ techs, Treadmill Crane and Mech. Guild |
| ages.csv | COMPLETE |

No CSV cell says UNKNOWN or UNRESOLVED. The open items (hashes without a name, consumers not traced) are listed under "Still unknown".

## ROM locations & encodings

| what | where | encoding |
|---|---|---|
| Unit/building registry | arm9 `0x021a373c`, 116 × 0x34, count at `0x0219e7b0` | +0 sdbm(name), +4 name ptr, +8 class hash (Building, ResourceBuilding, MarketBuilding, DefensiveBuilding, TownCenter, Castle, Church, Wonder, or a unit class), +0xc age mask (bit n = age n, 1=Dark … 4=Imperial), +0x10 civ mask (1 Mongol, 2 Saracen, 4 British, 8 Frank, 16 Japanese), +0x14 u16 food[4], +0x1c u16 gold[4] (per age, plain integers), +0x24 locked (set at runtime), +0x2c u16 game-file index, +0x30 prototype (runtime) |
| Game file → data file | `0x02193dcc`, 8-byte entries, word1 = data filename hash | |
| Per-unit/building stat files | 116 hashed property trees (magic c5e2ae01) | ints, or decimal strings in a few files. Keys are sdbm hashes |
| String ids | hash table `0x0219054c`: 0xe21 u32 hashes, index = string id (`Strings::InitHashTable` 0x02036f78, `Strings::IdFromHash` 0x02037bc8) | research ids, hero-power ids and descriptions are hashes. Their index here is the string-bank id, which gives the display name. This resolved every tech |
| Research DB | game file 0x72c = `2f724a3a`, loaded by `ResearchDB::Load` 0x020f7574 into the singleton at `*0x021c29c0` | age record (10 B): +0 id, +2 required_buildings (c82eaf3f), +4 required_technologies (c0aa4e2a), +6 food, +8 gold. Research record (0x28 B): +0 id, +0xc building, +0x10 age_available, +0x12 food, +0x14 gold, +0x1a+player done flag, +0x26 economy (ba9a6bfe, used only for AI scoring in FUN_020fa074/020fa2b8) |
| Tech tree (UI) | `0296276b`, `e95cb7a6` | leaf name → target id, building, age, prereq |
| Terrain | game file 0x733 = `6e8a9d4a`, `Map::LoadTerrainDefs` 0x020e4ba0 | 17 × 0x24: +8 move, +0xc range_mod, +0x10 def %, +0x14 sight bonus, +0x18 sight cost, +0x1c farms, +0x1d mines, +0x1e castles, +0x1f other buildings, +0x20 flag 0dce6960 |
| Civ tech table | `0x021b3a24` u32[5] / `0x021b39d0` u16[5] = string ids of Mongol, Saracen, British, Frank, Japanese Tech, indexed by civ index | |
| Footprint offsets | `0x021c2584`, filled by 0x0218fcf8 | (-1,0), (-1,-1), (0,-1) in Q8 tiles. Castle and Wonder are 2×2 |

Hash names found by sdbm brute force in this session (they fit the code that reads them, but could still be collisions): unlock_unit (a0b4eadf), half_unlock_unit (70b22f33), trade_rate (abbab5db), auto_sight (73581ded), mining (7ee888b0), required_technologies (c0aa4e2a), required_buildings (c82eaf3f), economy (ba9a6bfe), discount (2b5d6281), condition (2c9609db), tc (00741cef), ramming (b51cda73). Names from the previous session's brute force are also still unconfirmed: ammo_type, instant, description, mines_allowed, other_buildings_allowed, range_modifier.

## Key answers

**Base costs vs CONSCRIPTION / HUSBANDRY / TOURNAMENTS / MECH_GUILD.** The stored costs are BASE costs. `WorldObj::GetFoodCost` 0x020e0794 and `GetGoldCost` 0x020e052c compute: registry `cost[player_age-1]` − hero-power `discount` − player stat 11 (food) or 12 (gold). Player::CreatePaidUnit 0x020ffe48 uses these. The four techs are `unit_discount` effects with a flat **15 food / 15 gold** for every unit of category INF (Conscription), CAV (Husbandry), RGD (Archery Tournaments) and SIEGE (Mech.'s Guild). They are not percentages. All stored costs are multiples of 5 and are stored as plain integers (no /5 encoding). Registry and file costs agree in all 438 age slots where the file has a cost. C_* campaign units have no file costs, and their registry slots hold junk values.

**Per-civ cost tables.** At game start, when world+0x106 is set, each player is granted one hidden "civ tech" (age_available = 10). This is done by `GameSetup::ApplyStartResearch` 0x02106214 and 0x02106768, using the table at 0x021b3a24. The civ techs give flat discounts, and negative values are premiums: −20/−20 on 2–3 unit lines per civ, +10/+10 on others, building discounts of 30–100, +5% food or gold income, and Mongol research −15/−15. See techs.csv. **Data bug:** the Frank, Saracen and Mongol techs discount a type named `Stables` (sdbm 0x3dc6f098), but the registry type is `Stable` (0xc941b69b). The per-type override never matches, so those Stable discounts have no effect.

**Ages.** Dark→Feudal 3 techs, 500 food / 500 gold. Feudal→Castle 7 techs, 1000/1000. Castle→Imperial 11 techs, 1500/1500. `ResearchDB::CanAgeUp` 0x020f6188 counts only completed researches whose `age_available` equals the player's **current** age. It is a per-age count, not cumulative. There are 4 Dark, 13 Feudal and 20 Castle techs. The civ techs (age 10) never count. required_buildings is 0 for every age, so the building condition is inactive. Player age is stored at +0x4390 (1 = Dark).

**Heroes / Genghis.** The per-age stats are stored values, not computed. Promotion on age-up is done by `Unit::ShouldPromote` 0x020cf870 and `Unit::Promote` 0x020cf664: a unit promotes to `upgrade` when its own age_available bits contain (newAge−1) but not newAge. Genghis: Genghis1 140/245 → Genghis2 175/280 → Genghis3 210/315 → Genghis 245/350. **His stats keep rising** at Imperial, because Genghis3 has age 3 and upgrade Genghis. **Joan anomaly:** Joan2 and Joan3 have age_available 4, so the rule promotes Joan1 to Joan2 at Feudal, and Joan2 then never promotes. Joan stays at 250/400 from Feudal onward. Joan3 (300/450) and Joan (350/500) are unreachable by promotion. See column `active_in_ages_if_obtained_in_dark`. Heroes are not listed in any trainer (tech tree, building lists or market). Hero powers are decoded in heroes.csv: name, condition text, effect type, area and values. The area values come from `HeroPower::CollectTargets` 0x020d8300.

**Scout rough-terrain rule.** In `Unit::GetMoveCost` 0x01ffc70c, a unit with special bit 15 (Scout) on terrain ids **2–5 (Mountains, Hills, Forest, Swamp)** gets its cost **set to 2**. This replaces the cost; it is not a min() or cap. It is skipped on tiles in the map list at +0x2d8. Swamp then becomes impassable anyway, because Scout_Cavalry is unit_type 2 (CAV). Effective Scout costs: Mountains 2, Hills 2, Forest 2, Swamp impassable. **DESERT_HILLS (15), DESERT_MOUNTAIN (16) and FORD (9) are not included**: they keep 3, 4 and 3. Your assumption covers 7 terrains, but the ROM covers 4, and one of those is unreachable. Siege on Mountains, Desert Mountains or Ford is impassable unless a building is on the tile. C_Ship can only move on Ocean (cost 1).

**Buildings.** `Player::CanPlaceBuilding` 0x020fbb80 sets these rules:
- `is_town_building` = 1 means placement requires adjacency to an own completed Town Center. Orthogonal adjacency: Barracks, Stable, Archery Range, Blacksmith, Market, Church, Siege Workshop, University. Diagonal adjacency: Tower.
- Farm must be orthogonally adjacent to an own Mill.
- Mill needs a food resource tile (type 0/7). Mine needs a gold resource tile (type 1).
- TC must be ≥ 6 tiles from other TCs.
- Castle and Wonder are 2×2. Every other building is 1×1.
- Every non-TC building needs an own completed TC (`Villager::CanBuild` 0x020cbdfc).

`defense_boost_pct` is the `defence_bonus` key. Through `Combat::GetLocationDefBonus` 0x020ebf60 it replaces the terrain def% for a unit standing on the building. The **Market** trains nothing. Instead it offers 3 random hireable units per refresh (`Market::RefreshHireOffers` 0x020d4ae4): rand%100 < special_chance (0 / 25 / 25 per age) picks from the "special" list (the AoK-PC unique units Berserker, Woad Raider, Cho-Ku-Nu, Janissary, War Elephant, Templar and their elites), otherwise from the regular list. Units hired there cost +(50 − stat16) extra gold (`Building::GetHireGoldSurcharge` 0x020dc42c). Merchant Network adds 25 to stat16, so the surcharge drops to 25. The unique units are trainable **only** at the Market. The Castle trains the DS uniques (Samurai, Throwing Axeman, Longbowman, Mangudai, Mameluke).

**Tech effects.** The other effect classes are now decoded:
- unlock_unit (+2 points) and half_unlock_unit (+1). A unit with `locked`=1 needs ≥ 2 points (`ResearchDB::IsUnitLocked` 0x020f5ebc). Example: Bombard Cannon and Mons Meg need both Chemistry and Siege Engineers.
- income_upgrade adds percentage points to player stats 17–21: gold, food, mining (Mines only), Farm+Mill only (4e02ec61), relic. Income = base + base·pct/100 (0x020dcc40 / 0x020dcd68).
- trade_rate 25 → −64 Q8 on the food exchange rate at player+0x439c (Trading, Banking, Guilds). An owned Market gives another −0x40 (`Player::GetFoodExchangeRate` 0x020fb278).
- b462bc5d: type Research gives a research-cost discount (stats 13/14); type 75fe2156 lowers the Market hire surcharge (stats 15/16).
- auto_sight (Spies) reveals all enemy Town Centers.
- StatUpgrade stats keyed by an age apply only while the player is in that age (`Player::GetStatModifier` 0x020fc9a8).

**Unit flags** (decoded in `flags_decoded`):
- 16d6e53e → CombatUnit+0x104, can attack after moving (`CombatUnit::CanAttackNow` 0x020dee44). It is 0 for crossbows, gunpowder units and non-ram siege.
- 51a0c410 → Unit+0xfa, mounted. Set only on horse archers. UI/AI and battle-scene code (0x020b9170, 0x0203df88) treat it like CAV, but combat specials and move rules use unit_type only. So Anti-Cavalry and the Swamp ban do **not** hit horse archers.
- 46c8b10f → +0xca, unconvertible.
- locked → +0xcb.
- 77ee9a9c → +0xe8, graphics donor unit for the battle scene (0x0203ac4c).
- cc149044 → +0xec, battle-scene figure count.
- `is_horse` = unit_type==CAV or mounted flag. This is the same test the UI and battle-scene code uses.
- ammo_type enum: arrow 1, bolt 2, axe 3, javelin 4, cannonball 5, ecec4bb8 6 (Onager/Trebuchet/War Wolf), af07c16f 7 (Bombard/Mons Meg), spear and 04884208 both 8, ramming 9.

## Other data observations
- Treadmill Crane: the research record `0227fd80` ("Treadmill Crane", University, Imperial) is real, but the tech-tree leaf `Treadmill_Crane` targets `ac8e7133`, which is not a research id. Whether the UI can start it is not verified.
- The Bombard_Cannon tech-tree leaf targets Onager with prereq Chemistry. It is listed in techs.csv `unlocks` as `tree-prereq-of`.
- Scout Cavalry is Feudal at the Stable in the tech tree, but its file lists age_available 1–4.
- Market regular lists include Scout_Cavalry in all three ages.

## Still unknown (7 items, none blocks a CSV column)
1. Names and exact behaviour of ammo enum 6 (ecec4bb8), 7 (af07c16f) and the second value mapped to 8 (04884208).
2. The consumer of terrain flag 0dce6960 (+0x20). It is false on all 17 terrains. The terrain `specials` key (raw values in `specials_ui_raw`) is never read by any code: LoadTerrainDefs ignores it, and the only reference to that hash is in Unit::LoadProps.
3. Initial value of the player food-exchange rate (+0x439c). The player initializer that sets it was not found.
4. Hero-power hashes without names: effect_type 7cfd4349 (Saladin "Benefactor", +100 gold) and conditions 7512a3d0 / 4e045a7d. Their meaning is given only by the description strings, which are included in the CSV.
5. Names of hashes 4e02ec61 (income type, Farm/Mill only), b462bc5d (effect class) and 75fe2156 (Market hire type). Their behaviour is decoded.
6. The exact visual meaning of cc149044 and 77ee9a9c. They are graphics-only (battle scene); confidence medium.
7. Whether the Treadmill Crane tree leaf (ac8e7133) is a dead button (see above).

Functions identified this session are logged in `notes/functions.md` (0x020f5xxx–0x020f8xxx research DB/effects, placement, income, market, promotion, strings). `scripts/run_export.sh` was **not** re-run, because files outside findings/T0 were not to be touched, so `decomp/` does not show the new names yet.
