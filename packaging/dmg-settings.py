# Loaded by dmgbuild. Icon centers are measured from Finder's top left.
import os

stage = defines["stage"]
format = "UDZO"
files = [os.path.join(stage, name) for name in
         ("ZoomBagel.app", "Read Me.txt", ".zoombagel-installer")]
symlinks = {"Applications": "/Applications"}
background = os.path.join(stage, "install.png")
window_rect = ((180, 140), (660, 452))
icon_size = 100
text_size = 14
icon_locations = {
    "ZoomBagel.app": (148, 187),
    "Applications": (512, 187),
    "Read Me.txt": (330, 352),
}
