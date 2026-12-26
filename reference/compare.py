#!/usr/bin/env python3
"""usage: compare.py REFERENCE_DIR RUNTIME_DIR [--split FRACTION] [--names]

Prints counts and scores; the tables it writes into RUNTIME_DIR name the avatar's chains and controls. With `--names` a failure prints its message.
With `--split` it also scores the rest overlap above and within the frame's bottom FRACTION of rows.
Where RUNTIME_DIR/id holds the runtime's material id renders and records (`replay/render.sh`), it also scores the image
error over each shader family's pixels, and at the settle render each material record's CIELAB difference from the
reference over its id pixels and how many of them lie over the reference's background, into
RUNTIME_DIR/compare-records.tsv."""
import collections
import csv
import functools
import json
import math
import re
import statistics
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

sys.dont_write_bytecode = True
from names import names
sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "replay"))
from ids import ids

CHANGED = 24 / 255
VISIBLE = 0.002
MATCH_IOU = 0.5
SAME_POSE = 0.02
NEARBY = 12
EFFECT = 0.0001


def rows(path):
    with open(path, newline="") as f:
        return [r for r in csv.reader(f, delimiter="\t", quoting=csv.QUOTE_NONE)]


def canonical(path):
    """A path with VRCFury's per-build object numbers (`[VF12]`) dropped, so an export and a recording of different builds
    name the same objects alike."""
    return re.sub(r"\[VF\d+\]", "[VF]", path)


def plain(path):
    """A menu path with whitespace trimmed and collapsed in each part; both sides pass through it, since a name may hold a `/`."""
    return "/".join(" ".join(name.split()) for name in path.split("/"))


def tips(path, window):
    """The tips in `window` by frame, read line by line: a long replay's tips run to gigabytes."""
    out = {}
    if not path.exists():
        return out
    with open(path, newline="") as f:
        for frame, tip, x, y, z in csv.reader(f, delimiter="\t", quoting=csv.QUOTE_NONE):
            if int(frame) in window:
                out.setdefault(canonical(tip), {})[int(frame)] = np.array([float(x), float(y), float(z)])
    return out


def image(path):
    if not path.exists():
        return None
    return np.asarray(Image.open(path).convert("RGB"), dtype=np.float32) / 255


def lab(rgb):
    """CIELAB (D65) of sRGB values in 0-1."""
    linear = np.where(rgb <= 0.04045, rgb / 12.92, ((rgb + 0.055) / 1.055) ** 2.4)
    xyz = linear @ np.array([[0.4124564, 0.3575761, 0.1804375], [0.2126729, 0.7151522, 0.0721750],
                             [0.0193339, 0.1191920, 0.9503041]]).T / np.array([0.95047, 1.0, 1.08883])
    f = np.where(xyz > 216 / 24389, np.cbrt(xyz), (24389 / 27 * xyz + 16) / 116)
    return np.stack([116 * f[..., 1] - 16, 500 * (f[..., 0] - f[..., 1]), 200 * (f[..., 1] - f[..., 2])], -1)


def colour_difference(ref, run, mask):
    """Over `mask`: the mean CIE76 distance, and the runtime's mean CIELAB lightness and chroma less the reference's."""
    a, b = lab(ref[mask].astype(np.float64)), lab(run[mask].astype(np.float64))
    return {"distance": float(np.linalg.norm(b - a, axis=1).mean()), "lightness": float((b[:, 0] - a[:, 0]).mean()),
            "chroma": float((np.hypot(b[:, 1], b[:, 2]) - np.hypot(a[:, 1], a[:, 2])).mean())}


def changed(a, b):
    return beyond(a, b, b)


def beyond(render, low, high):
    return np.maximum(low - render, render - high).max(axis=2) > CHANGED


def off_rest(steps):
    """Each step's parameters that are off their rest value: the one a reset step sets, or else the first one set."""
    ordered = sorted(steps.items())
    rest, now, out = {}, {}, {}
    for _, step in [s for s in ordered if s[1]["label"] == "reset"] + ordered:
        for name, value in step["set"]:
            rest.setdefault(name, value)
    for index, step in ordered:
        now.update(step["set"])
        out[index] = {n: v for n, v in now.items() if v != rest[n]}
    return out


def sway(base, earlier, later):
    """The lowest and highest colour each pixel holds as the figure sways, from `base` and the renders of its settings
    before and after it, each list the furthest from it first. A colour counts where a render further out is back at the
    base's: one that never comes back is a change some control left behind. A render that differs from `base` on more
    than SAME_POSE of the image shows another pose and is left out."""
    low, high = base, base
    for others in earlier, later:
        back = np.zeros(base.shape[:2], bool)
        for other in others:
            if other is None or other.shape != base.shape:
                continue
            away = changed(other, base)
            if away.mean() > SAME_POSE:
                continue
            low = np.where(back[..., None], np.minimum(low, other), low)
            high = np.where(back[..., None], np.maximum(high, other), high)
            back |= ~away
    return low, high


def neighbours(mask):
    """`mask` moved to each of the nine places a 3x3 square around a pixel holds."""
    p = np.pad(mask, 1, constant_values=False)
    h, w = mask.shape
    return [p[y:y + h, x:x + w] for y in range(3) for x in range(3)]


def erode(mask):
    return np.logical_and.reduce(neighbours(mask))


def dilate(mask):
    return np.logical_or.reduce(neighbours(mask))


def effect(render, low, high):
    """The fraction of `render` a control changed: what lies outside the range `sway` gives, less what is thinner than
    three pixels beside a place that sways, which is a swaying edge caught between the positions the range holds."""
    past = beyond(render, low, high)
    return float((past & (dilate(erode(past)) | ~dilate(changed(high, low)))).mean())


def silhouette(image, background):
    """Pixels that differ from the background, and the holes their silhouette encloses: a surface near the background's
    colour reads as uncovered by colour alone."""
    # floodfill leaves an image fromarray made unchanged; its copy takes the fill.
    outside = Image.fromarray(np.pad(~changed(image, np.asarray(background, dtype=np.float32)), 1, constant_values=True).astype(np.uint8) * 255).copy()
    ImageDraw.floodfill(outside, (0, 0), 128)
    return np.asarray(outside)[1:-1, 1:-1] != 128


def overlap(a, b):
    union = np.logical_or(a, b).sum()
    return float(np.logical_and(a, b).sum() / union) if union else None


def background(reference):
    return json.loads((reference / "camera.json").read_text())["background"]


def settle_render(reference, steps=None):
    """The name of the reference's render at its settle step."""
    steps = steps or {int(r[0]): {"label": r[4]} for r in rows(reference / "steps.tsv")}
    return next(r[0] for r in rows(reference / "renders.tsv") if steps[int(r[2])]["label"] == "settle")


def split_overlap(background, a, b, fraction):
    """Rest overlap of two renders above and within their bottom `fraction` of rows, each silhouette taken whole."""
    sa, sb = silhouette(a, background), silhouette(b, background)
    row = a.shape[0] - round(a.shape[0] * fraction)
    return {"row": row, "above": overlap(sa[:row], sb[:row]), "within": overlap(sa[row:], sb[row:])}


def families(reference, runtime, renders):
    """Mean image error over the pixels the runtime's id render gives to each material record's shader family, and their
    count, over every render."""
    id_dir = runtime / "id"
    if not (id_dir / "materials.json").exists():
        return None
    shaders = [r.get("shader", "unknown") for r in json.loads((id_dir / "materials.json").read_text())]
    error, count = collections.Counter(), collections.Counter()
    for name in renders.values():
        ref, run, id_ = image(reference / name), image(runtime / name), image(id_dir / name)
        if ref is None or run is None or id_ is None or not ref.shape == run.shape == id_.shape:
            continue
        material = ids(np.rint(id_ * 255))
        slot = (material >= 0) & (material < len(shaders))
        diff = np.abs(run - ref).mean(axis=2)
        for m in np.unique(material[slot]):
            mask = slot & (material == m)
            error[shaders[m]] += float(diff[mask].sum())
            count[shaders[m]] += int(mask.sum())
    return {f: {"image_error": error[f] / count[f], "pixels": count[f]} for f in sorted(count)}


def records(runtime, name, ref, run, ref_cover):
    """Each material record the runtime's id render of `name` gives a pixel: its index, shader family, pixels, how many
    of them lie where `ref_cover` (the reference's silhouette) is background, and `colour_difference` over them."""
    id_dir = runtime / "id"
    id_ = image(id_dir / name)
    if not (id_dir / "materials.json").exists() or id_ is None or id_.shape != ref.shape:
        return None
    shaders = [r.get("shader", "unknown") for r in json.loads((id_dir / "materials.json").read_text())]
    material = ids(np.rint(id_ * 255))
    out = []
    for m in np.unique(material[(material >= 0) & (material < len(shaders))]):
        mask = material == m
        out.append({"record": int(m), "shader": shaders[m], "pixels": int(mask.sum()),
                    "over_background": int((mask & ~ref_cover).sum()), **colour_difference(ref, run, mask)})
    return sorted(out, key=lambda r: -r["pixels"])


def main(reference, runtime, split=None):
    reference, runtime = Path(reference), Path(runtime)
    if not (reference / "menu.tsv").exists():
        sys.exit("the reference has no menu.tsv: record it with the current harness")
    steps = {int(r[0]): {"start": int(r[1]), "frames": int(r[2]), "control": r[3], "label": r[4],
                         "set": [s.rpartition("=")[::2] for s in ",".join(r[5:]).split(",") if s]} for r in rows(reference / "steps.tsv")}
    by_label = {s["label"]: s for s in steps.values()}
    window = range(by_label["motion"]["start"], by_label["settle"]["start"] + by_label["settle"]["frames"])

    lengths = {canonical(r[0]): float(r[1]) for r in rows(reference / "chains.tsv")[1:]}
    ref_tips, run_tips = tips(reference / "tips.tsv", window), tips(runtime / "tips.tsv", window)
    per_tip = {}
    for tip, length in lengths.items():
        ref = ref_tips.get(tip, {})
        frames = [f for f in window if f in ref]
        if not frames or length <= 0:
            continue
        run = run_tips.get(tip, {})
        rest = ref[frames[0]]
        covered = sum(f in run for f in frames)
        err = [np.linalg.norm((run[f] if f in run else rest) - ref[f]) for f in frames]
        per_tip[tip] = {"matched": covered > 0, "frames": covered, "frames_expected": len(frames),
                        "rms_over_length": math.sqrt(sum(e * e for e in err) / len(err)) / length}

    renders = {int(r[2]): r[0] for r in rows(reference / "renders.tsv")}
    rest_name = settle_render(reference, steps)
    ref_rest, run_rest = image(reference / rest_name), image(runtime / rest_name)
    rest_comparable = ref_rest is not None and run_rest is not None and ref_rest.shape == run_rest.shape
    settings = off_rest(steps)
    bases = {steps[i]["control"]: i for i in sorted(renders) if steps[i]["label"] == "base"}

    @functools.lru_cache(2 * (2 * NEARBY + 1))
    def base_image(side, step):
        return image(side / renders[step])

    @functools.lru_cache(2)
    def swaying(side, base):
        same = [i for i in bases.values() if settings[i] == settings[base]]
        earlier, later = [i for i in same if i < base][-NEARBY:], [i for i in same if i > base][:NEARBY]
        return sway(base_image(side, base), [base_image(side, i) for i in earlier], [base_image(side, i) for i in reversed(later)])

    def change(side, render, base):
        """The pixels `render` changes from its control's base render, their fraction, and the control's part of it."""
        mask = changed(render, base_image(side, base))
        area = float(mask.mean())
        return mask, area, effect(render, *swaying(side, base)) if area >= VISIBLE else 0.0

    table, controls, errors = [], {}, []
    for index, name in sorted(renders.items()):
        step = steps[index]
        ref, run = image(reference / name), image(runtime / name)
        error = None if run is None or ref.shape != run.shape else float(np.abs(run - ref).mean())
        if error is not None:
            errors.append(error)
        if step["control"] == "-" or step["label"] == "base":
            continue
        if step["control"] not in bases:
            sys.exit(f"the reference renders no base for {step['control']}: record it with the current harness")
        base = bases[step["control"]]
        ref_mask, ref_area, ref_effect = change(reference, ref, base)
        if run is None or base_image(runtime, base) is None or run.shape != ref.shape:
            run_area, run_effect, iou, ok = None, None, None, False
        else:
            run_mask, run_area, run_effect = change(runtime, run, base)
            iou = overlap(ref_mask, run_mask)
            least, most = sorted((ref_effect, run_effect))
            one_sided = least < EFFECT and most >= VISIBLE
            ok = most < EFFECT or not one_sided and min(ref_area, run_area) >= VISIBLE and iou >= MATCH_IOU
        controls.setdefault(step["control"], []).append(ok)
        table.append([step["control"], step["label"], name, *("-" if a is None else f"{a:.4f}" for a in (ref_area, run_area, ref_effect, run_effect)),
                      "-" if iou is None else f"{iou:.3f}", "pass" if ok else "fail", "-" if error is None else f"{error:.4f}"])

    with open(runtime / "compare-steps.tsv", "w", newline="") as f:
        w = csv.writer(f, delimiter="\t", lineterminator="\n")
        w.writerow(["control", "step", "render", "reference changed", "runtime changed", "reference effect", "runtime effect", "iou", "result", "image error"])
        w.writerows(table)

    offered = collections.Counter()
    if (runtime / "menu.tsv").exists():
        pending = []
        for line in (runtime / "menu.tsv").read_text().splitlines():
            if "\t" not in line:
                pending.append(line)
                continue
            offered[plain(" ".join(pending + [line.split("\t", 1)[0]]))] += 1
            pending = []
    menu, listing = {}, []
    for path, named, kind, *_ in (r for r in rows(reference / "menu.tsv") if r):
        named = plain(named)
        present = offered[named] > 0
        if present:
            offered[named] -= 1
        swept = controls.get(path)
        if not present:
            result = "fail: absent from runtime menu"
        elif swept is None:
            result = "pass: present" if kind == "SubMenu" else "pass: present, nothing to sweep"
        else:
            result = f"{'pass' if all(swept) else 'fail'}: {sum(swept)}/{len(swept)} steps match"
        menu[path] = result.startswith("pass")
        listing.append([named, kind, result])
    with open(runtime / "compare-controls.tsv", "w", newline="") as f:
        w = csv.writer(f, delimiter="\t", lineterminator="\n")
        w.writerow(["control", "kind", "result"])
        w.writerows(listing)
    ref_cover = silhouette(ref_rest, background(reference)) if rest_comparable else None
    run_cover = silhouette(run_rest, background(reference)) if rest_comparable else None
    both = ref_cover & run_cover if rest_comparable else None
    settle_records = records(runtime, rest_name, ref_rest, run_rest, ref_cover) if rest_comparable else None
    if settle_records is not None:
        with open(runtime / "compare-records.tsv", "w", newline="") as f:
            w = csv.writer(f, delimiter="\t", lineterminator="\n")
            w.writerow(["record", "shader", "pixels", "over reference background", "cielab distance", "lightness difference",
                        "chroma difference"])
            w.writerows([r["record"], r["shader"], r["pixels"], r["over_background"], f"{r['distance']:.2f}", f"{r['lightness']:+.2f}", f"{r['chroma']:+.2f}"]
                        for r in settle_records)
    builtin = {c: all(v) for c, v in controls.items() if c.startswith("builtin/")}
    errs = [t["rms_over_length"] for t in per_tip.values()]
    result = {
        "tips": len(per_tip),
        "tips_matched": sum(t["matched"] for t in per_tip.values()),
        "tip_rms_over_length_median": statistics.median(errs) if errs else None,
        "tip_rms_over_length_mean": statistics.fmean(errs) if errs else None,
        "menu_controls": len(menu),
        "menu_controls_matching": sum(menu.values()),
        "menu_match_fraction": sum(menu.values()) / len(menu) if menu else None,
        "builtin_inputs": len(builtin),
        "builtin_inputs_matching": sum(builtin.values()),
        "image_error_rest": float(np.abs(run_rest - ref_rest).mean()) if rest_comparable else None,
        "rest_overlap": overlap(ref_cover, run_cover) if rest_comparable else None,
        "rest_overlap_split": split_overlap(background(reference), ref_rest, run_rest, split)
        if rest_comparable and split is not None else None,
        "colour_rest": colour_difference(ref_rest, run_rest, both) if rest_comparable and both.any() else None,
        "records_rest": settle_records,
        "image_error_mean": statistics.fmean(errors) if errors else None,
        "renders_compared": len(errors),
        "renders_expected": len(renders),
        "image_error_by_family": families(reference, runtime, renders),
        "per_tip": per_tip,
    }
    (runtime / "compare.json").write_text(json.dumps(result, indent=1, sort_keys=True) + "\n")
    print(json.dumps({k: v for k, v in result.items() if k not in ("per_tip", "records_rest")}, sort_keys=True))


if __name__ == "__main__":
    names()
    split = None
    if "--split" in sys.argv:
        at = sys.argv.index("--split")
        split = float(sys.argv[at + 1])
        del sys.argv[at:at + 2]
        if not 0 < split < 1:
            sys.exit("--split takes a fraction of the frame's rows between 0 and 1")
    main(*sys.argv[1:3], split=split)
