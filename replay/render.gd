extends SceneTree

## godot4 --path . --rendering-method mobile --script replay/render.gd -- RECORDING OUT [color|id] [SEED]
## Plays a reference recording's script on its export through AvatarScene and the core's Replay, and draws it from the
## recording's camera and light at each frame renders.tsv names, into OUT/<the reference's render name>. `id` draws
## each glTF material unlit in a colour naming its index instead, and writes the model's material records to
## OUT/materials.json. SEED draws the particle systems' random values from another seed (`reseed_particles`). With
## AW_TERMS=<n> in the environment the colour pass also draws each render's n terms (`draw_terms`).

const AvatarScene = preload("res://addons/avatar_workshop/avatar_scene.gd")
const Draw = preload("res://replay/draw.gd")
const Reference = preload("res://addons/avatar_workshop/reference.gd")
const RenderState = preload("res://addons/avatar_workshop/render_state.gd")

## Where a blended surface's own alpha reaches this, its slot names the pixel.
const BLENDED_CUTOFF := 0.5

func _init() -> void:
	Engine.time_scale = 0.0
	_run.call_deferred(Array(OS.get_cmdline_user_args()))


func _fail(why: String) -> void:
	printerr(why)
	Draw.rows_down(self)
	quit(1)


func _run(args: Array) -> void:
	if args.size() < 2:
		_fail("usage: render.gd -- RECORDING OUT [color|id] [SEED]")
		return
	var recording: String = args[0]
	var out: String = args[1]
	var spec: Variant = JSON.parse_string(FileAccess.get_file_as_string(recording.path_join("camera.json")))
	if not spec is Dictionary:
		_fail("the recording has no camera.json")
		return
	var renders: Variant = Reference.renders(recording)
	if renders is String:
		_fail(renders)
		return
	var model: Variant = AvatarModel.read(FileAccess.get_file_as_bytes(recording.path_join("avatar.glb")))
	if model is String:
		_fail("refused: %s" % model)
		return
	# A material reads the clock only when built after its first setting.
	RenderState.set_clock(0.0)
	var packed := AvatarScene.pack(model)
	if packed.has("error"):
		_fail(packed.error)
		return
	DirAccess.make_dir_recursive_absolute(out.path_join("render"))
	if args.size() > 2 and not args[2] in ["color", "id"]:
		_fail("the mode %s is neither color nor id" % args[2])
		return
	var id_pass: bool = args.size() > 2 and args[2] == "id"
	var terms := 0
	if not id_pass and OS.get_environment("AW_TERMS") != "":
		if not OS.get_environment("AW_TERMS").is_valid_int() or int(OS.get_environment("AW_TERMS")) < 1:
			_fail("AW_TERMS=%s names no count of terms" % OS.get_environment("AW_TERMS"))
			return
		terms = int(OS.get_environment("AW_TERMS"))
		RenderState.record_terms()
	# The id pass draws without multisampling, as a mix of two slots' colours names neither.
	if not id_pass:
		var samples: Variant = spec.get("msaa")
		if not (samples is float and Draw.MSAA.has(int(samples)) and samples == int(samples)):
			_fail("the recording's camera.json records no sample count Godot draws (msaa %s): record it again" % samples)
			return
		var drawn: int = await Draw.drawn_samples(self, int(samples))
		if drawn == 0:
			_fail("this device draws no %d-sample image, nor one with more samples" % samples)
			return
		root.msaa_3d = Draw.MSAA[drawn]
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
	var lit: Variant = Reference.lighting(spec, recording)
	if lit is String:
		_fail(lit)
		return
	ProjectSettings.set_setting(RenderState.SQUARE_ROOT_SCENE_BUFFER, await Draw.square_root_scene(self))
	RenderState.set_ambient(lit.environment)
	var instance := AvatarScene.instance(packed)
	if instance.has("error"):
		_fail(instance.error)
		return
	var ev: AvatarEvaluator = instance.evaluator
	if args.size() > 3:
		if not (args[3] as String).is_valid_int():
			_fail("the seed %s is no integer" % args[3])
			return
		ev.reseed_particles(int(args[3]))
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
			var refused_stage := _stage(spec, lit, placed.transform)
			if refused_stage != "":
				_fail(refused_stage)
				return
			staged = true
		if not renders.has(f):
			continue
		ev.apply()
		var image: Image = await draw(self, renders[f])
		image.convert(Image.FORMAT_RGB8)
		image.save_png(out.path_join(renders[f].name))
		if terms > 0:
			var refused_terms: String = await draw_terms(self, renders[f], lit.environment, terms, out)
			if refused_terms != "":
				_fail(refused_terms)
				return
		drawn += 1
		if drawn == renders.size():
			break
	if drawn != renders.size():
		_fail("drew %d of the %d renders renders.tsv names" % [drawn, renders.size()])
		return
	print("drew %d renders" % drawn)
	Draw.rows_down(self)
	quit()


## The root viewport's image of `render`, one of `Reference.renders`', drawn with the materials built after the clock's first
## setting at its shader time, once every surface it draws has compiled.
static func draw(tree: SceneTree, render: Dictionary) -> Image:
	RenderState.set_clock(render.time)
	await Draw.settled(tree)
	return Draw.upright(tree)


## Draws `render` `n` times more, as the harness's AW_TERMS does: without multisampling, cleared to black, with
## `RenderState.TERM_UNIFORM` at K, into linear float images `<render>.termK.exr` beside it under `out`. A shader that
## records terms draws its Kth there; any other its colour. A string names an image it could not write.
static func draw_terms(tree: SceneTree, render: Dictionary, env: Environment, n: int, out: String) -> String:
	var samples := tree.root.msaa_3d
	var hdr := tree.root.use_hdr_2d
	var background := env.background_color
	tree.root.msaa_3d = Viewport.MSAA_DISABLED
	tree.root.use_hdr_2d = true
	env.background_color = Color.BLACK
	var refused := ""
	for k in range(1, n + 1):
		RenderingServer.global_shader_parameter_set(RenderState.TERM_UNIFORM, k)
		var image: Image = await draw(tree, render)
		var path := out.path_join("%s.term%d.exr" % [(render.name as String).get_basename(), k])
		if image.save_exr(path) != OK:
			refused = "could not write %s" % path
			break
	RenderingServer.global_shader_parameter_set(RenderState.TERM_UNIFORM, 0)
	tree.root.msaa_3d = samples
	tree.root.use_hdr_2d = hdr
	env.background_color = background
	return refused


## The harness's camera and light, placed once from the avatar root's pose on the first frame, as Unity's stay, the
## camera drawing rows up from the bottom as OpenGL does. A string names what it cannot draw that way.
func _stage(spec: Dictionary, lit: Dictionary, at: Transform3D) -> String:
	root.size = Vector2i(int(spec.width), int(spec.height))
	var stage := Reference.stage(spec, lit, at)
	root.add_child(stage)
	RenderState.set_sun(stage.get_node("sun"))
	var camera: Camera3D = stage.get_node("camera")
	camera.make_current()
	return Draw.rows_up(self, camera, root)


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
