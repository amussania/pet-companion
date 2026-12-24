"""Cut a transparent full-body sprite into prototype puppet layers.

Dev-time only: it needs Pillow (MIT-CMU licence), and neither this script nor Pillow ships in the app.

    python tools/puppet_layers.py <sprite.png> <boxes.json> <out folder> [--side 512]

The out folder is usually apps/android/app/src/debug/assets/puppet/<template_id>, for test builds only.

boxes.json, in pixels of the sprite as it opens in an image viewer:

    {"faces": "left", "layers": [
      {"part": "head", "box": [left, top, right, bottom], "pivot": [x, y], "z": 3, "overlap": 60},
      {"part": "eyelids", "box": [left, top, right, bottom], "z": 4}
    ]}

- Parts are tail, head, legs and eyelids. "head" is needed; "legs" and "eyelids" may come more than once.
  Everything not in a box is the body, drawn at "body_z" (1 unless given).
- A box takes what earlier boxes left. The pivot is the joint: the neck, the hip, the root of the tail.
- "overlap" is how far the body goes on under the part from the side of the box nearest the pivot. The
  part fades out over the same strip, so the cut is hidden at rest and soft when the part moves.
- An eyelid is drawn, not cut: an oval in the colour just around the box, with a dark lash line.

QC-NOTE: these layers are NOT final art. A box cannot follow fur, so edges and joints will show when parts
move. They are for trying the movements before an artist's layers exist.
"""
from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageStat

PARTS = ("tail", "head", "legs", "eyelids")
MANY = ("legs", "eyelids")
LASH = (70, 45, 35, 255)


class BadBoxes(ValueError):
    """The sprite or the boxes cannot be used."""


def check(sprite: Image.Image, boxes: dict) -> None:
    """Refuses anything the app would refuse, with a reason."""
    if sprite.mode != "RGBA" or sprite.getchannel("A").getextrema()[0] != 0:
        raise BadBoxes("the sprite needs a transparent background")
    if boxes.get("faces") not in ("left", "right"):
        raise BadBoxes('"faces" must be left or right')
    layers = boxes.get("layers", [])
    names = [layer.get("part") for layer in layers]
    for name in names:
        if name not in PARTS:
            raise BadBoxes(f"unknown part: {name}")
        if name not in MANY and names.count(name) > 1:
            raise BadBoxes(f"only one {name} is allowed")
    if "head" not in names:
        raise BadBoxes("a head is needed")
    for layer in layers:
        left, top, right, bottom = layer["box"]
        if not (0 <= left < right <= sprite.width and 0 <= top < bottom <= sprite.height):
            raise BadBoxes(f"box outside the sprite: {layer['box']}")
        if layer["part"] != "eyelids" and "pivot" not in layer:
            raise BadBoxes(f"{layer['part']} needs a pivot")


def joint_fade(size: tuple[int, int], box: list[int], pivot: list[int], overlap: int) -> Image.Image:
    """Opaque inside the box, fading to nothing along the side nearest the pivot."""
    left, top, right, bottom = box
    fade = Image.new("L", size, 0)
    draw = ImageDraw.Draw(fade)
    draw.rectangle((left, top, right - 1, bottom - 1), fill=255)
    gaps = {
        "left": abs(pivot[0] - left),
        "right": abs(right - pivot[0]),
        "top": abs(pivot[1] - top),
        "bottom": abs(bottom - pivot[1]),
    }
    side = min(gaps, key=gaps.get)
    for step in range(overlap):
        shade = round(255 * step / overlap)
        if side == "left":
            draw.line((left + step, top, left + step, bottom - 1), fill=shade)
        elif side == "right":
            draw.line((right - 1 - step, top, right - 1 - step, bottom - 1), fill=shade)
        elif side == "top":
            draw.line((left, top + step, right - 1, top + step), fill=shade)
        else:
            draw.line((left, bottom - 1 - step, right - 1, bottom - 1 - step), fill=shade)
    return fade


def eyelid(sprite: Image.Image, box: list[int]) -> Image.Image:
    """A closed eye over the box, in the colour of the fur just around it."""
    left, top, right, bottom = box
    edge = max(2, (right - left) // 6)
    ring = Image.new("L", sprite.size, 0)
    draw = ImageDraw.Draw(ring)
    draw.ellipse((left - edge, top - edge, right - 1 + edge, bottom - 1 + edge), fill=255)
    draw.ellipse((left, top, right - 1, bottom - 1), fill=0)
    solid = sprite.getchannel("A").point(lambda alpha: 255 if alpha > 250 else 0)
    ring = ImageChops.multiply(ring, solid)
    if ring.getbbox() is None:
        raise BadBoxes(f"no fur around the eye at {box}")
    fur = tuple(round(value) for value in ImageStat.Stat(sprite.convert("RGB"), ring).median)
    lid = Image.new("RGBA", sprite.size, (*fur, 0))
    draw = ImageDraw.Draw(lid)
    draw.ellipse((left, top, right - 1, bottom - 1), fill=(*fur, 255))
    lash = max(1, (bottom - top) // 10)
    draw.arc((left + edge, top, right - 1 - edge, bottom - 1 - edge), 20, 160, fill=LASH, width=lash)
    return lid


def with_alpha(picture: Image.Image, alpha: Image.Image) -> Image.Image:
    """The picture with this transparency."""
    out = picture.copy()
    out.putalpha(alpha)
    return out


def shrunk(sprite: Image.Image, boxes: dict, side: int) -> tuple[Image.Image, dict]:
    """Trims the empty space, so the feet stand on the bottom edge, and makes the longest side `side`."""
    trim = sprite.getchannel("A").point(lambda alpha: 255 if alpha > 8 else 0).getbbox()
    sprite = sprite.crop(trim)
    scale = min(1.0, side / max(sprite.size))
    size = (max(1, round(sprite.width * scale)), max(1, round(sprite.height * scale)))

    def spot(x: float, y: float) -> list[int]:
        return [
            min(max(round((x - trim[0]) * scale), 0), size[0]),
            min(max(round((y - trim[1]) * scale), 0), size[1]),
        ]

    layers = []
    for layer in boxes["layers"]:
        left, top, right, bottom = layer["box"]
        moved = dict(layer, box=spot(left, top) + spot(right, bottom))
        moved["overlap"] = max(0, round(layer.get("overlap", 0) * scale))
        if "pivot" in layer:
            moved["pivot"] = spot(*layer["pivot"])
        if moved["box"][0] >= moved["box"][2] or moved["box"][1] >= moved["box"][3]:
            raise BadBoxes(f"box holds nothing of the pet: {layer['box']}")
        layers.append(moved)
    if scale < 1.0:
        # Colour is weighted by alpha while resizing, so no dark rim appears around the fur.
        sprite = sprite.convert("RGBa").resize(size, Image.Resampling.LANCZOS).convert("RGBA")
    return sprite, dict(boxes, layers=layers)


def cut(sprite: Image.Image, boxes: dict, out: Path, side: int) -> None:
    """Writes the layers and their manifest into `out`."""
    check(sprite, boxes)
    sprite, boxes = shrunk(sprite, boxes, side)
    left_over = sprite.getchannel("A")
    body = left_over
    neck = next(layer["pivot"] for layer in boxes["layers"] if layer["part"] == "head")
    pictures = []
    for layer in boxes["layers"]:
        if layer["part"] == "eyelids":
            pictures.append((layer, eyelid(sprite, layer["box"]), neck))
            continue
        overlap = min(layer["overlap"], layer["box"][2] - layer["box"][0], layer["box"][3] - layer["box"][1])
        fade = joint_fade(sprite.size, layer["box"], layer["pivot"], overlap)
        pictures.append((layer, with_alpha(sprite, ImageChops.multiply(left_over, fade)), layer["pivot"]))
        # Under the fading strip the body stays whole; the rest of the box belongs to the part alone.
        taken = fade.point(lambda shade: 0 if shade == 255 else 255)
        body = ImageChops.darker(body, taken)
        hole = Image.new("L", sprite.size, 255)
        ImageDraw.Draw(hole).rectangle((*layer["box"][:2], layer["box"][2] - 1, layer["box"][3] - 1), fill=0)
        left_over = ImageChops.darker(left_over, hole)
    whole = {"part": "body", "z": boxes.get("body_z", 1)}
    pictures.append((whole, with_alpha(sprite, body), [sprite.width // 2, sprite.height]))

    # Everything is worked out before the first file is written.
    entries = []
    counts: dict[str, int] = {}
    for layer, picture, pivot in pictures:
        part = layer["part"]
        area = picture.getchannel("A").getbbox()
        if area is None:
            raise BadBoxes(f"nothing of the pet is left for {part}")
        counts[part] = counts.get(part, 0) + 1
        name = f"{part}_{counts[part]}.png" if part in MANY else f"{part}.png"
        entry = {
            "part": part,
            "file": name,
            "x": area[0],
            "y": area[1],
            "width": area[2] - area[0],
            "height": area[3] - area[1],
            "pivot_x": pivot[0],
            "pivot_y": pivot[1],
            "z": layer["z"],
        }
        entries.append((entry, picture.crop(area)))
    out.mkdir(parents=True, exist_ok=True)
    for entry, picture in entries:
        picture.save(out / entry["file"], optimize=True)
    manifest = {
        "version": 1,
        "faces": boxes["faces"],
        "width": sprite.width,
        "height": sprite.height,
        "layers": [entry for entry, _ in entries],
    }
    (out / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n", "utf-8", newline="\n")


def main() -> int:
    """Reads the command line."""
    parser = argparse.ArgumentParser(description="Cut a transparent sprite into prototype puppet layers.")
    parser.add_argument("sprite", type=Path)
    parser.add_argument("boxes", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("--side", type=int, default=512, help="longest side of the drawing, 64 to 1024")
    args = parser.parse_args()
    if not 64 <= args.side <= 1024:
        parser.error("--side must be from 64 to 1024")
    try:
        with Image.open(args.sprite) as picture:
            picture.load()
            cut(picture, json.loads(args.boxes.read_text("utf-8")), args.out, args.side)
    except (OSError, KeyError, TypeError, ValueError) as error:
        print(f"puppet_layers: {type(error).__name__}: {error}", file=sys.stderr)
        return 1
    print(f"wrote prototype layers, not final art: {args.out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
