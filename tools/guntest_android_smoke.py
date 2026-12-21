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
    for _ in range(135):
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


def check_turn(viewport, cursor):
    left, top, scale = map(float, viewport)
    x, y = round(left + 260 * scale), round(top + 95 * scale)
    dx = round(66 * scale)
    adb("shell", "input", "swipe", str(x), str(y), str(x + dx), str(y), "500")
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
tap(80, 125, settings)
_, cursor = wait_log(LOG + " bodycam false", cursor)
tap(180, 202, settings)
quick, cursor = on_panel("Drill", cursor)
cursor = check_turn(quick, cursor)
screen("02a-bodycam-off")
tap(384, 199, quick)
settings, cursor = on_panel("Settings", cursor)
tap(80, 125, settings)
_, cursor = wait_log(LOG + " bodycam true", cursor)
tap(60, 202, settings)
terminal, cursor = on_panel("Terminal", cursor)

# Exercise the actual tug terminal, gun purchase, and all three distress signals.
tap(105, 150, terminal)
dock, cursor = on_panel("Dock", cursor)
time.sleep(0.5)
screen("01-dock")
tap(50, 96, dock)
guide, cursor = on_panel(r"Bridge\(Induction\)", cursor)
screen("01-guide")
tap(45, 210, guide)
dock, cursor = on_panel("Dock", cursor)
tap(50, 64, dock)
cargo, cursor = on_panel(r"Bridge\(Cargo\(0\)\)", cursor)
screen("01-freight")
tap(245, 165, cargo)
quote, cursor = on_panel(r"Bridge\(Ship\(", cursor)
screen("01-air-quote")
tap(45, 210, quote)
cargo, cursor = on_panel(r"Bridge\(Cargo\(0\)\)", cursor)
tap(50, 210, cargo)
dock, cursor = on_panel("Dock", cursor)
tap(410, 74, dock)
market, cursor = on_panel("Exchange", cursor)
screen("01-market")
tap(405, 20, market)
time.sleep(0.55)
screen("01-calls")
tap(40, 21, market)
dock, cursor = on_panel("Dock", cursor)
tap(400, 104, dock)
scale, cursor = on_panel(r"Bridge\(Appraisal\)", cursor)
screen("01-prices")
tap(48, 206, scale)
dock, cursor = on_panel("Dock", cursor)
tap(400, 138, dock)
home, cursor = on_panel(r"Bridge\(Home\)", cursor)
screen("01-bridge")
tap(270, 110, home)
walk, cursor = on_panel("Walk", cursor)
time.sleep(0.5)
screen("01-pt6")
tap(401, 94, walk)
helm, cursor = on_panel("Helm", cursor)
screen("01-helm")
tap(112, 80, helm)
space, cursor = on_panel("Orbit", cursor)
time.sleep(0.45)
screen("01-orbit")
# This key starts approach and becomes the probe launch key at the ferry.
# On slow SwiftShader builds, wait for simulation time rather than wall time.
for _ in range(100):
    tap(154, 54, space)
    time.sleep(0.55)
    log = adb("logcat", "-d", "-s", "CompanyProperty:V").decode(errors="replace")
    if LOG + " ship Freezer" in log:
        break
else:
    raise AssertionError("no presented crawler frame at the ferry")
screen("01-freezer")
tap(45, 20, space)
recall, cursor = on_panel("Recall", cursor)
tap(309, 187, recall)
dock, cursor = on_panel("Dock", cursor)
tap(400, 185, dock)
walk, cursor = on_panel("Walk", cursor)
tap(405, 183, walk)
orders, cursor = on_panel(r"Bridge\(Handover\)", cursor)
tap(50, 205, orders)
walk, cursor = on_panel("Walk", cursor)
tap(45, 24, walk)
dock, cursor = on_panel("Dock", cursor)
tap(400, 138, dock)
home, cursor = on_panel(r"Bridge\(Home\)", cursor)
for name, weapon in [("NOON", "PM"), ("FERRY", "PM"), ("TANKER", "PM"), ("RELAY", "VK8"), ("VAULT", "PM"), ("VEIN-12", "PM"), ("RED PIT", "PM")]:
    if name == "NOON":
        tap(65, 155, home)
        handover, cursor = on_panel(r"Bridge\(Handover\)", cursor)
        tap(280, 210, handover)
    else:
        if name == "RELAY":
            tap(285, 155, home)
            guns, cursor = on_panel(r"Bridge\(Guns\)", cursor)
            tap(260, 216, guns)
            registry, cursor = on_panel(r"Bridge\(Registry\)", cursor)
            screen("01-register")
            tap(98, 58, registry)
            contract, cursor = on_panel(r"Bridge\(Contract\(Permit\)\)", cursor)
            screen("01-permit")
            tap(55, 210, contract)
            registry, cursor = on_panel(r"Bridge\(Registry\)", cursor)
            tap(140, 213, registry)
            guns, cursor = on_panel(r"Bridge\(Guns\)", cursor)
            tap(130, 175, guns)
            screen("01-guns")
            tap(80, 215, guns)
            home, cursor = on_panel(r"Bridge\(Home\)", cursor)
        tap(170, 155, home)
        scan, cursor = on_panel(r"Bridge\(Scan\)", cursor)
        screen("01-scan")
        tap(255 if name in ("VEIN-12", "RED PIT") else 120, {"VEIN-12": 60, "RED PIT": 96, "FERRY": 60, "TANKER": 96, "RELAY": 130, "VAULT": 166}[name], scan)
    order, cursor = on_panel(r"Bridge\(Order", cursor)
    tap(280, 210, order)
    _, cursor = wait_log(LOG + " site " + name + " weapon " + weapon, cursor)
    shift, cursor = on_panel("Drill", cursor)
    time.sleep(0.25)
    screen("eva-" + name)
    # First-visit service collars, counting from the middle transponder.
    cycles = {"NOON": 1, "FERRY": 2, "TANKER": 1, "RELAY": 0, "VAULT": 1, "VEIN-12": 2, "RED PIT": 1}
    if name == "NOON":
        tap(430, 100, shift)
        _, cursor = wait_log(LOG + " at hatch false", cursor)
        tap(430, 25, shift)
        screen("eva-rupture")
    if name == "FERRY":
        tap(238, 190, shift)  # Toggle from pressure collars to service racks.
        tap(430, 60, shift)
        tap(430, 100, shift)
        _, cursor = wait_log(LOG + " at rack true", cursor)
        screen("rack-ice")
        # Hold CUT through real touch events. Software GLES can take many
        # wall-clock frames to simulate the 1.6 s of cutting.
        pos = physical(430, 186, shift)
        for _ in range(4):
            adb("shell", "input", "swipe", *pos, *pos, "3800")
            logs = adb("logcat", "-d", "-s", "CompanyProperty:V").decode(errors="replace")
            if LOG + " stripped 2" in logs:
                break
        _, cursor = wait_log(LOG + " stripped 2", cursor)
        screen("rack-empty")
        tap(238, 190, shift)
    for _ in range(cycles[name]):
        tap(430, 60, shift)
    tap(430, 100, shift)
    _, cursor = wait_log(LOG + " at hatch true", cursor)
    screen("hatch-" + name)
    tap(430, 186, shift)
    _, cursor = wait_log(LOG + " pressurised", cursor)
    shift, cursor = on_panel("Drill", cursor)
    screen("site-" + name)
    if name == "RELAY":
        tap(436, 31, shift)
        _, cursor = wait_log(LOG + " shot", cursor)
        screen("site-relay-vk8")
    if name == "NOON":
        tap(436, 31, shift)
        _, cursor = wait_log(LOG + " pm 7 24", cursor)
        screen("site-noon-pm")
    tap(387, 52, shift)
    _, cursor = wait_log(LOG + r" ship Exterior", cursor)
    shift, cursor = on_panel("Drill", cursor)
    if name == "NOON":
        screen("eva-return")
    tap(430, 100, shift)
    _, cursor = wait_log(LOG + " at hatch true", cursor)
    tap(430, 186, shift)
    dock, cursor = on_panel("Dock", cursor)
    tap(400, 138, dock)
    home, cursor = on_panel(r"Bridge\(Home\)", cursor)
tap(55, 210, home)
dock, cursor = on_panel("Dock", cursor)
tap(45, 24, dock)
terminal, cursor = on_panel("Terminal", cursor)
screen("01e-payroll")
tap(285, 150, terminal)
settings, cursor = on_panel("Settings", cursor)
tap(285, 203, settings)
briefing, cursor = on_panel("Briefing", cursor)
tap(145, 152, briefing)
radio, cursor = on_panel(r"Radio\(Incoming\)", cursor)
screen("01a-radio")
for page in ["Soup", "Knock", "Private"]:
    tap(170, 170, radio)
    radio, cursor = on_panel(r"Radio\(" + page + r"\)", cursor)
screen("01b-private")
tap(170, 170, radio)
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
tap(47, 33, arena)
_, cursor = wait_log(LOG + " shouldered", cursor)
time.sleep(0.3)
screen("03-aim-and-light")
adb("shell", "input", "swipe", *physical(300, 74, arena), *physical(347, 74, arena), "200")
_, cursor = wait_log(LOG + " look", cursor)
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
