extends SceneTree

## Builds three images of widely differing texels through `AvatarScene`'s texture path, an RGBA and an RGB one the
## model lists in `srgbImages` and an RGBA one it does not, samples every texel of their far levels and checks each
## against the average Unity's levels hold, to one 8-bit step: an sRGB image's worked in linear light, any other's
## as stored.

const AvatarScene = preload("res://addons/avatar_workshop/avatar_scene.gd")
const SIDE := 16
const LEVELS := [2, 3, 4]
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
func stored(base: Image, level: int, x: int, y: int, linear_light: bool) -> Color:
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


## `c` as a shader reads it: decoded from sRGB through a `source_color` sampler, else as stored.
func read(c: Color, srgb: bool) -> Color:
	return Color(decode(c.r), decode(c.g), decode(c.b), c.a) if srgb else c


func glb(pngs: Array[PackedByteArray]) -> PackedByteArray:
	var bin := PackedByteArray()
	var views := []
	var images := []
	for png in pngs:
		views.append({"buffer": 0, "byteOffset": bin.size(), "byteLength": png.size()})
		images.append({"bufferView": views.size() - 1, "mimeType": "image/png"})
		bin.append_array(png)
		while bin.size() % 4 != 0:
			bin.append(0)
	var json := JSON.stringify({
		"asset": {"version": "2.0"},
		"buffers": [{"byteLength": bin.size()}],
		"bufferViews": views,
		"images": images,
		"textures": [{"source": 2}, {"source": 0}, {"source": 1}],
	}).to_utf8_buffer()
	while json.size() % 4 != 0:
		json.append(0x20)
	var out := PackedByteArray()
	var words := PackedInt32Array([0x46546C67, 2, 12 + 8 + json.size() + 8 + bin.size(), json.size(), 0x4E4F534A])
	out.append_array(words.to_byte_array())
	out.append_array(json)
	out.append_array(PackedInt32Array([bin.size(), 0x004E4942]).to_byte_array())
	out.append_array(bin)
	return out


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
	var state := GLTFState.new()
	AvatarScene._keep_images(state)
	var pngs: Array[PackedByteArray] = [base.save_png_to_buffer(), base.save_png_to_buffer(), opaque.save_png_to_buffer()]
	check(GLTFDocument.new().append_from_buffer(glb(pngs), "", state) == OK, "the document reads")
	var textures := AvatarScene._unity_textures(state, {"srgbImages": [0.0, 2.0]}, AvatarScene._kept(state))
	check(textures.size() == 3 and textures.all(func(t: Texture2D) -> bool: return t != null and t.get_image().has_mipmaps()), "every image is mipmapped")
	check(textures.size() == 3 and textures[2].get_image().get_format() == Image.FORMAT_RGB8, "an RGB image stays RGB")
	if failures > 0:
		quit(1)
		return
	var samples := Image.create_empty(SIDE, SIDE, false, Image.FORMAT_RGBAF)
	var cells: Array[Vector3i] = []
	for level: int in LEVELS:
		var side := SIDE >> level
		for y in side:
			for x in side:
				var i := cells.size()
				samples.set_pixel(i % SIDE, i / SIDE, Color((x + 0.5) / side, (y + 0.5) / side, level, 0))
				cells.append(Vector3i(x, y, level))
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
	var cases := [["sRGB", 0, base, true], ["linear", 1, base, false], ["sRGB RGB", 2, opaque, true]]
	for case: Array in cases:
		var srgb: bool = case[3]
		var source: Image = case[2]
		var material := ShaderMaterial.new()
		material.shader = shader
		material.set_shader_parameter("colour", textures[case[1]])
		material.set_shader_parameter("data", textures[case[1]])
		material.set_shader_parameter("samples", ImageTexture.create_from_image(samples))
		material.set_shader_parameter("linear", not srgb)
		var view := SubViewport.new()
		view.size = Vector2i(SIDE, SIDE)
		view.render_target_update_mode = SubViewport.UPDATE_ALWAYS
		view.use_hdr_2d = true
		view.transparent_bg = true
		var rect := ColorRect.new()
		rect.size = Vector2(SIDE, SIDE)
		rect.material = material
		view.add_child(rect)
		root.add_child(view)
		for i in 4:
			await process_frame
		await RenderingServer.frame_post_draw
		var image := view.get_texture().get_image()
		view.free()
		check(image.get_format() == Image.FORMAT_RGBAH, "the view holds half floats with alpha: format %d" % image.get_format())
		var name: String = case[0]
		worst[name] = 0.0
		var apart := 0
		for i in cells.size():
			var c := cells[i]
			var want := read(stored(source, c.z, c.x, c.y, srgb), srgb)
			var other := read(stored(source, c.z, c.x, c.y, not srgb), srgb)
			var got := image.get_pixel(i % SIDE, i / SIDE)
			var error := maxf(maxf(absf(got.r - want.r), absf(got.g - want.g)), maxf(absf(got.b - want.b), absf(got.a - want.a)))
			worst[name] = maxf(worst[name], error)
			check(error <= 1.0 / 255 + 5e-4, "%s level %d texel (%d, %d): %s, worked %s" % [name, c.z, c.x, c.y, got, want])
			if maxf(maxf(absf(got.r - other.r), absf(got.g - other.g)), absf(got.b - other.b)) > 0.02:
				apart += 1
		check(apart * 2 > cells.size(), "%s: the other averaging misses most texels (%d of %d)" % [name, apart, cells.size()])
	print("%d texels at levels %s, worst difference %s" % [cells.size(), LEVELS, worst])
	if failures == 0:
		print("ok")
	quit(1 if failures > 0 else 0)
