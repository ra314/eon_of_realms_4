"""Comprehensive unit & integration tests for PolicyV4, TurnMemory, PPO, K=8 search, BC, and serve.py."""
from __future__ import annotations

import json
import os
import socket
import struct
import sys
import tempfile
import threading
import time

import numpy as np
import torch

ROOT = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
sys.path.insert(0, os.path.join(ROOT, "aok-rl", "python"))

from aokrl import bc, collect_k8, model as M, ppo, search as S, serve as SV
from aokrl.env import VecEnv
from aokrl.memory import MEM_DIM, MEM_LEN, TurnMemory, TurnMemoryBank, extract_turn_summary


def _make_env(maps=("black_forest",), fog="on", num_envs=2, seed=1, critic_full=False):
    cfg = {
        "seats": ["agent", "agent"],
        "maps": list(maps),
        "victory": "time_limit",
        "max_rounds": 30,
        "age": "dark",
        "fog_of_war": fog,
        "blackmap": "off",
        "heroes": True,
        "civ_specials": True,
        "shuffle_seats": False,
        "obs_version": 2,
        "score_globals": True,
        "mode_globals": True,
        "option_globals": True,
        "critic_full": critic_full,
    }
    return VecEnv(cfg, num_envs=num_envs, seed=seed, threads=1)


def test_policy_v4_forward_backward_and_memory_edge_cases():
    device = M.pick_device(None)
    env = _make_env(maps=("black_forest",), fog="on", num_envs=3, seed=42)
    net = M.build(env.spec, arch="v4").to(device)
    n_params = sum(p.numel() for p in net.parameters())
    assert 3_800_000 <= n_params <= 4_500_000, f"unexpected param count: {n_params}"

    obs = env.reset()
    # Test mixed memory lengths: 0, 1, and full 32 turns in one batch
    m0 = TurnMemory()
    m1 = TurnMemory()
    m1.push_summary(extract_turn_summary(obs[1]))
    m32 = TurnMemory()
    s_vec = extract_turn_summary(obs[2])
    for _ in range(40):
        m32.push_summary(s_vec)
    assert m32.length == MEM_LEN

    obs[0]["mem_hist"], obs[0]["mem_len"] = m0.snapshot_hist(), m0.length
    obs[1]["mem_hist"], obs[1]["mem_len"] = m1.snapshot_hist(), m1.length
    obs[2]["mem_hist"], obs[2]["mem_len"] = m32.snapshot_hist(), m32.length

    batch = M.collate(obs, device)
    with M.autocast(device):
        logits, val = net(batch)
        sv = net.state_value(M.collate_state(obs, device))
    logits, val, sv = logits.float(), val.float(), sv.float()
    assert torch.isfinite(val).all(), "value non-finite"
    assert torch.allclose(val, sv, atol=1e-3), f"val vs state_value mismatch: {val} vs {sv}"

    # Verify masked finite logits & backward gradients (including mem_len=0!)
    valid = torch.isfinite(logits)
    assert valid.any(dim=-1).all()
    loss = torch.where(valid, logits, torch.zeros_like(logits)).mean() + val.pow(2).mean()
    loss.backward()
    for name, p in net.named_parameters():
        if p.grad is not None:
            assert torch.isfinite(p.grad).all(), f"non-finite grad in {name}"

    # Verify save/load + backward compatibility without mem_hist in batch
    with tempfile.NamedTemporaryFile(suffix=".pt") as f:
        M.save(f.name, net, {"kind": "unit"})
        net2, ck = M.load(f.name, device)
        assert ck["hparams"]["arch"] == "v4"
        obs_plain = [{k: v for k, v in o.items() if k not in ("mem_hist", "mem_len")} for o in obs]
        with torch.no_grad(), M.autocast(device):
            l2, v2 = net2(M.collate(obs_plain, device))
        assert torch.isfinite(v2).all()
    print(f"[PASS] PolicyV4 forward/backward/memory/save/load ({n_params:,} params, device={device})")


def test_turn_memory_lifecycle():
    env = _make_env(maps=("archipelago_small",), fog="on", num_envs=1, seed=7)
    obs = env.reset()
    bank = TurnMemoryBank()
    seat0 = int(obs[0]["seat"])

    # Step 1: initial observe -> mem_len == 0
    bank.attach(0, obs[0])
    assert obs[0]["mem_len"] == 0

    # Take EndTurn immediately -> mem_len becomes 1 for seat0
    ai = obs[0]["action_ints"]
    et_idx = int(np.flatnonzero(ai[:, 0] == 20)[0])
    bank.on_action(0, obs[0], et_idx)
    assert bank.get(0, seat0).length == 1

    # Clone independence
    cloned = bank.get(0, seat0).clone()
    cloned.push_summary(extract_turn_summary(obs[0]))
    assert cloned.length == 2
    assert bank.get(0, seat0).length == 1

    # Export / restore roundtrip
    exp = bank.export_env(0)
    bank2 = TurnMemoryBank()
    bank2.restore_env(0, exp)
    assert bank2.get(0, seat0).length == 1
    assert np.array_equal(bank2.get(0, seat0).hist, bank.get(0, seat0).hist)

    # Reset clears
    bank2.reset_env(0)
    assert bank2.get(0, seat0).length == 0
    print("[PASS] TurnMemory lifecycle (EndTurn push, clone, export/restore, reset)")


def test_legacy_checkpoints_intact():
    device = M.pick_device(None)
    p2_path = os.path.join(ROOT, "runs/saved/model1-lowlr2-u00075-elo2002.pt")
    p3_path = os.path.join(ROOT, "runs/scratch6-s6-grid/start.pt")
    env = _make_env(maps=("archipelago_small",), fog="on", num_envs=1, seed=3)
    obs = env.reset()
    for path, expect_arch in ((p2_path, "v2"), (p3_path, "v3")):
        if os.path.exists(path):
            m, _ = M.load(path, device)
            assert m.hparams["arch"] == expect_arch
            a, lp, v = M.act(m, obs, device, greedy=True)
            assert np.isfinite(lp).all() and np.isfinite(v).all()
    print("[PASS] PolicyV2 and PolicyV3 loading & inference intact")


def test_k8_search_fog_on_and_off():
    device = M.pick_device(None)
    for fog in ("on", "off"):
        env = _make_env(maps=("archipelago_small",), fog=fog, num_envs=2, seed=11, critic_full=(fog == "off"))
        net = M.build(env.spec, arch="v4").to(device).eval()
        searcher = S.TurnSearchPolicy(
            net, None, device, k=4, reply_turns=1, root_explore=1,
            fog_honest=True, fog_value_source="policy",
        )
        obs = env.reset()
        for _ in range(12):
            acts = searcher.act_multi([(env, 0, obs[0]), (env, 1, obs[1])])
            obs = env.step(acts)
            if any(o["ended"] is not None for o in obs):
                break
        assert searcher.turns_planned >= 1
    print("[PASS] PolicyV4 K=4 Fog-On and Fog-Off search with turn memory")


def test_serve_sidecar_policy_v4():
    device = M.pick_device(None)
    env = _make_env(maps=("archipelago_small",), fog="on", num_envs=1, seed=19)
    net = M.build(env.spec, arch="v4").to(device).eval()
    with tempfile.NamedTemporaryFile(suffix=".pt") as ckpt_f:
        M.save(ckpt_f.name, net, {"kind": "unit"})
        # Find a free localhost port
        with socket.socket() as s:
            s.bind(("127.0.0.1", 0))
            port = s.getsockname()[1]
        t = threading.Thread(target=SV.serve, args=(port, device, 1, None, "auto", 3), daemon=True)
        t.start()
        time.sleep(0.2)
        obs = env.reset()
        with socket.create_connection(("127.0.0.1", port), timeout=10) as conn:
            f = conn.makefile("rwb")
            for _ in range(4):
                o = obs[0]
                hdr = {
                    "model": ckpt_f.name,
                    "seat": int(o["seat"]),
                    "cat": list(o["cat"].shape),
                    "num": list(o["num"].shape),
                    "globals": int(o["globals"].shape[0]),
                    "actions": int(o["action_ints"].shape[0]),
                    "ints": int(o["action_ints"].shape[1]),
                    "floats": int(o["action_floats"].shape[1]),
                }
                f.write((json.dumps(hdr) + "\n").encode())
                f.write(np.ascontiguousarray(o["cat"], np.uint8).tobytes())
                f.write(np.ascontiguousarray(o["num"], np.uint8).tobytes())
                f.write(np.ascontiguousarray(o["globals"], "<f4").tobytes())
                f.write(np.ascontiguousarray(o["action_ints"], "<i2").tobytes())
                f.write(np.ascontiguousarray(o["action_floats"], "<f4").tobytes())
                f.flush()
                resp = json.loads(f.readline().decode())
                assert "action" in resp, f"serve error: {resp}"
                assert 0 < resp["seconds"] < 60 and resp["plan"] is None, resp
                act = int(resp["action"])
                assert 0 <= act < len(o["action_ints"])
                obs = env.step([act])
        t.join(timeout=5)
    print("[PASS] serve.py sidecar with PolicyV4 and live TurnMemory")


def test_collect_k8_and_soft_bc_and_ppo_actors_replay():
    device = M.pick_device(None)
    with tempfile.TemporaryDirectory() as td:
        env = _make_env(maps=("archipelago_small",), fog="on", num_envs=1, seed=5)
        teacher = M.build(env.spec, arch="v2", channels=32, blocks=2).to(device)
        t_path = os.path.join(td, "teacher.pt")
        M.save(t_path, teacher, {"kind": "unit"})

        # 1. Collect 2 short K=4 games into shards with 32-turn memory
        data_dir = os.path.join(td, "k8_data")
        collect_k8.main([
            "--policy", t_path,
            "--out", data_dir,
            "--episodes", "2",
            "--envs", "2",
            "--k", "4",
            "--root-explore", "1",
            "--maps", "archipelago_small",
            "--map-max-rounds", "15",
            "--max-rounds", "15",
            "--victory", "time_limit",
            "--fog", "random",
            "--filter-mode", "all",
            "--shard-size", "5000",
            "--env-threads", "1",
            "--seed", "123",
        ])
        assert os.path.exists(os.path.join(data_dir, "summary.json"))

        # 2. Soft BC into fresh PolicyV4 (T=1.2, label_smoothing=0.05) + KL-regularized 2nd pass
        bc_out = os.path.join(td, "v4_bc.pt")
        bc.main([
            "--data", data_dir,
            "--out", bc_out,
            "--arch", "v4",
            "--epochs", "1",
            "--batch-size", "32",
            "--accum", "2",
            "--temperature", "1.2",
            "--label-smoothing", "0.05",
            "--holdout", "0",
            "--lr", "3e-4",
        ])
        assert os.path.exists(bc_out)

        bc_kl_out = os.path.join(td, "v4_kl.pt")
        bc.main([
            "--data", data_dir,
            "--init", bc_out,
            "--kl-anchor", bc_out,
            "--kl-coef", "0.1",
            "--out", bc_kl_out,
            "--epochs", "1",
            "--batch-size", "32",
            "--holdout", "0",
            "--lr", "1e-4",
        ])
        assert os.path.exists(bc_kl_out)

        # 3. PPO with --actors 2 --critic-full --critic-replay 2 --fog-value-coef 0.5 + decaying shaping + resume
        critic_path = os.path.join(td, "critic.pt")
        critic = M.build(env.spec, arch="v2", channels=32, blocks=2).to(device)
        M.save(critic_path, critic, {"kind": "critic"})
        ppo_dir = os.path.join(td, "ppo_run")
        common = [
            "--init", bc_out,
            "--out", ppo_dir,
            "--opponent", "self",
            "--maps", "archipelago_small,bridge",
            "--map-max-rounds", "15,15",
            "--victory", "conquest,wonder,time_limit",
            "--age", "dark,feudal",
            "--fog", "random",
            "--blackmap", "off",
            "--random-options", "heroes,specials",
            "--option-globals",
            "--max-rounds", "15",
            "--critic", critic_path,
            "--critic-full",
            "--critic-replay", "2",
            "--fog-value-coef", "0.5",
            "--critic-warmup", "1",
            "--score-shaping-start", "0.15",
            "--score-shaping-end-u", "60",
            "--balanced-ent",
            "--ent-coef", "0.003",
            "--ent-coef-end", "0.001",
            "--ent-decay-end-u", "120",
            "--item-prior-floor", "0.03",
            "--item-prior-floor-end", "0.02",
            "--item-prior-floor-end-u", "120",
            "--lr", "6e-5",
            "--lr-end", "2e-5",
            "--lr-decay-end-u", "200",
            "--envs", "4",
            "--steps", "16",
            "--minibatch", "16",
            "--accum", "2",
            "--epochs", "1",
            "--actors", "2",
            "--env-threads", "1",
            "--save-every", "1",
        ]
        ppo.main(common + ["--updates", "2"])
        ppo.main(common + ["--resume", "--updates", "3"])
        rows = [json.loads(l) for l in open(os.path.join(ppo_dir, "log.jsonl")) if l.strip()]
        assert len(rows) == 3, f"expected 3 log rows, got {len(rows)}"
        assert rows[0]["score_shaping_w"] > rows[2]["score_shaping_w"]
        assert rows[2]["fog_explained_variance"] is not None
    print("[PASS] collect_k8 -> soft BC -> KL distill -> PPO (--actors 2 --critic-replay --fog-value-coef --resume)")


def test_vram_large_maps():
    if not torch.cuda.is_available():
        print("[SKIP] VRAM test (no CUDA/ROCm GPU)")
        return
    device = torch.device("cuda")
    for map_name in ("bridges_large", "asia_major"):
        env = _make_env(maps=(map_name,), fog="on", num_envs=4, seed=1)
        obs = env.reset()
        net = M.build(env.spec, arch="v4").to(device)
        opt = torch.optim.Adam(net.parameters(), lr=6e-5)
        scaler = torch.amp.GradScaler("cuda", enabled=True)
        h, w = obs[0]["cat"].shape[1:]
        for bs in (64, 96, 128):
            torch.cuda.empty_cache()
            torch.cuda.reset_peak_memory_stats(device)
            # Replicate real obs with full 32-turn memory to simulate worst-case minibatch
            m32 = TurnMemory()
            s_vec = extract_turn_summary(obs[0])
            for _ in range(32):
                m32.push_summary(s_vec)
            o_rep = []
            for k in range(bs):
                base = dict(obs[k % len(obs)])
                base["mem_hist"] = m32.snapshot_hist()
                base["mem_len"] = 32
                o_rep.append(base)
            b = M.collate(o_rep, device)
            opt.zero_grad()
            with M.autocast(device):
                logits, val = net(b)
            loss = torch.where(torch.isfinite(logits), logits.float(), torch.zeros_like(logits)).mean() + val.float().pow(2).mean()
            scaler.scale(loss).backward()
            scaler.step(opt)
            scaler.update()
            torch.cuda.synchronize()
            peak_gb = torch.cuda.max_memory_allocated(device) / (1024 ** 3)
            print(f"  VRAM {map_name} ({h}x{w}) minibatch={bs}: peak={peak_gb:.2f} GB")
            del b, logits, val, loss
        del net, opt
        torch.cuda.empty_cache()
    print("[PASS] Large-map RX 7800 XT VRAM check")


if __name__ == "__main__":
    test_turn_memory_lifecycle()
    test_legacy_checkpoints_intact()
    test_policy_v4_forward_backward_and_memory_edge_cases()
    test_k8_search_fog_on_and_off()
    test_serve_sidecar_policy_v4()
    test_collect_k8_and_soft_bc_and_ppo_actors_replay()
    test_vram_large_maps()
    print("\nALL POLICYV4 TESTS PASSED!")
