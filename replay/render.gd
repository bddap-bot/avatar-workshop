extends SceneTree

## godot4 --path . --rendering-method mobile --script replay/render.gd -- RECORDING OUT [id]
## Plays a reference recording's script on its export through AvatarScene and the core's Replay, and draws it from the
## recording's camera and light at each frame renders.tsv names, into OUT/<the reference's render name>. `id` draws
## each glTF material unlit in a colour naming its index instead, and writes the model's material records to
## OUT/materials.json.

const AvatarScene = preload("res://addons/avatar_workshop/avatar_scene.gd")
const Draw = preload("res://replay/draw.gd")
const RenderState = preload("res://addons/avatar_workshop/render_state.gd")

## Where a blended surface's own alpha reaches this, its slot names the pixel.
const BLENDED_CUTOFF := 0.5

## The colour pass draws with the harness's sample count; the id pass without, as a mix of two slots' colours names
## neither.
const MSAA := {1: Viewport.MSAA_DISABLED, 2: Viewport.MSAA_2X, 4: Viewport.MSAA_4X, 8: Viewport.MSAA_8X}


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
	var spec: Variant = JSON.parse_string(FileAccess.get_file_as_string(recording.path_join("camera.json")))
	if not spec is Dictionary:
		_fail("the recording has no camera.json")
		return
	var renders := {}
	for line in FileAccess.get_file_as_string(recording.path_join("renders.tsv")).split("\n", false):
		var r := line.split("\t")
		renders[int(r[1])] = r[0]
	if renders.is_empty():
		_fail("the recording's renders.tsv names no render")
		return
	var model: Variant = AvatarModel.read(FileAccess.get_file_as_bytes(recording.path_join("avatar.glb")))
	if model is String:
		_fail("refused: %s" % model)
		return
	var packed := AvatarScene.pack(model)
	if packed.has("error"):
		_fail(packed.error)
		return
	DirAccess.make_dir_recursive_absolute(out.path_join("render"))
	var id_pass: bool = args.size() > 2 and args[2] == "id"
	if not id_pass:
		var samples: Variant = spec.get("msaa")
		if not (samples is float and MSAA.has(int(samples)) and samples == int(samples)):
			_fail("the recording's camera.json records no sample count Godot draws (msaa %s): record it again" % samples)
			return
		root.msaa_3d = MSAA[int(samples)]
	else:
		if (packed.materials as Array).size() > Draw.SLOTS:
			_fail("%d materials: the id pass names at most %d" % [(packed.materials as Array).size(), Draw.SLOTS])
			return
		packed.materials = _slots(packed.materials)
		var f := FileAccess.open(out.path_join("materials.json"), FileAccess.WRITE)
		f.store_string(JSON.stringify(packed.json.get("materials", [])))
		f.close()
		packed.json = packed.json.duplicate()
		packed.json.erase("materials")
	ProjectSettings.set_setting(RenderState.SQUARE_ROOT_SCENE_BUFFER, await Draw.square_root_scene(self))
	var instance := AvatarScene.instance(packed)
	if instance.has("error"):
		_fail(instance.error)
		return
	var ev: AvatarEvaluator = instance.evaluator
	var refused: String = ev.replay(recording)
	if refused != "":
		_fail(refused)
		return
	var placed := Node3D.new()
	placed.add_child(instance.root)
	root.add_child(placed)
	var staged := false
	var drawn := 0
	while true:
		var f: Variant = ev.step()
		if f is String:
			_fail(f)
			return
		if f == null:
			break
		placed.transform = ev.replay_root()
		if not staged:
			_stage(spec, placed.transform)
			staged = true
		if not renders.has(f):
			continue
		ev.apply()
		await Draw.settled(self)
		var image := root.get_texture().get_image()
		image.convert(Image.FORMAT_RGB8)
		image.save_png(out.path_join(renders[f]))
		drawn += 1
	if drawn != renders.size():
		_fail("drew %d of the %d renders renders.tsv names" % [drawn, renders.size()])
		return
	print("drew %d renders" % drawn)
	quit()


## The harness's camera and light, placed once from the avatar root's pose on the first frame, as Unity's stay.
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


## Each glTF material as its id slot; a cut-out or blended one keeps its texture's holes.
static func _slots(materials: Array) -> Array[Material]:
	var out: Array[Material] = []
	for i in materials.size():
		var source := materials[i] as BaseMaterial3D
		var two_sided := source != null and source.cull_mode == BaseMaterial3D.CULL_DISABLED
		if source != null and source.albedo_texture != null and source.transparency != BaseMaterial3D.TRANSPARENCY_DISABLED:
			var scissor := source.transparency == BaseMaterial3D.TRANSPARENCY_ALPHA_SCISSOR
			var st := Vector4(source.uv1_scale.x, source.uv1_scale.y, source.uv1_offset.x, source.uv1_offset.y)
			out.append(Draw.slot(i, two_sided, source.albedo_texture, st, source.alpha_scissor_threshold if scissor else BLENDED_CUTOFF, source.albedo_color.a))
		else:
			out.append(Draw.slot(i, two_sided))
	return out
