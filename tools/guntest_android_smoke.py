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
        hit = re.search(pattern, logs[start:])
        if hit:
            groups = hit.groups()
            return (groups if len(groups) != 1 else groups[0], start + hit.end())
        time.sleep(0.35)
    raise AssertionError(f"no {pattern!r} in device log: {logs[-1500:]}")


def screen(name):
    # Surface dimensions and the captured compositor can briefly disagree
    # after the activity requests landscape. Still require a landscape PNG.
    dimensions = None
    for _ in range(30):
        data = adb("exec-out", "screencap", "-p")
        if data.startswith(b"\x89PNG\r\n\x1a\n") and len(data) >= 24:
            dimensions = struct.unpack(">II", data[16:24])
            if dimensions[0] > dimensions[1]:
                (OUT / f"{name}.png").write_bytes(data)
                return
        time.sleep(0.25)
    raise AssertionError(f"no landscape framebuffer for {name}: {dimensions}")


def physical(local_x, local_y, viewport):
    left, top, scale = map(float, viewport)
    return str(round(left + local_x * scale)), str(round(top + local_y * scale))


def tap(local_x, local_y, viewport):
    adb("shell", "input", "tap", *physical(local_x, local_y, viewport))


view_pat = LOG + r" viewport (-?[.0-9]+) (-?[.0-9]+) ([.0-9]+)"


def on_panel(panel, start=0):
    return wait_log(view_pat + " " + panel, start)


wait_log("Company: OpenGL ES 3 active")
terminal, cursor = on_panel("Terminal")
screen("01-terminal")
tap(285, 150, terminal)
settings, cursor = on_panel("Settings", cursor)
screen("01-settings")
tap(80, 65, settings)  # mute effects in this QA run
tap(80, 125, settings)
_, cursor = wait_log(LOG + " bodycam false", cursor)
adb("shell", "input", "keyevent", "4")
terminal, cursor = on_panel("Terminal", cursor)
tap(105, 150, terminal)
quick, cursor = on_panel("Drill", cursor)
time.sleep(1)  # Let the first live GLES frame replace the terminal frame.
screen("02a-bodycam-off")
tap(384, 199, quick)
terminal, cursor = on_panel("Terminal", cursor)
tap(285, 150, terminal)
settings, cursor = on_panel("Settings", cursor)
tap(80, 125, settings)
_, cursor = wait_log(LOG + " bodycam true", cursor)
adb("shell", "input", "keyevent", "4")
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
tap(387, 22, arena)
_, cursor = wait_log(LOG + " reload", cursor)
tap(446, 84, arena)
_, cursor = wait_log(LOG + " light true", cursor)
tap(374, 117, arena)
_, cursor = wait_log(LOG + " ads true", cursor)
time.sleep(0.5)
screen("03-aim-and-light")
adb("shell", "input", "swipe", *physical(265, 94, arena), *physical(325, 94, arena), "500")
_, cursor = wait_log(LOG + " look", cursor)
tap(240, 201, arena)
_, cursor = wait_log(r"Company screenshot saved: Pictures/Company/[^\s]+", cursor)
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
