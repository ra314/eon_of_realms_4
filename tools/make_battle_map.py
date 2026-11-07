#!/usr/bin/env python3
"""Writes a battle map: a base map's terrain with the same Castle Age army for two sides facing
each other north and south. No resources, villagers or buildings.

Each army is a formation around a centre, facing the enemy: infantry in front, pikes behind
them, cavalry on the flanks, archers behind the line, siege, the hero (the `HERO` tile: the
owner's hero, so the same hero when both sides play one civilization) and a Monk at the back.
A unit goes to the nearest open tile (plains, desert or road) to its slot not already taken,
by breadth-first search over land, so no unit starts on hills or forest and neither side starts
with a defence bonus.

    python3 tools/make_battle_map.py BASE OUT NX NY SX SY [DESCRIPTION]
    python3 tools/make_battle_map.py BASE OUT NX NY --symmetric [DESCRIPTION]
    python3 tools/make_battle_map.py BASE OUT --spawns [DESCRIPTION]
    python3 tools/make_battle_map.py BASE --search

--spawns is the rule for new battle maps: the armies stand at the base map's two spawn
positions furthest apart (the centres of their units), so they start at opposite ends of the
map as players do, each facing the other along the longer axis. On a map with four spawn
positions that is the diagonal pair. Fairness between the sides is not required.
Set pieces of the original game (Agincourt, Hastings, Hannibal's Crossing: armies already
placed, no villagers) are battles as they are: train on them, don't make battle maps of them.

--symmetric keeps the base's north half and makes the south half its rotation by 180 degrees
(an odd middle row is mirrored about its centre), and the south army the north army rotated:
the two sides are then the same in every respect but turn order. Without it, sides on an
uneven map can differ in long games (a hero and a Monk lengthen them: AIs fall back to heal).

BASE is a map file (`Maps/germania.txt`). --search ranks centre pairs 10-13 rows apart by how
well both formations fit (the summed distance of units from their slots), worst side first.

Shipped maps: germania_battle (BASE Maps/germania.txt, 13 11 12 24), holdout_battle (BASE
Maps/holdout_full.txt, --spawns; that is `cargo run -p aok-engine --example gen_map -- 27102
RiverValleys 36 36 OUT`). A battle map per original map but the set pieces (--spawns) was made
for runs/selfplay2 on 2026-10-28 and deleted on 2026-11-07, unused by any current model.
"""
import itertools, json, sys
from collections import deque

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
    ((0, -1), "HERO"), ((0, -2), "MONKS"),
]
MARK = {"LONGSWORDSMEN": "L", "PIKEMEN": "P", "KNIGHTS": "K", "CAMELS": "C", "SCOUT_CAVALRY": "V",
        "CROSSBOWMEN": "X", "ARCHERS": "A", "ELITE_SKIRMISHERS": "E", "HORSE_ARCHERS": "H",
        "SCORPIONS": "Z", "ONAGERS": "O", "HERO": "R", "MONKS": "M"}
TERRAIN = {"PLAINS": ".", "FOREST": "f", "HILLS": "h", "MOUNTAIN": "^", "SWAMP": "s", "OCEAN": "~",
           "RIVER": "r", "FORD": "=", "PLAINS_ROAD": "+", "BRIDGE": "B", "DESERT": ",",
           "DESERT_ROAD": "+", "DESERT_HILLS": "h", "DESERT_MOUNTAIN": "^", "HILLS_ROAD": "+",
           "MOUNTAIN_ROAD": "+", "CHASM": "#"}


def place(grid, cx, cy, facing):
    """The army around (cx, cy); facing +1 toward larger y (south), -1 north, or a direction
    (dx, dy) such as (1, 0) for east. None if it does not fit."""
    H, W = len(grid), len(grid[0])
    fx, fy = (0, facing) if isinstance(facing, int) else facing
    taken, army = set(), {}
    for (side, fwd), unit in FORMATION:
        # Facing south, the army's right is west: mirror sideways so the formations match.
        want = (cx - side * fy + fwd * fx, cy + side * fx + fwd * fy)
        want = (min(max(want[0], 0), W - 1), min(max(want[1], 0), H - 1))  # a slot off the map edge
        seen, q = {want}, deque([want])
        while q:
            x, y = q.popleft()
            if 0 <= x < W and 0 <= y < H and grid[y][x] in OPEN and (x, y) not in taken:
                taken.add((x, y)); army[(x, y)] = unit
                break
            for dx, dy in ((0, 1), (1, 0), (0, -1), (-1, 0)):
                n = (x + dx, y + dy)
                if 0 <= n[0] < W and 0 <= n[1] < H and n not in seen and grid[n[1]][n[0]] not in WATER:
                    seen.add(n); q.append(n)
        else:
            # The search can stall in water (a slot off a coast): take the nearest open tile on
            # the centre's landmass instead.
            land = landmass(grid, cx, cy)
            free = [t for t in land if grid[t[1]][t[0]] in OPEN and t not in taken]
            if not free:
                return None
            t = min(free, key=lambda t: (abs(t[0] - want[0]) + abs(t[1] - want[1]), t[1], t[0]))
            taken.add(t); army[t] = unit
    return army


def landmass(grid, cx, cy):
    """The tiles land units can reach from (cx, cy), or from the land tile nearest it."""
    H, W = len(grid), len(grid[0])
    if grid[cy][cx] in WATER:
        cx, cy = min(((x, y) for y in range(H) for x in range(W) if grid[y][x] not in WATER),
                     key=lambda t: abs(t[0] - cx) + abs(t[1] - cy))
    seen, q = {(cx, cy)}, deque([(cx, cy)])
    while q:
        x, y = q.popleft()
        for dx, dy in ((0, 1), (1, 0), (0, -1), (-1, 0)):
            n = (x + dx, y + dy)
            if 0 <= n[0] < W and 0 <= n[1] < H and n not in seen and grid[n[1]][n[0]] not in WATER:
                seen.add(n); q.append(n)
    return seen


def cost(grid, cx, cy, facing):
    army = place(grid, cx, cy, facing)
    if army is None:
        return None
    slots = {}
    for (side, fwd), u in FORMATION:
        slots.setdefault(u, []).append((cx - side * facing, cy + fwd * facing))
    return sum(min(abs(x - a) + abs(y - b) for a, b in slots[u]) for (x, y), u in army.items())


def search(grid):
    H, W = len(grid), len(grid[0])
    north = {(x, y): cost(grid, x, y, +1) for x in range(3, W - 3) for y in range(3, H // 2)}
    south = {(x, y): cost(grid, x, y, -1) for x in range(3, W - 3) for y in range(H // 2, H - 3)}
    rows = []
    for (n, cn), (s, cs) in itertools.product(north.items(), south.items()):
        if cn is None or cs is None:
            continue
        if 10 <= s[1] - n[1] <= 13 and abs(n[0] - s[0]) <= 4:
            rows.append((max(cn, cs) + abs(cn - cs), cn, cs, n, s))
    for r in sorted(rows)[:12]:
        print(r)


def symmetric(grid):
    """The north half, and its rotation by 180 degrees for the south."""
    H, W = len(grid), len(grid[0])
    g = [row[:] for row in grid]
    for y in range(H // 2):
        g[H - 1 - y] = g[y][::-1]
    if H % 2:
        m = H // 2
        g[m] = g[m][:(W + 1) // 2] + g[m][:W // 2][::-1]
    return g


def clusters(base):
    """The centre of each spawn position's units, as (x, y)."""
    out = []
    for spawn in base["spawn_positions"]:
        pts = [tuple(map(int, k.strip("()").split(","))) for k in spawn]
        out.append((round(sum(p[0] for p in pts) / len(pts)), round(sum(p[1] for p in pts) / len(pts))))
    return out


def toward(a, b):
    """The cardinal direction from a to b, along the larger difference."""
    dx, dy = b[0] - a[0], b[1] - a[1]
    return ((dx > 0) - (dx < 0), 0) if abs(dx) > abs(dy) else (0, (dy > 0) - (dy < 0))


def spawn_armies(base, grid):
    """Armies around the two spawn positions furthest apart, each facing the other; the next
    pair if land units cannot walk between them. None if no pair works."""
    c = clusters(base)
    pairs = sorted(itertools.combinations(c, 2), key=lambda p: -((p[0][0] - p[1][0]) ** 2 + (p[0][1] - p[1][1]) ** 2))
    for a, b in pairs:
        if a[1] > b[1] or (a[1] == b[1] and a[0] > b[0]):
            a, b = b, a  # side 1 is the northern (then western) one
        one, two = place(grid, *a, toward(a, b)), place(grid, *b, toward(b, a))
        if one is None or two is None or set(one) & set(two):
            continue
        if connected(grid, next(iter(sorted(one))), next(iter(sorted(two)))):
            return one, two, a, b
    return None


def connected(grid, a, b):
    """Whether land units can walk from a to b (over mountains too: they block only siege)."""
    H, W = len(grid), len(grid[0])
    seen, q = {a}, deque([a])
    while q:
        x, y = q.popleft()
        if (x, y) == b:
            return True
        for dx, dy in ((0, 1), (1, 0), (0, -1), (-1, 0)):
            n = (x + dx, y + dy)
            if 0 <= n[0] < W and 0 <= n[1] < H and n not in seen and grid[n[1]][n[0]] not in WATER:
                seen.add(n); q.append(n)
    return False


def main():
    base = json.load(open(sys.argv[1]))
    grid = base["game_map"]
    if sys.argv[2] == "--search":
        return search(grid)
    H, W = len(grid), len(grid[0])
    if "--spawns" in sys.argv:
        args = [a for a in sys.argv if a != "--spawns"]
        found = spawn_armies(base, grid)
        if found is None:
            raise SystemExit("no pair of spawn positions fits two armies that can reach each other")
        north, south, a, b = found
        print(f"centres {a} and {b}", file=sys.stderr)
        sys.argv = args[:3] + ["", "", "", ""] + args[3:]
    elif "--symmetric" in sys.argv:
        args = [a for a in sys.argv if a != "--symmetric"]
        grid = symmetric(grid)
        nx, ny = map(int, args[3:5])
        north = place(grid, nx, ny, +1)
        if north is None:
            raise SystemExit("the army does not fit there")
        south = {(W - 1 - x, H - 1 - y): u for (x, y), u in north.items()}
        if set(north) & set(south):
            raise SystemExit("the north army reaches the middle: centre it further north")
        sys.argv = args[:5] + ["", ""] + args[5:]
    else:
        nx, ny, sx, sy = map(int, sys.argv[3:7])
        north, south = place(grid, nx, ny, +1), place(grid, sx, sy, -1)
        if north is None or south is None:
            raise SystemExit("an army does not fit there")
    a, b = next(iter(sorted(north))), next(iter(sorted(south)))
    if not connected(grid, a, b):
        raise SystemExit("the armies cannot reach each other")
    out = {
        "description": sys.argv[7] if len(sys.argv) > 7 else
        "Two identical Castle Age armies of every generic role, each with its hero and a Monk, face "
        "each other across the middle. Made for this clone to test combat alone (no villagers, "
        "buildings or resources).",
        "game_map": grid,
        "map_size": f"({W}, {H})",
        "resources": {},
        "spawn_positions": [{f"({x}, {y})": u for (x, y), u in sorted(a.items())} for a in (north, south)],
        "is_legacy": False,
    }
    open(sys.argv[2], "w").write(json.dumps(out))
    print("   " + "".join(str(x % 10) for x in range(W)))
    for y in range(H):
        row = ""
        for x in range(W):
            if (x, y) in north: row += MARK[north[(x, y)]].lower()
            elif (x, y) in south: row += MARK[south[(x, y)]]
            else: row += TERRAIN.get(grid[y][x], "?")
        print(f"{y:2d} {row}")


if __name__ == "__main__":
    main()
