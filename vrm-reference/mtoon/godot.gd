extends SceneTree

## godot4 --path . --rendering-method mobile --script vrm-reference/mtoon/godot.gd -- VRM OUT_DIR VIEWS [id]
## Draws a VRM through AvatarScene at the cameras and lights a reference's views.json resolved, into OUT_DIR/<view>.png.
## `id` draws each material slot unlit in a colour naming its index instead, and writes the model's material records to
## OUT_DIR/materials.json.

const AvatarScene = preload("res://addons/avatar_workshop/avatar_scene.gd")
const RenderState = preload("res://addons/avatar_workshop/render_state.gd")
const Draw = preload("res://replay/draw.gd")



func _init() -> void:
	Engine.time_scale = 0.0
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
		if (packed.materials as Array).size() > Draw.SLOTS:
			printerr("%d materials: the id pass names at most %d" % [(packed.materials as Array).size(), Draw.SLOTS])
			quit(1)
			return
		packed.materials = _slots(packed)
		var f := FileAccess.open(out.path_join("materials.json"), FileAccess.WRITE)
		f.store_string(JSON.stringify(packed.json.get("materials", [])))
		f.close()
		packed.json = packed.json.duplicate()
		packed.json.erase("materials")
	var square_root: bool = await Draw.square_root_scene(self)
	print("scene buffer mixes square roots: ", square_root)
	ProjectSettings.set_setting(RenderState.SQUARE_ROOT_SCENE_BUFFER, square_root)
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
		await Draw.settled(self)
		root.get_texture().get_image().save_png(out.path_join(v.name + ".png"))
	quit()


static func _vec(a: Array) -> Vector3:
	return Vector3(a[0], a[1], a[2])


## Each slot's flat colour (`Draw.slot`); a blended or cut-out slot keeps its holes.
static func _slots(packed: Dictionary) -> Array[Material]:
	var records: Array = packed.json.get("materials", [])
	var out: Array[Material] = []
	for i in (packed.materials as Array).size():
		var r: Dictionary = records[i] if i < records.size() else {}
		var two_sided: bool = r.get("cull") == "off"
		var p: Dictionary = r.get("declared", {})
		var mode: Dictionary = p.get("_BlendMode" if r.get("version") == "0.x" else "_AlphaMode", {})
		var cutoff := 0.02 if r.get("blend") is Dictionary else float(p.get("_Cutoff", {}).get("float", 0.5)) if mode.get("float", 0.0) == 1.0 else -1.0
		var t: Variant = p.get("_MainTex", {}).get("texture")
		if cutoff > 0.0 and t is Dictionary and t.get("texture") != null:
			# The record's tiling is in Unity's UV space, whose v runs the other way.
			var st := Vector4(t.tiling[0], t.tiling[1], t.offset[0], 1.0 - t.tiling[1] - t.offset[1])
			out.append(Draw.slot(i, two_sided, packed.textures[int(t.texture)], st, cutoff, float(p.get("_Color", {"color": [1, 1, 1, 1]}).color[3])))
		else:
			out.append(Draw.slot(i, two_sided))
	return out
