"""End-to-end smoke test of the training pipeline on tiny settings (a minute or two on a CPU):
collect demonstrations, behaviour cloning, PPO against the scripted AI and by self-play,
resuming, evaluation.

    python -m unittest discover -s aok-rl/python/tests -v
"""

import os
import tempfile
import unittest

import numpy as np


class Pipeline(unittest.TestCase):
    def test_environment(self):
        from aokrl import VecEnv

        env = VecEnv({"seats": ["agent", "ai:ave:easy"], "max_rounds": 3, "expert": "ave:hard"},
                     num_envs=2, seed=1)
        spec = env.spec
        obs = env.reset()
        for _ in range(50):
            for o in obs:
                self.assertEqual(o["cat"].shape, (len(spec["cat_planes"]), spec["size"], spec["size"]))
                self.assertEqual(o["num"].shape, (len(spec["num_planes"]), spec["size"], spec["size"]))
                self.assertEqual(o["globals"].shape, (spec["globals"],))
                self.assertEqual(o["action_ints"].shape[1], spec["action_ints"])
                self.assertGreater(o["action_ints"].shape[0], 0)
                self.assertGreaterEqual(o["expert"], 0)
                self.assertIn("EndTurn", env.describe(0, obs[0]["action_ints"].shape[0] - 1))
            obs = env.step([-1, int(obs[1]["action_ints"].shape[0] - 1)])

    def test_training_pipeline(self):
        from aokrl import bc, collect, evaluate, ppo

        with tempfile.TemporaryDirectory() as d:
            demos, runs = os.path.join(d, "demos"), os.path.join(d, "runs")
            collect.main(["--episodes", "2", "--envs", "2", "--max-rounds", "6", "--out", demos,
                          "--shard-size", "50"])
            shards = sorted(os.listdir(demos))
            self.assertGreaterEqual(len(shards), 2)
            z = np.load(os.path.join(demos, shards[0]))
            self.assertEqual(z["action_offsets"][-1], len(z["action_ints"]))

            bc_out = os.path.join(runs, "bc.pt")
            bc.main(["--data", demos, "--epochs", "1", "--channels", "16", "--blocks", "1",
                     "--out", bc_out])
            tiny = ["--envs", "2", "--steps", "16", "--minibatch", "32", "--max-rounds", "4"]
            ppo.main(["--init", bc_out, "--opponent", "ai:ave:easy", "--updates", "1",
                      "--expert-coef", "0.5", "--shaping", "0.001", "--out", os.path.join(runs, "ppo"), *tiny])
            sp = os.path.join(runs, "sp")
            ppo.main(["--init", bc_out, "--opponent", "self", "--updates", "1", "--snapshot-every", "1",
                      "--save-every", "1", "--out", sp, *tiny])
            ppo.main(["--resume", "--opponent", "self", "--updates", "2", "--snapshot-every", "1",
                      "--save-every", "1", "--out", sp, *tiny])
            self.assertTrue(os.path.exists(os.path.join(sp, "policy-00002.pt")))
            evaluate.main([os.path.join(sp, "last.pt"), "--opponent", "ai:ave:easy", "--episodes", "2",
                           "--envs", "2", "--max-rounds", "3"])


if __name__ == "__main__":
    unittest.main()
