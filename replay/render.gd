extends SceneTree

## godot4 --path . --rendering-method mobile --script replay/render.gd -- RECORDING OUT [id]
## Plays a reference recording's script on its export through AvatarScene and the core's Replay, and draws it from the
## recording's camera and light at each frame renders.tsv names, into OUT/<the reference's render name>. `id` draws
## each glTF material unlit in a colour naming its index instead, and writes the model's material records to
## OUT/materials.json.

const AvatarScene = preload("res://addons/avatar_workshop/avatar_scene.gd")

const SLOT := "shader_type spatial;\nrender_mode unshaded, %s;\nuniform vec4 code : source_color;\nuniform sampler2D tex : hint_default_white;\nuniform vec4 st = vec4(1.0, 1.0, 0.0, 0.0);\nuniform float cutoff = -1.0;\nuniform float alpha = 1.0;\nvoid fragment() {\n\tALBEDO = code.rgb;\n\tif (texture(tex, UV * st.xy + st.zw).a * alpha < cutoff) discard;\n}\n"
## Where a blended surface's own alpha reaches this, its slot names the pixel.
const BLENDED_CUTOFF := 0.5
const STILL_MS := 2000


func _init() -> void:
	_run.call_deferred(Array(OS.get_cmdline_user_args()))


func _fail(why: String) -> void:
	printerr(why)
	quit(1)


func _run(args: Array) -> void:
	if args.size() < 2:
		_fail("usage: render.gd -- RECORDING OUT [id]")
		return
	var recording: String = args[0]
	var out: String = args[1]
	var model: Variant = AvatarModel.read(FileAccess.get_file_as_bytes(recording.path_join("avatar.glb")))
	if model is String:
		_fail("refused: %s" % model)
		return
	var packed := AvatarScene.pack(model)
	if packed.has("error"):
		_fail(packed.error)
		return
	DirAccess.make_dir_recursive_absolute(out.path_join("render"))
	if args.size() > 2 and args[2] == "id":
		if (packed.materials as Array).size() > 256:
			_fail("%d materials: the id pass names at most 256" % (packed.materials as Array).size())
			return
		packed.materials = _slots(packed.materials)
		var f := FileAccess.open(out.path_join("materials.json"), FileAccess.WRITE)
		f.store_string(JSON.stringify(packed.json.get("materials", [])))
		f.close()
		packed.json = packed.json.duplicate()
		packed.json.erase("materials")
	var instance := AvatarScene.instance(packed)
	if instance.has("error"):
		_fail(instance.error)
		return
	var refused: String = instance.evaluator.replay(model, recording)
	if refused != "":
		_fail(refused)
		return
	var renders := {}
	for line in FileAccess.get_file_as_string(recording.path_join("renders.tsv")).split("\n", false):
		var r := line.split("\t")
		renders[int(r[1])] = r[0]
	var track := FileAccess.get_file_as_string(recording.path_join("track.tsv")).split("\n", false)
	var first_root := _unity(track[1].split("\t")[1])
	var placed := Node3D.new()
	placed.add_child(instance.root)
	root.add_child(placed)
	_stage(JSON.parse_string(FileAccess.get_file_as_string(recording.path_join("camera.json"))), first_root)
	var roots := {}
	for row in track.slice(1):
		var r := row.split("\t")
		roots[int(r[0])] = r[1]
	var drawn := 0
	while true:
		var f: int = instance.evaluator.step()
		if f < 0:
			break
		if roots.has(f):
			placed.transform = _unity(roots[f])
		if not renders.has(f):
			continue
		instance.evaluator.apply()
		await _settled()
		var image := root.get_texture().get_image()
		image.convert(Image.FORMAT_RGB8)
		image.save_png(out.path_join(renders[f]))
		drawn += 1
	if drawn != renders.size():
		_fail("drew %d of the %d renders renders.tsv names" % [drawn, renders.size()])
		return
	print("drew %d renders" % drawn)
	quit()


## Godot compiles a surface's pipeline on its first draw and leaves the surface out until it is ready: an engine that
## counts the draws it skipped is waited on until there are none, another for a still image over STILL_MS.
func _settled() -> void:
	for _i in 3:
		await process_frame
	var viewport := root.get_viewport_rid()
	if ClassDB.class_has_integer_constant("RenderingServer", "VIEWPORT_RENDER_INFO_SKIPPED_DRAWS_IN_FRAME"):
		var skipped: int = ClassDB.class_get_integer_constant("RenderingServer", "VIEWPORT_RENDER_INFO_SKIPPED_DRAWS_IN_FRAME")
		var waited := 0
		while waited < 600 and RenderingServer.viewport_get_render_info(viewport, RenderingServer.VIEWPORT_RENDER_INFO_TYPE_VISIBLE, skipped) > 0:
			await process_frame
			waited += 1
	else:
		var last := PackedByteArray()
		var still := Time.get_ticks_msec()
		while Time.get_ticks_msec() - still < STILL_MS:
			await process_frame
			var now := root.get_texture().get_image().get_data()
			if now != last:
				last = now
				still = Time.get_ticks_msec()
	for _i in 3:
		await process_frame


## The harness's camera and light, placed once from the avatar root's pose when it set them up, as Unity's stay.
func _stage(spec: Dictionary, at: Transform3D) -> void:
	root.size = Vector2i(int(spec.width), int(spec.height))
	var env := Environment.new()
	env.background_mode = Environment.BG_COLOR
	env.background_color = _color(spec.background)
	env.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	env.ambient_light_color = _color(spec.ambient)
	env.reflected_light_source = Environment.REFLECTION_SOURCE_DISABLED
	env.tonemap_mode = Environment.TONE_MAPPER_LINEAR
	var world := WorldEnvironment.new()
	world.environment = env
	root.add_child(world)
	var camera := Camera3D.new()
	camera.fov = float(spec.fov_vertical)
	camera.near = 0.05
	camera.far = 50.0
	var p: Array = spec.position
	# A Unity camera looks down its +Z, a Godot one down its -Z.
	camera.transform = at * Transform3D(_turn(spec.rotation_euler) * Basis(Vector3.UP, PI), Vector3(-p[0], p[1], p[2]))
	root.add_child(camera)
	camera.make_current()
	var light := DirectionalLight3D.new()
	light.light_energy = float(spec.light_intensity)
	light.basis = at.basis * Basis.looking_at(_turn(spec.light_euler) * Vector3.BACK)
	root.add_child(light)


static func _color(rgb: Array) -> Color:
	return Color(rgb[0], rgb[1], rgb[2])


## Unity's Euler degrees, applied Z, then X, then Y, in these axes (X mirrored).
static func _turn(euler: Array) -> Basis:
	var q := Quaternion.from_euler(Vector3(deg_to_rad(euler[0]), deg_to_rad(euler[1]), deg_to_rad(euler[2])))
	return Basis(Quaternion(q.x, -q.y, -q.z, q.w))


## `px,py,pz,qx,qy,qz,qw` in Unity's axes.
static func _unity(field: String) -> Transform3D:
	var v := field.split_floats(",")
	return Transform3D(Basis(Quaternion(v[3], -v[4], -v[5], v[6]).normalized()), Vector3(-v[0], v[1], v[2]))


## Each glTF material's flat colour: red and green its index, blue 200; a cut-out or blended one keeps its holes.
static func _slots(materials: Array) -> Array[Material]:
	var shaders := {}
	var out: Array[Material] = []
	for i in materials.size():
		var source := materials[i] as BaseMaterial3D
		var cull := "cull_disabled" if source != null and source.cull_mode == BaseMaterial3D.CULL_DISABLED else "cull_back"
		if not shaders.has(cull):
			shaders[cull] = Shader.new()
			shaders[cull].code = SLOT % cull
		var m := ShaderMaterial.new()
		m.shader = shaders[cull]
		m.set_shader_parameter("code", Color8(8 + 16 * (i % 16), 8 + 16 * (i / 16), 200))
		if source != null and source.albedo_texture != null and source.transparency != BaseMaterial3D.TRANSPARENCY_DISABLED:
			var scissor := source.transparency == BaseMaterial3D.TRANSPARENCY_ALPHA_SCISSOR
			m.set_shader_parameter("tex", source.albedo_texture)
			m.set_shader_parameter("st", Vector4(source.uv1_scale.x, source.uv1_scale.y, source.uv1_offset.x, source.uv1_offset.y))
			m.set_shader_parameter("cutoff", source.alpha_scissor_threshold if scissor else BLENDED_CUTOFF)
			m.set_shader_parameter("alpha", source.albedo_color.a)
		out.append(m)
	return out
