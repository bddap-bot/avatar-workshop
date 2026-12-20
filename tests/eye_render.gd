extends SceneTree
const Scene = preload("res://addons/avatar_workshop/avatar_scene.gd")
const Draw = preload("res://replay/draw.gd")


func _initialize() -> void:
	Engine.time_scale = 0
	run.call_deferred()


func run() -> void:
	var path = "res://avatar-core/fixtures/vrm/godette-0.x.vrm"
	var bytes = FileAccess.get_file_as_bytes(path)
	var doc = JSON.parse_string(bytes.slice(20, 20 + bytes.decode_u32(12)).get_string_from_utf8())
	var packed = Scene.pack(AvatarModel.read(bytes))
	var inst = Scene.instance(packed)
	root.add_child(inst.root)
	var ev = inst.evaluator
	var view = packed.json.descriptor.viewPosition
	var cam = Camera3D.new()
	root.add_child(cam)
	cam.position = Vector3(view[0], view[1], view[2] + 0.62)
	cam.fov = 34
	var light = DirectionalLight3D.new()
	root.add_child(light)
	light.rotation_degrees = Vector3(-20, 20, 0)
	var mesh: MeshInstance3D
	for i in doc.nodes.size():
		if doc.nodes[i].get("mesh", -1) == 0:
			for r in packed.renderers.size():
				if packed.json.renderers[r].node == i:
					mesh = inst.root.get_node(packed.renderers[r])
	var groups = doc.extensions.VRM.blendShapeMaster.blendShapeGroups
	var inputs = {
		"open": Vector3.ZERO,
		"blink": Vector3(1, 0, 0),
		"lookup": Vector3(0, 0, 1),
		"lookdown": Vector3(0, 0, -1),
		"lookleft": Vector3(0, 1, 0),
		"lookright": Vector3(0, -1, 0),
		"released": Vector3.ZERO,
	}
	var drawn := {}
	for pose in inputs:
		var eye: Vector3 = inputs[pose]
		ev.set_eyes(eye.x, eye.y, eye.z)
		for frame in 6:
			ev.evaluate(1.0 / 60.0, Transform3D.IDENTITY, [])
			ev.apply()
		await Draw.settled(self)
		drawn[pose] = root.get_texture().get_image().get_data()
	assert(drawn.open == drawn.released)

	# Draw the file's bindings directly, after the evaluator has finished.
	for pose in inputs:
		if pose in ["open", "released"]:
			continue
		for i in mesh.get_blend_shape_count():
			mesh.set_blend_shape_value(i, 0.0)
		for group in groups:
			if group.presetName == pose:
				for bind in group.binds:
					assert(bind.mesh == 0)
					mesh.set_blend_shape_value(bind.index, bind.weight / 100.0)
		await Draw.settled(self)
		var expected := root.get_texture().get_image().get_data()
		assert(expected != drawn.open, pose)
		assert(expected == drawn[pose], pose)
		print(pose, " matches source")
	quit()
