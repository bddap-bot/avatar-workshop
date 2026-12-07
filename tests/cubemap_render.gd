extends SceneTree

## Samples the cube texture `AvatarScene.pack` builds from `avatar-core/fixtures/unity-cubemap.glb` at each texel
## centre of each of its mip levels, at that level, and checks each against the texel Unity holds there
## (`avatar-core/fixtures/reference/cubemap/levels.tsv`): a runtime that derived its own levels would not match.

const AvatarScene = preload("res://addons/avatar_workshop/avatar_scene.gd")
const FIXTURES := "res://avatar-core/fixtures/"
const SIDE := 64
var failures := 0


func check(ok: bool, label: String) -> void:
	if not ok:
		printerr("FAIL: " + label)
		failures += 1


func _initialize() -> void:
	run.call_deferred()


## The Unity direction through texel (x, y) of a `side`-wide level's face `face`, rows as `Cubemap.GetPixels` holds
## them: the GPU's cube face convention, the first row nearest +Y on a side face.
func direction(face: int, x: int, y: int, side: int) -> Vector3:
	var a := (x + 0.5) / side * 2.0 - 1.0
	var b := (y + 0.5) / side * 2.0 - 1.0
	return [Vector3(1, -b, -a), Vector3(-1, -b, a), Vector3(a, 1, b), Vector3(a, -1, -b), Vector3(a, -b, 1), Vector3(-a, -b, -1)][face]


func run() -> void:
	var model: Variant = AvatarModel.read(FileAccess.get_file_as_bytes(FIXTURES + "unity-cubemap.glb"))
	var packed := AvatarScene.pack(model)
	var cubes: Array = packed.get("cubemaps", [])
	check(cubes.size() == 1 and cubes[0] is Cubemap, "the export's cube texture packs: %s" % [cubes])
	if failures > 0:
		quit(1)
		return
	var cube: Cubemap = cubes[0]
	var rows: Array[PackedFloat64Array] = []
	var high := 0.0
	for line in FileAccess.get_file_as_string(FIXTURES + "reference/cubemap/levels.tsv").split("\n", false).slice(1):
		var row := line.split_floats("\t")
		rows.append(row)
		high = maxf(high, maxf(row[4], maxf(row[5], row[6])))
	check(rows.size() <= SIDE * SIDE, "%d texels fit the view" % rows.size())
	var data := Image.create_empty(SIDE, SIDE, false, Image.FORMAT_RGBAF)
	for i in rows.size():
		var r := rows[i]
		var d := direction(int(r[1]), int(r[2]), int(r[3]), cube.get_width() >> int(r[0]))
		data.set_pixel(i % SIDE, i / SIDE, Color(d.x, d.y, d.z, r[0]))
	var shader := Shader.new()
	shader.code = """
shader_type canvas_item;
uniform samplerCube cube : filter_nearest_mipmap;
uniform sampler2D samples : filter_nearest;
uniform float scale;
void fragment() {
	vec4 s = texelFetch(samples, ivec2(FRAGCOORD.xy), 0);
	COLOR = vec4(textureLod(cube, s.xyz, s.w).rgb * scale, 1.0);
}
"""
	var material := ShaderMaterial.new()
	material.shader = shader
	material.set_shader_parameter("cube", cube)
	material.set_shader_parameter("samples", ImageTexture.create_from_image(data))
	material.set_shader_parameter("scale", 1.0 / high)
	var view := SubViewport.new()
	view.size = Vector2i(SIDE, SIDE)
	view.render_target_update_mode = SubViewport.UPDATE_ALWAYS
	var rect := ColorRect.new()
	rect.size = Vector2(SIDE, SIDE)
	rect.material = material
	view.add_child(rect)
	root.add_child(view)
	for i in 4:
		await process_frame
	await RenderingServer.frame_post_draw
	var image := view.get_texture().get_image()
	var worst := 0.0
	var levels := {}
	for i in rows.size():
		var r := rows[i]
		var got := image.get_pixel(i % SIDE, i / SIDE)
		var error := maxf(absf(got.r * high - r[4]), maxf(absf(got.g * high - r[5]), absf(got.b * high - r[6])))
		worst = maxf(worst, error)
		levels[int(r[0])] = true
		check(error <= 1.5 / 255.0 * high, "level %d face %d texel (%d, %d): %s, Unity %s" % [r[0], r[1], r[2], r[3], Color(got.r * high, got.g * high, got.b * high), Vector3(r[4], r[5], r[6])])
		if failures > 10:
			break
	check(levels.size() == 5, "every level sampled: %s" % [levels.keys()])
	print("%d texels at %d levels, worst difference %.4f of %.3f" % [rows.size(), levels.size(), worst, high])
	view.free()
	if failures == 0:
		print("ok")
	quit(1 if failures > 0 else 0)
