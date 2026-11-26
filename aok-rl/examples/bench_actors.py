"""Times scratch1's training from its last checkpoint: one loop vs --actors N threads (GPU, one process).

    .venv/bin/python aok-rl/examples/bench_actors.py [UPDATES] ["" "--actors 2" ...]

Each config resumes a copy of runs/scratch1/train/last.pt in runs/bench-actors/NAME; the first update is
left out of the timings. Results go to runs/bench-actors/summary.jsonl. Run only while nothing else is on the GPU."""
import glob, json, os, shutil, subprocess, sys, threading, time
ROOT = "/home/ra141/All/Creative Work/Programming/Godot Games/Eon of Realms/Eon of Realms 4"
PY = f"{ROOT}/.venv/bin/python"
SRC, OUT = f"{ROOT}/runs/scratch1/train", f"{ROOT}/runs/bench-actors"
UPD = int(sys.argv[1]) if len(sys.argv) > 1 else 4
configs = [c.split() for c in (sys.argv[2:] or ["", "--actors 1", "--actors 2", "--actors 3", "--actors 4"])]
base = json.load(open(f"{ROOT}/runs/scratch1/train_args.json"))
start = None

def sample(stop, acc):
    gpu = glob.glob("/sys/class/drm/card*/device/gpu_busy_percent")[0]
    while not stop.is_set():
        m = int([l for l in open("/proc/meminfo") if l.startswith("MemAvailable")][0].split()[1]) / 2**20
        acc["min_avail_gb"] = min(acc.get("min_avail_gb", 99), m)
        acc.setdefault("gpu", []).append(int(open(gpu).read()))
        cpu = open("/proc/stat").readline().split()[1:]
        acc.setdefault("cpu", []).append([int(x) for x in cpu])
        time.sleep(2)

for extra in configs:
    name = "single" if not extra else "a" + extra[1]
    d = f"{OUT}/{name}"
    shutil.rmtree(d, ignore_errors=True); os.makedirs(d)
    for f in ("last.pt", "critic-last.pt"):
        shutil.copy(f"{SRC}/{f}", d)
    import torch
    start = start or torch.load(f"{d}/last.pt", map_location="cpu", weights_only=False)["update"]
    args = base + ["--resume", "--out", d, "--updates", str(start + UPD), "--save-every", "100000",
                   "--min-free-gb", "3"] + extra
    stop, acc = threading.Event(), {}
    th = threading.Thread(target=sample, args=(stop, acc)); th.start()
    t0 = time.time()
    r = subprocess.run([PY, "-m", "aokrl.ppo", *args], cwd=f"{ROOT}/aok-rl/python", capture_output=True, text=True)
    wall = time.time() - t0
    stop.set(); th.join()
    rows = [json.loads(l) for l in open(f"{d}/log.jsonl")] if os.path.exists(f"{d}/log.jsonl") else []
    steady = rows[1:]
    per = [x["collect_s"] + x["update_s"] for x in steady]
    dec = sum(x["decisions"] for x in steady)
    c = acc["cpu"]; busy = lambda a: sum(a) - a[3] - a[4]
    cpu_pct = 100 * (busy(c[-1]) - busy(c[0])) / max(1, sum(c[-1]) - sum(c[0]))
    res = {"config": name, "exit": r.returncode, "wall_s": round(wall), "updates": len(rows),
           "s_per_update": round(sum(per) / max(1, len(per)), 1) if per else None,
           "decisions_per_s": round(dec / sum(per)) if per else None,
           "learn_s": [x["update_s"] for x in steady], "wait_s": [x["collect_s"] for x in steady],
           "kl": [round(x["kl"], 4) for x in steady], "lag": [x.get("actor_lag_max") for x in steady],
           "dropped": [x.get("actor_dropped") for x in steady],
           "min_avail_gb": round(acc["min_avail_gb"], 1), "gpu_busy_mean": round(sum(acc["gpu"]) / len(acc["gpu"])),
           "cpu_pct": round(cpu_pct)}
    if r.returncode:
        res["tail"] = (r.stdout + r.stderr)[-1500:]
    print(json.dumps(res), flush=True)
    with open(f"{OUT}/summary.jsonl", "a") as f:
        f.write(json.dumps(res) + "\n")
