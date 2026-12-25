"""Start Memo's seat on the Legion (docs/memo-on-legion.md): the seat-launcher with the peers Memo has there. Configuration only; the behaviour is the packs'.
usage (memo-seat.service runs it): MEMO_PEER_HOST=<the Legion's own address> MEMO_EMBED_BACKEND=<an Ollama address> PYTHONSAFEPATH=1 python3 start_memo.py
  MEMO_HOME   the seat's folder (default ~/memo): dist/ the program (bin/ packs/ apps/), data/ the store; MEMO_PORT the door (default 4097)
  (the real seat's door listens on MEMO_PEER_HOST, the Legion's LAN address: the page is opened from another machine; the staged one stays on 127.0.0.1)
  MEMO_MAC_HOST  the Mac's LAN address, where its `membrama serve --listen` (ns mac-35b, port 7013) answers the heavy work: a bridge `mac-35b` to it; unset, the seat has no such peer
  MEMO_MAC_CLAUDE_PORT  with MEMO_MAC_HOST: the port of the Mac's `graphlink-bridge own` for `graphlink-claude` (ns mac-claude): a bridge `mac-claude` to it; unset, no such peer
  MEMO_MAC_HAIKU_PORT  with MEMO_MAC_HOST: the port of the Mac's second `graphlink-claude` (the Haiku one, ns mac-claude-haiku): a bridge `mac-claude-haiku` to it; unset, no such peer (it is not in the Legion's own start line)
  <data>/peers/legion-voice.flags, legion-speech.flags  OPTIONAL: the machine's own flags of `graphlink-voice` and `graphlink-speech` (the device, the models...); the peers have a default for every flag, and are local peers of the seat when their program is in the dist (the launcher adds the name, the regions and the v2 numbers)
  MEMO_MODEL  the gguf the chat is answered by (a model peer of the seat: ns membrama), MEMO_CTX its context (default 8192)
  MEMO_STAGE  1: the staged copy (docs/memo-on-legion.md "stage"): the folder MEMO_HOME/stage, the door MEMO_PORT (4098), the face files go to a scratch folder by a file peer of the seat's own,
              and the OS peer of the machine is not reached (a copy of the store must not act on the machine)."""
import json, os, shlex, subprocess, sys
H = os.environ.get("MEMO_HOME") or os.path.expanduser("~/memo")
stage = os.environ.get("MEMO_STAGE") == "1"
port = os.environ.get("MEMO_PORT") or ("4098" if stage else "4097")
D = f"{H}/stage/data" if stage else f"{H}/data"; R = f"{H}/dist"; B = f"{R}/bin"
host = os.environ.get("MEMO_PEER_HOST") or sys.exit("MEMO_PEER_HOST: the address the Legion's peers listen on")
embed = os.environ.get("MEMO_EMBED_BACKEND") or sys.exit("MEMO_EMBED_BACKEND: the address of the Ollama the embeddings ask")
os.makedirs(D, exist_ok=True)
V2 = {"queue_bytes": 1048576, "window": 64, "reassembly_bytes": 1099511627776, "stall_s": 600}
v2args = ["--queue-bytes", "1048576", "--window", "64", "--stall-s", "600", "--reassembly-bytes", "1099511627776"]
def peer(name, ns, slots, val, argv, v2=True, again=(5, 60)):   # again: the seconds between two starts and how many (the seat gives up after them)
    p = {"name": name, "ns": ns, "ring_bytes": 262144, "slots": slots, "key_cap": 128, "val_cap": val, "spins": 1000000, "depth": 32,
         "run": {"argv": argv, "restart_wait_s": again[0], "max_restarts": again[1], "reset_after_s": 60}}
    if v2: p["v2"] = V2
    return p
tok = lambda n: f"{D}/peers/{n}.token"
def program(binary):   # the dist's own, else the one installed on the Legion (/opt/graphlink); a peer with no program is not started (docs/memo-on-legion.md "Owed")
    return next((p for p in (f"{B}/{binary}", f"/opt/graphlink/{binary}") if os.path.exists(p)), None)
def local(name, ns, binary, slots, val, extra=(), nap=True):   # nap False: the owner's flags carry `--nap-ms`
    exe = program(binary)
    return exe and peer(name, ns, slots, val, [exe, "serve", "--peer", name, "--ns", ns, *extra, "--slots", str(slots), "--key-cap", "128", "--val-cap", str(val), "--epoch", "1", "--spins", "1000000",
        "--depth", "32", *(["--nap-ms", "500"] if nap else []), "--die-with-parent", "--token-file", tok(name)] + v2args)
def owned(name, ns, binary, slots, val):   # the voice and the speech peers: a local peer with its own defaults, plus the machine's flags when <data>/peers/<ns>.flags exists (the device, the models...); only the DIST's program (graphlink 0.3.x): the one installed on the Legion (/opt/graphlink) is the old family, which listens and takes no --peer
    f = f"{D}/peers/{ns}.flags"
    return os.path.exists(f"{B}/{binary}") and local(name, ns, binary, slots, val, shlex.split(open(f).read()) if os.path.exists(f) else [], nap=False)
def old_link(ns, binary, env):   # until the dist has the 0.3.x program of that peer, the bridge to the old one the Legion runs on its own port keeps the link
    return [bridge(ns, int(os.environ[env]), 65536)] if os.environ.get(env) and not os.path.exists(f"{B}/{binary}") else []
def bridge(ns, port_, val, addr=host, again=(5, 60)):   # the Legion's own services (membrama-4b/1b, graphlink-os/fs): the names and namespaces are the ones the seat had on the Mac; the address is the Legion's own
    name = f"memo-{ns}"
    return peer(name, ns, 8192, val, [f"{B}/graphlink-bridge", "connect", f"{addr}:{port_}", "--peer", name, "--slots", "8192", "--key-cap", "128", "--val-cap", str(val), "--epoch", "1", "--spins", "1000000",
        "--depth", "32", "--die-with-parent", "--token-file", tok(name), "--remote-token-file", f"{D}/peers/{ns}.remote.token", "--tls-cert", f"{D}/peers/{ns}.cert.pem", "--tls-name", addr], v2=False, again=again)
peers = [local("memo-os", "os", "graphlink-os", 8192, 4096, ("--out-cap", "1500")), local("memo-fs", "fs", "graphlink-fs", 2048, 65536, ("--root", H)),
         bridge("legion-fs", 7002, 65536) if not stage else local("memo-legion-fs", "legion-fs", "graphlink-fs", 2048, 65536, ("--root", f"{H}/stage/face")),
         bridge("legion-4b", 7011, 65536), bridge("legion-1b", 7012, 65536),
         *([bridge("mac-35b", 7013, 65536, addr=os.environ["MEMO_MAC_HOST"], again=(30, 2880))] if os.environ.get("MEMO_MAC_HOST") else []),
         *([bridge("mac-claude", int(os.environ["MEMO_MAC_CLAUDE_PORT"]), 65536, addr=os.environ["MEMO_MAC_HOST"], again=(30, 2880))] if os.environ.get("MEMO_MAC_HOST") and os.environ.get("MEMO_MAC_CLAUDE_PORT") else []),   # the Mac's `graphlink-claude` behind a `graphlink-bridge own` (docs/memo-on-legion.md "The chat on Claude"); the chat is moved to it only by scripts/legion/switch_chat.sh
         *([bridge("mac-claude-haiku", int(os.environ["MEMO_MAC_HAIKU_PORT"]), 65536, addr=os.environ["MEMO_MAC_HOST"], again=(30, 2880))] if os.environ.get("MEMO_MAC_HOST") and os.environ.get("MEMO_MAC_HAIKU_PORT") else []),   # the Mac's Haiku `graphlink-claude` (docs/memo-on-legion.md "The chat on Claude"); its context is 200000 tokens (peer_contexts; the coordinator's pick under the operator's delegation)
         *old_link("legion-speech", "graphlink-speech", "MEMO_SPEECH_PORT"), *old_link("legion-voice", "graphlink-voice", "MEMO_VOICE_PORT"),
         owned("memo-legion-speech", "legion-speech", "graphlink-speech", 512, 65536),   # the speech peer, local on the Legion (docs/voice-presence.md 12c, docs/memo-on-legion.md "The speech peer")
         owned("memo-legion-voice", "legion-voice", "graphlink-voice", 512, 65536),   # the listening peer, local; the microphone starts muted (docs/voice-presence.md 4c)
         local("memo-cron", "cron", "graphlink-cron", 256, 4096), local("memo-http", "http", "graphlink-http", 256, 65536)]
model = os.environ.get("MEMO_MODEL")   # the chat's model: a peer of the seat's own, `membrama` as on the Mac (the namespace Chat:main.server names); the program is the one installed on the Legion
if model: peers.append(peer("memo-membrama", "membrama", 8192, 65536, ["/opt/membrama/membrama", "serve", "--peer", "memo-membrama", "--ns", "membrama", "--model", model, "--n-ctx", os.environ.get("MEMO_CTX") or "8192",
    "--slots", "8192", "--key-cap", "128", "--val-cap", "65536", "--epoch", "1", "--spins", "1000000", "--depth", "32", "--bank-cap", "1048576", "--max-banks", "0", "--die-with-parent", "--token-file", tok("memo-membrama")], v2=False))
peers = [p for p in peers if p]
if not stage: peers.insert(2, bridge("legion-os", 7001, 4096))
cloud = [{"name": "qwen4", "backend": "llamacpp", "base_url": "http://127.0.0.1:8089", "reasoning": {"enabled": False}}]
facts = {"seat_backend": embed, "embed_model": "mxbai-embed-large", "seat_name": "Memo", "fs_root": H, "ledger": "operator-ledger.jsonl", "seat_default": "qwen4", "field_derivation": "false",
         "memory_budget_mb": "3072", "unload_batch": "50", "face_ns": "legion-fs", "cloud_models": json.dumps(cloud, separators=(",", ":")), "peers": json.dumps(peers, separators=(",", ":")),
         "staged_peers": json.dumps(["legion-4b"] + (["mac-35b"] if os.environ.get("MEMO_MAC_HOST") else [])), "peer_contexts": json.dumps({"legion-4b": int(os.environ.get("MEMO_CTX") or 8192), **({"mac-claude-haiku": 200000} if os.environ.get("MEMO_MAC_HOST") and os.environ.get("MEMO_MAC_HAIKU_PORT") else {})}), "chat_server": "legion-4b", "chat_settings": json.dumps({"max_new": 2048, "enable_thinking": False}), **{k: ns for k, ns in (("speech_ns", "legion-speech"), ("voice_ns", "legion-voice")) if any(p["ns"] == ns for p in peers)}}   # the model peers are `staged` and the chat is a reactor on the 4B from the first start (membrane/packs/wizard.c1f): written after the start, the chat's read of the peer waited for ever
argv = [f"{B}/seat-launcher", "--port", port, *([] if stage else ["--bind", host]), "--data-dir", D, "--root", R] + [x for k, v in facts.items() for x in ("--fact", f"{k}={v}")]
env = {k: v for k, v in os.environ.items() if not (k.startswith("CLAUDE") or k in ("AI_AGENT", "CLAUDECODE", "ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN"))}
sys.exit(subprocess.call(argv, cwd=H, env=env))   # the service stays up while the seat does (KillMode control-group takes the peers with it)
