# Cut, unused and unfinished content — Age of Empires: The Age of Kings (DS)

Everything here comes from the user's own ROM (NTR-AEKE-USA). Addresses are arm9 RAM, string ids index the
string bank `rom/data/6343aad3` (decoded in `notes/game_text.md`), and data files are `rom/data/<hash>`.

Confidence tags: **[verified]** = read in code/data; **[likely]** = strong inference; **[guess]** = pairing or
interpretation not proven. Nothing here was tested in an emulator.

Sources: this session's work plus earlier findings in `Eon of Realms 4/Design Docs/ROM Findings/ALL.md` and `T9.md`.

---

## 1. Hidden debug button-combo cheats (still live in retail code)

`World::SetupMatch` 0x020f09f0 calls `InputManager::RegisterCombo` 0x0204bbc4 four times, but only on the branch
where its second argument is 0. That is probably a normal new match; I have not confirmed what the argument
means. The input loop `InputManager::Update` 0x0204bfac → `MatchCombos` 0x0204b90c checks every new button press
against each combo. Any wrong key resets that combo's progress. No debug flag gates this. **[verified code; untested in game]**

Each cheat prints a debug line (`Cheat - …!!!`) that only shows up on a debug console.

| Combo (press in order during a match) | Function | Effect |
|---|---|---|
| ↑ ↓ ↑ ↓ L R X X X Y | `Cheat::UnlockAllMissions` 0x020e8ab0 | unlocks every campaign mission (`FUN_02107494`) |
| Y Y X X R R | `Cheat::AssignEmpirePoints` 0x020e89e0 | +250 Empire Points to the profile |
| ← L ← L ← R | `Cheat::ConstantGlobalEvents` 0x020e8940 | sets the random-event chance (world+0x124, normally from `edb0f53b`) to 100% |
| ← ← L → → R | `Cheat::AddFoodGold` 0x020e88b0 | active player +500 food, +500 gold (its debug print reuses the "ConstantGlobalEvents" string, a copy-paste slip) |

There are two more cheat functions that **nothing registers**, so they can't be reached at all **[verified: no pointer or call to them anywhere in arm9]**:
- `Cheat::CompleteCurrentMission` 0x020e8968: "Cheat - CompleteCurrentMission!!!", awards game-end EP / ends the mission.
- `Cheat::UnlockAllBonusItems` 0x020e8a4c: "Cheat - UnlockAllBonusItems!!!", unlocks the 8 EP-shop bonus units (`BonusItems::UnlockAll` 0x02105870).

Related leftovers:
- **`DebugInputContext`** (RTTI `17DebugInputContext`, name string "DEBUG CONTEXT"). It has a vtable (0x021a2484) and a
  singleton creator (0x02055774), but nothing ever uses the singleton global 0x021bbf50. It looks like a removed
  debug-input mode. **[likely]**
- **L+R+Start+Select** is checked by `InputManager::CheckSoftReset` 0x0204be48. This is the standard DS soft reset, not cut content.

## 2. Test, demo and prototype maps

### 2a. Names in the string bank that no menu lists
None of these appear in the map/campaign list file `9d0f55e6` (game file 0x72a), which lists every playable map by name. **[verified]**

| id | name |
|---|---|
| 46 | TEST Level |
| 47 | E3 Multiplayer Demo |
| 48 | E3 Single Player Demo |
| 49 | Combat DEMO Map |
| 112 | Testbed - Saving |
| 122 | Testbed - AI Capture |
| 124 | Testbed - Heroes |
| 126 | Testbed - Siege |
| 128 / 132 | Testbed - Victory (twice) |
| 130 | Unit Testbed |
| 232 | **DEMO--Alpha--DEMO**: slot 7 of the Joan of Arc campaign (its key c67cdcf6 follows Joan's six missions c67cdcf0–f5) |

The playable map names each have a description string in the next id. The test maps' description slots (113, 123,
125 … 133) are blanked to the placeholder `[?\`.

The E3 names suggest these maps came from a build shown at an E3 trade show, the game industry's annual expo. **[likely]**

### 2b. Ten real map files nobody can select
arm9 0x0219e828 holds a **map-script table**: 73 entries of `{map hash, two u16 ids, script function}`. Each map
hash matches the u32 at offset 0xc of a map data file. The menu list covers 63 of them: 28 campaign missions
(5 Genghis, 6 Joan, 5 Minamoto, 6 Richard, 6 Saladin) plus 35 skirmish/scenario maps. **These 10 have a complete map
file and a script slot, but no menu entry** **[verified]**:

| map hash | data file | size (W×H) | script | notes |
|---|---|---|---|---|
| 2b36a275 | 485be0d2 | 20×20 | stub (0x02003980) | first table entry, before the Genghis missions |
| 642dfe29 | 840f2f28 | 20×20 | stub | same terrain set as 2b36a275 |
| 6e95f45d | 00fbf17c | 18×24 | stub | |
| c0d0bbd3 | 61ff1ab2 | 18×24 | stub | same size/terrain set as 6e95f45d |
| 55d1845b | d83e22fa | 44×32 | stub | big (30 KB) map, sits among the skirmish maps; the size suits a demo map **[guess]** |
| 17262939 | 4b645a38 | 15×15 | stub | **all plains**, a blank arena (fits "Unit Testbed") **[guess]** |
| cbb51475 | 54b43974 | 10×10 | **real script** 0x02033eac | plains + a desert block |
| 4d905800 | 493261ff | 14×14 | **real script** 0x02034268 | a square road loop, mountains, swamp |
| 37c3b6c5 | 0498dbc4 | 10×10 | stub | mixed terrain ringed by ocean, a "one of everything" terrain test **[guess]** |
| 7c5a288b | fbb4afea | 30×30 | stub | |

I couldn't recover the exact name→map pairing (the hashes come from internal names I couldn't brute-force), so
which file is "Testbed - Siege" and so on is unknown. The terrain letters are 'a' + terrain id
(a Plains, b Desert, c Mountains, f Swamp, g Ocean, k Road; this mapping is inferred from the terrain table order).

The two test scripts reuse campaign lines in nonsense ways, which is typical of developer test maps **[verified]**:
- 0x02033eac (10×10 map): ten one-shot triggers. Each one shows speaker **"Antoku:"** with Joan's defeat line *"Our
  beloved Maid has perished! Her divine message of hope is now lost."* (string 732).
- 0x02034268 (14×14 map): four triggers. Speakers "Jean de Metz:", "Antoku's Mother:" (*"ANTOKU?! NO!!!!!!!!"*) and
  "Takezaki:" ("..."), plus Genghis's line *"We have the dogs outnumbered and outclassed!"*

```
10x10 (cbb51475)   14x14 (4d905800)    10x10 (37c3b6c5)
aaaaaaaaaa         aaaacaaaakaaaa      ggaaaagggg
aaaaaaaaaa         akkkkkkkkkaaaa      gaappaaagg
aaaaaabbaa         akaaaaaaakaffa      aaafeabbgg
aaaaaabbaa         akaaaaaaakaffa      affaaabbag
aaaaabbbaa         akaaaaaaakaaaa      affcfabbag
aaaabbbbaa         akaaaaaaakkkka      aaaaadbbag
aabbbbbbaa         akaaaaaaakaakk      gabbbbbbag
aabbbbbbaa         akkkkkkkkkaaka      ggbbbbbbag
aaaaaaaaaa         aaaaccakaaaakk      gggaaaaagg
aaaaaaaaaa         ffaaacckaaaaaa      gggggaaggg
                   ffaaccckaaaaaa
                   aaaacaakaaaaaa
                   aaaaaaakkaaaaa
                   aaaaaaaakaaaaa
```

## 3. A cut AI personality: "Newton"

The string bank has a full set of AI personality names and descriptions (ids 14–45): Attila, Ave, **Newton** and
Turtle, each with -easy/-med/-hard variants. Newton's description reads:
*"Newton is enthralled by the light of scientific progress, and delights in seeing his units trained to the latest specifications."*

The code's AI table at 0x0219e7b8 has only **9 entries: Attila1-3, Ave1-3, Turtle1-3**, each pointing to its own AI
config file (game files 0x33d–0x345). There is no "Newton" anywhere in arm9 or in any data file, and no
Newton1-3 hash. The research-focused AI was written into the text but never implemented, or was removed. **[verified]**

## 4. Unfinished or disabled gameplay systems

| Feature | What's there | Status |
|---|---|---|
| **Town Center walls** ("Build Walls" / "Upgrade Walls") | command, purchase code, DEF and range hooks | Never offered; price and bonus fields are never filled in. See §4a.1 |
| **Garrisons / buildings that shoot** | Tower/Castle/TC attack stats in data, targeting and strike code | Strike code has no callers; only a garrison ATK hook is live, and it yields 0. See §4a.2 |
| **Hero conversion** | Joan has a 45% convert chance in her data; `Hero::CanConvert` / `TryConvert` | Joan-only; the attempt would have ended your whole day. Unreachable. See §4a.3 |
| **Free "Upgrade" (promote) button** | `UpgradeUnitCommand` → `Unit::Promote` | Never offered; untranslated debug label. See §4a.4 |
| **"Drop Relic"** | translated label, working click handler | Monk never offers it. See §4a.5 |
| **Ability "Fire then Move"** (bit 7) | working battle code | No unit has it. See §4a.6 |
| **Ability "Elite Killer"** (bit 5) and an unnamed bit 17 | name string, info-screen slot | Never tested in code, in no data file. See §4a.7 |
| **"Rest" button** (found during §4a) | `RestCommand`, label "Rest", bit 0x4 | `Unit::CanRest` 0x020d040c is a stub `return 0`; resting became automatic. See §4a.8 |
| Hero-power conditions "on a Church or Wonder", "hero hasn't moved", "no friendly unit adjacent", and a "self" target mode | `HeroPower::IsConditionMet` 0x020d8858, `HeroPower::Apply` 0x020d7074 | Implemented but **no hero power uses them**. Joan's tutorial still says, in the line right after the Divine Purpose line, it *"can only be used when you are positioned on a Church or Wonder"* (string 1741), though no shipped power uses that condition **[verified code, T5; which power line 1741 means is likely]** |
| Non-instant (multi-turn) hero powers | re-apply path in `Player::BeginTurn` 0x021000b8 / `EndTurnReset` 0x020ff428 | Dead in practice: every shipped power is instant **[verified, T5/T9]** |
| Stat-upgrade kinds 8/9 (building attack stats) | `StatUpgradeResearchEffect` handles them | Used by **no data file** **[verified, T9 §3]** |
| Terrain `specials` field, terrain flag 0dce6960 | stored in the terrain data | `specials` is never read; the flag is false on all 17 terrains **[verified, T0]** |
| FARMFLAG placeable (type 9) | — | Never created during play; only mission scripts can place it **[verified, T9 §9]** |
| Scenario time limit 999 | `GameRules::CheckVictory` 0x02103d58 maps 999 → 1 day | Hidden or debug value **[likely, T7]** |
| Treadmill Crane for the AI | AI ResourceTree leaf ac8e7133 points to no research | Humans can research it; the **AI never can** (broken link) **[verified, T9 §6]** |

### 4a. A closer look at the first seven

All addresses re-read this session. The action menu (`ActionMenu::Build` 0x020b0a68) shows a button for each bit that
an object's `GetActionFlags` returns. Every bit a `GetActionFlags` can return comes from one literal table at 0x0219fa38. I matched
each entry to the function that uses it:

| bit | button (action id) | produced by |
|---|---|---|
| 0x1 / 0x2 / 0x20 | Move / Attack / Powers | Unit, CombatUnit, Hero |
| **0x4** | **Rest** (3) | Unit, but only through the stub `Unit::CanRest`, so **never** |
| 0x8 / 0x10 / 0x200 / 0x800000 | Build / Repair / Finish Building / Demolish | Villager 0x020ca9b0 |
| 0x40 / 0x80 / 0x20000 / 0x40000 | Heal / Convert / Capture Relic / Donate Relic | Monk |
| **0x80000** | **Drop Relic** (0xe) | **nothing** |
| 0x400 / 0x800 / 0x1000 / 0x8000 | Train / Trade / Hire / Return Hero | buildings |
| **0x2000 / 0x4000** | **Build Walls / Upgrade Walls** (10) | TownCenter, behind conditions that are never met |
| **0x10000** | **Upgrade** (0xb) | **nothing** |
| 0x100000 / 0x400000 / 0x1000000 | (Unit state) / Merge Units / Age Up | Unit, TownCenter |

The commands behind the hidden buttons are also referenced by `CommandFactory::RegisterAll` 0x02171890. That is a
startup routine that registers one prototype of every command class so commands can be rebuilt from network packets,
not AI code. So the menu is the **only** place that could issue them. **[verified]**

#### 4a.1 Town Center walls: abandoned partway, with code and data out of sync
- **Buttons.** "Build Walls", "Upgrade Walls" and "Upgrade" are the only three buttons whose labels are hard-coded UTF-16
  English text (`FUN_02059964` with literals at 0x021ad0f4/0x021ad11c/0x021ad10c). Every real button uses a
  translated string id. They were programmer placeholders that never got real text.
- **Offer conditions** (`TownCenter::GetActionFlags` 0x020d2b08):
  - *Build Walls* (`TownCenter::CanBuildWalls` 0x020d2930): TC active, bit 0 of a per-player u16 table at 0x021c2570
    (indexed by owner), and TC+0x10c bit 0 clear. **Nothing writes that table.** Its only two references are these
    two readers. That bit was meant to be a "walls researched/unlocked" flag that no research ever sets.
  - *Upgrade Walls* (`TownCenter::CanUpgradeWalls` 0x020d2998) needs TC+0x10c bit 0 **set and clear at the same time**,
    so it is always false. Probably a bug left in code that was never finished.
- **Purchase** (`TownCenter::UpgradeWalls` 0x020d284c, run by `UpgradeWallsCommand::Update` 0x02114c38; both
  buttons post the same command): pays food TC+0x12c and gold TC+0x128, then wall level +0x124 += 1 and sets
  TC+0x10c **bit 1**. It never sets bit 0, so even if the button could appear, "Build Walls" would never switch over to
  "Upgrade Walls". The two parts were never wired together.
- **Data side was removed.** `TownCenter::LoadProps` 0x020d2bb0 resets the wall level to 0, then **loops over all of
  the TC's data keys and does nothing with any of them**. The key-matching body was compiled out, which is probably
  where the wall price and bonus keys used to be read. No code sets +0x128 (gold price), +0x12c (food price) or +0x130 (DEF per level).
- **Effects it would have had.** The TC's wall value (vtable+0xa8 = 0x020d2430, `+0x130 × +0x124`) is added to the TC's
  own defense (0x020d2818) and, through `Combat::GetDefenseBonusPct`, to buildings next to a TC. The range code also
  forces attackers of a walled TC down to range 1, so archers and siege would have to come close. With the fields empty, all of this is 0.
- The Town Center is itself a subclass of `DefensiveBuilding` (RTTI `10TownCenter` → `17DefensiveBuilding`), the same
  base as Tower and Castle. Walls were built on top of the cut "buildings fight" layer (4a.2).

**Verdict:** a partly built TC fortification upgrade with levels. The UI and command plumbing exist; the unlock flag,
prices and bonus values were removed, and the two button conditions contradict each other. **[verified]**

**In Eon of Realms:** restored as the optional "Town Center walls" match setting (REQUIREMENTS.md §5.12, DIVERGENCE §18 #28):
three levels gated by Feudal / Castle / Imperial, 225 food / 150 gold each, +25% DEF per level to the TC and its town
buildings; a walled TC can be attacked only from an adjacent tile, siege excepted.

#### 4a.2 Towers, Castles and Town Centers that fight
- **Class.** Tower, Castle and TownCenter all derive from `DefensiveBuilding` (RTTI string 0x021a07d0; the vtables
  share `DefensiveBuilding::LoadProps` 0x020d9bdc).
- **Data is still there.** Keys read by that loader: `attack_range` (b1eb68e6) → +0x114, `attack_bonus` (fe92e6c8) →
  +0x118, `attack_range_bonus` (9aea6e26) → +0x11c. Values:
  | building (file) | attack_range | attack_bonus | attack_range_bonus |
  |---|---|---|---|
  | Tower (80cd9688) | 3 | 0 | 1 |
  | Castle (9c6d6bf7) | 3 | 0 | 1 |
  | Town Center (4fd425c6) | 3 | 0 | 0 |
  So all three were designed to **shoot at range 3**. Towers and Castles would also give **+1 range** to a unit inside them.
- **Code that exists but nothing calls** (no BL, no pointer, in no vtable):
  - `CanTarget` 0x020d99b8: building is built, not busy, target on another team and within range.
  - `Strike` 0x020d9b3c → `ComputeStrike` 0x020d9b64: sets a "fired" flag (+0x120) and damages the target through the
    normal `Combat::ComputeStrikeDamage` with the building as attacker.
  - `GetRangeBonus` 0x020d98a0 (and a copy at 0x020d2440): `built ? attack_range_bonus : 0`.
  These were probably once virtual methods. They are no longer in any vtable, so the interface was removed and the bodies left behind.
- **The one live piece.** `Unit::GetBuildingAttackBonus` 0x020cf5a4 → `DefensiveBuilding::GetAttackBonus` 0x020d9a7c
  gives a unit standing in a Tower, Castle or TC an ATK % of `(attack_bonus + stat7) × (100 + stat8) / 100`.
  attack_bonus is 0 everywhere, and stats 7/8 come only from research kinds 8/9, which no data file uses. Result: always +0%.
- **Tutorial evidence.** The Tower tutorial reads: *"Units in a Tower gain a Defense Bonus as well, like in other
  buildings."* It is followed by **two `<DELETE ME>` lines (1149–1150)**, then "Overall, Towers are a great boon…".
  That is exactly where text about the cut range/attack bonus for garrisoned units, or the Tower shooting, would go.
  The Castle text (1182–1183) likewise only mentions a "Defensive Bonus for occupying units".

**Verdict:** Towers, Castles and TCs were going to attack enemies within 3 tiles, and garrisons would get +1 range (and
possibly ATK). The data survived, but the attack logic was disconnected. Garrisons keep only the DEF bonus. **[verified]**

**In Eon of Realms:** two optional match settings. "Garrison bonus" (DIVERGENCE §18 #17) gives the garrison ATK % and
+1 range; "Buildings attack" (REQUIREMENTS.md §9.6, DIVERGENCE §18 #27) lets each Tower, Castle and TC fire once a turn
at an enemy unit within the ROM's range 3, with our own ATK values (100 / 150 / 75), never countered.

#### 4a.3 Hero conversion: designed for Joan of Arc only
- `Hero` is a **subclass of Monk**. `Hero::LoadProps` 0x020d8f74 calls `Monk::LoadProps`, and the Hero vtable 0x021b0808
  reuses Monk methods. The only file key with a conversion chance (`ed3d7fec`) is read by `Monk::LoadProps` 0x020d4540.
- **Only Joan's files have it:** Joan1 62a6f75e, Joan2 a693565f, Joan3 ea7fb560, Joan 90109051 and Joan1_Tutorial
  288c9e7d all set **convert chance 45**. For comparison, Monk is 20 and Elite Monk 40. No other hero sets it. In the shipped
  game Joan still loads a 45% conversion chance and never uses it.
- **Rules it would have had** (`Hero::CanConvert` 0x020d6bb8, Hero vtable +0x9c): target is an enemy within **1 tile
  (orthogonal)**, not a Monk/Elite Monk, not any of the 10 civ unique units (Samurai, Throwing Axeman, Longbowman, Mangudai,
  Mameluke and their Elite forms), not a hero (type flag 0x20), not siege, and not already targeted by a conversion this
  turn. Unlike a Monk it has **no visibility check**.
- **The cost:** `Hero::TryConvert` 0x020d6a64 first queues a **`CompleteTurnCommand`**. That is the "End Day" command
  (`CompleteTurnCommand::Execute` 0x0211494c starts any pending research and runs `Player::EndTurnReset`). Then it rolls
  through `Monk::TryConvert`. **A Joan conversion attempt would have ended your entire turn.** That is a heavy price, and
  may be why it was cut.
- **How it was disabled:** `Hero::GetActionFlags` 0x020d8ed4 calls the CombatUnit flags plus Powers and skips Monk's, so
  the Convert button never appears. Every AI path that issues ConvertCommand checks for Monk/Elite Monk. **[verified]**

**In Eon of Realms:** restored as the optional "Joan converts" match setting (REQUIREMENTS.md §10.4, DIVERGENCE §18 #30):
adjacent targets with the rules above (a visibility check kept, as for every action), the Monk formula from base 45
(60% adjacent, 40% against Imperial units), costing only her action instead of the whole turn.

#### 4a.4 "Upgrade": a debug promote button
- Button bit 0x10000 → action 0xb → `UpgradeUnitCommand` → `UpgradeUnitCommand::Update` 0x02114d38 →
  `Unit::Promote` 0x020cf664 and a refresh (0x020e0f40). There is **no cost, age or research check**. It would instantly
  promote a unit to its next form, e.g. Militia → Man-at-Arms.
- **No `GetActionFlags` returns 0x10000**, and the label is the untranslated "Upgrade". In normal play, promotion happens
  automatically on age-up. This was a developer shortcut for testing promotions. **[verified]**

#### 4a.5 "Drop Relic": finished except for one condition
- Unlike the debug buttons, it has a **translated label** (string 348) and a **complete click handler**:
  `ActionMenu::OnAction` 0x020b1d20 case 0xe builds a `CapturePlaceableCommand` with actor = monk, item = the monk's held
  relic (+0xb8), release = 1, pickup = 0. `CapturePlaceableCommand::Update` 0x02114f0c and `Placeable::Release`
  0x02102f04 then drop it on the monk's tile.
- `Monk::GetActionFlags` 0x020d38ac has only four checks (Heal, Convert, Capture, Donate). A "can drop" check (and its
  literal-table slot) was removed, so bit 0x80000 is never set.
- **Gameplay effect of the cut:** a monk who picks up a relic can only get rid of it by **donating it to an own Church**
  (or by dying, when it drops). You can't put it down to free the monk for healing or converting. **[verified]**

#### 4a.6 "Fire then Move": fully working, unused
- After a battle `AttackCommand::Update` 0x02116798 normally ends the attacker's turn (vtable+0x54, done). If the
  attacker has special **bit 7**, it instead logs "attacker has special FIRE THEN MOVE" and only clears the "acted" byte +0xfc
  (`Unit::SetFlagFC` 0x020cf434). The unit **can still move after attacking**: classic hit-and-run.
- The info-screen name exists ("Fire then Move", string 2821, slot 7 of the special-name table 0x0219f790). There is no
  battle popup string, but none is needed for this effect.
- **No unit uses it:** across all data files, the `special` values that appear are 0–4, 6, 8–16 and 18–27; 7 never appears.
  The design probably meant it for horse archers/Mangudai (who instead got First Strike). **[verified code+data; intent guess]**
- A related hook is dead too: hero powers can store a temporary special in unit+0xf5 (`HeroPower::Apply`), but nothing
  reads +0xf5 and no power record sets one.

#### 4a.7 "Elite Killer" (bit 5) and bit 17
- **Elite Killer:** name string 2819 and slot 5 in the special-name table, so it would show in Unit Info. Unlike
  every ability with a combat effect, it has **no "…!" battle popup string**. No code tests mask 0x20 on the specials
  field, and no data file has special 5. Its meaning can only come from the name: presumably a bonus against
  Elite-rank units. It was cut before any code was written.
- **Bit 17:** its name-table entry is **0** (no name). It sits between Skirmish (16) and Volley (18), and the table is
  roughly alphabetical by internal name. It is never tested and in no data file: an empty slot left after an ability was
  removed or renumbered. **[verified]**

#### 4a.8 Found along the way: the manual "Rest" button
- Bit 0x4 → "Rest" (string 375) → action 3 → `RestCommand`. Its condition `Unit::CanRest` 0x020d040c is literally
  `mov r0,#0; bx lr`, so the button never appears.
- Resting itself became **automatic**: at turn start `Unit::AutoRestHeal` 0x020d0958 heals any ready unit standing on a
  finished, active building. The tutorial still has the old flow: "Would you like me to explain Resting for you?",
  then two **"Delete me"** lines (1173–1174) where the button instructions were, then "You can continue Resting a unit
  until it is completely healed." **[verified]**
- The heal is **+20 HP**: `FUN_020d03fc` calls `WorldObj::AddHP` (0x020e198c, via the pointer at 0x020d0408) with
  0x14, capped at max HP by `WorldObj::SetHP`. Conditions in 0x020d0958: a building on the unit's tile with HP > 0,
  built (+0x109, set by `Building::SetBuilt`) and active (+0xfc, set by `Building::SetActive`), and the unit ready
  (+0xfb). There is no owner check. The dead `RestCommand` (`FUN_02115c48`) heals the same 20. **[verified 2026-10-28]**
  **In Eon of Realms:** REQUIREMENTS.md §7.10.

## 5. Units that exist but you normally can't get

- **Elite_Light_Cavalry** (Imperial, 195f/50g, string 3429 "Elite Light Cavalry"): a complete unit definition, but no
  building trains it and Light Cavalry promotes to Knight instead. It also gets no civ cost deltas. **[verified, T0/T4]**
- **SpearmanSquat**: a Feudal spearman variant (sight 3, locked, needs 2 unlock points). It's listed in Japanese cost
  data, but no building trains it. Possibly a cut "crouching spearmen" formation or animation test. **[verified data; purpose guess]**
- **Mercenary-only units** from civs not in the game (Celtic Woad Raider, Viking Berserker, Persian War Elephant,
  Knight Templar, Turkish Janissary, Chinese Chu Ko Nu, plus Elite versions) come only from Market hire at a 25% chance.
  They are live, not cut, but they do hint at the PC game's wider civ roster. **[verified, T7]**
- Campaign-only characters (`C_Bertrand`, `C_Jean`, `C_Reynald`, `C_Ship`, `C_TradeCart`, …) and `Joan1_Tutorial` are
  used by missions, not cut. `C_Ship` can never be attacked and never attacks. **[verified, T1]**

## 6. Deleted / blanked text

### 6a. Explicit deletion markers (`delete me!`, `Delete me`, `DELETE ME`, `<DELETE ME>`, `(deleted)`) **[verified]**
| ids | context (neighbouring lines) |
|---|---|
| 12–13 | `(deleted)`, between the Imperial Age quote and the AI names (what it was is unknown **[guess]**: maybe a removed age banner or AI entry) |
| 1052–1054 | Joan tutorial, **unit merging**: between "Units must be adjacent before they can Merge." and "When you confirm, the first unit will move into the second's space…". Merging itself is live (`Unit::CanMergeWith` 0x020cf1cc, `MergeUnitsCommand`); only part of its explanation was cut |
| 1199 | tutorial on Goals ("If you fall in battle, this Goal will no…") |
| 1556 | terrain tutorial, after "…whether in attack, defense, or town construction." |
| 1565–1566 | combat tutorial, after "…the defenders counterattack from the right." |
| 1625–1627 | unit-type tutorial, after "high terrain … can increase their Range." |
| 1718–1727, 1729 | **11 lines** of the Hero Powers tutorial (between "This mission would be hopeless if we didn't have you leading us, Joan." and "Your Hero Powers are now activated…"). This is the biggest single tutorial cut |
| 1745–1747 | Hero Powers tutorial, after "You'll find a list of powers in your command menu." |
| 1149–1150 | `<DELETE ME>` ×2 in the **Tower** tutorial, right after "Units in a Tower gain a Defense Bonus as well…": the cut garrison bonus (§4a.2) |
| 1173–1174 | `Delete me` ×2 in the **Resting** tutorial, where the removed Rest button was explained (§4a.8) |
| 1366 | `DELETE ME`, Age Up tutorial, between the age requirements line and "You'll be given the option to Age Up, at a cost." |
| 1418 | `DELETE ME`, Wonder tutorial, after "Building a Wonder like the Cathedral is an immense undertaking." |
| 1437 | `DELETE ME`, Wonder/relic tutorial, before "It's the sacred relic!" |
| 3323 | `DELETE ME` in a terrain "Buildings Allowed" info table |

### 6b. Blanked campaign dialogue (`[?\` placeholder) **[verified]**
These slots sit inside mission dialogue runs, so whole lines were removed from those scripts:

| ids | mission context |
|---|---|
| 394–396 | Genghis, *The Tatars* (Kerait/Tatar mission, after "The Kerait town is about to fall!") |
| 437–439, 447 | Genghis, *Japan Invasion* (around the Japanese temple lines) |
| 531–532 | Joan, *Escort to Chinon* |
| 700, 722–724 | Joan, Orléans missions (Bastille des Tourelles) and *Crowning of King Charles* ("Capture the witch and her would-be King…") |
| 758 | Minamoto, Taira missions |
| 812–814 | Richard, probably *Cyprus* (before King Isaac's "My Lord, please be merciful!") |
| 834–836 | Richard, Saracen/Templar reinforcement lines (likely *The Siege of Acre*) |
| **882–899, 901** | Richard, *The Taking of Jerusalem*: about **19 consecutive blanked lines**, the biggest cut. It hints at a longer scripted Jerusalem siege |
| 925, 967–978 | Saladin, *Rising to Power* (Nur ad-Din / Bastra; 12 lines around the Bilbeis pilgrim-caravan event) |
| 992–994, 1002, 1008–1009, 1014–1018 | Saladin, *Reynald's Raiders* / *Reclaiming Jerusalem* (Reynald, Templar lords, Jaffa) |
| 1039 | Saladin, *The Battle of Arsuf* |

### 6c. Unused event and ruin outcomes **[verified, T7]**
Strings 2677–2678 **"Enemy Bandits"** and 2683–2684 **"A Holy Treasure" / "You have found a holy relic!"** sit among the
ruins outcomes. No code or data refers to them. They are two cut ruin results: an ambush, and a relic found in ruins.

### 6d. Other developer leftovers in the string bank **[verified]**
- 3093, 3121, 3133, 3182: **"DON'T NEED THIS STRING?"**, a writer's note left next to each age name (Castle/Dark/Feudal/Imperial Age).
- 380: **`Yes = "{YES}s", No = "{NO}s". I've told you {N}d times.`**, a printf/formatting test string.
- 369: **"STRING MISSING!"**, the fallback text.
- 333, 345, 354, 359, 374, 384: font/charset test strings (full alphabet, `0123456789ABCDEF`, `!"#$`).
- 207 **"\*Mercenaries"** and 162 "Trains Mercenaries", along with many blank `" "` slots in the building-info tables
  (158, 169–185). Those are unused rows in the "Specials:" column of building info.
- 4 AI difficulty name sets ("Attila-easy/-med/-hard" …), while the code uses the internal names Attila1/2/3.
  Only the display text differs.

## 7. Things that look cut but are live (so you don't chase them)
- `SetAICheatsCommand`: posted by the AI code (0x02170b34 / 0x02171890). It's the AI difficulty bonus, not a leftover.
- Wireless multiplayer and hotseat (`NetworkManager`, `SendLevelCommand`, `RequestToJoinGameCommand` …) are live features.
- `MergeUnitsCommand` / "Merge Units": live (see 6a).
- The 8 `U_` bonus units (Mons Meg, War Wolf, Dopplehanders …) are EP-shop unlocks, not cut.

## 8. Ideas for further digging
- Make one of the 10 unlisted maps selectable (patch a `map` hash in `9d0f55e6`, or point a listed entry's hash at
  e.g. `17262939`) to see the test maps in game. Take care: the list is a hashed property tree, so the key layout must stay intact.
- Test the button combos in an emulator during a skirmish.
- The SDAT sound archive (`ece1ed58`) and graphics archive (`a9468d08`) haven't been checked for unused assets.
- Recover the internal map names (sdbm of an upper-cased name; see `notes/formats.md`) to pair test maps with their titles.
