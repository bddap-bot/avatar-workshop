extends SceneTree

## Draws Poiyomi quads facing the camera, black but for their emission, over a synthetic AudioLink texture, and checks
## the emission each AudioLink term gives in linear light: avatar_core's Terms::emission_strength and a matcap's
## intensity and emission adds.

const Toon = preload("res://addons/avatar_workshop/toon.gd")
const RenderState = preload("res://addons/avatar_workshop/render_state.gd")
const SIZE := 16
const VU := 22 * 128 + 8
var failures := 0


func check(ok: bool, label: String) -> void:
	if not ok:
		printerr("FAIL: " + label)
		failures += 1


func _initialize() -> void:
	run.call_deferred()


func f(v: float) -> Dictionary:
	return {"float": v}


func terms(emission: Variant, matcap: Variant, slot := 0) -> Dictionary:
	var emissions := [null, null, null, null]
	emissions[slot] = emission
	var matcaps := [null, null, null, null]
	matcaps[slot] = matcap
	return {"anim_toggle": 1.0, "anim_toggle_property": "_AudioLinkAnimToggle", "smoothing": [0.0, 0.0, 0.0, 0.0], "texels": [0, 128, 256, 384, VU], "emissions": emissions, "matcaps": matcaps}


func emissive(linked: Dictionary, toggle := 1.0) -> Dictionary:
	return {"shader": "poiyomi", "keywords": ["_EMISSION"], "declared": {"_Color": {"color": [0, 0, 0, 1]}, "_EmissionColor": {"color": [1, 1, 1, 1]}, "_EmissionStrength": f(0.25), "_AudioLinkAnimToggle": f(toggle)}, RenderState.AUDIO_LINK_TERMS: linked}


func third(record: Dictionary, renamed: Dictionary) -> Dictionary:
	var declared := {"_Color": {"color": [0, 0, 0, 1]}, "_AudioLinkAnimToggle": f(1)}
	for name: String in renamed:
		declared[renamed[name]] = record.declared[name]
	record.declared = declared
	return record


func run() -> void:
	var image := Image.create(128, 32, false, Image.FORMAT_RF)
	for at: Array in [[0, 0, 0.5], [0, 1, 0.25], [0, 2, 0.5], [0, 3, 0.6], [8, 22, 0.75]]:
		image.set_pixel(at[0], at[1], Color(at[2], 0, 0))
	RenderState.declare_audio_link()
	var playing := ImageTexture.create_from_image(image)
	var absent := ImageTexture.create_from_image(Image.create(1, 1, false, Image.FORMAT_RF))
	var view := SubViewport.new()
	view.size = Vector2i(SIZE, SIZE)
	view.use_hdr_2d = true
	view.render_target_update_mode = SubViewport.UPDATE_ALWAYS
	var env := WorldEnvironment.new()
	env.environment = Environment.new()
	env.environment.background_mode = Environment.BG_COLOR
	env.environment.background_color = Color.BLACK
	env.environment.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	env.environment.ambient_light_color = Color.BLACK
	env.environment.tonemap_mode = Environment.TONE_MAPPER_LINEAR
	RenderState.set_ambient(env.environment)
	view.add_child(env)
	var camera := Camera3D.new()
	camera.projection = Camera3D.PROJECTION_ORTHOGONAL
	camera.size = 1.0
	camera.position.z = 1.0
	view.add_child(camera)
	camera.current = true
	var quad := MeshInstance3D.new()
	quad.mesh = QuadMesh.new()
	quad.scale = Vector3.ONE * 2.0
	view.add_child(quad)
	root.add_child(view)
	var add_multiply := terms({"add": {"band": "bass", "range": [0.0, 0.5]}, "multiply": {"band": "lowMid", "range": [1.0, 3.0]}, "center_out": null}, null)
	var center_out := terms({"add": null, "multiply": null, "center_out": {"band": "treble", "range": [0.0, 1.0], "size": 0.0, "duration": 0.5}}, null)
	var matcap := {"shader": "poiyomi", "keywords": ["POI_MATCAP0"], "declared": {"_Color": {"color": [0, 0, 0, 1]}, "_MatcapColor": {"color": [1, 1, 1, 1]}, "_MatcapReplace": f(0), "_MatcapEmissionStrength": f(0)}, RenderState.AUDIO_LINK_TERMS: terms(null, {"alpha_add": null, "emission_add": {"band": "highMid", "range": [0.0, 2.0]}, "intensity_add": {"band": "volume", "range": [-1.0, 1.0]}})}
	var emission2: Dictionary = third(emissive(terms({"add": {"band": "bass", "range": [0.0, 0.5]}, "multiply": null, "center_out": null}, null, 2)), {"_EmissionColor": "_EmissionColor2", "_EmissionStrength": "_EmissionStrength2"})
	emission2.keywords = ["POI_EMISSION_2"]
	var matcap2: Dictionary = third(matcap.duplicate(true), {"_MatcapColor": "_Matcap3Color", "_MatcapReplace": "_Matcap3Replace", "_MatcapEmissionStrength": "_Matcap3EmissionStrength"})
	matcap2.keywords = ["POI_MATCAP2"]
	matcap2[RenderState.AUDIO_LINK_TERMS] = terms(null, matcap[RenderState.AUDIO_LINK_TERMS].matcaps[0], 2)
	var overridden := add_multiply.duplicate(true)
	overridden.overrides = [1.0, 0.5, 0.0, 0.0]
	var cases := [
		[emissive(add_multiply), 0.75, "the strength plus the bass's add, times the low mids' multiplier: (0.25 + 0.25) * 1.5"],
		[emissive(add_multiply, 0.0), 0.25, "an anim toggle animated off leaves the strength"],
		[emissive(center_out), 0.85, "facing the view, the centre-out reads the treble's newest history: 0.25 + 0.6"],
		[matcap, 1.5, "a matcap's emission add at the high mids, 1, times its intensity plus half the VU: 1.5"],
		[emission2, 0.5, "the third emission's add at the bass: 0.25 + 0.25"],
		[matcap2, 1.5, "the third matcap's adds, as the first's"],
		[emissive(overridden), 0.75, "a world's AudioLink wins over the material's band overrides"],
		[emissive(add_multiply), 0.25, "a world without AudioLink leaves the strength", absent],
		[emissive(overridden), 1.5, "a world without AudioLink reads the band overrides: (0.25 + 0.5) * 2", absent],
	]
	for k in cases.size():
		RenderingServer.global_shader_parameter_set(RenderState.AUDIO_LINK_UNIFORM, cases[k][3] if cases[k].size() > 3 else playing)
		quad.material_override = Toon.material(cases[k][0], [], null, 0, false, [])
		check(quad.material_override.shader.code.contains("#define AUDIO_LINK"), "case %d compiles AudioLink in" % k)
		for i in 4:
			await process_frame
		await RenderingServer.frame_post_draw
		var c := view.get_texture().get_image().get_pixel(SIZE / 2, SIZE / 2)
		var want: float = cases[k][1]
		check(absf(c.r - want) < 0.002 and absf(c.g - want) < 0.002 and absf(c.b - want) < 0.002, "%s: %s, not %s" % [cases[k][2], c, want])
	print("audio_link_render: %s" % ("ok" if failures == 0 else "FAILED"))
	quit(0 if failures == 0 else 1)
