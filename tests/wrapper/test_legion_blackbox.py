"""scripts/legion/blackbox.py (docs/memo-on-legion.md, "The black box"): the recorder of the Legion's temperatures, battery and charger, one line a second, fsynced, in a ring of two files. Run against a fake /sys and /proc tree (BLACKBOX_ROOT), so it needs no Legion."""
import os
import re
import stat
import subprocess
import sys
from pathlib import Path

SCRIPT = Path(__file__).resolve().parents[2] / "scripts" / "legion" / "blackbox.py"


def put(root: Path, rel: str, text: str):
    p = root / rel
    p.parent.mkdir(parents=True, exist_ok=True)
    p.write_text(text + "\n")


def fake_machine(root: Path):
    put(root, "sys/class/thermal/thermal_zone0/type", "acpitz")
    put(root, "sys/class/thermal/thermal_zone0/temp", "71000")
    put(root, "sys/class/hwmon/hwmon5/name", "k10temp")
    put(root, "sys/class/hwmon/hwmon5/temp1_input", "74000")
    put(root, "sys/class/hwmon/hwmon5/temp1_label", "Tctl")
    put(root, "sys/class/hwmon/hwmon8/name", "amdgpu")
    put(root, "sys/class/hwmon/hwmon8/power1_average", "9000000")
    put(root, "sys/class/hwmon/hwmon8/fan1_input", "3100")
    put(root, "sys/class/powercap/intel-rapl:0/name", "package-0")
    put(root, "sys/class/powercap/intel-rapl:0/energy_uj", "123456789")
    for n, khz in (("0", "3000000"), ("1", "1000000")):
        put(root, f"sys/devices/system/cpu/cpu{n}/cpufreq/scaling_cur_freq", khz)
    put(root, "sys/devices/system/cpu/cpu0/cpufreq/scaling_governor", "performance")
    put(root, "sys/devices/system/cpu/cpu0/cpufreq/energy_performance_preference", "performance")
    put(root, "sys/firmware/acpi/platform_profile", "performance")
    put(root, "sys/class/power_supply/BATT/capacity", "88")
    put(root, "sys/class/power_supply/BATT/status", "Charging")
    put(root, "sys/class/power_supply/BATT/voltage_now", "8516000")
    put(root, "sys/class/power_supply/BATT/cycle_count", "73")
    put(root, "sys/class/power_supply/ucsi-source-psy-USBC000:001/online", "1")
    put(root, "sys/class/power_supply/ucsi-source-psy-USBC000:001/current_now", "3750000")
    put(root, "sys/class/power_supply/ucsi-source-psy-USBC000:001/usb_type", "C [PD] PD_PPS")
    put(root, "sys/class/drm/card1/device/gpu_busy_percent", "12")
    put(root, "proc/loadavg", "0.64 0.74 0.36 1/354 4364")
    put(root, "proc/meminfo", "MemTotal: 11000000 kB\nMemAvailable:    8123456 kB")


def run(root: Path, out: Path, *args, **env):
    e = dict(os.environ, BLACKBOX_ROOT=str(root), BLACKBOX_DIR=str(out), BLACKBOX_EVERY="0", **{k: str(v) for k, v in env.items()})
    r = subprocess.run([sys.executable, str(SCRIPT), *args], env=e, capture_output=True, text=True, timeout=60)
    assert r.returncode == 0, r.stderr
    return r


def lines(path: Path):
    return path.read_text().splitlines() if path.exists() else []


def kv(line: str):
    return dict(w.split("=", 1) for w in line.split()[2:] if "=" in w)


def test_one_line_has_every_reading_of_the_fake_machine(tmp_path):
    root, out = tmp_path / "root", tmp_path / "bb"
    fake_machine(root)
    run(root, out, "--count", "1")
    ls = [l for f in sorted(out.iterdir()) for l in lines(f)]
    rec = [l for l in ls if " boot" not in l]
    assert len(rec) == 1
    line = rec[0]
    assert re.match(r"^t=\d+\.\d{3} lt=\d\d:\d\d:\d\d ", line)
    v = kv(line)
    assert v["thermal0.acpitz"] == "71000"
    assert v["h5.k10temp.Tctl"] == "74000"
    assert v["h8.amdgpu.power1_average"] == "9000000"
    assert v["h8.amdgpu.fan1_input"] == "3100"
    assert v["rapl.package-0"] == "123456789"
    assert v["cpu.khz.max"] == "3000000" and v["cpu.khz.avg"] == "2000000"
    assert v["cpu0.gov"] == "performance" and v["cpu0.epp"] == "performance"
    assert v["platform_profile"] == "performance"
    assert v["ps.BATT.capacity"] == "88" and v["ps.BATT.status"] == "Charging" and v["ps.BATT.cycle_count"] == "73"
    assert v["ps.ucsi-source-psy-USBC000:001.online"] == "1"
    assert v["ps.ucsi-source-psy-USBC000:001.current_now"] == "3750000"
    assert v["ps.ucsi-source-psy-USBC000:001.usb_type"] == "C_[PD]_PD_PPS"
    assert v["gpu.busy"] == "12"
    assert v["load1"] == "0.64" and v["memavail_kb"] == "8123456"
    assert " " not in v["ps.ucsi-source-psy-USBC000:001.usb_type"]


def test_a_missing_reading_is_left_out_not_invented(tmp_path):
    root, out = tmp_path / "root", tmp_path / "bb"
    put(root, "proc/loadavg", "1.00 1.00 1.00 1/1 1")
    run(root, out, "--count", "1")
    rec = [l for f in out.iterdir() for l in lines(f) if " boot" not in l]
    v = kv(rec[0])
    assert v == {"load1": "1.00"}


def test_the_files_are_private_and_the_folder_is_the_only_place(tmp_path):
    root, out = tmp_path / "root", tmp_path / "bb"
    fake_machine(root)
    run(root, out, "--count", "2")
    assert {p.name for p in out.iterdir()} <= {"a.log", "b.log"}
    for p in out.iterdir():
        assert stat.S_IMODE(p.stat().st_mode) == 0o600


def test_the_ring_never_grows_past_two_files_of_the_size(tmp_path):
    root, out = tmp_path / "root", tmp_path / "bb"
    fake_machine(root)
    size = 3000
    run(root, out, "--count", "60", BLACKBOX_SIZE=size)
    files = sorted(out.iterdir())
    assert [p.name for p in files] == ["a.log", "b.log"]
    longest = max(len(l) + 1 for p in files for l in lines(p))
    for p in files:
        assert p.stat().st_size < size + longest
    kept = [l for p in files for l in lines(p)]
    assert len(kept) < 60                 # the old lines are gone: it is a ring, not a log
    assert any(" boot" not in l for l in kept)


def test_the_next_start_writes_the_last_second_of_the_run_before(tmp_path):
    root, out = tmp_path / "root", tmp_path / "bb"
    fake_machine(root)
    run(root, out, "--count", "3")
    before = max(float(l.split()[0].split("=")[1]) for p in out.iterdir() for l in lines(p) if " boot" not in l and " stop" not in l)
    run(root, out, "--count", "1")
    boots = [l for p in out.iterdir() for l in lines(p) if " boot" in l]
    second = sorted(boots, key=lambda l: float(l.split()[0].split("=")[1]))[-1]
    assert f"prev_last_t={before:.3f}" in second
    assert re.search(r"prev_last_lt=\d\d:\d\d:\d\d", second)
    # the first start has nothing before it
    first = sorted(boots, key=lambda l: float(l.split()[0].split("=")[1]))[0]
    assert "prev_last_t=none" in first


def test_once_writes_one_line_and_stops(tmp_path):
    root, out = tmp_path / "root", tmp_path / "bb"
    fake_machine(root)
    run(root, out, "--once")
    rec = [l for p in out.iterdir() for l in lines(p) if " boot" not in l]
    assert len(rec) == 1


def test_a_half_line_after_a_cut_is_not_a_stamp_and_does_not_stop_the_recorder(tmp_path):
    root, out = tmp_path / "root", tmp_path / "bb"
    fake_machine(root)
    out.mkdir()
    (out / "a.log").write_text("t=1798247300.000 lt=20:08:20 platform_profile=perf\nt=17982473")     # cut in the middle of a line
    run(root, out, "--count", "1")
    boot = [l for l in lines(out / "a.log") if " boot" in l][-1]
    assert "prev_last_t=none" in boot and "prev_last_lt=none" in boot
    assert any(" boot" not in l and l.startswith("t=") and "platform_profile=performance" in l for l in lines(out / "a.log"))


def test_an_empty_or_unreadable_file_of_the_ring_is_a_file_with_nothing_before(tmp_path):
    root, out = tmp_path / "root", tmp_path / "bb"
    fake_machine(root)
    out.mkdir()
    (out / "a.log").write_text("")
    (out / "b.log").write_text("\n\n")
    run(root, out, "--count", "1")
    assert any("prev_last_t=none" in l for p in out.iterdir() for l in lines(p))


def test_a_value_that_does_not_parse_is_left_out_and_the_line_is_still_written(tmp_path):
    root, out = tmp_path / "root", tmp_path / "bb"
    fake_machine(root)
    put(root, "sys/devices/system/cpu/cpu0/cpufreq/scaling_cur_freq", "<unknown>")
    put(root, "proc/meminfo", "garbage with no MemAvailable at all")
    run(root, out, "--count", "1")
    rec = [l for p in out.iterdir() for l in lines(p) if " boot" not in l]
    v = kv(rec[0])
    assert v["cpu.khz.max"] == "1000000"          # only the cpu whose value is a number
    assert "memavail_kb" not in v
    assert v["h5.k10temp.Tctl"] == "74000"        # the rest of the line is there
