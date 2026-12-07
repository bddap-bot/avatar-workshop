extends SceneTree

## Renders a particle quad under the Godot extension's copies of the synthetic fixture's lilToon and MToon materials:
## drawn as meshes it is edge-on to a camera beside it; as camera-facing billboards it faces that camera and one above;
## as vertical billboards it faces the one beside and is edge-on to the one above; facing a camera, a billboard keeps the
## instance's scale, covering what the mesh-drawn quad does seen face on, and draws though the avatar's root is mirrored.

const AvatarScene = preload("res://addons/avatar_workshop/avatar_scene.gd")
const FIXTURE := "res://avatar-core/fixtures/synthetic.glb"
var failures := 0


func check(ok: bool, label: String) -> void:
	if not ok:
		printerr("FAIL: " + label)
		failures += 1


func _initialize() -> void:
	run.call_deferred()


## The fixture instanced, its emitter's renderer drawing `mode` (Unity's render mode) with the record `first` in its
## first slot, the MToon record culling back faces.
func opened(mode: int, first: int) -> Dictionary:
	var glb := FileAccess.get_file_as_bytes(FIXTURE)
	var length := glb.decode_u32(12)
	var json := glb.slice(20, 20 + length).get_string_from_utf8().replace("\"m_RenderMode\":{\"int\":4}", "\"m_RenderMode\":{\"int\":%d}" % mode)
	json = json.replace("\"cull\":\"front\"", "\"cull\":\"back\"")
	var text := json.replace("{\"node\":12,\"enabled\":true,\"materials\":[1,2]}", "{\"node\":12,\"enabled\":true,\"materials\":[%d,2]}" % first).to_utf8_buffer()
	while text.size() % 4 != 0:
		text.append(0x20)
	var edited := glb.slice(0, 20) + text + glb.slice(20 + length)
	edited.encode_u32(8, edited.size())
	edited.encode_u32(12, text.size())
	return AvatarScene.instance(AvatarScene.pack(AvatarModel.read(edited)))


func particles(o: Dictionary) -> MultiMeshInstance3D:
	return (o.root as Node).find_children("particles *", "MultiMeshInstance3D", true, false)[0]


## The extension's material for the emitter before a frame.
func copy(mode: int, first: int) -> Material:
	var o := opened(mode, first)
	var m: Material = particles(o).material_override
	(o.root as Node).free()
	return m


## The turn `apply` gives the emitter's multimesh after a frame under a mirrored root.
func mirrored_turn() -> Basis:
	var o := opened(0, 1)
	var ev: AvatarEvaluator = o.evaluator
	ev.evaluate(1.0 / 60.0, Transform3D(Basis(Vector3.UP, 0.5).scaled_local(Vector3(-1, 1, 1)), Vector3(1, 0, 0)), [])
	ev.apply()
	var turn := particles(o).transform.basis
	(o.root as Node).free()
	return turn


## The share of a 64-pixel view's pixels a half-scale unit quad at the origin, facing +Z, covers under `material`, seen
## from `eye`, its multimesh turned by `turn`.
func coverage(material: Material, eye: Vector3, turn := Basis.IDENTITY) -> float:
	var view := SubViewport.new()
	view.size = Vector2i(64, 64)
	view.render_target_update_mode = SubViewport.UPDATE_ALWAYS
	var world := Node3D.new()
	view.add_child(world)
	var env := WorldEnvironment.new()
	env.environment = Environment.new()
	env.environment.background_mode = Environment.BG_COLOR
	env.environment.background_color = Color.BLACK
	world.add_child(env)
	var light := DirectionalLight3D.new()
	world.add_child(light)
	light.look_at_from_position(eye, Vector3.ZERO, Vector3.FORWARD if eye.y > 0.5 else Vector3.UP)
	var camera := Camera3D.new()
	world.add_child(camera)
	camera.look_at_from_position(eye, Vector3.ZERO, Vector3.FORWARD if eye.y > 0.5 else Vector3.UP)
	camera.current = true
	var multimesh := MultiMesh.new()
	multimesh.transform_format = MultiMesh.TRANSFORM_3D
	multimesh.use_custom_data = true
	multimesh.mesh = QuadMesh.new()
	multimesh.instance_count = 1
	multimesh.set_instance_transform(0, Transform3D(Basis.from_scale(Vector3.ONE * 0.5), Vector3.ZERO))
	var quad := MultiMeshInstance3D.new()
	quad.multimesh = multimesh
	quad.basis = turn
	quad.material_override = material
	world.add_child(quad)
	root.add_child(view)
	for i in 4:
		await process_frame
	await RenderingServer.frame_post_draw
	var image := view.get_texture().get_image()
	view.free()
	var lit := 0
	for y in image.get_height():
		for x in image.get_width():
			if image.get_pixel(x, y).get_luminance() > 0.02:
				lit += 1
	return float(lit) / (image.get_width() * image.get_height())


func run() -> void:
	var beside := Vector3(1, 0, 0)
	var above := Vector3(0, 1, 0)
	var front := Vector3(0, 0, 1)
	for shader: String in ["liltoon", "mtoon"]:
		var first := 1 if shader == "liltoon" else 2
		var seen := {}
		for mode: int in [4, 0, 3]:
			var m := copy(mode, first)
			seen[mode] = [await coverage(m, beside), await coverage(m, above), await coverage(m, front)]
		print("%s coverage beside, above, in front, by render mode: %s" % [shader, seen])
		check(seen[4][0] < 0.01, "%s: a mesh-drawn quad is edge-on to a camera beside it" % shader)
		check(seen[0][0] > 0.05 and seen[0][1] > 0.05, "%s: a camera-facing billboard faces a camera beside it and one above" % shader)
		check(seen[4][2] > 0.05 and absf(seen[0][0] - seen[4][2]) < 0.1 * seen[4][2], "%s: a camera-facing billboard keeps the instance's scale" % shader)
		check(seen[3][0] > 0.05 and seen[3][1] < 0.01, "%s: a vertical billboard faces a camera beside it and is edge-on to one above" % shader)
	var facing := await coverage(copy(0, 2), beside, mirrored_turn())
	print("mtoon billboard under a mirrored root, seen beside: %s" % facing)
	check(facing > 0.05, "a camera-facing billboard culling back faces draws under a mirrored root")
	print("particle billboard: %s" % ["ok" if failures == 0 else "FAILED"])
	quit(0 if failures == 0 else 1)
