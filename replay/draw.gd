## What the reference renderers share: material slots drawn unlit in colours naming their index, which
## `reference/compare.py`'s `ids` reads back, and the wait for Godot to draw everything in view.

const SLOTS := 256
const SLOT := "shader_type spatial;\nrender_mode unshaded, %s;\nuniform vec4 code : source_color;\nuniform sampler2D tex : hint_default_white;\nuniform vec4 st = vec4(1.0, 1.0, 0.0, 0.0);\nuniform float cutoff = -1.0;\nuniform float alpha = 1.0;\nvoid fragment() {\n\tALBEDO = code.rgb;\n\tif (texture(tex, UV * st.xy + st.zw).a * alpha < cutoff) discard;\n}\n"
const STILL_MS := 2000

static var _shaders := {}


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


## Godot compiles a surface's pipeline on its first draw and leaves the surface out until it is ready: an engine that
## counts the draws it skipped is waited on until there are none, another until the image holds still for STILL_MS.
static func settled(tree: SceneTree) -> void:
	for _i in 3:
		await tree.process_frame
	var viewport := tree.root.get_viewport_rid()
	if ClassDB.class_has_integer_constant("RenderingServer", "VIEWPORT_RENDER_INFO_SKIPPED_DRAWS_IN_FRAME"):
		var skipped: int = ClassDB.class_get_integer_constant("RenderingServer", "VIEWPORT_RENDER_INFO_SKIPPED_DRAWS_IN_FRAME")
		var waited := 0
		while waited < 600 and RenderingServer.viewport_get_render_info(viewport, RenderingServer.VIEWPORT_RENDER_INFO_TYPE_VISIBLE, skipped) > 0:
			await tree.process_frame
			waited += 1
	else:
		var last := PackedByteArray()
		var still := Time.get_ticks_msec()
		while Time.get_ticks_msec() - still < STILL_MS:
			await tree.process_frame
			var now := tree.root.get_texture().get_image().get_data()
			if now != last:
				last = now
				still = Time.get_ticks_msec()
	for _i in 3:
		await tree.process_frame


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
