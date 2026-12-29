extends SceneTree

const AvatarScene = preload("res://addons/avatar_workshop/avatar_scene.gd")
const FIXTURES := "res://avatar-core/fixtures/"
var failures := 0
var checks := 0


func check(ok: bool, label: String) -> void:
	checks += 1
	if not ok:
		printerr("FAIL: " + label)
		failures += 1


func near(a: Transform3D, b: Transform3D, by := 1e-5) -> bool:
	return a.origin.distance_to(b.origin) < by and (a.basis.x - b.basis.x).length() < by and (a.basis.y - b.basis.y).length() < by and (a.basis.z - b.basis.z).length() < by


func read(file: String) -> Variant:
	return AvatarModel.read(FileAccess.get_file_as_bytes(FIXTURES + file))


func _initialize() -> void:
	run.call_deferred()


func run() -> void:
	off_the_main_thread()
	freed_memory_goes_back()
	check(AvatarModel.read(PackedByteArray([1, 2, 3])) is String, "a file that is no glTF binary is refused with a reason")
	var plain := GLTFDocument.new()
	var gstate := GLTFState.new()
	var cube := MeshInstance3D.new()
	cube.mesh = BoxMesh.new()
	plain.append_from_scene(cube, gstate)
	cube.free()
	var refused: Variant = AvatarModel.read(plain.generate_buffer(gstate))
	check(refused is String and not (refused as String).is_empty(), "a glTF binary with neither AW_avatar nor VRM is refused with a reason")
	for file in ["synthetic.glb", "unity-synthetic.glb", "unity-human.glb", "vrm/crimsom-1.0.vrm", "vrm/crimsom-0.x.vrm"]:
		var model: Variant = read(file)
		check(model is AvatarModel, "%s reads: %s" % [file, model])
		if not model is AvatarModel:
			continue
		var packed := AvatarScene.pack(model)
		check(not packed.has("error"), "%s packs: %s" % [file, packed.get("error")])
		if packed.has("error"):
			continue
		var gltf: Dictionary = JSON.parse_string(model.document().get_string_from_utf8())
		check((packed.textures as Array).size() == (gltf.get("textures", []) as Array).size() and (packed.textures as Array).all(func(t: Variant) -> bool: return t is Texture2D), "%s: each glTF texture by its index" % file)
		model.release_file()
		check(model.file().is_empty(), "%s: a packed model instances without its file" % file)
		var opened := AvatarScene.instance(packed)
		var twin := AvatarScene.instance(packed)
		if opened.has("error") or twin.has("error"):
			check(false, "%s instances: %s" % [file, opened.get("error", twin.get("error"))])
			continue
		check(not opened.has("error") and not twin.has("error"), "%s instances twice" % file)
		var root: Node3D = opened["root"]
		var ev: AvatarEvaluator = opened["evaluator"]
		for f in 30:
			ev.evaluate(0.0 if f == 0 else 1.0 / 60.0, Transform3D.IDENTITY, [])
		ev.apply()
		var off := 0
		var bound := 0
		for i in (packed.nodes as Array).size():
			if (packed.skeletons[i] as NodePath).is_empty():
				continue
			bound += 1
			var sk := root.get_node(packed.skeletons[i]) as Skeleton3D
			if not near(sk.get_bone_pose(sk.find_bone(packed.bones[i])), ev.local(i)):
				off += 1
		check(bound > 0 and off == 0, "%s: every bone is posed as the core's output (%d of %d off)" % [file, off, bound])
		var twin_root: Node3D = twin["root"]
		var moved := 0
		for i in (packed.nodes as Array).size():
			if not (packed.skeletons[i] as NodePath).is_empty():
				var sk := twin_root.get_node(packed.skeletons[i]) as Skeleton3D
				var b := sk.find_bone(packed.bones[i])
				moved += 0 if near(sk.get_bone_pose(b), sk.get_bone_rest(b)) else 1
		check(moved == 0 or bound == 0, "%s: another instance's evaluator leaves this one's bones alone (%d moved)" % [file, moved])
		var shared := 0
		for mi: MeshInstance3D in root.find_children("*", "MeshInstance3D", true, false):
			var other := twin_root.get_node(root.get_path_to(mi)) as MeshInstance3D
			for i in mi.get_surface_override_material_count():
				if mi.get_surface_override_material(i) != null and mi.get_surface_override_material(i) == other.get_surface_override_material(i):
					shared += 1
		check(shared == 0, "%s: each instance draws with its own materials (%d shared)" % [file, shared])
		twin_root.free()
		var json: Dictionary = JSON.parse_string(model.model())
		check(json.get("clips", []).is_empty() and json.get("layers", {}).is_empty() and range((json.get("materials", []) as Array).size()).all(func(i: int) -> bool: return json.materials[i] == null or ["declared", "properties"].all(func(at: String) -> bool: return json.materials[i].get(at) == packed.json.materials[i].get(at))), "%s: its records hold the properties the file saved" % file)
		var shown := 0
		for r in json.get("renderers", []).size():
			shown += 1 if ev.shown(r) else 0
		check(json.get("renderers", []).is_empty() or shown > 0, "%s: renderers are shown" % file)
		var humanoid: Dictionary = json.get("humanoid", {}).get("bones", {})
		if humanoid.has("LeftHand"):
			var hand := int(humanoid["LeftHand"]["node"])
			var at := Transform3D(Basis(Vector3.UP, 0.5), Vector3(0.3, 1.1, 0.2))
			ev.pose(hand, at)
			ev.evaluate(1.0 / 60.0, Transform3D.IDENTITY, [])
			check(near(ev.space(hand), at.scaled_local(ev.space(hand).basis.get_scale()), 1e-4), "%s: a posed hand stands where the host put it" % file)
			var turned := Transform3D(Basis(Vector3.UP, PI / 2).scaled_local(Vector3(1, 1, 0.5)), Vector3(0.1, 0.2, 0.3))
			ev.pose(hand, turned)
			ev.evaluate(1.0 / 60.0, Transform3D(Basis(Vector3.UP, 0.3).scaled_local(Vector3(-1, 1, 1)), Vector3.ZERO), [])
			check(near(ev.space(hand), turned, 1e-4), "%s: a non-uniformly scaled pose survives the boundary under a mirrored root" % file)
			var folded := Transform3D(Basis(Vector3.UP, 0.4).scaled_local(Vector3.ONE * 0.001), Vector3(0.2, 1.0, 0.1))
			ev.pose(hand, folded)
			ev.evaluate(1.0 / 60.0, Transform3D.IDENTITY, [])
			check(near(ev.space(hand), folded, 1e-6), "%s: a hand shrunk to a thousandth crosses the boundary" % file)
			var scale := ev.space(hand).basis.get_scale()
			var batched := Transform3D(Basis(Vector3.UP, 0.2).scaled_local(scale), Vector3(0.25, 1.05, 0.15))
			ev.pose_all(PackedInt32Array([hand]), [batched] as Array[Transform3D])
			ev.evaluate(1.0 / 60.0, Transform3D.IDENTITY, [])
			check(near(ev.space(hand), batched, 1e-4), "%s: a batch of poses places the hand" % file)
			var sk := root.find_children("*", "Skeleton3D", true, false)[0] as Skeleton3D
			var frame := Transform3D(Basis(Vector3.UP, 0.7), Vector3(0.3, 0.1, -0.2))
			var bone := sk.get_bone_count() - 1
			ev.pose_bones(sk, frame, PackedInt32Array([bone]), PackedInt32Array([hand]))
			ev.evaluate(1.0 / 60.0, Transform3D.IDENTITY, [])
			check(near(ev.space(hand), frame * sk.get_bone_global_pose(bone), 1e-4), "%s: a skeleton bone's pose, in the frame given, places the hand" % file)
			var flat := Transform3D(Basis(Vector3.UP, 0.4).scaled_local(Vector3(1, 0, 1)), Vector3(0.2, 1.0, 0.1))
			ev.pose(hand, flat)
			ev.evaluate(1.0 / 60.0, Transform3D.IDENTITY, [])
			check(near(ev.space(hand), flat, 1e-5), "%s: a hand flattened along one axis keeps its turn" % file)
			var sheared := Transform3D(Basis(Vector3(1, 0, 0), Vector3(0.3, 1, 0), Vector3(0, 0, 1)), Vector3(0.2, 1.0, 0.1))
			ev.pose(hand, sheared)
			ev.evaluate(1.0 / 60.0, Transform3D.IDENTITY, [])
			var x := ev.space(hand).basis.x.normalized()
			check(x.is_equal_approx(Vector3.RIGHT), "%s: a sheared pose keeps its first axis: %s" % [file, x])
		ev.pose(-1, Transform3D.IDENTITY)
		check(not ev.grab(-1, 0, Vector3.ZERO, false), "%s: a grab of no PhysBone is refused" % file)
		ev.evaluate(1.0 / 60.0, Transform3D.IDENTITY, [])
		var other: Variant = AvatarEvaluator.create(model)
		other.evaluate(1.0 / 60.0, Transform3D(Basis.IDENTITY, Vector3(0.2, 0, 0)), [ev.hands(1)])
		check(other.hands(2) is AvatarHands, "%s: one avatar's hands reach another's frame" % file)
		check(ev.materials() is Array, "%s: material properties read" % file)
		root.free()
	replay()
	skinned_transform()
	await root_spaces()
	texture_formats()
	host_shrunk_images()
	meshes_converted()
	authored_weights()
	plugs()
	audio_link()
	particle_materials()
	body_behind()
	await built_over_frames()
	particle_standard_material()
	particle_emission()
	particle_billboards()
	for scale in [Vector3.ONE, Vector3(1.5, 1.5, 1.5), Vector3(-1, 1, 1)]:
		particle_frame(true, scale)
		particle_frame(false, scale)
	print("core: %s (%d checks)" % ["ok" if failures == 0 else "FAILED", checks])
	quit(0 if failures == 0 else 1)


func resident_mb() -> int:
	return FileAccess.open("/proc/self/statm", FileAccess.READ).get_buffer(256).get_string_from_ascii().get_slice(" ", 1).to_int() * 4096 >> 20


func freed_memory_goes_back() -> void:
	var small := []
	for i in 100000:
		var block := PackedByteArray()
		block.resize(1000)
		block.fill(1)
		small.append(block)
	# The last block, still held, keeps glibc from giving back what lies below it.
	var last: PackedByteArray = small.pop_back()
	small.clear()
	var before := resident_mb()
	AvatarModel.release_freed()
	check(before - resident_mb() > 50, "released, 100 MB freed in small blocks leaves the process: %d MB before, %d after, %d held" % [before, resident_mb(), last.size()])


## Before any shader is compiled here: a worker reads, packs and instances models while the main thread waits on it
## without running a frame, their MToon, plug, lilToon and billboarding particle materials made there first.
func off_the_main_thread() -> void:
	var models := {
		"vrm/crimsom-1.0.vrm": func() -> Variant: return read("vrm/crimsom-1.0.vrm"),
		"sps.glb": func() -> Variant: return read("sps.glb"),
		"synthetic.glb": func() -> Variant: return read("synthetic.glb"),
		"synthetic.glb, billboarding": func() -> Variant: return synthetic_with("\"m_RenderMode\":{\"int\":4}", "\"m_RenderMode\":{\"int\":0}"),
	}
	var out := {}
	var task := WorkerThreadPool.add_task(func() -> void:
		for name: String in models:
			var o := AvatarScene.instance(AvatarScene.pack(models[name].call()))
			out[name] = o.has("root")
			if o.has("root"):
				(o["root"] as Node).free())
	var start := Time.get_ticks_msec()
	while not WorkerThreadPool.is_task_completed(task) and Time.get_ticks_msec() - start < 120000:
		OS.delay_msec(10)
	check(WorkerThreadPool.is_task_completed(task), "a worker instances models while the main thread waits on it")
	if WorkerThreadPool.is_task_completed(task):
		WorkerThreadPool.wait_for_task_completion(task)
		check(models.keys().all(func(name: String) -> bool: return out.get(name, false)), "each instances there: %s" % out)
	for f in DirAccess.get_files_at("res://addons/avatar_workshop"):
		if f.ends_with(".gdshaderinc"):
			check(not FileAccess.get_file_as_string("res://addons/avatar_workshop".path_join(f)).contains("#include"), "%s includes no other file" % f)


## The fixture's recording played through `replay`: frames in order from its first, the body where the recording stands it.
func replay() -> void:
	var model: Variant = read("unity-synthetic.glb")
	var dir := OS.get_temp_dir().path_join("avatar-workshop-replay-%d" % OS.get_process_id())
	DirAccess.make_dir_recursive_absolute(dir)
	var hips := Vector3.INF
	for file in ["track", "poses", "inputs", "time"]:
		var text := FileAccess.get_file_as_bytes(FIXTURES + "reference/fixture-animator/%s.tsv.gz" % file).decompress_dynamic(-1, FileAccess.COMPRESSION_GZIP)
		FileAccess.open(dir.path_join(file + ".tsv"), FileAccess.WRITE).store_buffer(text)
		if file == "poses":
			for line in text.get_string_from_utf8().split("\n", false):
				var f := line.split("\t")
				if int(f[0]) <= 59 and f[1] == "root" and f[2] == "Armature/Hips":
					var v := f[3].split_floats(",")
					hips = Vector3(-v[0], v[1], v[2])
	check(hips != Vector3.INF, "the fixture's recording stands the hips by frame 59")
	var used: AvatarEvaluator = AvatarEvaluator.create(model)
	used.evaluate(1.0 / 60.0, Transform3D.IDENTITY, [])
	check(used.replay(dir) != "", "a replay is refused once the avatar has been evaluated")
	var missing: String = AvatarEvaluator.create(model).replay(dir.path_join("none"))
	check(missing.contains("track.tsv"), "a replay of a directory without a recording names the file it lacks: %s" % missing)
	var ev: AvatarEvaluator = AvatarEvaluator.create(model)
	check(ev.step() is String, "a step without a replay says why")
	check(ev.replay(dir) == "", "the fixture's recording replays")
	check(ev.replay(dir) != "", "a second replay of one avatar is refused")
	var frames := []
	for _i in 60:
		frames.append(ev.step())
	check(frames == range(60), "a replay steps the recording's frames in order from its first: %s" % [frames.slice(0, 3)])
	var hip: int = JSON.parse_string(model.model()).humanoid.bones.Hips.node
	check(ev.space(hip).origin.distance_to(hips) < 1e-5, "a replay stands the hips where the recording holds them: %s against %s" % [ev.space(hip).origin, hips])
	ev.evaluate(1.0 / 60.0, Transform3D(Basis.IDENTITY, Vector3(5, 0, 0)), [])
	check(ev.space(hip).origin.distance_to(hips) < 1e-5 and ev.step() == 60, "evaluate adds no frame to a replay")
	check(ev.replay_root().is_equal_approx(Transform3D.IDENTITY), "the replay's root is the recording's: %s" % ev.replay_root())
	for file in DirAccess.get_files_at(dir):
		DirAccess.remove_absolute(dir.path_join(file))
	DirAccess.remove_absolute(dir)


## The synthetic fixture with its one `old` text replaced by `new`, and each key of `more` by its value.
func synthetic_with(old: String, new: String, file := "synthetic.glb", more := {}) -> Variant:
	var glb := FileAccess.get_file_as_bytes(FIXTURES + file)
	var length := glb.decode_u32(12)
	var source := glb.slice(20, 20 + length).get_string_from_utf8()
	var edits := {old: new}
	edits.merge(more)
	for o: String in edits:
		check(source.count(o) == 1, "the synthetic fixture holds %s once" % o)
		source = source.replace(o, edits[o])
	var text := source.to_utf8_buffer()
	while text.size() % 4 != 0:
		text.append(0x20)
	var edited := glb.slice(0, 20) + text + glb.slice(20 + length)
	edited.encode_u32(8, edited.size())
	edited.encode_u32(12, text.size())
	var model: Variant = AvatarModel.read(edited)
	check(model is AvatarModel, "the synthetic fixture with %s reads: %s" % [new, model])
	return model


## Every packed texture has mipmaps, and a greyscale one is widened to RGB with its values kept, which Godot then
## reads as sRGB: the synthetic fixture with its first image a grey PNG and its second a grey one with alpha.
func texture_formats() -> void:
	var glb := FileAccess.get_file_as_bytes(FIXTURES + "synthetic.glb")
	var json_size := glb.decode_u32(12)
	var gltf: Dictionary = JSON.parse_string(glb.slice(20, 20 + json_size).get_string_from_utf8())
	var bin := glb.slice(28 + json_size)
	var grey := Image.create(4, 4, false, Image.FORMAT_L8)
	grey.fill(Color8(64, 64, 64))
	var png := grey.save_png_to_buffer()
	gltf.bufferViews.append({"buffer": 0, "byteOffset": bin.size(), "byteLength": png.size()})
	bin.append_array(png)
	while bin.size() % 4 != 0:
		bin.append(0)
	gltf.buffers[0].byteLength = bin.size()
	gltf.images[0] = {"bufferView": gltf.bufferViews.size() - 1, "mimeType": "image/png"}
	var clear := Image.create(4, 4, false, Image.FORMAT_LA8)
	clear.fill(Color8(64, 64, 64, 128))
	png = clear.save_png_to_buffer()
	gltf.bufferViews.append({"buffer": 0, "byteOffset": bin.size(), "byteLength": png.size()})
	bin.append_array(png)
	while bin.size() % 4 != 0:
		bin.append(0)
	gltf.buffers[0].byteLength = bin.size()
	gltf.images[1] = {"bufferView": gltf.bufferViews.size() - 1, "mimeType": "image/png"}
	# JSON parses every number as a float; the model's integers must be written back without a fraction.
	var whole := RegEx.create_from_string("(?<=[\\[:,])(-?\\d+)\\.0(?=[,\\]}])")
	var text := whole.sub(JSON.stringify(gltf), "$1", true).to_utf8_buffer()
	while text.size() % 4 != 0:
		text.append(0x20)
	var out := PackedByteArray()
	out.resize(12)
	out.encode_u32(0, 0x46546C67)
	out.encode_u32(4, 2)
	for chunk: Array in [[text, 0x4E4F534A], [bin, 0x004E4942]]:
		var header := PackedByteArray()
		header.resize(8)
		header.encode_u32(0, (chunk[0] as PackedByteArray).size())
		header.encode_u32(4, chunk[1])
		out.append_array(header)
		out.append_array(chunk[0])
	out.encode_u32(8, out.size())
	var model: Variant = AvatarModel.read(out)
	check(model is AvatarModel, "the fixture with a grey image reads: %s" % model)
	if not model is AvatarModel:
		return
	var state := GLTFState.new()
	var packed := AvatarScene.pack(model, state)
	check(state.get_images().all(func(t: Texture2D) -> bool: return t.get_image().has_mipmaps()) and (packed.textures as Array).all(func(t: Texture2D) -> bool: return t == null or state.get_images().has(t)), "the document holds the mipmapped images the packed textures name")
	var images: Array = (packed.textures as Array).filter(func(t: Variant) -> bool: return t != null).map(func(t: Texture2D) -> Image: return t.get_image())
	check(not images.is_empty() and images.all(func(i: Image) -> bool: return i.has_mipmaps() and not i.get_format() in [Image.FORMAT_L8, Image.FORMAT_LA8]), "every packed texture has mipmaps and none is greyscale")
	var widened: Image = state.get_images()[1].get_image()
	check(widened.get_format() == Image.FORMAT_RGBA8 and widened.get_pixel(1, 1).is_equal_approx(Color8(64, 64, 64, 128)), "a grey image with alpha is RGBA with its grey and alpha kept")
	var index: int = (gltf.textures as Array).map(func(t: Dictionary) -> bool: return int(t.source) == 0).find(true)
	var first: Texture2D = packed.textures[index] if index >= 0 else null
	check(first != null and first.get_image().get_format() == Image.FORMAT_RGB8 and first.get_image().get_pixel(1, 1).is_equal_approx(Color8(64, 64, 64)), "the grey image is RGB with its grey kept")
	var used := []
	for m: Material in packed.materials:
		if m is BaseMaterial3D:
			for p in BaseMaterial3D.TEXTURE_MAX:
				if m.get_texture(p) != null:
					used.append(m.get_texture(p))
	check(not used.is_empty() and used.all(func(t: Texture2D) -> bool: return (packed.textures as Array).has(t)), "the glTF materials draw with the packed textures")


## The packed textures are the images `decode` returned, at their size, and an image the model lists in `srgbImages` has
## that image's levels, widened to RGB, averaged in linear light.
func host_shrunk_images() -> void:
	var model: Variant = read("unity-synthetic.glb")
	if not model is AvatarModel:
		return
	var full := AvatarScene.pack(model)
	var made: Array[Image] = []
	# A checker, whose levels differ by how they are averaged.
	var shrink := func(data: PackedByteArray) -> Image:
		var image := AvatarScene.decoded(data)
		image.resize(maxi(1, image.get_width() / 4), maxi(1, image.get_height() / 4), Image.INTERPOLATE_LANCZOS)
		image.convert(Image.FORMAT_L8)
		for y in image.get_height():
			for x in image.get_width():
				image.set_pixel(x, y, Color.WHITE if (x + y) % 2 == 0 else Color.BLACK)
		made.append(image.duplicate())
		return image
	var state := GLTFState.new()
	var metas := state.get_meta_list()
	var packed := AvatarScene.pack(model, state, shrink)
	var whole: Texture2D = full.textures[0]
	var drawn: Texture2D = packed.textures[0]
	check(made.size() == 1 and whole.get_width() >= 4 and drawn.get_size() == Vector2(made[0].get_size()) and drawn.get_size() == Vector2(whole.get_width() / 4, whole.get_height() / 4), "a host's shrunk image draws at its size: %s from %s" % [drawn.get_size(), whole.get_size()])
	if made.size() != 1:
		return
	made[0].convert(Image.FORMAT_RGB8)
	var image := drawn.get_image()
	var level := image.get_mipmap_offset(1)
	check(image.has_mipmaps() and image.get_data() == (model as AvatarModel).mipmapped(0, made[0]).get_data() and image.get_data()[level] == 188, "the host's image has its levels averaged in linear light: %d" % image.get_data()[level])
	check(state.get_meta_list() == metas and state.get_meshes().is_empty(), "the state keeps nothing for pack and no mesh's arrays")
	for nothing: Image in [null, Image.new()]:
		var undecoded := AvatarScene.pack(model, GLTFState.new(), func(_data: PackedByteArray) -> Image: return nothing)
		check((undecoded.textures[0] as Texture2D).get_size() == whole.get_size(), "an image the host does not decode is Godot's to decode")
	check(whole.resource_name == "Hat", "a texture is named as its image")
	var square := Image.create(8, 8, false, Image.FORMAT_RGB8)
	for data: PackedByteArray in [square.save_png_to_buffer(), square.save_jpg_to_buffer(), square.save_webp_to_buffer()]:
		check(AvatarScene.decoded(data).get_size() == Vector2i(8, 8), "a PNG, JPEG or WebP decodes")


## Each mesh's node stands, shows and is named as its glTF node, both keeping their extras, a node whose mesh has no
## primitives included, and an import that is not pack's is left to Godot.
func meshes_converted() -> void:
	var file := "unity-synthetic.glb"
	var model: Variant = synthetic_with("{\"name\":\"Hat\",\"mesh\":1", "{\"extras\":{\"kept\":1},\"extensions\":{\"KHR_node_visibility\":{\"visible\":false}},\"name\":\"Hat\",\"mesh\":1", file, {
		"\"extensionsUsed\":[": "\"extensionsUsed\":[\"KHR_node_visibility\",",
		"{\"name\":\"Orbs\",": "{\"mesh\":3,\"name\":\"Orbs\",",
		"],\"skins\":[": ",{\"extras\":{\"kept\":1},\"name\":\"Empty\",\"primitives\":[]}],\"skins\":[",
	})
	if not model is AvatarModel:
		return
	var packed := AvatarScene.pack(model)
	if packed.has("error"):
		check(false, "a model with a mesh of no primitives packs: %s" % packed.error)
		return
	var root := (packed.scene as PackedScene).instantiate()
	var parent := root.find_child("Parent", true, false) as MeshInstance3D
	check(parent != null and parent.scale.is_equal_approx(Vector3.ONE * 0.06) and parent.position.length() > 1.0, "a mesh's node keeps its transform")
	var hat := root.find_child("Hat", true, false) as MeshInstance3D
	check(hat != null and not hat.visible and hat.get_meta(&"extras", {}).get("kept") == 1.0, "a mesh's node keeps its visibility and extras")
	var orbs := root.find_child("Orbs", true, false) as MeshInstance3D
	check(orbs != null and orbs.mesh == null, "a mesh of no primitives draws nothing")
	root.free()
	model = synthetic_with("\"meshes\":[{", "\"meshes\":[{\"extras\":{\"kept\":1},")
	if model is AvatarModel:
		root = (AvatarScene.pack(model).scene as PackedScene).instantiate()
		check((root.find_children("*", "MeshInstance3D", true, false)[0] as MeshInstance3D).mesh.has_meta(&"extras"), "a mesh keeps its extras")
		root.free()
	var state := GLTFState.new()
	var doc := GLTFDocument.new()
	doc.append_from_buffer(FileAccess.get_file_as_bytes(FIXTURES + file), "", state)
	root = doc.generate_scene(state)
	check(state.get_meshes().size() == 3, "an import pack does not run keeps its meshes")
	root.free()


## glTF ignores a skinned mesh node's own transform: turning it changes nothing `apply` writes to the mesh.
func skinned_transform() -> void:
	var model: Variant = synthetic_with("\"skin\":", "\"rotation\":[-0.7071068,0,0,0.7071068],\"skin\":")
	if not model is AvatarModel:
		return
	var packed := AvatarScene.pack(model)
	var opened := AvatarScene.instance(packed)
	var meshes := (opened.root as Node).find_children("*", "MeshInstance3D", true, false).filter(func(m: MeshInstance3D) -> bool: return m.skin != null)
	check(not meshes.is_empty(), "the turned fixture's skinned mesh instances")
	var before := meshes.map(func(m: MeshInstance3D) -> Transform3D: return m.transform)
	var ev: AvatarEvaluator = opened.evaluator
	ev.evaluate(1.0 / 60.0, Transform3D.IDENTITY, [])
	ev.apply()
	check(meshes.map(func(m: MeshInstance3D) -> Transform3D: return m.transform) == before, "apply leaves a skinned mesh where the importer put it")
	(opened.root as Node).free()


## A scrolling emission reads positions in the posed root bone's space, as Unity's skinned meshes have them, on a copy of
## the mesh too.
func root_spaces() -> void:
	var still := AvatarScene.instance(AvatarScene.pack(synthetic_with("\"skin\":", "\"skin\":")))
	check((still.root as Node).find_children("*", "Skeleton3D", true, false).all(func(s: Skeleton3D) -> bool: return s.skeleton_updated.get_connections().is_empty()), "without a scrolling emission nothing follows a skeleton")
	(still.root as Node).free()
	var unknown: Dictionary = AvatarScene.pack(synthetic_with("\"shader\":\"poiyomi\"", "\"shader\":\"unknown\"", "synthetic.glb", {"\"version\":\"9.2.38\",\"properties\":{": "\"version\":\"9.2.38\",\"properties\":{\"shader_master_label\":{\"float\":0},\"_LightingMode\":{\"float\":0},\"_ScrollingEmission\":{\"float\":1},"}))
	var ported := (unknown.scene as PackedScene).instantiate()
	check(ported.find_children("*", "MeshInstance3D", true, false).any(func(m: Node) -> bool: return m.has_meta(AvatarScene.ROOT_BONE)), "a shader Poiyomi's port draws scrolls as Poiyomi does")
	ported.free()
	var root: Node3D = AvatarScene.instance(AvatarScene.pack(synthetic_with("\"version\":\"9.2.38\",\"properties\":{", "\"version\":\"9.2.38\",\"properties\":{\"_ScrollingEmission\":{\"float\":1},"))).root
	get_root().add_child(root)
	var meshes := root.find_children("*", "MeshInstance3D", true, false).filter(func(m: Node) -> bool: return m.has_meta(AvatarScene.ROOT_BONE))
	check(not meshes.is_empty(), "the scrolling fixture's skinned meshes")
	for mesh: MeshInstance3D in meshes:
		var copy := MeshInstance3D.new()
		copy.set_meta(AvatarScene.ROOT_BONE, mesh.get_meta(AvatarScene.ROOT_BONE))
		mesh.add_sibling(copy)
		var skeleton := mesh.get_parent() as Skeleton3D
		var bone: int = mesh.get_meta(AvatarScene.ROOT_BONE)
		var reads := func(m: MeshInstance3D, at: Transform3D) -> bool:
			var space := at.orthonormalized().affine_inverse()
			return [0, 1, 2].all(func(row: int) -> bool: return (m.get_instance_shader_parameter(AvatarScene.ROOT_SPACE[row]) as Vector4).is_equal_approx(Vector4(space.basis.x[row], space.basis.y[row], space.basis.z[row], space.origin[row])))
		check(reads.call(mesh, skeleton.get_bone_global_pose(bone)), "a skinned mesh starts in its root bone's space")
		skeleton.set_bone_pose_rotation(bone, Quaternion(Vector3.RIGHT, 1.2))
		skeleton.set_bone_pose_position(bone, Vector3(0.1, 0.4, -0.2))
		await process_frame
		await process_frame
		check(reads.call(mesh, skeleton.get_bone_global_pose(bone)) and reads.call(copy, skeleton.get_bone_global_pose(bone)), "it and its copy follow that bone's pose")
		var parent := skeleton.get_bone_parent(bone)
		var above := skeleton.get_bone_global_pose(parent).affine_inverse() if parent >= 0 else Transform3D.IDENTITY
		var up: Vector4
		for size: float in [2.0, 0.01]:
			skeleton.set_bone_pose(bone, above * Transform3D(Basis(Vector3.RIGHT, PI / 2).scaled(Vector3.ONE * size), Vector3(0, size, 0)))
			await process_frame
			await process_frame
			up = mesh.get_instance_shader_parameter(AvatarScene.ROOT_SPACE[1])
			check(up.is_equal_approx(Vector4(0, 0, 1, 0)), "in a bone lying on its back at size %s, up is the mesh's +Z, unscaled, from the bone: %s" % [size, up])
			var front: Vector4 = mesh.get_instance_shader_parameter(AvatarScene.ROOT_SPACE[2])
			check(front.is_equal_approx(Vector4(0, -1, 0, size)), "and front its -Y, from where the bone is: %s" % front)
		skeleton.set_bone_pose_scale(bone, Vector3.ZERO)
		await process_frame
		await process_frame
		check(mesh.get_instance_shader_parameter(AvatarScene.ROOT_SPACE[1]) == up, "a bone scaled to nothing leaves it where it was")
	root.free()


## A node's morph weights, or else its mesh's (the fixture's mesh holds zeros), are its renderer's authored blendshape weights, drawn where no animation
## sets them: the fixture's animator drives every shape of its body but Smile, the 18th.
func authored_weights() -> void:
	var weights := []
	weights.resize(18)
	weights.fill(0)
	weights[1] = 0.75
	weights[17] = 0.25
	var authored := "\"weights\":" + JSON.stringify(weights)
	weights.fill(0.0)
	var unset := "\"weights\":" + JSON.stringify(weights, "", false, true)
	for edit in [["\"skin\":", authored + ",\"skin\":"], [unset, authored]]:
		var model: Variant = synthetic_with(edit[0], edit[1])
		if not model is AvatarModel:
			continue
		var opened := AvatarScene.instance(AvatarScene.pack(model))
		var meshes := (opened.root as Node).find_children("*", "MeshInstance3D", true, false).filter(func(m: MeshInstance3D) -> bool: return m.get_blend_shape_count() == 18)
		check(meshes.size() == 1, "the synthetic fixture's body has its 18 blendshapes")
		if meshes.size() == 1:
			var m: MeshInstance3D = meshes[0]
			check(is_equal_approx(m.get_blend_shape_value(1), 0.75) and is_equal_approx(m.get_blend_shape_value(17), 0.25) and m.get_blend_shape_value(2) == 0.0, "authored blendshape weights in place of %s reach the mesh: %s" % [edit[0], [m.get_blend_shape_value(1), m.get_blend_shape_value(17)]])
			var ev: AvatarEvaluator = opened.evaluator
			ev.evaluate(1.0 / 60.0, Transform3D.IDENTITY, [])
			ev.apply()
			check(m.get_blend_shape_value(1) == 0.0 and is_equal_approx(m.get_blend_shape_value(17), 0.25), "a frame keeps the authored weight animation does not set, and sets the one it does: %s" % [[m.get_blend_shape_value(1), m.get_blend_shape_value(17)]])
		(opened.root as Node).free()


## The plug fixture: the plug's material bends it from the core's table, by vertex ids the imported mesh keeps in the
## glTF's order, and another avatar's sockets reach a plug through `evaluate`.
func plugs() -> void:
	var model: Variant = read("sps.glb")
	var packed := AvatarScene.pack(model)
	(model as AvatarModel).release_file()
	var opened := AvatarScene.instance(packed)
	var ev: AvatarEvaluator = opened.evaluator
	var bending: PackedInt32Array = ev.sps_materials()
	check(bending.size() == 1, "the plug fixture has one bending material: %s" % bending)
	var renderers: Array = packed.json.renderers
	var r := renderers.find_custom(func(x: Dictionary) -> bool: return x.materials.has(float(bending[0])) or x.materials.has(bending[0]))
	var mesh := (opened.root as Node).get_node(packed.renderers[r]) as MeshInstance3D
	var material := mesh.get_surface_override_material(0) as ShaderMaterial
	check(material != null and material.shader.code.contains("#define SPS\n"), "the plug draws with a bending shader")
	check(material.get_shader_parameter("sps_bake") is Texture2D and material.get_shader_parameter("sps_vertices") == 72, "its bake and vertex count are bound")
	check(ordered(mesh, read("sps.glb"), int(renderers[r].node)), "the imported plug keeps the glTF's vertices in order, the bake's ids")
	var untangented: Variant = synthetic_with("\"NORMAL\":45,\"TANGENT\":46,", "\"NORMAL\":45,", "sps.glb")
	var bare := AvatarScene.instance(AvatarScene.pack(untangented))
	check(ordered((bare.root as Node).get_node(packed.renderers[r]), untangented, int(renderers[r].node)), "and keeps them while Godot generates its tangents")
	(bare.root as Node).free()
	check(material.get_shader_parameter("sps_frame") == null or material.get_shader_parameter("sps_frame").x == 0.0, "nothing bends before a frame")
	ev.evaluate(1.0 / 60.0, Transform3D.IDENTITY, [])
	ev.apply()
	var frame: Vector4 = material.get_shader_parameter("sps_frame")
	var table: PackedVector4Array = material.get_shader_parameter("sps_table")
	check(frame.x == 1.0 and is_equal_approx(frame.z, 0.2) and table.size() == 3 * AvatarEvaluator.sps_samples(), "a frame bends the plug into its socket: %s, %d table entries" % [frame, table.size()])
	var sockets: AvatarSockets = ev.sockets(3)
	var plain: Variant = synthetic_with("{\"node\":15,\"enabled\":true", "{\"node\":15,\"enabled\":false", "sps.glb")
	var other := AvatarScene.instance(AvatarScene.pack(plain))
	var away: AvatarEvaluator = other.evaluator
	away.evaluate(1.0 / 60.0, Transform3D(Basis.IDENTITY, Vector3(0, 0, -0.1)), [sockets])
	away.apply()
	var far := ((other.root as Node).get_node(packed.renderers[r]) as MeshInstance3D).get_surface_override_material(0) as ShaderMaterial
	check(far.get_shader_parameter("sps_frame").x == 1.0, "a plug with no socket of its own bends into another avatar's")
	away.evaluate(1.0 / 60.0, Transform3D(Basis.IDENTITY, Vector3(0, 0, -0.1)), [])
	away.apply()
	check(far.get_shader_parameter("sps_frame").x == 0.0, "without them it does not")
	(opened.root as Node).free()
	(other.root as Node).free()


## The emitter's multimesh after `frames` frames, the synthetic fixture's first clip binding `property` on it at 0.25
## and `more` edited into the fixture; null where the fixture does not read.
func particle_drawn(property: String, frames: int, more := {}, behind := false) -> MultiMeshInstance3D:
	var model: Variant = synthetic_with("\"_TintColor.a\"", "\"%s\"" % property, "synthetic.glb", more)
	if not model is AvatarModel:
		return null
	var opened := AvatarScene.instance(AvatarScene.pack(model))
	var ev: AvatarEvaluator = opened.evaluator
	opened.restyler.behind = behind
	for i in frames:
		ev.evaluate(1.0 / 60.0, Transform3D.IDENTITY, [])
		ev.apply()
	var drawn := (opened.root as Node).find_children("particles *", "MultiMeshInstance3D", true, false)
	check(drawn.size() == 1, "the synthetic fixture's one particle system draws: %d" % drawn.size())
	var out: MultiMeshInstance3D = drawn[0] if drawn.size() == 1 else null
	if out != null:
		out.get_parent().remove_child(out)
	(opened.root as Node).free()
	return out


## Each particle's place in the world as drawn: the multimesh's world transform on its buffer's origin.
func drawn_points(d: MultiMeshInstance3D) -> PackedVector3Array:
	var b := RenderingServer.multimesh_get_buffer(d.multimesh.get_rid())
	var out := PackedVector3Array()
	for i in d.multimesh.visible_instance_count:
		out.append(d.global_transform * Vector3(b[i * 20 + 3], b[i * 20 + 7], b[i * 20 + 11]))
	return out


## Particles draw where the root a frame is evaluated with, scaled by `scale`, puts their emitter, though the scene's
## root is elsewhere: the synthetic fixture's emitter, its shape off, births still particles at its node. Moving and
## turning the root carries local-space particles with the node and leaves world-space ones where they were born.
func particle_frame(local: bool, scale: Vector3) -> void:
	var space := "%s space, root scaled %s" % ["local" if local else "world", scale]
	var model: Variant = synthetic_with("\"ShapeModule\":{\"struct\":{\"enabled\":{\"bool\":true}", "\"ShapeModule\":{\"struct\":{\"enabled\":{\"bool\":false}", "synthetic.glb", {"\"looping\":{\"bool\":true}": "\"looping\":{\"bool\":true},\"moveWithTransform\":{\"int\":%d}" % (0 if local else 1)})
	if not model is AvatarModel:
		return
	var opened := AvatarScene.instance(AvatarScene.pack(model))
	var ev: AvatarEvaluator = opened.evaluator
	var host := Node3D.new()
	host.transform = Transform3D(Basis(Vector3.RIGHT, 0.7), Vector3(-1, 2, 0.5))
	get_root().add_child(host)
	var scene: Node3D = opened.root
	scene.transform = Transform3D(Basis(Vector3.UP, PI), Vector3(0.3, 0, -0.4))
	host.add_child(scene)
	var emitter: int = ev.particle_look(0).node
	var drawn := scene.find_children("particles *", "MultiMeshInstance3D", true, false)
	check(drawn.size() == 1, "%s: the fixture's one particle system draws" % space)
	var first := Transform3D((Basis(Vector3.UP, 2.0) * Basis(Vector3.FORWARD, 0.4)).scaled_local(scale), Vector3(3, 0.5, -2))
	for i in 45:
		ev.evaluate(1.0 / 60.0, first, [])
	ev.apply()
	var before := drawn_points(drawn[0]) if drawn.size() == 1 else PackedVector3Array()
	var at := first * ev.space(emitter).origin
	check(not before.is_empty() and Array(before).all(func(p: Vector3) -> bool: return p.distance_to(at) < 1e-4), "%s: %d particles draw at their emitter, %s: %s" % [space, before.size(), at, before.slice(0, 3)])
	var second := Transform3D(Basis(Vector3.RIGHT, 1.1).scaled_local(scale), Vector3(-4, 1, 6))
	ev.evaluate(1.0 / 60.0, second, [])
	ev.apply()
	var after := drawn_points(drawn[0]) if drawn.size() == 1 else PackedVector3Array()
	var moved := second * ev.space(emitter).origin
	var stayed := Array(after).filter(func(p: Vector3) -> bool: return p.distance_to(at) < 1e-4).size()
	var carried := Array(after).filter(func(p: Vector3) -> bool: return p.distance_to(moved) < 1e-4).size()
	if local:
		check(not after.is_empty() and carried == after.size(), "%s: a root moved and turned carries every particle with the emitter: %d of %d" % [space, carried, after.size()])
	else:
		check(stayed > 0 and stayed + carried == after.size() and stayed >= before.size() - 2, "%s: particles born before the root moved stay where they were born: %d of %d, %d born at its new place" % [space, stayed, before.size(), carried])
	host.free()


## The red the synthetic fixture's body draws material 0 with, `edits` made, before and after its first frame with
## `behind` set, whose clip binds 0.5, and once the build is done.
func body_reds(edits := {}) -> Array[float]:
	var edited: Variant = synthetic_with("\"_Color.r\"", "\"_Color.r\"", "synthetic.glb", edits)
	var opened := AvatarScene.instance(AvatarScene.pack(edited))
	var ev: AvatarEvaluator = opened.evaluator
	opened.restyler.behind = true
	var body: MeshInstance3D
	for m: MeshInstance3D in (opened.root as Node).find_children("*", "MeshInstance3D", true, false):
		if m.get_surface_override_material_count() == 2:
			body = m
	var red := func() -> float:
		for slot in 2:
			var m := body.get_surface_override_material(slot) as ShaderMaterial
			if m.get_shader_parameter("base_color").y < 0.9:
				return m.get_shader_parameter("base_color").x
		return -1.0
	var out: Array[float] = [red.call()]
	ev.evaluate(1.0 / 60.0, Transform3D.IDENTITY, [])
	ev.apply()
	out.append(red.call())
	AvatarScene.Restyler.finish()
	AvatarScene.Restyler._ending = false
	out.append(red.call())
	(opened.root as Node).free()
	return out


## With `behind`, a colour bound on a material in view is built on a worker, and one on a material that comes into view
## is built in that frame.
func body_behind() -> void:
	var bound := Color(0.5, 0, 0).srgb_to_linear().r
	var seen := body_reds()
	check(near_all(seen, [1.0, 1.0, bound]), "a colour bound on a slot in view waits for its build, then draws: %s" % [seen])
	var enabled := body_reds({"\"node\":1,\"enabled\":true": "\"node\":1,\"enabled\":false"})
	check(near_all(enabled, [1.0, bound, bound]), "one on a renderer the clip turns on is drawn in that frame: %s" % [enabled])
	var swapped := body_reds({"\"node\":1,\"enabled\":true,\"materials\":[0,1]": "\"node\":1,\"enabled\":true,\"materials\":[1,1]", "{\"renderer\":1,\"slot\":1,\"keys\":[{\"time\":0.0,\"material\":2}]}": "{\"renderer\":1,\"slot\":1,\"keys\":[{\"time\":0.0,\"material\":0}]}"})
	check(near_all(swapped, [-1.0, bound, bound]), "and one on a material the clip swaps in: %s" % [swapped])


func near_all(a: Array[float], b: Array[float]) -> bool:
	return range(a.size()).all(func(i: int) -> bool: return is_equal_approx(a[i], b[i]))


## A restyler `behind` builds what is bound on it over the next frames, with nothing calling it.
func built_over_frames() -> void:
	var record := {"shader": "liltoon", "declared": {"_Color": {"color": [1, 1, 1, 1]}}}
	var restyler := AvatarScene.Restyler.new({"json": {"materials": [record]}, "materials": [StandardMaterial3D.new()], "textures": [], "cubemaps": []}, [0] as Array[int], PackedInt32Array())
	restyler.behind = true
	var copy: ShaderMaterial = AvatarScene.Restyler.Toon.material(record, [], null, 0, false)
	var waited := 0
	for red: float in [0.0, 1.0]:
		restyler.restyle(copy, 0, {"_Color": {0: red}}, false)
		check(copy.get_shader_parameter("base_color").x == 1.0 - red, "a colour bound on a worker's copy waits for its build")
		while copy.get_shader_parameter("base_color").x != red and waited < 10_000:
			waited += 1
			await process_frame
	check(copy.get_shader_parameter("base_color").x == 1.0 and AvatarScene.Restyler._busy.is_empty(), "then draws, each in turn")


## Under a lilToon or Poiyomi record, a particle system draws its own copy of the material in its renderer's first slot,
## as a clip swaps it, taking the record's bound `_Color` and main texture tiling and offset as `toon.gd` sets them,
## linear and in Unity's UV space: the synthetic fixture's first clip, which plays from the first frame, swaps the
## emitter's first material from its lilToon record to its Poiyomi one, which declares both.
func particle_materials() -> void:
	var authored := particle_drawn("_Color.a", 0)
	var lil := authored.material_override as ShaderMaterial if authored else null
	check(lil != null and lil.get_shader_parameter("base_color") == Vector4(1, 1, 1, 1), "before a frame it draws its renderer's authored first material, whose record declares no colour")
	var swapped := particle_drawn("_Color.a", 1)
	var poi := swapped.material_override as ShaderMaterial if swapped else null
	var tint := Color(1, 0.9, 0.8).srgb_to_linear()
	var base: Variant = poi.get_shader_parameter("base_color") if poi else null
	check(base is Vector4 and (base as Vector4).is_equal_approx(Vector4(tint.r, tint.g, tint.b, 0.25)), "the clip's slot swap and colour reach the particles' material: %s" % [base])
	var behind := particle_drawn("_Color.a", 1, {"{\"type\":\"nodeActive\",\"node\":12}": "{\"type\":\"nodeActive\",\"node\":7}"}, true)
	check(behind != null and (behind.material_override as ShaderMaterial).get_shader_parameter("base_color") == base, "and do in that frame on an emitter in view with other builds left to a worker")
	if behind:
		behind.free()
	var saved := {"\"declared\":{\"_ClearCoatFallback\":{\"texture\":{\"cubemap\":0,\"tiling\":[1.0,1.0],\"offset\":[0.0,0.0]}},\"_Color\":{\"color\":[1.0,0.8999999761581421,0.800000011920929,1.0]},": "\"declared\":{\"_ClearCoatFallback\":{\"texture\":{\"cubemap\":0,\"tiling\":[1.0,1.0],\"offset\":[0.0,0.0]}},"}
	var from_saved := particle_drawn("_Color.a", 1, saved)
	var saved_base: Variant = (from_saved.material_override as ShaderMaterial).get_shader_parameter("base_color") if from_saved and from_saved.material_override is ShaderMaterial else null
	check(saved_base is Vector4 and (saved_base as Vector4).is_equal_approx(Vector4(tint.r, tint.g, tint.b, 0.25)), "a colour the shader does not declare is the saved one, as toon.gd reads it: %s" % [saved_base])
	if from_saved:
		from_saved.free()
	var tiled := particle_drawn("_MainTex_ST.w", 1)
	var st: Variant = (tiled.material_override as ShaderMaterial).get_shader_parameter("uv_transform") if tiled and tiled.material_override is ShaderMaterial else null
	check(st is Vector4 and (st as Vector4).is_equal_approx(Vector4(1, 1, 0, 0.25)), "a bound main texture offset stays in Unity's UV space: %s" % [st])
	for d: MultiMeshInstance3D in [authored, swapped, tiled]:
		if d:
			d.free()


## A particle system under a lilToon or Poiyomi record draws every pass of its own copy with the shader variant its
## renderer's billboard asks for (`particle_billboard.gdshaderinc`), keeping the material's uniforms: the synthetic
## fixture's emitter draws meshes, here also camera-facing and vertical billboards.
func particle_billboards() -> void:
	var code := func(d: MultiMeshInstance3D) -> String:
		var m := d.material_override as ShaderMaterial if d else null
		return m.shader.code if m and m.shader else ""
	var modes := {4: "", 0: "#define PARTICLE_BILLBOARD\n", 3: "#define PARTICLE_BILLBOARD_Y\n"}
	for mode: int in modes:
		var edit := {"\"m_RenderMode\":{\"int\":4}": "\"m_RenderMode\":{\"int\":%d}" % mode}
		for frames in [0, 1]:
			var d := particle_drawn("_Color.a", frames, edit)
			var c: String = code.call(d)
			var variant: String = modes[mode]
			check(c.contains("toon.gdshaderinc") and (c.contains(variant) if variant else not c.contains("PARTICLE_BILLBOARD")), "render mode %d, frame %d: the particles draw the %s variant" % [mode, frames, variant.strip_edges() if variant else "plain"])
			if frames == 1 and d:
				check((d.material_override as ShaderMaterial).get_shader_parameter("base_texture") is Texture2D, "render mode %d: the variant keeps the swapped-in material's texture" % mode)
			if d:
				d.free()
	var one := particle_drawn("_Color.a", 0, {"\"m_RenderMode\":{\"int\":4}": "\"m_RenderMode\":{\"int\":0}"})
	var other := particle_drawn("_Color.a", 0, {"\"m_RenderMode\":{\"int\":4}": "\"m_RenderMode\":{\"int\":0}"})
	var shader_of := func(d: MultiMeshInstance3D) -> Shader: return (d.material_override as ShaderMaterial).shader if d and d.material_override is ShaderMaterial else null
	check(shader_of.call(one) != null and shader_of.call(one) == shader_of.call(other), "two avatars' particles share one billboard variant")
	for d: MultiMeshInstance3D in [one, other]:
		if d:
			d.free()


## Under a record drawn with its glTF fallback, a particle system draws its own copy of that standard material,
## billboarded and keeping scale, with the bound colour and main texture offset in Godot's flipped V: the synthetic
## fixture's first clip swaps the emitter's first material to its Standard record, here declaring both.
func particle_standard_material() -> void:
	var standard := {
		"{\"renderer\":12,\"slot\":0,\"keys\":[{\"time\":0.0,\"material\":0}]}": "{\"renderer\":12,\"slot\":0,\"keys\":[{\"time\":0.0,\"material\":4}]}",
		"\"shaderName\":\"Standard\",\"properties\":{},\"declared\":{}": "\"shaderName\":\"Standard\",\"properties\":{},\"declared\":{\"_Color\":{\"color\":[1,1,1,1]},\"_MainTex\":{\"texture\":{\"texture\":0,\"tiling\":[1,1],\"offset\":[0,0]}}}",
	}
	var coloured := particle_drawn("_Color.a", 1, standard)
	var m := coloured.material_override as BaseMaterial3D if coloured else null
	check(m != null and is_equal_approx(m.albedo_color.a, 0.25) and m.billboard_keep_scale and not m.vertex_color_use_as_albedo, "the clip's colour reaches a copy of the standard material: %s" % [m.albedo_color if m else null])
	var tiled := particle_drawn("_MainTex_ST.w", 1, standard)
	var t := tiled.material_override as BaseMaterial3D if tiled else null
	check(t != null and t.uv1_scale == Vector3.ONE and is_equal_approx(t.uv1_offset.y, -0.25), "a bound main texture V offset of 0.25 is Godot's 1 - 1 - 0.25: %s" % [t.uv1_offset if t else null])
	for d: MultiMeshInstance3D in [coloured, tiled]:
		if d:
			d.free()


## Under a Unity particle shader's record that enables emission, a clip's `_EmissionColor` reaches the particles'
## copy, linear, the channels it does not bind kept at the saved colour; under one that does not, it adds none: the
## synthetic fixture's first clip swaps the emitter's first material to its unknown record, made an unlit particle one.
## A legacy particle record's bound `_TintColor` is doubled.
func particle_emission() -> void:
	var edits := func(keywords: String) -> Dictionary:
		return {
			"{\"renderer\":12,\"slot\":0,\"keys\":[{\"time\":0.0,\"material\":0}]}": "{\"renderer\":12,\"slot\":0,\"keys\":[{\"time\":0.0,\"material\":5}]}",
			"{\"shader\":\"unknown\",\"shaderName\":\"Custom/Sparkles\",\"properties\":{},\"declared\":{},\"keywords\":[]": "{\"shader\":\"particles\",\"shaderName\":\"Particles/Standard Unlit\",\"properties\":{},\"declared\":{\"_EmissionColor\":{\"color\":[0.5,2,1,1]}},\"keywords\":[%s]" % keywords,
		}
	var glowing := particle_drawn("_EmissionColor.b", 1, edits.call("\"_EMISSION\""))
	var m := glowing.material_override as ShaderMaterial if glowing else null
	var want := Color(0.5, 2.0, 0.25).srgb_to_linear()
	var e: Variant = m.get_shader_parameter("emission") if m else null
	check(e is Vector3 and (e as Vector3).is_equal_approx(Vector3(want.r, want.g, want.b)), "the clip's emission channel reaches an emitting particle material, linear: %s" % [e])
	var dark := particle_drawn("_EmissionColor.b", 1, edits.call(""))
	var d := dark.material_override as ShaderMaterial if dark else null
	check(d != null and d.get_shader_parameter("emission") == null, "a particle material without emission takes none from the clip: %s" % [d.get_shader_parameter("emission") if d else null])
	var legacy := {
		"{\"renderer\":12,\"slot\":0,\"keys\":[{\"time\":0.0,\"material\":0}]}": "{\"renderer\":12,\"slot\":0,\"keys\":[{\"time\":0.0,\"material\":5}]}",
		"{\"shader\":\"unknown\",\"shaderName\":\"Custom/Sparkles\",\"properties\":{},\"declared\":{},\"keywords\":[]": "{\"shader\":\"particles\",\"shaderName\":\"Legacy Shaders/Particles/Additive\",\"properties\":{},\"declared\":{\"_TintColor\":{\"color\":[0.5,0.5,0.5,1]}},\"keywords\":[]",
	}
	var tinted := particle_drawn("_TintColor.a", 1, legacy)
	var t := tinted.material_override as ShaderMaterial if tinted else null
	var half := Color(0.5, 0.5, 0.5).srgb_to_linear().r
	var tint: Variant = t.get_shader_parameter("base_color") if t else null
	check(tint is Vector4 and (tint as Vector4).is_equal_approx(Vector4(2 * half, 2 * half, 2 * half, 0.5)), "the clip's _TintColor reaches a legacy particle material doubled, as its record's does: %s" % [tint])
	for x: MultiMeshInstance3D in [glowing, dark, tinted]:
		if x:
			x.free()


## Whether `mesh`'s first surface holds the vertices of glTF `node`'s mesh in the glTF's order.
func ordered(mesh: MeshInstance3D, model: AvatarModel, node: int) -> bool:
	var gltf: Dictionary = JSON.parse_string(model.document().get_string_from_utf8())
	var file: PackedByteArray = model.file()
	var accessor: Dictionary = gltf.accessors[int(gltf.meshes[int(gltf.nodes[node].mesh)].primitives[0].attributes.POSITION)]
	var view: Dictionary = gltf.bufferViews[int(accessor.bufferView)]
	var vertices: PackedVector3Array = mesh.mesh.surface_get_arrays(0)[Mesh.ARRAY_VERTEX]
	if vertices.size() != int(accessor.count):
		return false
	for v in vertices.size():
		var at := int(view.get("byteOffset", 0)) + 12 * v
		if vertices[v].distance_to(Vector3(file.decode_float(at), file.decode_float(at + 4), file.decode_float(at + 8))) > 1e-5:
			return false
	return true


func step_audio_link(link: AvatarAudioLink, samples: PackedVector2Array, into: Array) -> void:
	into.append(link.step(1.0 / 90.0, samples))


## AvatarAudioLink steps the core's analysis from a worker, and a material's AudioLink terms reach GDScript.
func audio_link() -> void:
	var link := AvatarAudioLink.new()
	var silent := link.step(1.0 / 90.0, PackedVector2Array())
	check(silent.size() == AvatarAudioLink.WIDTH * AvatarAudioLink.HEIGHT and silent.count(0.0) >= silent.size() - 1, "silence steps to a texture of zeros but the history timing")
	var tone := PackedVector2Array()
	tone.resize(AvatarAudioLink.SAMPLES + 90 * 534)
	for i in tone.size():
		var s := 0.25 * sin(TAU * 300.0 * i / 48000.0)
		tone[i] = Vector2(s, s)
	var texels := PackedFloat32Array()
	for frame in 90:
		var end := AvatarAudioLink.SAMPLES + int(frame * 48000.0 / 90.0)
		var out := []
		var task := WorkerThreadPool.add_task(step_audio_link.bind(link, tone.slice(0, end), out))
		WorkerThreadPool.wait_for_task_completion(task)
		texels = out[0]
	check(texels[AvatarAudioLink.WIDTH] > 0.9 and texels[0] == 0.0 and texels[2 * AvatarAudioLink.WIDTH] == 0.0 and texels[3 * AvatarAudioLink.WIDTH] == 0.0, "a 300 Hz tone fills the low mids alone: %s" % [[texels[0], texels[128], texels[256], texels[384]]])
	var image := Image.create_from_data(AvatarAudioLink.WIDTH, AvatarAudioLink.HEIGHT, false, Image.FORMAT_RF, texels.to_byte_array())
	check(image.get_pixel(0, 1).r == texels[AvatarAudioLink.WIDTH], "the texels make an image of FORMAT_RF row by row")

	var model: Variant = read("synthetic.glb")
	check(model is AvatarModel and (model as AvatarModel).audio_link(0) == null and (model as AvatarModel).audio_link(99) == null, "a material without AudioLink, or none, has no terms")
	var on := '"_Cutoff":{"float":0.5},"_EnableAudioLink":{"float":1.0},"_EmissionAL0Enabled":{"float":1.0},"_EmissionAL0StrengthMod":{"vector":[0.0,2.0,0.0,0.0]}'
	model = synthetic_with('"_Cutoff":{"float":0.5}', on)
	if model is AvatarModel:
		var terms: Variant = (model as AvatarModel).audio_link(0)
		check(terms is Dictionary and terms.anim_toggle == 1.0 and terms.emissions[0].add.range == [0.0, 2.0] and terms.emissions[0].add.band == "bass" and terms.emissions[0].multiply == null and terms.matcaps == [null, null, null, null], "a material's terms read: %s" % [terms])
