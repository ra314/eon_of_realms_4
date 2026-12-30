#!/usr/bin/env python3
"""Export real per-cell W-D-L stats into condition_grid_data.json for the selected 8-map x 3-AI grid."""
from __future__ import annotations

import json
import os

ROOT = "/home/ra141/All/Creative Work/Programming/Godot Games/Eon of Realms/Eon of Realms 4"
OUT = f"{ROOT}/aok-rl/tools/condition_grid_data.json"

SELECTED_MAPS = [
    "archipelago_small",
    "high_pass",
    "bridge",
    "germania",
    "black_forest",
    "arabia",
    "bridges_large",
    "asia_major",
]


def main():
    # Stage 4 eval.jsonl stored by_map (summed over opps) and by_opp (summed over maps), not the cross-product.
    # Start Stage 6 cleanly with empty real observations (n=0) until the Stage 6 Option-B eval populates exact
    # (map, victory, fog, age, heroes, specials, opp) tuples!
    payload = {
        "maps": SELECTED_MAPS,
        "meta": {
            "run": "scratch6-s6-grid (ready — awaiting u0 baseline)",
            "update": 0,
            "is_mock": False,
            "description": (
                "<strong>STAGE 6 GRID READY</strong> (8 maps × 3 modes × 2 fog × 4 ages × 2 heroes × 2 specials × 3 Hard AIs "
                "= <code>2,304</code> eval cells, <code>blackmap=off</code>). Will populate with live real Hard-AI W-D-L on u0 baseline."
            ),
        },
        "cells": [],
    }
    with open(OUT, "w") as f:
        json.dump(payload, f, indent=2)
    print(f"Wrote clean Stage 6 7-axis schema across {len(SELECTED_MAPS)} maps to {OUT}")


if __name__ == "__main__":
    main()
