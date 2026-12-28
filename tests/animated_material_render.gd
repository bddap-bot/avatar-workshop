extends SceneTree

## Draws the synthetic fixture's body under each shader family's record and under the glTF fallback, with its first
## clip binding `_Color.r` to 0.5 on the body's renderer and swapping the material its one visible slot draws, and
## checks the drawn pixels against the body drawn with a record that saves that colour, and apart from the body drawn
## with the colour the record saves unbound.

const AvatarScene = preload("res://addons/avatar_workshop/avatar_scene.gd")
const RenderState = preload("res://addons/avatar_workshop/render_state.gd")
const FIXTURE := "res://avatar-core/fixtures/synthetic.glb"
const SIZE := 96
const SAVED := "[1.0,0.9,0.8,1.0]"
const ANIMATED := "[0.5,0.9,0.8,1.0]"
const BINDING := "\"property\":\"_Color.r\""
const UNBOUND := "\"property\":\"_Unbound.r\""
var failures := 0


func check(ok: bool, label: String) -> void:
	if not ok:
		printerr("FAIL: " + label)
		failures += 1


func _initialize() -> void:
	run.call_deferred()


## The synthetic fixture with each of `edits`' keys, which it must hold, replaced by its value.
func edited(edits: Dictionary) -> AvatarModel:
	var glb := FileAccess.get_file_as_bytes(FIXTURE)
	var length := glb.decode_u32(12)
	var source := glb.slice(20, 20 + length).get_string_from_utf8()
	for o: String in edits:
		check(source.contains(o), "the synthetic fixture holds %s" % o)
		source = source.replace(o, edits[o])
	var text := source.to_utf8_buffer()
	while text.size() % 4 != 0:
		text.append(0x20)
	var out := glb.slice(0, 20) + text + glb.slice(20 + length)
	out.encode_u32(8, out.size())
	out.encode_u32(12, text.size())
	var model: Variant = AvatarModel.read(out)
	check(model is AvatarModel, "the edited synthetic fixture reads: %s" % [model])
	return model if model is AvatarModel else null


## The edits that draw the body's two slots with material `index`, the second as the first clip swaps it in for another,
## whose record (`shader_name` names it, renamed `drawn_as` where that is given) saves `_Color` as `colour` and draws
## both faces, as the body's one triangle faces away from the camera.
func family(index: int, shader_name: String, drawn_as: String, colour: String) -> Dictionary:
	var edits := {
		"\"node\":1,\"enabled\":true,\"materials\":[0,1]": "\"node\":1,\"enabled\":true,\"materials\":[%d,%d]" % [index, (index + 1) % 6],
		"{\"renderer\":1,\"slot\":1,\"keys\":[{\"time\":0.0,\"material\":2}]}": "{\"renderer\":1,\"slot\":1,\"keys\":[{\"time\":0.0,\"material\":%d}]}" % index,
	}
	if index == 0:
		edits["[1.0,0.8999999761581421,0.800000011920929,1.0]"] = colour
	else:
		var saved := "{\"color\":%s}" % colour
		var queue := 3000 if index == 1 else 2000
		var tail := "\"keywords\":[],\"renderQueue\":%d,\"cull\":" % queue
		var shader := "\"shaderName\":\"%s\"" % (drawn_as if drawn_as != "" else shader_name)
		var old := "\"shaderName\":\"%s\",\"properties\":{},\"declared\":{},%s\"%s\"" % [shader_name, tail, "front" if index == 2 else "back"]
		edits[old] = "%s,\"properties\":{\"_Color\":%s},\"declared\":{\"_Color\":%s},%s\"off\"" % [shader, saved, saved, tail]
		if shader_name == "Custom/Sparkles":
			edits["\"shader\":\"unknown\""] = "\"shader\":\"particles\""
	return edits


## The body of `model` drawn after one frame, lit by one light and an ambient light, filling a view whose background
## is black.
func draw(model: AvatarModel) -> Image:
	var opened := AvatarScene.instance(AvatarScene.pack(model))
	var body: Node3D = opened.root
	var ev: AvatarEvaluator = opened.evaluator
	var view := SubViewport.new()
	view.size = Vector2i(SIZE, SIZE)
	view.render_target_update_mode = SubViewport.UPDATE_ALWAYS
	var env := WorldEnvironment.new()
	env.environment = Environment.new()
	env.environment.background_mode = Environment.BG_COLOR
	env.environment.background_color = Color.BLACK
	env.environment.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	env.environment.ambient_light_color = Color(0.3, 0.3, 0.3)
	RenderState.set_ambient(env.environment)
	view.add_child(env)
	var sun := DirectionalLight3D.new()
	sun.rotation = Vector3(-0.5, 0.3, 0)
	view.add_child(sun)
	view.add_child(body)
	root.add_child(view)
	ev.evaluate(1.0 / 60.0, Transform3D.IDENTITY, [])
	ev.apply()
	var bounds := AABB()
	var first := true
	for m: MeshInstance3D in body.find_children("*", "MeshInstance3D", true, false):
		var b := m.global_transform * m.get_aabb()
		bounds = b if first else bounds.merge(b)
		first = false
	var camera := Camera3D.new()
	camera.projection = Camera3D.PROJECTION_ORTHOGONAL
	camera.size = maxf(bounds.size.x, bounds.size.y) * 1.1
	camera.position = bounds.get_center() + Vector3(0, 0, bounds.size.z + 1.0)
	view.add_child(camera)
	camera.current = true
	for i in 4:
		await process_frame
	await RenderingServer.frame_post_draw
	var image := view.get_texture().get_image()
	view.free()
	return image


## The mean absolute difference of two images' channels, and the share of pixels that are not background in `a`.
func difference(a: Image, b: Image) -> Vector2:
	var sum := 0.0
	var covered := 0
	for y in SIZE:
		for x in SIZE:
			var p := a.get_pixel(x, y)
			var q := b.get_pixel(x, y)
			sum += absf(p.r - q.r) + absf(p.g - q.g) + absf(p.b - q.b)
			covered += int(p.r + p.g + p.b > 0.0)
	return Vector2(sum / (3.0 * SIZE * SIZE), float(covered) / (SIZE * SIZE))


func run() -> void:
	# Each material of the fixture, its record's shader, and the shader it is drawn as where that differs.
	var families := [[0, "poiyomi", ""], [1, "lilToon/Transparent", ""], [2, "VRM/MToon", ""], [3, "VRChat/Mobile/Toon Lit", ""],
		[3, "VRChat/Mobile/Toon Lit", "VRChat/Mobile/Toon Standard"], [4, "Standard", ""], [5, "Custom/Sparkles", "Particles/Standard Unlit"]]
	for f: Array in families:
		var index: int = f[0]
		var shader_name: String = f[2] if f[2] != "" else f[1]
		var animated := await draw(edited(family(index, f[1], f[2], SAVED)))
		var saved_edits := family(index, f[1], f[2], ANIMATED)
		saved_edits[BINDING] = UNBOUND
		var saved := await draw(edited(saved_edits))
		var plain_edits := family(index, f[1], f[2], SAVED)
		plain_edits[BINDING] = UNBOUND
		var plain := await draw(edited(plain_edits))
		if OS.has_environment("AW_DEBUG_DIR"):
			for pair: Array in [["animated", animated], ["saved", saved], ["plain", plain]]:
				(pair[1] as Image).save_png("%s/%d-%s.png" % [OS.get_environment("AW_DEBUG_DIR"), index, pair[0]])
		var same := difference(animated, saved)
		var apart := difference(plain, saved)
		check(same.y > 0.05, "%s: the body covers %.3f of the view" % [shader_name, same.y])
		check(apart.x > 0.002, "%s: the saved colour's red channel changes the body as drawn: %.5f" % [shader_name, apart.x])
		check(same.x < apart.x / 20.0, "%s: the animated colour draws as the record saving it does: %.5f, against %.5f unbound" % [shader_name, same.x, apart.x])
		print("%s: animated against saved %.5f, unbound against saved %.5f, cover %.3f" % [shader_name, same.x, apart.x, same.y])
	await multipliers()
	outlines()
	smoothness()
	layers()
	print("animated_material_render: %s" % ("ok" if failures == 0 else "%d failed" % failures))
	quit(1 if failures else 0)


## A bound Poiyomi multiplier the record saves at one draws as the record saving the clip's value does.
func multipliers() -> void:
	var saving := func(property: String, value: float, bound: String) -> Image:
		return await draw(edited({
			"\"declared\":{\"_ClearCoatFallback\"": "\"declared\":{\"%s\":{\"float\":%s},\"_ClearCoatFallback\"" % [property, value],
			"\"property\":\"_Color.r\"},\"curve\":{\"keys\":[{\"time\":0.0,\"value\":0.5,": "\"property\":\"%s\"},\"curve\":{\"keys\":[{\"time\":0.0,\"value\":0.25," % bound,
		}))
	for property: String in ["_PPFinalColorMultiplier", "_PPLightingMultiplier"]:
		var animated: Image = await saving.call(property, 1.0, property)
		var saved: Image = await saving.call(property, 0.25, "_Unbound")
		var plain: Image = await saving.call(property, 1.0, "_Unbound")
		var same := difference(animated, saved)
		var apart := difference(plain, saved)
		check(same.x < apart.x / 20.0 and apart.x > 0.002, "a bound %s draws as the record saving it does: %.5f, against %.5f unbound" % [property, same.x, apart.x])


## A bound outline width reaches the outline pass, though the record saves none, and a zero width leaves the material
## no outline, as a record saving it draws none: the body's Poiyomi record with its outline on, its first clip binding
## `_LineWidth` in place of `_Color.r`.
func outlines() -> void:
	for pair: Vector2 in [Vector2(1, 0), Vector2(1, 2), Vector2(0, 2)]:
		var width := pair.y
		var edits := {
			"\"property\":\"_Color.r\"},\"curve\":{\"keys\":[{\"time\":0.0,\"value\":0.5,": "\"property\":\"_LineWidth\"},\"curve\":{\"keys\":[{\"time\":0.0,\"value\":%s," % width,
			"\"declared\":{\"_ClearCoatFallback\"": "\"declared\":{\"_EnableOutlines\":{\"float\":1},\"_LineWidth\":{\"float\":%s},\"_ClearCoatFallback\"" % pair.x,
		}
		var opened := AvatarScene.instance(AvatarScene.pack(edited(edits)))
		var body: Node = opened.root
		root.add_child(body)
		var ev: AvatarEvaluator = opened.evaluator
		ev.evaluate(1.0 / 60.0, Transform3D.IDENTITY, [])
		ev.apply()
		var meshes := body.find_children("Body", "MeshInstance3D", true, false)
		var drawn := (meshes[0] as MeshInstance3D).get_surface_override_material(0) as ShaderMaterial if meshes.size() == 1 else null
		var outline := drawn.next_pass as ShaderMaterial if drawn else null
		if width > 0.0:
			var drawn_width: Variant = outline.get_shader_parameter("outline_width") if outline else null
			check(drawn_width is float and is_equal_approx(drawn_width, width / 100.0), "a bound width of %s over a saved %s reaches the outline: %s" % [width, pair.x, drawn_width])
		else:
			check(drawn != null and outline == null, "a bound outline width of 0 draws no outline")
		body.free()


## A bound toggle switches a lilToon layer its record saves off, and one it saves on.
func layers() -> void:
	for value: int in [0, 1]:
		var edits := family(1, "lilToon/Transparent", "", SAVED)
		edits["\"declared\":{\"_Color\":{\"color\":%s}}" % SAVED] = "\"declared\":{\"_Color\":{\"color\":%s},\"_UseMain2ndTex\":{\"float\":%d}}" % [SAVED, 1 - value]
		edits["\"property\":\"_Color.r\"},\"curve\":{\"keys\":[{\"time\":0.0,\"value\":0.5,"] = "\"property\":\"_UseMain2ndTex\"},\"curve\":{\"keys\":[{\"time\":0.0,\"value\":%d," % value
		var opened := AvatarScene.instance(AvatarScene.pack(edited(edits)))
		var body: Node = opened.root
		root.add_child(body)
		opened.evaluator.evaluate(1.0 / 60.0, Transform3D.IDENTITY, [])
		opened.evaluator.apply()
		var drawn := (body.find_children("Body", "MeshInstance3D", true, false)[0] as MeshInstance3D).get_surface_override_material(0) as ShaderMaterial
		check(drawn != null and drawn.shader.code.contains("#define LIL_LAYER\n") == (value == 1), "a bound toggle of %d switches lilToon's second layer" % value)
		body.free()


## A bound `_Glossiness` reaches the roughness the fallback draws a Standard record with, over the smoothness it saves.
func smoothness() -> void:
	var edits := family(4, "Standard", "", SAVED)
	edits["\"declared\":{\"_Color\":{\"color\":%s}}" % SAVED] = "\"declared\":{\"_Color\":{\"color\":%s},\"_Glossiness\":{\"float\":0.5}}" % SAVED
	edits["\"property\":\"_Color.r\"},\"curve\":{\"keys\":[{\"time\":0.0,\"value\":0.5,"] = "\"property\":\"_Glossiness\"},\"curve\":{\"keys\":[{\"time\":0.0,\"value\":0.25,"
	var opened := AvatarScene.instance(AvatarScene.pack(edited(edits)))
	var body: Node = opened.root
	root.add_child(body)
	var ev: AvatarEvaluator = opened.evaluator
	ev.evaluate(1.0 / 60.0, Transform3D.IDENTITY, [])
	ev.apply()
	var meshes := body.find_children("Body", "MeshInstance3D", true, false)
	var drawn := (meshes[0] as MeshInstance3D).get_surface_override_material(0) as BaseMaterial3D if meshes.size() == 1 else null
	check(drawn != null and is_equal_approx(drawn.roughness, 0.75), "a bound smoothness of 0.25 over a saved 0.5 draws the Standard fallback at roughness 0.75: %s" % [drawn.roughness if drawn else null])
	body.free()
