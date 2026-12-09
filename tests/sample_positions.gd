extends SceneTree

## Draws a thin strip, white where it faces the camera, on black with four samples per pixel through `replay/draw.gd`'s `rows_up`, as the replay
## draws its colour pass, and checks that it faces the camera and is drawn, and that each pixel along its edges covers as many of its samples as the strip holds
## of OpenGL's four sample positions, which Vulkan's mirror top to bottom: (3/8, 1/8), (7/8, 3/8), (1/8, 5/8) and
## (5/8, 7/8) of a pixel from its bottom left corner. Then draws a Poiyomi quad dithered by its alpha the same way and
## checks that its Bayer cells still count up from the image's bottom, as Unity's do.

const Draw = preload("res://replay/draw.gd")
const Toon = preload("res://addons/avatar_workshop/toon.gd")
const W := 64
const H := 64
## The standard four-sample pattern, from a pixel's top left corner as Vulkan places it.
const VULKAN := [Vector2(0.375, 0.125), Vector2(0.875, 0.375), Vector2(0.125, 0.625), Vector2(0.625, 0.875)]
## The strip's corners in pixels from the image's top left, its long edges rising one pixel in seven.
const STRIP := [Vector2(2.0, 20.3), Vector2(62.0, 11.73), Vector2(62.0, 13.6), Vector2(2.0, 22.17)]
## White where a triangle faces the camera, red where Godot reports it facing away.
const FACING := "shader_type spatial;\nrender_mode unshaded, cull_back;\nvoid fragment() {\n\tALBEDO = FRONT_FACING ? vec3(1.0) : vec3(1.0, 0.0, 0.0);\n}\n"
var failures := 0


func check(ok: bool, label: String) -> void:
	if not ok:
		printerr("FAIL: " + label)
		failures += 1


func _initialize() -> void:
	run.call_deferred()


## Of `samples`, as offsets from a pixel's top left corner, how many in pixel `p` the strip covers.
static func covered(p: Vector2i, samples: Array) -> int:
	var n := 0
	for s: Vector2 in samples:
		if Geometry2D.is_point_in_polygon(Vector2(p) + s, PackedVector2Array(STRIP)):
			n += 1
	return n


func run() -> void:
	root.size = Vector2i(W, H)
	root.msaa_3d = Viewport.MSAA_4X
	var scene := Node3D.new()
	var camera := Camera3D.new()
	camera.projection = Camera3D.PROJECTION_ORTHOGONAL
	camera.size = H
	camera.position.z = 1.0
	scene.add_child(camera)
	var strip := MeshInstance3D.new()
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	var corners := PackedVector3Array()
	for c: Vector2 in STRIP:
		corners.append(Vector3(c.x - W * 0.5, H * 0.5 - c.y, 0.0))
	arrays[Mesh.ARRAY_VERTEX] = corners
	arrays[Mesh.ARRAY_INDEX] = PackedInt32Array([0, 1, 2, 0, 2, 3])
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	var white := ShaderMaterial.new()
	white.shader = Shader.new()
	white.shader.code = FACING
	mesh.surface_set_material(0, white)
	strip.mesh = mesh
	scene.add_child(strip)
	var env := Environment.new()
	env.background_mode = Environment.BG_COLOR
	env.background_color = Color.BLACK
	env.tonemap_mode = Environment.TONE_MAPPER_LINEAR
	var world := WorldEnvironment.new()
	world.environment = env
	scene.add_child(world)
	root.add_child(scene)
	camera.make_current()
	Draw.rows_up(self, camera, scene)
	await Draw.settled(self)
	var image := Draw.upright(self)
	Draw.rows_down(self)
	var opengl := VULKAN.map(func(s: Vector2) -> Vector2: return Vector2(s.x, 1.0 - s.y))
	var partial := 0
	var telling := 0
	var wrong := []
	for y in H:
		for x in W:
			var p := Vector2i(x, y)
			var expected := covered(p, opengl)
			var drawn := roundi(image.get_pixel(x, y).srgb_to_linear().g * 4.0)
			if expected != drawn:
				wrong.append("%s drew %d of 4, OpenGL covers %d" % [p, drawn, expected])
			if expected > 0 and expected < 4:
				partial += 1
			if expected != covered(p, VULKAN):
				telling += 1
	check(wrong.is_empty(), "%d pixels cover other samples than OpenGL's: %s" % [wrong.size(), ", ".join(wrong.slice(0, 8))])
	check(partial >= 80 and telling >= 30, "the strip's edges cover %d pixels partly, %d of them differently with Vulkan's positions" % [partial, telling])
	scene.free()
	await dither()
	if failures > 0:
		quit(1)
		return
	print("sample positions: %d edge pixels cover OpenGL's samples, %d of them other than Vulkan's would" % [partial, telling])
	quit()


## Poiyomi's 8 by 8 Bayer thresholds, row by row up from a cell's bottom.
const BAYER := [
	0.015625, 0.765625, 0.203125, 0.953125, 0.0625, 0.8125, 0.25, 1.0,
	0.515625, 0.265625, 0.703125, 0.453125, 0.5625, 0.3125, 0.75, 0.5,
	0.140625, 0.890625, 0.078125, 0.828125, 0.1875, 0.9375, 0.125, 0.875,
	0.640625, 0.390625, 0.578125, 0.328125, 0.6875, 0.4375, 0.625, 0.375,
	0.046875, 0.796875, 0.234375, 0.984375, 0.03125, 0.78125, 0.21875, 0.96875,
	0.546875, 0.296875, 0.734375, 0.484375, 0.53125, 0.28125, 0.71875, 0.46875,
	0.171875, 0.921875, 0.109375, 0.859375, 0.15625, 0.90625, 0.09375, 0.84375,
	0.671875, 0.421875, 0.609375, 0.359375, 0.65625, 0.40625, 0.59375, 0.34375]


func dither() -> void:
	var scene := Node3D.new()
	var env := WorldEnvironment.new()
	env.environment = Environment.new()
	env.environment.background_mode = Environment.BG_COLOR
	env.environment.background_color = Color.BLACK
	env.environment.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	env.environment.ambient_light_color = Color.BLACK
	env.environment.ambient_light_energy = 0.0
	env.environment.tonemap_mode = Environment.TONE_MAPPER_LINEAR
	scene.add_child(env)
	scene.add_child(DirectionalLight3D.new())
	var camera := Camera3D.new()
	camera.projection = Camera3D.PROJECTION_ORTHOGONAL
	camera.size = 1.0
	camera.position.z = 1.0
	scene.add_child(camera)
	var quad := MeshInstance3D.new()
	quad.mesh = QuadMesh.new()
	quad.scale = Vector3.ONE * 2.0
	var f := func(v: float) -> Dictionary: return {"float": v}
	var record := {"shader": "poiyomi", "keywords": [], "blend": {"srcColor": "srcAlpha", "dstColor": "oneMinusSrcAlpha", "srcAlpha": "one", "dstAlpha": "one", "colorOp": "add", "alphaOp": "add"},
		"declared": {"_LightingMode": f.call(5), "_Color": {"color": [0.8, 0.4, 0.2, 1.0]}, "_AlphaMod": f.call(-0.6), "_AlphaDithering": f.call(1), "_AlphaDitherGradient": f.call(1.0), "_AlphaDitherBias": f.call(0.1)}}
	quad.material_override = Toon.material(record, [], null, 0, false, [])
	scene.add_child(quad)
	root.add_child(scene)
	camera.make_current()
	Draw.rows_up(self, camera, scene)
	await Draw.settled(self)
	var image := Draw.upright(self)
	Draw.rows_down(self)
	scene.free()
	var base := Color(0.8, 0.4, 0.2).srgb_to_linear().r
	var worst := 0.0
	for y in H:
		for x in W:
			var alpha := clampf(0.4 - (BAYER[(H - 1 - y) % 8 * 8 + x % 8] - 0.1) * 0.6, 0.0, 1.0)
			worst = maxf(worst, absf(image.get_pixel(x, y).srgb_to_linear().r - base * alpha))
	check(worst < 0.02, "a dithered surface's Bayer cells count up from the image's bottom with its rows drawn up: %f off" % worst)
