extends SceneTree

## Checks the replay's colour pass (`replay/draw.gd`'s `drawn_samples` and `rows_up`): two samples per pixel, which
## lavapipe lacks, draw as four, its next count, as the reference harness's do; a thin strip drawn with four samples per pixel faces
## the camera and covers, in each pixel along its edges, as many samples as it holds of OpenGL's four positions, which
## mirror Vulkan's top to bottom; a dithered Poiyomi surface keeps its Bayer cells counted up from the image's bottom;
## and `reversed` swaps each triangle's corners in 16- and 32-bit, unindexed and level-of-detail indices, keeping blend
## shapes and leaving lines alone.

const Draw = preload("res://replay/draw.gd")
const Toon = preload("res://addons/avatar_workshop/toon.gd")
const ToonRender = preload("res://tests/toon_render.gd")
const W := 64
const H := 64
## The standard four-sample pattern, from a pixel's top left corner as Vulkan places it.
const VULKAN := [Vector2(0.375, 0.125), Vector2(0.875, 0.375), Vector2(0.125, 0.625), Vector2(0.625, 0.875)]
## The strip's corners in pixels from the image's top left, its long edges rising one pixel in seven.
const STRIP := [Vector2(2.0, 20.3), Vector2(62.0, 11.73), Vector2(62.0, 13.6), Vector2(2.0, 22.17)]
## White where a triangle faces the camera, red where Godot reports it facing away.
const FACING := "shader_type spatial;\nrender_mode unshaded, cull_disabled;\nvoid fragment() {\n\tALBEDO = FRONT_FACING ? vec3(1.0) : vec3(1.0, 0.0, 0.0);\n}\n"
var failures := 0


func check(ok: bool, label: String) -> void:
	if not ok:
		printerr("FAIL: " + label)
		failures += 1


func _initialize() -> void:
	Engine.time_scale = 0.0
	run.call_deferred()


static func covered(p: Vector2i, samples: Array) -> int:
	var n := 0
	for s: Vector2 in samples:
		if Geometry2D.is_point_in_polygon(Vector2(p) + s, PackedVector2Array(STRIP)):
			n += 1
	return n


func run() -> void:
	root.size = Vector2i(W, H)
	var samples: int = await Draw.drawn_samples(self, 2)
	check(samples == 4, "a recording's two samples per pixel draw at lavapipe's next count, four, as the harness's do: %d" % samples)
	check(await Draw.drawn_samples(self, 8) == 8 and await Draw.drawn_samples(self, 1) == 1, "a count lavapipe has draws as itself")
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
	check(Draw.rows_up(self, camera, scene) == "", "the strip turns")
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
	winding()
	if failures > 0:
		quit(1)
		return
	print("sample positions: %d edge pixels cover OpenGL's samples, %d of them other than Vulkan's would" % [partial, telling])
	quit()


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
	check(Draw.rows_up(self, camera, scene) == "", "the quad turns")
	await Draw.settled(self)
	var image := Draw.upright(self)
	Draw.rows_down(self)
	scene.free()
	var base := Color(0.8, 0.4, 0.2).srgb_to_linear().r
	var worst := 0.0
	for y in H:
		for x in W:
			var alpha := clampf(0.4 - (ToonRender.BAYER[(H - 1 - y) % 8 * 8 + x % 8] - 0.1) * 0.6, 0.0, 1.0)
			worst = maxf(worst, absf(image.get_pixel(x, y).srgb_to_linear().r - base * alpha))
	check(worst < 0.02, "a dithered surface's Bayer cells count up from the image's bottom with its rows drawn up: %f off" % worst)


func indices(mesh: ArrayMesh, surface: int) -> PackedInt32Array:
	var arrays := mesh.surface_get_arrays(surface)
	return arrays[Mesh.ARRAY_INDEX] if arrays[Mesh.ARRAY_INDEX] != null else PackedInt32Array()


func winding() -> void:
	var mesh := ArrayMesh.new()
	mesh.add_blend_shape("shape")
	var small := []
	small.resize(Mesh.ARRAY_MAX)
	small[Mesh.ARRAY_VERTEX] = PackedVector3Array([Vector3.ZERO, Vector3.RIGHT, Vector3.UP, Vector3.ONE])
	small[Mesh.ARRAY_INDEX] = PackedInt32Array([0, 1, 2, 1, 3, 2])
	var shape := []
	shape.resize(Mesh.ARRAY_MAX)
	shape[Mesh.ARRAY_VERTEX] = PackedVector3Array([Vector3.ZERO, Vector3.RIGHT, Vector3.UP, Vector3.ONE * 2.0])
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, small, [shape], {0.5: PackedInt32Array([0, 1, 3])})
	var wide := []
	wide.resize(Mesh.ARRAY_MAX)
	var many := PackedVector3Array()
	many.resize(65537)
	wide[Mesh.ARRAY_VERTEX] = many
	wide[Mesh.ARRAY_INDEX] = PackedInt32Array([0, 65536, 2])
	var wide_shape := []
	wide_shape.resize(Mesh.ARRAY_MAX)
	wide_shape[Mesh.ARRAY_VERTEX] = many
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, wide, [wide_shape])
	var loose := []
	loose.resize(Mesh.ARRAY_MAX)
	loose[Mesh.ARRAY_VERTEX] = PackedVector3Array([Vector3.ZERO, Vector3.RIGHT, Vector3.UP])
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, loose, [loose])
	var line := []
	line.resize(Mesh.ARRAY_MAX)
	line[Mesh.ARRAY_VERTEX] = PackedVector3Array([Vector3.ZERO, Vector3.RIGHT])
	line[Mesh.ARRAY_INDEX] = PackedInt32Array([0, 1])
	var line_shape := []
	line_shape.resize(Mesh.ARRAY_MAX)
	line_shape[Mesh.ARRAY_VERTEX] = line[Mesh.ARRAY_VERTEX]
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_LINES, line, [line_shape])
	var turned := Draw.reversed(mesh)
	check(indices(turned, 0) == PackedInt32Array([0, 2, 1, 1, 2, 3]), "16-bit indices turn: %s" % indices(turned, 0))
	check(indices(turned, 1) == PackedInt32Array([0, 2, 65536]), "32-bit indices turn: %s" % indices(turned, 1))
	check(indices(turned, 2) == PackedInt32Array([0, 2, 1]), "an unindexed surface turns: %s" % indices(turned, 2))
	check(indices(turned, 3) == PackedInt32Array([0, 1]), "a line stays: %s" % indices(turned, 3))
	var lods: Array = turned._get_surfaces()[0].lods
	var lod := (lods[1] as PackedByteArray)
	check(lods.size() == 2 and lod.decode_u16(0) == 0 and lod.decode_u16(2) == 3 and lod.decode_u16(4) == 1, "a level of detail turns: %s" % [lods])
	check(turned.get_blend_shape_count() == 1 and turned.surface_get_blend_shape_arrays(0)[0][Mesh.ARRAY_VERTEX][3] == Vector3.ONE * 2.0, "the blend shape stays")
