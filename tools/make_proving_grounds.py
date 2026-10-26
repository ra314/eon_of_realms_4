#!/usr/bin/env python3
"""Writes Maps/proving_grounds.txt: a 22x22 battle map, point-symmetric (each tile equals the
tile rotated 180 degrees about the centre), with the same Castle Age army for both sides.

usage: python3 tools/make_proving_grounds.py Maps/proving_grounds.txt
"""
import json, sys

W = H = 22
P, F, HI, S, M, RD, FD, RV = "PLAINS", "FOREST", "HILLS", "SWAMP", "MOUNTAIN", "PLAINS_ROAD", "FORD", "RIVER"

# Top half, rows 0-10 (row 11 onward is this rotated). Legend:
# . plains  f forest  h hills  s swamp  m mountain  r road  ~ river  = ford  B bridge
TOP = [
    "ffff..........hh..ffff",
    "ff.............h....ff",
    "f.....r..........h...f",
    "......r...........hh..",
    "..hh..r...............",
    ".hhh..r......ff.......",
    "..h...r.....fff....ss.",
    "......r.....ff.....s..",
    "..ff..r...............",
    ".fff..rrrrr.......hh..",
    "~~~=~~~B~~mm~~B~~~=~~~",
]
LEGEND = {".": P, "f": F, "h": HI, "s": S, "m": M, "r": RD, "~": RV, "=": FD, "B": "BRIDGE"}
assert len(TOP) == 11 and all(len(r) == W for r in TOP)

grid = [[None] * W for _ in range(H)]
for y, row in enumerate(TOP):
    for x, c in enumerate(row):
        grid[y][x] = LEGEND[c]
        grid[H - 1 - y][W - 1 - x] = LEGEND[c]
assert all(t is not None for r in grid for t in r)

# One army, placed by the top side (player A); the other is its 180-degree rotation.
# A spread of the generic Castle Age roles: infantry, spears, cavalry and its counters,
# foot and mounted archers, skirmishers, and two siege engines.
ARMY = {
    (8, 2): "KNIGHTS", (13, 2): "KNIGHTS", (14, 3): "CAMELS", (7, 3): "SCOUT_CAVALRY",
    (9, 3): "LONGSWORDSMEN", (10, 3): "LONGSWORDSMEN", (11, 3): "LONGSWORDSMEN",
    (9, 4): "PIKEMEN", (11, 4): "PIKEMEN", (13, 4): "PIKEMEN",
    (8, 1): "CROSSBOWMEN", (12, 1): "CROSSBOWMEN", (10, 1): "ARCHERS",
    (14, 1): "ELITE_SKIRMISHERS", (6, 1): "HORSE_ARCHERS",
    (10, 0): "SCORPIONS", (12, 0): "ONAGERS",
}
side_a = {f"({x}, {y})": u for (x, y), u in sorted(ARMY.items())}
side_b = {f"({W - 1 - x}, {H - 1 - y})": u for (x, y), u in sorted(ARMY.items())}

# Every unit stands on open ground.
for (x, y) in ARMY:
    assert grid[y][x] in (P, RD), (x, y, grid[y][x])

out = {
    "description": "A symmetrical proving ground: two identical Castle Age armies of every "
                   "generic role meet across a river with fords and a central mountain. Made "
                   "for this clone to test combat alone (no villagers, no heroes).",
    "game_map": grid,
    "map_size": f"({W}, {H})",
    "resources": {},
    "spawn_positions": [side_a, side_b],
    "is_legacy": False,
}
open(sys.argv[1], "w").write(json.dumps(out))
for r in grid:
    print("".join({v: k for k, v in LEGEND.items()}[t] for t in r))
print(len(ARMY), "units per side")
