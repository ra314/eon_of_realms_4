# T0 notes

# T0 status: AoK DS game-data dump

All six CSVs are generated from ROM data by `findings/T0/gen/py/gen.py`. Run it from the repo root: `python3 -I findings/T0/gen/py/gen.py`. Helpers in the same folder: `tree.py` (property-tree parser and sdbm names), `reg.py` (unit registry), `strs.py` (string-bank decoder), `dumpf.py` (dump one data file), `lit.py` (decomp with literal-pool values substituted), `keyrefs.py` (find code that references a hash), `brute_sdbm.py`. `gen/allstrings.txt` is the decoded language-0 string bank (`id<TAB>text`). The previous session's `scratchpad/py/gen.py` was copied here and extended. Values are raw stored values. No external sources were used.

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

## T0/units.csv

```csv
rom_id,rom_name,our_name,speed_move_points,range_max,range_min,atk,def,sight,cost_food,cost_gold,age,trained_at,promotes_to,unit_type,civ_mask,civs,abilities_raw,abilities_decoded,ammo_type,flag_16d6e53e,flag_46c8b10f_unconvertible,flag_51a0c410,flag_locked,base_unit_77ee9a9c,cc149044,registry_age_mask,file_costs_per_age,prereq_research,data_file,display_name,is_horse,flags_decoded,unlocked_by,market_hire
0,Arbalest,ARBALESTERS,7,3,,250,225,7,180,75,4,Archery_Range,,1(RGD),0,,67108864,26:No Move & Attack,arrow,0,,,,,,4,None:180/75,,26a52b89,Arbalest,0,16d6e53e=0 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44),,4:regular
1,Archer,ARCHERS,7,3,,150,100,7,105,45,2|3,Archery_Range,Elite_Archer,1(RGD),0,,0,,arrow,1,,,,,,2|3,2:105/45;3:105/45,,db2165e2,Archer,0,16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44),,2:regular|3:regular
4,Battering_Ram,BATTERING_RAMS,7,1,,400,325,7,50,155,3|4,Siege_Workshop,,3(SIEGE),0,,2050,11:No Counter|1:Buildings Only,ramming,1,,,,Militia,1,3|4,3:50/155;4:50/155,,0743ce34,Battering Ram,0,"16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; 77ee9a9c=Militia -> Unit+0xe8 graphics donor (battle-scene sprite set, FUN_0203ac4c) ; cc149044=1 -> Unit+0xec battle-scene figure count (FUN_0203c170/0203c9d8)",,3:regular
5,Berserker,VIKING_BERSERKERS,7,1,,200,200,7,170,55,3,,Elite_Berserker,0(INF),0,,512,9:Frenzy,,1,1,,,,,3,None:170/55,,d37e2126,Viking Berserker,0,16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; 46c8b10f=1 -> WorldObj+0xca unconvertible (Monk::CanConvert requires 0),,3:special
7,Bombard_Cannon,BOMBARD_CANNONS,7,3,,325,325,7,85,250,4,Siege_Workshop,,3(SIEGE),0,,67110912,11:No Counter|26:No Move & Attack,af07c16f,0,,,1,Man_At_Arms,3,4,None:85/250,,3f92680a,Bombard Cannon,0,"16d6e53e=0 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; locked=1 -> WorldObj+0xcb; needs 2 unlock points from research ; 77ee9a9c=Man_At_Arms -> Unit+0xe8 graphics donor (battle-scene sprite set, FUN_0203ac4c) ; cc149044=3 -> Unit+0xec battle-scene figure count (FUN_0203c170/0203c9d8)",Siege_Engineers(+1)|Chemistry(+1),4:regular
8,Camel,CAMELS,10,1,,200,200,7,200,50,3,Stable,Heavy_Camel,2(CAV),0,,16388,14:Scares Horses|2:Desert Charge,,1,,,,,,3,None:200/50,,9be8b4f5,,1,16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44),,3:regular
10,Cavalier,CAVALIERS,10,1,,250,250,7,260,65,4,Stable,,2(CAV),0,,1024,10:Plains Charge,,1,,,,,,4,None:260/65,,e5e382f2,,1,16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44),,4:regular
11,Celtic_Woad_Raider,CELTIC_WOAD_RAIDERS,9,1,,200,200,7,200,65,3,,Elite_Woad_Raider,0(INF),0,,8,3:Causes Fear,,1,1,,,,,3,None:200/65,,cff2557f,Celtic Woad Raider,0,16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; 46c8b10f=1 -> WorldObj+0xca unconvertible (Monk::CanConvert requires 0),,3:special
12,Champion,CHAMPIONS,7,1,,300,300,7,250,85,4,Barracks,,0(INF),0,,0,,,1,,,1,,,4,None:250/85,Arena,677931c8,,0,16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; locked=1 -> WorldObj+0xcb; needs 2 unlock points from research,Arena(+2),4:regular
13,Chinese_Cho_Ku_Nu,CHINESE_CHU_KO_NU,7,3,,150,150,7,125,55,3,,Elite_Cho_Ku_Nu,1(RGD),0,,67112960,12:Rapid Fire|26:No Move & Attack,arrow,0,1,,,,,3,None:125/55,,d21d7cd4,Chinese Cho Ku Nu,0,16d6e53e=0 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; 46c8b10f=1 -> WorldObj+0xca unconvertible (Monk::CanConvert requires 0),,3:special
15,Crossbowman,CROSSBOWMEN,7,3,,200,175,7,125,50,3,Archery_Range,Arbalest,1(RGD),0,,67108864,26:No Move & Attack,arrow,0,,,,,,3,None:125/50,,7a53b0af,,0,16d6e53e=0 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44),,3:regular
16,C_Bertrand,,10,1,,300,300,7,0|14040|63352|24592,0|14032|8|376,,,,2(CAV),0,,1024,10:Plains Charge,,1,1,,,,,,,,b87e8ba5,,1,16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; 46c8b10f=1 -> WorldObj+0xca unconvertible (Monk::CanConvert requires 0),,
17,C_Dauphin,,7,1,,25,100,7,900,900,,,,0(INF),0,,0,,,1,1,,,,,,None:900/900,,eee3a238,,0,16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; 46c8b10f=1 -> WorldObj+0xca unconvertible (Monk::CanConvert requires 0),,
18,C_EarlTalbot,,7,1,,300,300,7,400,200,,,,0(INF),0,,0,,,1,1,,,,,,None:400/200,,a79f1d19,,0,16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; 46c8b10f=1 -> WorldObj+0xca unconvertible (Monk::CanConvert requires 0),,
19,C_EmperorsGuard,,9,1,,300,300,7,250,150,4,,,0(INF),16,Japanese,0,,,1,1,,,,,4,None:250/150,,d279464d,,0,16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; 46c8b10f=1 -> WorldObj+0xca unconvertible (Monk::CanConvert requires 0),,
20,C_Isaac,,7,1,,300,300,7,400,300,,,,0(INF),0,,0,,,1,1,,,,,,None:400/300,,bc072c9c,,0,16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; 46c8b10f=1 -> WorldObj+0xca unconvertible (Monk::CanConvert requires 0),,
21,C_Jean,,10,1,,300,300,7,0|43031|63352|0,0|60952|8|65535,,,,2(CAV),0,,1024,10:Plains Charge,,1,1,,,,,,,,1d7de003,,1,16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; 46c8b10f=1 -> WorldObj+0xca unconvertible (Monk::CanConvert requires 0),,
22,C_KublaiKhan,,10,2,,210,315,7,500,500,,,,1(RGD),0,,256,8:First Strike,,1,1,1,,Heavy_Horse_Archer,,,None:500/500,,82dee7e1,,1,"16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; 51a0c410=1 -> Unit+0xfa mounted flag (treated like CAV by FUN_020b9170/0203df88; NOT used by combat specials or GetMoveCost) ; 46c8b10f=1 -> WorldObj+0xca unconvertible (Monk::CanConvert requires 0) ; 77ee9a9c=Heavy_Horse_Archer -> Unit+0xe8 graphics donor (battle-scene sprite set, FUN_0203ac4c)",,
23,C_MongolChieftain,,0,2,,150,150,7,180,60,,,,1(RGD),0,,256,8:First Strike,arrow,1,0,1,,,,,None:180/60,,a6045d22,,1,16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; 51a0c410=1 -> Unit+0xfa mounted flag (treated like CAV by FUN_020b9170/0203df88; NOT used by combat specials or GetMoveCost) ; 46c8b10f=0 -> WorldObj+0xca unconvertible (Monk::CanConvert requires 0),,
24,C_Reynald,,10,1,,250,250,7,250,60,,,,2(CAV),0,,1049600,20:Zeal|10:Plains Charge,,1,1,,,,,,None:250/60,,16fa64f4,,1,16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; 46c8b10f=1 -> WorldObj+0xca unconvertible (Monk::CanConvert requires 0),,
25,C_Ship,,20,1,,100,100,7,0|43031|63352|0,0|60952|8|65535,,,,0(INF),0,,0,,,1,1,,,,,,,,94d9b337,,0,16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; 46c8b10f=1 -> WorldObj+0xca unconvertible (Monk::CanConvert requires 0),,
26,C_Takezaki,,9,1,,300,300,7,500,500,,,,0(INF),0,,8192,13:Seasoned Veteran,,1,1,,,Elite_Samurai,,,None:500/500,,fbd07a87,,0,"16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; 46c8b10f=1 -> WorldObj+0xca unconvertible (Monk::CanConvert requires 0) ; 77ee9a9c=Elite_Samurai -> Unit+0xe8 graphics donor (battle-scene sprite set, FUN_0203ac4c)",,
27,C_TradeCart,,5,1,,25,100,7,0|43031|63352|0,0|60952|8|65535,,,,0(INF),0,,0,,,1,1,,,Villager,,,,,226354e7,,0,"16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; 46c8b10f=1 -> WorldObj+0xca unconvertible (Monk::CanConvert requires 0) ; 77ee9a9c=Villager -> Unit+0xe8 graphics donor (battle-scene sprite set, FUN_0203ac4c)",,
28,C_Yoshinaka,,9,1,,300,300,7,300,90,,,,0(INF),0,,0,,,1,1,,,Samurai,,,None:300/90,,9e3a8f2a,,0,"16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; 46c8b10f=1 -> WorldObj+0xca unconvertible (Monk::CanConvert requires 0) ; 77ee9a9c=Samurai -> Unit+0xe8 graphics donor (battle-scene sprite set, FUN_0203ac4c)",,
29,Elite_Archer,ELITE_ARCHERS,7,3,,200,200,7,205,90,4,Archery_Range,,1(RGD),0,,0,,arrow,1,,,,,,4,None:205/90,,b410982e,,0,16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44),,4:regular
30,Elite_Berserker,ELITE_VIKING_BERSERKERS,7,1,,250,250,7,235,80,4,,,0(INF),0,,512,9:Frenzy,,1,1,,,,,4,None:235/80,,029a67da,,0,16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; 46c8b10f=1 -> WorldObj+0xca unconvertible (Monk::CanConvert requires 0),,4:special
31,Elite_Cho_Ku_Nu,ELITE_CHINESE_CHU_KO_NU,7,3,,200,200,7,180,75,4,,,1(RGD),0,,67112960,12:Rapid Fire|26:No Move & Attack,arrow,0,1,,,,,4,None:180/75,,4d048b1a,,0,16d6e53e=0 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; 46c8b10f=1 -> WorldObj+0xca unconvertible (Monk::CanConvert requires 0),,4:special
32,Elite_Janissary,ELITE_TURKISH_JANISSARIES,7,3,,300,225,7,205,90,4,,,1(RGD),0,,67108864,26:No Move & Attack,cannonball,0,1,,,,,4,None:205/90,,772a8669,,0,16d6e53e=0 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; 46c8b10f=1 -> WorldObj+0xca unconvertible (Monk::CanConvert requires 0),,4:special
33,Elite_Knight_Templar,ELITE_KNIGHTS_TEMPLAR,10,1,,250,250,7,300,75,4,,,2(CAV),0,,1049600,20:Zeal|10:Plains Charge,,1,1,,,,,4,None:300/75,,a9d00842,,1,16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; 46c8b10f=1 -> WorldObj+0xca unconvertible (Monk::CanConvert requires 0),,4:special
34,Elite_Light_Cavalry,,12,1,,150,150,7,195,50,4,,,2(CAV),0,,1024,10:Plains Charge,,1,,,,,,4,None:195/50,,ed51e5d4,Elite Light Cavalry,1,16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44),,
35,Elite_Longbowman,ELITE_LONGBOWMEN,7,3,,275,200,7,260,110,4,Castle,,1(RGD),4,British,262144,18:Volley,arrow,1,1,,,,,4,None:260/110,,5c110dd7,Elite Longbowman,0,16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; 46c8b10f=1 -> WorldObj+0xca unconvertible (Monk::CanConvert requires 0),,
36,Elite_Mameluke,ELITE_MAMELUKES,10,1,,300,250,7,310,75,4,Castle,,2(CAV),2,Saracen,16388,14:Scares Horses|2:Desert Charge,,1,1,,,,,4,None:310/75,,ab40d0fa,Elite Mameluke,1,16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; 46c8b10f=1 -> WorldObj+0xca unconvertible (Monk::CanConvert requires 0),,
37,Elite_Mangudai,ELITE_MANGUDAI,10,2,,200,200,7,265,110,4,Castle,,1(RGD),1,Mongol,256,8:First Strike,arrow,1,1,1,,,,4,None:265/110,,b78627ef,Elite Mangudai,1,16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; 51a0c410=1 -> Unit+0xfa mounted flag (treated like CAV by FUN_020b9170/0203df88; NOT used by combat specials or GetMoveCost) ; 46c8b10f=1 -> WorldObj+0xca unconvertible (Monk::CanConvert requires 0),,
38,Elite_Monk,ELITE_MONKS,9,1,,50,200,7,75,220,4,Church,,0(INF),0,,50331648,24:Improved Heal|25:Improved Convert,,1,1,,,,,4,None:75/220,,6f10110a,Elite Monk,0,16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; 46c8b10f=1 -> WorldObj+0xca unconvertible (Monk::CanConvert requires 0),,
39,Elite_Pikeman,ELITE_PIKEMEN,7,1,,200,250,7,230,75,4,Barracks,,0(INF),0,,16,4:Anti-Cavalry,,1,,,,,,4,None:230/75,,24bd99fa,,0,16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44),,4:regular
40,Elite_Samurai,ELITE_SAMURAI,9,1,,300,300,7,295,100,4,Castle,,0(INF),16,Japanese,8192,13:Seasoned Veteran,,1,1,,,,,4,None:295/100,,805955f7,Elite Samurai,0,16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; 46c8b10f=1 -> WorldObj+0xca unconvertible (Monk::CanConvert requires 0),,
41,Elite_Skirmisher,ELITE_SKIRMISHERS,7,2,,150,150,7,125,50,3,Archery_Range,Expert_Skirmisher,1(RGD),0,,65536,16:Skirmish,javelin,1,,,,,,3,None:125/50,,cbddfd8a,Elite Skirmisher,0,16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44),,3:regular
42,Elite_Throwing_Axeman,ELITE_THROWING_AXEMEN,7,1,,275,300,7,295,95,4,Castle,,0(INF),8,Frank,589824,16:Skirmish|19:Woodsman,axe,1,1,,,,,4,None:295/95,,a6229ee2,Elite Throwing Axeman,0,16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; 46c8b10f=1 -> WorldObj+0xca unconvertible (Monk::CanConvert requires 0),,
43,Elite_War_Elephant,ELITE_PERSIAN_WAR_ELEPHANTS,7,1,,250,300,7,290,75,4,,,2(CAV),0,,8,3:Causes Fear,,1,1,,,Man_At_Arms,2,4,None:290/75,,e2a44773,,1,"16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; 46c8b10f=1 -> WorldObj+0xca unconvertible (Monk::CanConvert requires 0) ; 77ee9a9c=Man_At_Arms -> Unit+0xe8 graphics donor (battle-scene sprite set, FUN_0203ac4c) ; cc149044=2 -> Unit+0xec battle-scene figure count (FUN_0203c170/0203c9d8)",,4:special
44,Elite_Woad_Raider,ELITE_CELTIC_WOAD_RAIDERS,9,1,,250,250,7,275,90,4,,,0(INF),0,,8,3:Causes Fear,,1,1,,,,,4,None:275/90,,2c56564e,,0,16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; 46c8b10f=1 -> WorldObj+0xca unconvertible (Monk::CanConvert requires 0),,4:special
45,Expert_Skirmisher,EXPERT_SKIRMISHERS,7,2,,190,190,7,160,70,4,Archery_Range,,1(RGD),0,,65536,16:Skirmish,javelin,1,,,,,,4,None:160/70,,bbd19c53,,0,16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44),,4:regular
47,Genghis,GENGHIS_KHAN,10,2,,245,350,7,1000,1000,4,,,1(RGD),1,Mongol,134217984,8:First Strike|27:Hero Powers,arrow,1,1,1,,Heavy_Horse_Archer,,4,4:1000/1000,,c474d0ba,,1,"16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; 51a0c410=1 -> Unit+0xfa mounted flag (treated like CAV by FUN_020b9170/0203df88; NOT used by combat specials or GetMoveCost) ; 46c8b10f=1 -> WorldObj+0xca unconvertible (Monk::CanConvert requires 0) ; 77ee9a9c=Heavy_Horse_Archer -> Unit+0xe8 graphics donor (battle-scene sprite set, FUN_0203ac4c)",,
48,Genghis1,GENGHIS_KHAN,10,2,,140,245,7,500,500,1,,Genghis2,1(RGD),1,Mongol,134217984,8:First Strike|27:Hero Powers,arrow,1,1,1,,Heavy_Horse_Archer,,1,1:500/500,,87bbd135,,1,"16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; 51a0c410=1 -> Unit+0xfa mounted flag (treated like CAV by FUN_020b9170/0203df88; NOT used by combat specials or GetMoveCost) ; 46c8b10f=1 -> WorldObj+0xca unconvertible (Monk::CanConvert requires 0) ; 77ee9a9c=Heavy_Horse_Archer -> Unit+0xe8 graphics donor (battle-scene sprite set, FUN_0203ac4c)",,
49,Genghis2,GENGHIS_KHAN,10,2,,175,280,7,500,500,2,,Genghis3,1(RGD),1,Mongol,134217984,8:First Strike|27:Hero Powers,arrow,1,1,1,,Heavy_Horse_Archer,,2,2:500/500,,cba83036,,1,"16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; 51a0c410=1 -> Unit+0xfa mounted flag (treated like CAV by FUN_020b9170/0203df88; NOT used by combat specials or GetMoveCost) ; 46c8b10f=1 -> WorldObj+0xca unconvertible (Monk::CanConvert requires 0) ; 77ee9a9c=Heavy_Horse_Archer -> Unit+0xe8 graphics donor (battle-scene sprite set, FUN_0203ac4c)",,
50,Genghis3,GENGHIS_KHAN,10,2,,210,315,7,750,750,3,,Genghis,1(RGD),1,Mongol,134217984,8:First Strike|27:Hero Powers,arrow,1,1,1,,Heavy_Horse_Archer,,3,3:750/750,,0f948f37,,1,"16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; 51a0c410=1 -> Unit+0xfa mounted flag (treated like CAV by FUN_020b9170/0203df88; NOT used by combat specials or GetMoveCost) ; 46c8b10f=1 -> WorldObj+0xca unconvertible (Monk::CanConvert requires 0) ; 77ee9a9c=Heavy_Horse_Archer -> Unit+0xe8 graphics donor (battle-scene sprite set, FUN_0203ac4c)",,
51,Hand_Cannoneer,HAND_CANNONEERS,7,3,,300,225,7,205,90,4,Archery_Range,,1(RGD),0,,67108864,26:No Move & Attack,cannonball,0,,,1,,,4,None:205/90,Chemistry,c8ede8c4,Hand Cannoneer,0,16d6e53e=0 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; locked=1 -> WorldObj+0xcb; needs 2 unlock points from research,Chemistry(+2),4:regular
52,Heavy_Camel,HEAVY_CAMELS,10,1,,250,250,7,275,70,4,Stable,,2(CAV),0,,16388,14:Scares Horses|2:Desert Charge,,1,,,,,,4,None:275/70,,714889fd,Heavy Camel,1,16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44),,4:regular
53,Heavy_Horse_Archer,HEAVY_HORSE_ARCHERS,10,2,,200,200,7,180,75,4,Archery_Range,,1(RGD),0,,0,,arrow,1,,1,,,,4,None:180/75,,3ba0921c,Heavy Horse Archer,1,16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; 51a0c410=1 -> Unit+0xfa mounted flag (treated like CAV by FUN_020b9170/0203df88; NOT used by combat specials or GetMoveCost),,4:regular
54,Heavy_Scorpion,HEAVY_SCORPIONS,7,3,,400,300,7,95,265,4,Siege_Workshop,,3(SIEGE),0,,67110913,0:Units Only|11:No Counter|26:No Move & Attack,spear,0,,,1,Man_At_Arms,2,4,None:95/265,Siege Engineers,0c3c20a2,Heavy Scorpion,0,"16d6e53e=0 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; locked=1 -> WorldObj+0xcb; needs 2 unlock points from research ; 77ee9a9c=Man_At_Arms -> Unit+0xe8 graphics donor (battle-scene sprite set, FUN_0203ac4c) ; cc149044=2 -> Unit+0xec battle-scene figure count (FUN_0203c170/0203c9d8)",Siege_Engineers(+2),4:regular
55,Horse_Archer,HORSE_ARCHERS,10,2,,150,150,7,125,50,3,Archery_Range,Heavy_Horse_Archer,1(RGD),0,,0,,arrow,1,,1,,,,3,None:125/50,,894e1924,Horse Archer,1,16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; 51a0c410=1 -> Unit+0xfa mounted flag (treated like CAV by FUN_020b9170/0203df88; NOT used by combat specials or GetMoveCost),,3:regular
56,Joan,JOAN_OF_ARC,7,1,,350,500,7,1000,1000,4,,,0(INF),8,Frank,134217728,27:Hero Powers,,1,1,,,Champion,,4,4:1000/1000,,90109051,,0,"16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; 46c8b10f=1 -> WorldObj+0xca unconvertible (Monk::CanConvert requires 0) ; 77ee9a9c=Champion -> Unit+0xe8 graphics donor (battle-scene sprite set, FUN_0203ac4c)",,
57,Joan1,JOAN_OF_ARC,7,1,,200,350,7,500,500,1,,Joan2,0(INF),8,Frank,134217728,27:Hero Powers,,1,1,,,Champion,,1,1:500/500,,62a6f75e,,0,"16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; 46c8b10f=1 -> WorldObj+0xca unconvertible (Monk::CanConvert requires 0) ; 77ee9a9c=Champion -> Unit+0xe8 graphics donor (battle-scene sprite set, FUN_0203ac4c)",,
58,Joan1_Tutorial,,7,1,,200,350,7,250,250,1,,Joan2,0(INF),8,Frank,134217728,27:Hero Powers,,1,1,,,Champion,,1,1:250/250,,288c9e7d,,0,"16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; 46c8b10f=1 -> WorldObj+0xca unconvertible (Monk::CanConvert requires 0) ; 77ee9a9c=Champion -> Unit+0xe8 graphics donor (battle-scene sprite set, FUN_0203ac4c)",,
59,Joan2,JOAN_OF_ARC,7,1,,250,400,7,500,500,4,,Joan3,0(INF),8,Frank,134217728,27:Hero Powers,,1,1,,,Champion,,4,4:500/500,,a693565f,,0,"16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; 46c8b10f=1 -> WorldObj+0xca unconvertible (Monk::CanConvert requires 0) ; 77ee9a9c=Champion -> Unit+0xe8 graphics donor (battle-scene sprite set, FUN_0203ac4c)",,
60,Joan3,JOAN_OF_ARC,7,1,,300,450,7,750,750,4,,Joan,0(INF),8,Frank,134217728,27:Hero Powers,,1,1,,,Champion,,4,4:750/750,,ea7fb560,,0,"16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; 46c8b10f=1 -> WorldObj+0xca unconvertible (Monk::CanConvert requires 0) ; 77ee9a9c=Champion -> Unit+0xe8 graphics donor (battle-scene sprite set, FUN_0203ac4c)",,
61,Knight,KNIGHTS,10,1,,200,200,7,190,45,3,Stable,Cavalier,2(CAV),0,,1024,10:Plains Charge,,1,,,,,,3,None:190/45,,42bb220c,,1,16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44),,3:regular
62,Knight_Templar,KNIGHTS_TEMPLAR,10,1,,200,200,7,215,55,3,,Elite_Knight_Templar,2(CAV),0,,1049600,20:Zeal|10:Plains Charge,,1,1,,,,,3,None:215/55,,bc206df6,Knight Templar,1,16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; 46c8b10f=1 -> WorldObj+0xca unconvertible (Monk::CanConvert requires 0),,3:special
63,Light_Cavalry,LIGHT_CAVALRY,10,1,,150,150,7,140,35,2,Stable,Knight,2(CAV),0,,1024,10:Plains Charge,,1,,,,,,2,2:140/35,,f608d320,Light Cavalry,1,16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44),,2:regular
64,Longbowman,LONGBOWMEN,7,3,,225,150,7,185,80,3,Castle,Elite_Longbowman,1(RGD),4,British,262144,18:Volley,arrow,1,1,,,,,3,None:185/80,,7d67a78b,,0,16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; 46c8b10f=1 -> WorldObj+0xca unconvertible (Monk::CanConvert requires 0),,
65,Longswordsman,LONGSWORDSMEN,7,1,,200,200,7,130,45,3,Barracks|Castle,Two_Handed_Swordsman,0(INF),0,,0,,,1,,,,,,3,None:130/45,,2052d2a7,,0,16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44),,3:regular
66,Mameluke,MAMELUKES,10,1,,250,200,7,225,55,3,Castle,Elite_Mameluke,2(CAV),2,Saracen,16388,14:Scares Horses|2:Desert Charge,,1,1,,,,,3,None:225/55,,955e04ae,,1,16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; 46c8b10f=1 -> WorldObj+0xca unconvertible (Monk::CanConvert requires 0),,
67,Mangudai,MANGUDAI,10,2,,150,150,7,190,80,3,Castle,Elite_Mangudai,1(RGD),1,Mongol,256,8:First Strike,arrow,1,1,1,,,,3,None:190/80,,a1a35ba3,,1,16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; 51a0c410=1 -> Unit+0xfa mounted flag (treated like CAV by FUN_020b9170/0203df88; NOT used by combat specials or GetMoveCost) ; 46c8b10f=1 -> WorldObj+0xca unconvertible (Monk::CanConvert requires 0),,
68,Man_At_Arms,MEN_AT_ARMS,7,1,,150,150,7,95,30,2,Barracks,Longswordsman,0(INF),0,,0,,,1,,,,,,2,None:95/30,,cdb1a3fd,Man-At-Arms,0,16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44),,2:regular
70,Militia,MILITIA,7,1,,100,100,7,75,25,1,Barracks,Man_At_Arms,0(INF),0,,0,,,1,,,,,,1,None:75/25,,d4b91232,,0,16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44),,
72,Minamoto,MINAMOTO_YOSHITSUNE,7,1,,280,450,7,1000,1000,4,,,0(INF),16,Japanese,16,4:Anti-Cavalry,,1,1,,,Elite_Pikeman,,4,4:1000/1000,,3bef76eb,,0,"16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; 46c8b10f=1 -> WorldObj+0xca unconvertible (Monk::CanConvert requires 0) ; 77ee9a9c=Elite_Pikeman -> Unit+0xe8 graphics donor (battle-scene sprite set, FUN_0203ac4c)",,
73,Minamoto1,MINAMOTO_YOSHITSUNE,7,1,,160,315,7,500,500,1,,Minamoto2,0(INF),16,Japanese,16,4:Anti-Cavalry,,1,1,,,Elite_Pikeman,,1,1:500/500,,951bb744,,0,"16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; 46c8b10f=1 -> WorldObj+0xca unconvertible (Monk::CanConvert requires 0) ; 77ee9a9c=Elite_Pikeman -> Unit+0xe8 graphics donor (battle-scene sprite set, FUN_0203ac4c)",,
74,Minamoto2,MINAMOTO_YOSHITSUNE,7,1,,200,360,7,500,500,2,,Minamoto3,0(INF),16,Japanese,16,4:Anti-Cavalry,,1,1,,,Elite_Pikeman,,2,2:500/500,,d9081645,,0,"16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; 46c8b10f=1 -> WorldObj+0xca unconvertible (Monk::CanConvert requires 0) ; 77ee9a9c=Elite_Pikeman -> Unit+0xe8 graphics donor (battle-scene sprite set, FUN_0203ac4c)",,
75,Minamoto3,MINAMOTO_YOSHITSUNE,7,1,,240,405,7,750,750,3,,Minamoto,0(INF),16,Japanese,16,4:Anti-Cavalry,,1,1,,,Elite_Pikeman,,3,3:750/750,,1cf47546,,0,"16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; 46c8b10f=1 -> WorldObj+0xca unconvertible (Monk::CanConvert requires 0) ; 77ee9a9c=Elite_Pikeman -> Unit+0xe8 graphics donor (battle-scene sprite set, FUN_0203ac4c)",,
77,Monk,MONKS,9,1,,50,150,7,50,155,3,Church,Elite_Monk,0(INF),0,,6291456,22:Heal|21:Convert,,1,1,,,,,3,None:50/155,,cdc178be,,0,16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; 46c8b10f=1 -> WorldObj+0xca unconvertible (Monk::CanConvert requires 0),,
78,Onager,ONAGERS,7,3,,275,275,7,60,180,3|4,Siege_Workshop,,3(SIEGE),0,,67110912,11:No Counter|26:No Move & Attack,ecec4bb8,0,,,,Militia,2,3|4,3:60/180;4:60/180,Chemistry,252abb51,,0,"16d6e53e=0 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; 77ee9a9c=Militia -> Unit+0xe8 graphics donor (battle-scene sprite set, FUN_0203ac4c) ; cc149044=2 -> Unit+0xec battle-scene figure count (FUN_0203c170/0203c9d8)",,3:regular
79,Paladin,PALADINS,10,1,,300,300,7,330,80,4,Stable,,2(CAV),0,,1024,10:Plains Charge,,1,,,1,,,4,None:330/80,Chemistry,7591c5c2,,1,16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; locked=1 -> WorldObj+0xcb; needs 2 unlock points from research,Squires(+2),4:regular
80,Persian_War_Elephant,PERSIAN_WAR_ELEPHANTS,7,1,,200,250,7,210,55,3,,Elite_War_Elephant,2(CAV),0,,8,3:Causes Fear,,1,1,,,Militia,2,3,None:210/55,,a530bcc6,Persian War Elephant,1,"16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; 46c8b10f=1 -> WorldObj+0xca unconvertible (Monk::CanConvert requires 0) ; 77ee9a9c=Militia -> Unit+0xe8 graphics donor (battle-scene sprite set, FUN_0203ac4c) ; cc149044=2 -> Unit+0xec battle-scene figure count (FUN_0203c170/0203c9d8)",,3:special
81,Pikeman,PIKEMEN,7,1,,150,200,7,160,55,3,Barracks,Elite_Pikeman,0(INF),0,,16,4:Anti-Cavalry,,1,,,,,,3,None:160/55,,8f943946,,0,16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44),,3:regular
82,Richard,RICHARD_THE_LIONHEART,10,1,,350,400,7,1000,1000,4,,,2(CAV),4,British,134218752,10:Plains Charge|27:Hero Powers,,1,1,,,Knight_Templar,,4,4:1000/1000,,74e08a96,,1,"16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; 46c8b10f=1 -> WorldObj+0xca unconvertible (Monk::CanConvert requires 0) ; 77ee9a9c=Knight_Templar -> Unit+0xe8 graphics donor (battle-scene sprite set, FUN_0203ac4c)",,
83,Richard1,RICHARD_THE_LIONHEART,10,1,,200,280,7,500,500,1,,Richard2,2(CAV),4,British,134218752,10:Plains Charge|27:Hero Powers,,1,1,,,Knight_Templar,,1,1:500/500,,ac1a8e59,,1,"16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; 46c8b10f=1 -> WorldObj+0xca unconvertible (Monk::CanConvert requires 0) ; 77ee9a9c=Knight_Templar -> Unit+0xe8 graphics donor (battle-scene sprite set, FUN_0203ac4c)",,
84,Richard2,RICHARD_THE_LIONHEART,10,1,,250,320,7,500,500,2,,Richard3,2(CAV),4,British,134218752,10:Plains Charge|27:Hero Powers,,1,1,,,Knight_Templar,,2,2:500/500,,f006ed5a,,1,"16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; 46c8b10f=1 -> WorldObj+0xca unconvertible (Monk::CanConvert requires 0) ; 77ee9a9c=Knight_Templar -> Unit+0xe8 graphics donor (battle-scene sprite set, FUN_0203ac4c)",,
85,Richard3,RICHARD_THE_LIONHEART,10,1,,300,360,7,750,750,3,,Richard,2(CAV),4,British,134218752,10:Plains Charge|27:Hero Powers,,1,1,,,Knight_Templar,,3,3:750/750,,33f34c5b,,1,"16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; 46c8b10f=1 -> WorldObj+0xca unconvertible (Monk::CanConvert requires 0) ; 77ee9a9c=Knight_Templar -> Unit+0xe8 graphics donor (battle-scene sprite set, FUN_0203ac4c)",,
86,Saladin,SALADIN,10,1,,315,400,7,1000,1000,4,,,2(CAV),2,Saracen,134234116,14:Scares Horses|2:Desert Charge|27:Hero Powers,,1,1,,,Heavy_Camel,,4,4:1000/1000,,a95c2e45,,1,"16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; 46c8b10f=1 -> WorldObj+0xca unconvertible (Monk::CanConvert requires 0) ; 77ee9a9c=Heavy_Camel -> Unit+0xe8 graphics donor (battle-scene sprite set, FUN_0203ac4c)",,
87,Saladin1,SALADIN,10,1,,180,280,7,500,500,1,,Saladin2,2(CAV),2,Saracen,134234116,14:Scares Horses|2:Desert Charge|27:Hero Powers,,1,1,,,Heavy_Camel,,1,1:500/500,,3a36d66a,,1,"16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; 46c8b10f=1 -> WorldObj+0xca unconvertible (Monk::CanConvert requires 0) ; 77ee9a9c=Heavy_Camel -> Unit+0xe8 graphics donor (battle-scene sprite set, FUN_0203ac4c)",,
88,Saladin2,SALADIN,10,1,,225,320,7,500,500,2,,Saladin3,2(CAV),2,Saracen,134234116,14:Scares Horses|2:Desert Charge|27:Hero Powers,,1,1,,,Heavy_Camel,,2,2:500/500,,7e23356b,,1,"16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; 46c8b10f=1 -> WorldObj+0xca unconvertible (Monk::CanConvert requires 0) ; 77ee9a9c=Heavy_Camel -> Unit+0xe8 graphics donor (battle-scene sprite set, FUN_0203ac4c)",,
89,Saladin3,SALADIN,10,1,,270,360,7,750,750,3,,Saladin,2(CAV),2,Saracen,134234116,14:Scares Horses|2:Desert Charge|27:Hero Powers,,1,1,,,Heavy_Camel,,3,3:750/750,,c20f946c,,1,"16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; 46c8b10f=1 -> WorldObj+0xca unconvertible (Monk::CanConvert requires 0) ; 77ee9a9c=Heavy_Camel -> Unit+0xe8 graphics donor (battle-scene sprite set, FUN_0203ac4c)",,
90,Samurai,SAMURAI,9,1,,250,250,7,215,70,3,Castle,Elite_Samurai,0(INF),16,Japanese,8192,13:Seasoned Veteran,,1,1,,,,,3,None:215/70,,eb2ff543,,0,16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; 46c8b10f=1 -> WorldObj+0xca unconvertible (Monk::CanConvert requires 0),,
91,Scorpion,SCORPIONS,7,3,,350,250,7,65,190,3|4,Siege_Workshop,,3(SIEGE),0,,67110913,0:Units Only|11:No Counter|26:No Move & Attack,spear,0,,,,Militia,2,3|4,3:65/190;4:65/190,,0a75afaa,,0,"16d6e53e=0 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; 77ee9a9c=Militia -> Unit+0xe8 graphics donor (battle-scene sprite set, FUN_0203ac4c) ; cc149044=2 -> Unit+0xec battle-scene figure count (FUN_0203c170/0203c9d8)",,3:regular
92,Scout_Cavalry,SCOUT_CAVALRY,12,1,,100,100,10,120,30,1|2|3|4,Stable,,2(CAV),0,,32768,15:Scout,,1,,,,,,1|2|3|4,1:120/30;2:120/30;3:120/30;4:120/30,,2571aee8,Scout Cavalry,1,16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44),,2:regular|3:regular|4:regular
93,Siege_Ram,SIEGE_RAMS,7,1,,500,375,7,85,245,4,Siege_Workshop,,3(SIEGE),0,,2050,11:No Counter|1:Buildings Only,ramming,1,,,1,Man_At_Arms,1,4,None:85/245,Siege Engineers,2bafc30b,Siege Ram,0,"16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; locked=1 -> WorldObj+0xcb; needs 2 unlock points from research ; 77ee9a9c=Man_At_Arms -> Unit+0xe8 graphics donor (battle-scene sprite set, FUN_0203ac4c) ; cc149044=1 -> Unit+0xec battle-scene figure count (FUN_0203c170/0203c9d8)",Siege_Engineers(+2),4:regular
95,Skirmisher,SKIRMISHERS,7,2,,110,110,7,95,40,2,Archery_Range,Elite_Skirmisher,1(RGD),0,,65536,16:Skirmish,javelin,1,,,,,,2,None:95/40,,ed34973e,,0,16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44),,2:regular
96,Spearman,SPEARMEN,7,1,,100,150,7,115,40,2,Barracks,Pikeman,0(INF),0,,16,4:Anti-Cavalry,,1,,,,,,2,None:115/40,,b680b6c0,,0,16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44),,2:regular
97,SpearmanSquat,,7,1,,100,133,3,115,40,2,,Pikeman,0(INF),0,,16,4:Anti-Cavalry,,1,,,1,,,2,None:115/40,,02641488,,0,16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; locked=1 -> WorldObj+0xcb; needs 2 unlock points from research,,
99,Throwing_Axeman,THROWING_AXEMEN,7,1,,225,250,7,210,70,3,Castle,Elite_Throwing_Axeman,0(INF),8,Frank,589824,16:Skirmish|19:Woodsman,axe,1,1,,,,,3,None:210/70,,8d9fa62e,Throwing Axeman,0,16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; 46c8b10f=1 -> WorldObj+0xca unconvertible (Monk::CanConvert requires 0),,
102,Trebuchet,TREBUCHET,7,3,2,375,350,7,90,270,4,Castle,,3(SIEGE),0,,67110976,11:No Counter|26:No Move & Attack|6:Min Range 2,ecec4bb8,0,,,1,Man_At_Arms,1,4,None:90/270,,8bdbb18d,,0,"16d6e53e=0 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; locked=1 -> WorldObj+0xcb; needs 2 unlock points from research ; 77ee9a9c=Man_At_Arms -> Unit+0xe8 graphics donor (battle-scene sprite set, FUN_0203ac4c) ; cc149044=1 -> Unit+0xec battle-scene figure count (FUN_0203c170/0203c9d8)",Siege_Engineers(+2),4:regular
103,Turkish_Janissary,TURKISH_JANISSARIES,7,3,,250,175,7,145,60,3,,Elite_Janissary,1(RGD),0,,67108864,26:No Move & Attack,cannonball,0,1,,,,,3,None:145/60,,b358a13a,Turkish Janissary,0,16d6e53e=0 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; 46c8b10f=1 -> WorldObj+0xca unconvertible (Monk::CanConvert requires 0),,3:special
104,Two_Handed_Swordsman,DOUBLE_HANDED_SWORDSMEN,7,1,,250,250,7,190,65,4,Barracks|Castle,,0(INF),0,,0,,,1,,,,,,4,None:190/65,,44003ae5,Two-Handed Swordsman,0,16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44),,4:regular
106,U_Dark_Ram,,7,1,,525,400,7,95,275,4,Siege_Workshop,,3(SIEGE),0,,2050,11:No Counter|1:Buildings Only,ramming,1,,,1,Militia,1,4,None:95/275,,3b0553be,Siege Ram,0,"16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; locked=1 -> WorldObj+0xcb; needs 2 unlock points from research ; 77ee9a9c=Militia -> Unit+0xe8 graphics donor (battle-scene sprite set, FUN_0203ac4c) ; cc149044=1 -> Unit+0xec battle-scene figure count (FUN_0203c170/0203c9d8)",Siege_Engineers(+2),
107,U_Genoese_Crossbowmen,,7,3,,225,200,7,170,70,3,Archery_Range,Arbalest,1(RGD),0,,67108864,26:No Move & Attack,arrow,0,,,,,,3,None:170/70,,51059c7e,,0,16d6e53e=0 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44),,
108,U_Knights_of_the_Round,,10,1,,225,225,7,210,55,3,Stable,,2(CAV),0,,1024,10:Plains Charge,,1,,,,,,3,None:210/55,,2f6271fa,,1,16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44),,
109,U_Dopplehanders,,7,1,,275,275,7,220,75,4,Barracks|Castle,,0(INF),0,,0,,,1,,,,,,4,None:220/75,,59b2d602,Two-Handed Swordsman,0,16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44),,
110,U_Mons_Meg,,7,3,,350,350,7,100,300,4,Siege_Workshop,,3(SIEGE),0,,67110912,11:No Counter|26:No Move & Attack,af07c16f,0,,,1,Man_At_Arms,3,4,None:100/300,,b31c4300,Bombard Cannon,0,"16d6e53e=0 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; locked=1 -> WorldObj+0xcb; needs 2 unlock points from research ; 77ee9a9c=Man_At_Arms -> Unit+0xe8 graphics donor (battle-scene sprite set, FUN_0203ac4c) ; cc149044=3 -> Unit+0xec battle-scene figure count (FUN_0203c170/0203c9d8)",Siege_Engineers(+1)|Chemistry(+1),
111,U_Swiss_Pikemen,,7,1,,175,225,7,185,60,3,Barracks,Elite_Pikeman,0(INF),0,,16,4:Anti-Cavalry,,1,,,,,,3,None:185/60,,4ce6285e,,0,16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44),,
112,U_War_Wolf,,7,3,2,400,375,7,100,305,4,Castle,,3(SIEGE),0,,67110976,11:No Counter|26:No Move & Attack|6:Min Range 2,ecec4bb8,0,,,1,Man_At_Arms,1,4,None:100/305,,2e75c2f2,,0,"16d6e53e=0 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44) ; locked=1 -> WorldObj+0xcb; needs 2 unlock points from research ; 77ee9a9c=Man_At_Arms -> Unit+0xe8 graphics donor (battle-scene sprite set, FUN_0203ac4c) ; cc149044=1 -> Unit+0xec battle-scene figure count (FUN_0203c170/0203c9d8)",Siege_Engineers(+2),
113,U_Welsh_Bowmen,,7,3,,175,125,7,145,60,2|3,Archery_Range,Elite_Archer,1(RGD),0,,0,,arrow,1,,,,,,2|3,2:145/60;3:145/60,,2fa215e1,,0,16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44),,
114,Villager,VILLAGER,7,1,,50,50,7,100,100,1|2|3|4,TownCenter,,0(INF),0,,8388608,23:Build,,1,,,,,,1|2|3|4,1:100/100;2:100/100;3:100/100;4:100/100,,8a54e685,,0,16d6e53e=1 -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44),,
```

## T0/heroes.csv

```csv
rom_id,rom_name,our_name,age_registry_mask,age_index_from_mask,age_available_in_file,atk,def,speed_move_points,range,sight,cost_food,cost_gold,promotes_to,abilities_raw,abilities_decoded,data_file,active_in_ages_if_obtained_in_dark,hero_powers
47,Genghis,GENGHIS_KHAN,16,4,4,245,350,10,2,7,1000,1000,,134217984,8:First Strike|27:Hero Powers,c474d0ba,4,"Patron of the Arts [cond: Genghis is on a Town Center] {effect_type=research cost discount (13cf512a; read by FUN_020f6ca0/020f6e90/020f709c/020f7238), area=none given -> every live unit on the map (FUN_020d8300 default), condition=tc, instant=0, food=50, gold=50} desc: Today's research is discounted by -50f / -50g || Nomadic Travel [cond: Friendly units are adjacent or diagonal to Genghis] {effect_type=friendly, area=3x3 square around hero, movement=5} desc: Adjacent and diagonal friendly units gain +5 Move || Overwhelming Siege [cond: Friendly units are within Genghis' sight] {effect_type=friendly, area=units in hero sight, condition=4e045a7d, att=33} desc: Friendly units in sight gain +33% ATT vs. buildings || Mongol Terror [cond: Enemy units are within Genghis' sight] {effect_type=enemy, area=units in hero sight, def=-25} desc: Enemy units in sight suffer -25% DEF"
48,Genghis1,GENGHIS_KHAN,2,1,1,140,245,10,2,7,500,500,Genghis2,134217984,8:First Strike|27:Hero Powers,87bbd135,1,"Patron of the Arts [cond: Genghis is on a Town Center] {effect_type=research cost discount (13cf512a; read by FUN_020f6ca0/020f6e90/020f709c/020f7238), area=none given -> every live unit on the map (FUN_020d8300 default), condition=tc, instant=0, food=50, gold=50} desc: Today's research is discounted by -50f / -50g || Nomadic Travel [cond: Friendly units are adjacent or diagonal to Genghis] {effect_type=friendly, area=3x3 square around hero, movement=5} desc: Adjacent and diagonal friendly units gain +5 Move || Overwhelming Siege [cond: Friendly units are within Genghis' sight] {effect_type=friendly, area=units in hero sight, condition=4e045a7d, att=33} desc: Friendly units in sight gain +33% ATT vs. buildings || Mongol Terror [cond: Enemy units are within Genghis' sight] {effect_type=enemy, area=units in hero sight, def=-25} desc: Enemy units in sight suffer -25% DEF"
49,Genghis2,GENGHIS_KHAN,4,2,2,175,280,10,2,7,500,500,Genghis3,134217984,8:First Strike|27:Hero Powers,cba83036,2,"Patron of the Arts [cond: Genghis is on a Town Center] {effect_type=research cost discount (13cf512a; read by FUN_020f6ca0/020f6e90/020f709c/020f7238), area=none given -> every live unit on the map (FUN_020d8300 default), condition=tc, instant=0, food=50, gold=50} desc: Today's research is discounted by -50f / -50g || Nomadic Travel [cond: Friendly units are adjacent or diagonal to Genghis] {effect_type=friendly, area=3x3 square around hero, movement=5} desc: Adjacent and diagonal friendly units gain +5 Move || Overwhelming Siege [cond: Friendly units are within Genghis' sight] {effect_type=friendly, area=units in hero sight, condition=4e045a7d, att=33} desc: Friendly units in sight gain +33% ATT vs. buildings || Mongol Terror [cond: Enemy units are within Genghis' sight] {effect_type=enemy, area=units in hero sight, def=-25} desc: Enemy units in sight suffer -25% DEF"
50,Genghis3,GENGHIS_KHAN,8,3,3,210,315,10,2,7,750,750,Genghis,134217984,8:First Strike|27:Hero Powers,0f948f37,3,"Patron of the Arts [cond: Genghis is on a Town Center] {effect_type=research cost discount (13cf512a; read by FUN_020f6ca0/020f6e90/020f709c/020f7238), area=none given -> every live unit on the map (FUN_020d8300 default), condition=tc, instant=0, food=50, gold=50} desc: Today's research is discounted by -50f / -50g || Nomadic Travel [cond: Friendly units are adjacent or diagonal to Genghis] {effect_type=friendly, area=3x3 square around hero, movement=5} desc: Adjacent and diagonal friendly units gain +5 Move || Overwhelming Siege [cond: Friendly units are within Genghis' sight] {effect_type=friendly, area=units in hero sight, condition=4e045a7d, att=33} desc: Friendly units in sight gain +33% ATT vs. buildings || Mongol Terror [cond: Enemy units are within Genghis' sight] {effect_type=enemy, area=units in hero sight, def=-25} desc: Enemy units in sight suffer -25% DEF"
56,Joan,JOAN_OF_ARC,16,4,4,350,500,7,1,7,1000,1000,,134217728,27:Hero Powers,90109051,none,"Inspiration [cond: None] {effect_type=friendly, area=hero + orthogonally adjacent units, hp=20} desc: Joan and adjacent units gain 20 Health || Divine Purpose [cond: None] {effect_type=friendly, area=none given -> every live unit on the map (FUN_020d8300 default), hp=5} desc: All friendly units gain 5 Health || Blinding Faith [cond: Enemy units are within Joan's sight] {effect_type=enemy, area=units in hero sight, def=-25} desc: All enemies in Joan's sight suffer -25% DEF || Weakened Resolve [cond: Enemy units are adjacent or diagonal to Joan] {effect_type=enemy, area=3x3 square around hero, hp=-25} desc: Adjacent and diagonal enemy units lose 25 Health"
57,Joan1,JOAN_OF_ARC,2,1,1,200,350,7,1,7,500,500,Joan2,134217728,27:Hero Powers,62a6f75e,1,"Inspiration [cond: None] {effect_type=friendly, area=hero + orthogonally adjacent units, hp=20} desc: Joan and adjacent units gain 20 Health || Divine Purpose [cond: None] {effect_type=friendly, area=none given -> every live unit on the map (FUN_020d8300 default), hp=5} desc: All friendly units gain 5 Health || Blinding Faith [cond: Enemy units are within Joan's sight] {effect_type=enemy, area=units in hero sight, def=-25} desc: All enemies in Joan's sight suffer -25% DEF || Weakened Resolve [cond: Enemy units are adjacent or diagonal to Joan] {effect_type=enemy, area=3x3 square around hero, hp=-25} desc: Adjacent and diagonal enemy units lose 25 Health"
58,Joan1_Tutorial,,2,1,1,200,350,7,1,7,250,250,Joan2,134217728,27:Hero Powers,288c9e7d,none,
59,Joan2,JOAN_OF_ARC,16,4,4,250,400,7,1,7,500,500,Joan3,134217728,27:Hero Powers,a693565f,2|3|4,"Inspiration [cond: None] {effect_type=friendly, area=hero + orthogonally adjacent units, hp=20} desc: Joan and adjacent units gain 20 Health || Divine Purpose [cond: None] {effect_type=friendly, area=none given -> every live unit on the map (FUN_020d8300 default), hp=5} desc: All friendly units gain 5 Health || Blinding Faith [cond: Enemy units are within Joan's sight] {effect_type=enemy, area=units in hero sight, def=-25} desc: All enemies in Joan's sight suffer -25% DEF || Weakened Resolve [cond: Enemy units are adjacent or diagonal to Joan] {effect_type=enemy, area=3x3 square around hero, hp=-25} desc: Adjacent and diagonal enemy units lose 25 Health"
60,Joan3,JOAN_OF_ARC,16,4,4,300,450,7,1,7,750,750,Joan,134217728,27:Hero Powers,ea7fb560,none,"Inspiration [cond: None] {effect_type=friendly, area=hero + orthogonally adjacent units, hp=20} desc: Joan and adjacent units gain 20 Health || Divine Purpose [cond: None] {effect_type=friendly, area=none given -> every live unit on the map (FUN_020d8300 default), hp=5} desc: All friendly units gain 5 Health || Blinding Faith [cond: Enemy units are within Joan's sight] {effect_type=enemy, area=units in hero sight, def=-25} desc: All enemies in Joan's sight suffer -25% DEF || Weakened Resolve [cond: Enemy units are adjacent or diagonal to Joan] {effect_type=enemy, area=3x3 square around hero, hp=-25} desc: Adjacent and diagonal enemy units lose 25 Health"
72,Minamoto,MINAMOTO_YOSHITSUNE,16,4,4,280,450,7,1,7,1000,1000,,16,4:Anti-Cavalry,3bef76eb,4,"Pillage [cond: None] {effect_type=friendly, area=none given -> every live unit on the map (FUN_020d8300 default), condition=7512a3d0, att=50} desc: All friendly units gain +50% ATT vs. Mills, Mines, Farms || Warrior Code [cond: Minamoto is on a Town Center] {effect_type=unit cost discount (FUN_020e052c/020e0794), area=none given -> every live unit on the map (FUN_020d8300 default), condition=tc, instant=0, food=20, gold=20} desc: Today, units are trained at a discount of -20f / -20g || Minamoto's Guard [cond: Friendly units are adjacent to Minamoto] {effect_type=friendly, area=orthogonally adjacent units, att=33, def=33} desc: Adjacent friendly units gain +33% ATT and DEF || Inspiring General [cond: None] {effect_type=friendly, area=hero + orthogonally adjacent units, hp=15} desc: Minamoto and adjacent units gain 15 Health"
73,Minamoto1,MINAMOTO_YOSHITSUNE,2,1,1,160,315,7,1,7,500,500,Minamoto2,16,4:Anti-Cavalry,951bb744,1,"Pillage [cond: None] {effect_type=friendly, area=none given -> every live unit on the map (FUN_020d8300 default), condition=7512a3d0, att=50} desc: All friendly units gain +50% ATT vs. Mills, Mines, Farms || Warrior Code [cond: Minamoto is on a Town Center] {effect_type=unit cost discount (FUN_020e052c/020e0794), area=none given -> every live unit on the map (FUN_020d8300 default), condition=tc, instant=0, food=20, gold=20} desc: Today, units are trained at a discount of -20f / -20g || Minamoto's Guard [cond: Friendly units are adjacent to Minamoto] {effect_type=friendly, area=orthogonally adjacent units, att=33, def=33} desc: Adjacent friendly units gain +33% ATT and DEF || Inspiring General [cond: None] {effect_type=friendly, area=hero + orthogonally adjacent units, hp=15} desc: Minamoto and adjacent units gain 15 Health"
74,Minamoto2,MINAMOTO_YOSHITSUNE,4,2,2,200,360,7,1,7,500,500,Minamoto3,16,4:Anti-Cavalry,d9081645,2,"Pillage [cond: None] {effect_type=friendly, area=none given -> every live unit on the map (FUN_020d8300 default), condition=7512a3d0, att=50} desc: All friendly units gain +50% ATT vs. Mills, Mines, Farms || Warrior Code [cond: Minamoto is on a Town Center] {effect_type=unit cost discount (FUN_020e052c/020e0794), area=none given -> every live unit on the map (FUN_020d8300 default), condition=tc, instant=0, food=20, gold=20} desc: Today, units are trained at a discount of -20f / -20g || Minamoto's Guard [cond: Friendly units are adjacent to Minamoto] {effect_type=friendly, area=orthogonally adjacent units, att=33, def=33} desc: Adjacent friendly units gain +33% ATT and DEF || Inspiring General [cond: None] {effect_type=friendly, area=hero + orthogonally adjacent units, hp=15} desc: Minamoto and adjacent units gain 15 Health"
75,Minamoto3,MINAMOTO_YOSHITSUNE,8,3,3,240,405,7,1,7,750,750,Minamoto,16,4:Anti-Cavalry,1cf47546,3,"Pillage [cond: None] {effect_type=friendly, area=none given -> every live unit on the map (FUN_020d8300 default), condition=7512a3d0, att=50} desc: All friendly units gain +50% ATT vs. Mills, Mines, Farms || Warrior Code [cond: Minamoto is on a Town Center] {effect_type=unit cost discount (FUN_020e052c/020e0794), area=none given -> every live unit on the map (FUN_020d8300 default), condition=tc, instant=0, food=20, gold=20} desc: Today, units are trained at a discount of -20f / -20g || Minamoto's Guard [cond: Friendly units are adjacent to Minamoto] {effect_type=friendly, area=orthogonally adjacent units, att=33, def=33} desc: Adjacent friendly units gain +33% ATT and DEF || Inspiring General [cond: None] {effect_type=friendly, area=hero + orthogonally adjacent units, hp=15} desc: Minamoto and adjacent units gain 15 Health"
82,Richard,RICHARD_THE_LIONHEART,16,4,4,350,400,10,1,7,1000,1000,,134218752,10:Plains Charge|27:Hero Powers,74e08a96,4,"Reckless and Fierce [cond: Enemy units are adjacent or diagonal to Richard] {effect_type=enemy, area=3x3 square around hero, hp=-20} desc: Adjacent and diagonal enemy units lose 20 Health || Superb Leader [cond: Friendly units are within Richard's sight] {effect_type=friendly, area=units in hero sight, att=25} desc: Friendly units in sight gain +25% ATT || Recruit for the Cause [cond: Richard is on a Town Center] {effect_type=unit cost discount (FUN_020e052c/020e0794), area=none given -> every live unit on the map (FUN_020d8300 default), condition=tc, instant=0, food=20, gold=20} desc: Today, units are trained at a discount of -20f / -20g || Firing Line [cond: Friendly RGD units are within Richard's sight] {effect_type=friendly, area=units in hero sight, unit_type=RGD, instant=1, range=1} desc: RGD units in sight gain +1 Range"
83,Richard1,RICHARD_THE_LIONHEART,2,1,1,200,280,10,1,7,500,500,Richard2,134218752,10:Plains Charge|27:Hero Powers,ac1a8e59,1,"Reckless and Fierce [cond: Enemy units are adjacent or diagonal to Richard] {effect_type=enemy, area=3x3 square around hero, hp=-20} desc: Adjacent and diagonal enemy units lose 20 Health || Superb Leader [cond: Friendly units are within Richard's sight] {effect_type=friendly, area=units in hero sight, att=25} desc: Friendly units in sight gain +25% ATT || Recruit for the Cause [cond: Richard is on a Town Center] {effect_type=unit cost discount (FUN_020e052c/020e0794), area=none given -> every live unit on the map (FUN_020d8300 default), condition=tc, instant=0, food=20, gold=20} desc: Today, units are trained at a discount of -20f / -20g || Firing Line [cond: Friendly RGD units are within Richard's sight] {effect_type=friendly, area=units in hero sight, unit_type=RGD, instant=1, range=1} desc: RGD units in sight gain +1 Range"
84,Richard2,RICHARD_THE_LIONHEART,4,2,2,250,320,10,1,7,500,500,Richard3,134218752,10:Plains Charge|27:Hero Powers,f006ed5a,2,"Reckless and Fierce [cond: Enemy units are adjacent or diagonal to Richard] {effect_type=enemy, area=3x3 square around hero, hp=-20} desc: Adjacent and diagonal enemy units lose 20 Health || Superb Leader [cond: Friendly units are within Richard's sight] {effect_type=friendly, area=units in hero sight, att=25} desc: Friendly units in sight gain +25% ATT || Recruit for the Cause [cond: Richard is on a Town Center] {effect_type=unit cost discount (FUN_020e052c/020e0794), area=none given -> every live unit on the map (FUN_020d8300 default), condition=tc, instant=0, food=20, gold=20} desc: Today, units are trained at a discount of -20f / -20g || Firing Line [cond: Friendly RGD units are within Richard's sight] {effect_type=friendly, area=units in hero sight, unit_type=RGD, instant=1, range=1} desc: RGD units in sight gain +1 Range"
85,Richard3,RICHARD_THE_LIONHEART,8,3,3,300,360,10,1,7,750,750,Richard,134218752,10:Plains Charge|27:Hero Powers,33f34c5b,3,"Reckless and Fierce [cond: Enemy units are adjacent or diagonal to Richard] {effect_type=enemy, area=3x3 square around hero, hp=-20} desc: Adjacent and diagonal enemy units lose 20 Health || Superb Leader [cond: Friendly units are within Richard's sight] {effect_type=friendly, area=units in hero sight, att=25} desc: Friendly units in sight gain +25% ATT || Recruit for the Cause [cond: Richard is on a Town Center] {effect_type=unit cost discount (FUN_020e052c/020e0794), area=none given -> every live unit on the map (FUN_020d8300 default), condition=tc, instant=0, food=20, gold=20} desc: Today, units are trained at a discount of -20f / -20g || Firing Line [cond: Friendly RGD units are within Richard's sight] {effect_type=friendly, area=units in hero sight, unit_type=RGD, instant=1, range=1} desc: RGD units in sight gain +1 Range"
86,Saladin,SALADIN,16,4,4,315,400,10,1,7,1000,1000,,134234116,14:Scares Horses|2:Desert Charge|27:Hero Powers,a95c2e45,4,"Benefactor [cond: Saladin is on a Town Center] {effect_type=7cfd4349, area=none given -> every live unit on the map (FUN_020d8300 default), condition=tc, gold=100} desc: Adds 100g to the treasury || Rain of Arrows [cond: Friendly RGD units are within Saladin's sight] {effect_type=friendly, area=units in hero sight, unit_type=RGD, instant=1, att=33} desc: Friendly RGD units in sight gain +33% ATT || Aura of Invincibility [cond: Friendly units are within Saladin's sight] {effect_type=friendly, area=units in hero sight, instant=1, def=33} desc: Friendly units in sight gain +33% DEF || Hit and Run [cond: Friendly units are adjacent to Saladin] {effect_type=friendly, area=orthogonally adjacent units, instant=1, att=25, movement=2} desc: Adjacent friendly units gain +2 Move and +25% ATT"
87,Saladin1,SALADIN,2,1,1,180,280,10,1,7,500,500,Saladin2,134234116,14:Scares Horses|2:Desert Charge|27:Hero Powers,3a36d66a,1,"Benefactor [cond: Saladin is on a Town Center] {effect_type=7cfd4349, area=none given -> every live unit on the map (FUN_020d8300 default), condition=tc, gold=100} desc: Adds 100g to the treasury || Rain of Arrows [cond: Friendly RGD units are within Saladin's sight] {effect_type=friendly, area=units in hero sight, unit_type=RGD, instant=1, att=33} desc: Friendly RGD units in sight gain +33% ATT || Aura of Invincibility [cond: Friendly units are within Saladin's sight] {effect_type=friendly, area=units in hero sight, instant=1, def=33} desc: Friendly units in sight gain +33% DEF || Hit and Run [cond: Friendly units are adjacent to Saladin] {effect_type=friendly, area=orthogonally adjacent units, instant=1, att=25, movement=2} desc: Adjacent friendly units gain +2 Move and +25% ATT"
88,Saladin2,SALADIN,4,2,2,225,320,10,1,7,500,500,Saladin3,134234116,14:Scares Horses|2:Desert Charge|27:Hero Powers,7e23356b,2,"Benefactor [cond: Saladin is on a Town Center] {effect_type=7cfd4349, area=none given -> every live unit on the map (FUN_020d8300 default), condition=tc, gold=100} desc: Adds 100g to the treasury || Rain of Arrows [cond: Friendly RGD units are within Saladin's sight] {effect_type=friendly, area=units in hero sight, unit_type=RGD, instant=1, att=33} desc: Friendly RGD units in sight gain +33% ATT || Aura of Invincibility [cond: Friendly units are within Saladin's sight] {effect_type=friendly, area=units in hero sight, instant=1, def=33} desc: Friendly units in sight gain +33% DEF || Hit and Run [cond: Friendly units are adjacent to Saladin] {effect_type=friendly, area=orthogonally adjacent units, instant=1, att=25, movement=2} desc: Adjacent friendly units gain +2 Move and +25% ATT"
89,Saladin3,SALADIN,8,3,3,270,360,10,1,7,750,750,Saladin,134234116,14:Scares Horses|2:Desert Charge|27:Hero Powers,c20f946c,3,"Benefactor [cond: Saladin is on a Town Center] {effect_type=7cfd4349, area=none given -> every live unit on the map (FUN_020d8300 default), condition=tc, gold=100} desc: Adds 100g to the treasury || Rain of Arrows [cond: Friendly RGD units are within Saladin's sight] {effect_type=friendly, area=units in hero sight, unit_type=RGD, instant=1, att=33} desc: Friendly RGD units in sight gain +33% ATT || Aura of Invincibility [cond: Friendly units are within Saladin's sight] {effect_type=friendly, area=units in hero sight, instant=1, def=33} desc: Friendly units in sight gain +33% DEF || Hit and Run [cond: Friendly units are adjacent to Saladin] {effect_type=friendly, area=orthogonally adjacent units, instant=1, att=25, movement=2} desc: Adjacent friendly units gain +2 Move and +25% ATT"
```

## T0/buildings.csv

```csv
rom_id,rom_name,our_name,age,is_town_building,food_income,gold_income,defense_boost_pct,defense,cost_food,cost_gold,sight,footprint,atk,attack_range,attack_bonus,attack_range_bonus,units_trainable,registry_class_hash,registry_age_mask,file_costs_per_age,data_file,display_name,registry_class_name,placement_rule,market_hire_lists
2,Archery_Range,ARCHERY_RANGE,2,1,,,20,300,360,240,5,1x1,,,,,Archer|Elite_Archer|Crossbowman|Arbalest|Skirmisher|Elite_Skirmisher|Expert_Skirmisher|Horse_Archer|Heavy_Horse_Archer|Hand_Cannoneer|U_Genoese_Crossbowmen|U_Welsh_Bowmen,0ce6cd74,2|3|4,None:360/240,cf657fb3,Archery Range,Building,"must be orthogonally adjacent (0,+-1)/(+-1,0) to an own completed Town Center; tile needs other_buildings_allowed",
3,Barracks,BARRACKS,1,1,,,20,300,360,240,5,1x1,,,,,Militia|Man_At_Arms|Longswordsman|Two_Handed_Swordsman|U_Dopplehanders|Champion|Spearman|Pikeman|U_Swiss_Pikemen|Elite_Pikeman,0ce6cd74,1|2|3|4,None:360/240,ccad9a69,,Building,"must be orthogonally adjacent (0,+-1)/(+-1,0) to an own completed Town Center; tile needs other_buildings_allowed",
6,Blacksmith,BLACKSMITH,2,1,,,20,300,360,240,5,1x1,,,,,,0ce6cd74,2|3|4,None:360/240,38dc64c3,,Building,"must be orthogonally adjacent (0,+-1)/(+-1,0) to an own completed Town Center; tile needs other_buildings_allowed",
9,Castle,CASTLE,3,0,,,40,750,900,600,7,2x2,0,3,0,1,Samurai|Elite_Samurai|Throwing_Axeman|Elite_Throwing_Axeman|Longbowman|Elite_Longbowman|Mangudai|Elite_Mangudai|Mameluke|Elite_Mameluke|Longswordsman|Two_Handed_Swordsman|U_Dopplehanders|Trebuchet|U_War_Wolf,aa485a18,3|4,None:900/600,9c6d6bf7,,Castle,"2x2: anchor + (-1,0),(-1,-1),(0,-1); every tile needs castles_allowed (terrain+0x1e); needs an own completed Town Center somewhere",
14,Church,CHURCH,3,1,,,20,300,450,300,5,1x1,,,,,Monk|Elite_Monk,e1c77367,3|4,None:450/300,0024d646,,Church,"must be orthogonally adjacent (0,+-1)/(+-1,0) to an own completed Town Center; tile needs other_buildings_allowed",
46,Farm,FARM,1,0,50,0,10,100,90,60,3,1x1,,,,,,f44a01c2,1|2|3|4,None:90/60,8276d475,Farm,ResourceBuilding,must be orthogonally adjacent to an own completed Mill; tile needs farms_allowed,
69,Market,MARKET,2,1,,,20,300,360,240,5,1x1,,,,,,540e5e10,2|3|4,None:360/240,bedfd67b,Market,MarketBuilding,"must be orthogonally adjacent (0,+-1)/(+-1,0) to an own completed Town Center; tile needs other_buildings_allowed",age2 regular(special_chance=0): Man_At_Arms|Spearman|Archer|Skirmisher|Scout_Cavalry|Light_Cavalry ; age3 regular(special_chance=25): Longswordsman|Pikeman|Archer|Crossbowman|Elite_Skirmisher|Horse_Archer|Scout_Cavalry|Knight|Camel|Scorpion|Battering_Ram|Onager ; age3 special(special_chance=25): Celtic_Woad_Raider|Berserker|Persian_War_Elephant|Knight_Templar|Turkish_Janissary|Chinese_Cho_Ku_Nu ; age4 regular(special_chance=25): Two_Handed_Swordsman|Champion|Elite_Pikeman|Elite_Archer|Arbalest|Expert_Skirmisher|Heavy_Horse_Archer|Hand_Cannoneer|Scout_Cavalry|Cavalier|Paladin|Heavy_Camel|Heavy_Scorpion|Siege_Ram|Bombard_Cannon|Trebuchet ; age4 special(special_chance=25): Elite_Woad_Raider|Elite_Berserker|Elite_War_Elephant|Elite_Knight_Templar|Elite_Janissary|Elite_Cho_Ku_Nu
71,Mill,MILL,1,0,50,0,20,250,120,80,5,1x1,,,,,,f44a01c2,1|2|3|4,None:120/80,e0537e3b,Mill,ResourceBuilding,tile must hold resource type 0 or 7 (food); 1x1,
76,Mine,MINE,1,0,0,150,20,300,360,240,5,1x1,,,,,,f44a01c2,1|2|3|4,None:360/240,3135a7b2,Mine,ResourceBuilding,tile must hold resource type 1 (gold); tile needs mines_allowed,
94,Siege_Workshop,SIEGE_WORKSHOP,3,1,,,20,300,450,300,5,1x1,,,,,Scorpion|Heavy_Scorpion|Battering_Ram|Siege_Ram|Onager|Bombard_Cannon|U_Dark_Ram|U_Mons_Meg,0ce6cd74,3|4,None:450/300,83fe9858,Siege Workshop,Building,"must be orthogonally adjacent (0,+-1)/(+-1,0) to an own completed Town Center; tile needs other_buildings_allowed",
98,Stable,STABLE,1,1,,,20,300,360,240,7,1x1,,,,,Scout_Cavalry|Light_Cavalry|Knight|U_Knights_of_the_Round|Cavalier|Paladin|Camel|Heavy_Camel,0ce6cd74,1|2|3|4,None:360/240,d67f657a,Stable,Building,"must be orthogonally adjacent (0,+-1)/(+-1,0) to an own completed Town Center; tile needs other_buildings_allowed",
100,Tower,TOWER,2,1,,,40,300,225,150,7,1x1,0,3,0,1,,375336e7,2|3|4,None:225/150,80cd9688,,DefensiveBuilding,"must be DIAGONALLY adjacent (+-1,+-1) to an own completed Town Center",
101,TownCenter,TOWN_CENTER,1,0,25,25,20,500,600,400,7,1x1,0,3,0,0,Villager,5d9dfb07,1|2|3|4,None:600/400,4fd425c6,Town Center,TownCenter,>=6 tiles (FUN_0215c400 distance) from every other live Town Center and from map objects of type 6 in world list +0x2c8,
105,University,UNIVERSITY,3,1,,,20,300,450,300,5,1x1,,,,,,0ce6cd74,3|4,None:450/300,b19d410d,University,Building,"must be orthogonally adjacent (0,+-1)/(+-1,0) to an own completed Town Center; tile needs other_buildings_allowed",
115,Wonder,WONDER,4,0,100,100,20,1500,3000,2000,5,2x2,,,,,,2c23179b,4,None:3000/2000,485fc67a,Wonder,Wonder,"2x2: anchor + (-1,0),(-1,-1),(0,-1); every tile needs other_buildings_allowed (terrain+0x1f); needs an own completed Town Center somewhere",
```

## T0/terrain.csv

```csv
rom_id,rom_name,our_name,move_cost,sight_cost,defense_boost_pct,range_mod,sight_bonus,farms_allowed,mines_allowed,castles_allowed,other_buildings_allowed,flag_0dce6960,specials_ui_raw,impassable_siege,impassable_cavalry,desert_charge_applies,plains_charge_applies,woodsman_applies,scout_move_cost_2,ui_name,tree_node_name,scout_effective_cost,ship_only
0,Plains,PLAINS,2,2,0,0,0,1,1,1,1,0,,0,0,0,1,0,0,Plains,plains,2,0
1,Desert,DESERT,2,2,0,0,0,0,1,1,1,0,,0,0,1,0,0,0,Desert,desert,2,0
2,Mountains,MOUNTAIN,4,3,40,1,4,0,1,1,0,0,3,1,0,0,0,0,1,Mountains,mountains,2,0
3,Hills,HILLS,3,2,20,1,2,0,1,1,1,0,,0,0,0,0,0,1,Hills,hills,2,0
4,Forest,FOREST,3,3,20,-1,0,0,0,1,1,0,,0,0,0,0,1,1,Forest,forest,2,0
5,Swamp,SWAMP,3,3,20,-1,0,0,0,0,0,0,1,1,1,0,0,0,1,Swamp,swamp,-1,0
6,Ocean,OCEAN,-1,2,-1,-1,0,0,0,0,0,0,,1,1,0,0,0,0,Ocean,679e9fea,-1,1
7,Rivers,RIVER,-1,2,0,0,0,0,0,0,0,0,2,1,1,0,0,0,0,Rivers,river,-1,0
8,Chasm,,-1,2,0,0,0,0,0,0,0,0,,1,1,0,0,0,0,Chasm,chasm,-1,0
9,Ford,FORD,3,2,20,0,0,0,0,0,0,0,4,1,0,0,0,0,0,Ford,ford,3,0
10,RoadPlains,PLAINS_ROAD,1,2,0,0,0,0,1,1,1,0,,0,0,0,1,0,0,RoadPlains,road_plains,1,0
11,RoadDesert,DESERT_ROAD,1,2,0,0,0,0,1,1,1,0,,0,0,1,0,0,0,RoadDesert,road_desert,1,0
12,RoadHills,HILLS_ROAD,1,2,20,1,2,0,1,1,1,0,,0,0,0,0,0,0,RoadHills,road_hills,1,0
13,RoadMountains,MOUNTAIN_ROAD,1,3,40,1,4,0,1,1,0,0,,0,0,0,0,0,0,RoadMountains,road_mountains,1,0
14,Bridge,BRIDGE,2,2,40,0,0,0,0,0,0,0,,0,0,0,0,0,0,Bridge,bridge,2,0
15,Hills,DESERT_HILLS,3,2,20,1,2,0,1,1,1,0,,0,0,0,0,0,0,Hills,hills_desert,3,0
16,Mountains,DESERT_MOUNTAIN,4,3,40,1,4,0,1,1,0,0,3,1,0,0,0,0,0,Mountains,mountains_desert,4,0
```

## T0/techs.csv

```csv
rom_id,rom_name,our_name,age,researched_at,cost_food,cost_gold,effects_decoded,unlocks,flag_ba9a6bfe,desc_ref_e5c2ca0a,display_name,string_id,counts_toward_age_up,tree_leaf_name
3676acb1,Loom,LOOM,1,TownCenter,50,150,StatUpgrade[target=Villager cat=INF age=all(-1) stat=kind1->stat5 Defense (% bonus) value=50 key=percent],,,6fac4d7c,Loom,3193,yes: counts toward leaving age 1,Loom
a098c352,Town_Scouts,TOWN_SCOUTS,1,TownCenter,50,150,StatUpgrade[target=TownCenter cat=BUILDING age=all(-1) stat=kind0->stat0 Sight (flat add) value=4 key=amount],,,d6d41051,Town Scouts,3275,yes: counts toward leaving age 1,Town_Scouts
04666bc4,Hard_Leather_Soles,LEATHER_SOLES,1,TownCenter,50,150,StatUpgrade[target=Villager cat=INF age=all(-1) stat=kind6->stat3 Move (flat add) value=1 key=amount],,,a6e697a3,Leather Soles,3156,yes: counts toward leaving age 1,Hard_Leather_Soles
b535b8f2,Town_Watch,TOWN_WATCH,2,TownCenter,95,280,StatUpgrade[target=TownCenter cat=BUILDING age=all(-1) stat=kind1->stat5 Defense (% bonus) value=20 key=percent] ; StatUpgrade[target=TownCenter cat=BUILDING age=all(-1) stat=kind0->stat0 Sight (flat add) value=2 key=amount],,,8bdc33e2,Town Watch,3279,yes: counts toward leaving age 2,Town_Watch
96999412,Wheelbarrow,WHEELBARROW,2,TownCenter,125,375,"unit_discount[units=TownCenter|Castle 157fca98=BUILDING food=60 gold=40] (flat amount subtracted from cost: player stats 11(food)/12(gold), per category or per listed unit type) ; unit_discount[units=Mine 157fca98=BUILDING food=35 gold=25] (flat amount subtracted from cost: player stats 11(food)/12(gold), per category or per listed unit type) ; unit_discount[units=Mill 157fca98=BUILDING food=10 gold=10] (flat amount subtracted from cost: player stats 11(food)/12(gold), per category or per listed unit type) ; unit_discount[units=Farm 157fca98=BUILDING food=10 gold=5] (flat amount subtracted from cost: player stats 11(food)/12(gold), per category or per listed unit type) ; unit_discount[units=Tower 157fca98=BUILDING food=20 gold=10] (flat amount subtracted from cost: player stats 11(food)/12(gold), per category or per listed unit type) ; unit_discount[units=Barracks|Stable|Archery_Range|Market|Blacksmith|University|Siege_Workshop|Church 157fca98=BUILDING food=35 gold=25] (flat amount subtracted from cost: player stats 11(food)/12(gold), per category or per listed unit type) ; unit_discount[units=Wonder 157fca98=BUILDING food=300 gold=200] (flat amount subtracted from cost: player stats 11(food)/12(gold), per category or per listed unit type)",,true,4843e687,Wheel- barrow,3299,yes: counts toward leaving age 2,Wheelbarrow
bd5dc589,Town_Patrol,TOWN_PATROL,3,TownCenter,150,450,StatUpgrade[target=TownCenter cat=BUILDING age=all(-1) stat=kind1->stat5 Defense (% bonus) value=20 key=percent] ; StatUpgrade[target=TownCenter cat=BUILDING age=all(-1) stat=kind0->stat0 Sight (flat add) value=2 key=amount],,,0b460699,Town Patrol,3271,yes: counts toward leaving age 3,Town_Patrol
002c6620,Hand_Cart,HAND_CART,3,TownCenter,150,450,"unit_discount[units=TownCenter|Castle 157fca98=BUILDING food=60 gold=40] (flat amount subtracted from cost: player stats 11(food)/12(gold), per category or per listed unit type) ; unit_discount[units=Mine 157fca98=BUILDING food=35 gold=25] (flat amount subtracted from cost: player stats 11(food)/12(gold), per category or per listed unit type) ; unit_discount[units=Mill 157fca98=BUILDING food=10 gold=10] (flat amount subtracted from cost: player stats 11(food)/12(gold), per category or per listed unit type) ; unit_discount[units=Farm 157fca98=BUILDING food=10 gold=5] (flat amount subtracted from cost: player stats 11(food)/12(gold), per category or per listed unit type) ; unit_discount[units=Tower 157fca98=BUILDING food=20 gold=10] (flat amount subtracted from cost: player stats 11(food)/12(gold), per category or per listed unit type) ; unit_discount[units=Barracks|Stable|Archery_Range|Market|Blacksmith|University|Siege_Workshop|Church 157fca98=BUILDING food=35 gold=25] (flat amount subtracted from cost: player stats 11(food)/12(gold), per category or per listed unit type) ; unit_discount[units=Wonder 157fca98=BUILDING food=300 gold=200] (flat amount subtracted from cost: player stats 11(food)/12(gold), per category or per listed unit type)",,true,b4fa7d6a,Hand Cart,3152,yes: counts toward leaving age 3,Hand_Cart
f49c7a5d,Advanced_Mining,ADV_MINING,2,Mine,95,280,"income_upgrade[type mining(7ee888b0) -> player stat 19 (+% gold income of Mines only, FUN_020dcc40) percent=15] (flat +percentage points added to the stat; income = base + base*pct/100, FUN_020f8328/020f8234)",,true,d4a0bacd,Advanced Mining,3046,yes: counts toward leaving age 2,Advanced_Mining
375b0b25,Shaft_Mining,SHAFT_MINING,3,Mine,150,450,"income_upgrade[type mining(7ee888b0) -> player stat 19 (+% gold income of Mines only, FUN_020dcc40) percent=15] (flat +percentage points added to the stat; income = base + base*pct/100, FUN_020f8328/020f8234)",,true,0aa3352f,Shaft Mining,3251,yes: counts toward leaving age 3,Shaft_Mining
c48f74ef,Horse_Collar,HORSE_COLLAR,2,Mill,95,280,"income_upgrade[type food -> player stat 18 (+% food income of every building, FUN_020dcd68) percent=10] (flat +percentage points added to the stat; income = base + base*pct/100, FUN_020f8328/020f8234)",,true,99b752ff,Horse Collar,3168,yes: counts toward leaving age 2,Horse_Collar
1901e24c,Heavy_Plow,HEAVY_PLOW,3,Mill,150,450,"income_upgrade[type food -> player stat 18 (+% food income of every building, FUN_020dcd68) percent=10] (flat +percentage points added to the stat; income = base + base*pct/100, FUN_020f8328/020f8234)",,true,cf836570,Heavy Plow,3160,yes: counts toward leaving age 3,Heavy_Plow
45d2951d,Crop_Rotation,CROP_ROTATION,4,Mill,250,750,"income_upgrade[type food -> player stat 18 (+% food income of every building, FUN_020dcd68) percent=10] (flat +percentage points added to the stat; income = base + base*pct/100, FUN_020f8328/020f8234)",,true,d9ce7e69,Crop Rotation,3115,no (age 4: no further age-up),Crop_Rotation
af15bd1c,Scale_Mail_Armor,SCALE_MAIL,2,Blacksmith,95,280,StatUpgrade[target=ALL_OF_CAT cat=INF age=2 stat=kind1->stat5 Defense (% bonus) value=25 key=percent],,,de42d526,Scale Mail Armor,3247,yes: counts toward leaving age 2,Scale_Mail_Armor
16d17d8c,Scale_Barding_Armor,SCALE_BARDING,2,Blacksmith,95,280,StatUpgrade[target=ALL_OF_CAT cat=CAV age=2 stat=kind1->stat5 Defense (% bonus) value=25 key=percent],,,fe944c12,Scale Barding Armor,3243,yes: counts toward leaving age 2,Scale_Barding_Armor
04196158,Fletching,FLETCHING,2,Blacksmith,95,280,StatUpgrade[target=ALL_OF_CAT cat=RGD age=2 stat=kind2->stat4 Attack (% bonus) value=25 key=percent],,,7f1cde4d,Fletching,3139,yes: counts toward leaving age 2,Fletching
bf1ec9a2,Padded_Archer_Armor,PADDED_ARMOR,2,Blacksmith,95,280,StatUpgrade[target=ALL_OF_CAT cat=RGD age=2 stat=kind1->stat5 Defense (% bonus) value=25 key=percent],,,7a4cee4e,Padded Armor,3214,yes: counts toward leaving age 2,Padded_Archer_Armor
253dc0f4,Forging,FORGING,2,Blacksmith,155,470,StatUpgrade[target=ALL_OF_CAT cat=INF age=2 stat=kind2->stat4 Attack (% bonus) value=25 key=percent] ; StatUpgrade[target=ALL_OF_CAT cat=CAV age=2 stat=kind2->stat4 Attack (% bonus) value=25 key=percent],,,0b27a869,Forging,3143,yes: counts toward leaving age 2,Forging
7914b165,Chain_Mail_Armor,CHAIN_MAIL,3,Blacksmith,150,450,StatUpgrade[target=ALL_OF_CAT cat=INF age=3 stat=kind1->stat5 Defense (% bonus) value=25 key=percent],,,fcc9a11d,Chain Mail Armor,3099,yes: counts toward leaving age 3,Chain_Mail_Armor
eebb1003,Chain_Barding_Armor,CHAIN_BARDING,3,Blacksmith,150,450,StatUpgrade[target=ALL_OF_CAT cat=CAV age=3 stat=kind1->stat5 Defense (% bonus) value=25 key=percent],,,f44babdb,Chain Barding Armor,3095,yes: counts toward leaving age 3,Chain_Barding_Armor
95b50b33,Bodkin_Arrow,BODKIN_ARROW,3,Blacksmith,150,450,StatUpgrade[target=ALL_OF_CAT cat=RGD age=3 stat=kind2->stat4 Attack (% bonus) value=25 key=percent],,,3dfe8a95,Bodkin Arrow,3078,yes: counts toward leaving age 3,Bodkin_Arrow
a035f309,Leather_Archer_Armor,LEATHER_ARMOR,3,Blacksmith,150,450,StatUpgrade[target=ALL_OF_CAT cat=RGD age=3 stat=kind1->stat5 Defense (% bonus) value=25 key=percent],,,db172dd1,Leather Armor,3189,yes: counts toward leaving age 3,Leather_Archer_Armor
ae826edc,Iron_Casting,IRON_CASTING,3,Blacksmith,250,750,StatUpgrade[target=ALL_OF_CAT cat=INF age=3 stat=kind2->stat4 Attack (% bonus) value=25 key=percent] ; StatUpgrade[target=ALL_OF_CAT cat=CAV age=3 stat=kind2->stat4 Attack (% bonus) value=25 key=percent],,,157aeba0,Iron Casting,3184,yes: counts toward leaving age 3,Iron_Casting
416e5a70,Plate_Mail_Armor,PLATE_MAIL,4,Blacksmith,250,750,StatUpgrade[target=ALL_OF_CAT cat=INF age=4 stat=kind1->stat5 Defense (% bonus) value=25 key=percent],,,d1f7e4d2,Plate Mail Armor,3222,no (age 4: no further age-up),Plate_Mail_Armor
b8bb1f38,Plate_Barding_Armor,PLATE_BARDING,4,Blacksmith,250,750,StatUpgrade[target=ALL_OF_CAT cat=CAV age=4 stat=kind1->stat5 Defense (% bonus) value=25 key=percent],,,5dcb7f66,Plate Barding Armor,3218,no (age 4: no further age-up),Plate_Barding_Armor
d0555ba4,Bracers,BRACERS,4,Blacksmith,250,750,StatUpgrade[target=ALL_OF_CAT cat=RGD age=4 stat=kind2->stat4 Attack (% bonus) value=25 key=percent],,,df87b3da,Bracers,3082,no (age 4: no further age-up),Bracers
b3457262,Ring_Archer_Armor,RING_ARMOR,4,Blacksmith,250,750,StatUpgrade[target=ALL_OF_CAT cat=RGD age=4 stat=kind1->stat5 Defense (% bonus) value=25 key=percent],,,39606b0e,Ring Archer Armor,3230,no (age 4: no further age-up),Ring_Archer_Armor
6c29c841,Blast_Furnace,BLAST_FURNACE,4,Blacksmith,625,975,StatUpgrade[target=ALL_OF_CAT cat=INF age=4 stat=kind2->stat4 Attack (% bonus) value=25 key=percent] ; StatUpgrade[target=ALL_OF_CAT cat=CAV age=4 stat=kind2->stat4 Attack (% bonus) value=25 key=percent],,,680702fb,Blast Furnace,3070,no (age 4: no further age-up),Blast_Furnace
4b365b3c,Weaponsmiths,WEAPONSMITHS,1,Barracks,50,150,StatUpgrade[target=ALL_OF_CAT cat=INF age=1 stat=kind2->stat4 Attack (% bonus) value=25 key=percent],,,4fc3b56c,Weapon- smiths,3295,yes: counts toward leaving age 1,Weaponsmiths
2a9964e7,Tracking,TRACKING,2,Barracks,95,280,StatUpgrade[target=ALL_OF_CAT cat=INF age=all(-1) stat=kind0->stat0 Sight (flat add) value=2 key=amount],,,a69e5ab2,Tracking,3283,yes: counts toward leaving age 2,Tracking
5e04078b,Conscription,CONSCRIPTION,3,Barracks,150,450,"unit_discount[157fca98=INF food=15 gold=15] (flat amount subtracted from cost: player stats 11(food)/12(gold), per category or per listed unit type)",,,69635256,Conscription,3111,yes: counts toward leaving age 3,Conscription
af664257,Arena,ARENA,4,Barracks,250,750,"unlock_unit[Champion] (+2 unlock points; a locked unit is trainable at >=2, FUN_020f5ebc/020f8164)",Champion(+2)|tree-prereq-of:Champion,,6463d44c,Arena,3054,no (age 4: no further age-up),Arena
1a042bb2,Husbandry,HUSBANDRY,3,Stable,150,450,"unit_discount[157fca98=CAV food=15 gold=15] (flat amount subtracted from cost: player stats 11(food)/12(gold), per category or per listed unit type)",,true,9507a8a7,Husbandry,3172,yes: counts toward leaving age 3,Husbandry
5efce7de,Squires,SQUIRES,4,Stable,250,750,"unlock_unit[Paladin] (+2 unlock points; a locked unit is trainable at >=2, FUN_020f5ebc/020f8164)",Paladin(+2),,44e6cf53,Squires,3263,no (age 4: no further age-up),Squires
1c227b5a,Tournaments,TOURNAMENTS,3,Archery_Range,150,450,"unit_discount[157fca98=RGD food=15 gold=15] (flat amount subtracted from cost: player stats 11(food)/12(gold), per category or per listed unit type)",,,a55e1ba4,Archery Tournaments,3267,yes: counts toward leaving age 3,Tournaments
1475b269,Flaming_Arrows,FLAMING_ARROWS,4,Archery_Range,300,900,StatUpgrade[target=ALL_OF_CAT cat=RGD age=all(-1) stat=kind7->stat6 (added to 33% special bonuses) value=50 key=percent],,,62d657d4,Flaming Arrows,3135,no (age 4: no further age-up),Flaming_Arrows
41bbc885,Mech.'s Guild,MECH_GUILD,3,Siege_Workshop,150,450,"unit_discount[157fca98=SIEGE food=15 gold=15] (flat amount subtracted from cost: player stats 11(food)/12(gold), per category or per listed unit type)",,,b3103397,Mech.'s Guild,3201,yes: counts toward leaving age 3,18b98135
e7eee7c8,Sappers,SAPPERS,4,Castle,300,900,StatUpgrade[target=ALL_OF_CAT cat=INF age=all(-1) stat=kind7->stat6 (added to 33% special bonuses) value=17 key=percent],,,cdd8cf3d,Sappers,3238,no (age 4: no further age-up),Sappers
835ff1ad,Hoardings,HOARDINGS,4,Castle,250,750,StatUpgrade[target=Castle cat=BUILDING age=all(-1) stat=kind1->stat5 Defense (% bonus) value=35 key=percent],,,34731611,Hoardings,3164,no (age 4: no further age-up),Hoardings
1ae68aca,Spies,SPIES,4,Castle,300,900,"auto_sight[TownCenter] (reveals every enemy-team TownCenter, FUN_020f7a00)",,,ea5e8879,Spies,3259,no (age 4: no further age-up),Spies
5bbc49ea,Cartography,CARTOGRAPHY,2,Market,95,280,StatUpgrade[target=ALL_OF_CAT cat=INF age=all(-1) stat=kind0->stat0 Sight (flat add) value=1 key=amount] ; StatUpgrade[target=ALL_OF_CAT cat=CAV age=all(-1) stat=kind0->stat0 Sight (flat add) value=1 key=amount] ; StatUpgrade[target=ALL_OF_CAT cat=RGD age=all(-1) stat=kind0->stat0 Sight (flat add) value=1 key=amount] ; StatUpgrade[target=ALL_OF_CAT cat=SIEGE age=all(-1) stat=kind0->stat0 Sight (flat add) value=1 key=amount],,,0d669c5f,Cartography,3087,yes: counts toward leaving age 2,Cartography
0fd52e71,Trading,TRADING,2,Market,95,280,"trade_rate[25] (raw 25%; loaded as 25*256*16/1600 = 64 (Q8) and subtracted from player market exchange rate +0x439c, FUN_020f80c4/020f7ff4/020fb278)",,true,f5bf15e6,Trading,3287,yes: counts toward leaving age 2,Trading
8125d5de,Coinage,COINAGE,2,Market,125,375,"income_upgrade[type gold -> player stat 17 (+% gold income of every building, FUN_020dcc40) percent=10] (flat +percentage points added to the stat; income = base + base*pct/100, FUN_020f8328/020f8234)",,true,670fbd53,Coinage,3107,yes: counts toward leaving age 2,Coinage
408e7c76,Banking,BANKING,3,Market,200,600,"income_upgrade[type gold -> player stat 17 (+% gold income of every building, FUN_020dcc40) percent=5] (flat +percentage points added to the stat; income = base + base*pct/100, FUN_020f8328/020f8234) ; trade_rate[25] (raw 25%; loaded as 25*256*16/1600 = 64 (Q8) and subtracted from player market exchange rate +0x439c, FUN_020f80c4/020f7ff4/020fb278)",,true,267863eb,Banking,3066,yes: counts toward leaving age 3,Banking
6329acc7,Merchant_Network,MERCHANTS,3,Market,150,450,"cost_modifier_b462bc5d[type=75fe2156 food=0 gold=25] (market hire surcharge: food -> stat 15, gold -> stat 16; Market-hired units cost +(50 - stat16) gold (FUN_020dc42c); FUN_020f7c34/020f7b5c)",,true,a5fa784b,Merchant Network,3205,yes: counts toward leaving age 3,Merchant_Network
7672dd10,Guilds,GUILDS,4,Market,300,900,"income_upgrade[type gold -> player stat 17 (+% gold income of every building, FUN_020dcc40) percent=5] (flat +percentage points added to the stat; income = base + base*pct/100, FUN_020f8328/020f8234) ; trade_rate[25] (raw 25%; loaded as 25*256*16/1600 = 64 (Q8) and subtracted from player market exchange rate +0x439c, FUN_020f80c4/020f7ff4/020fb278)",,true,92cec85b,Guilds,3148,no (age 4: no further age-up),Guilds
b8d9a3db,Redemption,REDEMPTION,3,Church,150,450,StatUpgrade[target=Monk cat=INF age=all(-1) stat=kind4->stat1 Heal (% of base) value=15 key=percent] ; StatUpgrade[target=Elite_Monk cat=INF age=all(-1) stat=kind4->stat1 Heal (% of base) value=15 key=percent],,,7baa6426,Redemption,3226,yes: counts toward leaving age 3,Redemption
c9358036,Fervor,FERVOR,3,Church,150,450,StatUpgrade[target=Monk cat=INF age=all(-1) stat=kind5->stat2 Convert (% of base) value=10 key=percent] ; StatUpgrade[target=Elite_Monk cat=INF age=all(-1) stat=kind5->stat2 Convert (% of base) value=10 key=percent],,,e5916b81,Fervor,3127,yes: counts toward leaving age 3,Fervor
11b2250d,Sanctity,SANCTITY,3,Church,150,450,StatUpgrade[target=Monk cat=INF age=all(-1) stat=kind1->stat5 Defense (% bonus) value=25 key=percent] ; StatUpgrade[target=Elite_Monk cat=ALL(5) age=all(-1) stat=kind1->stat5 Defense (% bonus) value=25 key=percent],,,8db71ad8,Sanctity,3234,yes: counts toward leaving age 3,Sanctity
444bd6a1,Atonement,ATONEMENT,4,Church,250,750,StatUpgrade[target=Monk cat=INF age=all(-1) stat=kind4->stat1 Heal (% of base) value=15 key=percent] ; StatUpgrade[target=Elite_Monk cat=INF age=all(-1) stat=kind4->stat1 Heal (% of base) value=15 key=percent],,,bf4f5396,Atonement,3058,no (age 4: no further age-up),Atonement
04113ab7,Block_Printing,PRINTING,4,Church,250,750,StatUpgrade[target=Monk cat=INF age=all(-1) stat=kind5->stat2 Convert (% of base) value=10 key=percent] ; StatUpgrade[target=Elite_Monk cat=INF age=all(-1) stat=kind5->stat2 Convert (% of base) value=10 key=percent],,,435bbf67,Block Printing,3074,no (age 4: no further age-up),Block_Printing
0797eb1f,Illumination,ILLUMINATION,4,Church,250,750,"income_upgrade[type relic -> player stat 21 (+% relic gold, read by FUN_02075c9c/0209114c/020ff94c) percent=50] (flat +percentage points added to the stat; income = base + base*pct/100, FUN_020f8328/020f8234)",,true,12f735ea,Illumination,3176,no (age 4: no further age-up),Illumination
ee0e8032,Faith,FAITH,4,Church,250,750,StatUpgrade[target=Monk cat=INF age=all(-1) stat=kind1->stat5 Defense (% bonus) value=25 key=percent] ; StatUpgrade[target=Elite_Monk cat=INF age=all(-1) stat=kind1->stat5 Defense (% bonus) value=25 key=percent],,,a30c1227,Faith,3123,no (age 4: no further age-up),Faith
93cc522b,Murder_Holes,MURDER_HOLES,3,University,95,280,StatUpgrade[target=Tower cat=BUILDING age=all(-1) stat=kind1->stat5 Defense (% bonus) value=25 key=percent],,,9c5cbfa0,Murder Holes,3210,yes: counts toward leaving age 3,Murder_Holes
849a2895,Masonry,MASONRY,3,University,150,450,StatUpgrade[target=ALL_OF_CAT cat=BUILDING age=all(-1) stat=kind1->stat5 Defense (% bonus) value=5 key=percent],,,6a84100a,Masonry,3197,yes: counts toward leaving age 3,Masonry
0227fd80,Treadmill Crane,TREAD_CRANE,4,University,250,750,"unit_discount[units=TownCenter|Castle 157fca98=BUILDING food=60 gold=40] (flat amount subtracted from cost: player stats 11(food)/12(gold), per category or per listed unit type) ; unit_discount[units=Mine 157fca98=BUILDING food=35 gold=25] (flat amount subtracted from cost: player stats 11(food)/12(gold), per category or per listed unit type) ; unit_discount[units=Mill 157fca98=BUILDING food=10 gold=10] (flat amount subtracted from cost: player stats 11(food)/12(gold), per category or per listed unit type) ; unit_discount[units=Farm 157fca98=BUILDING food=10 gold=5] (flat amount subtracted from cost: player stats 11(food)/12(gold), per category or per listed unit type) ; unit_discount[units=Tower 157fca98=BUILDING food=20 gold=10] (flat amount subtracted from cost: player stats 11(food)/12(gold), per category or per listed unit type) ; unit_discount[units=Barracks|Stable|Archery_Range|Market|Blacksmith|University|Siege_Workshop|Church 157fca98=BUILDING food=35 gold=25] (flat amount subtracted from cost: player stats 11(food)/12(gold), per category or per listed unit type) ; unit_discount[units=Wonder 157fca98=BUILDING food=300 gold=200] (flat amount subtracted from cost: player stats 11(food)/12(gold), per category or per listed unit type)",,true,3c706c1e,Treadmill Crane,3291,no (age 4: no further age-up),none (no tech-tree leaf targets this id)
00a01c22,Siege_Engineers,SIEGE_ENG,4,University,250,750,"unlock_unit[Heavy_Scorpion] (+2 unlock points; a locked unit is trainable at >=2, FUN_020f5ebc/020f8164) ; unlock_unit[Siege_Ram] (+2 unlock points; a locked unit is trainable at >=2, FUN_020f5ebc/020f8164) ; unlock_unit[Trebuchet] (+2 unlock points; a locked unit is trainable at >=2, FUN_020f5ebc/020f8164) ; unlock_unit[U_War_Wolf] (+2 unlock points; a locked unit is trainable at >=2, FUN_020f5ebc/020f8164) ; unlock_unit[U_Dark_Ram] (+2 unlock points; a locked unit is trainable at >=2, FUN_020f5ebc/020f8164) ; half_unlock_unit[Bombard_Cannon] (+1 unlock point; needs 2 points total) ; half_unlock_unit[U_Mons_Meg] (+1 unlock point; needs 2 points total)",Heavy_Scorpion(+2)|Siege_Ram(+2)|Trebuchet(+2)|U_War_Wolf(+2)|U_Dark_Ram(+2)|Bombard_Cannon(+1)|U_Mons_Meg(+1),,678d4df2,Siege Engineers,3255,no (age 4: no further age-up),Siege_Engineers
7fbb3203,Architecture,ARCHITECTURE,4,University,250,750,StatUpgrade[target=ALL_OF_CAT cat=BUILDING age=all(-1) stat=kind1->stat5 Defense (% bonus) value=5 key=percent],,,8b1a7cce,Architecture,3050,no (age 4: no further age-up),Architecture
00129574,Chemistry,CHEMISTRY,4,University,250,750,"half_unlock_unit[U_Mons_Meg] (+1 unlock point; needs 2 points total) ; half_unlock_unit[Bombard_Cannon] (+1 unlock point; needs 2 points total) ; unlock_unit[Hand_Cannoneer] (+2 unlock points; a locked unit is trainable at >=2, FUN_020f5ebc/020f8164)",U_Mons_Meg(+1)|Bombard_Cannon(+1)|Hand_Cannoneer(+2)|tree-prereq-of:Hand_Cannoneer|tree-prereq-of:Onager|tree-prereq-of:Paladin,,7b161269,Chemistry,3103,no (age 4: no further age-up),Chemistry
bdc8307e,Ballistics,BALLISTICS,4,University,300,900,StatUpgrade[target=Onager cat=SIEGE age=all(-1) stat=kind2->stat4 Attack (% bonus) value=25 key=percent] ; StatUpgrade[target=Scorpion cat=SIEGE age=all(-1) stat=kind2->stat4 Attack (% bonus) value=25 key=percent] ; StatUpgrade[target=Heavy_Scorpion cat=SIEGE age=all(-1) stat=kind2->stat4 Attack (% bonus) value=25 key=percent] ; StatUpgrade[target=Bombard_Cannon cat=SIEGE age=all(-1) stat=kind2->stat4 Attack (% bonus) value=25 key=percent] ; StatUpgrade[target=Trebuchet cat=SIEGE age=all(-1) stat=kind2->stat4 Attack (% bonus) value=25 key=percent] ; StatUpgrade[target=U_War_Wolf cat=SIEGE age=all(-1) stat=kind2->stat4 Attack (% bonus) value=25 key=percent] ; StatUpgrade[target=U_Mons_Meg cat=SIEGE age=all(-1) stat=kind2->stat4 Attack (% bonus) value=25 key=percent],,,8098f0c9,Ballistics,3062,no (age 4: no further age-up),Ballistics
1df2dfe2,British Tech,,10,,0,0,"unit_discount[units=Archery_Range|Church 157fca98=BUILDING food=50 gold=50] (flat amount subtracted from cost: player stats 11(food)/12(gold), per category or per listed unit type) ; unit_discount[units=Longswordsman|Two_Handed_Swordsman|Champion 157fca98=INF food=10 gold=10] (flat amount subtracted from cost: player stats 11(food)/12(gold), per category or per listed unit type) ; unit_discount[units=Crossbowman|Arbalest 157fca98=RGD food=10 gold=10] (flat amount subtracted from cost: player stats 11(food)/12(gold), per category or per listed unit type) ; unit_discount[units=Horse_Archer|Heavy_Horse_Archer 157fca98=RGD food=-20 gold=-20] (flat amount subtracted from cost: player stats 11(food)/12(gold), per category or per listed unit type) ; unit_discount[units=Camel|Heavy_Camel 157fca98=CAV food=-20 gold=-20] (flat amount subtracted from cost: player stats 11(food)/12(gold), per category or per listed unit type) ; unit_discount[units=Onager|Bombard_Cannon 157fca98=SIEGE food=-20 gold=-20] (flat amount subtracted from cost: player stats 11(food)/12(gold), per category or per listed unit type) ; income_upgrade[type gold -> player stat 17 (+% gold income of every building, FUN_020dcc40) percent=5] (flat +percentage points added to the stat; income = base + base*pct/100, FUN_020f8328/020f8234)",,,6fac4d7c,British Tech,3086,"no (age 10 never equals a player age; granted at game start, FUN_02106214/02106768)",none (no tech-tree leaf targets this id)
3d7b11d3,Frank Tech,,10,,0,0,"unit_discount[units=Stables 157fca98=BUILDING food=50 gold=50] (flat amount subtracted from cost: player stats 11(food)/12(gold), per category or per listed unit type) ; unit_discount[units=Castle 157fca98=BUILDING food=100 gold=100] (flat amount subtracted from cost: player stats 11(food)/12(gold), per category or per listed unit type) ; unit_discount[units=Knight|Cavalier|Paladin 157fca98=CAV food=10 gold=10] (flat amount subtracted from cost: player stats 11(food)/12(gold), per category or per listed unit type) ; unit_discount[units=Monk|Elite_Monk 157fca98=INF food=10 gold=10] (flat amount subtracted from cost: player stats 11(food)/12(gold), per category or per listed unit type) ; unit_discount[units=Camel|Heavy_Camel 157fca98=CAV food=-20 gold=-20] (flat amount subtracted from cost: player stats 11(food)/12(gold), per category or per listed unit type) ; unit_discount[units=Horse_Archer|Heavy_Horse_Archer 157fca98=RGD food=-20 gold=-20] (flat amount subtracted from cost: player stats 11(food)/12(gold), per category or per listed unit type) ; unit_discount[units=Scorpion|Heavy_Scorpion 157fca98=SIEGE food=-20 gold=-20] (flat amount subtracted from cost: player stats 11(food)/12(gold), per category or per listed unit type) ; income_upgrade[type food -> player stat 18 (+% food income of every building, FUN_020dcd68) percent=5] (flat +percentage points added to the stat; income = base + base*pct/100, FUN_020f8328/020f8234)",,,6fac4d7c,Frank Tech,3147,"no (age 10 never equals a player age; granted at game start, FUN_02106214/02106768)",none (no tech-tree leaf targets this id)
ba0cc516,Saracen Tech,,10,,0,0,"unit_discount[units=Market|Stables 157fca98=BUILDING food=50 gold=50] (flat amount subtracted from cost: player stats 11(food)/12(gold), per category or per listed unit type) ; unit_discount[units=Horse_Archer|Heavy_Horse_Archer 157fca98=RGD food=10 gold=10] (flat amount subtracted from cost: player stats 11(food)/12(gold), per category or per listed unit type) ; unit_discount[units=Onager|Bombard_Cannon 157fca98=SIEGE food=10 gold=10] (flat amount subtracted from cost: player stats 11(food)/12(gold), per category or per listed unit type) ; unit_discount[units=Light_Cavalry 157fca98=CAV food=10 gold=10] (flat amount subtracted from cost: player stats 11(food)/12(gold), per category or per listed unit type) ; unit_discount[units=Knight|Cavalier|Paladin 157fca98=CAV food=-20 gold=-20] (flat amount subtracted from cost: player stats 11(food)/12(gold), per category or per listed unit type) ; unit_discount[units=Longswordsman|Two_Handed_Swordsman|Champion 157fca98=INF food=-20 gold=-20] (flat amount subtracted from cost: player stats 11(food)/12(gold), per category or per listed unit type) ; income_upgrade[type gold -> player stat 17 (+% gold income of every building, FUN_020dcc40) percent=5] (flat +percentage points added to the stat; income = base + base*pct/100, FUN_020f8328/020f8234)",,,6fac4d7c,Saracen Tech,3242,"no (age 10 never equals a player age; granted at game start, FUN_02106214/02106768)",none (no tech-tree leaf targets this id)
2b6750f4,Japanese Tech,,10,,0,0,"unit_discount[units=Mill|Mine 157fca98=BUILDING food=30 gold=30] (flat amount subtracted from cost: player stats 11(food)/12(gold), per category or per listed unit type) ; unit_discount[units=Spearman|Pikeman|Elite_Pikeman 157fca98=INF food=10 gold=10] (flat amount subtracted from cost: player stats 11(food)/12(gold), per category or per listed unit type) ; unit_discount[units=Crossbowman|Arbalest|Hand_Cannoneer 157fca98=RGD food=10 gold=10] (flat amount subtracted from cost: player stats 11(food)/12(gold), per category or per listed unit type) ; unit_discount[units=Camel|Heavy_Camel 157fca98=CAV food=-20 gold=-20] (flat amount subtracted from cost: player stats 11(food)/12(gold), per category or per listed unit type) ; unit_discount[units=Knight|Cavalier|Paladin 157fca98=CAV food=-20 gold=-20] (flat amount subtracted from cost: player stats 11(food)/12(gold), per category or per listed unit type) ; income_upgrade[type food -> player stat 18 (+% food income of every building, FUN_020dcd68) percent=5] (flat +percentage points added to the stat; income = base + base*pct/100, FUN_020f8328/020f8234)",,,6fac4d7c,Japanese Tech,3188,"no (age 10 never equals a player age; granted at game start, FUN_02106214/02106768)",none (no tech-tree leaf targets this id)
7e30854d,Mongol Tech,,10,,0,0,"unit_discount[units=Stables 157fca98=BUILDING food=50 gold=50] (flat amount subtracted from cost: player stats 11(food)/12(gold), per category or per listed unit type) ; unit_discount[units=Blacksmith 157fca98=BUILDING food=75 gold=75] (flat amount subtracted from cost: player stats 11(food)/12(gold), per category or per listed unit type) ; unit_discount[units=Scout_Cavalry|Light_Cavalry 157fca98=CAV food=10 gold=10] (flat amount subtracted from cost: player stats 11(food)/12(gold), per category or per listed unit type) ; unit_discount[units=Horse_Archer|Heavy_Horse_Archer 157fca98=RGD food=10 gold=10] (flat amount subtracted from cost: player stats 11(food)/12(gold), per category or per listed unit type) ; unit_discount[units=Knight|Cavalier|Paladin 157fca98=CAV food=-20 gold=-20] (flat amount subtracted from cost: player stats 11(food)/12(gold), per category or per listed unit type) ; unit_discount[units=Crossbowman|Arbalest|Hand_Cannoneer 157fca98=RGD food=-20 gold=-20] (flat amount subtracted from cost: player stats 11(food)/12(gold), per category or per listed unit type) ; cost_modifier_b462bc5d[type=Research food=15 gold=15] (research cost discount: food -> player stat 13, gold -> stat 14 (subtracted from research cost, FUN_020f6e90); FUN_020f7c34/020f7b5c)",,,6fac4d7c,Mongol Tech,3209,"no (age 10 never equals a player age; granted at game start, FUN_02106214/02106768)",none (no tech-tree leaf targets this id)
```

## T0/ages.csv

```csv
rom_id,rom_name,our_name,to_age,techs_required_c0aa4e2a,cost_food,cost_gold,c82eaf3f,which_techs_count,display_name
16eea8c6,age1,,1,,,,,n/a (starting age; no age-up record is used for age 1),Dark Age
683acf49,age2,DARK_TO_FEUDAL,2,3,500,500,0,"only researches whose age_available == 1 (the current age) that the player has completed; counted by FUN_020f6188 (research+0x10 == player age +0x4390, done flag research+0x1a+player); c82eaf3f=required_buildings: also needs >= this many completed own buildings whose age bitmask lacks bit 0 (value 0 here, so no effect)",Feudal Age
3ccca9c8,age3,FEUDAL_TO_CASTLE,3,7,1000,1000,0,"only researches whose age_available == 2 (the current age) that the player has completed; counted by FUN_020f6188 (research+0x10 == player age +0x4390, done flag research+0x1a+player); c82eaf3f=required_buildings: also needs >= this many completed own buildings whose age bitmask lacks bit 1 (value 0 here, so no effect)",Castle Age
1765f14b,age4,CASTLE_TO_IMPERIAL,4,11,1500,1500,0,"only researches whose age_available == 3 (the current age) that the player has completed; counted by FUN_020f6188 (research+0x10 == player age +0x4390, done flag research+0x1a+player); c82eaf3f=required_buildings: also needs >= this many completed own buildings whose age bitmask lacks bit 2 (value 0 here, so no effect)",Imperial Age
```

# T1: Damage and modifiers

All addresses are arm9. `decomp/arm9/<addr>.c` holds the decompiled code. Where the decompiler hid soft-float calls or a jump table, the disassembly (`scripts/gq.py disasm`) was read instead.

Soft-float helpers used below, identified from their disassembly: `0218beb0` = i2f (signed int to float), `0218be68` = u2f, `0218ae34` = fadd, `0218b9f8` = fdiv, `0218bef8` = fmul, `0218bdb0` = f2d, `0218a13c` = dadd, `0218a704` = dmul, `0218c96c` = ddiv, `0218a688` = u2d, `0218a558` = d2iz (signed truncation; +inf saturates to 0x7fffffff), `0218a5a4` = d2uiz (truncation; negative gives 0).

Object fields: base ATK at `+0x80`, base DEF at `+0x84` (s32, set by `WorldObj::LoadProps` 0x020e216c). Current HP at `+0x78` (s16, read by `WorldObj::GetHP` 0x020e1ad4). Max HP at `+0x7a` (u16) is **100 for every object**: the constructors 0x020e26b8, 0x020e279c, 0x020e2880 and 0x020e29cc write the constant 100, and LoadProps never overwrites it. `SetHP` 0x020e1a84 clamps HP to that maximum. Specials are a bitmask at `+0xf0`, where bit n is ability n in units.csv `abilities_decoded`.

---

## Claim 1: Damage = (atk × 100) / (2 × def); ATK scales with the attacker's current HP and DEF does not; the result is clamped to [0, defender HP]

### Verdict
**WRONG in two details. The core formula is CONFIRMED.**
- At full HP the formula is the same, because max HP is always 100. HP scaling applies to ATK only (CONFIRMED). The exception is a striker with **Frenzy**, which always uses 100.
- There is a **minimum of 1 damage**, not 0.
- Damage is **not** clamped to the defender's HP. The defender's HP is floored at 0 after subtraction instead. The effect is the same, but the reported damage can be larger than the HP that was left.

### ROM evidence
- `FUN_020ead78` (Combat::ComputeStrikeDamage, 368 B), args `(world, striker, target, isCounter, hp)`, literal pool at 0x020eaee8: `0xfffffc19` (= −999, meaning "use current HP") and `0x3fe00000` (the high word of double 0.5).
- ATK: `FUN_020e0ce8` (striker, target, isCounter, dbg). DEF: `FUN_020e0db8` (target, striker, isCounter, dbg).
- Battle driver: `FUN_020ea764` (Combat::ResolveBattle; debug strings 0x021b1c88 "CALCULATE BATTLE…" through 0x021b1f68 "** BATTLE RESULT…", and 0x021b1f9c "%s-%d(%d) attacks %s-%d(%d) - damage: %d").
- The result is applied in `FUN_02116798` state 5 through `SetHP` 0x020e1a84.

### Exact rule
```
int32 StrikeDamage(striker, target, isCounter, int32 hp):
  if (hp < 1 && hp != -999) return 0;            // dead striker deals nothing
  uint32 atk = ATK(striker, target, isCounter);  // see claim 3
  uint32 def = DEF(target, striker, isCounter);
  if (striker is a unit && (striker.specials & (1<<9) /*Frenzy*/))
      hp = striker.maxHP;                         // = 100: ignore wounds
  else if (hp == -999) hp = striker.curHP;
  double d = (0.5 * (double)(uint32)(atk * hp)) / (double)def;   // 32-bit product, unsigned
  int32 dmg = (int32)d;                          // truncate toward 0
  if (dmg < 1) dmg = 1;
  return dmg;
```
This is `max(1, floor(atk × hp / (2 × def)))` with hp in 0..100. At full HP it equals `atk·100/(2·def)`. Edge cases: def = 0 gives +inf, which saturates to 0x7fffffff.

How the HP argument is chosen in `FUN_020ea764`:
- The first strike passes −999, so the striker's current HP at the start of the battle is used.
- The return strike passes the striker's HP **after** it took the first strike (`local_40`/`uVar11`). Counter damage therefore uses reduced HP.
- If that remaining HP is negative, there is no return strike. If it is exactly 0, the return strike deals 0.

Other battle rules in `FUN_020ea764` that affect damage:
- **Counter:** the defender counters only if it is a unit, `FUN_020def44(def, att, 0, 1)` is true (it can reach the attacker), and the defender does **not** have bit 11 (No Counter, 0x800).
- **Strike order:** with a counter, `FUN_020ddabc` (First Strike / Skirmish test) decides who hits first. If both have it, or only the attacker has it, the attacker strikes first. If only the defender has it, the defender strikes first.
- **Rapid Fire** (bit 12, 0x1000) on the attacker gives a second attacker strike. That strike uses the attacker's current or remaining HP and happens only if the attacker's HP is ≥ 0.
- **Zeal** (bit 20, 0x100000) adds +15 HP after the battle, capped at max HP. The HP must be > 0. For the attacker it applies only if a counter happened. For the defender it applies only if the defender is a unit.
- **Final clamp:** `if (attHP < 0) attHP = 0; else if (defHP < 0) defHP = 0;`. Only one side can be negative, so this else-if is harmless.
- **Veteran counter:** both participants get `+0x60` += 1 in `FUN_02116798` case 5 (see claim 4).

---

## Claim 2: Stats are rounded to multiples of 5 somewhere (on display, on each modifier, or on the final stat), by round, floor or ceil

### Verdict
**NOT FOUND.** No combat or stat path rounds to a multiple of 5. The rounding that does exist is shown below.

### ROM evidence / what was searched
- The modified-stat functions `FUN_020e0ce8` and `FUN_020e0db8` (claim 3) round to the nearest integer, as `(uint)(x + 0.5)`. They do not round to 5.
- The bonus sums (`FUN_020ebc14`, `Combat::GetDefenseBonusPct` 0x020eb4e0) and `Player::GetStatModifier` 0x020fc9a8 do plain integer addition. They contain no division and no rounding.
- Display:
  - Battle-preview stat text `FUN_0207cef4` / `FUN_0207d014` → `FUN_0207c4f4` prints the exact value from `FUN_020e0ce8` / `FUN_020e0db8` through the itoa routine `FUN_02037a88`. The colour is red if the value is below the prototype's base, green if above, otherwise white.
  - The unit-info / placement screen `FUN_02092628` → `FUN_0209387c` computes `ceil(base × (100+pct)/100)` in Q8 with the hardware divider (`(x + 0xff) & ~0xff >> 8` at 0x02092968). That is ceil to an integer, not to 5.
- Base ATK/DEF are loaded as plain integers by `WorldObj::LoadProps` 0x020e216c. There is no ×5 or /5 encoding.
- Divide-by-5/10 magic constants: 0x66666667 and 0xCCCCCCCD were scanned in arm9.bin. Each hit maps to a function unrelated to ATK/DEF: timers or formatting, plus `FUN_020cf444`, which compares DEF·HP/10.
- Base stats in the data (units.csv) are multiples of 5. That is a data property, not a code rule.

### Exact rule (the rounding that does exist)
- Combat stats: round half up, done in float32/double (see claim 3). Negative values give 0.
- Building bonus sub-terms: floor (unsigned `×0x51EB851F >> 37`, i.e. /100).
- Unit-info screen: ceil.

---

## Claim 3: Percentage modifiers are summed and then applied once

### Verdict
**CONFIRMED.** One summed percentage per stat is applied once, with round-half-up and a floor of 0.

Two sub-terms are themselves scaled before they enter the sum: building attack/defence bonuses. The arithmetic is float32, which differs from exact integer rounding at .5 boundaries.

### ROM evidence
- `FUN_020e0ce8` (ATK) and `FUN_020e0db8` (DEF). Literal pools at 0x020e0dac and 0x020e0e74: `0x42c80000` = 100.0f and `0x3fe00000` = 0.5 (double high word).
- ATK % sum: `FUN_020ebc14` (Combat::GetAttackBonusPct). Each term is labelled by debug strings 0x021b2290–0x021b2364.
- DEF % sum: `Combat::GetDefenseBonusPct` 0x020eb4e0. Debug strings 0x021b214c–0x021b2278.

### Exact rule
```
uint32 Stat(base_s32 /* +0x80 ATK or +0x84 DEF */, int32 pct):
  float r = (100.0f + (float)pct) / 100.0f;        // fadd, fdiv (float32)
  float v = r * (float)(uint32)base;               // u2f, fmul (float32)
  return (uint32)trunc_unsigned((double)v + 0.5);  // f2d, dadd 0.5, d2uiz: <0 -> 0
```
Because the arithmetic is float32, a few .5 cases come out one lower than integer `(base·(100+pct)+50)/100`. Examples: base 25, pct +6 → 26, not 27. Base 50, pct +5 → 52, not 53. Base 150, pct +15 → 173, which does match. A brute-force over base 0..1000 (step 5) and pct −100..300 found 312 mismatches. A clone should emulate the float32 steps exactly.

**ATK pct** (`FUN_020ebc14(world, att, tgt, isCounter, dbg)`), summed as int:
1. **Unit type bonus** `FUN_020ec0d0(world, att, tgt)` (s16; the table is read from the disassembly because the decompiler lost it). tgtCat = tgt+0x54 if tgt is a unit, else 4 (building). Categories: 0 INF, 1 RGD, 2 CAV, 3 SIEGE.
   - INF vs SIEGE or building: **+33**
   - RGD vs building: **−50**
   - CAV vs INF or RGD: **+33**; CAV vs building: **−50**
   - SIEGE vs building: **+50**
   - otherwise 0
2. **Specials** `Combat::AttackSpecialsPct` 0x020eb110: Desert/Plains Charge +33, Scares Horses +33, Volley (bit 18) +33 if own HP ≥ 50, Woodsman +33, Anti-Cavalry +83. Frenzy (bit 9) adds no % here; it only makes damage use full HP (see claim 1). (Corrected: this line originally listed "Frenzy +33 if HP ≥ 50" and Volley separately, but they are the same test, on mask 0x40000 with debug string "VOLLEY" at 0x021b20dc; see T2.) The target's Causes Fear gives −25.
3. **Research** `FUN_020e1c48`: player stat 4, plus stat 6 if the attacker is a unit and the target is not a unit (bonus vs buildings). Values come from `Player::GetStatModifier` (per category, with a per-unit-type override).
4. **Veteran** vtable+0x58 = `FUN_020cf55c` (claim 4).
5. **Hero power, conditional:** `+0x9c`, if > 0 and the owner's active hero-power condition matches. Condition 4e045a7d: the target is not a unit. Condition 7512a3d0: the target is Mill, Farm or Mine.
6. **Hero effects:** `+0x90`, **only if > 0**.
7. **Building under the attacker** (unit attackers only), `FUN_020cf5a4` → `FUN_020d9a7c` for an attack building (Tower/Castle/TC) on the tile with +0x109 set: `floor(((attack_bonus+0x118) + stat7) * (100 + stat8) / 100)` (unsigned).
8. **Global event:** `world+0x130[owner]` (s16).

**DEF pct** (`Combat::GetDefenseBonusPct(world, att, def, dbg)`):
- If the attacker exists and does not have type-flag bit 1 (vtable+0x34 & 2), the function returns **0**. In other words, non-combat attackers face no DEF bonus. CombatUnit flags = 0x107, TC = 0xc02, plain Unit = 5.
- Otherwise it sums:
  1. **Type bonus**, only if the attacker is a unit: the same table with the roles swapped, `FUN_020ec0d0(world, def, att)`. Example: a CAV defender vs an INF attacker gets +33 DEF.
  2. **Specials** `Combat::DefenseSpecialsPct` 0x020eaef4.
  3. **Research:** stat 5 (`FUN_020e1bcc`).
  4. **Veteran:** vtable+0x58.
  5. **Hero effects:** `+0x94`, **only if > 0**.
  6. **Location bonus** `Combat::GetLocationDefBonus` 0x020ebf60, only if the defender's owner ≠ the player whose turn it is (`*(curPlayer+0x4368)` via 0x020ef9d4 / 0x02101548). It is units only, because it returns 0 for non-units. See claim 5.
  7. Buildings only (defender is not a unit): **+25 per orthogonally adjacent completed Tower**. The neighbour must be type 0xb101fd69 with +0x109 and +0xfc set.
  8. Buildings only: if the defender is the TownCenter, add its own TC value. Otherwise, if `FUN_020db848` holds (vtable+0xa0 == 0 and the type is not TC, Mill, Mine or Farm), add the TC value of every TownCenter among the 8 neighbours. The TC value is `TC vtable+0xa8` = 0x020d2430 = `TC[+0x130] * TC[+0x124]`, where +0x124 is a purchase count incremented by `FUN_020d284c`. The source of +0x130 was not traced. The debug label is "wall bonus".
  9. **Global event:** `world+0x138[owner]` (s16).

Negative values in steps 5 and 6 of the ATK list and step 5 of the DEF list (hero effects at +0x90/+0x94 and the conditional hero power) are discarded by the `> 0` test.

---

## Claim 4: A veteran gets +15% ATK/DEF per ribbon (max 3 ribbons); one ribbon per 3 battles, or per 2 with SEASONED_VETERAN

### Verdict
**CONFIRMED.**

### ROM evidence
- Veteran percentage: `FUN_020cf55c` (vtable slot +0x58 of Unit/CombatUnit, vtables 0x021afc04 and 0x021b1274). It is called by both `FUN_020ebc14` (ATK, "attack bonus from veteran status") and `Combat::GetDefenseBonusPct` ("defense bonus from veteran status").
- Ribbon level: vtable+0x94 = `0x020cf4ec`. It is not in decomp/ and was read from the disassembly.
- Battle counter `+0x60` (u32) is incremented for **both** attacker and defender once per battle in `FUN_02116798` case 5. This happens whether the unit wins, loses or survives.

### Exact rule
```
level(n = obj+0x60, seasoned = obj+0xf0 & 0x2000 /*bit 13*/):
  if (n >= 9 || (seasoned && n >= 6)) return 3;
  if (n >= 6 || (seasoned && n >= 4)) return 2;
  if (n >= 3 || (seasoned && n >= 2)) return 1;
  return 0;
veteranPct = {0, 15, 30, 45}[level]   // added into BOTH the ATK and DEF % sums
```

---

## Claim 5: A building's DEF bonus replaces the terrain DEF bonus rather than adding to it

### Verdict
**CONFIRMED**, with conditions.

### ROM evidence
- `Combat::GetLocationDefBonus` 0x020ebf60. The building value comes from `FUN_020db77c` (Building::GetDefenceBonus). The constant 0x51EB851F is at 0x020db844.

### Exact rule
```
if (!(def is a unit)) return 0;
int32 bonus = terrainDef[tile].defPct (+0x10);
b = building on the tile (BuildingMap::GetBuildingAt, any owner);
if (b && b+0x109) {
  bb = (b+0x109 && b+0xfc) ? (uint32)(((defence_bonus(+0x104) + stat9) * (100 + stat10)) / 100) : 0;  // floor
  if (bb > 0) bonus = bb;          // replaces terrain; a 0 building bonus leaves terrain in place
}
return bonus;
```
- Stats 9 and 10 come from `Player::GetStatModifier` for the building's owner (a flat term and a % term).
- The location bonus is added to the DEF sum only when the defending unit's owner is **not** the player whose turn it is. When the active player's unit takes a counter, it gets no terrain or building DEF.

---

## Suggested rows for notes/functions.md (not written, per task rules)
| address | prog | name | what |
|---|---|---|---|
| 0x020ead78 | arm9 | Combat::ComputeStrikeDamage | max(1, trunc(0.5·atk·hp/def)); hp=-999 → current HP; Frenzy → max HP |
| 0x020ea764 | arm9 | Combat::ResolveBattle | strike order, counter, Rapid Fire, Zeal, HP floor 0 |
| 0x020e0ce8 | arm9 | WorldObj::GetModifiedAttack | (uint)(base·(100+pct)/100 + 0.5), float32 |
| 0x020e0db8 | arm9 | WorldObj::GetModifiedDefense | same for DEF |
| 0x020ebc14 | arm9 | Combat::GetAttackBonusPct | ATK % sum |
| 0x020ec0d0 | arm9 | Combat::UnitTypeBonusPct | INF/RGD/CAV/SIEGE/building table |
| 0x020ec088 | arm9 | Combat::DefTypeBonusPct | type bonus with roles swapped, only vs unit attackers |
| 0x020cf55c | arm9 | Unit::GetVeteranPct | 0/15/30/45 |
| 0x020cf4ec | arm9 | Unit::GetVeteranLevel | 3/6/9 battles (2/4/6 with Seasoned Veteran) |
| 0x020e1c48 | arm9 | WorldObj::GetResearchAttackPct | stat4 (+stat6 vs buildings) |
| 0x020e1bcc | arm9 | WorldObj::GetResearchDefensePct | stat5 |
| 0x020cf5a4 | arm9 | Unit::GetBuildingAttackBonus | attack bonus of the attack building under the unit |
| 0x020d9a7c | arm9 | AttackBuilding::GetAttackBonus | floor((attack_bonus+stat7)·(100+stat8)/100) |
| 0x020db77c | arm9 | Building::GetDefenceBonus | floor((defence_bonus+stat9)·(100+stat10)/100) |
| 0x020e1a7c | arm9 | WorldObj::GetMaxHP | u16 +0x7a (always 100) |
| 0x020e1a84 | arm9 | WorldObj::SetHP | clamp to max; <1 → death |

# T2: Battle sequence and abilities

All addresses are arm9. `decomp/arm9/<addr>.c` holds the decompiled code. Where the decompiler showed a jump table instead of a `return`, the disassembly (`scripts/gq.py disasm`) was read; those returns are all `return 0` unless noted.

Notation:
- `o+0xf0` = specials bitmask (u32). Bit n = ability n. Bits are set by `Unit::LoadSpecials` 0x020cf918 from the `specials` list in each unit file.
- `o+0x54` = unit_type / category (s32): 0 INF, 1 RGD, 2 CAV, 3 SIEGE. Every building file has `unit_type = 4`, and the WorldObj constructors (0x020e26b8, 0x020e279c, 0x020e2880, 0x020e29cc) default it to 4.
- `isUnit(o)` = `vtable+0x34 & 1`.
- `range(o)` = `vtable+0x8c`. For CombatUnit this is 0x020b0364 = `+0x100 attack_range + +0x98`. For a plain Unit it is 0x0207c7e4 = constant 1.
- HP = `WorldObj::GetHP` 0x020e1ad4. Max HP is always 100 (see T1).

Bit → name comes from the string-id table at 0x0219f790 (`UnitInfo::ShowSpecials` 0x02092c14), decoded with `findings/T0/gen/allstrings.txt`:

| bit | mask | name (string id) | units with it (units.csv / heroes.csv) |
|---|---|---|---|
| 0 | 0x1 | Units Only (0xaf8) | Scorpion, Heavy Scorpion |
| 1 | 0x2 | Buildings Only (0xafa) | Battering Ram, Siege Ram, U_Dark_Ram |
| 2 | 0x4 | Desert Charge (0xafc) | Camel, Heavy Camel, Mameluke, Elite Mameluke, Saladin* |
| 3 | 0x8 | Causes Fear (0xafe) | Woad Raider (+Elite), War Elephant (+Elite) |
| 4 | 0x10 | Anti-Cavalry (0xb00) | Spearman, SpearmanSquat, Pikeman, Elite Pikeman, U_Swiss_Pikemen, Minamoto* |
| 5 | 0x20 | Elite Killer (0xb03) | none; never tested in code |
| 6 | 0x40 | Min Range 2 (0xb04) | Trebuchet, U_War_Wolf |
| 7 | 0x80 | Fire then Move (0xb05) | none (the code exists, see "Extra rules") |
| 8 | 0x100 | First Strike (0xb06) | Mangudai (+Elite), Genghis*, C_KublaiKhan, C_MongolChieftain (all RGD) |
| 9 | 0x200 | Frenzy (0xb08) | Berserker (+Elite) |
| 10 | 0x400 | Plains Charge (0xb0c) | Light Cav (+Elite), Knight, Cavalier, Paladin, Knight Templar (+Elite), U_Knights_of_the_Round, Richard*, C_Bertrand, C_Jean, C_Reynald |
| 11 | 0x800 | No Counter (0xb10) | all 10 siege units |
| 12 | 0x1000 | Rapid Fire (0xb13) | Cho-Ku-Nu (+Elite) |
| 13 | 0x2000 | Seasoned Veteran (0xb18) | Samurai (+Elite), C_Takezaki (T1 claim 4) |
| 14 | 0x4000 | Scares Horses (0xb15) | Camel, Heavy Camel, Mameluke (+Elite), Saladin* |
| 15 | 0x8000 | Scout (0xb17) | Scout Cavalry (move cost only, see T0) |
| 16 | 0x10000 | Skirmish (0xb19) | Skirmisher, Elite/Expert Skirmisher, Throwing Axeman (+Elite) |
| 17 | 0x20000 | (string id 0) | none; never tested |
| 18 | 0x40000 | Volley (0xb1b) | Longbowman (+Elite) |
| 19 | 0x80000 | Woodsman (0xb1d) | Throwing Axeman (+Elite) |
| 20 | 0x100000 | Zeal (0xb1f) | Knight Templar (+Elite), C_Reynald |
| 21–25 | | Convert, Heal, Build, Improved Heal, Improved Convert | Monk / Villager / Elite Monk |
| 26 | 0x4000000 | No Move & Attack (0xb12) | 15 units (see that claim) |
| 27 | 0x8000000 | Hero Powers (0xb0b) | the 5 heroes |

(* = every per-age form.) Note: `notes/functions.md` and T1 claim 3 list "Frenzy +33 if HP ≥ 50" in `Combat::AttackSpecialsPct`. That test is on mask 0x40000 = **bit 18 = Volley**, and the debug string it prints is "VOLLEY". Frenzy (bit 9) has no % bonus. (Both have since been corrected.)

---

## Claim 1: Order of a battle: the attacker strikes, then the defender counterattacks if it is alive and able

### Verdict
**CONFIRMED.** The "able" conditions are listed below. "Alive" means HP ≥ 0 after the first strike. A counter at exactly 0 HP is executed but deals 0 damage.

### ROM evidence
- `Combat::ResolveBattle` 0x020ea764 (args: out, world, attacker, defender). Debug strings 0x021b1c88–0x021b1f68 ("Defender can counter attack", "Attacker hits first as normal", …).
- `Combat::ComputeStrikeDamage` 0x020ead78. Its first line is `if (hp < 1 && hp != -999) return 0;`, with −999 at 0x020ead58 / 0x020eaee8.
- Counter eligibility uses `CombatUnit::CanTarget` 0x020def44(defender, attacker, 0, 1), its range test `CombatUnit::InAttackRange` 0x020dece0, and Manhattan distance 0x0215c400.

### Exact rule
All HP values in the battle are local s32 copies. Nothing is written to the objects until the battle command (0x02116798, state 5) calls `SetHP`.
```
aHP = att.HP;  dHP = def.HP;          // pre-battle values
canCounter = isUnit(def)              // buildings (incl. Tower/Castle/TC) never counter
          && CanTarget(def, att, checkRange=0, isCounter=1)
          && !(def+0xf0 & 0x800)      // No Counter
if (!canCounter):
    dHP -= Strike(att→def, isCounter=0, hp=-999 /*att current HP*/)
    if (att has Rapid Fire) dHP -= Strike(att→def, 0, -999)     // see claim 3
else if (FirstStrikeOver(def, att) && !FirstStrikeOver(att, def)):   // claim 2
    aHP -= Strike(def→att, isCounter=1, -999)
    if (aHP >= 0) dHP -= Strike(att→def, 0, aHP)    // attacker hits back with reduced HP
else:
    dHP -= Strike(att→def, 0, -999)
    if (dHP >= 0) aHP -= Strike(def→att, 1, dHP)    // counter uses the defender's reduced HP
    if (aHP >= 0 && att has Rapid Fire) dHP -= Strike(att→def, 0, aHP)
Zeal (claim 4)
if (aHP < 0) aHP = 0; else if (dHP < 0) dHP = 0;
```
`Strike` returns 0 if hp < 1 (unless hp is −999). Otherwise it returns `max(1, trunc(0.5·ATK·hp/DEF))` (T1 claim 1).

`CanTarget(def=self, att=target, checkRange=0, isCounter=1)` 0x020def44 returns 0 if any of these holds:
- same team (`WorldObj::GetTeam`)
- target HP < 1
- target type is `C_Ship` (sdbm 0x4ba9c978 at 0x020df6e8)
- target +0xbc or +0xc0 == 0x399edec9 (a state hash; meaning not traced)
- the target's tile is not visible to self's owner (0x0210c4f0)
- self base ATK (+0x80) == 0
- range: Manhattan distance > `Unit::GetAttackRange` 0x020df710 (base range + terrain range_modifier)
- **Min Range 2** and distance < 2 (claim 13)
- **Units Only** and the target is not a unit; **Buildings Only** and the target is a unit (claims 16–17)

A melee defender therefore cannot counter a ranged attacker standing 2+ tiles away. The rule "melee CAV/SIEGE cannot attack into a tile they can't enter" (`Unit::GetMoveCost` == −1) only applies when isCounter == 0, so it never blocks a counter.

---

## Claim 2: FIRST_STRIKE swaps the order, except against another FIRST_STRIKE unit

### Verdict
**CONFIRMED.** Additions:
- **Skirmish** and **Anti-Cavalry** also grant first strike, in the same test.
- Only the **defender's** first strike changes anything. An attacker with First Strike already hits first.
- When the defender hits first, the attacker loses its **Rapid Fire** second hit.

### ROM evidence
- `Combat::HasFirstStrikeOver` 0x020ddabc(a, b).
- Its caller is 0x020ea764. Debug strings: 0x021b1e18 "Both combatants have First Strike or Skirmish → Attacker hits first", 0x021b1e60 "Defender has First Strike or Skirmish → Defender hits first!!", 0x021b1ea0 "Defender does not have … → Attacker hits first as normal".

### Exact rule
```
FirstStrikeOver(a, b) =
     (a.sp & FIRST_STRIKE(0x100) && !(b.sp & 0x100))
  || (a.sp & SKIRMISH(0x10000) && range(b) == 1 && !(b.sp & 0x100))
  || (a.sp & ANTI_CAVALRY(0x10) && b+0x54 == 2 /*CAV*/)
defenderFirst = canCounter && isUnit(def) && FirstStrikeOver(def, att) && !FirstStrikeOver(att, def)
```
The first test also has a stricter variant that requires `!(b.sp & 0x10000)`, but the third clause makes it redundant. Consequences:
- First Strike vs First Strike: the attacker goes first.
- A Pikeman or Spearman defending against **any unit_type-2 attacker** hits first. No CAV unit has First Strike (Genghis and Mangudai are RGD).
- A Skirmisher or Throwing Axeman defending against a range-1 attacker without First Strike hits first.

---

## Claim 3: RAPID_FIRE adds an extra attacker hit after the counter

### Verdict
**CONFIRMED.** Details:
- The extra hit also happens when there is **no** counter (two consecutive hits).
- It does **not** happen when the defender struck first (claim 2).
- After a counter, it needs attacker HP ≥ 0 and uses the attacker's HP after the counter.
- It does not check whether the defender is still alive.

### ROM evidence
0x020ea764: mask `0x1000` at both strike sites. Debug string 0x021b1ef4 "RAPID FIRE: Attacker can strike twice!!". Result flag byte at out[4]+2.

### Exact rule
See the pseudocode in claim 1. With no counter, both hits use hp = −999, i.e. the attacker's pre-battle HP. With a counter, the second hit uses `aHP` after the counter and requires `aHP >= 0`. At `aHP == 0` it deals 0. If the defender is already ≤ 0, the extra hit is still computed, and the final clamp sets it to 0.

---

## Claim 4: ZEAL heals +20 HP after a battle against a unit

### Verdict
**WRONG.** The heal is **+15 HP** (`add #0xf` at 0x020eac04 / 0x020eac8c), capped at max HP (100).

### ROM evidence
0x020ea764: mask `0x100000` (bit 20). Strings 0x021b1f20 "ZEAL: heals ATTACKER - new HP = %d" and 0x021b1f44 "ZEAL: heals DEFENDER …". `WorldObj::GetMaxHP` 0x020e1a7c.

### Exact rule
```
if (aHP > 0 && att.sp & 0x100000 && canCounter /*byte sp+0x48*/) { aHP = min(aHP + 15, maxHP); }
if (dHP > 0 && isUnit(def) && def.sp & 0x100000)                 { dHP = min(dHP + 15, maxHP); }
```
- The attacker heals only if the defender **was able to counter**. This is true even when the defender struck first. It is false against a building, a No-Counter unit or an out-of-range unit.
- A Zeal defender heals after every battle in which it survives with HP > 0.
- The heal is applied to the end-of-battle HP, before the final clamp. The amount actually healed is stored at out[6] / out[7] (`15 − overflow`).

---

## Claim 5: FRENZY attacks and counters at full HP until dead

### Verdict
**CONFIRMED.** Frenzy gives no ATK or DEF % bonus. Its only effect is in the damage formula.

### ROM evidence
`Combat::ComputeStrikeDamage` 0x020ead78: `if (isUnit(striker) && striker.sp & 0x200) hp = GetMaxHP(striker);`. Mask 0x200 also appears in the battle-preview UI (0x0207c5a8 / 0x0207c7f4, "HP < 100" icon test) and nowhere else.

### Exact rule
```
if (hp < 1 && hp != -999) return 0;                 // checked FIRST: a dead Berserker deals 0
if (isUnit(striker) && (striker.sp & 0x200)) hp = 100;   // max HP
dmg = max(1, trunc(0.5 * ATK * hp / DEF));
```
This applies to the Berserker's initial strike, its counter and its return strike alike. The damage it takes is unchanged.

---

## Claim 6: ANTI_CAVALRY gives +83% (it looks odd)

### Verdict
**CONFIRMED: +83** (0x53), on **both ATK and DEF**, against unit_type 2 (CAV) only. Anti-Cavalry also grants first strike against CAV (claim 2).

### ROM evidence
- ATK: `Combat::AttackSpecialsPct` 0x020eb110, `if (att.sp & 0x10 && tgt+0x54 == 2) pct += 0x53`. Debug string 0x021b2120 "CAVALRY DEFENSE: + 83 attack strength".
- DEF: `Combat::DefenseSpecialsPct` 0x020eaef4, `if (self.sp & 0x10 && opp+0x54 == 2) pct += 0x53`. Debug string 0x021b2014 "CAVALRY_DEFENSE + 83 defense strength".

### Exact rule
- ATK: +83 when the striker has bit 4 and the target's +0x54 == 2. The ATK check happens inside `isUnit(striker)`.
- DEF: +83 when self (a unit) has bit 4 and the opponent's +0x54 == 2. The opponent must be a unit (early `return 0`).
- It applies on attack and on counter.
- Horse archers, Mangudai and Genghis are unit_type 1 (RGD), so this bonus does not hit them. The "mounted" flag +0xfa is not consulted.

---

## Claim 7: CAUSES_FEAR gives −25% ATK and −25% DEF to the opponent

### Verdict
**CONFIRMED.**

### ROM evidence
- ATK: 0x020eb110, last block: `if (isUnit(tgt) && tgt.sp & 0x8) pct -= 0x19`. Debug string 0x021b1fc8 "CAUSES FEAR: - 25 attack strength".
- DEF: 0x020eaef4: `if (isUnit(self) && opp.sp & 0x8) pct = -0x19`. This is the first term in the function.

### Exact rule
- When striking a Fear unit, any striker gets −25 on its ATK %. This includes a building striker such as a Tower (which calls 0x020ead78 via 0x020d9b64), because this block sits outside the "striker is a unit" check.
- When the opponent has Fear, a unit gets −25 on its DEF %, but only if the opponent is a unit.
- It applies on attack and on counter.
- Two Fear units penalise each other.

---

## Claim 8: DESERT_CHARGE / PLAINS_CHARGE give +33%

### Verdict
**CONFIRMED (+33, 0x21).** The bonus is ATK only, applies only to the initiating strike, and depends on terrain and target conditions.

### ROM evidence
0x020eb110. Debug strings 0x021b2064 "CAMEL CAVALRY: + 33 attack strength" (desert) and 0x021b208c "HORSE CAVALRY: + 33" (plains). The isCounter flag comes from `Combat::GetAttackBonusPct` 0x020ebc14 (`param_4`).

### Exact rule
```
terrain = isCounter ? terrainId(striker tile) : terrainId(target tile)     // = the defender's tile
DESERT_CHARGE (0x4):  !isCounter && terrain in {1 Desert, 11 RoadDesert} && isUnit(tgt) && !(tgt.sp & 0x4)   → +33
PLAINS_CHARGE (0x400): !isCounter && terrain in {0 Plains, 10 RoadPlains} && isUnit(tgt) && !(tgt.sp & 0x400) → +33
```
- The tile tested is the **target's** tile, not the charger's own tile.
- Desert Hills (15) and Desert Mountains (16) do not count.
- A charger gets no bonus against a target that has the same charge, and none against buildings.
- No DEF component.
- Both checks sit inside `isUnit(striker)`. Terrain ids come from `Map::LoadTerrainDefs` 0x020e4ba0 (terrain.csv).

---

## Claim 9: SCARES_HORSES gives +33%

### Verdict
**CONFIRMED (+33).** It applies to **ATK and DEF**, and **only against units with Plains Charge** (bit 10). Generic cavalry does not trigger it.

### ROM evidence
- ATK: 0x020eb110, `att.sp & 0x4000 && isUnit(tgt) && tgt.sp & 0x400 → +0x21`. Debug string 0x021b20b4.
- DEF: 0x020eaef4, `self.sp & 0x4000 && isUnit(opp) && opp.sp & 0x400 → +0x21`. Debug string 0x021b203c.

### Exact rule
The bonus is +33 ATK and +33 DEF whenever the opponent unit has Plains Charge, on attack or counter, on any terrain. Camels and Mamelukes get nothing against Scout Cavalry, War Elephants or other Camels, because those lack Plains Charge.

---

## Claim 10: VOLLEY gives +33% when own HP > 50

### Verdict
**WRONG (off by one).** The condition is **HP ≥ 50**: `0x31 < GetHP(striker)`, i.e. HP > 49.

### ROM evidence
0x020eb110, mask 0x40000 (bit 18). Debug string 0x021b20dc "VOLLEY: + 33 attack strength".

### Exact rule
```
if (isUnit(striker) && striker.sp & 0x40000 && WorldObj::GetHP(striker) >= 50) atkPct += 33
```
This is ATK only, and applies on attack and on counter. The HP read is the object's **pre-battle** HP, not the battle-local value. A Longbowman countering after it dropped from 60 to 40 in the same battle still gets the bonus.

---

## Claim 11: WOODSMAN gives +33% in forest

### Verdict
**WRONG (condition).** The +33 value is correct, and it applies to both ATK and DEF. But the forest tile tested is the **defending unit's** tile, not necessarily the Woodsman's own tile.

### ROM evidence
- ATK: 0x020eb110, `att.sp & 0x80000 && terrain == 4 → +0x21`, with terrain chosen as in claim 8 (target tile on attack, own tile on counter). Debug string 0x021b20fc.
- DEF: 0x020eaef4, `self.sp & 0x80000 && terrain == 4 → +0x21`. Debug string 0x021b1ff0. Its terrain is `(activePlayer == owner(self)) ? tile(opponent) : tile(self)`, where activePlayer comes from 0x020ef9d4 / 0x02101548.

### Exact rule
Forest = terrain id 4 only.
- Throwing Axeman **attacking**: +33 ATK and +33 DEF if the **target** stands in forest, wherever the Axeman stands.
- Throwing Axeman **defending** (countering): +33 ATK and +33 DEF if it stands in forest itself.

The DEF bonus requires the opponent to be a unit.

---

## Claim 12: SKIRMISH

### Verdict
**CONFIRMED as a first-strike ability. It has no % modifier.**

### ROM evidence
0x020ddabc (claim 2). Mask 0x10000 in 0x020eb110 only sets display flags (out mask), with no pct.

### Exact rule
A Skirmish unit hits first when it **defends** against an opponent with `range(opp) == 1` that lacks First Strike. As an attacker it already hits first, so the ability changes nothing there.

---

## Claim 13: MIN_RANGE_2

### Verdict
**CONFIRMED.**

### ROM evidence
`CombatUnit::InAttackRange` 0x020dece0: `if (sp & 0x40 && ManhattanDist(self, target) <= 1) return 0` (disasm 0x020dedf0–0x020dee00). Mask 0x40 is also used by target-highlight / AI code (0x020ddb6c, 0x020ddefc, 0x021682d8).

### Exact rule
The unit can target only when `2 <= |dx|+|dy| <= GetAttackRange`. This applies to its own attacks and to its counters. Trebuchet and War Wolf also have No Counter, so they never counter anyway.

---

## Claim 14: NO_MOVE_AND_ATTACK

### Verdict
**CONFIRMED in effect.** Bit 26 itself is **never read by game logic**. It only drives the info-screen icon (0x02092c14). The rule is enforced by the separate per-unit flag `16d6e53e` → CombatUnit+0x104 (can_attack_after_moving). For all 15 units with bit 26 that flag is 0, and for every other unit it is 1 or absent, so the two coincide.

### ROM evidence
- `CombatUnit::CanAttackNow` 0x020dee44.
- `CombatUnit::LoadProps` 0x020df92c (+0x104).
- A grep of decomp/arm9 for 0x4000000 and shifted forms of +0xf0 / [0x3c] finds no test of bit 26.

### Exact rule
```
CanAttackNow(u) = (u+0xf9 /*moved this turn*/ == 0 || u+0x104 != 0) && u.type != C_Ship && u+0x80 /*ATK*/ != 0
               && any enemy e with CanTarget(u, e, 0, 0)
```
A clone should key this rule on the data flag, or on bit 26, which is equivalent in this data. Counters are not affected.

---

## Claim 15: NO_COUNTERATTACK

### Verdict
**CONFIRMED.**

### ROM evidence
0x020ea764: `canCounter` requires `(def+0xf0 & 0x800) == 0`.

### Exact rule
A defender with bit 11 never counters. The attacker then gets its strike, plus a Rapid Fire second strike if it has one. It does not stop the unit's **opponents** from countering it when it attacks. Holders: all 10 siege units.

---

## Claim 16: UNITS_ONLY

### Verdict
**CONFIRMED.**

### ROM evidence
0x020def44 tail (disasm 0x020df678–0x020df6a8): `if (self.sp & 1) return isUnit(target) ? 1 : 0;`.

### Exact rule
The unit can target only units (Scorpion, Heavy Scorpion). This applies to attack and counter.

---

## Claim 17: BUILDINGS_ONLY

### Verdict
**CONFIRMED.**

### ROM evidence
0x020def44 tail (0x020df6ac–0x020df6d8): `else if (self.sp & 2 && isUnit(target)) return 0;`.

### Exact rule
The unit can target only non-units (rams). Rams also have No Counter.

---

## Claim 18: The unit-type vs unit-type advantage table

### Verdict
**CONFIRMED (dumped).** There are 4 unit categories plus building (4). There is no separate table in memory. The table is the jump table in `Combat::UnitTypeBonusPct` 0x020ec0d0 (disasm 0x020ec0d0–0x020ec184).

### ROM evidence
- ATK: `FUN_020ec0d0(world, striker, target)`, called first in `Combat::GetAttackBonusPct` 0x020ebc14 ("unit type bonus: %d") on every strike, attack or counter.
- DEF: `Combat::DefTypeBonusPct` 0x020ec088(world, opp, self) → `0x020ec0d0(world, self, opp)` only if `isUnit(opp)`. It is the first term of `Combat::GetDefenseBonusPct` 0x020eb4e0 ("type bonus: %d").
- Row = `self+0x54`. Column = `target+0x54` if the target is a unit, else 4.

### Exact values (signed s16, added to the % sum)

**ATK % for striker row vs target column** (the DEF % uses the same matrix: row = the unit whose DEF is computed, column = its opponent, which must be a unit):

| row \ col | INF (0) | RGD (1) | CAV (2) | SIEGE (3) | BUILDING (4) |
|---|---|---|---|---|---|
| INF (0) | 0 | 0 | 0 | **+33** | **+33** |
| RGD (1) | 0 | 0 | 0 | 0 | **−50** |
| CAV (2) | **+33** | **+33** | 0 | 0 | **−50** |
| SIEGE (3) | 0 | 0 | 0 | 0 | **+50** |
| BUILDING (4) | 0 | 0 | 0 | 0 | 0 |

How to read it:
- The same row gives a DEF bonus. A CAV unit gets +33 ATK **and** +33 DEF against INF and RGD, whether it attacks or counters. INF gets +33 ATK/DEF against SIEGE.
- The BUILDING column only matters for ATK, because a building opponent gives 0 DEF type bonus (`isUnit(opp)` check). A building's own DEF type bonus is always 0 (row 4).
- A building striker (Tower/Castle/TC) has row 4, so it gets 0.

Related category-based terms outside the matrix:
- Anti-Cavalry +83 vs CAV (claim 6).
- Research stat 6 is added to ATK only when the striker is a unit and the target is not (`WorldObj::GetResearchAttackPct` 0x020e1c48(obj, vsBuilding)). Flaming Arrows gives RGD +50 (cancels the −50). Sappers gives INF +17, for a total of +50 vs buildings (techs.csv; StatUpgrade kind 7 → stat 6, `StatUpgradeResearchEffect::Apply` 0x020f845c).

Unit categories (units.csv): INF includes Monk, Villager, Joan, Minamoto, C_Ship and C_TradeCart. RGD includes all horse archers, Mangudai and Genghis. CAV includes War Elephant, Camel, Mameluke, Scout Cavalry, Saladin and Richard.

---

## Extra rules found (not in the claim list)

- **HP-dependent specials use pre-battle HP.** Volley and the HP of the first strike use the object's stored HP. The ATK/DEF % are recomputed on every strike (0x020ead78 → 0x020e0ce8 / 0x020e0db8), but HP is written back only in 0x02116798 state 5.
- **Terrain specials are judged on the defender's tile.** This covers Charges, Woodsman ATK and Woodsman DEF (claims 8 and 11). The DEF-side choice uses "the unit not owned by the active player" (0x020eaef4).
- **Buildings never counter.** `canCounter` requires `isUnit(def)`.
- **FIRE THEN MOVE (bit 7).** After the battle, the command 0x02116798 calls `vtable+0x54(attacker, 1)` (marks the attacker's turn done; med confidence), **unless** the attacker has bit 7. Then it logs 0x021b54c4 "attacker has special FIRE THEN MOVE" and clears +0xfc instead (0x020cf434), so the unit can still act. No unit in the data has bit 7.
- **Elite Killer (bit 5) and bit 17** are never tested. They are dead abilities.
- **Melee CAV/SIEGE attack-into-tile rule.** When initiating (isCounter == 0), a unit with range (+0x100) == 1 and category 2 or 3 cannot attack a target on a tile where `Unit::GetMoveCost` == −1 (e.g. a unit in a Swamp for cavalry) (0x020def44, 0x020df5f0–0x020df674).
- **C_Ship** (0x4ba9c978) can never be targeted (0x020def44) and can never attack (0x020dee44).
- **Display-only flags.** 0x020eb110 / 0x020eaef4 also OR "triggered" flags into an out mask for battle popups ("Desert Charge!", "Zeal!" …, string ids 0xafd–0xb20). They do not affect numbers.
- Result struct of 0x020ea764: out[0..1] start HP att/def, [2..3] final HP, [4] flags byte0 = defender countered, byte1 = defender hit first, byte2 = rapid fire after a counter; [5] defender HP before the rapid-fire hit; [6..7] Zeal heal amount att/def.

---

## Newly identified functions (address | name | what it does)

| address | name | what it does |
|---|---|---|
| 0x020ddabc | Combat::HasFirstStrikeOver | (a,b): a FS & b !FS; or a Skirmish & range(b)==1 & b !FS; or a Anti-Cav & b CAV |
| 0x020def44 | CombatUnit::CanTarget | (self,target,skipRangeCheck,isCounter): team/HP/visibility/ATK≠0/range/MinRange2/Units Only/Buildings Only/melee CAV-SIEGE tile test |
| 0x020dece0 | CombatUnit::InAttackRange | Manhattan dist ≤ GetAttackRange, and ≥ 2 with Min Range 2 |
| 0x0215c400 | Map::ManhattanDistance | \|dx\|+\|dy\| of two Q8 positions (in tiles) |
| 0x020b0364 | CombatUnit::GetBaseRange | vtable+0x8c: +0x100 attack_range + +0x98 |
| 0x0207c7e4 | Unit::GetBaseRange | vtable+0x8c for plain units: returns 1 |
| 0x020ec0d0 | Combat::UnitTypeBonusPct | type matrix above (striker row, target col; non-unit = 4) |
| 0x020ec088 | Combat::DefTypeBonusPct | UnitTypeBonusPct(self, opp) if opp is a unit, else 0 |
| 0x020ebc14 | Combat::GetAttackBonusPct | ATK % sum (type, specials(isCounter), research, veteran, hero, building, global) |
| 0x020ea764 | Combat::ResolveBattle | strike order, counter, Rapid Fire, Zeal +15, final clamp |
| 0x020ead78 | Combat::ComputeStrikeDamage | max(1, trunc(0.5·ATK·hp/DEF)); hp<1 → 0; Frenzy → hp = max HP |
| 0x020dea10 | CombatUnit::IsTargetBlocked | stub, always returns 0 (used by InAttackRange) |
| 0x020cf434 | Unit::SetFlagFC | sets byte +0xfc (cleared after a battle by Fire then Move) |

# T3: Economy formulas

Source: arm9 decompilation only. Addresses are arm9 RAM. Player record offsets used throughout: +0x4384 gold, +0x438c food, +0x4380 gold income, +0x4388 food income, +0x4390 age (1 = Dark). These come from the debug print in FUN_020ff428: `"Gold: %d Food: %d  GoldIncome: %d  FoodIncome: %d"` with args +0x4384, +0x438c, +0x4380, +0x4388. "Active player" means world+0x90 (FUN_020ef9d4). `uidiv` means FUN_0218c770 (unsigned integer divide, truncating).

---

## 1. Cost order: percentage reductions are applied before flat reductions

**Verdict: WRONG.** The ROM has no percentage cost reductions at all, for units, buildings or research. Every cost modifier is a flat amount, and all of them are subtracted together.

**ROM evidence**
- `WorldObj::GetFoodCost` 0x020e0794 / `WorldObj::GetGoldCost` 0x020e052c are used for units **and** buildings, and are called by `Player::CreatePaidUnit` 0x020ffe48, repair, demolish and the UI.
- Hero discount: FUN_020d6750 reads hero power record (hero+0x170 + idx·0x3c, idx = s8 hero+0x264) fields +0x26 (food) and +0x24 (gold) as s16 flat amounts.
- Stat 11/12 discount: `Player::GetStatModifier` 0x020fc9a8, filled by `UnitDiscountResearchEffect::Apply` 0x020f7cf4 through `Player::AddStatModifierCell` 0x020fc6dc.
- Research cost: FUN_020f7238 (food) and FUN_020f709c (gold).

**Exact rule**
```
// unit / building (WorldObj::GetFoodCost / GetGoldCost), P = active player
base   = (u16) registry[type].food[P.age-1]          // .gold[...] for gold; registry 0x021a373c +0x14/+0x1c
hero   = 0
if P.hero (+0x43c4) != 0 && hero HP > 0 && hero.activePower.effect == 0x2b5d6281 ("discount")
       && condition met (cond 'tc' 0x00741cef: hero stands on a TownCenter;
                         cond 0x217b79ff: hero stands on Church or Wonder; none: always)
    hero = (s16) power.food (+0x26) / power.gold (+0x24)
stat   = catTable[obj.unit_type(+0x54)][11 or 12]          // flat, summed over all unit_discount effects
       + perTypeOverride[obj.type(+0x58)]                   // added to the category value, not a replacement
cost   = base - hero - stat          // u32 arithmetic, NO clamp at 0 (negative wraps to a huge u32)
```
Research: `cost = max(0, (u16)record.food(+0x12) - (heroFood + stat13))`, and the same for gold with +0x14 / stat14. Here the hero term needs effect 0x13cf512a (research discount, e.g. Genghis "Patron of the Arts"). Research costs **are** clamped at 0. Unit and building costs are not.

Nothing in these paths multiplies by a percentage, so there is no ordering. The Market hire surcharge (`Building::GetHireGoldSurcharge` 0x020dc42c, 50 − stat16) is flat as well.

---

## 2. Repair cost = ceil(build_cost × missing_hp / 100). Base or civ-adjusted cost?

**Verdict: WRONG on rounding (the ROM truncates, it does not use ceil). build_cost is the adjusted cost.** It is the cost for the active player's current age, minus civ-tech and other `unit_discount` stats, minus any active hero discount. It is not the base or the Dark-age cost.

**ROM evidence**
- FUN_020dc194 (repair food) and FUN_020dc144 (repair gold): `uidiv(GetFoodCost(bld) * (maxHP - HP), maxHP)`.
- maxHP is u16 +0x7a (FUN_020e1a7c). It is set to 100 in every WorldObj constructor (0x020e26b8, 0x020e279c, 0x020e2880, 0x020e29cc) and no property key loads it, so maxHP = 100 for every object.
- Affordability check FUN_020dc09c: needs food ≥ repairFood and gold ≥ repairGold.
- Execution FUN_020cb0e0 (called by RepairCommand update 0x02115a6c, vtable 0x021b4e58, typeinfo 0x021b4928 "13RepairCommand"):
  - The building is the completed (+0x109) building on the repairing unit's tile.
  - The player pays food and gold.
  - Building HP is then set to the **repairer's** maxHP (100) via FUN_020e1a84, which clamps it to the building's maxHP.

**Exact rule**
```
missing   = 100 - HP                           // HP = s16 +0x78 (FUN_020e1ad4)
repairF   = (u32)(GetFoodCost(bld) * missing) / 100     // truncating unsigned divide
repairG   = (u32)(GetGoldCost(bld) * missing) / 100
requires  food >= repairF && gold >= repairG
effect    : food -= repairF; gold -= repairG; HP := 100   (always a full repair, one action, 45-tick command phases)
```
GetFoodCost/GetGoldCost index the registry by the **active player's current age**, so the repair price of a building rises when you age up (e.g. registry costs per age). Civ-tech building discounts (e.g. Frank Castle −100/−100, Japanese Mill/Mine −30/−30) and Treadmill Crane lower it.

**Unlisted related rule (demolish refund), FUN_020caa7c, called from FUN_02113020 (DemolishCommand update):**
`refundF = (u32)(HP * GetFoodCost(bld)) / (100*3)`, and the same for gold. The refund is added to the player and the building's HP is set to 0. If the building is a TownCenter, every building returned by FUN_020db24c (its dependent buildings) is also refunded with the same formula and destroyed.

---

## 3. Unit cap = min(7, income / 100). Which income?

**Verdict: WRONG.** The cap uses **total income per turn = gold income + food income**. The formula is different, and 7 is the floor, not a min().

**ROM evidence:** FUN_020fd03c (Player::GetUnitCap), checked by FUN_020fd120 (Player::IsAtUnitCap). FUN_020fd120 counts own live objects whose vtable+0x34 bit0 is set (units, all kinds) and returns `count >= cap`.
- Human UI: FUN_020b1d20 shows string 372 "Reached Unit Cap!".
- AI: FUN_020dc810 `CanTrain() - unit cap hit` (only when player type +0x4378 == 2).

**Exact rule** (disasm 0x020fd03c–0x020fd114):
```
maxCap = (world.numPlayers (+0x8c) > 3) ? 30 : 40
if (s16)P.+0x43ba >= 0:                   // fixed cap set by scenario/map (FUN_020e31e8, FUN_020c4f4c); default -1
    cap = P.+0x43ba
else:
    t   = (s16)(goldIncome(+0x4380) + foodIncome(+0x4388)) - 600
    cap = (s16)( t / 125  (signed, truncates toward zero; magic 0x10624dd3 >>35) + 7 )
cap = (s16)(cap + (s16)P.+0x455a)          // AI cheat bonus, set by SetAICheatsCommand 0x02111e30; 0 normally
if cap > maxCap: cap = maxCap
else if cap < 7: cap = 7
```
So cap = clamp(7 + trunc((income − 600)/125), 7, 40 or 30). Below 725 total income the cap is 7. One more unit for each further 125 income. The maximum of 40 (or 30 with 4 or more players) is reached at 4725 (or 3475) income. The income used is the stored per-turn value computed in section 4.

---

## 4a. Building income scales with current_hp / 100

**Verdict: CONFIRMED in effect, with two details.** The ROM divides by maxHP, which is always 100. It truncates first and then rounds **up to the next multiple of 5**.

**ROM evidence:** `Building::GetFoodIncome` 0x020dcd68 and `Building::GetGoldIncome` 0x020dcc40 (vtable +0x44 food / +0x48 gold). Rounding is FUN_02037e0c. Player totals are summed by FUN_020ff94c (Player::ComputeIncome).

**Exact rule**
```
if !built(+0x109) || !active(+0xfc): income = 0
food: b = (u16)food_income(+0x74)
      if type in {Farm, Mill}: b += (u32)(b * stat20) / 100          // stat20 = Farm/Mill-only % (4e02ec61)
      if b == 0: return 0
      b += (u32)(b * stat18) / 100                                    // stat18 = food %
gold: b = (u16)gold_income(+0x76)
      if type == Mine: b += (u32)(b * stat19) / 100                   // stat19 = mining % (Adv./Shaft Mining)
      if b == 0: return 0
      b += (u32)(b * stat17) / 100                                    // stat17 = gold %
v = (u32)(b * HP) / maxHP(=100)
income = roundUp5(v)          // r = v % 10; r in {0,5}: v; r<5: v-r+5; r>5: v-r+10
```
Percentages are global per player (stats 17–21, `Player::AddGlobalStat` 0x020fc6bc). They add as plain percentage points: Coinage 10 + Banking 5 + Guilds 5 + civ 5 = 25.

Only these buildings contribute (FUN_020ff94c):
- TownCenter and Wonder: food and gold.
- Farm and Mill: food.
- Mine: gold.
- Relics: gold.

```
relicGold = roundUp5( Σ over relics held in an own Church: R + (u32)(R*stat21)/100 ),  R = P.+0x43a0 = 100 (Player ctor 0x0210176c)
goldIncome = relicGold + Σ Mine gold + Σ TC/Wonder gold
foodIncome = Σ TC/Wonder food + Σ Farm food + Σ Mill food
then both += (s16)P.+0x4558 (AI cheat; if negative and larger than the income → income = 0)
at turn start (param_2 != 0): gold += goldIncome; food += foodIncome
```
Base values (T0 buildings.csv): Farm 50 food, Mill 50 food, Mine 150 gold, TC 25 food and 25 gold, Wonder 100 food and 100 gold.

## 4b. Civ resource bonuses: 55 food / 160 gold

**Verdict: WRONG as stated.** These are not civ bonuses. They are the result of the civ's **+5 % income** on a full-HP Farm/Mill (50 → 55 food) and a full-HP Mine (150 → 160 gold), after round-up-to-5.

**ROM evidence:** the civ techs are granted at game start by `GameSetup::ApplyStartResearch` 0x02106214 / 0x02106768 (table 0x021b3a24). Their `income_upgrade` effects (`IncomeUpgradeEffect::Load/Apply` 0x020f8328 / 0x020f8234) are listed in T0 techs.csv:
- British +5 gold (stat17)
- Saracen +5 gold (stat17)
- Frank +5 food (stat18)
- Japanese +5 food (stat18)
- Mongol: no income bonus (its research discount is −15 food / −15 gold, stats 13/14)

**Exact values** (from the formula in 4a, full HP, no other techs):
- +5 % food (Frank, Japanese):
  - Farm 50 → 50 + 250/100 = 52 → **55**
  - Mill 50 → **55**
  - TC 25 → 26 → **30**
  - Wonder 100 → **105**
- +5 % gold (British, Saracen):
  - Mine 150 → 150 + 750/100 = 157 → **160**
  - TC 25 → **30**
  - Wonder 100 → **105**
- The bonus applies to every income building of that resource, not only Farm and Mine. Relic gold is not affected, because relics use stat21 only.

The round-up-to-5 can make a small % worth more than its face value (TC 25 → 30 is +20 %).

---

## 5. Market trade rates: base rate and the effect of TRADING, BANKING and GUILDS

**Verdict: CONFIRMED that all three techs improve the rate. Exact values below.** The rate is one symmetric Q8 number: the price of one unit of the resource you buy, paid in the other resource.

**ROM evidence**
- Initial rate: player ctor 0x0210176c / 0x021019e0 sets `+0x439c = 0x280` (640 Q8 = 2.5).
- `TradeRateEffect::Load` 0x020f80c4: `rate = ((int)(v*256.0f) << 4) / 1600` (hardware divider). trade_rate v = 25 for Trading, Banking and Guilds (techs.csv), so each is worth 64.
- `TradeRateEffect::Apply` 0x020f7ff4: `+0x439c -= 64`.
- `Player::GetFoodExchangeRate` 0x020fb278: returns +0x439c − 64 if the player owns at least one live, built (+0x109) and active (+0xfc) Market. Only one −64 is applied, however many Markets you own.
- Buy food: `Player::CanBuyFood` 0x020fd96c and `Player::BuyFood` 0x020fd8c8.
- Buy gold: FUN_020fda84 (Player::CanBuyGold) and FUN_020fd9e0 (Player::BuyGold).

**Exact rule**
```
rate (Q8) = 640 - 64*(#of {Trading, Banking, Guilds} researched) - (owns completed Market ? 64 : 0)
price     = ((s64)rate * ((int)(amount*256.0f))) >> 8 >> 8   == floor(rate*amount/256)
buy food : requires gold >= price; gold -= price; food += amount
buy gold : requires food >= price; food -= price; gold += amount
```
| state | rate Q8 | per unit |
|---|---|---|
| no Market owned | 640 | 2.50 |
| Market | 576 | 2.25 |
| + Trading | 512 | 2.00 |
| + Banking | 448 | 1.75 |
| + Guilds | 384 | 1.50 |

The rate has no lower clamp, but with these values it cannot drop below 384. Banking and Guilds also add +5 gold % each and Coinage +10 gold % (section 4a). There is no separate sell price and no fee: both directions use the same rate.

---

## Summary
| # | claim | verdict |
|---|---|---|
| 1 | % before flat cost reductions | WRONG (no % reductions exist; all flat, no clamp for unit/building costs) |
| 2 | repair = ceil(cost·missing/100); which cost | WRONG (truncating division; cost is the age- and civ-adjusted cost) |
| 3 | unit cap = min(7, income/100) | WRONG (clamp(7 + trunc((gold+food income − 600)/125), 7, 40/30)) |
| 4a | income scales with HP/100 | CONFIRMED (HP/maxHP with maxHP = 100, then round up to a multiple of 5) |
| 4b | civ bonuses 55 food / 160 gold | WRONG (these are +5 % food/gold civ-tech results on Farm/Mill and Mine) |
| 5 | market rates, TRADING/BANKING/GUILDS | CONFIRMED (640 Q8 base, −64 Market, −64 per tech) |

## Newly identified functions
| address | name | what it does |
|---|---|---|
| 0x020fd03c | Player::GetUnitCap | clamp(7 + trunc((goldInc+foodInc−600)/125) or fixed +0x43ba, + cheat +0x455a, 7, 40 (≤3 players) / 30) |
| 0x020fd120 | Player::IsAtUnitCap | counts own live units (vtable+0x34 bit0) and returns count >= cap |
| 0x020ff94c | Player::ComputeIncome | sums TC/Wonder/Farm/Mill/Mine incomes plus relic gold into +0x4380/+0x4388; if param_2 is set, adds them to the stockpile |
| 0x02037e0c | RoundUpTo5 | rounds a u32 up to the next multiple of 5 |
| 0x0218c770 | __udivsi3 | unsigned integer divide |
| 0x020dc194 | Building::GetRepairFoodCost | GetFoodCost·(maxHP−HP)/maxHP, truncating |
| 0x020dc144 | Building::GetRepairGoldCost | GetGoldCost·(maxHP−HP)/maxHP, truncating |
| 0x020dc09c | Building::CanAffordRepair | owner food/gold >= repair costs |
| 0x020cb0e0 | Villager::DoRepair | pays the repair cost and sets the building on the villager's tile to full HP |
| 0x02115a6c | RepairCommand::Update | 45-tick phases: phase 0 → DoRepair, phase 1 → refresh |
| 0x020caa7c | Building::Demolish | refund HP·cost/300 per resource and kill the building; a TownCenter also takes its dependent buildings |
| 0x020fd9e0 | Player::BuyGold | food −= floor(rate·amount/256), gold += amount |
| 0x020fda84 | Player::CanBuyGold | food >= floor(rate·amount/256) |
| 0x020d6750 | HeroPower::GetActiveDiscount | active hero power's s16 food (+0x26) / gold (+0x24), if the tc / Church-Wonder condition is met |
| 0x020f7238 | ResearchDB::GetFoodCost | max(0, food − heroFood − stat13) |
| 0x020f709c | ResearchDB::GetGoldCost | max(0, gold − heroGold − stat14) |
| 0x0210176c | Player::ctor | initial values: exchange rate 640 Q8, relic gold 100, unit cap override −1, gold/food 1500 |
| 0x021019e0 | Player::ctor2 | identical initializer (second constructor variant) |
| 0x020e1a84 | WorldObj::SetHP | sets HP clamped to maxHP (+0x7a); HP < 1 → vtable+0x5c (death) |
| 0x020e1a7c | WorldObj::GetMaxHP | u16 +0x7a (always 100) |
| 0x020ef9d4 | World::GetActivePlayer | player at index world+0x90 (0 if −1) |
| 0x020efaf8 | World::GetNumPlayers | world+0x8c |
| 0x02111e30 | SetAICheatsCommand::Execute | sets player +0x4558 (income cheat) and +0x455a (unit cap cheat) |
| 0x020e31e8 | Scenario::LoadPlayerSettings | per-player keys: fixed unit cap +0x43ba, +0x43bc, start age +0x4390, start research |
| 0x020dc810 | Building::CanTrain | active, built, tile free; AI player: unit cap; has trainables |

# T4: Civilization data (per-civ cost deltas, elite variants, Mongol research discount)

All values were read from ROM data file `rom/data/2f724a3a` (game file 0x72c, the research DB, loaded by `ResearchDB::Load` 0x020f7574) and the unit registry at arm9 `0x021a373c` (116 x 0x34 bytes; +0 = sdbm(name), +0x14 u16 food[4], +0x1c u16 gold[4]). Code paths are cited by address. The parser used is `findings/T0/gen/py/tree.py`. File offsets below are byte offsets into `rom/data/2f724a3a`.

## How civ deltas are applied (common mechanism for all claims)

1. **Grant.** Each civ has one hidden research record with `age_available = 10` and cost 0/0:

   | civ (index = player+0x437c) | research id | string id | record offset |
   |---|---|---|---|
   | 0 Mongol | 7e30854d | 3209 (0x0c89) | 0x36c0 |
   | 1 Saracen | ba0cc516 | 3242 (0x0caa) | 0x3288 |
   | 2 British | 1df2dfe2 | 3086 (0x0c0e) | 0x2df0 |
   | 3 Frank | 3d7b11d3 | 3147 (0x0c4b) | 0x3024 |
   | 4 Japanese | 2b6750f4 | 3188 (0x0c74) | 0x34bc |

   `GameSetup::ApplyStartResearch` 0x02106214 loops over every player. If `world+0x106 != 0`, it reads the civ index (`FUN_0210153c` = player+0x437c) and indexes the u16 table at `0x021b39d0` = {0x0c89, 0x0caa, 0x0c0e, 0x0c4b, 0x0c74}. It then calls `FUN_020fd3c4` (sets the pending research id at player+0x43b0) and `ResearchDB::CompletePlayerResearch` 0x020f68f4, which applies the effects. `GameSetup::ApplyStartResearchScenario` 0x02106768 does the same with the u32 table at `0x021b3a24`. `world+0x106` defaults to 1 in the World ctor 0x020f2db0 and is overwritten from game settings by 0x02072a20, 0x02072e28 and 0x0206b0b4. When it is 0, no civ gets any delta.
2. **Effect load.** `UnitDiscountResearchEffect::Load` 0x020f7e34 (`unit_discount` node):
   - Key `unit` (0x7a312b04) appends the referenced u32 name hash to the list at +8. The list has 16 slots and no bounds check.
   - Key `157fca98` sets the category at +4: INF 0, RGD 1, CAV 2, SIEGE 3, BUILDING 4. The default is 5 (all).
   - `food` → s16 at +0x4c. `gold` → s16 at +0x4e.
3. **Effect apply.** `UnitDiscountResearchEffect::Apply` 0x020f7cf4 (verified in disassembly 0x020f7d7c-0x020f7dc8): for each listed hash it calls `Player::AddStatModifier(player, 11, (s16)food, age 0, category, hash)` and `(player, 12, (s16)gold, 0, category, hash)`. With an empty list, the amount goes into the category base slot instead (type 0). `Player::AddStatModifierCell` 0x020fc6dc stores the amount as a per-type override inside that category's stat-11/12 block: base + 16 (type, amount) pairs + count. A type that is already listed gets the amount added to its existing slot.
4. **Price.** `WorldObj::GetFoodCost` 0x020e0794 and `WorldObj::GetGoldCost` 0x020e052c compute
   `cost = (int)(u16)registry.food[activePlayer.age-1] - heroDiscount - Player::GetStatModifier(activePlayer, 11, obj+0x54 /*unit_type*/, obj+0x58 /*registry hash*/)`. Gold uses the same formula with stat 12.
   - `Player::GetStatModifier` 0x020fc9a8 returns category base + the amount of the **first** override whose type == obj+0x58. If no override matches, it returns the base alone.
   - The result is plain int arithmetic. There is **no clamp and no rounding**.
   - "activePlayer" is `FUN_020ef9d4` (world+0x88 + world+0x90·size), the current player, not the object's owner.
   - The override only matches when the effect's category equals the object's file `unit_type` (key f5e961d5 → obj+0x54, `WorldObj::LoadProps` 0x020e216c). Every civ entry passes this check: all 15 building files have `unit_type = 4`, and every listed unit's `unit_type` matches the category written in its effect.
5. Food delta and gold delta are always equal in the civ data. Registry costs are the same in all 4 age slots for every listed object, so the deltas below hold in every age.

## Claim 1: per-civ discounted / high-priced units and buildings; delta sizes are ±10/20/30/50/100

**Verdict: WRONG on the delta set.**
- The ROM also uses a **75** delta: the Mongol Blacksmith gets −75/−75.
- The size depends on the direction. Every unit discount is exactly −10. Every premium is exactly +20, on units only. Buildings get discounts of −30, −50, −75 or −100. There are no −20 discounts, no +10/+30/+50/+100 premiums, and no building premiums.
- Three of the −50 building entries have **no effect**: Frank, Saracen and Mongol list "Stables" instead of "Stable" (see the Stable row below the table).

**ROM evidence:** `rom/data/2f724a3a`, `unit_discount` nodes at the offsets in the table. The table was decoded with `UnitDiscountResearchEffect::Load` 0x020f7e34 semantics and priced with `WorldObj::GetFoodCost` / `WorldObj::GetGoldCost` 0x020e0794 / 0x020e052c. The base costs come from the registry at 0x021a373c and are the same in all 4 ages.

**Exact values.** "Delta" is the change to the price (stored amount negated). "Cost" is base food/gold → civ-adjusted food/gold, before any other research or hero discount.

| civ | kind | object (registry hash) | category | delta food / gold | cost (base → civ) | effect node offset |
|---|---|---|---|---|---|---|
| Mongol | discount | Stables (0x3dc6f098) | BUILDING | −50 / −50 | **no registry entry: no effect** (Stable stays 360/240) | 0x3714 |
| Mongol | discount | Blacksmith (0x2ed37ee4) | BUILDING | **−75 / −75** | 360/240 → 285/165 | 0x3750 |
| Mongol | discount | Scout_Cavalry (0xafa4e5a9) | CAV | −10 / −10 | 120/30 → 110/20 | 0x378c |
| Mongol | discount | Light_Cavalry (0x306341e1) | CAV | −10 / −10 | 140/35 → 130/25 | 0x378c |
| Mongol | discount | Horse_Archer (0xdb63fc65) | RGD | −10 / −10 | 125/50 → 115/40 | 0x37d4 |
| Mongol | discount | Heavy_Horse_Archer (0x8819e57d) | RGD | −10 / −10 | 180/75 → 170/65 | 0x37d4 |
| Mongol | premium | Knight (0xf6fd452d) | CAV | +20 / +20 | 190/45 → 210/65 | 0x381c |
| Mongol | premium | Cavalier (0x9de43c13) | CAV | +20 / +20 | 260/65 → 280/85 | 0x381c |
| Mongol | premium | Paladin (0xceafb6a3) | CAV | +20 / +20 | 330/80 → 350/100 | 0x381c |
| Mongol | premium | Crossbowman (0x9838ce90) | RGD | +20 / +20 | 125/50 → 145/70 | 0x3870 |
| Mongol | premium | Arbalest (0xd338dbaa) | RGD | +20 / +20 | 180/75 → 200/95 | 0x3870 |
| Mongol | premium | Hand_Cannoneer (0x72d9c3c5) | RGD | +20 / +20 | 205/90 → 225/110 | 0x3870 |
| Saracen | discount | Market (0x5507c89c) | BUILDING | −50 / −50 | 360/240 → 310/190 | 0x32dc |
| Saracen | discount | Stables (0x3dc6f098) | BUILDING | −50 / −50 | **no registry entry: no effect** | 0x32dc |
| Saracen | discount | Horse_Archer | RGD | −10 / −10 | 125/50 → 115/40 | 0x3324 |
| Saracen | discount | Heavy_Horse_Archer | RGD | −10 / −10 | 180/75 → 170/65 | 0x3324 |
| Saracen | discount | Onager (0xdb754372) | SIEGE | −10 / −10 | 60/180 → 50/170 | 0x336c |
| Saracen | discount | Bombard_Cannon (0x2e2ce14b) | SIEGE | −10 / −10 | 85/250 → 75/240 | 0x336c |
| Saracen | discount | Light_Cavalry | CAV | −10 / −10 | 140/35 → 130/25 | 0x33b4 |
| Saracen | premium | Knight | CAV | +20 / +20 | 190/45 → 210/65 | 0x33f0 |
| Saracen | premium | Cavalier | CAV | +20 / +20 | 260/65 → 280/85 | 0x33f0 |
| Saracen | premium | Paladin | CAV | +20 / +20 | 330/80 → 350/100 | 0x33f0 |
| Saracen | premium | Longswordsman (0xda0af888) | INF | +20 / +20 | 130/45 → 150/65 | 0x3444 |
| Saracen | premium | Two_Handed_Swordsman (0x34522f06) | INF | +20 / +20 | 190/65 → 210/85 | 0x3444 |
| Saracen | premium | Champion (0x90a680e9) | INF | +20 / +20 | 250/85 → 270/105 | 0x3444 |
| British | discount | Archery_Range (0x72565174) | BUILDING | −50 / −50 | 360/240 → 310/190 | 0x2e44 |
| British | discount | Church (0xe1c77367) | BUILDING | −50 / −50 | 450/300 → 400/250 | 0x2e44 |
| British | discount | Longswordsman | INF | −10 / −10 | 130/45 → 120/35 | 0x2e8c |
| British | discount | Two_Handed_Swordsman | INF | −10 / −10 | 190/65 → 180/55 | 0x2e8c |
| British | discount | Champion | INF | −10 / −10 | 250/85 → 240/75 | 0x2e8c |
| British | discount | Crossbowman | RGD | −10 / −10 | 125/50 → 115/40 | 0x2ee0 |
| British | discount | Arbalest | RGD | −10 / −10 | 180/75 → 170/65 | 0x2ee0 |
| British | premium | Horse_Archer | RGD | +20 / +20 | 125/50 → 145/70 | 0x2f28 |
| British | premium | Heavy_Horse_Archer | RGD | +20 / +20 | 180/75 → 200/95 | 0x2f28 |
| British | premium | Camel (0x9e03a8d6) | CAV | +20 / +20 | 200/50 → 220/70 | 0x2f70 |
| British | premium | Heavy_Camel (0x0be3d5be) | CAV | +20 / +20 | 275/70 → 295/90 | 0x2f70 |
| British | premium | Onager | SIEGE | +20 / +20 | 60/180 → 80/200 | 0x2fb8 |
| British | premium | Bombard_Cannon | SIEGE | +20 / +20 | 85/250 → 105/270 | 0x2fb8 |
| Frank | discount | Stables (0x3dc6f098) | BUILDING | −50 / −50 | **no registry entry: no effect** | 0x3078 |
| Frank | discount | Castle (0xaa485a18) | BUILDING | −100 / −100 | 900/600 → 800/500 | 0x30b4 |
| Frank | discount | Knight | CAV | −10 / −10 | 190/45 → 180/35 | 0x30f0 |
| Frank | discount | Cavalier | CAV | −10 / −10 | 260/65 → 250/55 | 0x30f0 |
| Frank | discount | Paladin | CAV | −10 / −10 | 330/80 → 320/70 | 0x30f0 |
| Frank | discount | Monk (0x35a39ddf) | INF | −10 / −10 | 50/155 → 40/145 | 0x3144 |
| Frank | discount | Elite_Monk (0xf2d1ba4b) | INF | −10 / −10 | 75/220 → 65/210 | 0x3144 |
| Frank | premium | Camel | CAV | +20 / +20 | 200/50 → 220/70 | 0x318c |
| Frank | premium | Heavy_Camel | CAV | +20 / +20 | 275/70 → 295/90 | 0x318c |
| Frank | premium | Horse_Archer | RGD | +20 / +20 | 125/50 → 145/70 | 0x31d4 |
| Frank | premium | Heavy_Horse_Archer | RGD | +20 / +20 | 180/75 → 200/95 | 0x31d4 |
| Frank | premium | Scorpion (0x1cf620cb) | SIEGE | +20 / +20 | 65/190 → 85/210 | 0x321c |
| Frank | premium | Heavy_Scorpion (0x6d2421e3) | SIEGE | +20 / +20 | 95/265 → 115/285 | 0x321c |
| Japanese | discount | Mill (0x32ad405c) | BUILDING | −30 / −30 | 120/80 → 90/50 | 0x3510 |
| Japanese | discount | Mine (0x32af40d3) | BUILDING | −30 / −30 | 360/240 → 330/210 | 0x3510 |
| Japanese | discount | Spearman (0xfbadfde1) | INF | −10 / −10 | 115/40 → 105/30 | 0x3558 |
| Japanese | discount | Pikeman (0xfaa82e27) | INF | −10 / −10 | 160/55 → 150/45 | 0x3558 |
| Japanese | discount | Elite_Pikeman (0xdfaf22bb) | INF | −10 / −10 | 230/75 → 220/65 | 0x3558 |
| Japanese | discount | Crossbowman | RGD | −10 / −10 | 125/50 → 115/40 | 0x35ac |
| Japanese | discount | Arbalest | RGD | −10 / −10 | 180/75 → 170/65 | 0x35ac |
| Japanese | discount | Hand_Cannoneer | RGD | −10 / −10 | 205/90 → 195/80 | 0x35ac |
| Japanese | premium | Camel | CAV | +20 / +20 | 200/50 → 220/70 | 0x3600 |
| Japanese | premium | Heavy_Camel | CAV | +20 / +20 | 275/70 → 295/90 | 0x3600 |
| Japanese | premium | Knight | CAV | +20 / +20 | 190/45 → 210/65 | 0x3648 |
| Japanese | premium | Cavalier | CAV | +20 / +20 | 260/65 → 280/85 | 0x3648 |
| Japanese | premium | Paladin | CAV | +20 / +20 | 330/80 → 350/100 | 0x3648 |

**"Stables" data bug.** sdbm("Stables") = 0x3dc6f098 and sdbm("Stable") = 0xc941b69b. The registry entry and the Stable building object carry 0xc941b69b, which goes into obj+0x58 through `UnitRegistry::Find` 0x020dfd20. No registry entry has 0x3dc6f098, so `GetStatModifier` never matches the override. **The Frank, Saracen and Mongol Stable discounts do nothing**, and the Stable costs 360/240 for every civ. The research DB spells it correctly ("Stable") in its other building-discount researches (96999412, 002c6620, 0227fd80 Treadmill Crane).

**Non-cost civ effects in the same records:**
- British: `income_upgrade` gold +5 (offset 0x3000).
- Frank: food +5 (0x3264).
- Saracen: gold +5 (0x3498).
- Japanese: food +5 (0x369c).
- Mongol: no income bonus. It gets the research discount instead (claim 3).

## Claim 2: elite/heavy variants (ELITE_PIKEMEN, HEAVY_CAMELS, HEAVY_HORSE_ARCHERS, ELITE_MONKS, HEAVY_SCORPIONS) get the base unit's delta

**Verdict: CONFIRMED (same values), but the mechanism is explicit listing, not inheritance.**

**ROM evidence:**
- Each variant is listed by name in the same `unit_discount` node as its base unit, so it gets the same amount:
  - Elite_Pikeman 0xdfaf22bb: Japanese node 0x3558, −10/−10.
  - Heavy_Camel 0x0be3d5be: British 0x2f70, Frank 0x318c and Japanese 0x3600, +20/+20 each.
  - Heavy_Horse_Archer 0x8819e57d: British 0x2f28 and Frank 0x31d4 +20/+20; Saracen 0x3324 and Mongol 0x37d4 −10/−10.
  - Elite_Monk 0xf2d1ba4b: Frank 0x3144, −10/−10.
  - Heavy_Scorpion 0x6d2421e3: Frank 0x321c, +20/+20.
- `Player::GetStatModifier` 0x020fc9a8 matches only on the exact registry hash (obj+0x58). Nothing walks `upgrade`/promotes_to chains, so an unlisted variant gets **no** delta.

**Exact rule:** the delta applies only to the exact registry types listed. Line members the ROM leaves out, which get no civ delta:
- Elite_Light_Cavalry (0xe88e1875, 195/50) for Mongol and Saracen (only Scout_Cavalry/Light_Cavalry are listed).
- Militia and Man_At_Arms for British and Saracen (only Longswordsman → Champion are listed).
- Archer/Elite_Archer and Skirmisher lines for British, Japanese and Mongol (only Crossbowman, Arbalest and, for Japanese/Mongol, Hand_Cannoneer are listed).
- SpearmanSquat for Japanese.

Promotion on age-up (`Unit::Promote` 0x020cf664) is free, so the delta matters only when a unit is bought.

## Claim 3: Mongol research discount is 15 food / 15 gold

**Verdict: CONFIRMED. It applies to researches only, it is a flat amount, and the result is clamped at 0. Age-ups do not get it.**

**ROM evidence:**
- Mongol Tech record 0x36c0, effect node `b462bc5d` at 0x38c4: `type = Research (0x56674b5b)`, `food = 15`, `gold = 15`.
- `CostModifierEffect::Load` 0x020f7c34: type → +4, s16 food → +8, s16 gold → +0xa.
- `CostModifierEffect::Apply` 0x020f7b5c: if type == Research, `Player::AddGlobalStat(p, 13, food)` and `(p, 14, gold)`. Global stats are at player+0x433c+(s−13)·4 (0x020fc6bc).
- Consumers:
  - Research food cost `FUN_020f7238`, gold cost `FUN_020f709c`.
  - Pay-on-start `FUN_020f6e90` and `FUN_020f6ca0`.
  - UI `FUN_0205facc`.
- Each consumer computes `cost = (int)(u16)record.food(+0x12) − (heroFood + GetStatModifier(p,13,5,0)); if (cost < 0) cost = 0;`. Gold uses +0x14 and stat 14.
- The hero term is non-zero only when the active hero power's effect is 0x13cf512a (`HeroPower::GetActiveDiscount` 0x020d6750).

**Exact rule:**
- `researchFood = max(0, food − 15 − other stat13 − hero)` and `researchGold = max(0, gold − 15 − other stat14 − hero)`. These are int, flat, and clamped at 0.
- Age-up uses the age record's s16 cost (+6/+8) directly in `ResearchDB::CanAgeUp` 0x020f6188, without stats 13/14. **Mongols pay the full 500/1000/1500 for each age.**
- The discount does not touch unit or building costs, which use stats 11/12.

## Additional ROM rules relevant to civ data (not in the claims)

- **No clamp on unit/building prices.** `GetFoodCost`/`GetGoldCost` return `base − hero − stat` with no floor. Only research costs are clamped (see claim 3).
- **Stacking with other researches is additive per type.** Civ deltas sit in the same stat-11/12 per-type slots as later researches, so for example Japanese Mill = 120 − 30 − (amounts from 96999412 / 002c6620 / Treadmill Crane). Category-wide amounts (Conscription etc., empty list → base slot) are added on top of any per-type override.
- **Override capacity is 16 types per category**, with no bounds check (`Player::AddStatModifierCell` 0x020fc6dc, count at block+0x84). The BUILDING category can hold at most 16 distinct types: the 15 types in the three building researches, plus "Stables" for Frank/Saracen/Mongol, or nothing new for British/Japanese because their types are already among the 15. That is exactly 16, so it does not overflow in practice.
- **Price is computed for the active player**, not for the object's owner (`FUN_020ef9d4`, used by both cost functions).
- **Civ bonuses can be switched off.** Civ techs are granted only when `world+0x106 != 0`. It defaults to 1 and is copied from game settings (0x02072a20 / 0x02072e28 / 0x0206b0b4).
- The civ techs have age_available 10, so they never count toward `ResearchDB::CanAgeUp`.

## Summary

| # | claim | verdict |
|---|---|---|
| 1 | delta set ±10/20/30/50/100 (table above) | WRONG: units are −10 (discount) or +20 (premium) only. Buildings are −30/−50/−75/−100 (75 = Mongol Blacksmith). The three "Stables" −50 entries have no effect |
| 2 | elite/heavy variants get the base unit's delta | CONFIRMED (they are listed explicitly; unlisted line members such as Elite_Light_Cavalry get nothing) |
| 3 | Mongol research discount 15 food / 15 gold | CONFIRMED (researches only, flat, clamped ≥ 0; age-ups excluded) |

## Newly identified functions

| address | name | what it does |
|---|---|---|
| 0x020f7e34 | UnitDiscountResearchEffect::Load | parses `unit_discount`: `unit` refs → hash list at +8 (16 slots, count +0x48); 157fca98 category → +4 (INF0 RGD1 CAV2 SIEGE3 BUILDING4, default 5 = all); s16 food +0x4c, gold +0x4e |
| 0x020fd3c4 | Player::SetPendingResearch | stores research string id at player+0x43b0 and maintains the busy counter +0x43ac / flag +0x4398; then ResearchDB::CompletePlayerResearch applies it |
| 0x0210153c | Player::GetCiv | returns player+0x437c (civ index 0 Mongol, 1 Saracen, 2 British, 3 Frank, 4 Japanese) |
| 0x020ef9d4 | World::GetActivePlayer | returns world+0x88 + world+0x90·sizeof(Player), or 0 if world+0x90 == −1 |
| 0x020f7238 | ResearchDB::GetResearchFoodCost | max(0, record food(+0x12) − hero research discount − stat 13) |
| 0x020f709c | ResearchDB::GetResearchGoldCost | max(0, record gold(+0x14) − hero research discount − stat 14) |
| 0x020f6e90 | ResearchDB::PayAndStartResearch | deducts clamped research food/gold from the player (and +0xb0/+0xac of player+0x4360 when player+0x4378 == 2), then Player::SetPendingResearch |

# T5: Hero powers

Source: arm9 decompilation only (`decomp/arm9/*.c`, plus `scripts/gq.py disasm` where noted). All addresses are arm9 RAM. Data values come from the hero property-tree files in `rom/data/`, decoded with `findings/T0/gen/py/tree.py`. They match `findings/T0/heroes.csv`. "Description" means the in-game text (`description` key) quoted in heroes.csv. Each power is checked against that text and against the code that applies it.

## 0. Common machinery (used by every claim below)

### Power record layout
`Hero::LoadProps` 0x020d8f74 (Hero vtable 0x021b0808, slot +0x2c) parses every `hero_power` node into a 0x3c-byte record at `hero + 0x170 + i*0x3c`, i = 0..3, in file order.

| off | key (sdbm hash) | type | meaning |
|---|---|---|---|
| +0x00 | id | hash | name string |
| +0x04 | description | hash | |
| +0x08 | 1c41de96 | hash | condition text |
| +0x0c | icon | hash | |
| +0x10 | instant | u8 | default 1 for record 0 only (0x020d8f74 writes +0x180 = 1 before the loop); 0 for the others (ctor 0x020d94fc zeroes all 4 records) |
| +0x14 | e15689b9 (area) | hash | see "Areas" |
| +0x18 | unit_type | hash | target filter: 0 = any, INF → cat 0, RGD → cat 1, 0x7543cb7b ("non_siege") → cat ≠ 3 |
| +0x1c | effect_type | hash | friendly 0x6c38414b, enemy 0xfc5866a8, self 0x18b7feac, discount 0x2b5d6281, 13cf512a (research discount), 7cfd4349 ("income") |
| +0x20 | def | s16 | |
| +0x22 | att | s16 | |
| +0x24 | gold | s16 | |
| +0x26 | food | s16 | |
| +0x28 | movement | s16 | |
| +0x2a | range | s16 | |
| +0x2c | hp | s16 | |
| +0x2e | special | s16 | |
| +0x30 | condition | hash | a string value such as Saladin's `'tc'` is hashed with sdbm (`FUN_02000d78`, h = h*0x1003f + c) |
| +0x34 | 5b15b64b | hash | never read by power code |
| +0x38 | 37e6621e | hash | compared with 0xdd58eca1 (see "Duration"). No hero file sets this key |

Hero fields: `+0x264` s8 active power index (−1 = none), `+0x265` u8 "power used this turn", `+0x266` u8 "has no powers" (set when the file has no `hero_power` node, e.g. Joan1_Tutorial 288c9e7d), `+0x267` u8 "power animation playing".

Hashes I named by sdbm match (they fit the code, but could be collisions): `self` 0x18b7feac, `adj` 0x3027f8e7, `not_moved` 0x02411407, `income` 0x7cfd4349, `non_siege` 0x7543cb7b, `vs_buildings` 0x4e045a7d.

### Areas (`HeroPower::CollectTargets` 0x020d8300, keyed on record +0x14)
- **de8fe2cb**: the 8 tiles around the hero (dx, dy ∈ {−1, 0, 1}, not (0,0)). **The hero is excluded.**
- **adj** 3027f8e7: the 4 orthogonal tiles (table (1,0), (0,1), (−1,0), (0,−1)). The hero is excluded.
- **9688e2ac**: the hero itself plus the 4 orthogonal tiles.
- **self** 18b7feac: the hero only.
- **sight** cb9aa2bd: `FUN_020d59c4(hero, list, 0, 0)` (disasm 0x020d86f0–0x020d86f8: r2 = r3 = 0, so no team filter). It takes the units on the hero's sight tiles and **excludes the hero**. The tiles come from `FUN_020d6690` → `FUN_020d63e4` → the recursive flood fill `FUN_020d5b0c`. The fill is 4-connected from the hero's tile. Its budget is `sight = sight_points(+0xc4) + Player stat 0` (`FUN_020e1b34`), with no terrain sight bonus. Entering a tile costs `Fov::GetSightCost` 0x0210bbd4: cost −1 blocks, cost 0 makes the tile visible but stops the spread there. All heroes have sight_points 7.
- **key absent**: every live unit on the map (HP > 0 and `vtable+0x34 & 1`), the hero included.

### Target filter (identical in `HeroPower::Apply` 0x020d7074, `HeroPower::IsUsable` 0x020d8b78 and the animation 0x020d6d68)
- The unit_type filter is applied first.
- friendly: `GetOwner(target) == GetOwner(hero)`. Same owner only, so an ally's units are not affected.
- enemy: `GetTeam(target) != GetTeam(hero)`.
- self: target == hero.
- The target must be a unit (`vtable+0x34 & 1`). Buildings are never affected.

### Conditions (`HeroPower::IsConditionMet` 0x020d8858, keyed on record +0x30)
- `tc` 0x00741cef: the building on the hero's tile exists, has HP > 0, has the same owner as the hero and is type TownCenter 0x5d9dfb07.
- 0x217b79ff: the same test, but the building is a Church or Wonder (unused by the 5 heroes).
- `not_moved` 0x02411407: hero `+0xf9` (moved this turn) == 0 (unused).
- 0x97243a14: no unit with the hero's owner on the 8 surrounding tiles (unused).
- Any other value, including absent, 4e045a7d and 7512a3d0: true. Those last two are combat-time conditions (see Apply).

### Activation test (`HeroPower::IsUsable` 0x020d8b78)
`IsConditionMet` must be true. Then:
- effect is not friendly, enemy or self: usable.
- otherwise: usable only if CollectTargets plus the target filter yields **at least one** unit.

The "condition" strings in heroes.csv ("Friendly units are within X's sight" and so on) describe this target requirement. For hero+adjacent and all-map friendly powers, the hero is itself a valid target, so those powers are always usable.

### Apply (`HeroPower::Apply` 0x020d7074; called from `Hero::SetActivePower` 0x020d8d7c)
1. If `IsConditionMet` is false, return and do nothing.
2. effect 7cfd4349 ("income"): with P = the active player (world+0x90):
   - `P.gold(+0x4384) = min(999999, gold + rec.gold)`
   - `P.food(+0x438c) = min(999999, food + rec.food)`
   - The cap is applied in `Player::SetGold` 0x0210137c and `Player::SetFood` 0x0210135c: unsigned compare against 0xf423f.
3. discount and 13cf512a: no immediate action. The discount is read at purchase time while the power is the active one (see Genghis and Minamoto claims).
4. friendly or enemy: for each target T that passes the filter and is a unit:
   - `SetHP(T, (s16)(GetHP(T) + rec.hp))` (`WorldObj::SetHP` 0x020e1a84). It does nothing if T is already at HP ≤ 0. Otherwise the result is clamped to max HP (+0x7a), and HP < 1 kills T (vtable+0x5c).
   - `T+0x94 (hero DEF %) = rec.def`. This is an assignment, not an addition.
   - If `rec.condition` is 4e045a7d or 7512a3d0: `T+0x9c (conditional ATK %) = rec.att` and `T+0x90 = 0`. Otherwise: `T+0x90 (hero ATK %) = rec.att` and `T+0x9c = 0`.
   - `T+0x98 (range bonus) = rec.range`.
   - If `rec.movement > 0`: `T+0xa0 = rec.movement`, then `FUN_020d18d0(T)` sets **remaining MP +0xf7 = movement_points(+0xf6) + stat 3 + T+0xa0** (`FUN_020d17f4`). This refills the unit's MP.
   - `T+0xf5 = (u8)rec.special`. Nothing in decomp reads +0xf5 except save/load and reset.
5. self: the same as friendly, but on the hero only. It adds rather than assigns (+0x98, +0x94, +0x90). Unused by the data.

How the stored values are used in combat (T1 / `Combat::GetDefenseBonusPct` 0x020eb4e0 / `FUN_020ebc14`):
- DEF % adds `+0x94` **only if > 0**. Disasm 0x020eb5e4–0x020eb5f4: `ldr r0,[r10,#0x94]; cmp r0,#0; addgt r8,r8,r0`.
- ATK % adds `+0x90` only if > 0.
- ATK % adds `+0x9c` only if > 0 **and** the attacker's owner's hero still has an active power whose condition is 4e045a7d with the target not a unit, or 7512a3d0 with the target a Mill, Farm or Mine.
- Range: `CombatUnit` range = `+0x100 attack_range + +0x98` (0x020b0364, see T2).
- The percentages enter the float32 damage formula described in T1.

### Duration (end-of-turn reset)
`CompleteTurnCommand` 0x0211494c calls `Player::EndTurnReset` 0x020ff428(active player). That function calls `vtable+0x54(obj, 0)` on every live object the player owns:
- Hero slot 0x020d8ea0 sets `+0x264 = −1` and `+0x265 = 0`.
- `Unit::ResetTurnState` 0x020d0580 sets `+0xf5 = 0xff`.
- `WorldObj::ResetTurnState` 0x020e11f0 zeroes `+0x90, +0x94, +0x98, +0x9c, +0xa0`.
- At the start of that player's next turn, `Player::BeginTurn` 0x021000b8 recomputes MP for all of its units (last loop, `FUN_020d18d0`), so the move bonus does not carry over.

So:
- **ATK, DEF, range and move effects on the hero owner's units last from activation until that player ends the same turn.** They do not protect the units during the opponent's turn.
- Effects written on enemy units are cleared when that enemy ends its own next turn.
- HP changes and gold are permanent one-time changes.
- Discounts last while `+0x264` is set, i.e. until the end of the activating turn.

Re-application code exists but does not fire in normal play:
- 0x020ff428 re-applies when `rec+0x38 == 0xdd58eca1`. This runs after the reset, so it reads index −1. No file sets that key anyway.
- 0x021000b8 re-applies when `instant == 0 && rec+0x38 != 0xdd58eca1`. The index was reset at the previous end of turn.

The `instant` flag therefore has no observable effect with the shipped data.

---

## A1. One power per turn
**Verdict: CONFIRMED.**

**ROM evidence:**
- `HeroPowerCommand::Update` 0x02112cec sets `hero+0x265 = 1` (disasm 0x02112e64–0x02112e6c).
- `Hero::GetActionFlags` 0x020d8ed4 (vtable+0x38) offers action bit 0x20 (0x0219fa80) only if `+0x265 == 0 && +0xc7 == 0`.
- The action menu (`FUN_020b0a68`) adds the hero-power button (id 0x173) only when `flags & 0x20`.
- `+0x265` is cleared only by `Hero::ResetForTurn` 0x020d8ea0(…, 0), the end-of-turn reset.

**Exact rule:**
- At most one activation per turn. One active power at a time (single index `+0x264`).
- Re-selecting the power that is already active does nothing (0x02112e44: `if (idx == hero+0x264) skip`).
- The button is disabled if the hero file has no powers (`+0x266`) or the player flag `+0x43c8` is set (`FUN_020d66d0`).

**Unlisted rule (observed):** the Hero constructor 0x020d94fc / 0x020d95a8 initialises `+0x265 = 1`, and no other writer exists. A newly created hero therefore has its power marked as used until its owner's first end-of-turn reset. I did not check in-game what this means at scenario start.

## A2. Activating a power uses the hero's action
**Verdict: CONFIRMED. Activation ends the hero's turn.**

**ROM evidence:** 0x02112cec, step 1 (disasm 0x02112e4c–0x02112e60): `strb 1,[hero,#0xc8]`, then `vtable+0x54(hero, 1)` with r1 = 1. That is `Hero::ResetForTurn` 0x020d8ea0 → 0x020d3884 → 0x020dda40 → 0x020d0580 → 0x020e11f0, which sets:
- `+0xf9` (moved) = 1
- `+0x105` (attacked) = 1
- `+0xc7` (done) = 1
- `+0xc8` = 1
- `+0x16c`, `+0x16d` = 1

**Exact rule:** after the power resolves, the hero gets none of these action bits:
- move (0x0219fa48 needs `+0xc7 == 0`, `FUN_020d0ca4`)
- attack (0x0219fa8c needs `+0x105 == 0 && +0xc7 == 0`, `FUN_020dda64`)
- power (needs `+0xc7 == 0`)

The command first plays the power animation (`HeroPower::StartAnimation` 0x020d6d68 sets `+0x267` while it plays) and centres the camera. It then applies the power (`Hero::SetActivePower` 0x020d8d7c → `HeroPower::Apply` 0x020d7074).

## A3. The hero can move first, then use a power
**Verdict: CONFIRMED.**

**ROM evidence:**
- `MoveCommand` start 0x021181e4 calls `Unit::SetMoved` 0x020d0b94(unit, 1). This sets only `+0xf9` and subtracts the path cost from `+0xf7`.
- The power bit needs only `+0x265 == 0 && +0xc7 == 0` (0x020d8ed4).
- `MoveCommand::Update` 0x0211781c calls `vtable+0x54(unit, 1)` (end turn) only if command `+0x1d` is set. The UI move builder `FUN_02049888` sets `+0x1d = 1` only when the path was cut short by a tile check (`FUN_0215c5a8` returning 2 or 3).

**Exact rule:**
- Move, then power: allowed.
- An interrupted move ends the hero's turn, so no power after it.
- Conditions are evaluated at the hero's position at activation. For example, a hero can walk onto its own Town Center and then use a `tc` power.

## A4. The hero can attack in the same turn as using a power
**Verdict: WRONG.** Attacking and using a power are mutually exclusive within a turn, in either order.

**ROM evidence:**
- After a power, attack is impossible (A2).
- Before a power: `AttackCommand::Update` 0x02116798 calls `vtable+0x54(attacker, 1)` unless the attacker has special bit 7 "Fire then Move" (`+0xf0 & 0x80`). This sets `+0xc7 = 1`, which removes the power bit (0x020d8ed4). No hero has bit 7 (T2 table).

**Exact rule:**
- One of {attack, power} per turn.
- Moving is allowed before either.
- All hero files set 16d6e53e = 1 (`+0x104` "can attack after moving", `CombatUnit::CanAttackNow` 0x020dee44).

---

## Joan of Arc
Files 62a6f75e (Joan1), a693565f (Joan2), ea7fb560 (Joan3), 90109051 (Joan): the four powers are identical in all four. Joan1_Tutorial 288c9e7d has **no** powers (`+0x266 = 1`).

### J1. Inspiration: "Joan and adjacent units gain 20 Health"
**Verdict: CONFIRMED.**

**ROM evidence:** record `effect_type=friendly, area=9688e2ac, hp=20`; no condition. Apply 0x020d7074.

**Exact rule:**
- Targets: Joan plus own units on the 4 orthogonal tiles. Diagonals are not included.
- Effect: `HP = min(maxHP, HP + 20)`.
- Always usable, because Joan is a target.
- Instant and permanent.

### J2. Divine Purpose: "All friendly units gain 5 Health"
**Verdict: CONFIRMED.**

**ROM evidence:** `friendly, no area key, hp=5`. CollectTargets default branch.

**Exact rule:**
- Targets: every live unit owned by Joan's owner, anywhere on the map, Joan included.
- Effect: `HP = min(maxHP, HP + 5)`.
- Always usable. Instant.

### J3. Blinding Faith: "All enemies in Joan's sight suffer −25% DEF"
**Verdict: WRONG. The power has no combat effect.**

**ROM evidence:** `enemy, area=sight, def=-25`. Apply writes `T+0x94 = −25`, but `Combat::GetDefenseBonusPct` adds +0x94 only when > 0 (disasm 0x020eb5ec `cmp r0,#0`, 0x020eb5f4 `addgt`).

**Exact rule:**
- Usable if at least one enemy-team unit is on a tile in Joan's sight.
- It sets the targets' DEF field to −25 (and their ATK, range and conditional fields to 0, which were already 0), and the combat code ignores negative values.
- Using it still ends Joan's turn and uses up the turn's power.

### J4. Weakened Resolve: "Adjacent and diagonal enemy units lose 25 Health"
**Verdict: CONFIRMED.**

**ROM evidence:** `enemy, area=de8fe2cb, hp=-25`. `WorldObj::SetHP` 0x020e1a84.

**Exact rule:**
- Targets: enemy-team units on the 8 surrounding tiles.
- Effect: `HP = (s16)(HP − 25)`. If HP < 1, the unit is killed (vtable+0x5c).
- Instant. Usable only if at least one such unit exists.

## Genghis Khan
Files 87bbd135, cba83036, 0f948f37, c474d0ba: the powers are identical in all four.

### G1. Patron of the Arts: "Today's research is discounted by −50f / −50g"
**Verdict: CONFIRMED.**

**ROM evidence:**
- Record: `effect_type=13cf512a, food=50, gold=50, condition=tc, instant=0`.
- `ResearchDB::GetFoodCost` 0x020f7238 and `GetGoldCost` 0x020f709c (also 0x020f6ca0, 0x020f6e90) call `HeroPower::GetActiveDiscount` 0x020d6750 when the active player's hero is alive and its active power's effect is 13cf512a.

**Exact rule:**
- Activation needs Genghis on an own, live Town Center.
- For the rest of that turn, every research the player buys costs:
  - `food = max(0, (int)(u16)rec.food − (50 + stat13))`
  - `gold = max(0, (int)(u16)rec.gold − (50 + stat14))`
- At purchase time, 0x020d6750 checks only that the building on Genghis's tile has type TownCenter (no owner or HP check).
- It is not limited to one research.
- It ends at the owner's end of turn.

### G2. Nomadic Travel: "Adjacent and diagonal friendly units gain +5 Move"
**Verdict: CONFIRMED, with unlisted details.**

**ROM evidence:** `friendly, area=de8fe2cb, movement=5`. Apply → `FUN_020d18d0`, `FUN_020d17f4`.

**Exact rule:**
- Targets: own units on the 8 surrounding tiles. **Genghis himself is excluded.**
- Effect:
  - `+0xa0 = 5`
  - remaining MP is reset to `movement_points + stat3 + 5`. This is a full refill.
- A unit that already moved this turn but has not attacked or ended its turn (`+0xc7 == 0`) can move again with the full amount.
- Lasts until the end of the owner's turn.

### G3. Overwhelming Siege: "Friendly units in sight gain +33% ATT vs. buildings"
**Verdict: CONFIRMED.**

**ROM evidence:**
- Record: `friendly, area=sight, att=33, condition=4e045a7d`.
- Apply stores `+0x9c = 33`.
- In `FUN_020ebc14`, the bonus counts only if the target is not a unit and Genghis's active power still has condition 4e045a7d.

**Exact rule:**
- Targets: own units in Genghis's sight. **Genghis is excluded.**
- Effect: +33 ATK % against any building.
- Until the end of the owner's turn.

### G4. Mongol Terror: "Enemy units in sight suffer −25% DEF"
**Verdict: WRONG. No combat effect** (same reason as J3).

**ROM evidence:** `enemy, area=sight, def=-25`; the DEF test is `> 0` (0x020eb5ec).

**Exact rule:** usable if at least one enemy unit is in sight. It writes −25 to their +0x94, which is ignored. It still costs Genghis's turn.

## Minamoto Yoshitsune
Files 951bb744, d9081645, 1cf47546, 3bef76eb: the powers are identical in all four.

Data quirk: his `specials` list has only Anti-Cavalry (no bit 27 "Hero Powers"). The powers still work, because they are bound to the Hero class (registry class 0x4818f01a → vtable 0x021b0808), not to the special bit. No power code reads +0xf0.

### M1. Pillage: "All friendly units gain +50% ATT vs. Mills, Mines, Farms"
**Verdict: CONFIRMED.**

**ROM evidence:**
- Record: `friendly, no area, att=50, condition=7512a3d0`.
- Apply stores `+0x9c = 50`.
- `FUN_020ebc14` adds it only if the target is not a unit and is of type Mill 0x32ad405c, Farm 0xe9131096 or Mine 0x32af40d3.

**Exact rule:**
- Targets: all own units on the map, Minamoto included.
- Effect: +50 ATK % against Mill, Farm or Mine.
- Always usable. Until the end of the owner's turn.

### M2. Warrior Code: "Today, units are trained at a discount of −20f / −20g"
**Verdict: CONFIRMED, plus an unlisted scope.**

**ROM evidence:**
- Record: `discount, food=20, gold=20, condition=tc, instant=0`.
- `WorldObj::GetFoodCost` 0x020e0794 and `GetGoldCost` 0x020e052c subtract the active hero's discount when its effect is 0x2b5d6281.

**Exact rule:**
- Activation needs Minamoto on an own, live Town Center.
- For the rest of the turn, `cost = (u16)base[age−1] − 20 − stat11/12`. This is unsigned arithmetic **with no clamp** (T3).
- At purchase, only the building type under Minamoto is re-checked.
- Per T3, these two functions also price **buildings** and repair, so the −20/−20 applies to those as well, not only to trained units.

### M3. Minamoto's Guard: "Adjacent friendly units gain +33% ATT and DEF"
**Verdict: CONFIRMED.**

**ROM evidence:** `friendly, area=adj, att=33, def=33`.

**Exact rule:**
- Targets: own units on the 4 orthogonal tiles only. Diagonals are not included, and Minamoto is excluded.
- Effect: `+0x90 = 33`, `+0x94 = 33`.
- Usable only if at least one such unit exists.
- Until the end of the owner's turn. The DEF part therefore helps only in battles during that turn, e.g. against counterattacks.

### M4. Inspiring General: "Minamoto and adjacent units gain 15 Health"
**Verdict: CONFIRMED.**

**ROM evidence:** `friendly, area=9688e2ac, hp=15`.

**Exact rule:**
- Targets: Minamoto plus own units on the 4 orthogonal tiles.
- Effect: `HP = min(maxHP, HP + 15)`.
- Always usable. Instant.

## Richard the Lionheart
Files ac1a8e59, f006ed5a, 33f34c5b, 74e08a96: the powers are identical in all four.

### R1. Reckless and Fierce: "Adjacent and diagonal enemy units lose 20 Health"
**Verdict: CONFIRMED.**

**ROM evidence:** `enemy, area=de8fe2cb, hp=-20`.

**Exact rule:**
- Targets: enemy-team units on the 8 surrounding tiles.
- Effect: `HP = (s16)(HP − 20)`. HP < 1 kills.
- Instant. Needs at least one target.

### R2. Superb Leader: "Friendly units in sight gain +25% ATT"
**Verdict: CONFIRMED.**

**ROM evidence:** `friendly, area=sight, att=25`, no condition, so `+0x90 = 25`.

**Exact rule:**
- Targets: own units in Richard's sight. Richard is excluded.
- Effect: +25 ATK % against any target.
- Until the end of the owner's turn.

### R3. Recruit for the Cause: "Today, units are trained at a discount of −20f / −20g"
**Verdict: CONFIRMED** (identical to M2: `discount, food=20, gold=20, condition=tc, instant=0`).

**Exact rule:** as M2, including the building and repair scope and the absence of a clamp.

### R4. Firing Line: "RGD units in sight gain +1 Range"
**Verdict: CONFIRMED.**

**ROM evidence:** `friendly, area=sight, unit_type=RGD, range=1, instant=1`. Apply stores `+0x98 = 1`. CombatUnit range is `+0x100 + +0x98` (0x020b0364).

**Exact rule:**
- Targets: own category-1 (RGD) units in Richard's sight.
- Effect: attack range +1, on top of the terrain range_modifier added by `Unit::GetAttackRange` 0x020df710.
- Until the end of the owner's turn.

## Saladin
Files 3a36d66a, 7e23356b, c20f946c, a95c2e45: the powers are identical in all four.

### S1. Benefactor: "Adds 100g to the treasury"
**Verdict: CONFIRMED.**

**ROM evidence:**
- Record: `effect_type=7cfd4349, gold=100, condition='tc'`. The condition is a string literal that hashes to 0x00741cef.
- Apply 0x020d7074 effect branch 7cfd4349 → `Player::SetGold` 0x0210137c.

**Exact rule:**
- Activation needs Saladin on an own, live Town Center.
- Effect, once: `gold = min(999999, gold + 100)` (u32 compare) and `food += 0`.
- It is not repeated on later turns.

### S2. Rain of Arrows: "Friendly RGD units in sight gain +33% ATT"
**Verdict: CONFIRMED.**

**ROM evidence:** `friendly, area=sight, unit_type=RGD, att=33, instant=1`, so `+0x90 = 33`.

**Exact rule:**
- Targets: own RGD units in Saladin's sight. Saladin (CAV) is excluded.
- Effect: +33 ATK %.
- Until the end of the owner's turn.

### S3. Aura of Invincibility: "Friendly units in sight gain +33% DEF"
**Verdict: CONFIRMED (value). The duration is shorter than the text implies.**

**ROM evidence:** `friendly, area=sight, def=33, instant=1`, so `+0x94 = 33`. It is cleared by 0x020ff428 → 0x020e11f0 when the owner ends the turn.

**Exact rule:**
- Targets: own units in Saladin's sight. Saladin is excluded.
- Effect: +33 DEF %, only for battles during the same turn (e.g. reducing counterattack damage).
- It is gone before the enemy's turn.

### S4. Hit and Run: "Adjacent friendly units gain +2 Move and +25% ATT"
**Verdict: CONFIRMED, with the MP refill detail.**

**ROM evidence:** `friendly, area=adj, att=25, movement=2, instant=1`.

**Exact rule:**
- Targets: own units on the 4 orthogonal tiles. Saladin is excluded.
- Effect:
  - `+0x90 = 25`
  - `+0xa0 = 2`
  - remaining MP is reset to `movement_points + stat3 + 2`. This is a full refill, so units that already moved but have not attacked can move again (see G2).
- Until the end of the owner's turn.

---

## Other unlisted rules found
1. **No stacking.** The fields are assigned, not added. Only one power can be active, and each friendly or enemy power overwrites +0x90, +0x94, +0x98 and +0x9c on its targets. For example, Saladin's Hit and Run sets the targets' DEF bonus to 0.
2. **Same owner only.** Allied players' units (same team, different owner) are never buffed. Enemy powers hit every unit of a different team.
3. **Hero-tile conditions.** The `tc` condition at activation requires the hero's own, live TC. The discount re-check at purchase time accepts any building of type TownCenter under the hero.
4. **AI chooser.** `HeroPower::AIChoosePower` 0x020d8250 returns the first usable power index 0..3 in file order. It skips friendly or enemy powers with att ≤ 0 unless param 2 is set.
5. **Hero conversion (lead only).** Hero::LoadProps first calls 0x020d4540 (named `Monk::LoadProps` in notes), and the hero files contain `convert_rate = 45`. Heroes therefore appear to inherit the Monk conversion code. This is not traced further here.

---

## Newly identified functions
| address | name | what it does |
|---|---|---|
| 0x020d8f74 | Hero::LoadProps | Monk::LoadProps, then parses up to 4 `hero_power` nodes into 0x3c-byte records at +0x170; sets +0x264 = −1, record0.instant = 1, +0x266 = no powers |
| 0x020d94fc | Hero::ctor | zeroes the 4 power records; +0x264 = −1, **+0x265 = 1**, +0x267 = 0; vtable 0x021b0808 (0x020d95a8 is an identical second ctor) |
| 0x020d8858 | HeroPower::IsConditionMet | conditions tc / Church-Wonder (own live building under hero), not_moved (+0xf9 == 0), 97243a14 (no own unit in the 8 neighbours); else true |
| 0x020d8b78 | HeroPower::IsUsable | condition met, and for friendly/enemy/self effects at least one filtered unit target |
| 0x020d7074 | HeroPower::Apply | income: add gold/food (capped 999999); friendly/enemy: HP +=, set +0x94 def, +0x90 or +0x9c att, +0x98 range, +0xa0 move (+ MP refill), +0xf5 special |
| 0x020d8d7c | Hero::SetActivePower | +0x264 = idx; calls Apply unless instant && rec+0x38 == 0xdd58eca1 |
| 0x020d6d68 | HeroPower::StartAnimation | builds the target list and spawns the power effect object; sets +0x267 |
| 0x020d8250 | HeroPower::AIChoosePower | first usable power index for the AI |
| 0x020d8ea0 | Hero::ResetForTurn | vtable+0x54: Unit reset; if arg == 0, +0x264 = −1 and +0x265 = 0 |
| 0x020d8ed4 | Hero::GetActionFlags | vtable+0x38: CombatUnit flags, plus 0x20 (hero power) if +0x265 == 0 && +0xc7 == 0 |
| 0x020d66d0 | Hero::PowersDisabled | +0x266 or player+0x43c8 |
| 0x020d59c4 | HeroPower::CollectSightTargets | units on the hero's sight tiles, excluding the hero; optional team filters |
| 0x020d6690 | Hero::GetSightTiles | computes sight tiles with sight = FUN_020e1b34 |
| 0x020d63e4 | Hero::ComputeSightTiles | clears the sight box and starts the flood fill |
| 0x020d5b0c | Hero::SightFloodFill | recursive 4-neighbour flood fill using Fov::GetSightCost |
| 0x02112cec | HeroPowerCommand::Update | anim, then hero+0xc8 = 1, Reset(hero, 1), +0x265 = 1, SetActivePower |
| 0x020ae568 | FeScreenHeroPower::OnSelect | UI: checks IsUsable and posts HeroPowerCommand(hero, idx) |
| 0x020b0a68 | ActionMenu::Build | adds buttons from GetActionFlags (0x2 attack, 0x20 hero power, …) |
| 0x020ff428 | Player::EndTurnReset | vtable+0x54(obj, 0) on all own live objects; dead hero re-apply path; prints the gold/food debug line |
| 0x021000b8 | Player::BeginTurn | turn-start processing; re-applies non-instant power (dead in practice); recomputes MP of all own units |
| 0x0211494c | CompleteTurnCommand::Execute | calls Player::EndTurnReset for the active player |
| 0x020e11f0 | WorldObj::ResetTurnState | +0xc7, +0xc8 = arg; if arg == 0, zero +0x90, +0x94, +0x98, +0x9c, +0xa0 |
| 0x020d0580 | Unit::ResetTurnState | SetMoved(arg), refill MP, +0xfc = 0, +0xf5 = 0xff on reset, then WorldObj reset |
| 0x020d0b94 | Unit::SetMoved | +0xf9 = arg |
| 0x020d18d0 | Unit::RefillMovePoints | +0xf7 = Unit::GetMaxMovePoints |
| 0x020d17f4 | Unit::GetMaxMovePoints | movement_points(+0xf6) + stat 3 + hero move bonus(+0xa0) |
| 0x020d0e58 | Unit::CanMoveAnywhere | some orthogonal neighbour's move cost ≤ remaining MP |
| 0x020d0ca4 | Unit::GetActionFlags | move / other action bits, all gated on +0xc7 == 0 |
| 0x020dda64 | CombatUnit::GetActionFlags | + attack bit 0x2 if CanAttackNow && +0x105 == 0 && +0xc7 == 0 |
| 0x020e1a84 | WorldObj::SetHP | if HP > 0: set; < 1 → kill (vtable+0x5c); clamp to max HP (+0x7a) |
| 0x020e1b34 | WorldObj::GetSight | sight_points(+0xc4) + stat 0 |
| 0x0210137c | Player::SetGold | +0x4384 = min(v, 999999) |
| 0x0210135c | Player::SetFood | +0x438c = min(v, 999999) |
| 0x02000d78 | Hash::Sdbm | h = h*0x1003f + c |
| 0x021181e4 | MoveCommand::Begin | SetMoved(unit, 1), subtracts path cost from +0xf7 |
| 0x0211781c | MoveCommand::Update | finishes the move; Reset(unit, 1) only if cmd+0x1d (interrupted path) |
| 0x02116798 | AttackCommand::Update | resolves the battle; Reset(attacker, 1) unless Fire-then-Move |

# T6: Unit and building rules

Sources are the arm9 code in `decomp/arm9/` (plus `scripts/gq.py` disassembly where the decompiler lost details) and the ROM data tables used by `findings/T0` (unit registry `0x021a373c`, per-unit property files). Field offsets used below:

| offset | meaning (evidence) |
|---|---|
| obj+0x58 | type hash (sdbm of registry name) |
| obj+0x60 | battle counter, u32 (T1 claim 4, `FUN_02116798`) |
| obj+0x78 / +0x7a | current HP s16 / max HP u16 (`FUN_020e1a7c` reads +0x7a; `WorldObj::SetHP` 0x020e1a84 clamps to it) |
| obj+0xc5 | owner |
| obj+0xc6 | age bits from data key `age_available`, **OR-ed** in on every props load (`WorldObj::LoadProps` 0x020e216c) |
| obj+0xc7 / +0xc8 | "done this turn" flags (`WorldObj::SetDone` 0x020e11f0, vtable +0x54). Action lists test +0xc7 == 0 (for example `FUN_020d0ca4`, Unit vtable +0x38) |
| unit+0xe0 | upgrade (promotes_to) type |
| unit+0xfb | "ready" flag. 0 = trained this turn (set by `Player::CreatePaidUnit`, cleared at the owner's next turn start) |
| bld+0xfc | building active (connected to a live TC / Mill), `Building::SetActive` 0x020dadfc |
| bld+0x109 | building completed, `Building::SetBuilt` 0x020db438 (vtable +0x8c) |
| bld+0x10a | "placed this turn": blocks SetBuilt(1). It is cleared by SetDone(0) (`Building::SetDone` 0x020dba38) |

Object type flags (vtable +0x34): bit0 = unit, bit3 (0x8) = villager/builder (Villager returns 0x80031f, literal at 0x020ca890), TownCenter = 0xc02 (0x020d242c), plain Building = 0x400 (0x020385cc).

Turn structure (relevant parts):
- **End of turn**: `CompleteTurnCommand` start 0x0211494c → `Player::ResetObjectsForTurn` 0x020ff428. This calls SetDone(0) on every live own object, which clears +0xc7/+0xc8 and, for buildings, +0x108/+0x10a.
- **Start of the owner's turn**: `Player::BeginTurn` 0x021000b8. It (1) walks own objects and completes/heals them (details below), (2) then adds income with `FUN_020ff94c(player,1)` (only if player+0x43b7 == 0).

---

## 1a. Promotion on age-up: when does a unit with a promoted form change? (e.g. Archers stay Archers in Castle and become Elite Archers in Imperial)

### Verdict
**CONFIRMED.** The example is right. The rule is driven by each unit's own `age_available` bits, not by a fixed one-step-per-age chain.

### ROM evidence
- `ResearchDB::CompletePlayerResearch` 0x020f68f4. When the finished research is an age record: `player+0x4390 += 1` (also copied to +0x4394). Then, for every live object owned by that player with type flag bit0 (units only), `Unit::ShouldPromoteNow` 0x020cf7f0 → `Unit::ShouldPromote` 0x020cf870 is checked with the **new** age. If it is true, `Unit::Promote` 0x020cf664 runs. Non-units only get the Market hire refresh.
- `Unit::ShouldPromote(unit, age)`: `unit+0xe0 != 0 && (unit+0xc6 & (1 << (age-1))) && !(unit+0xc6 & (1 << age))`.
- `Unit::Promote`: finds the registry entry whose hash equals unit+0xe0. It sets type +0x58 to that entry, calls vtable +0x64(gfx), then reloads the props of the new type's data file through vtable +0x2c (LoadProps).
- Map/scenario start: `FUN_020e35c0` (loader called by `FUN_020e48b0`) loops age = 2..4. For every unit whose owner's age is ≥ that age, it applies ShouldPromote/Promote, so units placed in a later-age start are chained up as well.
- Age bits per type (data key `age_available`, T0 `units.csv` column `age`): Archer 2|3 → Elite_Archer 4; Militia 1 → Man_At_Arms 2 → Longswordsman 3 → Two_Handed_Swordsman 4; Spearman 2 → Pikeman 3 → Elite_Pikeman 4; Skirmisher 2 → Elite_Skirmisher 3 → Expert_Skirmisher 4; Light_Cavalry 2 → Knight 3 → Cavalier 4; Crossbowman 3 → Arbalest; Horse_Archer 3 → Heavy_Horse_Archer; Camel 3 → Heavy_Camel; Monk 3 → Elite_Monk; Castle uniques 3 → Elite 4; U_Welsh_Bowmen 2|3 → Elite_Archer; U_Genoese_Crossbowmen 3 → Arbalest; U_Swiss_Pikemen 3 → Elite_Pikeman.

### Exact rule
```
on age-up completion (newAge = old+1, 2..4), for each own live unit:
    if upgrade != 0 && (ageBits & 1<<(newAge-1)) && !(ageBits & 1<<newAge):
        become upgrade (instant, free, no command/turn cost)
```
- Archer (bits 2,3): Castle (3) has bit 2 and bit 3 → **no** change. Imperial (4) has bit 3, not bit 4 → **Elite_Archer**.
- A unit changes at most one step per age-up. The next step is tested against the new form's bits.
- `WorldObj::LoadProps` **ORs** the new type's age bits into +0xc6 and never clears them. So a promoted unit keeps all earlier bits. This is harmless for chains, because each form's bits are a superset in the right place. It also explains the Joan anomaly in T0: Joan2 has only bit 4, so Joan2 never promotes again.
- No promotion target: Paladin, Champion, Heavy_Scorpion, Siege_Ram and Bombard_Cannon are never reached by promotion (Cavalier, Two_Handed_Swordsman, Scorpion 3|4, Battering_Ram 3|4 and Onager 3|4 have no upgrade or have bit 4 already). They must be trained.
- Unlisted path: a UI action (case 0xb in `FUN_020b1d20`, label is the literal ASCII "Upgrade" added by `FUN_020b0a68` when action-mask bit 0x10000 is set) sends `UpgradeUnitCommand`. Its update `FUN_02114d38` calls `Unit::Promote` directly, with no cost and no age test. The label is an unlocalised literal (localised menu items use string ids via `FUN_02059908`), so this looks like a debug command. Where bit 0x10000 is set was not traced.

---

## 1b. Do HP and battle count carry over on promotion?

### Verdict
**CONFIRMED.** Both carry over.

### ROM evidence
`Unit::Promote` 0x020cf664 only changes +0x58, the graphics (vtable +0x64) and the reloaded props. The props loaders it reaches write only these fields:
- `WorldObj::LoadProps` 0x020e216c: +0x54 unit_type, +0x70 food_cost, +0x72 gold_cost, +0x74/+0x76 incomes, +0x80 attack_strength, +0x84 defence_strength, +0xc4 sight, +0xc6 age bits (OR), +0xca/+0xcb flags, +0xcc.
- `Unit::LoadProps` 0x020d1de0: zeroes and reloads specials +0xf0. It also loads +0xe0 upgrade, +0xe8, +0xec, civ bits +0xf4 (OR), movement +0xf6, +0xfa.
- `CombatUnit::LoadProps` 0x020df92c: +0x100 range, +0x104, +0x108 ammo. `Monk::LoadProps` 0x020d4540: heal +0x164, convert +0x168, resets +0x16c/+0x16d.

None of them touches HP (+0x78/+0x7a/+0x7c) or the battle counter (+0x60).

### Exact rule
Current HP stays as it was (max HP is 100 for all units and is not a data key, so there is nothing to rescale). The battle counter, and therefore the veteran level (3/6/9 battles, `FUN_020cf4ec`), is kept. ATK, DEF, range, move, sight and specials switch to the new form's file values. The unit's "done" state is not changed. Research modifiers are looked up per type hash at use time (`Player::GetStatModifier` 0x020fc9a8), so the new form's per-type research bonuses apply from then on.

---

## 2a. New buildings start at 50 HP

### Verdict
**CONFIRMED.** The value is maxHP >> 1 = 50.

### ROM evidence
`Villager::Build` 0x020cb320 (called from `BuildCommand` update 0x02115ec8 after a 15-tick delay):
1. `Villager::CanBuild`.
2. `Player::CreatePaidUnit` pays the cost.
3. villager+0x10c = 1.
4. `building->SetBuilt(0)` (vtable +0x8c).
5. `building->SetDone(1)`.
6. The building is placed **on the villager's own tile**. For Castle and Wonder, the chosen anchor is used instead.

`Building::SetBuilt(0)` 0x020db438: `+0x109 = 0`, vtable +0x9c (unfinished graphics), `HP = maxHP >> 1`, `+0x10a = 1`.

### Exact rule
`HP = (u16)maxHP >> 1` (100 → 50). The building is not built (+0x109 = 0). An unbuilt building gives no income (`Building::GetFoodIncome` 0x020dcd68 / `GetGoldIncome` 0x020dcc40 return 0 unless built and active; see T3 4a) and cannot train (`Building::CanTrain` 0x020dc810: "CanTrain() - not built or not active"). The building cost is paid in full at placement.

---

## 2b. New buildings work (and earn) from the owner's next turn

### Verdict
**WRONG as an unconditional rule.** Completion at the next turn needs a builder still standing on the building. Otherwise the building stays unfinished until a villager uses "Finish Building".

### ROM evidence
- `Player::BeginTurn` 0x021000b8, object loop (before the income call). For each own building with +0x109 == 0:
  1. Look for a live object with type flag 0x8 (villager) on the building tile (`FUN_020e5f14`). For a 2×2 building (vtable +0xa0 == 1), also check the three footprint tiles from `0x021c2584`.
  2. **No builder found** → `SetDone(1)`. The building stays unbuilt.
  3. **Builder found** → `SetBuilt(1)`. For a TownCenter or Mill whose ring holds orphaned buildings, it is queued instead (see 5b).
- `Building::SetBuilt(1)` 0x020db438: refused while +0x10a != 0 (placed this turn). Otherwise `+0x109 = 1`, vtable +0x68, `HP = HP + (maxHP >> 1)` (clamped to maxHP by `WorldObj::SetHP` 0x020e1a84). It then calls `FUN_020db088` if active. +0x10a is cleared at the end of the placing turn by `Player::ResetObjectsForTurn` 0x020ff428 (from `CompleteTurnCommand` 0x0211494c).
- Manual completion: `FinishBuildCommand` update 0x02115890 (45-tick phases) → `Villager::FinishBuild` 0x020cadb0. It takes the unbuilt building on the villager's tile. For non-TC/Mill it calls `SetBuilt(1)`; for TC/Mill it uses the capture queues. The command marks the villager done. UI string 349 "Finish Building", AI project `FINISH_BUILD` (string 0x021b821c).
- In `Player::BeginTurn`, income `FUN_020ff94c(player,1)` runs **after** the object loop. A building auto-completed there therefore earns income in that same turn-start.

### Exact rule
```
turn N (owner):    villager places building on its own tile: HP = 50, built = 0, placedThisTurn = 1, villager done
end of turn N:     placedThisTurn = 0
start of owner's turn N+1 (BeginTurn, before income):
    if a live villager (flag 0x8) stands on the building (any footprint tile for 2x2):
        built = 1, HP = min(HP + 50, 100)       -> earns income at this same turn start and can train this turn
        (TC/Mill with an orphaned ring: queued; completes after the capture animation, so after income)
    else:
        building marked done; stays unbuilt (HP unchanged, no income, cannot train)
later: any villager standing on it can issue Finish Building (any later turn): built = 1, HP += 50 (cap 100);
       income starts at the following turn start
```
Damage taken while unbuilt is kept: the building completes at (damaged HP + 50), not at 100.

---

## 3. Newly trained units start at 50 HP and can't act that turn

### Verdict
**CONFIRMED.** There is also an unlisted heal at the owner's next turn start.

### ROM evidence
- `Player::CreatePaidUnit` 0x020ffe48 (used by `Building::TrainUnit` 0x020dc1e4 from `TrainCommand` update 0x0211565c). After paying, it calls `obj->SetDone(1)` (vtable +0x54). For units (flag bit0) it also does `player+0x43a4++`, sets `unit+0xfb = 0` and `SetHP(unit, maxHP >> 1)`.
- `Player::BeginTurn` 0x021000b8: for each own unit with +0xfb == 0 and HP > 0, it sets `+0xfb = 1` and `SetHP(unit, HP + (maxHP >> 1))`.
- Units with +0xfb == 0 cannot be converted (`Monk::CanConvert` 0x020d3d74) or healed (`Monk::CanHealTarget` 0x020d3c78).

### Exact rule
```
on training:            HP = maxHP >> 1 (= 50), done = 1 (no move/attack/action this turn), ready(+0xfb) = 0
end of turn:            done cleared
start of owner's next turn: if ready == 0 && HP > 0: ready = 1, HP = min(HP + 50, 100)
```
So a unit that is not attacked reaches 100 HP at the start of its first usable turn. A unit damaged before then gets +50 on top of its damaged HP.

Other training rules (`Building::CanTrain` 0x020dc810 and `Building::CanTrainUnit` 0x020dc4d4):
- The building must be active (+0xfc) and built.
- player+0x43b6 must be set.
- The building's tile must be free of units. A 2×2 building checks the spawn tile from `FUN_020ee9d8`.
- The unit cap is checked here for AI players only. For the human player it is checked by the UI (`FUN_020b1d20` cases 8/9/0x12 → popup string 372 "Reached Unit Cap!").

The unit spawns on the building's tile. After training, the building gets `SetDone(1)` unless its type flags contain 0x800 (`TrainCommand` update 0x0211565c). Only the TownCenter (flags 0xc02) has 0x800, so a TC is not marked done by training. It still cannot train again while the new villager occupies its tile.

---

## 4. Tower DEF bonus: +25% per adjacent Tower, max +50%

### Verdict
**WRONG (the cap).** The +25 per Tower is right, but there is no clamp in the code, and the bonus applies only to buildings.

### ROM evidence
`Combat::GetDefenseBonusPct` 0x020eb4e0. If the defender is not a unit (vtable +0x34 bit0 == 0), it loops over the 4 orthogonal offsets (0,+1), (0,−1), (+1,0), (−1,0) in Q8 tiles. For each, `BuildingMap::GetBuildingAt` 0x0215feac is checked for type `0xb101fd69` (Tower, literal 0x020ebbe4) with `+0x109 != 0` (built) and `+0xfc != 0` (active). If so, `pct += 0x19` (25). The sum is not clamped anywhere in this function. The debug label goes through `DAT_020ebbe8`.

### Exact rule
```
if defender is a building:
    defPct += 25 * (number of the 4 orthogonal neighbours that are a completed, active Tower of ANY owner)
```
- The owner is **not** checked: an enemy Tower next to your building also adds +25 to your building's DEF.
- It applies to any building type, including Towers, TCs, Farms and Mines. Units never get it.
- There is no cap. The theoretical maximum is +100 (4 Towers).
- Placement makes more than +50 unreachable in normal play. A Tower must be diagonal to an own completed TC (`Player::CanPlaceBuilding` 0x020fbb80), and TCs are ≥ 6 apart (see 5a). A tile can therefore touch at most 2 Tower slots, both from the same TC. Example: the TC-orthogonal slot (0,+1) touches Towers at (±1,+1). So +50 is a geometric limit, not a rule. Scenario-placed Towers can exceed it.
- The TC's own "wall bonus" (TC vtable +0xa8 = `TC[+0x130] * TC[+0x124]`, T1) is added separately for the TC itself and for town buildings in its 8-neighbourhood.

---

## 5a. Town Center placement: minimum spacing of 7 tiles

### Verdict
**WRONG.** The minimum is **6** tiles, Manhattan distance. There is a second rule for white flags.

### ROM evidence
`Player::CanPlaceBuilding` 0x020fbb80, TownCenter branch (type 0x5d9dfb07). Its param_7 is always 0 from `Villager::CanPlaceAt` 0x020cbd60 / `Villager::CanBuild` 0x020cbdfc.
- For every live (HP > 0) TownCenter of **any** owner: `if (Map::TileDistance(tc, pos) < 6) reject`. `Map::TileDistance` 0x0215c400 = `|dx| + |dy|` on whole tiles (`>>8` of the Q8 coordinates).
- For every map placeable with type 6 (`PLACEABLE_TOWNFLAG`; the type names come from `Placeable::Create` 0x020c5c08: 0 WHEAT, 1 GOLD, 2 RELIC, 3 RUINS, 4 SHEEP, 5 GOLDBAG, 6 TOWNFLAG, 7 MILLFLAG, 8 BUILDINGFLAG, 9 FARMFLAG): `if (d < 6 && d != 0) return false`.
- UI popup: string 379 "Too close to another TC!" (0x17b in `FUN_020af4a8`).

### Exact rule
```
TC allowed at P only if:
    for every live TC (any player):     |dx|+|dy| >= 6
    for every TOWNFLAG placeable:       |dx|+|dy| == 0  or  >= 6
(plus the generic checks: tile in map/visible, no live enemy object, registry age mask has current age,
 not on a food/gold resource tile, terrain other_buildings_allowed)
```
A TC does **not** need an existing TC (`Villager::CanBuild` skips that test only for TC). Every other building needs an own completed TC.

---

## 5b. TC capture (white-flag rule): what ownership transfers?

### Verdict
**CONFIRMED** that the rule exists. The exact transfer is below.

### ROM evidence
- **TC destroyed**: `TownCenter::OnDestroyed` 0x020d24d4. For every other live, own building within ±1 tile (the 8-neighbourhood) for which `Building::IsTownBuilding` 0x020db848 is true, it calls `SetActive(0)` (vtable +0xa4). If any building was affected, it creates a placeable of type 6 (TOWNFLAG = white flag) at the TC position. IsTownBuilding = 1×1 (vtable +0xa0 == 0; Castle and Wonder return 1) and type not TownCenter/Mill/Mine/Farm, i.e. Barracks, Stable, Archery Range, Blacksmith, Market, Church, Siege Workshop, University and Tower.
- `Building::SetActive(0)` 0x020dadfc: +0xfc = 0. It places a BUILDINGFLAG (type 8) placeable on the building and calls `FUN_020d1d64` on the unit standing there. Inactive buildings earn nothing and cannot train.
- **Mill destroyed**: `ResourceBuilding::OnDestroyed` 0x020d2ed8. If the type is Mill, it drops a MILLFLAG (7) and deactivates the Farms in its 3×3.
- **New TC/Mill completed** (`Villager::FinishBuild` 0x020cadb0, or turn-start auto-completion in `Player::BeginTurn` 0x021000b8):
  - `Building::GetDependents` 0x020db24c collects the 8 neighbours that are **inactive** (+0xfc == 0). For a TC these are town buildings. For a Mill they are Farms on the 4 orthogonal neighbours only.
  - If any dependent has a different owner, the TC/Mill is queued in player+0x44fc (capture). If all dependents are own, it goes to +0x4528 (re-link). If there are none, `SetBuilt(1)` runs at once.
  - `Player::ProcessCaptureQueue` 0x020fdaf8 plays the capture sequence and fills the capture event block at player+0x4370: +0x4374 capturer, +0x4375 previous owner (owner of the first dependent), +0x4376 = isMill. It then calls `SetBuilt(1)`.
- `Building::SetBuilt(1)` 0x020db438, for TC/Mill: for each dependent,
  - if a unit stands on its tile (`FUN_0215ff34`) and that unit's owner ≠ the new TC/Mill owner, `SetHP(unit, 0)` kills it;
  - otherwise `SetOwner(newOwner)` (vtable +0x4c) and `SetActive(1)` (vtable +0xa4).
- `SetActive(1)` also runs `SetDone(0)`, so captured buildings come over not marked done.
- Tutorial strings 1402–1416 describe the same rule ("white flag will mark its place…", "control of all buildings is transferred to the new owner").

### Exact rule
```
TC dies  -> own adjacent (8-neighbour) 1x1 town buildings (not TC/Mill/Mine/Farm/Castle/Wonder) become inactive;
            white flag (TOWNFLAG) placed on the TC tile.
Mill dies -> Farms in its 3x3 become inactive; MILLFLAG placed.
Any player builds and completes a TC on the flag tile (the spacing rule forces exactly the flag tile or >= 6 away),
or a Mill in the old Mill's place:
    for each inactive dependent in the 8-neighbourhood (TC: town buildings; Mill: orthogonal Farms only):
        enemy (any other owner, allies included) unit standing on it: killed (HP = 0)
        building: owner := TC/Mill owner, active := 1, done flags cleared; HP is unchanged
```
What does **not** transfer:
- units elsewhere;
- Mines, Mills and Farms around a TC;
- Castles and Wonders. They are never deactivated by TC loss and never captured;
- any building that is still active;
- resources and research.

Rebuilding your own TC on your own flag uses the same code path. It only re-activates your buildings, with no capture sequence. The capturing TC/Mill completes after the turn's income has been added, so the captured buildings first earn at the next turn start.

---

## 6. Building caps per type and unit caps

### Verdict
**CONFIRMED (answered from ROM).** Only TownCenter, Castle and Wonder have caps. The unit cap is income-based.

### ROM evidence
The checks are made in the human build menu `FUN_020af4a8` (popup string ids in parentheses), and the same functions are called by `FUN_020ad958` and the AI `FUN_02152fd4` / `FUN_02159d84`. `BuildCommand` / `Villager::CanBuild` do not re-check the caps.
- TC: `Player::IsAtTCCap` 0x020fcf48 counts own TCs with HP > 0 (built or not) and returns `count >= Player::GetTCCap` 0x020fcdd8. Popup 378 "Reached TC Cap!".
- Castle: `Player::IsAtCastleCap` 0x020fce54 counts own live Castles, against `Player::GetCastleCap` 0x020fccc8. Popup 339 "Reached Castle cap!".
- Wonder: `Player::IsAtWonderCap` 0x020fcbd4 counts own live Wonders, against `Player::GetWonderCap` 0x020fcbc0. Popup 385 "You may not build a second Wonder!".
- Overrides default to −1 in `Player::ctor` 0x0210176c (+0x43ba, +0x43bc, +0x43be, +0x43c0). Scenario keys are loaded in `Scenario::LoadPlayerSettings` 0x020e31e8 (+0x43ba unit cap, +0x43bc TC cap).
- Units: `Player::GetUnitCap` 0x020fd03c and `Player::IsAtUnitCap` 0x020fd120 (T3 claim 3).

### Exact values
```
TC cap     = (s16)P+0x43bc if >= 0  else  (world.numPlayers(+0x8c) < 4 ? 4 : 3)
Castle cap = (s16)P+0x43be if >= 0  else  number of own TCs with HP>0 AND built(+0x109)
Wonder cap = (s16)P+0x43c0 if >= 0  else  1
blocked when (own live count of that type) >= cap        // TC/Castle/Wonder counts include unfinished ones
Unit cap   = maxCap = (numPlayers > 3) ? 30 : 40
             cap = (s16)P+0x43ba if >= 0 else (s16)(trunc((s16)(goldIncome+foodIncome) - 600) / 125) + 7)
             cap = (s16)(cap + (s16)P+0x455a)               // AI cheat, normally 0
             cap = clamp(cap, 7, maxCap)
blocked when (own live units, all kinds incl. villagers/monks/heroes) >= cap
```
`/125` is signed and truncates toward zero (magic 0x10624dd3 >> 35, then subtracts the sign bit). There is no per-type cap on the other buildings. Their number is limited only by placement: town buildings must be orthogonally adjacent to an own completed TC (4 slots per TC), Towers diagonal to one (4 slots per TC), Farms orthogonal to an own completed Mill, and Mills/Mines on resource tiles.

---

## 7a. Monk healing: HEAL 20%, IMPROVED_HEAL 30%

### Verdict
**CONFIRMED.** The values are a flat HP amount, which equals % only because max HP is 100.

### ROM evidence
`Monk::LoadProps` 0x020d4540: `heal_rate` (key 0xb665e977) → +0x164. Data files: Monk `rom/data/cdc178be` heal_rate = 20; Elite_Monk `rom/data/6f10110a` heal_rate = 30. `Monk::Heal` 0x020d42ac → `WorldObj::AddHP` 0x020e198c → `SetHP(HP + amount)`, clamped to maxHP.

### Exact rule
See 7b for the formula. Eligibility (`Monk::CanHealTarget` 0x020d3c78, used by `Monk::CanHealAny` 0x020d3af0):
- the monk has not healed this turn (+0x16c == 0; set by Heal, cleared by the turn reset through Monk vtable +0x54 = 0x020d3884);
- the target is alive, is not the monk itself, is on the **same team** (allies allowed), and is a unit (flag bit0) with +0xfb set (not trained this turn);
- `WorldObj::IsWithinTiles(target, monkPos, 1)`: Manhattan distance ≤ 1 (literal `mov r1,#1` at 0x020d3d00);
- target HP < 100 (hard-coded 100, not maxHP).

`HealCommand` update 0x021164ec (45-tick phases) heals, then marks the monk done (`SetDone(1)`).

---

## 7b. +5% each from REDEMPTION and ATONEMENT

### Verdict
**WRONG.** Each tech adds **+15 percentage points**, and the bonus is **relative to the monk's base heal**, not +5 HP.

### ROM evidence
- Research DB `rom/data/2f724a3a` (T0 `techs.csv`). Redemption `b8d9a3db` (Castle, Church, 150 food / 450 gold) and Atonement `444bd6a1` (Imperial, Church, 250 food / 750 gold) each hold two StatUpgrade effects: kind 0x4807ebe8 → stat 1, value 15, targets Monk and Elite_Monk, all ages. These are applied by `StatUpgradeResearchEffect::Apply` 0x020f845c → `Player::AddStatModifier` 0x020fc890.
- `Monk::Heal` 0x020d42ac: `amount = base + (u32)(base * GetStatModifier(player, 1, cat, type)) / 100`. The `/100` is the unsigned `umull 0x51eb851f, >>37`.

### Exact rule
```
pct    = player stat 1 for the monk's exact type (0, 15 or 30)
amount = base + (u32)(base * pct) / 100        // unsigned, truncated
HP     = min(HP + amount, maxHP=100)
```
| | no tech | one of Redemption/Atonement | both |
|---|---|---|---|
| Monk (base 20) | 20 | 20 + 3 = **23** | 20 + 6 = **26** |
| Elite Monk (base 30) | 30 | 30 + 4 (4.5 truncated) = **34** | 30 + 9 = **39** |

The modifier is stored per exact type hash (`Player::GetStatModifier`). Both techs list Monk and Elite_Monk explicitly, so both forms get it. A Monk promoted to Elite Monk at Imperial keeps getting it.

---

## 8. Which units each building can train, in each age

### Verdict
**CONFIRMED (answered from ROM).**

### ROM evidence
- Trainable list: `Building::LoadProps` 0x020dd41c reads `units_trainable` into the list at +0xd0 (returned by vtable +0x90 = 0x020385d4). Values are in T0 `buildings.csv`.
- `Building::CanTrainUnit(bld, type)` 0x020dc4d4 requires:
  1. `Building::CanTrain` (built, active, tile free, …);
  2. registry age mask (`0x021a373c` entry +0xc) contains the player's **current** age, or the class is Hero;
  3. `Unit::CivAllowed` 0x020d0414: when world+0x106 (civ mode) is set, a non-zero civ mask must contain the player's civ;
  4. affordable (`FUN_020ffd60`, including the Market surcharge);
  5. not locked (`Player::IsUnitLocked` 0x020e0e80).
- `Player::IsUnitLocked` = `BonusItems::IsLocked` 0x02105760 (bonus-item list at singleton `*0x021c2d20` +0xa6c, loaded from game file 0x72a = `rom/data/9d0f55e6` node 0xb38c0ab5 by `FUN_02104cf0`) **or** `ResearchDB::IsUnitLocked` 0x020f5ebc (registry `locked` set and fewer than 2 unlock points from researched techs).
- The bonus-item list holds exactly the 8 `U_` units: U_Dopplehanders, U_Welsh_Bowmen, U_Mons_Meg, U_Knights_of_the_Round, U_Genoese_Crossbowmen, U_Swiss_Pikemen, U_Dark_Ram, U_War_Wolf (hashes found at file offsets 6884–7220). They stay locked until the profile flag (+0xc per entry, saved by `FUN_02107700`; set for all by the `Cheat - UnlockAllBonusItems` path `FUN_02105870`) is set.
- The Market path in `Building::CanTrainUnit` checks only age and affordability (no civ or lock test). Market hires are covered in T0.

### Exact table
The filter is on the **registry** age mask, not the file `age_available`. The building must also exist in that age (building registry mask). `[civ]` = civ-only (civ mode). `{…}` = locked until the listed research gives 2 unlock points. `‡` = bonus-item unit, locked until unlocked in the profile.

| building (ages) | Dark (1) | Feudal (2) | Castle (3) | Imperial (4) |
|---|---|---|---|---|
| TownCenter (1–4) | Villager | Villager | Villager | Villager |
| Barracks (1–4) | Militia | Man_At_Arms, Spearman | Longswordsman, Pikeman, U_Swiss_Pikemen‡ | Two_Handed_Swordsman, U_Dopplehanders‡, Champion{Arena}, Elite_Pikeman |
| Stable (1–4) | Scout_Cavalry | Scout_Cavalry, Light_Cavalry | Scout_Cavalry, Knight, U_Knights_of_the_Round‡, Camel | Scout_Cavalry, Cavalier, Paladin{Squires}, Heavy_Camel |
| Archery_Range (2–4) | – | Archer, Skirmisher, U_Welsh_Bowmen‡ | Archer, Crossbowman, Elite_Skirmisher, Horse_Archer, U_Genoese_Crossbowmen‡, U_Welsh_Bowmen‡ | Elite_Archer, Arbalest, Expert_Skirmisher, Heavy_Horse_Archer, Hand_Cannoneer{Chemistry} |
| Church (3–4) | – | – | Monk | Elite_Monk |
| Siege_Workshop (3–4) | – | – | Scorpion, Battering_Ram, Onager | Scorpion, Heavy_Scorpion{Siege Engineers}, Battering_Ram, Siege_Ram{Siege Engineers}, Onager, Bombard_Cannon{Siege Engineers + Chemistry, 1 point each}, U_Dark_Ram‡{Siege Engineers}, U_Mons_Meg‡{Siege Engineers + Chemistry} |
| Castle (3–4) | – | – | Samurai[Jap], Throwing_Axeman[Frank], Longbowman[Brit], Mangudai[Mongol], Mameluke[Sar], Longswordsman | Elite_Samurai[Jap], Elite_Throwing_Axeman[Frank], Elite_Longbowman[Brit], Elite_Mangudai[Mongol], Elite_Mameluke[Sar], Two_Handed_Swordsman, U_Dopplehanders‡, Trebuchet{Siege Engineers}, U_War_Wolf‡{Siege Engineers} |
| Market (2–4) | – | hire offers only (T0) | hire offers only | hire offers only |
| Blacksmith, University, Mill, Farm, Mine, Tower, Wonder | nothing | nothing | nothing | nothing |

Notes from the same data:
- The Stable exists from Dark Age and trains Scout_Cavalry in every age (registry masks 1|2|3|4 for both).
- In Castle Age the Archery Range offers plain Archer (not Elite), and Archers become Elite_Archer only at Imperial (claim 1a). Elite_Skirmisher is the Castle-Age skirmisher and Expert_Skirmisher the Imperial one.
- Heroes are in no `units_trainable` list.

---

## Other rules found while checking these claims

1. **Buildings are placed on the builder's own tile.** `Villager::Build` 0x020cb320 uses the villager position, except for Castle and Wonder. `Villager::CanBuild` 0x020cbdfc tests that position.
2. **Enemy Towers boost your buildings.** The Tower DEF bonus does not check the owner (claim 4).
3. **Castle cap = number of completed TCs.** Losing a TC can put you over the cap, but existing Castles are not removed. Only new Castle placement is blocked.
4. **The TC is not marked done by training** (type flag 0x800, `TrainCommand` update 0x0211565c).
5. **Healing and conversion skip units trained this turn** (+0xfb == 0).
6. **Capture kills allied units too.** Any unit whose owner differs from the new TC/Mill owner, standing on a captured building, is killed. Team is not checked.

## Summary

| # | claim | verdict |
|---|---|---|
| 1a | promotion timing (Archer stays Archer in Castle, Elite at Imperial) | CONFIRMED |
| 1b | HP and battle count carry over | CONFIRMED |
| 2a | new buildings start at 50 HP | CONFIRMED |
| 2b | buildings work/earn from the owner's next turn | WRONG (only if a villager is still on it at turn start; otherwise Finish Building is needed) |
| 3 | trained units start at 50 HP and cannot act that turn | CONFIRMED (+50 HP at the next turn start) |
| 4 | Tower +25% per adjacent Tower, max +50% | WRONG (no cap; buildings only; any owner's Tower) |
| 5a | TC spacing 7 | WRONG (Manhattan ≥ 6; flag tile exactly or ≥ 6) |
| 5b | TC capture: what transfers | CONFIRMED (inactive 8-neighbour 1×1 town buildings; Mill → orthogonal Farms) |
| 6 | building and unit caps | CONFIRMED (TC 4/3, Castle = completed TCs, Wonder 1; unit cap formula) |
| 7a | heal 20 / 30 | CONFIRMED (flat HP) |
| 7b | Redemption/Atonement +5% each | WRONG (+15% of base each: 20→23→26, 30→34→39) |
| 8 | trainables per building per age | CONFIRMED (table above) |

## Newly identified functions (address | name | what it does)

| address | name | what it does |
|---|---|---|
| 0x020e11f0 | WorldObj::SetDone | vtable +0x54 base: +0xc7/+0xc8 = flag; on 0 clears hero bonus fields +0x90..+0xa0 |
| 0x020dba38 | Building::SetDone | WorldObj::SetDone; on 0 also clears +0x108 and +0x10a (placed-this-turn) |
| 0x020d0580 | Unit::SetDone | Unit vtable +0x54 (extra handling when +0xfc/+0xf9 set), then WorldObj::SetDone |
| 0x020d3884 | Monk::SetDone | sets +0x16c/+0x16d (healed/converted this turn) = flag |
| 0x020db438 | Building::SetBuilt | vtable +0x8c. 0: HP = max/2, +0x10a = 1. 1 (refused if +0x10a): HP += max/2; TC/Mill: dependents re-owned/activated, enemy units on them killed |
| 0x020dadfc | Building::SetActive | vtable +0xa4: +0xfc = flag; 1 → SetDone(0); 0 → drop BUILDINGFLAG placeable |
| 0x020db848 | Building::IsTownBuilding | 1×1 (vtable +0xa0 == 0) and not TC/Mill/Mine/Farm |
| 0x020db24c | Building::GetDependents | TC: inactive town buildings in 8-neighbourhood; Mill: inactive orthogonal Farms (param4 = 1 ignores the active test) |
| 0x020d24d4 | TownCenter::OnDestroyed | deactivates own adjacent town buildings; drops TOWNFLAG (white flag) |
| 0x020d2ed8 | ResourceBuilding::OnDestroyed | Mill: drops MILLFLAG and deactivates Farms in its 3×3 |
| 0x020cb320 | Villager::Build | pays, creates building on villager tile (Castle/Wonder at anchor), SetBuilt(0), SetDone(1) |
| 0x020cadb0 | Villager::FinishBuild | completes the unbuilt building under the villager, or queues TC/Mill capture/re-link |
| 0x02115ec8 | BuildCommand::Update | 15-tick phases → Villager::Build, then marks villager done |
| 0x02115890 | FinishBuildCommand::Update | 45-tick phases → Villager::FinishBuild |
| 0x0211565c | TrainCommand::Update | 15-tick phases → Building::TrainUnit; building SetDone(1) unless flag 0x800 (TC) |
| 0x021164ec | HealCommand::Update | 45-tick phases → Monk::Heal, monk SetDone(1) |
| 0x02114d38 | UpgradeUnitCommand::Update | Unit::Promote without cost/age test (UI action 0xb "Upgrade", apparently debug) |
| 0x0211494c | CompleteTurnCommand::Start | end of turn; calls Player::ResetObjectsForTurn for the active player |
| 0x020ff428 | Player::ResetObjectsForTurn | SetDone(0) on every live own object; tracks max counts at +0x44b8/+0x44bc |
| 0x021000b8 | Player::BeginTurn | completes buildings with a villager on them, readies/heals new units (+0xfb, +max/2), then adds income |
| 0x020fdaf8 | Player::ProcessCaptureQueue | runs TC/Mill capture (+0x44fc) and re-link (+0x4528) queues: event block +0x4370, then SetBuilt(1) |
| 0x020fcdd8 | Player::GetTCCap | +0x43bc override, else 4 (<4 players) / 3 |
| 0x020fccc8 | Player::GetCastleCap | +0x43be override, else number of own completed TCs |
| 0x020fcbc0 | Player::GetWonderCap | +0x43c0 override, else 1 |
| 0x020fcf48 | Player::IsAtTCCap | own live TCs >= GetTCCap |
| 0x020fce54 | Player::IsAtCastleCap | own live Castles >= GetCastleCap |
| 0x020fcbd4 | Player::IsAtWonderCap | own live Wonders >= GetWonderCap |
| 0x020fd03c | Player::GetUnitCap | (T3) clamp(7 + trunc((inc − 600)/125), 7, 40/30) |
| 0x020fd120 | Player::IsAtUnitCap | (T3) own live units >= cap |
| 0x020af4a8 | BuildMenu::OnSelect | human build menu: TC/Castle/Wonder caps, TC spacing, affordability, then BuildCommand |
| 0x0215c400 | Map::TileDistance | Manhattan distance on whole tiles (Q8 >> 8) |
| 0x020c5c08 | Placeable::Create | placeable from name: WHEAT 0, GOLD 1, RELIC 2, RUINS 3, SHEEP 4, GOLDBAG 5, TOWNFLAG 6, MILLFLAG 7, BUILDINGFLAG 8, FARMFLAG 9 |
| 0x020e198c | WorldObj::AddHP | SetHP(HP + n); copies +0x78 to +0x7c |
| 0x020e1a84 | WorldObj::SetHP | sets HP if alive, clamps to max +0x7a, kills at ≤ 0 (vtable +0x5c) |
| 0x020e1a7c | WorldObj::GetMaxHP | u16 +0x7a |
| 0x020d3c78 | Monk::CanHealTarget | alive, not self, same team, ready (+0xfb), within 1 tile, unit, HP < 100 |
| 0x020d3af0 | Monk::CanHealAny | not yet healed this turn and some object passes CanHealTarget |
| 0x020dc810 | Building::CanTrain | active, player can train, built, spawn tile free, AI unit cap, list non-empty |
| 0x020dc4d4 | Building::CanTrainUnit | CanTrain + registry age mask has current age + civ + affordable + not locked; Market path: age + affordable |
| 0x020d0414 | Unit::CivAllowed | if world+0x106: civ mask 0 or contains player civ |
| 0x020e0e80 | Player::IsUnitLocked | BonusItems::IsLocked or ResearchDB::IsUnitLocked |
| 0x02105760 | BonusItems::IsLocked | unit listed in bonus-item list (+0xa6c) and not unlocked |
| 0x02104cf0 | BonusItems::LoadList | node 0xb38c0ab5 of game file 0x72a (9d0f55e6): map/unit bonus items (the 8 U_ units) |
| 0x02105870 | BonusItems::UnlockAll | sets every bonus item unlocked (cheat path) |
| 0x020e35c0 | Scenario::PlaceObjects | scenario/map object loader; promotes units for ages 2..start age |

# T7: Random content and end conditions

Sources: decompiled arm9 (`decomp/arm9/*.c`, plus Ghidra disassembly via `scripts/gq.py`), data file `rom/data/edb0f53b` (game file 0x72b, the event/ruins table), Market data file `rom/data/bedfd67b`, and the string bank (`findings/T0/gen/allstrings.txt`, ids resolved through the hash table at 0x0219054c).

Conventions:
- `rand()` is `FUN_02037eb0`, an MT19937 generator (the tempering shifts 11/7/15/18 are visible in the decompile). It returns a u32.
- `x % n` is unsigned (`__aeabi_uidivmod` = `FUN_0218c770`, or the inline `umull 0x51eb851f` /100 sequence).
- "World" is the singleton `*0x021c2894`, 0x144 bytes.
- Player records are 0x455c bytes. Fields used here:
  - +0x4378 player type (0 local human, 1 other human, 2 AI)
  - +0x4380 gold income, +0x4384 gold stock
  - +0x4388 food income, +0x438c food stock
  - +0x4390 age (1 = Dark)
  - +0x4398 "research started this day"

### Event / ruins table (data file `edb0f53b`)

File `edb0f53b` uses magic 958f8178, which is the same property-tree format as the stat files. One difference: a node with flag 0x100 carries an 8-byte `type = <hash>` header. The file is loaded by `EventDB::Load` 0x020e96d4, which `LoadPropTree(0x72b)` calls into world+0x124/+0x128/+0x12c.

| key | meaning | stored to |
|---|---|---|
| 1c86b87e (root) = **12** | daily event chance, in % | world+0x124 (u16) |
| 1448d1f5 (10 events) | random-event list | world+0x128 → array of 16-byte records |
| b7022d2b (5 events) | ruins list | world+0x12c → array of 16-byte records |

Each record is 16 bytes:
- +0 kind (from `type`): resource→0, stat→1, 4735cd36→2 (tech), 2f651272→3 (plague), a4b53288→4 (follower), baff6ae1→5 (villager per TC), a65fb601→6 (unit lost)
- +4 u8 weight (key 5a3210ee)
- +5 flags: 1 = value is a percent (key 41e05657), 2 = food, 4 = gold, 8 = attack, 0x10 = defense
- +6 s16 value. This is either 41e05657 (a percent, which also sets flag 1) or bed7edc6 (a flat amount, no flag).
- +8 name string id, +0xa description string id, +0xc u16 db84d25b (popup icon/sound id, passed to the popup)

---

## Claim 1: Random events are rolled every day

### Verdict
**WRONG.** There is a chance every day, but only from Day 3, only on a local human player's turn, and only outside goal-based missions.

### ROM evidence
- `World::OnHumanTurnBegin` 0x020e9590 posts a `RequestGlobalEventCommand` (vtable 0x021b50ec) only if all of these hold:
  - world+0x108 (the Random Events option, copied from game-options +0x2c in `FUN_0206b0b4`) is set;
  - world+0xf0 != 1 (1 = goal-based mission mode, see `FUN_02103d58`);
  - the current player (world+0x90) has type +0x4378 == 0.
- It is called from the turn-start UI paths 0x02098ba0, 0x02098f98 and 0x020a12c8.
- The command's `Execute` (0x0211214c) calls `World::RollRandomEvent` 0x020e9424. The disassembly at 0x020e9484–0x020e94c8 shows:
  - return if network-session state `*(0x021c01f4)+0x98 == 3`;
  - return if day `world+0xf4 < 3`;
  - `r = rand() % 100`; return if `r >= world+0x124` (12);
  - otherwise post command vtable 0x021b5128 with player = arg and roll = a fresh `rand()`.
- That command's `Execute` (0x0211221c) calls `World::ApplyEvent(world, 0 /*events*/, player, roll, 0)` at 0x020e8b14.
- Day counter: world+0xf4 is set to 0 at world setup (`FUN_020f09f0`). It is incremented in `World::AdvanceTurn` 0x020efbf0 each time the turn order wraps, and the first wrap happens at game start, so Day 1 has world+0xf4 = 1.

### Exact rule
```
on the start of each turn of player p:
  if RandomEvents && world.mode != MISSION && p.type == LOCAL_HUMAN
     && netState != 3 && day >= 3:
     if (rand() % 100) < 12:        // u32 MT19937, unsigned mod
         ApplyEvent(events, p, rand())
```
- The chance is 12% per human player per day, starting on Day 3.
- AI players (type 2) never get random events: no other path reaches `RollRandomEvent`.
- Remote players (type 1) are skipped on this machine, because they roll on their own DS.

---

## Claim 2: An event is rolled per player or globally

### Verdict
**Answered: per player.** The roll and the effect are both per player.

### ROM evidence
- Each human player's turn rolls independently (claim 1).
- `ApplyEvent` 0x020e8b14 applies the effect only to `param_3` = that player:
  - resources go to that player's stock;
  - stat events go to `world+0x130[p]` / `world+0x138[p]`;
  - plague and Birth Boom only touch objects with owner == p.
- The world table name is "GlobalEvent", but the state is indexed by player.

### Exact rule
The event affects only the player whose turn rolled it.

---

## Claim 3: The full random-event list, with values and odds

### Verdict
**Answered from the ROM.** There are 10 events, all with weight 10, so each has a 10% chance given that an event fires (1.2% per eligible day).

### ROM evidence
- Table: `edb0f53b` node 1448d1f5.
- Selection and effects: `ApplyEvent` 0x020e8b14.
- Event strings: ids 1791–1810.

### Exact rule
Selection:
```
v = (s16)(roll % 100); i = 0
while weight[i] <= v: v -= weight[i]; i++
```

Resource effect:
```
amount = percent ? trunc_toward_zero(value * income / 100) : value
stock = max(0, stock + amount)
player+0x44c0 += amount        // event-resource statistic
```
- `income` is the income already computed for that day: food +0x4388, gold +0x4380.
- This is a one-time adjustment. Future income is not changed.

Stat effect:
```
world+0x130[p] = value   // ATK %
world+0x138[p] = value   // DEF %
```
- These are assignments, not additions.
- They are added as percentage points to the ATK and DEF bonus sums (`FUN_020ebc14` step 8, `Combat::GetDefenseBonusPct` 0x020eb4e0 step 9; see T1).
- Both are reset to 0 when that player's next turn starts (0x020efbf0, after `Player::StartTurn`). The effect therefore lasts through the other players' turns as well.

| # | event | kind | weight | effect |
|---|---|---|---|---|
| 1 | Drought | resource, food, % | 10 | food += trunc(−50·foodIncome/100) |
| 2 | Bountiful Harvest | resource, food, % | 10 | food += trunc(50·foodIncome/100) |
| 3 | Fools Gold | resource, gold, % | 10 | gold += trunc(−50·goldIncome/100) |
| 4 | Gold Rush | resource, gold, % | 10 | gold += trunc(50·goldIncome/100) |
| 5 | Birth Boom | villager per TC | 10 | one Villager spawned on every own **completed** (+0x109) Town Center. If the tile is occupied, the spawn command 0x0211318c searches outward in rings of 1 tile. There is no unit-cap check. Skipped when netState == 3. |
| 6 | Plague | plague | 10 | every own unit (type flag bit0, heroes and villagers included): `SetHP(hp − 5)` |
| 7 | Happy Serfs | resource, food+gold, % | 10 | food += trunc(25·foodInc/100); gold += trunc(25·goldInc/100) |
| 8 | Rebel Serfs | resource, food+gold, % | 10 | the same with −25 |
| 9 | Good Omen | stat, attack+defense | 10 | ATK % = +5, DEF % = +5 for that player |
| 10 | Ill Omen | stat, attack+defense | 10 | ATK % = −5, DEF % = −5 |

- A popup (name, description, icon) is shown only if the player type is 0.

---

## Claim 4: Plague can kill

### Verdict
**Answered: YES.** Plague kills any unit with HP ≤ 5.

### ROM evidence
- `ApplyEvent` case 3 calls `FUN_020e1a84(unit, GetHP(unit) − 5)` for each own unit.
- `WorldObj::SetHP` 0x020e1a84:
  - only acts if the current (s16) HP > 0;
  - stores the new value as s16;
  - if the new value is < 1, it calls vtable+0x5c (death);
  - otherwise it clamps the value to max HP (+0x7a).

### Exact rule
```
hp' = (s16)(hp − 5)
if hp' <= 0: unit dies
```
- There is no floor at 1 HP. Buildings are not affected.

---

## Claim 5: Ruins have 5 outcomes with equal odds

### Verdict
**WRONG.** There are 5 outcomes, but the weights are 35/35/10/5/15.

### ROM evidence
- Table: `edb0f53b` node b7022d2b.
- Ruins trigger: `Placeable::OnEnter` 0x02102fac, case 3 (RUINS):
  - only if the ruin has no visitor yet (+0x58 == 0);
  - it stores the unit and increments player+0x43b8 (ruins-explored count, used by the "Find and explore all ruins" goal);
  - it calls `ApplyEvent(world, 1 /*ruins*/, owner, roll, unit)`. The 5th argument (the unit) was checked in the disassembly at 0x0210311c.
- The roll is `rand()` taken when the move command is created (`FUN_02114604` stores it at +0x18). `FUN_02114f0c` passes it to the trigger.
- Each ruin can be triggered once, by the first unit that enters it.

### Exact rule
Selection uses the same weighted pick as events: `roll % 100`.

| roll%100 | outcome | weight | effect |
|---|---|---|---|
| 0–34 | Stored Food | 35 | food += **200** (flat; key bed7edc6), stock clamped to ≥ 0 |
| 35–69 | Hidden Gold | 35 | gold += **200** (flat) |
| 70–79 | A Loyal Follower | 10 | one free unit for the player, by age (claim 7) |
| 80–84 | Wisdom of the Ancients | 5 | one free research (claim 6) |
| 85–99 | Unit Lost! | 15 | the exploring unit is killed: command 0x021b5380 → `FUN_021138dc` → `SetHP(unit, 0)`. There is no exemption for heroes. Skipped when netState == 3. |

Not part of this table:
- The strings "Enemy Bandits" (ids 2677/2678) and "A Holy Treasure" / "You have found a holy relic!" (2683/2684) sit between the ruins strings.
- Their hashes (f9dba09f, d4b658ee, c1d89351, e10112a0) and their numeric ids appear nowhere in arm9 or in any data file. They are unused.

---

## Claim 6: How the ruins tech is picked

### Verdict
**Answered from the ROM.** The pick is uniform over the currently researchable techs, ignoring cost and building. If there are none, the ruin re-rolls.

### ROM evidence
- `ApplyEvent` case 2 loops over every research record (the count is `ResearchDB+8`, records are 0x28 bytes).
- For each one it calls `ResearchDB::CanResearch` 0x020f6488 with (player, rec, checkCost=0, checkBuilding=0, p6=0, p7=1). The arguments were read from the disassembly at 0x020e8e24–0x020e8e50.
- With these arguments, a record qualifies only if all of these hold:
  - the player has **no research started this day** (player+0x4398 == 0, from p7 = 1);
  - the record is not yet done;
  - player age ≥ the record's age_available. Civ techs (age 10) are therefore excluded.
  - both prerequisite research ids (+0x16, +0x18) are done.
- Cost and the required building are not checked.

### Exact rule
```
cands = [rec : CanResearch(...)]
if cands nonempty:
    GrantResearch(cands[roll % len(cands)])
    // the SAME roll as the outcome pick, so the tech index is correlated with roll%100 ∈ [80,85)
else:
    ApplyEvent(ruins, p, (u32)(roll*roll), unit)
    // re-pick an outcome from the ruins table; the outer popup is suppressed
```
- `GrantResearch` is `ResearchDB::GrantResearch` 0x020f5af0: the research is completed instantly and its effects are applied.
- Consequence: if the player has already chosen research that day, Wisdom of the Ancients always falls through to a re-roll.

---

## Claim 7: Which unit the ruins spawn in each age

### Verdict
**Answered from the ROM.**

### ROM evidence
- `ApplyEvent` case 4 switches on player+0x4390 and posts spawn command 0x021b5308 (`FUN_0211318c`).
- The spawn applies the player's research effects (`ResearchDB::ApplyEffectsToObj`) and places the unit at the exploring unit's position, or the nearest free tile in expanding rings.
- It is skipped when netState == 3.

### Exact rule
| age | unit |
|---|---|
| 1 Dark | Militia (0x79a97313) |
| 2 Feudal | Man_At_Arms (0xf0fae7de) |
| 3 Castle | Longswordsman (0xda0af888) |
| 4 Imperial | Longswordsman |

- The unit is free and not cap-checked.
- Popup text: "A band of mercenaries have pledged themselves to your cause!"

---

## Claim 8: The Market offers 3 mercenaries

### Verdict
**CONFIRMED** (3 offers; fewer only if the drawn list runs out, which cannot happen with the shipped data).

### ROM evidence
`Market::RefreshHireOffers` 0x020d4ae4:
- Returns immediately if the owner's age < 2.
- Copies that age's regular list (market+0x78+age·0x60) and special list (+0xa4+age·0x60), then clears the current offers (+0xd0/+0xec, count at +0xe8).
- Loops until 3 offers are taken:
  - `rand()%100 < special_chance[age]` (+0x58+age·0x60) → draw from the special copy, else from the regular copy;
  - index = `rand() % listCount`;
  - the drawn unit is removed from the copy, so there are no duplicates within a refresh;
  - if the chosen copy is empty, the function **stops early**.
- The check `if (2 < count) return` gives exactly 3 draws.

---

## Claim 9: The mercenary pool contents

### Verdict
**Answered from the ROM** (data file `bedfd67b`, node `age` × 3).

### Exact rule
**Feudal (age 2):** special_chance 0. Regular list (6): Man_At_Arms, Spearman, Archer, Skirmisher, Scout_Cavalry, Light_Cavalry. No special list.

**Castle (age 3):** special_chance 25.
- Regular list (12): Longswordsman, Pikeman, Archer, Crossbowman, Elite_Skirmisher, Horse_Archer, Scout_Cavalry, Knight, Camel, Scorpion, Battering_Ram, Onager.
- Special list (6): Celtic_Woad_Raider, Berserker, Persian_War_Elephant, Knight_Templar, Turkish_Janissary, Chinese_Cho_Ku_Nu.

**Imperial (age 4):** special_chance 25.
- Regular list (16): Two_Handed_Swordsman, Champion, Elite_Pikeman, Elite_Archer, Arbalest, Expert_Skirmisher, Heavy_Horse_Archer, Hand_Cannoneer, Scout_Cavalry, Cavalier, Paladin, Heavy_Camel, Heavy_Scorpion, Siege_Ram, Bombard_Cannon, Trebuchet.
- Special list (6): the Elite_ versions of the six specials.

**Draw odds.** Each of the 3 draws independently picks the special list with probability 25%, from Castle Age on. Within the chosen list the pick is uniform, without replacement.

---

## Claim 10: When the Market offer refreshes

### Verdict
**Answered: every day**, plus on a few extra triggers.

### ROM evidence
- The Market's vtable slot +0x54 (`SetDone`) is `FUN_020d4aac`. It calls the base `FUN_020dba38`, then `if (flag == 0) RefreshHireOffers`.
- `SetDone(0)` reaches a Market from these places:
  1. **`Player::EndTurn` 0x020ff428.** At the end of the owner's day, every own live object gets `SetDone(0)`. This is the daily refresh, so the next day has a new set of offers.
  2. **Age-up.** `ResearchDB::CompletePlayerResearch` 0x020f68f4 calls `RefreshHireOffers` directly for Markets when the age record completes. `Player::StartTurn` 0x021000b8 then calls `SetDone(0)` on all own non-unit objects in the age-up branch.
  3. **`Building::SetActive(1)`** 0x020dadfc, when a Market is reconnected or captured.
  4. **`Building::Load`** 0x020dbe2c (savegame load). The offers are re-rolled and not restored.
  5. **Map setup** `FUN_020e7860`.

### Exact rule
A new set of 3 offers is rolled at each of the triggers above, so at least once per day of the owner.

---

## Claim 11: Hiring adds a +50 gold surcharge

### Verdict
**CONFIRMED.** The surcharge is 50 gold, reduced by player stat 16.

### ROM evidence
- `Building::GetHireGoldSurcharge` 0x020dc42c returns `(s16)(50 − Player::GetStatModifier(p, 0x10, 5, 0))` for a Market and 0 for anything else.
- `Building::TrainUnit` 0x020dc1e4 passes it as the extra gold to `Player::CreatePaidUnit` 0x020ffe48.
- The total gold cost is the normal cost (registry cost[age−1] − discounts) + the surcharge (T0/T3). Merchant Network gives stat16 = +25, so the surcharge becomes 25 (T0).

### Exact rule
```
hireGold = unitGold(age) + (s16)(50 − stat16)
hireFood = unitFood(age)
```
- There is no food surcharge.

---

## Claim 12: Wonder victory after 15 days

### Verdict
**CONFIRMED,** with the exact rule below: the Wonder's day counter must be **greater than 15**, i.e. ≥ 16 day rollovers while completed.

### ROM evidence
Victory check `GameRules::CheckVictory` 0x02103d58:
- It is called from `World::AdvanceTurn` 0x020efbf0 right after the day increment, and also after battles and conversions.
- With victory condition world+0xfc == 1 (Wonder), it scans all objects for type Wonder (0x2c23179b) with `+0x5c > 15`.
- Counter +0x5c: in 0x020efbf0, each time the day increments, `+0x5c += 1` for every unit and every **completed** (+0x109) building. For a Wonder it is saved and loaded only by `Building::Load` 0x020dbe2c.
- When the condition is met:
  - every player who does not own such a Wonder and is not yet defeated gets defeat day = current day (player+8);
  - the game ends;
  - the winner is the first player after sorting by (defeat day desc, with "not defeated" = 0xffffffff highest; then score `FUN_020f9afc` desc).
- The UI string (id 2544) says "stand for at least 15 Days".

### Exact rule
```
on each day rollover (after +0x5c++):
  if victory==WONDER and exists Wonder w with w.daysBuilt > 15:
      game over; players without such a Wonder are marked defeated
```
- The counter starts when construction completes. The ctor value was not traced and is assumed to be 0.
- A Wonder cannot be captured (T6), so a destroyed Wonder simply stops counting.

---

## Claim 13: Scenario time limits of 20 / 40 / 60 days

### Verdict
**WRONG.** The timed victory options are **25 / 35 / 45 days**.

### ROM evidence
- `GameRules::CheckVictory` 0x02103d58 switches on world+0xfc:
  - 0 = Conquest (no time limit);
  - 1 = Wonder;
  - 2 → limit 0x19 = **25**;
  - 3 → 0x23 = **35**;
  - 4 → 0x2d = **45**;
  - 999 (0x3e7) → limit 1 (a hidden or debug value).
- UI strings ids 2514/2516/2518 are "25 Days", "35 Days" and "45 Days". Their hashes appear in the options layout file `91919197` at 0xf0c, 0xf30 and 0xf54.
- Campaign missions (world+0xf0 == 1) use per-mission goals instead. Their texts give limits such as Day 4, 8, 9, 10, 12, 15, 18, 20, 25, 26, 30, 34 and 35 (ids 1871–2007). No 40 or 60 appears.

### Exact rule
```
if day (world+0xf4) > limit:
    game ends; world+0xf4 = limit
    ranking by (defeat day desc, total score desc)
```
- The highest-scoring surviving player wins.
- Conquest elimination (only one team still has TCs, Castles or units) ends the game in every mode, including the timed ones.

---

## Unlisted rules that affect this task
1. Random events need the Random Events option (world+0x108). They never happen in goal-based missions, never for AI, and never before Day 3.
2. Good and Ill Omen last until the affected player's next turn starts, so they also apply when that player is attacked during other players' turns.
3. Resource events are one-time stock changes based on the day's computed income, truncated toward zero. They are not income multipliers, and the stock is clamped at 0.
4. If the player has already started research that day, the ruins tech always fails and re-rolls with `roll²`.
5. Ruins "Unit Lost" can kill a hero.
6. Birth Boom and the Loyal Follower spawn ignore the unit cap.
7. Each Market owns its own offer list, and loading a save re-rolls it.
8. Unit spawns from Ruins and events (Follower, Birth Boom, Unit Lost) and the whole daily roll are skipped when network state `*(0x021c01f4)+0x98 == 3`. That state is set by `FUN_0205c4ac`, a wireless-session role; which role it is was not identified.

## Newly identified functions
| address | name | what it does |
|---|---|---|
| 0x020e96d4 | EventDB::Load | loads game file 0x72b (`edb0f53b`): event chance → world+0x124, 10 random events → +0x128, 5 ruins → +0x12c (16-byte records) |
| 0x020e9590 | World::OnHumanTurnBegin | if the Random Events option is on, the mode is not mission and the current player is a local human: posts RequestGlobalEventCommand |
| 0x0211214c | RequestGlobalEventCommand::Execute | calls World::RollRandomEvent(world, player) |
| 0x020e9424 | World::RollRandomEvent | netState != 3, day ≥ 3, rand%100 < 12 → posts a GlobalEvent command with roll = rand() |
| 0x0211221c | GlobalEventCommand::Execute | ApplyEvent(world, 0, player, roll, 0) |
| 0x020e8b14 | World::ApplyEvent | weighted pick (roll%100) from the event or ruins table; applies resource/stat/tech/plague/follower/villager/unit-lost; popup for local human |
| 0x02102fac | Placeable::OnEnter | per placeable type: relic pickup (2), ruins (3: once, +0x43b8++, ApplyEvent ruins), sheep (4), gold bag (5) |
| 0x02114f0c | MoveCommand::OnArrive | marks the unit done, then fires Placeable::OnEnter with the command's stored rand roll (+0x18) |
| 0x0211318c | SpawnUnitCommand::Execute | creates a unit of the given type for a player, applies research effects, places it at the position or the nearest free tile |
| 0x021138dc | KillUnitCommand::Execute | SetHP(unit, 0) (ruins "Unit Lost") |
| 0x020e1a84 | WorldObj::SetHP | if hp > 0: hp = new (s16); < 1 → die (vtable+0x5c); else clamp to max (+0x7a) |
| 0x020ff428 | Player::EndTurn | SetDone(0) on all own live objects (Market refresh), tracks the max villager/market counts, sets +0x4366 = 1 |
| 0x021000b8 | Player::StartTurn | per-turn upkeep: building completion and capture, income (020ff94c), research completion/age-up, popups |
| 0x020efbf0 | World::AdvanceTurn | next player; on wrap: day++, +0x5c++ for units and completed buildings, CheckVictory, StartTurn; resets world+0x130/+0x138[player] |
| 0x02103d58 | GameRules::CheckVictory | conquest/team elimination, Wonder (>15 days), timed limits 25/35/45 (999 → 1), mission goals; ranking |
| 0x020d4aac | Market::SetDone | base SetDone, then RefreshHireOffers if flag == 0 |
| 0x020dba38 | Building::SetDone | WorldObj SetDone, then clears +0x108/+0x10a on flag 0 |
| 0x020e11f0 | WorldObj::SetDone | +0xc7/+0xc8 = flag; flag 0 clears per-turn fields +0x90..+0xa0 |
| 0x020dbe2c | Building::Load | loads building state (TC/Wonder/Castle extra fields, Wonder day counter +0x5c), then SetDone(0) |
| 0x02037eb0 | Rand_MT19937 | MT19937 u32 random number |
| 0x020fd8b8 | Player::IsResearchingToday | returns +0x4398 |

# T8: Original behaviour of relics, Illumination, monk conversion range, Spies and conversion carry-over

All addresses are arm9. "Q8" means a world coordinate in 1/256 tile; tile = coord >> 8.

---

## Claim 1: Relic income is 100 gold per relic per turn

### Verdict
**CONFIRMED** (100 gold per relic, added at the start of the owner's turn), with conditions listed below.

### ROM evidence
- `Player::ctor` 0x0210176c: `param_1[0x10e8] = 100`, i.e. `Player+0x43a0 = 100` (relic base gold). The only other writers are save/load (`FUN_020fd414` reads it from a save stream with 9 bits, `FUN_020fd670` writes it). No game code changes it.
- `Player::ComputeIncome` 0x020ff94c, second loop (0x020ffb50–0x020ffbd8). It walks the world list at `world+0x2c8`. For each entry `r = node[2]`:
  - `holder = r+0x58` must be non-null;
  - `holder+0x58` (type hash) must equal `0xe1c77367` (literal 0x020ffcf0, the `Church` = Monastery type);
  - `WorldObj::GetOwner(holder)` must equal `Player+0x4368` (the player).
  - Then `relicGold += R + (u32)(R * GetStatModifier(player, 21, 5, 0)) / 100`. Here R = `Player+0x43a0`, and /100 is `umull` by 0x51eb851f followed by `>> 37`, i.e. unsigned truncation.
- After the loop: `relicGold = FUN_02037e0c(relicGold)`, which rounds up to a multiple of 5 (r = v%10: 0 or 5 → v; r<5 → v−r+5; r>5 → v−r+10). The rounding is applied **once to the sum**, not per relic. The result is added to gold income `Player+0x4380`.
- The income is added to the stockpile only when `param_2 != 0`. That happens in `Player::BeginTurn` 0x021000b8, which calls `FUN_020ff94c(player, 1)` at the start of the owner's turn. `FUN_020eebcc` calls it with 0, which only recomputes the displayed income.
- UI string 175 "Collects income w/relic"; tutorial string 1445 "Church attendees will even give an extra tithe (gold) to Churches that house relics."

### Exact rule
```
per player, at start of its turn:
  sum = 0
  for each relic whose holder object is a Church (Monastery) owned by this player:
      sum += 100 + (u32)(100 * stat21) / 100          // stat21 = relic income %, 0 without Illumination
  relicGold = roundUp5(sum)
  goldIncome = relicGold + Σ Mine/TC/Wonder gold (+ AI cheat at +0x4558, see T3)
  gold += goldIncome
```
- Only relics **housed in an own Monastery** count. A relic carried by a monk earns nothing (it only gives that monk +15 conversion chance, `Monk::TryConvert` 0x020d3f38).
- Relic income is not scaled by the Monastery's HP. Other income buildings are scaled by HP (`Building::GetGoldIncome` 0x020dcc40); the relic loop has no HP term.
- Relic gold is not affected by the gold % stat 17 (Coinage, Banking, civ bonuses). It uses stat 21 only.

---

## Claim 2: ILLUMINATION's effect

### Verdict
**CONFIRMED** as "+50 % relic gold": each housed relic gives **150 gold per turn** instead of 100.

### ROM evidence
- Research DB `rom/data/2f724a3a` (game file 0x72c, `ResearchDB::Load` 0x020f7574). The record with id `0x0797eb1f` (string id 3176 "Illumination", description 3177 "+50% to all gold income from relics") has: building = Church, food_cost 250, gold_cost 750, age_available 4 (Imperial), economy = 'true', one effect `[income_upgrade] { type = &relic, percent = 50 }`. This is the only `type = &relic` effect in the file, and no civ tech has one.
- `IncomeUpgradeEffect::Load` 0x020f8328 maps `type` relic → kind 3 and stores `percent` as s16 at +8.
- `IncomeUpgradeEffect::Apply` 0x020f8234, kind 3 → `Player::AddGlobalStat(player, 0x15, 50)`. 0x020fc6bc adds to `Player+0x433c + (stat−13)*4` (0x433c is the literal at 0x020fc6d8), so stat 21 is `+0x435c`.
- `Player::GetStatModifier` 0x020fc9a8, stat 13–21: returns `*(Player + 0x433c + (stat−13)*4)`, ignoring category and type. It is read by `Player::ComputeIncome` 0x020ff94c with (21, 5, 0), and by the income UI `FUN_02075c9c` / `FUN_0209114c`.

### Exact rule
```
stat21 += 50   (once, when Illumination completes; percentage points, s32)
perRelic = 100 + (u32)(100*50)/100 = 150
relicGold = roundUp5(150 * nRelicsInOwnMonasteries)   // always a multiple of 5 already
```

---

## Claim 3: Monk conversion range is 1, cardinal only

### Verdict
**WRONG.** The Monk's range is **Manhattan distance ≤ 2**, so diagonal neighbours (1,1) and tiles two steps away ((2,0), (0,2)) are in range. Adjacent targets (Manhattan distance ≤ 1) get **+15** chance. "1, cardinal only" is the range of **hero** conversion (see the extra rule below), not of Monks.

### ROM evidence
- `Monk::CanConvert` 0x020d3d74 (Monk vtable 0x021b032c, slot +0x9c; vtable entry 0x021b03c8). At 0x020d3eb8 it executes `mov r1,#2; str r1,[sp]`, then calls `WorldObj::IsWithinTiles(target, monkPos, 2)` at 0x020d3ecc.
- `WorldObj::IsWithinTiles` 0x020e1020: `dx = |(x>>8) − (tx>>8)|`, `dy = |(y>>8) − (ty>>8)|`; true if `dx + dy <= range` (u32 compare). For 2×2 objects it also tests the three extra footprint tiles (table 0x021c2584). Units are 1×1.
- `Monk::TryConvert` 0x020d3f38 calls `IsWithinTiles(target, monkPos, 1)` (0x020d4000–0x020d4010) for the +15 adjacency bonus.

### Exact rule
```
Monk::CanConvert(monk, target):
  target.HP > 0
  target tile visible to the monk owner's team (FUN_0210c4f0)
  target is a unit (vtable+0x34 bit0) and target+0xfb != 0 (unit is "ready"; new units get +0xfb=1 at the owner's next turn start)
  not (same team && target.HP > 0)
  |dx| + |dy| <= 2                      (tiles, Manhattan)
  not (unit && FUN_020cc6dc(target) != 0)
  target+0xca == 0                      (data key 46c8b10f, "unconvertible")
chance = base + base*stat2/100 (s32, truncated)
       + 15 if |dx|+|dy| <= 1
       - 20 if target is an Imperial-age unit
       - 10 vs Champion / Paladin / Trebuchet / War Wolf / Hand Cannoneer
       + 15 if the monk carries a relic
success if roll (rand()%100, fixed when the order is issued) < chance
```
(The chance formula is from notes/monks.md; this task re-checked only the distance parts.)

### Extra rule (not in our list): hero conversion uses range 1
- `FUN_020d6bb8` is Hero vtable 0x021b0808 slot +0x9c (entry 0x021b08a4), i.e. `Hero::CanConvert`. It calls `IsWithinTiles(target, heroPos, 1)` (`mov r1,#1` at 0x020d6c10). So the range is Manhattan ≤ 1, the 4 orthogonal neighbours only.
- Its other conditions differ from the Monk's:
  - not (same team && HP > 0);
  - the target type is not one of 12 excluded types (literals 0x020d6d20–0x020d6d4c);
  - the target has no type flag 0x20;
  - target+0x54 (category) != 3;
  - **target+0xfd == 0**, i.e. no conversion was attempted on this target this turn. `Monk::TryConvert` sets target+0xfd = 1 on every attempt, and `Unit::SetDone(0)` 0x020d0580 clears it.
  - There is no visibility check and no +0xfb check.
- The hero's attempt is `Hero vtable +0x98` = 0x020d6a64. Not traced further.

---

## Claim 4: SPIES — revealed once at research time, or kept up to date? Are buildings built later included?

### Verdict
**Kept up to date, and later Town Centers ARE included.** The reveal is a permanent **live-vision source** on the 3×3 tiles around every enemy Town Center, not a one-time snapshot. TCs placed after the research get it the moment they are placed. It is removed when a TC is removed. It covers only Town Centers (and the 3×3 area around them), not other buildings.

### ROM evidence
- Research DB `2f724a3a`: research id `0x1ae68aca` (string 3259 "Spies", popup 3260 "All enemy Town Complexes are now sighted"), building Castle, food 300, gold 900, age 4, effect `auto_sight = &TownCenter`.
- `AutoSightEffect::Apply` 0x020f7a00, run once on completion. For every world object whose type hash is `0x5d9dfb07` (TownCenter; hard-coded literal at 0x020f7b54, the data value is not used) and whose team ≠ the researcher's team (`Player+0x436c`), it calls `FUN_0210d820(fog, player, tc)`.
- `FUN_0210d820` (FogManager::AddSpyReveal): for the tile rectangle `[tx−1, tx+1] × [ty−1, ty+1]`, clamped to the map, on the **researcher's team** layers:
  - explored layer `fog+0x78[team]`: set to 1 (if the tile was unexplored and this is the local team, the minimap/terrain is refreshed, `FUN_020ee574`);
  - visibility ref-count layer `fog+0x74[team]` (u16): `count += 1` (if it was 0 and this is the local team, the tile is made visible, `FUN_020ee4a8`).
  This is the same ref-count that unit sight uses (`FUN_0210c408` adds, `FUN_0210c370` removes, both via `FUN_0210bd74`). A count > 0 means currently visible, so anything that moves into those tiles is seen live.
- **New TCs.** `FUN_0210c884` (FogManager's `WorldObjPlacedEvent` listener; the listener object's vtable 0x021b4760 is next to RTTI `13EventListenerI10FogManager19WorldObjPlacedEventE` at 0x021b4770; registered in the FogManager ctor `FUN_0210e41c` at 0x0210e630–0x0210e670). For every placed object it adds its own sight (`FUN_0210c408`). If the object's type is TownCenter (literal 0x0210c9c0 = 0x5d9dfb07), then for every player i whose Spies record is done (`ResearchDB::FindByStringId(0xcbb = 3259)`, flag `rec+0x1a+i`) and whose team ≠ the TC's team, it calls `FUN_0210d820(fog, i, tc)`.
- The Placed event is posted from `WorldObj::SetPosition` 0x020e1df0 the first time an object gets a position (`+0xc9 == 0`; it sets `+0xc9 = 1`, at 0x020e1f20). Later moves post `WorldObjMovedEvent` (0x021b17c4) instead. A TC therefore triggers the reveal when it is placed, i.e. at construction start, not on completion.
- **Removal.** `FUN_0210c738` (`WorldObjRemovedEvent` listener) is the mirror image. It removes the object's sight, and for a TC it calls `FUN_0210d53c` for every Spies owner on another team. That function decrements the same ref-count (`count − 1`).

### Exact rule
```
on Spies complete (player P, team T):
    for each TownCenter tc with team(tc) != T: reveal3x3(T, tc)
on any TownCenter placed:  for each player P with Spies done and team(P) != team(tc): reveal3x3(team(P), tc)
on any TownCenter removed: for each such P: unreveal3x3(team(P), tc)
reveal3x3: for x in [tx-1..tx+1], y in [ty-1..ty+1] (clamped): explored=1; visCount[x,y] += 1
unreveal3x3: visCount[x,y] -= 1
```
Notes:
- "Town Complex" = the TC tile plus its 8 neighbours. That 3×3 area is where the TC's town buildings stand (see T6). Other buildings outside it are not revealed.
- The vision belongs to the **team**. Allies of the researcher see it too.
- Edge case: the team test uses the TC's team at the time of placement/research. Capturing a TC through SetOwner (no Placed/Removed event) does not update it.

---

## Claim 5: A converted unit keeps its battle count / ribbons and its HP

### Verdict
**CONFIRMED.** It keeps both its HP and its battle counter (and therefore its ribbons). It changes owner and is marked done for the turn.

### ROM evidence
- `Monk::TryConvert` 0x020d3f38, on success: `FUN_020d1a78(target, GetOwner(monk))`, then `target->vtable+0x54(target, 1)` (SetDone). It also sets `target+0xfd = 1` and `monk+0x16d = 1` on every attempt.
- `FUN_020d1a78` (Unit::ChangeOwner):
  1. `FUN_0210c370(fog, target)`: removes the target's sight from its old team's vision.
  2. `vtable+0x4c(target, newOwner)`. In all 13 vtables this slot is `FUN_020e1a64`: `*(u8*)(obj+0xc5) = owner`, and nothing else.
  3. `vtable+0x6c` (`FUN_020cf8d0`: returns 8 if done, else the owner) → `FUN_020353a8` stores the colour index at +0x14.
  4. `FUN_020d0244(target, 0, 1)`: resets the animation.
  5. `FUN_0210c408(fog, target)`: adds sight for the new team.
  None of these touch HP (+0x78), max HP (+0x7a), the battle counter (+0x60), specials (+0xf0), the unit type (+0x58), or props. There is no props reload and no SetHP.
- `Unit::SetDone` 0x020d0580 → `WorldObj::SetDone` 0x020e11f0 (with flag 1): sets +0xc7/+0xc8 = 1, recolours, and may start a heal effect if the unit stands on a finished own building. It does not change HP or +0x60.
- `ConvertCommand::Update` 0x02116220, phase 1: `SetDone(monk, 1)` plus UI/score refreshes (`FUN_020ef9d4`, `FUN_020ff8a0`, `FUN_02119750`, `FUN_02103d58`). Nothing is written to the target.
- Ribbons are derived, not stored: `Unit::GetVeteranLevel` 0x020cf4ec uses only `obj+0x60` and `obj+0xf0 & 0x2000` (Seasoned Veteran special, from the unit's own data). Both survive conversion, so the ribbon level is unchanged (T1 claim 4).

### Exact rule
```
on conversion success:
  owner(+0xc5) = monk's owner; sight moved from old team to new team
  HP, battle count (+0x60), ribbons, specials, type: unchanged
  target is "done" (+0xc7 = +0xc8 = 1); it acts on its new owner's next turn
```
Consequences the ROM shows (not in our list):
- Stats that are read through the owner change with the owner. Examples: sight `FUN_020e1b34` and stat-5 lookups `FUN_020e1bcc` call `Player::GetStatModifier(GetOwner(obj), …)`. The converted unit therefore uses the **new owner's** researched upgrades and civ techs from then on, and loses the old owner's.
- No unit-cap check exists in `Monk::CanConvert` or `Monk::TryConvert`. A conversion can push the new owner over its cap.
- A carried item (+0xb8, e.g. a relic on a converted monk) is not touched, so it changes sides with the unit.

---

## Summary

| # | claim | verdict |
|---|---|---|
| 1 | Relic = 100 gold / relic / turn | CONFIRMED (only relics in an own Monastery; sum rounded up to 5; no HP scaling) |
| 2 | Illumination effect | CONFIRMED: +50 % relic gold → 150 per relic (stat 21 += 50) |
| 3 | Monk conversion range 1, cardinal only | WRONG: Manhattan ≤ 2 (+15 if ≤ 1). Range 1 orthogonal applies to heroes |
| 4 | Spies once vs. updated; later buildings | Live vision, kept up to date; later TCs included on placement; TC 3×3 only |
| 5 | Converted unit keeps battle count/ribbons and HP | CONFIRMED |

Claim 4 was a question, not a stated value. It counts as answered (CONFIRMED that the ROM defines it): 4 CONFIRMED, 1 WRONG, 0 NOT FOUND.

---

## Newly identified functions

| address | name | what it does |
|---|---|---|
| 0x020ff94c | Player::ComputeIncome | (T3 already) sums income; relic part = Σ over relics in own Church of R + R*stat21/100, roundUp5 on the sum |
| 0x02037e0c | Math::RoundUpTo5 | v%10 in {0,5} → v; <5 → up to 5; >5 → up to 10 |
| 0x020d1a78 | Unit::ChangeOwner | removes fog sight, SetOwner(+0xc5), recolour, reset anim, re-adds sight; used by conversion and FUN_020c3b78 |
| 0x020e1a64 | WorldObj::SetOwner | vtable +0x4c in all 13 object vtables: *(u8*)(obj+0xc5) = owner |
| 0x020cf8d0 | Unit::GetColorIndex | vtable +0x6c: 8 (grey) if done (+0xc7), else owner |
| 0x020353a8 | GfxObj::SetPalette | *(u8*)(obj+0x14) = value |
| 0x020d0244 | Unit::ResetAnim | picks an anim (FUN_020d02dc) and restarts it via vtable+8 |
| 0x0210c370 | FogManager::RemoveSight | decrements team visibility over the object's sight radius (FUN_020e1b34) |
| 0x0210c408 | FogManager::AddSight | increments team visibility / explored over the object's sight radius |
| 0x0210c884 | FogManager::OnObjPlaced | WorldObjPlacedEvent listener: AddSight; if TownCenter, Spies reveal for every Spies owner on another team |
| 0x0210c738 | FogManager::OnObjRemoved | WorldObjRemovedEvent listener: RemoveSight; if TownCenter, undo the Spies reveal |
| 0x0210d820 | FogManager::AddSpyReveal | 3×3 around the TC on the researcher team: explored = 1, visCount += 1 |
| 0x0210d53c | FogManager::RemoveSpyReveal | 3×3 around the TC: visCount −= 1 |
| 0x0210e41c | FogManager::ctor | singleton (0xac bytes); registers the Removed/Placed/FinishedMoving/MapLoaded listeners |
| 0x020e1df0 | WorldObj::SetPosition | sets +0xa8..+0xb0; first time (+0xc9 == 0) posts WorldObjPlacedEvent and sets +0xc9 = 1, afterwards WorldObjMovedEvent (not in decomp/) |
| 0x020d6bb8 | Hero::CanConvert | Hero vtable +0x9c: Manhattan ≤ 1, not same team, 12 excluded types, no flag 0x20, category != 3, target+0xfd == 0 |
| 0x020d6a64 | Hero::TryConvert | Hero vtable +0x98 (not traced) |
| 0x020d0580 | Unit::SetDone | (T6) vtable +0x54; with 0 clears +0xfd (conversion-attempted flag) |
| 0x020f8234 | IncomeUpgradeEffect::Apply | kind 0→stat18, 1→17, 2→19, 3 (relic)→21, 4→20 via Player::AddGlobalStat |

