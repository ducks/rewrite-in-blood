"""Capture a fresh reference run and render its compact terminal transcript."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

from PIL import Image, ImageDraw, ImageFont

font = ImageFont.truetype(os.environ.get("MONO_FONT", "NotoSansMono-Regular.ttf"), 21)
ink, mint, amber, muted = "#eef0f4", "#81e8b3", "#ffb07c", "#98acbf"
lines = []
frames = []
delays = []
events = []
start = time.monotonic()


def show(color, text, delay=900):
    print(text, flush=True)
    events.append([round(time.monotonic()-start, 3), "o", text+"\r\n"])
    lines.append((color, text))
    img = Image.new("RGB", (1140, 550), "#111923")
    draw = ImageDraw.Draw(img)
    draw.rectangle((0, 0, 1140, 62), fill="#1b2938")
    draw.text((28, 15), "rewrite-in-blood   /   Order Desk", font=font, fill=ink)
    draw.text((1112, 15), "Python → Blood", anchor="ra", font=font, fill=mint)
    for i, (fg, line) in enumerate(lines):
        draw.text((28, 84+i*36), line, font=font, fill=fg)
    frames.append(img)
    delays.append(delay)


def run(*args, expected=0):
    show(ink, "$ rewrite-in-blood "+" ".join(args)+" --json")
    result = subprocess.run([exe, *args, "--json"], capture_output=True, timeout=240)
    if result.returncode != expected:
        raise RuntimeError(result.stderr)
    return json.loads(result.stderr if expected else result.stdout)["data"]


exe = Path(sys.argv[1]).resolve(strict=True)
output = Path.cwd() / "docs"
with tempfile.TemporaryDirectory() as temp:
    os.chdir(temp)
    result = run("example", "run", "python-order", "--output", "desk")
    show(muted, "  "+result["mode"]+"   ·   replaying both builds")
    negative = run("verify", "desk", "--history", "negative", expected=4)
    failure = result["negative"]
    diff = failure["difference"]
    if failure["property"] not in negative["message"]:
        raise RuntimeError("Mismatch absent from recorded history")
    show(amber, f'  FAIL   {failure["property"]}   ·   {diff["field"]} byte {diff["byte"]}   ·   exit 4')
    for side in ("source", "target"):
        show(ink, "  "+side.ljust(8)+"  "+diff[side].strip().replace("\t"," × ").replace("\n","    "))
    show(muted, "  Repair in the reference run", 500)
    for label, path, color in [("−", "artifacts/history/negative.blood", amber),
                               ("+", "blood/main.blood", mint)]:
        code = (Path("desk")/path).read_text()
        key = next(line.split("{")[1].split("}")[0].strip() for line in code.splitlines()
                   if "a.count == b.count" in line)
        show(color, f"  {label} tie-break   {key}", 1300)
    summary = run("verify", "desk")["summary"]
    show(mint, f'  PASS   {summary["matched"]}/{summary["total"]} cases   ·   '+", ".join(summary["tested"]), 3500)
    frames[0].save(output/"order-desk.gif", save_all=True, append_images=frames[1:],
                   duration=delays, loop=0, optimize=True)
    header = dict(version=2, width=90, height=15, title="Order Desk · compact JSON replay")
    (output/"order-desk.cast").write_text("\n".join(map(json.dumps,[header,*events]))+"\n")
