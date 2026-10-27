#!/usr/bin/env python3
"""Writes the tutorial lesson maps, Maps/tutorial/NN_name.txt (Design Docs/TUTORIAL.md §5, §7.4).

Each map is drawn below as rows of characters; start objects and resources are listed by tile.
Start position i is player i of the lesson's mission (aok-engine/data/missions/NN_name.ron).

usage: python3 tools/make_tutorial_maps.py Maps/tutorial
"""
import json, os, sys

LEGEND = {
    ".": "PLAINS", "f": "FOREST", "h": "HILLS", "m": "MOUNTAIN", "s": "SWAMP",
    "~": "RIVER", "=": "FORD", "r": "PLAINS_ROAD", "B": "BRIDGE", "d": "DESERT",
}
# Buildings must stand where their terrain allows them; Mills and Mines on their resource.
BUILDINGS = {"TOWN_CENTER", "BARRACKS", "STABLE", "MILL", "FARM", "MINE", "TOWER", "CHURCH",
             "CASTLE", "MARKET", "ARCHERY_RANGE", "BLACKSMITH"}


def grid(rows, w, h):
    assert len(rows) == h, (len(rows), h)
    for y, r in enumerate(rows):
        assert len(r) == w, (y, len(r), r)
    return [[LEGEND[c] for c in r] for r in rows]


def write(out_dir, name, description, rows, w, h, starts, resources):
    g = grid(rows, w, h)
    seen = set()
    for start in starts:
        for (x, y), kind in start.items():
            t = g[y][x]
            assert t not in ("RIVER", "OCEAN"), (name, x, y, kind, t)
            if kind == "MILL":
                assert resources.get((x, y)) == "FOOD", (name, x, y)
            if kind == "MINE":
                assert resources.get((x, y)) == "GOLD", (name, x, y)
            key = (x, y, kind in BUILDINGS)
            assert key not in seen, (name, x, y)
            seen.add(key)
    out = {
        "description": description,
        "is_legacy": False,
        "map_size": f"({w}, {h})",
        "game_map": g,
        "resources": {f"({x}, {y})": k for (x, y), k in sorted(resources.items())},
        "spawn_positions": [
            {f"({x}, {y})": k for (x, y), k in sorted(s.items(), key=lambda kv: (kv[0][1], kv[0][0]))}
            for s in starts
        ],
    }
    with open(os.path.join(out_dir, name + ".txt"), "w") as f:
        json.dump(out, f, indent=1)
        f.write("\n")


def lesson1(out):
    rows = [
        "mmmhhffff.....ffffhhmmmm",
        "mhh..ffff...hh...ff..hmm",
        "h....fff...hhhh........h",
        ".....ff....hhhh.........",
        "....ff.f.....h..........",
        "........................",
        "rrrrrrrrrrrrrrrrrrrrr...",
        "......ss................",
        ".....ssss.......ss......",
        "~~~~~~~~~~~~=~~~~~~~~~~~",
        "..........ff.......ff...",
        "mmm......fff.........m..",
    ]
    starts = [
        {(1, 6): "HERO", (1, 5): "MILITIA", (1, 7): "MILITIA"},
        {(21, 5): "CASTLE"},
        {(22, 11): "MILITIA"},
    ]
    res = {(6, 4): "GOAT", (13, 7): "COINS", (12, 3): "RUINS"}
    write(out, "01_road", "Tutorial: the road to Chinon. Moving, terrain and sight.",
          rows, 24, 12, starts, res)


def lesson2(out):
    rows = [
        "mmhhffff....ffffhhmm",
        "mh..ffff....fff...hm",
        "....ff......hh......",
        ".....f.....hhh..ff..",
        "...ffffff...h..fff..",
        "...ffffff....fff....",
        ".....ffff.....f.....",
        "rrrrrrrrrrrrrrrrrrrr",
        "....................",
        "..........hh........",
        "....................",
        ".......ss...........",
        "......sss.......ff..",
        "mm.............fffmm",
    ]
    starts = [
        {(1, 7): "HERO", (3, 7): "SPEARMEN", (3, 6): "MEN_AT_ARMS", (3, 8): "MEN_AT_ARMS",
         (2, 6): "ARCHERS", (2, 8): "ARCHERS", (1, 8): "SCOUT_CAVALRY"},
        {(6, 6): "MILITIA", (8, 6): "MILITIA", (14, 6): "MILITIA", (12, 4): "ARCHERS",
         (8, 10): "SCOUT_CAVALRY", (10, 10): "SCOUT_CAVALRY", (18, 6): "BARRACKS"},
    ]
    write(out, "02_bandits", "Tutorial: bandits on the road. Combat.", rows, 20, 14, starts, {})


TOWN_ROWS = [
    "mmmmhhhff......ffmmmmm",
    "mmhhhhff........ffmmmm",
    "mh...ff....hhh....fmmm",
    "h...........hhh....mmm",
    "............hhhh....mm",
    ".............hh.....mm",
    "..ff.................m",
    ".ff...................",
    "......................",
    "......................",
    "..ff..........ff......",
    ".fff.........fff......",
    "...........~~~~.......",
    "..........~~~~~~......",
    "........ff.~~~~...ff..",
    "mm.....ffff.......ffmm",
]
# A dormant player's one unit: a map needs two starts (ARCHITECTURE.md §23.1).
FAR_AWAY = {(21, 12): "MILITIA"}
TOWN_RES = {(6, 8): "FOOD", (12, 4): "GOLD", (12, 11): "COINS"}


def lesson3(out):
    starts = [{(11, 8): "VILLAGER", (9, 9): "VILLAGER", (11, 9): "VILLAGER", (10, 10): "HERO"},
              FAR_AWAY]
    write(out, "03_town", "Tutorial: a town. Building and income.", TOWN_ROWS, 22, 16, starts,
          TOWN_RES)


def lesson4(out):
    starts = [
        {(10, 8): "TOWN_CENTER", (6, 8): "MILL", (7, 8): "FARM", (6, 7): "FARM",
         (12, 4): "MINE", (11, 9): "VILLAGER", (9, 7): "VILLAGER", (10, 9): "HERO",
         (12, 9): "MILITIA", (12, 7): "MILITIA"},
        {(17, 3): "SCOUT_CAVALRY"},
    ]
    write(out, "04_call_to_arms", "Tutorial: call to arms. Training and defence.", TOWN_ROWS,
          22, 16, starts, TOWN_RES)


def lesson5(out):
    starts = [
        {(10, 8): "TOWN_CENTER", (10, 7): "BARRACKS", (6, 8): "MILL", (7, 8): "FARM",
         (6, 7): "FARM", (5, 8): "FARM", (12, 4): "MINE", (11, 9): "VILLAGER",
         (9, 9): "VILLAGER", (10, 10): "HERO", (12, 8): "MILITIA", (12, 10): "MILITIA"},
        FAR_AWAY,
    ]
    write(out, "05_new_age", "Tutorial: a new age. Research and advancing.", TOWN_ROWS, 22, 16,
          starts, TOWN_RES)


def lesson6(out):
    rows = [
        "mmhhff........ffhhmm",
        "mh..ff........ff..hm",
        "....................",
        "..ff..........hh....",
        ".fff.........hhh....",
        "....................",
        "....................",
        "....................",
        "..........hh........",
        "...ff...............",
        "..fff.........ssss..",
        ".............ssssss.",
        "..........ff..ssssss",
        "mm.......ffff..sssmm",
    ]
    starts = [
        {(4, 6): "TOWN_CENTER", (5, 6): "CHURCH", (6, 7): "HERO", (5, 7): "MONKS",
         (4, 8): "MONKS", (7, 6): "LONGSWORDSMEN", (7, 7): "LONGSWORDSMEN",
         (3, 7): "ARCHERS", (3, 5): "ARCHERS", (6, 5): "KNIGHTS"},
        {(12, 9): "LONGSWORDSMEN", (13, 9): "LONGSWORDSMEN", (11, 10): "KNIGHTS",
         (14, 7): "CROSSBOWMEN"},
    ]
    write(out, "06_faith", "Tutorial: faith. Heroes, Monks and relics.", rows, 20, 14, starts,
          {(16, 11): "RELIC"})


def lesson7(out):
    rows = [
        "mmhhff..........ffhhmmmm",
        "mh..ff..........ff...hmm",
        "........................",
        "..ff............hh......",
        ".fff....................",
        "........................",
        "........................",
        "........................",
        "....rrrrrrrrrrrr........",
        "........................",
        "..ff....................",
        ".fff....................",
        "........hh..............",
        "...............ff.......",
        "..ff..........fff....ff.",
        "mmff.........ffff...fffm",
    ]
    starts = [
        {(2, 7): "CASTLE", (4, 7): "HERO", (5, 7): "BATTERING_RAMS", (5, 9): "BATTERING_RAMS",
         (4, 9): "SCORPIONS", (6, 7): "LONGSWORDSMEN", (6, 8): "LONGSWORDSMEN",
         (6, 9): "LONGSWORDSMEN", (4, 6): "CROSSBOWMEN", (4, 10): "CROSSBOWMEN",
         (3, 9): "VILLAGER", (2, 9): "VILLAGER"},
        {(18, 8): "TOWN_CENTER", (17, 8): "BARRACKS", (18, 7): "STABLE", (17, 7): "TOWER",
         (20, 11): "MILL", (19, 11): "FARM", (21, 11): "FARM", (20, 12): "FARM",
         (16, 8): "LONGSWORDSMEN", (19, 8): "LONGSWORDSMEN", (18, 9): "PIKEMEN",
         (18, 6): "CROSSBOWMEN"},
    ]
    write(out, "07_siege", "Tutorial: siege. Taking a town.", rows, 24, 16, starts,
          {(20, 11): "FOOD"})


def main():
    out = sys.argv[1] if len(sys.argv) > 1 else "Maps/tutorial"
    os.makedirs(out, exist_ok=True)
    for f in (lesson1, lesson2, lesson3, lesson4, lesson5, lesson6, lesson7):
        f(out)


if __name__ == "__main__":
    main()
