extends SceneTree

## godot4 --path . --rendering-method mobile --script replay/render.gd -- RECORDING OUT [color|id] [SEED]
## Plays a reference recording's script on its export through AvatarScene and the core's Replay, and draws it from the
## recording's camera and light at each frame renders.tsv names, into OUT/<the reference's render name>. `id` draws
## each glTF material unlit in a colour naming its index instead, and writes the model's material records to
## OUT/materials.json. SEED draws the particle systems' random values from another seed (`reseed_particles`). With
## AW_TERMS=<n> in the environment the colour pass also draws each render's n terms (`draw_terms`).

const AvatarScene = preload("res://addons/avatar_workshop/avatar_scene.gd")
const Draw = preload("res://replay/draw.gd")
const RenderState = preload("res://addons/avatar_workshop/render_state.gd")

const AMBIENT_SH := ["unity_SHAr", "unity_SHAg", "unity_SHAb", "unity_SHBr", "unity_SHBg", "unity_SHBb", "unity_SHC"]
## An ambient probe coefficient past this, other than the constant term, is light that varies with direction.
const AMBIENT_FLAT := 1e-4

## The harness's environment map: linear light, its top row up, its centre column Unity's +Z, longitude turning toward
## Unity's +X, which is Godot's -X. Longitude wraps; latitude stops at the first and last rows' centres.
const ENVIRONMENT_SKY := "shader_type sky;\nuniform sampler2D map : filter_linear, repeat_enable;\nvoid sky() {\n\tvec3 d = vec3(-EYEDIR.x, EYEDIR.y, EYEDIR.z);\n\tfloat edge = 0.5 / float(textureSize(map, 0).y);\n\tvec2 uv = vec2(atan(d.x, d.z) / TAU + 0.5, clamp(0.5 - asin(clamp(d.y, -1.0, 1.0)) / PI, edge, 1.0 - edge));\n\tCOLOR = texture(map, uv).rgb;\n}\n"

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
	var renders: Variant = read_renders(recording)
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
	var lit: Variant = lighting(spec, recording)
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
	if drawn != renders.size():
		_fail("drew %d of the %d renders renders.tsv names" % [drawn, renders.size()])
		return
	print("drew %d renders" % drawn)
	Draw.rows_down(self)
	quit()


## Each render `renders.tsv` names, by frame: its image's name and the shader time the harness drew it at. A string
## names what is missing.
static func read_renders(recording: String) -> Variant:
	var renders := {}
	for line in FileAccess.get_file_as_string(recording.path_join("renders.tsv")).split("\n", false):
		var r := line.split("\t")
		if r.size() != 6 or not r[5].is_valid_float():
			return "the recording's renders.tsv records no shader time for %s: record it again" % r[0]
		renders[int(r[1])] = {"name": r[0], "time": float(r[5])}
	if renders.is_empty():
		return "the recording's renders.tsv names no render"
	return renders


## The root viewport's image of `render`, one of `read_renders`', drawn with the materials built after the clock's first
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
## camera drawing rows up from the bottom as the harness's OpenGL does. A string names what it cannot draw that way.
func _stage(spec: Dictionary, lit: Dictionary, at: Transform3D) -> String:
	root.size = Vector2i(int(spec.width), int(spec.height))
	var env: Environment = lit.environment
	env.background_mode = Environment.BG_COLOR
	env.background_color = _color(spec.background)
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
	light.light_color = lit.light_color
	light.basis = at.basis * Basis.looking_at(_turn(spec.light_euler) * Vector3.BACK)
	root.add_child(light)
	return Draw.rows_up(self, camera, root)


## What `camera.json`'s `lighting` records Unity handing its shaders, as Godot takes it: the light's colour, and an
## Environment whose ambient light is the ambient probe and whose sky, reflected and drawn by no background, is the
## environment map. A string names what the replay cannot light from.
static func lighting(spec: Dictionary, recording: String) -> Variant:
	var record: Variant = spec.get("lighting")
	if not record is Dictionary:
		return "the recording's camera.json records no lighting: record it again"
	var c: Variant = record.get("light_color")
	var sh: Variant = record.get("ambient_sh")
	if not (c is Array and c.size() == 3 and sh is Dictionary and record.get("environment") is String):
		return "the recording's lighting record is incomplete: %s" % [record]
	for k in AMBIENT_SH:
		if not (sh.get(k) is Array and sh[k].size() == 4):
			return "the recording's ambient probe lacks %s" % k
		for i in (4 if k.begins_with("unity_SHB") else 3):
			if absf(sh[k][i]) > AMBIENT_FLAT:
				return "the recording's ambient probe varies with direction (%s[%d] = %s), which the replay does not draw" % [k, i, sh[k][i]]
	var image := Image.load_from_file(recording.path_join(record.environment))
	if image == null:
		return "the recording's environment map %s does not load" % record.environment
	var sky_shader := Shader.new()
	sky_shader.code = ENVIRONMENT_SKY
	var sky_material := ShaderMaterial.new()
	sky_material.shader = sky_shader
	sky_material.set_shader_parameter("map", ImageTexture.create_from_image(image))
	var env := Environment.new()
	env.sky = Sky.new()
	env.sky.sky_material = sky_material
	env.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	env.ambient_light_color = Color(sh.unity_SHAr[3], sh.unity_SHAg[3], sh.unity_SHAb[3]).linear_to_srgb()
	env.reflected_light_source = Environment.REFLECTION_SOURCE_SKY
	env.tonemap_mode = Environment.TONE_MAPPER_LINEAR
	return {"light_color": Color(c[0], c[1], c[2]).linear_to_srgb(), "environment": env}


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
