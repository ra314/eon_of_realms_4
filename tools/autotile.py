#!/usr/bin/env python3
"""Builds frontend/tiles/autotile.json from Assets/Tiles/Tileset_Map.png.

The atlas is a grid of 128 px cells. Water (on grass and on sand) and swamp come as 47-tile
"blob" sets, roads as 16-tile sets joined on the four sides. This script reads each cell's edge
colours to find which neighbours it joins, so the frontend can pick a cell from a tile's
neighbour mask. Single-cell terrains (plains, forest, mountains...) are listed by hand.

Mask bits: N=1 NE=2 E=4 SE=8 S=16 SW=32 W=64 NW=128. A corner bit only counts when both sides
next to it are set (the usual blob rule).

Run from the repository root:  python3 tools/autotile.py
Needs Pillow.
"""

import json
from pathlib import Path

from PIL import Image

CELL = 128
ATLAS = Path("Assets/Tiles/Tileset_Map.png")
OUT = Path("frontend/tiles/autotile.json")

WATER = (16, 123, 239)
GRASS = (86, 156, 0)
ROAD = (155, 139, 120)

# (name, first column, last column, first row, last row, test for "this terrain")
BLOBS = [
    ("water_plains", 0, 5, 0, 10, lambda c: near(c, WATER)),
    ("swamp", 6, 11, 0, 10, lambda c: not near(c, GRASS) and not near(c, WATER)),
    ("water_desert", 12, 17, 0, 10, lambda c: near(c, WATER)),
]
ROADS = [("road", 18, 20, 0, 4, lambda c: near(c, ROAD))]
# The desert road set has the road set's layout, three columns to the right. (Its colour is too
# close to sand to read reliably.)
DESERT_ROAD_OFFSET = 3
# Hand-picked cells, [column, row]. The first cell of a list is the most common variant.
SINGLE = {
    "PLAINS": [[0, 11], [1, 11], [2, 11]],
    "FOREST": [[0, 12], [1, 12], [2, 12], [3, 12]],
    "DESERT": [[2, 13], [2, 13], [2, 13], [0, 14], [1, 14], [3, 13], [4, 13], [0, 13], [1, 13], [2, 14]],
    "MOUNTAIN": [[6, 11], [7, 11], [8, 11]],
    "DESERT_MOUNTAIN": [[6, 13], [7, 13], [8, 13]],
    "HILLS": [[6, 12]],
    "DESERT_HILLS": [[6, 14]],
    # Water runs north-south / east-west through the tile.
    "FORD_NS": [[19, 5]],
    "FORD_EW": [[20, 5]],
    "BRIDGE_NS_PLAINS": [[20, 6]],
    "BRIDGE_NS_DESERT": [[21, 6]],
    "BRIDGE_EW_PLAINS": [[20, 7]],
    "BRIDGE_EW_DESERT": [[21, 7]],
    # The road runs east-west / north-south.
    "HILLS_ROAD_EW": [[24, 0]],
    "HILLS_ROAD_NS": [[25, 0]],
    "MOUNTAIN_ROAD_EW": [[24, 1]],
    "MOUNTAIN_ROAD_NS": [[25, 1]],
}

N, NE, E, SE, S, SW, W, NW = 1, 2, 4, 8, 16, 32, 64, 128

# Soft edges for Blackmap and Fog of War: the 13 cells of the earlier version's TileSet terrain
# set 1 ("Fog Of War"). They form a dual grid: each is drawn centred on a corner where four map
# tiles meet, and its shape depends on which of the four are unseen. The script reads that from
# the art (a quarter that is mostly opaque is an unseen tile). The two diagonal cases are drawn as
# two single-corner pieces by the frontend.
FOG_CELLS = [(7, 30), (2, 29), (3, 29), (2, 30), (3, 30), (8, 28), (9, 28), (8, 29), (9, 29),
             (4, 27), (6, 27), (4, 29), (6, 29)]
# Corner-mask bits: the unseen tiles around the corner.
TL, TR, BL, BR = 1, 2, 4, 8
INSET = 2
POINTS = {
    N: (CELL // 2, INSET),
    NE: (CELL - 1 - INSET, INSET),
    E: (CELL - 1 - INSET, CELL // 2),
    SE: (CELL - 1 - INSET, CELL - 1 - INSET),
    S: (CELL // 2, CELL - 1 - INSET),
    SW: (INSET, CELL - 1 - INSET),
    W: (INSET, CELL // 2),
    NW: (INSET, INSET),
}


def near(c, ref, tol=24):
    return all(abs(a - b) <= tol for a, b in zip(c, ref))


def canonical(mask):
    """Drops corner bits whose two sides are not both set."""
    for corner, a, b in ((NE, N, E), (SE, S, E), (SW, S, W), (NW, N, W)):
        if mask & corner and not (mask & a and mask & b):
            mask &= ~corner
    return mask


def sample(im, cx, cy, x, y, r=1):
    px = [im.getpixel((cx * CELL + i, cy * CELL + j)) for i in range(x - r, x + r + 1) for j in range(y - r, y + r + 1)]
    if any(p[3] < 128 for p in px):
        return None
    return tuple(sum(p[k] for p in px) // len(px) for k in range(3))


def cells(im, c0, c1, r0, r1, is_self, bits):
    out = {}
    for cy in range(r0, r1 + 1):
        for cx in range(c0, c1 + 1):
            centre = sample(im, cx, cy, CELL // 2, CELL // 2, r=4)
            if centre is None or not is_self(centre):
                continue
            mask = 0
            for bit in bits:
                c = sample(im, cx, cy, *POINTS[bit])
                if c is not None and is_self(c):
                    mask |= bit
            if bits is POINTS:
                mask = canonical(mask)
            out.setdefault(str(mask), []).append([cx, cy])
    return out


def fog_masks(im):
    """{mask: [column, row]} for the fog pieces, from which quarters of each are opaque."""
    out = {}
    half = CELL // 2
    for cx, cy in FOG_CELLS:
        mask = 0
        for bit, (qx, qy) in ((TL, (0, 0)), (TR, (1, 0)), (BL, (0, 1)), (BR, (1, 1))):
            opaque = sum(
                im.getpixel((cx * CELL + qx * half + x, cy * CELL + qy * half + y))[3] > 128
                for x in range(0, half, 2)
                for y in range(0, half, 2)
            )
            if opaque * 4 > (half // 2) ** 2 * 3:  # mostly opaque
                mask |= bit
        out[str(mask)] = [cx, cy]
    return out


def main():
    im = Image.open(ATLAS).convert("RGBA")
    blobs = {name: cells(im, *rest, POINTS) for name, *rest in BLOBS}
    sides = {N: None, E: None, S: None, W: None}
    roads = {name: cells(im, *rest, sides) for name, *rest in ROADS}
    roads["desert_road"] = {m: [[cx + DESERT_ROAD_OFFSET, cy] for cx, cy in v] for m, v in roads["road"].items()}
    all_blob = {canonical(m) for m in range(256)}
    for name, table in blobs.items():
        missing = sorted(all_blob - {int(k) for k in table})
        print(f"{name}: {len(table)} of {len(all_blob)} masks; missing {missing}")
    for name, table in roads.items():
        missing = sorted({m for m in range(256) if m & 0xAA == 0} - {int(k) for k in table})
        print(f"{name}: {len(table)} of 16 masks; missing {missing}")
    OUT.parent.mkdir(parents=True, exist_ok=True)
    fog = fog_masks(im)
    missing = sorted(set(range(1, 16)) - {int(k) for k in fog} - {TL | BR, TR | BL})
    print(f"fog: {len(fog)} pieces; missing {missing}")
    OUT.write_text(json.dumps({"cell": CELL, "blob": blobs, "road": roads, "single": SINGLE, "fog": fog}, indent=1) + "\n")
    print(f"wrote {OUT}")


if __name__ == "__main__":
    main()
