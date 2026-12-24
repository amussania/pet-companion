"""Tests for puppet_layers.py. Dev-time only, not run in CI: python tools/test_puppet_layers.py (needs Pillow)."""
from __future__ import annotations

import json
import tempfile
import unittest
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw

import puppet_layers

BOXES = {
    "faces": "left",
    "layers": [
        {"part": "head", "box": [20, 20, 200, 160], "pivot": [120, 150], "z": 3, "overlap": 30},
        {"part": "tail", "box": [250, 90, 300, 180], "pivot": [255, 170], "z": 0, "overlap": 20},
        {"part": "legs", "box": [50, 240, 110, 320], "pivot": [80, 245], "z": 2, "overlap": 20},
        {"part": "eyelids", "box": [60, 60, 90, 80], "z": 4},
    ],
}


def sprite() -> Image.Image:
    """A simple animal on a transparent canvas, with empty space around it."""
    image = Image.new("RGBA", (340, 360), (0, 0, 0, 0))
    draw = ImageDraw.Draw(image)
    draw.rectangle((60, 120, 270, 280), fill=(200, 150, 90, 255))
    draw.rectangle((20, 20, 199, 159), fill=(220, 180, 120, 255))
    draw.rectangle((250, 90, 299, 179), fill=(150, 90, 50, 255))
    draw.rectangle((60, 240, 100, 319), fill=(90, 60, 40, 255))
    draw.ellipse((65, 62, 85, 78), fill=(20, 10, 10, 255))
    return image


def rebuilt(folder: Path, manifest: dict, skip: str) -> Image.Image:
    canvas = Image.new("RGBA", (manifest["width"], manifest["height"]), (0, 0, 0, 0))
    for layer in sorted(manifest["layers"], key=lambda each: each["z"]):
        if layer["part"] != skip:
            with Image.open(folder / layer["file"]) as picture:
                canvas.alpha_composite(picture.convert("RGBA"), (layer["x"], layer["y"]))
    return canvas


class PuppetLayersTest(unittest.TestCase):
    def setUp(self) -> None:
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.out = Path(self.temp.name) / "dog_medium"

    def cut(self, boxes: dict, side: int = 512) -> dict:
        puppet_layers.cut(sprite(), boxes, self.out, side)
        return json.loads((self.out / "manifest.json").read_text("utf-8"))

    def test_layers_put_back_together_are_the_sprite(self) -> None:
        manifest = self.cut(BOXES)
        whole = sprite()
        whole = whole.crop(whole.getbbox())
        self.assertEqual((manifest["width"], manifest["height"]), whole.size)
        off = ImageChops.difference(rebuilt(self.out, manifest, "eyelids"), whole)
        self.assertLessEqual(max(high for _, high in off.getextrema()), 2)

    def test_a_moved_part_leaves_no_copy_behind(self) -> None:
        manifest = self.cut(BOXES)
        body = next(each for each in manifest["layers"] if each["part"] == "body")
        with Image.open(self.out / body["file"]) as picture:
            # The far corner of the head, and the tip of the tail.
            for x, y in ((25, 25), (295, 95)):
                spot = (x - 20 - body["x"], y - 20 - body["y"])
                inside = 0 <= spot[0] < picture.width and 0 <= spot[1] < picture.height
                self.assertTrue(not inside or picture.getpixel(spot)[3] == 0)

    def test_eyelids_cover_the_eye_in_the_colour_around_it(self) -> None:
        manifest = self.cut(BOXES)
        lids = next(each for each in manifest["layers"] if each["part"] == "eyelids")
        head = next(each for each in manifest["layers"] if each["part"] == "head")
        self.assertEqual((lids["pivot_x"], lids["pivot_y"]), (head["pivot_x"], head["pivot_y"]))
        shut = rebuilt(self.out, manifest, "none")
        red, green, blue, alpha = shut.getpixel((75 - 20, 66 - 20))
        self.assertEqual(alpha, 255)
        self.assertLess(abs(red - 220) + abs(green - 180) + abs(blue - 120), 30)

    def test_a_big_sprite_is_made_small_with_everything_on_the_canvas(self) -> None:
        manifest = self.cut(BOXES, side=128)
        self.assertLessEqual(max(manifest["width"], manifest["height"]), 128)
        for layer in manifest["layers"]:
            with Image.open(self.out / layer["file"]) as picture:
                self.assertEqual(picture.size, (layer["width"], layer["height"]))
            self.assertLessEqual(layer["x"] + layer["width"], manifest["width"])
            self.assertLessEqual(layer["y"] + layer["height"], manifest["height"])

    def test_boxes_that_make_no_sense_are_refused(self) -> None:
        head = BOXES["layers"][0]
        for layers in (
            [],
            [{**head, "part": "wing"}],
            [{**head, "part": "tail"}],
            [{**head, "box": [200, 20, 20, 160]}],
            [{**head, "box": [330, 1, 338, 5]}],
            [head, head],
        ):
            with self.assertRaises(puppet_layers.BadBoxes, msg=str(layers)):
                puppet_layers.cut(sprite(), {"faces": "left", "layers": layers}, self.out, 512)
        with self.assertRaises(puppet_layers.BadBoxes):
            puppet_layers.cut(sprite().convert("RGB"), BOXES, self.out, 512)


if __name__ == "__main__":
    unittest.main()
