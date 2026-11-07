#!/bin/bash
# Model 1 demonstrations (CPU): each expert plays both seats over the whole legacy grid, every
# setting drawn per game.
cd "/home/ra141/All/Creative Work/Programming/Godot Games/Eon of Realms/Eon of Realms 4/aok-rl/python"
seed=11
for e in attila:hard ave:hard attila:medium; do
  ../../.venv/bin/python -u -m aokrl.collect --episodes 200 --out ../../runs/model1/demos --expert $e --opponent self \
    --maps arabia,archipelago,archipelago_large,archipelago_small,asia_major,black_forest,bridge,bridges,bridges_large,brittania,castles,corner_kingdoms,crossroads,desertstrife,germania,high_pass,moats,mongol_steppes,nippon,oasis,ring,riverlands,scar,twin_peaks \
    --age dark,feudal,castle,imperial --victory conquest,wonder,time_limit --fog random --blackmap random \
    --random-options heroes,specials,garrison,fire,walls,wrap,convert --option-globals --max-rounds 150 --seed $seed
  seed=$((seed + 1))
done
echo "DONE $(date +%H:%M)"
