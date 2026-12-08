extends SceneTree

## Renders a particle quad under the Godot extension's copies of the synthetic fixture's lilToon and MToon materials and
## of a Unity particle shader's record put in place of its unknown one:
## drawn as meshes it is edge-on to a camera beside it; as camera-facing billboards it faces that camera and one above;
## as vertical billboards it faces the one beside and is edge-on to the one above; facing a camera, a billboard keeps the
## instance's scale, covering what the mesh-drawn quad does seen face on, and draws though the avatar's root is mirrored.
## An unlit particle record adds its emission colour where it enables emission, and only there; premultiplying, a
## transparent one vanishes.

const AvatarScene = preload("res://addons/avatar_workshop/avatar_scene.gd")
const FIXTURE := "res://avatar-core/fixtures/synthetic.glb"
const UNKNOWN := "{\"shader\":\"unknown\",\"shaderName\":\"Custom/Sparkles\",\"properties\":{},\"declared\":{},\"keywords\":[]"
const PARTICLES := 5
const GREY := "\"_Color\":{\"color\":[0.2,0.2,0.2,1]},\"_EmissionColor\":{\"color\":[0,0,2,1]}"
const PLAIN := [GREY, ""]
const GLOWING := [GREY, "\"_EMISSION\""]
## Grey at no alpha, blended premultiplied: its colour adds unless the shader premultiplies it away.
## A legacy tint doubling its alpha of 0.5 to exactly opaque, or of 0.8 past it, added by alpha.
const TINTED := "\"_TintColor\":{\"color\":[0.2,0.2,0.2,%s]},\"_SrcBlend\":{\"float\":5},\"_DstBlend\":{\"float\":1}"
const FADED := "\"_Color\":{\"color\":[0.5,0.5,0.5,0]},\"_SrcBlend\":{\"float\":1},\"_DstBlend\":{\"float\":10}"
var failures := 0


func check(ok: bool, label: String) -> void:
	if not ok:
		printerr("FAIL: " + label)
		failures += 1


func _initialize() -> void:
	run.call_deferred()


## The fixture instanced, its emitter's renderer drawing `mode` (Unity's render mode) with the record `first` in its
## first slot, the MToon record culling back faces, its unknown record the unlit particle one `particle` gives the
## declared properties and keywords of.
func opened(mode: int, first: int, particle := PLAIN) -> Dictionary:
	var glb := FileAccess.get_file_as_bytes(FIXTURE)
	var length := glb.decode_u32(12)
	var json := glb.slice(20, 20 + length).get_string_from_utf8().replace("\"m_RenderMode\":{\"int\":4}", "\"m_RenderMode\":{\"int\":%d}" % mode)
	json = json.replace("\"cull\":\"front\"", "\"cull\":\"back\"")
	json = json.replace(UNKNOWN, "{\"shader\":\"particles\",\"shaderName\":\"Particles/Standard Unlit\",\"properties\":{},\"declared\":{%s},\"keywords\":[%s]" % particle)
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
func copy(mode: int, first: int, particle := PLAIN) -> Material:
	var o := opened(mode, first, particle)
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


## The 64-pixel view of a half-scale unit quad at the origin, facing +Z, under `material`, seen from `eye`, its
## multimesh turned by `turn`; drawn in a floating-point buffer where `hdr`, whose blending clamps no alpha.
func view_of(material: Material, eye: Vector3, turn := Basis.IDENTITY, hdr := false) -> Image:
	var view := SubViewport.new()
	view.use_hdr_2d = hdr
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
	return image


## The share of the view's pixels the quad covers.
func coverage(material: Material, eye: Vector3, turn := Basis.IDENTITY) -> float:
	var image := await view_of(material, eye, turn)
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
	for shader: String in ["liltoon", "mtoon", "particles"]:
		var first := 1 if shader == "liltoon" else 2 if shader == "mtoon" else PARTICLES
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
	var plain := (await view_of(copy(0, PARTICLES), front)).get_pixel(32, 32)
	var glowing := (await view_of(copy(0, PARTICLES, GLOWING), front)).get_pixel(32, 32)
	print("unlit particle record at the quad's centre, without and with emission: %s %s" % [plain, glowing])
	check(plain.b < 0.5 and absf(plain.b - plain.r) < 0.05, "without its emission keyword a particle record adds none of its saved emission colour")
	check(glowing.b > 0.95 and absf(glowing.r - plain.r) < 0.05, "with it, the emission adds to the unlit colour")
	var faded := (await view_of(copy(0, PARTICLES, [FADED, "\"_ALPHAPREMULTIPLY_ON\""]), front)).get_pixel(32, 32)
	var added := (await view_of(copy(0, PARTICLES, [FADED, ""]), front)).get_pixel(32, 32)
	print("a transparent grey particle record blended premultiplied, with and without premultiplying: %s %s" % [faded, added])
	check(faded.get_luminance() < 0.01 and added.get_luminance() > 0.3, "premultiplying, a faded particle vanishes; without it its colour adds")
	var opaque := (await view_of(copy(0, PARTICLES, [TINTED % "0.5", ""]), front, Basis.IDENTITY, true)).get_pixel(32, 32)
	var past := (await view_of(copy(0, PARTICLES, [TINTED % "0.8", ""]), front, Basis.IDENTITY, true)).get_pixel(32, 32)
	print("a doubled legacy tint at alpha 0.5 and 0.8, added by alpha, linear: %s %s" % [opaque, past])
	check(opaque.get_luminance() > 0.03 and absf(past.r - opaque.r) < 0.005, "a doubled tint's alpha saturates at 1: a blend never weights the colour past it")
	print("particle billboard: %s" % ["ok" if failures == 0 else "FAILED"])
	quit(0 if failures == 0 else 1)
