#!/usr/bin/env python3
"""Writes Maps/germania_battle.txt: Germania's terrain with the same Castle Age army for two
sides facing each other across the middle. No resources, villagers, heroes or buildings.

Each army is a formation around a centre, facing the enemy: infantry in front, pikes behind
them, cavalry on the flanks, archers behind the line, siege at the back. A unit goes to the
nearest open tile (plains or road) to its slot not already taken, by breadth-first search over
land, so no unit starts on hills or forest and neither side starts with a defence bonus.

usage: python3 tools/make_germania_battle.py Maps/germania_battle.txt [NX NY SX SY]

The shipped map uses the default centres, north (13, 11) and south (12, 24): of the centre pairs
10-13 rows apart, they fit both formations best, and hard-AI mirror matches on them split close
to evenly by side (Ave 53/47, Attila 44/54 of 100).
"""
import json, os, sys
from collections import deque

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
src = json.load(open(os.path.join(ROOT, "Maps", "germania.txt")))
grid = src["game_map"]
H, W = len(grid), len(grid[0])
OPEN = {"PLAINS", "PLAINS_ROAD", "DESERT", "DESERT_ROAD"}
WATER = {"OCEAN", "RIVER", "CHASM"}

# Slots as (sideways, forward): forward > 0 is toward the enemy.
FORMATION = [
    ((-1, 2), "LONGSWORDSMEN"), ((0, 2), "LONGSWORDSMEN"), ((1, 2), "LONGSWORDSMEN"),
    ((-2, 1), "PIKEMEN"), ((0, 1), "PIKEMEN"), ((2, 1), "PIKEMEN"),
    ((-3, 2), "KNIGHTS"), ((3, 2), "KNIGHTS"), ((4, 1), "CAMELS"), ((-4, 1), "SCOUT_CAVALRY"),
    ((-1, 0), "CROSSBOWMEN"), ((1, 0), "CROSSBOWMEN"), ((0, 0), "ARCHERS"),
    ((2, 0), "ELITE_SKIRMISHERS"), ((-3, 0), "HORSE_ARCHERS"),
    ((-1, -1), "SCORPIONS"), ((1, -1), "ONAGERS"),
]


def place(cx, cy, facing):
    """facing: +1 toward larger y (south), -1 toward smaller y (north)."""
    taken, army = set(), {}
    for (side, fwd), unit in FORMATION:
        # Facing south, the army's right is west; mirror sideways so formations match.
        want = (cx - side * facing, cy + fwd * facing)
        seen, q = {want}, deque([want])
        while q:
            x, y = q.popleft()
            if 0 <= x < W and 0 <= y < H and grid[y][x] in OPEN and (x, y) not in taken:
                taken.add((x, y)); army[(x, y)] = unit; break
            for dx, dy in ((0, 1), (1, 0), (0, -1), (-1, 0)):
                n = (x + dx, y + dy)
                if 0 <= n[0] < W and 0 <= n[1] < H and n not in seen and grid[n[1]][n[0]] not in WATER:
                    seen.add(n); q.append(n)
        else:
            raise SystemExit(f"no open tile for {unit} near {want}")
    return army


nx, ny, sx, sy = map(int, sys.argv[2:6]) if len(sys.argv) > 2 else (13, 11, 12, 24)
north, south = place(nx, ny, +1), place(sx, sy, -1)
out = {
    "description": "Germania as a battlefield: two identical Castle Age armies of every generic "
                   "role face each other across the middle. Made for this clone to test combat "
                   "alone (no villagers, heroes, buildings or resources).",
    "game_map": grid,
    "map_size": f"({W}, {H})",
    "resources": {},
    "spawn_positions": [{f"({x}, {y})": u for (x, y), u in sorted(a.items())} for a in (north, south)],
    "is_legacy": False,
}
open(sys.argv[1], "w").write(json.dumps(out))

L = {"PLAINS": ".", "FOREST": "f", "HILLS": "h", "MOUNTAIN": "M", "SWAMP": "s", "OCEAN": "~",
     "RIVER": "r", "FORD": "=", "PLAINS_ROAD": "+", "BRIDGE": "B"}
mark = {u: u[0] for _, u in FORMATION} | {"CROSSBOWMEN": "X", "CAMELS": "C", "SCOUT_CAVALRY": "V",
        "SCORPIONS": "Z", "ONAGERS": "O", "HORSE_ARCHERS": "H", "ELITE_SKIRMISHERS": "E",
        "PIKEMEN": "P", "KNIGHTS": "K", "LONGSWORDSMEN": "L", "ARCHERS": "A"}
print("   " + "".join(str(x % 10) for x in range(W)))
for y in range(H):
    row = ""
    for x in range(W):
        if (x, y) in north: row += mark[north[(x, y)]].lower()
        elif (x, y) in south: row += mark[south[(x, y)]]
        else: row += L.get(grid[y][x], "?")
    print(f"{y:2d} {row}")
