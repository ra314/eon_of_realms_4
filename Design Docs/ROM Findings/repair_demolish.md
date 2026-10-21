# Building repair cost and demolish refund

Verified from arm9 code (re-read 2026-10-21); also covered in `Eon of Realms 4/Design Docs/ROM Findings/ALL.md` T3 §2.

Every WorldObj has max HP = 100 (set in every WorldObj constructor, never loaded from data), so HP is effectively a percentage.

## Demolish refund — `Building::Demolish` 0x020caa7c

Called from the DemolishCommand update `FUN_02113020`.

```
refundFood = (u32)(HP * GetFoodCost(bld)) / (maxHP * 3)    // = HP × cost / 300, truncated
refundGold = (u32)(HP * GetGoldCost(bld)) / (maxHP * 3)
player.food += refundFood; player.gold += refundGold
SetHP(bld, 0)                                              // removed instantly
```

- At full health you get exactly **⅓ of the cost** back. At 50 HP you get ⅙.
- **A Town Center takes its dependent buildings with it.** If the demolished building is a TownCenter, every building returned by
  `Building::GetDependents` 0x020db24c is refunded with the same formula and destroyed too.

## Repair cost — `Building::GetRepairFoodCost` 0x020dc194 / `GetRepairGoldCost` 0x020dc144

```
repairFood = (u32)(GetFoodCost(bld) * (maxHP - HP)) / maxHP   // truncated, not ceil
repairGold = (u32)(GetGoldCost(bld) * (maxHP - HP)) / maxHP
```

- **Affordability:** `Building::CanAffordRepair` 0x020dc09c requires food ≥ repairFood **and** gold ≥ repairGold.
- **Effect:** `Villager::DoRepair` 0x020cb0e0 (RepairCommand update 0x02115a6c) charges the player both amounts and sets the
  building's HP to 100. **Repair is always a full repair in one action**; there is no partial repair.
- **Eligibility:** `Villager::CanRepair` 0x020cb22c requires a building on the villager's tile with the **same owner**
  (allied buildings are excluded) that is damaged, built (+0x109) and affordable. There is no active check, so an
  inactive own building can still be repaired.

## Which cost is used

`WorldObj::GetFoodCost` 0x020e0794 / `GetGoldCost` 0x020e052c return the registry cost for the **active player's current
age**, minus civ-tech / `unit_discount` stats and any active hero discount. As a result:
- Both the refund and the repair price **rise on age-up**.
- Civ discounts (e.g. Frank Castle −100/−100, Japanese Mill/Mine −30/−30) and Treadmill Crane lower both.

## Example: 360 food / 240 gold building (Barracks, Stable, Archery Range)

| HP | Demolish refund | Repair cost |
|---|---|---|
| 100 | 120 food, 80 gold | — |
| 75 | 90 food, 60 gold | 90 food, 60 gold |
| 50 | 60 food, 40 gold | 180 food, 120 gold |
| 25 | 30 food, 20 gold | 270 food, 180 gold |

The tutorial lines 1153–1154 ("You will recoup some of the building costs when you demolish a building, but not
much.") match this: the refund is at most a third of the cost.
