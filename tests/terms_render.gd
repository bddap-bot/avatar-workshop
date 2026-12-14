extends SceneTree

## Draws a Poiyomi 6 quad facing away from a white light at its cap, under ambient light of 0.2, with the materials
## recording terms (`RenderState.record_terms`), and checks each term `replay/render.gd`'s AW_TERMS draws in linear light.

const Toon = preload("res://addons/avatar_workshop/toon.gd")
const RenderState = preload("res://addons/avatar_workshop/render_state.gd")
const SIZE := 16
var failures := 0


func check(ok: bool, label: String) -> void:
	if not ok:
		printerr("FAIL: " + label)
		failures += 1


func _initialize() -> void:
	run.call_deferred()


func close(a: Color, b: Color) -> bool:
	return absf(a.r - b.r) < 0.002 and absf(a.g - b.g) < 0.002 and absf(a.b - b.b) < 0.002


func run() -> void:
	RenderState.record_terms()
	var ramp_image := Image.create(64, 1, false, Image.FORMAT_RGBA8)
	ramp_image.fill(Color.WHITE)
	ramp_image.fill_rect(Rect2i(0, 0, 32, 1), Color.BLACK)
	var record := {"shader": "poiyomi", "declared": {"_LightingType": {"float": 0}, "_ShadowStrength": {"float": 0.5}, "_ShadowOffset": {"float": -0.2},
		"_LightingIndirectContribution": {"float": 0}, "_Color": {"color": [0.8, 0.4, 0.2, 1.0]},
		"_ToonRamp": {"texture": {"texture": 0, "tiling": [1, 1], "offset": [0, 0]}}}}
	var view := SubViewport.new()
	view.size = Vector2i(SIZE, SIZE)
	view.use_hdr_2d = true
	view.render_target_update_mode = SubViewport.UPDATE_ALWAYS
	var env := WorldEnvironment.new()
	env.environment = Environment.new()
	env.environment.background_mode = Environment.BG_COLOR
	env.environment.background_color = Color.BLACK
	env.environment.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	env.environment.ambient_light_color = Color(0.2, 0.2, 0.2).linear_to_srgb()
	env.environment.tonemap_mode = Environment.TONE_MAPPER_LINEAR
	RenderState.set_ambient(env.environment)
	view.add_child(env)
	var sun := DirectionalLight3D.new()
	sun.basis = Basis(Vector3.UP, PI)
	view.add_child(sun)
	var camera := Camera3D.new()
	camera.projection = Camera3D.PROJECTION_ORTHOGONAL
	camera.size = 1.0
	camera.position.z = 1.0
	view.add_child(camera)
	camera.current = true
	var quad := MeshInstance3D.new()
	quad.mesh = QuadMesh.new()
	quad.scale = Vector3.ONE * 2.0
	quad.material_override = Toon.material(record, [ImageTexture.create_from_image(ramp_image)], null, 0, false, [])
	view.add_child(quad)
	root.add_child(view)
	var base := Color(0.8, 0.4, 0.2).srgb_to_linear()
	# Half way from the indirect light to the light, as the ramp's first texel at half strength mixes them.
	var lighting := Color(0.6, 0.6, 0.6)
	var expected := [base * lighting.r, lighting, base, Color(0.5, 0.0, 1.0), Color(1, 1, 1), Color.BLACK]
	var labels := ["its colour", "the lit colour over the base colour", "the base colour", "the band, half Lambert facing away and an unshadowed light", "the light's colour", "no emission"]
	for k in expected.size():
		RenderingServer.global_shader_parameter_set(RenderState.TERM_UNIFORM, k)
		for i in 4:
			await process_frame
		await RenderingServer.frame_post_draw
		var image := view.get_texture().get_image()
		var c := image.get_pixel(SIZE / 2, SIZE / 2)
		check(close(c, expected[k]), "term %d draws %s: %s, not %s" % [k, labels[k], c, expected[k]])
	print("terms_render: %s" % ("ok" if failures == 0 else "FAILED"))
	quit(0 if failures == 0 else 1)
