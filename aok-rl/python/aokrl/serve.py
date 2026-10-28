"""Plays the game's RL seats (ARCHITECTURE.md §14.14): the game starts this sidecar, connects,
and sends one decision at a time; the answer is the action the checkpoint samples, as in the
benchmark (so a seat plays at the rating it was given).

    python -m aokrl.serve --port PORT [--device cuda]

Wire format (aok-gdext/src/rl.rs): a JSON header line `{"model", "cat": [C, H, W], "num":
[N, H, W], "globals": G, "actions": A, "ints": I, "floats": F}`, then the arrays back to back
(`cat` and `num` as uint8, `globals` and `action_floats` as little-endian float32,
`action_ints` as little-endian int16). The answer is `{"action": k}` or `{"error": "..."}`.
The sidecar serves one game and exits when it disconnects.
"""
import argparse
import json
import socket

import numpy as np
import torch

from . import model as M


def read_decision(f, h: dict) -> dict:
    """The observation dict `model.collate` takes, from the arrays after header `h`."""
    sizes = {
        "cat": (np.dtype(np.uint8), h["cat"]),
        "num": (np.dtype(np.uint8), h["num"]),
        "globals": (np.dtype("<f4"), [h["globals"]]),
        "action_ints": (np.dtype("<i2"), [h["actions"], h["ints"]]),
        "action_floats": (np.dtype("<f4"), [h["actions"], h["floats"]]),
    }
    obs = {}
    for name, (dtype, shape) in sizes.items():
        n = int(np.prod(shape)) * dtype.itemsize
        buf = f.read(n)
        if len(buf) != n:
            raise EOFError("the game disconnected mid-decision")
        obs[name] = np.frombuffer(buf, dtype).reshape(shape).astype(dtype.newbyteorder("="))
    return obs


def serve(port: int, device) -> None:
    with socket.create_server(("127.0.0.1", port)) as server:
        print(f"aokrl.serve: listening on 127.0.0.1:{port} ({device})", flush=True)
        conn, _ = server.accept()
    nets = {}
    with conn, conn.makefile("rwb") as f:
        while line := f.readline():
            h = json.loads(line)
            try:
                obs = read_decision(f, h)
                if h["model"] not in nets:
                    nets[h["model"]] = M.load(h["model"], device)[0].eval()
                    print(f"aokrl.serve: loaded {h['model']}", flush=True)
                with torch.no_grad():
                    action, _, _ = M.act(nets[h["model"]], [obs], device)
                answer = {"action": int(action[0])}
            except EOFError:
                break
            except Exception as e:  # the game shows it and plays the seat by hand
                answer = {"error": f"{type(e).__name__}: {e}"}
            f.write(json.dumps(answer).encode() + b"\n")
            f.flush()


def main(argv=None) -> None:
    p = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    p.add_argument("--port", type=int, required=True)
    p.add_argument("--device", default=None, help="e.g. cpu (default: the GPU if any)")
    args = p.parse_args(argv)
    serve(args.port, M.pick_device(args.device))


if __name__ == "__main__":
    main()
