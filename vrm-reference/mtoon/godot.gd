extends SceneTree

## godot4 --path . --rendering-method mobile --script vrm-reference/mtoon/godot.gd -- VRM OUT_DIR VIEWS [id]
## Draws a VRM through AvatarScene at the cameras and lights a reference's views.json resolved, into OUT_DIR/<view>.png.
## `id` draws each material slot unlit in a colour naming its index instead, and writes the model's material records to
## OUT_DIR/materials.json.

const AvatarScene = preload("res://addons/avatar_workshop/avatar_scene.gd")
const MToon = preload("res://addons/avatar_workshop/mtoon.gd")

const SLOT := "shader_type spatial;\nrender_mode unshaded, %s;\nuniform vec4 code : source_color;\nuniform sampler2D tex : hint_default_white;\nuniform vec4 st = vec4(1.0, 1.0, 0.0, 0.0);\nuniform float cutoff = -1.0;\nuniform float alpha = 1.0;\nvoid fragment() {\n\tALBEDO = code.rgb;\n\tvec2 uv = vec2(UV.x, 1.0 - UV.y) * st.xy + st.zw;\n\tif (texture(tex, vec2(uv.x, 1.0 - uv.y)).a * alpha < cutoff) discard;\n}\n"


func _init() -> void:
	_run.call_deferred(Array(OS.get_cmdline_user_args()))


func _run(args: Array) -> void:
	var model: Variant = AvatarModel.read(FileAccess.get_file_as_bytes(args[0]))
	if model is String:
		printerr("refused: ", model)
		quit(1)
		return
	var packed := AvatarScene.pack(model)
	if packed.has("error"):
		printerr(packed.error)
		quit(1)
		return
	var out: String = args[1]
	DirAccess.make_dir_recursive_absolute(out)
	if args.size() > 3 and args[3] == "id":
		packed.materials = _slots(packed)
		var f := FileAccess.open(out.path_join("materials.json"), FileAccess.WRITE)
		f.store_string(JSON.stringify(packed.json.get("materials", [])))
		f.close()
		packed.json = packed.json.duplicate()
		packed.json.erase("materials")
	var square_root: bool = await _square_root_scene()
	print("scene buffer mixes square roots: ", square_root)
	ProjectSettings.set_setting(MToon.SQUARE_ROOT_SCENE_BUFFER, square_root)
	var instance := AvatarScene.instance(packed)
	root.add_child(instance.root)
	instance.evaluator.evaluate(1.0 / 60.0, Transform3D.IDENTITY, [])
	instance.evaluator.apply()
	var spec: Dictionary = JSON.parse_string(FileAccess.get_file_as_string(args[2]))
	var env := Environment.new()
	env.background_mode = Environment.BG_COLOR
	env.background_color = Color(0.5, 0.5, 0.5)
	env.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	env.ambient_light_color = Color(0.25, 0.25, 0.25)
	env.reflected_light_source = Environment.REFLECTION_SOURCE_DISABLED
	env.tonemap_mode = Environment.TONE_MAPPER_LINEAR
	var world := WorldEnvironment.new()
	world.environment = env
	root.add_child(world)
	var camera := Camera3D.new()
	camera.near = 0.05
	camera.far = 50.0
	root.add_child(camera)
	var light := DirectionalLight3D.new()
	root.add_child(light)
	for v: Dictionary in spec.views:
		root.size = Vector2i(int(v.width), int(v.height))
		camera.fov = float(v.fov_vertical)
		camera.look_at_from_position(_vec(v.camera_position), _vec(v.camera_target), _vec(v.camera_up))
		var d := _vec(v.light_travels).normalized()
		light.look_at_from_position(Vector3.ZERO, d, Vector3.UP if absf(d.y) < 0.99 else Vector3.FORWARD)
		for _i in 3:
			await process_frame
		var waited := 0
		while waited < 600 and RenderingServer.viewport_get_render_info(root.get_viewport_rid(), RenderingServer.VIEWPORT_RENDER_INFO_TYPE_VISIBLE, RenderingServer.VIEWPORT_RENDER_INFO_SKIPPED_DRAWS_IN_FRAME) > 0:
			await process_frame
			waited += 1
		for _i in 3:
			await process_frame
		root.get_texture().get_image().save_png(out.path_join(v.name + ".png"))
	quit()


## Whether this engine's scene buffer mixes square roots: white at alpha 0.5 over black reads sRGB 137 there, 188 in
## linear light.
func _square_root_scene() -> bool:
	var probe := Node3D.new()
	var camera := Camera3D.new()
	camera.position.z = 1.0
	probe.add_child(camera)
	for c: Color in [Color.BLACK, Color(1, 1, 1, 0.5)]:
		var quad := MeshInstance3D.new()
		quad.mesh = QuadMesh.new()
		var m := StandardMaterial3D.new()
		m.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
		m.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA if c.a < 1.0 else BaseMaterial3D.TRANSPARENCY_DISABLED
		m.albedo_color = c
		quad.material_override = m
		quad.position.z = 0.1 * (1.0 - c.a)
		probe.add_child(quad)
	root.add_child(probe)
	camera.make_current()
	for _i in 5:
		await process_frame
	var image := root.get_texture().get_image()
	var mixed := image.get_pixel(image.get_width() / 2, image.get_height() / 2).r
	probe.free()
	return mixed < 0.64


static func _vec(a: Array) -> Vector3:
	return Vector3(a[0], a[1], a[2])


## Each slot's flat colour: red and green its index, blue 200; a blended or cut-out slot keeps its holes.
static func _slots(packed: Dictionary) -> Array[Material]:
	var records: Array = packed.json.get("materials", [])
	var shaders := {}
	var out: Array[Material] = []
	for i in (packed.materials as Array).size():
		var r: Dictionary = records[i] if i < records.size() else {}
		var cull := "cull_disabled" if r.get("cull") == "off" else "cull_back"
		if not shaders.has(cull):
			shaders[cull] = Shader.new()
			shaders[cull].code = SLOT % cull
		var m := ShaderMaterial.new()
		m.shader = shaders[cull]
		m.set_shader_parameter("code", Color8(8 + 16 * (i % 16), 8 + 16 * (i / 16), 200))
		var p: Dictionary = r.get("declared", {})
		var mode: Dictionary = p.get("_BlendMode" if r.get("version") == "0.x" else "_AlphaMode", {})
		var cutoff := 0.02 if r.get("blend") is Dictionary else float(p.get("_Cutoff", {}).get("float", 0.5)) if mode.get("float", 0.0) == 1.0 else -1.0
		var t: Variant = p.get("_MainTex", {}).get("texture")
		if cutoff > 0.0 and t is Dictionary and t.get("texture") != null:
			m.set_shader_parameter("tex", packed.textures[int(t.texture)])
			m.set_shader_parameter("st", Vector4(t.tiling[0], t.tiling[1], t.offset[0], t.offset[1]))
			m.set_shader_parameter("cutoff", cutoff)
			m.set_shader_parameter("alpha", float(p.get("_Color", {"color": [1, 1, 1, 1]}).color[3]))
		out.append(m)
	return out
