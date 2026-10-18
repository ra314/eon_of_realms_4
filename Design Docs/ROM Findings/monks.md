# Monks: conversion & healing

Unit field offsets (WorldObj/Monk): +0x54 unit category, +0x58 unit-type hash, +0xb8 carried
item (item+0x50 == 2 → relic), +0xc5 owner player, +0xc6 age bitmask (bit n = age n, from data
key 0xee0296c9), +0xfb "convertible" flag, +0x164 heal amount, +0x168 base convert chance.

## Flow
1. `ConvertCommand::Create` (0x0211035c) rolls `roll = rand() % 100` *when the order is issued*;
   it is serialized (7 bits) with the command so all players see the same result.
2. `ConvertCommand::Update` (0x02116220): first tick (Start at 0x021163a4 pre-loads the counter
   to 45) calls `Monk::TryConvert` (vtable+0x98, 0x020d3f38); 45 ticks later cleanup/UI refresh.
3. `Monk::TryConvert` first calls `Monk::CanConvert` (vtable+0x9c, 0x020d3d74).

## Eligibility (0x020d3d74)
target alive; target tile visible to monk's player; target is a unit with +0xfb set; not
on the monk's team; Manhattan distance ≤ 2 tiles; FUN_020cc6dc(target)==0; target+0xca==0.

## Success chance (0x020d3f38), integer %
```
chance  = base + base * GetStatModifier(player, 2, cat, type) / 100
        + 15  if monk within 1 tile of target
        - 20  if target is an Imperial-age unit (+0xc6 bit 4)
        - 10  if target type ∈ {Champion, Paladin, Trebuchet, War Wolf, Hand Cannoneer}
        + 15  if monk is carrying a relic
success  ⇔  roll (0..99) < chance
```
Base (data key 0xed3d7fec): Monk = 20 (rom/data/cdc178be), Elite Monk = 40 (rom/data/6f10110a).
Heal (key 0xb665e977): Monk 20, Elite Monk 30, scaled by stat 1 (`Monk::Heal` 0x020d42ac).
On success `FUN_020d1a78(target, monkOwner)` transfers ownership and target vfunc+0x54(1) is called.

## Technologies that raise conversion (stat 2)
Research definitions: `rom/data/2f724a3a` (node `research`, id key 0xa3180fa5, building key
"Church" = Monastery, cost keys 0xc0d6fdae / 0x116ff02c, age 0xee0296c9). Names come from the
tech-tree file `rom/data/0296276b` (leaf name hash → research id via 9102a88d/5ce1876a).
All IDs/keys are **sdbm** hashes of names.

| tech | age | research id | effect (per StatUpgradeResearchEffect) |
|---|---|---|---|
| Redemption | Castle (3) | 0xb8d9a3db | kind 0x4807ebe8 (→stat 1, heal) +15 Monk & Elite_Monk |
| **Fervor** | Castle (3) | 0xc9358036 | kind 0x7e5ddaf3 (→stat 2, convert) **+10** Monk & Elite_Monk, cat INF(0), all ages |
| Sanctity | Castle (3) | 0x11b2250d | kind 0x44e5b400 (→stat 5) +25 |
| Atonement | Imperial (4) | 0x444bd6a1 | kind 0x4807ebe8 (→stat 1, heal) +15 |
| **Block_Printing** | Imperial (4) | 0x04113ab7 | kind 0x7e5ddaf3 (→stat 2, convert) **+10** Monk & Elite_Monk |
| Illumination | Imperial (4) | 0x0797eb1f | effect node 0x86f41b06, value 50 |

Apply path: StatUpgradeResearchEffect::Apply (0x020f845c) → Player::AddStatModifier (0x020fc890)
adds the amount to the per-unit-type override for Monk / Elite_Monk; Monk::TryConvert reads it
through Player::GetStatModifier(player, 2, cat 0, type). Bonuses add: Fervor+Printing = 20.
Effect on chance is **relative**: base*(1+bonus/100), integer-truncated:
Monk 20 → 22 (one tech) → 24 (both); Elite Monk 40 → 44 → 48.
