extends SceneTree

## Draws, under lilToon and Poiyomi, a green quad that writes the stencil behind the left half of a nearer red one that
## tests it, and requires the red quad to give way, or to draw, where the test says; a writer of a later render queue
## than the tester's to change nothing; and an alpha-tested writer to draw as opaque.

const AvatarScene = preload("res://addons/avatar_workshop/avatar_scene.gd")
const RenderState = preload("res://addons/avatar_workshop/render_state.gd")
const SIZE := 32
const REPLACE := 2
const NEVER := 1
const EQUAL := 3
const GREATER := 5
const NAMES := {"poiyomi": ["_StencilCompareFunction", "_StencilPassOp"], "liltoon": ["_StencilComp", "_StencilPass"]}
var failures := 0
var background := Color.BLACK


func check(ok: bool, label: String) -> void:
	if not ok:
		printerr("FAIL: " + label)
		failures += 1


func _initialize() -> void:
	run.call_deferred()


func f(v: float) -> Dictionary:
	return {"float": v}


func record(shader: String, queue: int, color: Array, state: Dictionary) -> Dictionary:
	return {"shader": shader, "shaderName": "Test/Toon", "declared": {"_Color": {"color": color}, "_LightingMode": f(5), "_StencilRef": f(150)}.merged(state), "properties": {}, "keywords": [], "renderQueue": queue, "cull": "off", "depthWrite": true, "depthTest": "lessEqual"}


func quad(material: Material, x: float, z: float, width: float) -> MeshInstance3D:
	var q := MeshInstance3D.new()
	q.mesh = QuadMesh.new()
	q.mesh.size = Vector2(width, 2.0)
	q.position = Vector3(x, 0.0, z)
	q.material_override = material
	return q


## The colours left and right of `writer` behind the left half of `tester`.
func draw(writer: Dictionary, tester: Dictionary) -> Array[Color]:
	var records := [writer, tester]
	var packed := {"materials": [StandardMaterial3D.new(), StandardMaterial3D.new()], "textures": [], "cubemaps": []}
	var drawn := [0, 1].map(func(i: int) -> Material: return AvatarScene.Restyler.drawn(packed, i, records[i], RenderState.priorities(records), PackedInt32Array()))
	var view := SubViewport.new()
	view.size = Vector2i(2 * SIZE, SIZE)
	view.render_target_update_mode = SubViewport.UPDATE_ALWAYS
	var env := WorldEnvironment.new()
	env.environment = Environment.new()
	env.environment.background_mode = Environment.BG_COLOR
	env.environment.background_color = background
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
	view.add_child(quad(drawn[0], -1.0, -0.5, 2.0))
	view.add_child(quad(drawn[1], 0.0, 0.5, 4.0))
	root.add_child(view)
	for i in 4:
		await process_frame
	await RenderingServer.frame_post_draw
	var image := view.get_texture().get_image()
	view.free()
	return [image.get_pixel(SIZE / 2, SIZE / 2), image.get_pixel(3 * SIZE / 2, SIZE / 2)]


func red(c: Color) -> bool:
	return c.r > 0.4 and c.g < 0.1


func green(c: Color) -> bool:
	return c.g > 0.4 and c.r < 0.1


func run() -> void:
	for shader: String in NAMES:
		var names: Array = NAMES[shader]
		var writes := {names[1]: f(REPLACE)}
		var writer := record(shader, 2450, [0.0, 1.0, 0.0, 1.0], writes)
		var gives_way := record(shader, 2460, [1.0, 0.0, 0.0, 1.0], {names[0]: f(GREATER)})
		var colors: Array[Color] = await draw(writer, gives_way)
		check(green(colors[0]) and red(colors[1]), "%s: a nearer quad testing `greater` gives way where the stencil holds its reference (%s)" % [shader, colors])
		colors = await draw(writer, record(shader, 2460, [1.0, 0.0, 0.0, 1.0], {names[0]: f(EQUAL)}))
		check(red(colors[0]) and colors[1].r < 0.1, "%s: one testing `equal` draws there alone (%s)" % [shader, colors])
		colors = await draw(record(shader, 3000, [0.0, 1.0, 0.0, 1.0], writes), gives_way)
		check(red(colors[0]) and red(colors[1]), "%s: a writer of a later queue masks nothing (%s)" % [shader, colors])
		colors = await draw(writer, record(shader, 2460, [1.0, 0.0, 0.0, 1.0], {names[0]: f(NEVER)}))
		check(green(colors[0]) and colors[1].r < 0.1, "%s: one testing `never` draws nowhere (%s)" % [shader, colors])
		var cutout := record(shader, 2450, [0.0, 1.0, 0.0, 0.6], writes.merged({"_Cutoff": f(0.5)}))
		cutout.keywords = ["_ALPHATEST_ON"]
		background = Color.BLUE
		var opaque: Color = (await draw(writer, gives_way))[0]
		colors = await draw(cutout, gives_way)
		background = Color.BLACK
		check(colors[0].is_equal_approx(opaque), "%s: an alpha-tested writer draws its colour whole (%s, opaque %s)" % [shader, colors[0], opaque])
		var clear := cutout.merged({"declared": cutout.declared.merged({"_Cutoff": f(0.7)}, true)}, true)
		colors = await draw(clear, gives_way)
		check(red(colors[0]), "%s: one clipped away writes nothing (%s)" % [shader, colors])
		var blended := writer.merged({"blend": {"srcColor": "srcAlpha", "dstColor": "oneMinusSrcAlpha", "srcAlpha": "one", "dstAlpha": "one", "colorOp": "add", "alphaOp": "add"}})
		colors = await draw(blended, gives_way)
		check(green(colors[0]) and red(colors[1]), "%s: a blended writer masks an opaque tester (%s)" % [shader, colors])
		if RenderingServer.get_current_rendering_method() == "mobile":
			var drawn: ShaderMaterial = AvatarScene.Restyler.drawn({"materials": [StandardMaterial3D.new()], "textures": [], "cubemaps": []}, 0, writer, [0] as Array[int], PackedInt32Array())
			check(drawn.shader.code.contains("depth_prepass_alpha"), shader + ": an opaque writer keeps its shadow")
	if failures > 0:
		printerr("%d failures" % failures)
		quit(1)
	else:
		print("stencil_render: ok")
		quit(0)
