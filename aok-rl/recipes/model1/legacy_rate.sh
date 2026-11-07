#!/bin/bash
# Model 1: the scripted AIs on 384 scenarios drawn at random from its grid (CPU only): the driver's reference
# ratings, and game lengths per map for the reward paces.
cd "/home/ra141/All/Creative Work/Programming/Godot Games/Eon of Realms/Eon of Realms 4/aok-rl/python"
../../.venv/bin/python -u -m aokrl.benchmark play --out ../../runs/benchmark/legacy_games.jsonl --seeds 1 --scenarios legacy:384:1
echo "DONE $(date +%H:%M)"
