#!/usr/bin/env python3
"""The black box of the Legion (docs/memo-on-legion.md, "The black box"): one line a second of the machine's own readings, fsynced, in a ring of two files,
so that after a hard power-off the last second before it is on the disk. Reads /sys and /proc only; writes only its own folder.
  blackbox.py [--once | --count N]      env: BLACKBOX_DIR (~/blackbox), BLACKBOX_EVERY (1 s, a proposal), BLACKBOX_SIZE (5 MB per file, a proposal), BLACKBOX_ROOT (a fake tree, for the tests)"""
import glob, os, re, signal, sys, time

ROOT = os.environ.get("BLACKBOX_ROOT", "")
DIR = os.environ.get("BLACKBOX_DIR") or os.path.expanduser("~/blackbox")
EVERY = float(os.environ.get("BLACKBOX_EVERY", "1"))
SIZE = int(os.environ.get("BLACKBOX_SIZE", str(5 * 1024 * 1024)))
PS_FILES = "online status capacity voltage_now current_now power_now charge_now cycle_count usb_type".split()


def rd(path):
    try:
        return "_".join(open(ROOT + path).read().split()) or None
    except OSError:
        return None


def ls(pattern):
    return sorted(p[len(ROOT):] for p in glob.glob(ROOT + pattern))


def readings():
    out = {}
    for z in ls("/sys/class/thermal/thermal_zone*"):
        out[f"thermal{z.rsplit('zone', 1)[1]}.{rd(z + '/type')}"] = rd(z + "/temp")
    for h in ls("/sys/class/hwmon/hwmon*"):
        n, name = h.rsplit("hwmon", 1)[1], rd(h + "/name")
        for f in ls(h + "/*"):
            m = re.fullmatch(r"(temp|fan|in|curr|power|energy)(\d+)_(input|average)", os.path.basename(f))
            if m:
                out[f"h{n}.{name}.{rd(f.rsplit('_', 1)[0] + '_label') or os.path.basename(f)}"] = rd(f)
    for r in ls("/sys/class/powercap/*"):
        if rd(r + "/energy_uj"):
            out[f"rapl.{rd(r + '/name')}"] = rd(r + "/energy_uj")
    khz = [int(v) for v in (rd(f) for f in ls("/sys/devices/system/cpu/cpu*/cpufreq/scaling_cur_freq")) if v and v.isdigit()]
    if khz:
        out["cpu.khz.max"], out["cpu.khz.avg"] = max(khz), sum(khz) // len(khz)
    out["cpu0.gov"] = rd("/sys/devices/system/cpu/cpu0/cpufreq/scaling_governor")
    out["cpu0.epp"] = rd("/sys/devices/system/cpu/cpu0/cpufreq/energy_performance_preference")
    out["platform_profile"] = rd("/sys/firmware/acpi/platform_profile")
    for p in ls("/sys/class/power_supply/*"):
        for f in PS_FILES + [os.path.basename(x) for x in ls(p + "/*_max")]:
            out[f"ps.{os.path.basename(p)}.{f}"] = rd(f"{p}/{f}")
    out["gpu.busy"] = next((v for v in (rd(f) for f in ls("/sys/class/drm/card*/device/gpu_busy_percent")) if v), None)
    out["load1"] = (rd("/proc/loadavg") or "").split("_")[0] or None
    mem = re.search(r"MemAvailable:\s*(\d+)", open(ROOT + "/proc/meminfo").read()) if os.path.exists(ROOT + "/proc/meminfo") else None
    out["memavail_kb"] = mem.group(1) if mem else None
    return {k: v for k, v in out.items() if v is not None}


def stamp(t=None):
    t = t or time.time()
    return f"t={t:.3f} lt={time.strftime('%H:%M:%S', time.localtime(t))}"


def last_t(path):
    """(epoch, local time) of the last line of a file as written, or None: no file, no line, or a last line without a stamp (a cut can leave half a line)"""
    try:
        tail = open(path, "rb").read()[-8192:].decode(errors="replace").splitlines()
    except OSError:
        return None
    lines = [l for l in tail if l.strip()]
    m = re.match(r"t=(\d+\.\d+) lt=(\S+)", lines[-1]) if lines else None
    return m.groups() if m else None


def append(fd, line):
    os.write(fd, (line + "\n").encode())
    os.fsync(fd)


def main(argv):
    count = 1 if "--once" in argv else (int(argv[argv.index("--count") + 1]) if "--count" in argv else None)
    os.makedirs(DIR, mode=0o700, exist_ok=True)
    paths = [os.path.join(DIR, "a.log"), os.path.join(DIR, "b.log")]
    found = {p: st for p, st in ((p, last_t(p)) for p in paths) if st}
    newest = max(found, key=lambda p: float(found[p][0]), default=None)
    pl = found[newest] if newest else None
    cur, mode = newest or paths[0], os.O_APPEND
    if os.path.exists(cur) and os.path.getsize(cur) >= SIZE:
        cur, mode = (paths[1] if cur == paths[0] else paths[0]), os.O_TRUNC
    fd = os.open(cur, os.O_WRONLY | os.O_CREAT | mode, 0o600)
    os.fchmod(fd, 0o600)
    append(fd, f"{stamp()} boot prev_last_t={pl[0] if pl else 'none'} prev_last_lt={pl[1] if pl else 'none'}")

    def stop(*_):
        raise SystemExit(0)
    signal.signal(signal.SIGTERM, stop)
    n, nxt = 0, time.monotonic()
    try:
        while count is None or n < count:
            try:
                got = readings()
            except Exception as e:      # a reading that cannot be parsed is left out; the recorder must not die at the moment of a cut
                got = {"err": type(e).__name__}
            append(fd, f"{stamp()} " + " ".join(f"{k}={v}" for k, v in got.items()))
            n += 1
            if os.fstat(fd).st_size >= SIZE:
                os.close(fd)
                cur = paths[1] if cur == paths[0] else paths[0]
                fd = os.open(cur, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
            nxt += EVERY
            if count is None or n < count:
                time.sleep(max(0.0, nxt - time.monotonic()))
    except SystemExit:
        append(fd, f"{stamp()} stop")
    finally:
        os.close(fd)


if __name__ == "__main__":
    main(sys.argv[1:])
