"""The toy for DECODING a transformer into readable rules (docs/decode.md). A two-layer, attention-only transformer learns the induction task (a random sequence, then the same sequence again: predict the
repeat); its heads are then measured and replaced, one by one, by the rule each one was found to follow. Run: `python3 -m unittest experiments.decode.test_toy` from the repo root. Numpy only."""
import unittest
import numpy as np
from experiments.decode import toy


class Gradients(unittest.TestCase):
    def test_the_hand_written_backward_pass_matches_finite_differences(self):
        rng = np.random.default_rng(0)
        cfg = toy.Config(vocab=9, length=9, run=3, d=8, dh=4, heads=2, layers=2)
        p = toy.init(cfg, rng, dtype=np.float64)
        toks, mask = toy.batch(cfg, rng, 5)
        loss, grads = toy.loss_and_grads(cfg, p, toks, mask)
        for name in ["E", "P", "U", "Wq0", "Wk0", "Wv0", "Wo0", "Wq1", "Wk1", "Wv1", "Wo1"]:
            g, w = grads[name], p[name]
            for idx in [tuple(rng.integers(0, s) for s in w.shape) for _ in range(4)]:
                eps = 1e-6; old = w[idx]
                w[idx] = old + eps; hi = toy.loss_and_grads(cfg, p, toks, mask)[0]
                w[idx] = old - eps; lo = toy.loss_and_grads(cfg, p, toks, mask)[0]
                w[idx] = old
                self.assertAlmostEqual(g[idx], (hi - lo) / (2 * eps), places=5, msg=f"{name}{idx}")


class Data(unittest.TestCase):
    def test_a_sequence_holds_a_run_of_distinct_tokens_twice_and_only_the_second_run_is_scored(self):
        cfg = toy.Config()
        toks, mask = toy.batch(cfg, np.random.default_rng(1), 40)
        self.assertEqual(toks.shape, (40, cfg.length)); self.assertEqual(mask.shape, (40, cfg.length - 1))
        gaps = set()
        for row, m in zip(toks, mask):
            self.assertEqual(int(m.sum()), cfg.run - 1, "the tokens of the second run after its first are scored")
            first = int(np.nonzero(m)[0][0])                       # the input place of the second run's first token
            run = row[first:first + cfg.run]
            self.assertEqual(len(set(run)), cfg.run)
            at = [i for i in range(cfg.length - cfg.run + 1) if (row[i:i + cfg.run] == run).all()]
            self.assertEqual(len(at), 2, "the run is there twice"); gaps.add(at[1] - at[0])
            others = [t for i, t in enumerate(row) if not any(a <= i < a + cfg.run for a in at)]
            self.assertFalse(set(others) & set(run), "filler is never a token of the run")
        self.assertGreater(len(gaps), 3, f"the second run starts again at many distances ({sorted(gaps)}): matching places alone cannot do it")


_TRAINED = {}
def trained():
    if not _TRAINED:
        cfg = toy.Config(); _TRAINED["x"] = (cfg,) + toy.train(cfg, seed=0)
    return _TRAINED["x"]


class Learns(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.cfg, cls.p, cls.curve = trained()

    def test_it_learns_the_induction_task(self):
        acc = toy.accuracy(self.cfg, self.p, np.random.default_rng(99), 500)
        self.assertGreater(acc, 0.95, f"accuracy on new sequences (the loss went {self.curve[0]:.2f} -> {self.curve[-1]:.2f})")


class Decodes(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.cfg, cls.p, _ = trained()
        cls.rng = np.random.default_rng(5)
        cls.found = toy.roles(cls.cfg, cls.p, cls.rng, 400)

    def test_every_head_is_measured_against_each_rule_and_given_the_best_one(self):
        self.assertEqual(len(self.found), self.cfg.layers * self.cfg.heads)
        for h in self.found:
            self.assertEqual(set(h["mass"]), {"previous", "induction", "self", "first"})
            self.assertEqual(h["role"], max(h["mass"], key=h["mass"].get))

    def test_the_layers_hold_what_the_task_needs_a_previous_token_head_below_an_induction_head(self):
        by = {(h["layer"], h["head"]): h for h in self.found}
        self.assertTrue(any(by[(0, k)]["role"] == "previous" and by[(0, k)]["mass"]["previous"] > 0.4 and by[(0, k)]["mass"]["previous"] > 5 * max(v for r, v in by[(0, k)]["mass"].items() if r != "previous") for k in range(self.cfg.heads)), self.found)   # a layer-0 head puts about half its attention on the place before and little on any other rule (0.55-0.63 measured)
        self.assertTrue(any(by[(1, k)]["role"] == "induction" and by[(1, k)]["mass"]["induction"] > 0.8 for k in range(self.cfg.heads)), self.found)

    def test_the_decoded_rule_stands_in_for_the_head_and_keeps_the_behaviour(self):
        rng = np.random.default_rng(7)
        base = toy.accuracy(self.cfg, self.p, rng, 500)
        swapped = toy.accuracy_with_rules(self.cfg, self.p, np.random.default_rng(7), 500, self.found, which="decoded")
        removed = toy.accuracy_with_rules(self.cfg, self.p, np.random.default_rng(7), 500, self.found, which="removed")
        self.assertGreater(swapped, base - 0.05, f"rules for the decoded heads: {swapped:.3f} against {base:.3f}")
        self.assertLess(removed, base - 0.3, f"taking the heads out breaks it ({removed:.3f}), so the rules carry the weight")

    def test_the_rules_are_written_as_getters_and_setters(self):
        text = toy.render(self.cfg, self.found)
        self.assertIn("Head:L1H", text)
        self.assertIn("getter", text); self.assertIn("setter", text)
        self.assertIn("previous", text); self.assertIn("induction", text)


if __name__ == "__main__":
    unittest.main()


class AddsThePrevious(unittest.TestCase):
    """The second task needs an MLP: predict (this token + the previous token) mod vocab. The head must fetch the previous token; the MLP must add."""
    @classmethod
    def setUpClass(cls):
        cls.cfg = toy.Config(task="addprev", vocab=11, length=12, layers=1, heads=2, mlp=128, steps=1500, lr=1e-2)
        cls.p, cls.curve = toy.train(cls.cfg, seed=0)

    def test_the_backward_pass_with_an_mlp_matches_finite_differences(self):
        rng = np.random.default_rng(3)
        cfg = toy.Config(task="addprev", vocab=7, length=6, layers=2, heads=2, d=8, dh=4, mlp=10)
        p = toy.init(cfg, rng, dtype=np.float64)
        toks, mask = toy.batch(cfg, rng, 4)
        _, grads = toy.loss_and_grads(cfg, p, toks, mask)
        for name in ["E", "P", "U", "Wq0", "Wo0", "Wi0", "Wm0", "Wi1", "Wm1", "Wv1"]:
            g, w = grads[name], p[name]
            for idx in [tuple(rng.integers(0, s) for s in w.shape) for _ in range(4)]:
                eps = 1e-6; old = w[idx]
                w[idx] = old + eps; hi = toy.loss_and_grads(cfg, p, toks, mask)[0]
                w[idx] = old - eps; lo = toy.loss_and_grads(cfg, p, toks, mask)[0]
                w[idx] = old
                self.assertAlmostEqual(g[idx], (hi - lo) / (2 * eps), places=5, msg=f"{name}{idx}")

    def test_it_learns_to_add(self):
        self.assertGreater(toy.accuracy(self.cfg, self.p, np.random.default_rng(9), 500), 0.97, f"loss {self.curve[0]:.2f} -> {self.curve[-1]:.3f}")

    def test_the_head_is_a_previous_token_rule_and_the_mlp_is_a_table_over_two_tokens(self):
        d = toy.decode_mlp(self.cfg, self.p, np.random.default_rng(5), 600)
        heads = d["heads"]
        self.assertTrue(any(h["role"] == "previous" and h["mass"]["previous"] > 0.5 for h in heads), heads)
        base = d["accuracy"]["model"]
        self.assertGreater(d["accuracy"]["rules_and_table"], base - 0.03, f"previous-token rule + a table over (token, previous token) in place of head and MLP: {d['accuracy']}")
        self.assertGreater(d["table_rule_share"], 0.95, "the table's answer is (token + previous) mod vocab for nearly every pair")
        self.assertEqual(len(d["neuron_active_share"]), self.cfg.mlp)

    def test_the_neurons_are_counted_by_how_many_pairs_they_fire_on(self):
        d = toy.decode_mlp(self.cfg, self.p, np.random.default_rng(5), 600)
        s = np.array(d["neuron_active_share"])
        self.assertTrue(((0 <= s) & (s <= 1)).all())
        self.assertIn("selective", d["summary"]); self.assertIn("neurons", d["summary"])
