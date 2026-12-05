"""compare.py REFERENCE_ROOT OUT_ROOT DEST: scores each godot.sh drawing against its creator reference.

For each avatar REFERENCE_ROOT/<avatar> (render.sh) and OUT_ROOT/<avatar>/<mode> (godot.sh; `id` names the material
slots): per view, the silhouette's intersection over union, the mean CIELAB distance (CIE76) over pixels both cover, and
over the pixels only the reference covers (an outline's ring). Per MToon feature, the mean distance over the pixels of
the materials using it, in the views that show it, into DEST/features.tsv with pass at or below PASS; DEST/diff holds
each `mtoon` view's distance times eight."""
import json, sys, os, glob
import numpy as np
from PIL import Image

def srgb_to_lab(a):
    c = a.astype(np.float64) / 255.0
    lin = np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)
    M = np.array([[0.4124, 0.3576, 0.1805], [0.2126, 0.7152, 0.0722], [0.0193, 0.1192, 0.9505]])
    xyz = lin @ M.T / np.array([0.95047, 1.0, 1.08883])
    f = np.where(xyz > 216 / 24389, np.cbrt(xyz), (24389 / 27 * xyz + 16) / 116)
    return np.stack([116 * f[..., 1] - 16, 500 * (f[..., 0] - f[..., 1]), 200 * (f[..., 1] - f[..., 2])], -1)

def load(p):
    return np.asarray(Image.open(p).convert("RGB"))

def ids(img):
    r, g, b = [img[..., k].astype(int) for k in range(3)]
    ok = np.abs(b - 200) <= 6
    i = np.round((r - 8) / 16).astype(int) + 16 * np.round((g - 8) / 16).astype(int)
    return np.where(ok, i, -1)

def features(m):
    p = m.get("properties", {})
    def f(k, d=0.0):
        v = p.get(k); return v.get("float", d) if isinstance(v, dict) else d
    def c(k):
        v = p.get(k); return v.get("color", [0, 0, 0, 1]) if isinstance(v, dict) else [0, 0, 0, 1]
    def t(k):
        v = p.get(k); return isinstance(v, dict) and "texture" in v and v["texture"].get("texture") is not None
    if m.get("shader") != "mtoon":
        return set()
    v1 = m.get("shaderName") == "VRM10/MToon10"
    out = {"lit/shade colour", "ramp (toony, shift)"}
    if t("_BumpMap"): out.add("normal map")
    if max(c("_EmissionColor")[:3]) > 0: out.add("emission")
    if m.get("blend") is not None: out.add("alpha blend")
    elif m.get("renderQueue") == 2450 or (not v1 and "_ALPHATEST_ON" in m.get("keywords", [])): out.add("alpha cutout")
    if m.get("cull") == "off": out.add("cull off")
    if f("_OutlineWidthMode") > 0 and f("_OutlineWidth") > 0: out.add("outline world" if f("_OutlineWidthMode") == 1 else "outline screen")
    if max(c("_RimColor")[:3]) > 0: out.add("parametric rim")
    if t("_MatcapTex" if v1 else "_SphereAdd") and (not v1 or max(c("_MatcapColor")[:3]) > 0): out.add("matcap")
    if t("_ShadeTex" if v1 else "_ShadeTexture"): out.add("shade texture")
    if any(abs(f(k)) > 0 for k in (["_UvAnimScrollXSpeed", "_UvAnimScrollYSpeed", "_UvAnimRotationSpeed"] if v1 else ["_UvAnimScrollX", "_UvAnimScrollY", "_UvAnimRotation"])): out.add("uv animation")
    return out

PASS = 5.0
ref_root, out_root, dest = sys.argv[1], sys.argv[2], sys.argv[3]
rows, frows = [], []
for refdir in sorted(glob.glob(os.path.join(ref_root, "*"))):
    stem = os.path.basename(refdir)
    vj = os.path.join(refdir, "views.json")
    idd = os.path.join(out_root, stem, "id")
    if not os.path.exists(vj) or not os.path.exists(os.path.join(idd, "materials.json")):
        continue
    views = json.load(open(vj))["views"]
    mats = json.load(open(os.path.join(idd, "materials.json")))
    feats = [features(m) for m in mats]
    for mode in sorted(os.listdir(os.path.join(out_root, stem))):
        if mode == "id" or not os.path.isdir(os.path.join(out_root, stem, mode)):
            continue
        for v in views:
            n = v["name"]
            try:
                R = load(os.path.join(refdir, n + ".png")); Mr = load(os.path.join(refdir, n + ".mask.png"))[..., 0] > 127
                G = load(os.path.join(out_root, stem, mode, n + ".png")); I = ids(load(os.path.join(idd, n + ".png")))
            except FileNotFoundError:
                continue
            Mg = I >= 0
            iou = (Mr & Mg).sum() / max((Mr | Mg).sum(), 1)
            both = Mr & Mg
            dE = np.linalg.norm(srgb_to_lab(R) - srgb_to_lab(G), axis=-1)
            ring = Mr & ~Mg
            rows.append((stem, mode, n, round(float(iou), 4), round(float(dE[both].mean()), 2), round(float((dE[both] > 10).mean()), 3), int(ring.sum()), round(float(dE[ring].mean()), 2) if ring.any() else 0))
            where = {"ramp (toony, shift)": {"side_lit", "face"}, "lit/shade colour": {"back_lit"}}
            for k, fs in enumerate(feats):
                sel = both & (I == k)
                if sel.sum() < 50:
                    continue
                for fname in fs:
                    if fname.startswith("outline") or (fname in where and n not in where[fname]):
                        continue
                    frows.append((stem, mode, n, k, fname, int(sel.sum()), float(dE[sel].mean())))
            outlined = sorted({x for fs in feats for x in fs if x.startswith("outline")})
            if ring.sum() >= 50:
                for fname in outlined:
                    frows.append((stem, mode, n, -1, fname, int(ring.sum()), float(dE[ring].mean())))
            if mode == "mtoon":
                heat = np.clip(dE * 8, 0, 255).astype(np.uint8)
                os.makedirs(os.path.join(dest, "diff", stem), exist_ok=True)
                Image.fromarray(heat).save(os.path.join(dest, "diff", stem, n + ".png"))
os.makedirs(dest, exist_ok=True)
with open(os.path.join(dest, "views.tsv"), "w") as f:
    f.write("avatar\tmode\tview\tsilhouette_iou\tmean_dE\tfrac_dE_gt10\tref_only_px\tref_only_mean_dE\n")
    for r in rows: f.write("\t".join(map(str, r)) + "\n")
with open(os.path.join(dest, "material_features.tsv"), "w") as f:
    f.write("avatar\tmode\tview\tmaterial\tfeature\tpixels\tmean_dE\n")
    for r in frows: f.write("\t".join(map(str, r[:6])) + "\t%.2f\n" % r[6])
agg = {}
for stem, mode, n, k, fname, px, de in frows:
    a = agg.setdefault((fname, mode), [0, 0.0, set()]); a[0] += px; a[1] += de * px; a[2].add(stem)
with open(os.path.join(dest, "features.tsv"), "w") as f:
    f.write("feature\tmode\tpixels\tmean_dE\tpass\tavatars\n")
    for (fname, mode), (px, s, st) in sorted(agg.items()):
        f.write(f"{fname}\t{mode}\t{px}\t{s/px:.2f}\t{'pass' if s/px <= PASS else 'fail'}\t{','.join(sorted(st))}\n")
print(open(os.path.join(dest, "views.tsv")).read()); print(open(os.path.join(dest, "features.tsv")).read())
