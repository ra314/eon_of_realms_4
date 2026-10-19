You're continuing the ROM decompilation research for eon_of_realms_4, a PC clone of *Age of Empires: The Age of Kings* (Nintendo DS, 2006). Work in my local decomp workspace (ROM extract, decompiled arm9 code, the `scripts/` tooling, `notes/functions.md`) alongside a checkout of the eon_of_realms_4 repo.

## Read first
In the repo, `Design Docs/`:
- `ROM Findings/ALL.md` and `ROM Findings/monks.md`: everything traced so far. Reuse their function names, addresses and offsets, and don't redo work they already settle.
- `REQUIREMENTS.md`, especially §18 (Divergences), §18.1 (Unused Content in the Original) and §19 (Open Questions).
- `TODO.txt` §1.6 (Still to trace).
- The CSVs (`units.csv`, `buildings.csv`, `techs.csv`, `heroes.csv`, `terrain.csv`, `ages.csv`).

## How to report
- Write the findings to a new file, `Design Docs/ROM Findings/T9.md`. Use the same structure as `ALL.md`: one section per item, each with **Verdict** (CONFIRMED / WRONG / ANSWERED / NOT FOUND), **ROM evidence** (function addresses, offsets, data keys and literal pools you read), and **Exact rule** (pseudocode precise enough to implement). End the file with a summary table and a table of every new function you identified (address, name, one-line purpose). Add those functions to `notes/functions.md` as well.
- Don't edit `REQUIREMENTS.md` or `ARCHITECTURE.md`. For each item, add a short **Doc impact** line saying which section would change and how, or "none: confirms current text". I'll make the doc changes myself.
- In `TODO.txt`, tick the §1.6 items you answer and append a one-line `-> ROM:` result under each, the way §1.1–1.5 are annotated.
- If something can't be settled from code alone, say what in-game test would settle it (the scenario, what to do, what to observe).
- Some items below are rules I confirmed from playing the game. For those, look for the code that implements them. If the code disagrees, report the conflict; don't silently pick a side.

## Priority 1: blocks a game mode
1. **Score formula (TODO §1.6, REQUIREMENTS §13.4, §13.6).** Trace `FUN_020f9afc`, the per-player total score. I need:
   - how Military, Economy, Research and Exploration are each computed, with every input and weight. The manual lists units, buildings, military techs and damage dealt for Military; Villagers, economic techs, income and treasury for Economy; techs researched for Research; map explored and ruins cleared for Exploration;
   - how they combine into the total ("a balanced empire scores best", so not a plain sum);
   - whether Exploration counts the player's own explored tiles or the team's shared fog layer (`fog+0x78[team]`);
   - how Empire Points are awarded from the score at match end, including bonus objectives.

## Priority 2: possible missing gameplay rules
2. **Building range bonus (TODO §1.6, §19 #11).** Tower and Castle have `attack_range_bonus = 1` (TC 0). Find what reads it and whether a unit standing on a completed Tower or Castle gets +1 range, and whether that depends on ownership or activity. Check `CombatUnit::CanTarget` 0x020def44 and the range code around it.
3. **Garrison ATK bonus (TODO §1.6, §18.1).** `AttackBuilding::GetAttackBonus` 0x020d9a7c returns `floor((attack_bonus + stat7) × (100 + stat8) / 100)` for a unit on a Tower, Castle or TC. `attack_bonus` is 0 and no tech writes player stats 7 or 8. Confirm nothing else does: civ techs, scenario or mission files, campaign data, AI cheats, events. Say whether this and item 2 look like one unfinished "garrison" feature.
4. **TC wall bonus (TODO §1.6, §19 #3).** Building DEF % adds `TC[+0x130] × TC[+0x124]`. Find what sets `+0x130` (constructor, data file, research, scenario) and which purchases `FUN_020d284c` counts in `+0x124` (Villagers, research, trades, Age Up?). Is it non-zero in normal play? Give example values.

## Priority 3: open questions with working assumptions (REQUIREMENTS §19)
5. **Hero respawn (§19 #1, §8.4).** Find the Church action that resurrects a dead hero (the manual calls it "heal"). Report:
   - the cost: per-age stored cost, a flat value, or something else;
   - whether it goes through `WorldObj::GetFoodCost` / `GetGoldCost` (so category cost techs and hero-power discounts apply);
   - which form or stats the hero comes back with;
   - HP and readiness on arrival;
   - the conditions: single scenarios only? Church active? Tile free?
6. **TREAD_CRANE (§19 #2).** Is the tech-tree button that targets `ac8e7133` a dead button, or is it resolved to research `0227fd80` some other way? Can a player ever start it?
7. **Hero power on the first turn (§19 #5).** The Hero constructor sets `+0x265 = 1` (power used). Confirm whether a hero at scenario start, or a respawned hero, can use a power before its owner's first end of turn.
8. **Hero conversion (§19 #7).** Trace `Hero::TryConvert` (Hero vtable +0x98, 0x020d6a64) and the UI or command path that would trigger it. Can heroes convert, and with what chance, range and limits?
9. **Flag removal (§19 #8).** Find what removes the white flag (TOWNFLAG, type 6) and the Mill flag (MILLFLAG, type 7). Also report what the BUILDINGFLAG (8) and FARMFLAG (9) markers are placed on and when they're removed.
10. **Moving through allied units (§19 #9).** In pathfinding and move validation, can a unit pass through a tile held by an allied (same team, different owner) unit? Own units? Enemy units?
11. **Repairing allied buildings (§19 #10).** `RepairCommand` / `FUN_020cb0e0`: is there any owner or team check on the building being repaired?

## Priority 4: confirm decisions made from play experience or inference
12. **Relic actions.** From play, I know Monks have explicit **Capture Relic** and **Donate Relic** actions, both used while standing on the tile (distance 0), and a Church holds at most one relic. A Monk on the Church owner's team can take the relic out of an inactive Church. When a Church is destroyed its relic drops. Taking a relic out of an active Church is not allowed (we allow it as divergence §18 #15). Find:
    - the command classes for both actions and their eligibility checks;
    - the Church capacity check;
    - the drop on Church destruction and on Monk death (which tile, and what happens if a relic is already there);
    - what `Placeable::OnEnter` 0x02102fac case 2 ("relic pickup") actually does, given that capture is an explicit action.
13. **One research per turn (§11.1).** From play: you can't start two researches, or a research and Age Up, in one turn, and a Ruin's tech is immediate. Confirm `Player::SetPendingResearch` 0x020fd3c4 (`player+0x43b0`, busy counter `+0x43ac`, flag `+0x4398`) is the single slot that enforces this, and that Age Up uses it. Also explain the Patron of the Arts note "not limited to one research".
14. **Age Up timing (§3.3).** Confirm Age Up completes at the player's next turn start through `ResearchDB::CompletePlayerResearch`. Give the order inside `Player::BeginTurn` 0x021000b8 of: building completion, newly-trained heal, income, research / Age Up completion, promotion, Market refresh, random event roll.
15. **Trading (§6.3).** From play: each trade receives exactly 100 and you can repeat it with no per-turn limit. Confirm in `Player::CanBuyFood` 0x020fd96c / `BuyFood` 0x020fd8c8 and the gold pair: the fixed amount, whether a completed active Town Center is required, and whether any action or done flag is used.
16. **HP of placed and spawned units (§3.3, §12.1, §12.2).** From play: Ruin Loyal Followers and Birth Boom Villagers are spawned ready to act the same turn. Find the HP and readiness (`+0xfb`) they're created with, and the same for units placed by `Scenario::PlaceObjects` 0x020e35c0 (freeplay starting units included). We assume 100 HP and ready.
17. **Freeplay start.** Confirm freeplay starts with no buildings (only units) and 1500 food / 1500 gold, the `Player::ctor` defaults. Check whether the map or setup code overrides them.
18. **Mill and TC capture (§5.6).** `Building::GetDependents` 0x020db24c: confirm that any completed Mill captures the inactive Farms orthogonally next to it, even if it isn't on the old Mill's tile.
19. **Victory and teams (§13.6).** `GameRules::CheckVictory` 0x02103d58 marks every player without the qualifying Wonder as defeated, the Wonder owner's allies included. Check whether the end-of-game screen or ranking regroups allies into a team win anywhere. Also confirm the elimination rule (no units, no TCs, no Castles) and what happens to an eliminated player's remaining buildings.
20. **Network-session state 3.** `World::RollRandomEvent` 0x020e9424 skips the roll when `*(0x021c01f4)+0x98 == 3`, and Ruin and event spawns are skipped in the same state. Identify that state (set by `FUN_0205c4ac`): which wireless role it is, and what it means for multiplayer.
21. **TC placement and visibility.** `Player::CanPlaceBuilding` 0x020fbb80's generic checks include "tile in map/visible". Confirm whether every building placement requires the tile to be visible to the builder's team. The requirements don't mention it yet.
22. **Minamoto's hero powers.** His four forms lack ability bit 27 (Hero Powers), yet his powers are defined and used. Find what enables a hero's powers (the Hero class, `HERO_POWERS`, or something else), so we know whether the bit matters.

## Done when
`T9.md` covers every item above with a verdict, or with a clear statement of what's still unknown and the in-game test that would settle it. `TODO.txt` §1.6 is annotated, and `notes/functions.md` is updated. Then give me a short summary listing the items whose result would change REQUIREMENTS.md or ARCHITECTURE.md.
