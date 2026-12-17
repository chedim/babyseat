"""A toy for DECODING a transformer into readable rules (docs/decode.md). A small attention-only transformer learns the induction task; its heads are measured against a few named rules, and the head
that follows a rule is replaced by it. Numpy only; the backward pass is written by hand (and checked against finite differences by the tests)."""
from dataclasses import dataclass
import numpy as np


@dataclass
class Config:
    vocab: int = 24
    length: int = 20     # a sequence is `length` places: a run of `run` distinct tokens, some filler, and the run again; WHERE the run starts again changes from sequence to sequence, so only matching tokens works
    run: int = 4
    d: int = 32
    dh: int = 16
    heads: int = 2
    layers: int = 2
    steps: int = 600     # tried, not decided (600 steps at this rate reach accuracy 1.0 in about 30 s)
    batch: int = 128
    lr: float = 8e-3
    task: str = "induction"   # `induction`, or `addprev`: predict (this token + the previous token) mod vocab
    mlp: int = 0          # the width of an MLP after each layer's attention (0: none)


def init(cfg, rng, dtype=np.float32):
    L = cfg.length - 1
    n = lambda *s: (rng.standard_normal(s) * 0.1).astype(dtype)
    p = {"E": n(cfg.vocab, cfg.d), "P": n(L, cfg.d), "U": n(cfg.d, cfg.vocab)}
    for l in range(cfg.layers):
        for k in ("Wq", "Wk", "Wv"): p[f"{k}{l}"] = n(cfg.heads, cfg.d, cfg.dh)
        p[f"Wo{l}"] = n(cfg.heads, cfg.dh, cfg.d)
        if cfg.mlp: p[f"Wi{l}"] = n(cfg.d, cfg.mlp); p[f"Wm{l}"] = n(cfg.mlp, cfg.d)
    return p


def targets(cfg, toks):
    """What each input place must predict (one per input place: every token but the last)."""
    if cfg.task == "addprev":
        t = np.zeros_like(toks[:, :-1]); t[:, 1:] = (toks[:, 1:-1] + toks[:, :-2]) % cfg.vocab; return t
    return toks[:, 1:]


def batch(cfg, rng, size):
    if cfg.task == "addprev":
        toks = rng.integers(0, cfg.vocab, (size, cfg.length)); mask = np.zeros((size, cfg.length - 1)); mask[:, 1:] = 1
        return toks, mask
    return _runs(cfg, rng, size)


def _runs(cfg, rng, size):
    """`size` sequences of `length` places: a run of `run` distinct tokens twice, at places that change every time, and random filler (never a token of the run) everywhere else. `mask` marks the inputs
    whose target is a token of the second run after its first."""
    N, r = cfg.length, cfg.run
    toks = np.zeros((size, N), dtype=np.int64); mask = np.zeros((size, N - 1))
    for b in range(size):
        perm = rng.permutation(cfg.vocab)
        run, rest = perm[:r], perm[r:]
        s1 = rng.integers(0, N - 2 * r + 1); s2 = rng.integers(s1 + r, N - r + 1)
        row = rng.choice(rest, N)
        row[s1:s1 + r] = run; row[s2:s2 + r] = run
        toks[b] = row; mask[b, s2:s2 + r - 1] = 1
    return toks, mask


def _softmax(s):
    s = s - s.max(-1, keepdims=True); e = np.exp(s); return e / e.sum(-1, keepdims=True)


def forward(cfg, p, toks, patterns=None, removed=(), mlp_override=None):
    """Logits for the inputs (every token but the last). `patterns[(layer, head)]` is a function from the input tokens to attention patterns that stands in for the head's own; `removed` heads write nothing."""
    x_in = toks[:, :-1]; B, L = x_in.shape
    x = p["E"][x_in] + p["P"][:L]
    causal = np.tril(np.ones((L, L), bool)); scale = 1.0 / np.sqrt(cfg.dh)
    cache = []
    for l in range(cfg.layers):
        q = np.einsum("bld,hde->bhle", x, p[f"Wq{l}"]); k = np.einsum("bld,hde->bhle", x, p[f"Wk{l}"]); v = np.einsum("bld,hde->bhle", x, p[f"Wv{l}"])
        s = np.einsum("bhle,bhme->bhlm", q, k) * scale
        a = _softmax(np.where(causal, s, -1e30)) * causal
        for h in range(cfg.heads):
            if patterns and (l, h) in patterns: a[:, h] = patterns[(l, h)](x_in)
        o = np.einsum("bhlm,bhme->bhle", a, v)
        for h in range(cfg.heads):
            if (l, h) in removed: o[:, h] = 0
        x_att = x
        x = x + np.einsum("bhle,hed->bld", o, p[f"Wo{l}"])
        xp = x; h = None
        if cfg.mlp:
            h = np.maximum(0, x @ p[f"Wi{l}"])
            x = x + (mlp_override[l](x_in) if mlp_override and l in mlp_override else h @ p[f"Wm{l}"])
        cache.append((x_att, q, k, v, a, o, xp, h))
    return x @ p["U"], (x, cache)


def loss_and_grads(cfg, p, toks, mask):
    logits, (xf, cache) = forward(cfg, p, toks)
    tgt = targets(cfg, toks); probs = _softmax(logits); B, L, V = probs.shape
    n = mask.sum()
    loss = -(np.log(np.take_along_axis(probs, tgt[..., None], -1)[..., 0] + 1e-30) * mask).sum() / n
    d = probs.copy(); np.put_along_axis(d, tgt[..., None], np.take_along_axis(d, tgt[..., None], -1) - 1, -1); d *= (mask / n)[..., None]
    g = {"U": np.einsum("bld,blv->dv", xf, d)}
    dx = d @ p["U"].T
    scale = 1.0 / np.sqrt(cfg.dh)
    for l in reversed(range(cfg.layers)):
        x, q, k, v, a, o, xp, hh = cache[l]
        if cfg.mlp:
            g[f"Wm{l}"] = np.einsum("blf,bld->fd", hh, dx)
            dh = (dx @ p[f"Wm{l}"].T) * (hh > 0)
            g[f"Wi{l}"] = np.einsum("bld,blf->df", xp, dh)
            dx = dx + dh @ p[f"Wi{l}"].T
        g[f"Wo{l}"] = np.einsum("bhle,bld->hed", o, dx)
        do = np.einsum("bld,hed->bhle", dx, p[f"Wo{l}"])
        da = np.einsum("bhle,bhme->bhlm", do, v); dv = np.einsum("bhlm,bhle->bhme", a, do)
        ds = a * (da - (da * a).sum(-1, keepdims=True))
        dq = np.einsum("bhlm,bhme->bhle", ds, k) * scale; dk = np.einsum("bhlm,bhle->bhme", ds, q) * scale
        g[f"Wq{l}"] = np.einsum("bld,bhle->hde", x, dq); g[f"Wk{l}"] = np.einsum("bld,bhle->hde", x, dk); g[f"Wv{l}"] = np.einsum("bld,bhle->hde", x, dv)
        dx = dx + np.einsum("bhle,hde->bld", dq, p[f"Wq{l}"]) + np.einsum("bhle,hde->bld", dk, p[f"Wk{l}"]) + np.einsum("bhle,hde->bld", dv, p[f"Wv{l}"])
    g["P"] = np.zeros_like(p["P"]); g["P"][:L] = dx.sum(0)
    g["E"] = np.zeros_like(p["E"]); np.add.at(g["E"], toks[:, :-1], dx)
    return loss, g


def train(cfg, seed=0):
    rng = np.random.default_rng(seed); p = init(cfg, rng)
    m = {k: np.zeros_like(v) for k, v in p.items()}; v2 = {k: np.zeros_like(v) for k, v in p.items()}
    curve = []
    for t in range(1, cfg.steps + 1):
        toks, mask = batch(cfg, rng, cfg.batch)
        loss, g = loss_and_grads(cfg, p, toks, mask); curve.append(float(loss))
        for k in p:
            m[k] = 0.9 * m[k] + 0.1 * g[k]; v2[k] = 0.999 * v2[k] + 0.001 * g[k] ** 2
            p[k] -= cfg.lr * (m[k] / (1 - 0.9 ** t)) / (np.sqrt(v2[k] / (1 - 0.999 ** t)) + 1e-8)
    return p, curve


def _accuracy(cfg, p, rng, n, **kw):
    toks, mask = batch(cfg, rng, n)
    pred = forward(cfg, p, toks, **kw)[0].argmax(-1)
    hit = (pred == targets(cfg, toks)) * mask
    return float(hit.sum() / mask.sum())


def accuracy(cfg, p, rng, n): return _accuracy(cfg, p, rng, n)


# ---- the rules a head can follow: each is the attention pattern (which earlier place a place reads) as a function of the tokens alone ----
def rule_previous(x):
    B, L = x.shape; a = np.zeros((B, L, L)); i = np.arange(L); a[:, i, np.maximum(i - 1, 0)] = 1; return a

def rule_self(x):
    B, L = x.shape; a = np.zeros((B, L, L)); i = np.arange(L); a[:, i, i] = 1; return a

def rule_first(x):
    B, L = x.shape; a = np.zeros((B, L, L)); a[:, :, 0] = 1; return a

def rule_induction(x):
    """the place after the latest earlier place that holds the same token (itself when there is none)"""
    B, L = x.shape; a = np.zeros((B, L, L))
    for b in range(B):
        for i in range(L):
            js = np.nonzero(x[b, :i] == x[b, i])[0]
            a[b, i, (js[-1] + 1) if len(js) else i] = 1
    return a

RULES = {"previous": rule_previous, "induction": rule_induction, "self": rule_self, "first": rule_first}


def roles(cfg, p, rng, n):
    """For every head, how much of its attention (on the scored places) lands where each rule would put it; the head's role is the rule with the most."""
    toks, mask = batch(cfg, rng, n)
    x = toks[:, :-1]; cache = forward(cfg, p, toks)[1][1]
    out = []
    for l in range(cfg.layers):
        a = cache[l][4]
        for h in range(cfg.heads):
            mass = {name: float(((a[:, h] * rule(x)).sum(-1) * mask).sum() / mask.sum()) for name, rule in RULES.items()}
            out.append({"layer": l, "head": h, "mass": mass, "role": max(mass, key=mass.get)})
    return out


def accuracy_with_rules(cfg, p, rng, n, found, which):
    """`decoded`: every head found to follow a rule reads by that rule (its value and output weights stay); `removed`: those heads write nothing."""
    ruled = [(h["layer"], h["head"], h["role"]) for h in found if h["mass"][h["role"]] > 0.5]   # a head counts as decoded when over half its attention follows the rule (tried, not decided)
    if which == "decoded": return _accuracy(cfg, p, rng, n, patterns={(l, h): RULES[r] for l, h, r in ruled})
    return _accuracy(cfg, p, rng, n, removed={(l, h) for l, h, _ in ruled})


_SAYS = {"previous": "the place just before this one",
         "induction": "the place after the latest earlier place that holds this same token",
         "self": "this very place", "first": "the first place of the sequence"}

def render(cfg, found):
    """The decoded heads as getters and setters (the form the VM would run; docs/decode.md)."""
    lines = []
    for h in found:
        eid = f"Head:L{h['layer']}H{h['head']}"; r = h["role"]; m = h["mass"][r]
        lines.append(f"-- {eid}: follows the `{r}` rule for {m:.0%} of its attention")
        lines.append(f"{eid}.source getter: {_SAYS[r]}")
        lines.append(f"{eid}.value setter: its learned value of that place, through Wv and Wo, added to this place's stream")
    return "\n".join(lines)


def decode_mlp(cfg, p, rng, n):
    """The adding task, decoded: the heads by rule (as `roles`), and each layer's MLP as a TABLE over the two tokens it can see (this one and the one before): its average output for every pair, measured. Reports
    the accuracy of the model, of rules in place of the heads, of tables in place of the MLPs, and of both; whether the model answers (a + b) mod vocab for each pair; and how many pairs each neuron fires on."""
    V = cfg.vocab
    heads = roles(cfg, p, rng, n)
    toks, mask = batch(cfg, rng, n); x = toks[:, :-1]
    _, (_, cache) = forward(cfg, p, toks)
    tables, active = {}, []
    a_tok, b_tok = x[:, 1:], x[:, :-1]
    pair = (a_tok * V + b_tok).ravel()
    for l in range(cfg.layers):
        out = (cache[l][7] @ p[f"Wm{l}"])[:, 1:].reshape(-1, cfg.d)
        T = np.zeros((V * V, cfg.d)); cnt = np.bincount(pair, minlength=V * V)
        np.add.at(T, pair, out); T = T / np.maximum(cnt, 1)[:, None]
        tables[l] = T
        h = cache[l][7][:, 1:].reshape(-1, cfg.mlp)
        on = np.zeros((V * V, cfg.mlp)); np.add.at(on, pair, (h > 0).astype(float)); on = on / np.maximum(cnt, 1)[:, None]
        seen = cnt > 0
        active.append(((on[seen] > 0.5).mean(0)))
    def table_fn(l):
        def f(xin):
            B, L = xin.shape; o = np.zeros((B, L, cfg.d)); o[:, 1:] = tables[l][xin[:, 1:] * V + xin[:, :-1]]; return o
        return f
    ruled = {(h["layer"], h["head"]): RULES[h["role"]] for h in heads if h["mass"][h["role"]] > 0.5}
    mo = {l: table_fn(l) for l in range(cfg.layers)}
    acc = {"model": _accuracy(cfg, p, np.random.default_rng(11), n),
           "rules": _accuracy(cfg, p, np.random.default_rng(11), n, patterns=ruled),
           "table": _accuracy(cfg, p, np.random.default_rng(11), n, mlp_override=mo),
           "rules_and_table": _accuracy(cfg, p, np.random.default_rng(11), n, patterns=ruled, mlp_override=mo)}
    pred = forward(cfg, p, toks)[0].argmax(-1)[:, 1:].ravel()
    modal_ok = 0; seen_pairs = 0
    for k in np.nonzero(np.bincount(pair, minlength=V * V))[0]:
        votes = np.bincount(pred[pair == k], minlength=V); seen_pairs += 1; modal_ok += int(votes.argmax() == ((k // V) + (k % V)) % V)
    share = np.concatenate(active) if active else np.array([])
    selective = int((share < 0.25).sum())
    summary = (f"{selective} of {share.size} MLP neurons are selective (fire on under a quarter of the token pairs: tried, not decided); the median neuron fires on {np.median(share):.0%} of pairs"
               if share.size else "no MLP")
    return {"heads": heads, "accuracy": acc, "table_rule_share": modal_ok / max(seen_pairs, 1), "neuron_active_share": [float(v) for v in share], "summary": summary}


if __name__ == "__main__":
    cfg = Config(); p, curve = train(cfg)
    rng = np.random.default_rng
    found = roles(cfg, p, rng(5), 400)
    print(f"loss {curve[0]:.2f} -> {curve[-1]:.3f}; accuracy {accuracy(cfg, p, rng(99), 500):.3f}")
    for h in found: print(h["layer"], h["head"], h["role"], {k: round(v, 2) for k, v in h["mass"].items()})
    print("rules in place of the heads:", round(accuracy_with_rules(cfg, p, rng(7), 500, found, 'decoded'), 3), " heads removed:", round(accuracy_with_rules(cfg, p, rng(7), 500, found, 'removed'), 3))
    print(render(cfg, found))
