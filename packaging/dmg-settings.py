# Loaded by dmgbuild. Icon centers are measured from Finder's top left.
import os
import subprocess

stage = defines["stage"]
guide = "Drag to install.txt"
format = "UDZO"
files = [
    os.path.join(stage, "ZoomBagel.app"),
    (os.path.join(stage, "Read Me.txt"), guide),
    os.path.join(stage, ".zoombagel-installer"),
]
symlinks = {"Applications": "/Applications"}
hide_extensions = [guide]
window_rect = ((180, 140), (620, 304))
icon_size = 100
text_size = 14
icon_locations = {
    "ZoomBagel.app": (116, 110),
    guide: (310, 110),
    "Applications": (504, 110),
}


def create_hook(mount_point, options):
    subprocess.run(["swift", "packaging/dmg-arrow.swift",
                    os.path.join(mount_point, guide)], check=True)
