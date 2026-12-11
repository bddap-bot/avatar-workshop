extends SceneTree

## Adds images to the Unity fixture's model and builds them through `AvatarScene`'s texture path, then samples every
## texel of their mip levels on the GPU. Three box-filtered ones of widely differing texels, an RGBA and an RGB one the
## model lists in `srgbImages` and an RGBA one it does not, must hold the averages Unity's levels hold, to one 8-bit
## step: an sRGB image's worked in linear light, any other's as stored. Four imported in Unity with the Kaiser filter, a
## border or a fade (`avatar-core/fixtures/unity-mip-levels`) must hold Unity's own levels to one step. One whose import
## has no mip levels must have none.

const AvatarScene = preload("res://addons/avatar_workshop/avatar_scene.gd")
const FIXTURES := "res://avatar-core/fixtures/"
const SIDE := 16
const VIEW := 32
const UNITY := ["strands-kaiser-srgb", "noise-kaiser-linear", "strands-kaiser-srgb-border", "noise-box-srgb-fade-2-4"]
var failures := 0


func check(ok: bool, label: String) -> void:
	if not ok:
		printerr("FAIL: " + label)
		failures += 1


func _initialize() -> void:
	run.call_deferred()


func texel(x: int, y: int) -> Color:
	return Color8(255 if (x + y) % 2 == 0 else 0, (x * 53 + y * 97) % 256, 255 if (x * 3 + y) % 4 < 2 else 16, 255 - (x * 7 + y * 11) % 200)


func decode(v: float) -> float:
	return v / 12.92 if v <= 0.04045 else pow((v + 0.055) / 1.055, 2.4)


func encode(l: float) -> float:
	return l * 12.92 if l <= 0.0031308 else 1.055 * pow(l, 1.0 / 2.4) - 0.055


## The texel at (x, y) of level `level` as 8-bit stored values: averaged in linear light where `linear_light`,
## else as stored.
func worked(base: Image, level: int, x: int, y: int, linear_light: bool) -> Color:
	var n := 1 << level
	var sum := Color(0, 0, 0, 0)
	for j in n:
		for i in n:
			var c := base.get_pixel(x * n + i, y * n + j)
			sum += Color(decode(c.r), decode(c.g), decode(c.b), c.a) if linear_light else c
	sum /= n * n
	if linear_light:
		sum = Color(encode(sum.r), encode(sum.g), encode(sum.b), sum.a)
	return Color(roundf(sum.r * 255) / 255, roundf(sum.g * 255) / 255, roundf(sum.b * 255) / 255, roundf(sum.a * 255) / 255)


## Unity's levels for one import: each an RGBA8 image, rows as `GetPixels32` holds them.
func unity_levels(name: String) -> Array[Image]:
	var bytes := FileAccess.get_file_as_bytes(FIXTURES + "unity-mip-levels/%s.bin" % name)
	var w := bytes.decode_s32(0)
	var h := bytes.decode_s32(4)
	var at := 16
	var out: Array[Image] = []
	for level in bytes.decode_s32(8):
		var lw := maxi(1, w >> level)
		var lh := maxi(1, h >> level)
		out.append(Image.create_from_data(lw, lh, false, Image.FORMAT_RGBA8, bytes.slice(at, at + lw * lh * 4)))
		at += lw * lh * 4
	return out


## `c`, as a shader read it, as stored: encoded again where a `source_color` sampler decoded it from sRGB.
func stored(c: Color, srgb: bool) -> Color:
	return Color(encode(c.r), encode(c.g), encode(c.b), c.a) if srgb else c


## The Unity fixture's model with `pngs` appended as glTF images, `srgb` of them listed in `srgbImages` and each with
## its `imageMipmaps` record.
func model_with(pngs: Array[PackedByteArray], srgb: Array[int], mipmaps: Array[Dictionary]) -> Variant:
	var glb := FileAccess.get_file_as_bytes(FIXTURES + "unity-synthetic.glb")
	var length := glb.decode_u32(12)
	var json: Dictionary = JSON.parse_string(glb.slice(20, 20 + length).get_string_from_utf8())
	var bin := glb.slice(20 + length + 8)
	var model: Dictionary = json.extensions.AW_avatar
	var first := (json.images as Array).size()
	var records: Array = []
	for i in first:
		records.append({"filter": "box"})
	for i in pngs.size():
		while bin.size() % 4 != 0:
			bin.append(0)
		json.bufferViews.append({"buffer": 0, "byteOffset": bin.size(), "byteLength": pngs[i].size()})
		json.images.append({"bufferView": json.bufferViews.size() - 1, "mimeType": "image/png"})
		bin.append_array(pngs[i])
		records.append(mipmaps[i])
	while bin.size() % 4 != 0:
		bin.append(0)
	json.buffers[0].byteLength = bin.size()
	model.srgbImages = (model.get("srgbImages", []) as Array) + srgb.map(func(i: int) -> int: return first + i)
	model.imageMipmaps = records
	# JSON parses every number as a float; the model's integers must be written back without a fraction.
	var whole := RegEx.create_from_string("(?<=[\\[:,])(-?\\d+)\\.0(?=[,\\]}])")
	var text := whole.sub(JSON.stringify(json), "$1", true).to_utf8_buffer()
	while text.size() % 4 != 0:
		text.append(0x20)
	var out := PackedByteArray()
	out.append_array(PackedInt32Array([0x46546C67, 2, 12 + 8 + text.size() + 8 + bin.size(), text.size(), 0x4E4F534A]).to_byte_array())
	out.append_array(text)
	out.append_array(PackedInt32Array([bin.size(), 0x004E4942]).to_byte_array())
	out.append_array(bin)
	return AvatarModel.read(out)


func run() -> void:
	var base := Image.create_empty(SIDE, SIDE, false, Image.FORMAT_RGBA8)
	for y in SIDE:
		for x in SIDE:
			base.set_pixel(x, y, texel(x, y))
	var opaque := Image.create_empty(SIDE, SIDE, false, Image.FORMAT_RGB8)
	for y in SIDE:
		for x in SIDE:
			var t := texel(SIDE - 1 - y, x)
			opaque.set_pixel(x, y, Color(t.b, t.r, t.g))
	# Each case: its name, the image's expected levels (an image per level), whether it is sRGB, and its record.
	var cases: Array = []
	var box := {"filter": "box"}
	for c: Array in [["sRGB", base, true], ["linear", base, false], ["sRGB RGB", opaque, true]]:
		var source: Image = c[1]
		var levels: Array[Image] = [source]
		for level in range(1, 5):
			var side := SIDE >> level
			var expected := Image.create_empty(side, side, false, Image.FORMAT_RGBAF)
			for y in side:
				for x in side:
					expected.set_pixel(x, y, worked(source, level, x, y, c[2]))
			levels.append(expected)
		cases.append([c[0], levels, c[2], box])
	for name: String in UNITY:
		var record := {"filter": "kaiser" if name.contains("kaiser") else "box"}
		if name.contains("border"):
			record.border = true
		var parts := name.split("-")
		if "fade" in parts:
			var at := parts.find("fade")
			record.fade = [int(parts[at + 1]), int(parts[at + 2])]
		cases.append([name, unity_levels(name), name.contains("srgb"), record])
	var pngs: Array[PackedByteArray] = []
	var srgb: Array[int] = []
	var records: Array[Dictionary] = []
	for i in cases.size():
		pngs.append((cases[i][1][0] as Image).save_png_to_buffer())
		if cases[i][2]:
			srgb.append(i)
		records.append(cases[i][3])
	pngs.append(base.save_png_to_buffer())
	records.append({"filter": "none"})
	var model: Variant = model_with(pngs, srgb, records)
	check(model is AvatarModel, "the fixture with the images reads: %s" % [model])
	if failures > 0:
		quit(1)
		return
	var state := GLTFState.new()
	AvatarScene._keep_images(state)
	check(GLTFDocument.new().append_from_buffer((model as AvatarModel).glb(), "", state) == OK, "the document reads")
	var textures := AvatarScene._unity_textures(state, model, AvatarScene._kept(state))
	var first := textures.size() - pngs.size()
	check(textures.slice(first, textures.size() - 1).all(func(t: Texture2D) -> bool: return t != null and t.get_image().has_mipmaps()), "every image with levels is mipmapped")
	check(not textures[-1].get_image().has_mipmaps(), "an image without levels has none")
	check(textures[first + 2].get_image().get_format() == Image.FORMAT_RGB8, "an RGB image stays RGB")
	if failures > 0:
		quit(1)
		return
	var shader := Shader.new()
	shader.code = """
shader_type canvas_item;
render_mode blend_disabled;
uniform sampler2D colour : source_color, filter_nearest_mipmap;
uniform sampler2D data : filter_nearest_mipmap;
uniform sampler2D samples : filter_nearest;
uniform bool linear;
void fragment() {
	vec4 s = texelFetch(samples, ivec2(FRAGCOORD.xy), 0);
	COLOR = linear ? textureLod(data, s.xy, s.z) : textureLod(colour, s.xy, s.z);
}
"""
	var worst := {}
	for k in cases.size():
		var name: String = cases[k][0]
		var levels: Array = cases[k][1]
		var is_srgb: bool = cases[k][2]
		var samples := Image.create_empty(VIEW, VIEW, false, Image.FORMAT_RGBAF)
		var cells: Array[Vector3i] = []
		for level in range(1, levels.size()):
			var image: Image = levels[level]
			for y in image.get_height():
				for x in image.get_width():
					var i := cells.size()
					samples.set_pixel(i % VIEW, i / VIEW, Color((x + 0.5) / image.get_width(), (y + 0.5) / image.get_height(), level, 0))
					cells.append(Vector3i(x, y, level))
		var material := ShaderMaterial.new()
		material.shader = shader
		material.set_shader_parameter("colour", textures[first + k])
		material.set_shader_parameter("data", textures[first + k])
		material.set_shader_parameter("samples", ImageTexture.create_from_image(samples))
		material.set_shader_parameter("linear", not is_srgb)
		var view := SubViewport.new()
		view.size = Vector2i(VIEW, VIEW)
		view.render_target_update_mode = SubViewport.UPDATE_ALWAYS
		view.use_hdr_2d = true
		view.transparent_bg = true
		var rect := ColorRect.new()
		rect.size = Vector2(VIEW, VIEW)
		rect.material = material
		view.add_child(rect)
		root.add_child(view)
		for i in 4:
			await process_frame
		await RenderingServer.frame_post_draw
		var drawn := view.get_texture().get_image()
		view.free()
		check(drawn.get_format() == Image.FORMAT_RGBAH, "the view holds half floats with alpha: format %d" % drawn.get_format())
		worst[name] = 0.0
		for i in cells.size():
			var c := cells[i]
			var want := (levels[c.z] as Image).get_pixel(c.x, c.y)
			var got := stored(drawn.get_pixel(i % VIEW, i / VIEW), is_srgb)
			var error := maxf(maxf(absf(got.r - want.r), absf(got.g - want.g)), maxf(absf(got.b - want.b), absf(got.a - want.a)))
			worst[name] = maxf(worst[name], error)
			check(error <= 1.0 / 255 + 2e-3, "%s level %d texel (%d, %d): %s, expected %s" % [name, c.z, c.x, c.y, got, want])
	print("worst difference by image: %s" % worst)
	if failures == 0:
		print("ok")
	quit(1 if failures > 0 else 0)
