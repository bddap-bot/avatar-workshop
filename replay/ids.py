"""The material index each pixel of an id render (`replay/draw.gd`'s `slot`) names, -1 where none."""
import numpy as np


def ids(img):
    """`img` an RGB image of 0-255 values."""
    r, g, b = [img[..., k].astype(int) for k in range(3)]
    ok = np.abs(b - 200) <= 6
    i = np.round((r - 8) / 16).astype(int) + 16 * np.round((g - 8) / 16).astype(int)
    return np.where(ok, i, -1)
