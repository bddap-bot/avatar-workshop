extends SceneTree

## Draws, behind a nearer opaque quad, two quads side by side under each shader family's record and the glTF fallback,
## the left recording depth test `always` and the right `lessEqual`, and checks that the left one draws over the nearer
## quad and the right one does not; each record testing always writes depth where it records so and sorts in its
## render queue's order, a plug's shader keeps that test and write, and Poiyomi's outline tests depth by its own `_OutlineZTest`.

const AvatarScene = preload("res://addons/avatar_workshop/avatar_scene.gd")
const RenderState = preload("res://addons/avatar_workshop/render_state.gd")
const Toon = preload("res://addons/avatar_workshop/toon.gd")
const Sps = preload("res://addons/avatar_workshop/sps.gd")
const SIZE := 32
const RED := Color(1, 0, 0)
var failures := 0


func check(ok: bool, label: String) -> void:
	if not ok:
		printerr("FAIL: " + label)
		failures += 1


func _initialize() -> void:
	run.call_deferred()


func f(v: float) -> Dictionary:
	return {"float": v}


func record(shader: String, shader_name: String, declared: Dictionary, test: String, extra := {}) -> Dictionary:
	return {"shader": shader, "shaderName": shader_name, "declared": declared.merged({"_Color": {"color": [0.0, 1.0, 0.0, 1.0]}}), "properties": {}, "keywords": [], "renderQueue": 2000, "cull": "off", "depthWrite": true, "depthTest": test}.merged(extra)


## Whether `m` writes depth wherever it draws.
func writes_depth(m: Material) -> bool:
	if m is BaseMaterial3D:
		return m.depth_draw_mode == BaseMaterial3D.DEPTH_DRAW_ALWAYS
	return m is ShaderMaterial and m.shader.code.contains("depth_draw_always")


func outline_tests_always(outline_test: float) -> bool:
	var r := record("poiyomi", "Test/Toon", {"_LightingMode": f(5), "_EnableOutlines": f(1), "_LineWidth": f(1), "_OutlineZTest": f(outline_test)}, "always")
	var m: ShaderMaterial = Toon.material(r, [], null, -2, false, [])
	return m.next_pass.shader.code.contains("depth_test_disabled")


func quad(material: Material, x: float, z: float, width: float) -> MeshInstance3D:
	var q := MeshInstance3D.new()
	q.mesh = QuadMesh.new()
	q.mesh.size = Vector2(width, 2.0)
	q.position = Vector3(x, 0.0, z)
	q.material_override = material
	return q


## The image of the drawn records `always` (left) and `less_equal` (right) behind an unshaded red quad.
func draw(always: Material, less_equal: Material) -> Image:
	var view := SubViewport.new()
	view.size = Vector2i(2 * SIZE, SIZE)
	view.render_target_update_mode = SubViewport.UPDATE_ALWAYS
	var env := WorldEnvironment.new()
	env.environment = Environment.new()
	env.environment.background_mode = Environment.BG_COLOR
	env.environment.background_color = Color.BLACK
	env.environment.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	env.environment.ambient_light_color = Color.WHITE
	view.add_child(env)
	view.add_child(DirectionalLight3D.new())
	var camera := Camera3D.new()
	camera.projection = Camera3D.PROJECTION_ORTHOGONAL
	camera.size = 2.0
	camera.position.z = 2.0
	view.add_child(camera)
	camera.current = true
	var red := StandardMaterial3D.new()
	red.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	red.albedo_color = RED
	view.add_child(quad(red, 0.0, 0.5, 4.0))
	view.add_child(quad(always, -1.0, -0.5, 2.0))
	view.add_child(quad(less_equal, 1.0, -0.5, 2.0))
	root.add_child(view)
	for i in 4:
		await process_frame
	await RenderingServer.frame_post_draw
	var image := view.get_texture().get_image()
	view.free()
	return image


func run() -> void:
	var families := {
		"glTF fallback": ["unknown", "Test/Plain", {}],
		"Poiyomi": ["poiyomi", "Test/Toon", {"_LightingMode": f(5)}],
		"lilToon": ["liltoon", "Test/Lil", {}],
		"Unity particles": ["particles", "Particles/Standard Unlit", {}],
		"MToon": ["mtoon", "VRM/MToon", {}, {"version": "0.x"}],
		"VRChat Toon Standard": ["vrchat-mobile", "VRChat/Mobile/Toon Standard", {}],
	}
	for name: String in families:
		var family: Array = families[name]
		var extra: Dictionary = family[3] if family.size() > 3 else {}
		var records := [record(family[0], family[1], family[2], "always", extra), record(family[0], family[1], family[2], "lessEqual", extra)]
		var packed := {"materials": [StandardMaterial3D.new(), StandardMaterial3D.new()], "textures": [], "cubemaps": []}
		var priorities := RenderState.priorities(records)
		var drawn := [0, 1].map(func(i: int) -> Material: return AvatarScene.Restyler.drawn(packed, i, records[i], priorities, PackedInt32Array()))
		var image: Image = await draw(drawn[0], drawn[1])
		var left := image.get_pixel(SIZE / 2, SIZE / 2)
		var right := image.get_pixel(3 * SIZE / 2, SIZE / 2)
		check(left.g > 0.5 and left.r < 0.1, "%s: a record that always passes draws over the nearer quad (%s)" % [name, left])
		check(right.is_equal_approx(RED), "%s: a record that tests less-or-equal stays behind it (%s)" % [name, right])
		check(writes_depth(drawn[0]), "%s: a record that always passes writes the depth it records" % name)
		check(drawn[0].render_priority == priorities[0] and priorities[0] < 0, "%s: and sorts by its render queue (%d)" % [name, drawn[0].render_priority])
	var plug := Sps.standard(RenderState.apply(record("unknown", "Test/Plain", {}, "always"), StandardMaterial3D.new(), -2))
	check(plug.shader.code.contains("depth_test_disabled") and writes_depth(plug), "a plug's shader keeps its record's depth test and depth write")
	check(not outline_tests_always(4) and outline_tests_always(8) and outline_tests_always(0), "Poiyomi's outline tests depth by its own _OutlineZTest")
	if failures > 0:
		printerr("%d failures" % failures)
		quit(1)
	else:
		print("depth_test_render: all passed")
		quit(0)
