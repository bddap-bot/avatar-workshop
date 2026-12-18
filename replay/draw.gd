## What the reference renderers share: material slots drawn unlit in colours naming their index, which
## `reference/compare.py`'s `ids` reads back, and the wait for Godot to draw everything in view.

const SLOTS := 256
const SLOT := "shader_type spatial;\nrender_mode unshaded, %s;\nuniform vec4 code : source_color;\nuniform sampler2D tex : hint_default_white;\nuniform vec4 st = vec4(1.0, 1.0, 0.0, 0.0);\nuniform float cutoff = -1.0;\nuniform float alpha = 1.0;\nvoid fragment() {\n\tALBEDO = code.rgb;\n\tif (texture(tex, UV * st.xy + st.zw).a * alpha < cutoff) discard;\n}\n"
const STILL_MS := 2000
const QUIET_MS := 30000
const MSAA := {1: Viewport.MSAA_DISABLED, 2: Viewport.MSAA_2X, 4: Viewport.MSAA_4X, 8: Viewport.MSAA_8X}

static var _shaders := {}
static var _compilations_when_still := -1
static var _compiled_since := 0


## Slot `index` drawn flat: red and green its index, blue 200. With `tex`, discarding where its alpha in Godot's UV
## space, scaled and offset by `st`, times `alpha`, is below `cutoff`.
static func slot(index: int, two_sided: bool, tex: Texture2D = null, st := Vector4(1, 1, 0, 0), cutoff := -1.0, alpha := 1.0) -> ShaderMaterial:
	var cull := "cull_disabled" if two_sided else "cull_back"
	if not _shaders.has(cull):
		_shaders[cull] = Shader.new()
		_shaders[cull].code = SLOT % cull
	var m := ShaderMaterial.new()
	m.shader = _shaders[cull]
	m.set_shader_parameter("code", Color8(8 + 16 * (index % 16), 8 + 16 * (index / 16), 200))
	if tex != null:
		m.set_shader_parameter("tex", tex)
		m.set_shader_parameter("st", st)
		m.set_shader_parameter("cutoff", cutoff)
		m.set_shader_parameter("alpha", alpha)
	return m


## Until a surface's pipeline is built, Godot draws it with its ubershader, whose pixels can differ, and the count of
## compilations asked for is all a script sees of them: the image holding still for STILL_MS with none asked for is taken
## as every pipeline built, and each render keeps that hold until no compilation has been seen asked for in QUIET_MS,
## for one still running. After that, the second frame after a pose is final, the first to draw a skinned mesh whole:
## Godot moves its culling bounds a frame after its skeleton.
## The caller holds the engine's clock at 0 from its first frame: a shader turning with TIME would otherwise change
## every frame, never holding still, and draw as far as the host had run.
static func settled(tree: SceneTree) -> void:
	assert(Engine.time_scale == 0.0, "Draw.settled draws with the engine's clock held at 0 from the first frame")
	for _i in 2:
		await tree.process_frame
	var asked := _compilations()
	if asked != _compilations_when_still:
		_compiled_since = Time.get_ticks_msec()
	elif Time.get_ticks_msec() - _compiled_since >= QUIET_MS:
		return
	var last := PackedByteArray()
	var still := Time.get_ticks_msec()
	while Time.get_ticks_msec() - still < STILL_MS:
		await tree.process_frame
		var now := tree.root.get_texture().get_image().get_data()
		var n := _compilations()
		if now != last or n != asked:
			last = now
			still = Time.get_ticks_msec()
		if n != asked:
			asked = n
			_compiled_since = still
	_compilations_when_still = asked


static func _compilations() -> int:
	var n := 0
	for source in [RenderingServer.RENDERING_INFO_PIPELINE_COMPILATIONS_CANVAS, RenderingServer.RENDERING_INFO_PIPELINE_COMPILATIONS_MESH,
			RenderingServer.RENDERING_INFO_PIPELINE_COMPILATIONS_SURFACE, RenderingServer.RENDERING_INFO_PIPELINE_COMPILATIONS_DRAW,
			RenderingServer.RENDERING_INFO_PIPELINE_COMPILATIONS_SPECIALIZATION]:
		n += RenderingServer.get_rendering_info(source)
	return n


## The count, `samples` or the next, at which this device draws a tilted edge with partly covered pixels; 0 where
## none up to 8 does. Godot asked for a count the device lacks draws with one sample, silently, where the harness's
## Unity drew lavapipe's next (it has 1, 4 and 8).
static func drawn_samples(tree: SceneTree, samples: int) -> int:
	if samples == 1:
		return 1
	var before := tree.root.msaa_3d
	var probe := Node3D.new()
	var camera := Camera3D.new()
	camera.position.z = 2.0
	probe.add_child(camera)
	var quad := MeshInstance3D.new()
	quad.mesh = QuadMesh.new()
	quad.rotation.z = 0.3
	var m := StandardMaterial3D.new()
	m.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	quad.material_override = m
	probe.add_child(quad)
	tree.root.add_child(probe)
	camera.make_current()
	var drawn := 0
	for n: int in [2, 4, 8]:
		if n < samples:
			continue
		tree.root.msaa_3d = MSAA[n]
		await settled(tree)
		var image := tree.root.get_texture().get_image()
		image.convert(Image.FORMAT_L8)
		var levels := {}
		for v in image.get_data():
			levels[v] = true
		if levels.size() > 2:
			drawn = n
			break
	tree.root.msaa_3d = before
	probe.free()
	return drawn


## Whether this engine's scene buffer mixes square roots: white at alpha 0.5 over black reads sRGB 137 there, 188 in
## linear light.
static func square_root_scene(tree: SceneTree) -> bool:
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
	tree.root.add_child(probe)
	camera.make_current()
	for _i in 5:
		await tree.process_frame
	var image := tree.root.get_texture().get_image()
	var mixed := image.get_pixel(image.get_width() / 2, image.get_height() / 2).r
	probe.free()
	return mixed < 0.64



## Has the root viewport draw through `camera`, a perspective one, with its rows running up from the bottom, as OpenGL
## draws into a render texture, so each pixel's multisamples sit where the reference harness's do: Vulkan places them
## from a pixel's top left corner, OpenGL from its bottom left. The view, and so every lookup a shader makes in it,
## stays the camera's; screen positions turn with the rows. Every triangle then turns the other way round on screen,
## which Godot culls and reports facing by, so the meshes under `scene` are turned back. A string names what under
## `scene` cannot be turned.
static func rows_up(tree: SceneTree, camera: Camera3D, scene: Node) -> String:
	var refused := reverse_winding(scene)
	if refused != "":
		return refused
	var flip := RowsUp.new()
	flip.camera = camera
	XRServer.add_interface(flip)
	flip.initialize()
	XRServer.primary_interface = flip
	tree.root.use_xr = true
	return ""


## Undoes `rows_up`, whose interface the engine must not still hold as it quits.
static func rows_down(tree: SceneTree) -> void:
	tree.root.use_xr = false
	var flip := XRServer.find_interface("rows up")
	if flip != null:
		flip.uninitialize()
		XRServer.remove_interface(flip)


static func upright(tree: SceneTree) -> Image:
	var image := tree.root.get_texture().get_image()
	if tree.root.use_xr:
		image.flip_y()
	return image


## A string names a node that draws geometry this cannot turn.
static func reverse_winding(node: Node) -> String:
	for n in [node] + node.find_children("*", "", true, false):
		if n is MeshInstance3D:
			if n.mesh != null:
				n.mesh = reversed(n.mesh)
		elif n is MultiMeshInstance3D:
			if n.multimesh != null:
				n.multimesh = n.multimesh.duplicate()
				if n.multimesh.mesh != null:
					n.multimesh.mesh = reversed(n.multimesh.mesh)
		elif n is GeometryInstance3D:
			return "%s draws a %s, whose triangles the replay cannot turn" % [n.name, n.get_class()]
	return ""


## `mesh` with each triangle's last two corners swapped, everything else, its shadow mesh's too, as it is. Lines and
## points have no winding and stay.
static func reversed(mesh: Mesh) -> ArrayMesh:
	var source := mesh as ArrayMesh
	if source == null:
		source = ArrayMesh.new()
		for i in mesh.get_surface_count():
			var primitive: int = RenderingServer.mesh_get_surface(mesh.get_rid(), i).primitive
			source.add_surface_from_arrays(primitive, mesh.surface_get_arrays(i))
			source.surface_set_material(i, mesh.surface_get_material(i))
	var out := source.duplicate() as ArrayMesh
	var surfaces: Array = source._get_surfaces()
	for s: Dictionary in surfaces:
		var primitive: int = s.primitive
		assert(primitive != Mesh.PRIMITIVE_TRIANGLE_STRIP, "a triangle strip's winding alternates; reverse_winding does not turn it")
		if primitive != Mesh.PRIMITIVE_TRIANGLES:
			continue
		if not s.has("index_data"):
			var order := PackedInt32Array()
			order.resize(s.vertex_count)
			for i in order.size():
				order[i] = i
			s.format = int(s.format) | Mesh.ARRAY_FORMAT_INDEX
			s.index_count = order.size()
			s.index_data = _indices(order, s.vertex_count)
		s.index_data = _swapped(s.index_data, s.vertex_count)
		# A surface's levels of detail alternate an edge length and its indices.
		var lods: Array = s.get("lods", [])
		for i in range(1, lods.size(), 2):
			lods[i] = _swapped(lods[i], s.vertex_count)
	out._set_surfaces(surfaces)
	if source.shadow_mesh != null:
		out.shadow_mesh = reversed(source.shadow_mesh)
	return out


## Godot stores a surface's indices in 16 bits while it has at most 65536 vertices, in 32 past that.
static func _indices(order: PackedInt32Array, vertices: int) -> PackedByteArray:
	if vertices <= 65536:
		var short := PackedByteArray()
		short.resize(order.size() * 2)
		for i in order.size():
			short.encode_u16(i * 2, order[i])
		return short
	return order.to_byte_array()


static func _swapped(data: PackedByteArray, vertices: int) -> PackedByteArray:
	var wide := vertices > 65536
	var order := data.to_int32_array() if wide else PackedInt32Array()
	if not wide:
		order.resize(data.size() / 2)
		for i in order.size():
			order[i] = data.decode_u16(i * 2)
	for t in range(0, order.size() - 2, 3):
		var c := order[t + 1]
		order[t + 1] = order[t + 2]
		order[t + 2] = c
	return _indices(order, vertices)


## A single view: the camera's, its projection's rows negated, which with the turn Godot gives every view puts the
## image's bottom row first in memory.
class RowsUp extends XRInterfaceExtension:
	var camera: Camera3D
	var on := false

	func _get_name() -> StringName:
		return &"rows up"

	func _get_capabilities() -> int:
		return XRInterface.XR_MONO

	func _initialize() -> bool:
		on = true
		return true

	func _uninitialize() -> void:
		on = false

	func _is_initialized() -> bool:
		return on

	func _get_view_count() -> int:
		return 1

	func _get_render_target_size() -> Vector2:
		return Vector2(camera.get_viewport().size)

	func _get_camera_transform() -> Transform3D:
		return camera.get_camera_transform()

	func _get_transform_for_view(_view: int, _origin: Transform3D) -> Transform3D:
		return camera.get_camera_transform()

	func _get_projection_for_view(_view: int, _aspect: float, _near: float, _far: float) -> PackedFloat64Array:
		var p := camera.get_camera_projection()
		var out := PackedFloat64Array()
		for c in [p.x, p.y, p.z, p.w]:
			out.append_array([c.x, -c.y, c.z, c.w])
		return out
