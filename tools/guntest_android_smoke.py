"""Exercise real Android NativeActivity touch routing (device-smoke feature)."""
import pathlib
import re
import struct
import subprocess
import time

OUT = pathlib.Path("smoke")
OUT.mkdir(exist_ok=True)
LOG = "COMPANY_SMOKE"


def adb(*args):
    return subprocess.check_output(["adb", *args], timeout=20)


def wait_log(pattern, start=0):
    for _ in range(60):
        logs = adb("logcat", "-d", "-s", "CompanyProperty:V", "RustStdoutStderr:V", "AndroidRuntime:E").decode(errors="replace")
        hits = re.findall(pattern, logs[start:])
        if hits:
            return (hits[-1], len(logs))
        time.sleep(0.35)
    raise AssertionError(f"no {pattern!r} in device log: {logs[-1500:]}")


def screen(name):
    # On a cold boot SurfaceFlinger may still present the portrait boot
    # surface when NativeActivity reports its first landscape viewport.
    deadline = time.monotonic() + 12
    while True:
        data = adb("exec-out", "screencap", "-p")
        assert data.startswith(b"\x89PNG\r\n\x1a\n"), "no Android framebuffer"
        width, height = struct.unpack(">II", data[16:24])
        if width > height or time.monotonic() >= deadline:
            (OUT / f"{name}.png").write_bytes(data)
            assert width > height, (width, height)
            return
        time.sleep(0.25)


def tap(local_x, local_y, viewport):
    left, top, scale = map(float, viewport)
    x, y = round(left + local_x * scale), round(top + local_y * scale)
    adb("shell", "input", "tap", str(x), str(y))


def check_turn(viewport, cursor):
    left, top, scale = map(float, viewport)
    x, y = round(left + 260 * scale), round(top + 95 * scale)
    dx = round(66 * scale)
    adb("shell", "input", "swipe", str(x), str(y), str(x + dx), str(y), "300")
    # The quick drill starts at yaw 0, sensitivity 100%, with ADS off.
    # A physical drag must reach the same angle even on a slow emulator.
    for _ in range(50):
        angle, cursor = wait_log(LOG + r" yaw ([0-9.]+)", cursor)
        if abs(float(angle) - dx * 0.004) < 0.006:
            return cursor
    raise AssertionError(f"turn {angle}, expected {dx * 0.004}")


view_pat = LOG + r" viewport (-?[.0-9]+) (-?[.0-9]+) ([.0-9]+)"


def on_panel(panel, start=0):
    return wait_log(view_pat + " " + panel, start)


wait_log("Company: OpenGL ES 3 active")
on_panel("Terminal")
screen("01-terminal")
terminal, cursor = on_panel("Terminal")
tap(285, 150, terminal)
settings, cursor = on_panel("Settings", cursor)
screen("01-settings")
tap(80, 65, settings)  # mute effects in this QA run
tap(60, 202, settings)  # use the on-screen Back control on gesture-navigation devices
terminal, cursor = on_panel("Terminal", cursor)
tap(105, 150, terminal)
quick, cursor = on_panel("Drill", cursor)
cursor = check_turn(quick, cursor)
tap(384, 199, quick)
terminal, cursor = on_panel("Terminal", cursor)
tap(180, 203, terminal)
briefing, cursor = on_panel("Briefing", cursor)
tap(236, 203, briefing)
suit, cursor = on_panel("Suit", cursor)
tap(239, 200, suit)
arena, cursor = on_panel("Drill", cursor)
screen("02-guntest")
tap(436, 31, arena)
_, cursor = wait_log(LOG + " shot", cursor)
tap(446, 84, arena)
_, cursor = wait_log(LOG + " light true", cursor)
tap(374, 117, arena)
_, cursor = wait_log(LOG + " shouldered", cursor)
time.sleep(0.3)
screen("03-aim-and-light")
tap(240, 201, arena)
_, cursor = wait_log(r"Company screenshot saved: Pictures/Company/[^\s]+", cursor)
tap(387, 22, arena)
_, cursor = wait_log(LOG + " reload", cursor)
tap(125, 199, arena)
_, cursor = wait_log(LOG + " med true", cursor)
screen("04-triage")
tap(429, 30, arena)
_, cursor = wait_log(LOG + " med false", cursor)
tap(384, 199, arena)
suit, cursor = on_panel("Suit", cursor)
tap(239, 200, suit)
arena, cursor = on_panel("Drill", cursor)
tap(436, 31, arena)
wait_log(LOG + " shot", cursor)
screen("05-reentered")
