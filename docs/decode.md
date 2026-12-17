# Decoding a transformer into getters and setters (a toy)

The aim (operator 2026-12-16): turn what a model does into entities with getters and setters, so the VM can trace, journal, replay and load them piece by piece. This page is the first step, a toy that shows what
"decoded" can mean and how it is measured. It is not wired into the seat.

`experiments/decode/toy.py` (numpy only; run `python3 -m experiments.decode.toy`, tests `python3 -m unittest experiments.decode.test_toy` from the repo root, about a minute):

- A two-layer, attention-only transformer (two heads a layer) is trained from scratch, with a hand-written backward pass checked against finite differences, on the induction task: a run of 4 distinct tokens appears
  twice in a sequence of 20, at places that change every time (so matching places alone cannot do it), among filler; it must predict the second run's tokens.
- Every head is measured against four named rules (which earlier place a place reads): `previous`, `induction` (the place after the latest earlier place that holds this token), `self`, `first`. The mass of its
  attention that lands where a rule puts it is its score; its role is the best rule.
- A head whose role holds over half its attention is REPLACED by the rule (its learned value and output weights stay) and the model is scored again; the same heads are also removed, to show they carry the weight.
- `render` writes the decoded heads as getters and setters (`Head:L1H0.source getter: ...`).

What it found (seed 0): layer 0 has two previous-token heads (0.55-0.63 of their attention on the place before), layer 1 two induction heads (0.98-0.99). The rules in place of those heads keep accuracy at 1.0; removing
them drops it to 0.04. That is the circuit the literature describes for this task, recovered by measurement. An earlier version of the task repeated the run at a fixed distance and the model attended by position alone:
the decode could not tell that from matching tokens, which is why the gap varies now.

## Second task: an MLP that adds (seed 0)

The model gets an MLP (128 neurons) and a task that needs it: predict (this token + the previous token) mod 11. `toy.decode_mlp` decodes it: the heads by rule as before, the MLP as a TABLE over the two tokens it can see
(its average output for each of the 121 pairs, measured).

- Both heads follow the `previous` rule (0.87 and 0.95 of their attention). Rules in place of the heads keep accuracy at 1.0.
- The table in place of the MLP keeps accuracy at 1.0, and so do rules and table together; the model answers (a + b) mod 11 for all 121 pairs. So the layer is decoded as "a function of two tokens that adds".
- The neurons are NOT readable one by one: none of the 128 fires on under a quarter of the pairs; every one fires on 45-53% of them. The addition is spread over all of them, and no neuron stands for a pair or a digit.

So the decode works at the level of a whole layer's input-output, over a domain small enough to list (121 pairs), and fails at the level of a single neuron. A table over contexts is not possible for a real model (its inputs are
whole prompts), so for the MLPs of a real model the open question is what to decode them into when the neurons are not the units.

What it does not show: a real model's heads rarely follow one clean rule, and these are the easy ones (attention only, no MLP, one task). The numbers a head must reach to count as decoded (over half its attention),
the sizes, the steps and the learning rate are tried, not decided. The next steps (not built): a small real model, an MLP decoded into something smaller than a table over its inputs, and running the decoded graph in the VM.
