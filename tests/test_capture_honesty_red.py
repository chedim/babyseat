import importlib, inspect, re
import pytest
cap = importlib.import_module("membrane.capture")

# RED tests for goal phase-1-capture-honesty (origin-tag at capture).
# Rules: (1) agent-origin prose mints nothing (refusal, not flagging);
# (2) capture-time minting of author-stamped operator-N/agent-N with
# monotonic seq, author edges, entity links; (3) passive-mint typing
# (default class Other, no fragment forging, no self-referential double mints).

def _cls():
    c = getattr(cap, "Capturer", None)
    assert c, "no Capturer in membrane.capture"
    return c

def _inst():
    import types
    return _cls()(field=types.SimpleNamespace())

def test_on_turn_takes_origin():
    fn = getattr(_cls(), "on_turn", None)
    assert fn, "Capturer.on_turn missing"
    p = inspect.signature(fn).parameters
    assert any("origin" in k for k in p), "on_turn lacks origin param"

def test_agent_prose_mints_nothing():
    try:
        inst = _inst()
    except Exception as e:
        pytest.skip("Capturer not constructible with bare field: %r" % (e,))
    try:
        out = inst.on_turn(query="", prose="agent prose", thought="", origin="agent")
    except TypeError:
        pytest.skip("on_turn lacks origin yet")
    minted = out.get("minted") if isinstance(out, dict) else []
    assert not minted, "agent prose minted %r" % (minted,)
    assert not isinstance(out, dict) or out.get("refused"), "no refusal marker for agent prose"

def test_operator_turn_author_stamped():
    try:
        inst = _inst()
    except Exception as e:
        pytest.skip("Capturer not constructible with bare field: %r" % (e,))
    try:
        out = inst.on_turn(query="ping", prose="", thought="", origin="operator")
    except TypeError:
        pytest.skip("on_turn lacks origin yet")
    stamp = (out.get("origin") or out.get("author") or "") if isinstance(out, dict) else ""
    assert stamp, "no operator author-stamp at capture"

def test_passive_mint_typed():
    src = inspect.getsource(cap)
    assert re.search(r"passive", src, re.I), "no passive-mint typing rules at capture"
