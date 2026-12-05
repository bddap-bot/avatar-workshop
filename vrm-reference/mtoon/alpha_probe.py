"""alpha_probe.py SOURCE.vrm OUT.vrm: the VRM 1.0 twist sample with its top blended at half alpha and its front hair
cut out in stripes, each over the opaque body alone."""
import io
import json
import struct
import sys

from PIL import Image

TOP = "Tops_01_CLOTH"
CUT = "Hair_00_HAIR"
STRIPES = 12


def read(path):
    data = open(path, "rb").read()
    n = struct.unpack("<I", data[12:16])[0]
    gltf = json.loads(data[20:20 + n])
    at = 20 + n
    m = struct.unpack("<I", data[at:at + 4])[0]
    return gltf, bytearray(data[at + 8:at + 8 + m])


def write(path, gltf, binary):
    text = json.dumps(gltf, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    binary += b"\0" * (-len(binary) % 4)
    body = struct.pack("<II", len(text), 0x4E4F534A) + text + struct.pack("<II", len(binary), 0x004E4942) + bytes(binary)
    open(path, "wb").write(struct.pack("<III", 0x46546C67, 2, 12 + len(body)) + body)


def main(source, out):
    gltf, binary = read(source)
    materials = {m["name"]: m for m in gltf["materials"]}
    top = materials[TOP]
    top["alphaMode"] = "BLEND"
    top["pbrMetallicRoughness"]["baseColorFactor"][3] = 0.5
    cut = materials[CUT]
    cut["alphaMode"] = "MASK"
    cut["alphaCutoff"] = 0.5
    image = gltf["images"][gltf["textures"][cut["pbrMetallicRoughness"]["baseColorTexture"]["index"]]["source"]]
    view = gltf["bufferViews"][image["bufferView"]]
    start = view.get("byteOffset", 0)
    picture = Image.open(io.BytesIO(bytes(binary[start:start + view["byteLength"]]))).convert("RGBA")
    width, height = picture.size
    alpha = Image.new("L", picture.size)
    alpha.putdata([255 if (x * STRIPES // width) % 2 == 0 else 0 for y in range(height) for x in range(width)])
    picture.putalpha(alpha)
    png = io.BytesIO()
    picture.save(png, "PNG")
    binary += b"\0" * (-len(binary) % 4)
    gltf["bufferViews"].append({"buffer": 0, "byteOffset": len(binary), "byteLength": len(png.getvalue())})
    binary += png.getvalue()
    image["bufferView"] = len(gltf["bufferViews"]) - 1
    gltf["buffers"][0]["byteLength"] = len(binary) + (-len(binary) % 4)
    gltf["extensions"]["VRMC_vrm"]["meta"]["name"] += " (alpha probe)"
    write(out, gltf, binary)


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
