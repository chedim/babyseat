"""The two commands `membrane` and `babyseat`: start the seat. This is ALL the Python the seat has: it finds the `cliffvm` binary the wheel
carries and replaces itself with it (`os.execv`), so a SIGTERM from `docker stop` or ctrl+c lands on the Rust seat, not on a wrapper.
No flags are parsed, no defaults chosen, no secret or store path is known here: `seat-launcher` owns them (docs/packaging-plan.md)."""
import os
import sys
from pathlib import Path

from . import __version__

HERE = Path(__file__).resolve().parent
# the subcommands of the Python seat that are not in this release: each says so and exits 2 (a command must not vanish silently)
GONE = ("opencode", "review", "ingest", "backfill", "move", "toybox", "self", "shadow", "store", "connect", "auth", "doctor",
        "bench", "codegraph", "erase-field", "install")
LAST_PYTHON = "babyseat==0.7.53"
# the Python seat's common flags, by exact name (`--x` or `--x=v`): each would be cliffvm's bare usage error, so the launcher names the seat's own
OLD_FLAGS = ("--backend", "--model", "--embed-model", "--field", "--audit", "--think", "--cortex", "--cells", "--loops", "--listen",
             "--listen-host", "--serve", "--serve-port", "--serve-host", "--standalone", "--no-browser", "--no-thinker", "--no-dreamer")


def binary() -> str | None:
    """The seat's program, `seat-launcher`, in the folder of the cliffvm binary: $CLIFFVM names that cliffvm, else the wheel's (dist/bin/ next to this file; a lost exec bit is restored)."""
    wheel = HERE / "dist" / "bin" / "seat-launcher"
    if wheel.is_file() and not os.access(wheel, os.X_OK):
        try:
            wheel.chmod(wheel.stat().st_mode | 0o111)
        except OSError:
            pass
    named = os.environ.get("CLIFFVM")
    for c in (Path(named).with_name("seat-launcher") if named else None, wheel):
        if c and os.access(c, os.X_OK) and Path(c).is_file():
            return str(c)
    return None


def dist_version() -> str | None:
    """The version stamped in the wheel's dist folder (dist/VERSION), None when there is none."""
    try:
        return (HERE / "dist" / "VERSION").read_text().strip()
    except OSError:
        return None


def main(argv: list[str] | None = None) -> None:
    args = list(sys.argv[1:] if argv is None else argv)
    if args and args[0] in ("--version", "-V"):
        print(f"babyseat {__version__}")
        raise SystemExit(0)
    if args and args[0] in GONE:
        print(f"`{args[0]}` is not in this release (the Python seat is retired); `pip install {LAST_PYTHON}` has it.", file=sys.stderr)
        raise SystemExit(2)
    old = next((a.split("=", 1)[0] for a in args if a.split("=", 1)[0] in OLD_FLAGS), None)
    if old:
        print(f"`{old}` was a flag of the Python seat; this seat is `seat-launcher`: --port <n>, --data-dir <dir>, --bind <addr>,\n"
              f"--fact name=value (the rest: docs/cliffvm.md). `pip install {LAST_PYTHON}` has the old flags.", file=sys.stderr)
        raise SystemExit(2)
    exe = binary()
    if exe is None:
        print("no binary for this platform: this install carries no cliffvm (set CLIFFVM to one: a cliffvm release from "
              "github.com/chedim/cliffvm, or scripts/dist/fetch_cliffvm.sh in a checkout).", file=sys.stderr)
        raise SystemExit(1)
    if Path(exe) == HERE / "dist" / "bin" / "seat-launcher" and dist_version() != __version__:
        print(f"this install is broken: its dist folder is version {dist_version()}, the package is {__version__}. "
              f"Reinstall it: `pip install --force-reinstall babyseat=={__version__}`.", file=sys.stderr)
        raise SystemExit(1)
    os.execv(exe, [exe, *args])


if __name__ == "__main__":
    main()
