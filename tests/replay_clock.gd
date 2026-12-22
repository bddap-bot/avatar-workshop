extends SceneTree

## Draws a quad under a Poiyomi Flat material whose hue turns with time through `replay/render.gd`'s render drawing,
## with the engine's clock held as the replay holds it, at the shader time a synthetic recording's `renders.tsv` records
## for each of two frames, which is not the frame over the rate, and checks each against the same material with its hue
## set to where it has turned by that time. A `renders.tsv` without the time is refused.

const Reference = preload("res://addons/avatar_workshop/reference.gd")
const Render = preload("res://replay/render.gd")
const Toon = preload("res://addons/avatar_workshop/toon.gd")
const RenderState = preload("res://addons/avatar_workshop/render_state.gd")
const SIZE := 16
const RATE := 60.0
## Each render's frame and the shader time the synthetic recording holds for it.
const RECORDED := {75: 0.75, 270: 1.5}
## Turns of hue a second: Poiyomi's speed is in its `_Time.x`, seconds over 20.
const SPEED := 0.4
var failures := 0


func check(ok: bool, label: String) -> void:
	if not ok:
		printerr("FAIL: " + label)
		failures += 1


func _init() -> void:
	Engine.time_scale = 0.0
	run.call_deferred()


func f(v: float) -> Dictionary:
	return {"float": v}


## The centre of the root viewport's image of `render`, drawn by the replay, under a quad whose hue starts at `hue` and
## turns `speed` in Poiyomi's units.
func draw(render: Dictionary, hue: float, speed: float) -> Color:
	var declared := {
		"_LightingMode": f(5), "_Color": {"color": [0.8, 0.4, 0.2, 1.0]}, "_MainColorAdjustToggle": f(1),
		"_MainHueShiftToggle": f(1), "_MainHueShiftColorSpace": f(1), "_MainHueShift": f(hue), "_MainHueShiftSpeed": f(speed),
	}
	var scene := Node3D.new()
	var env := WorldEnvironment.new()
	env.environment = Environment.new()
	env.environment.background_mode = Environment.BG_COLOR
	env.environment.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	env.environment.ambient_light_color = Color.BLACK
	RenderState.set_ambient(env.environment)
	scene.add_child(env)
	scene.add_child(DirectionalLight3D.new())
	var camera := Camera3D.new()
	camera.projection = Camera3D.PROJECTION_ORTHOGONAL
	camera.size = 1.0
	camera.position.z = 1.0
	scene.add_child(camera)
	var quad := MeshInstance3D.new()
	quad.mesh = QuadMesh.new()
	quad.scale = Vector3.ONE * 2.0
	quad.material_override = Toon.material({"shader": "poiyomi", "keywords": [], "declared": declared}, [], null, 0, false)
	scene.add_child(quad)
	root.add_child(scene)
	camera.make_current()
	var image: Image = await Render.draw(self, render)
	scene.free()
	return image.get_pixel(SIZE / 2, SIZE / 2)


func off(a: Color, b: Color) -> float:
	return maxf(maxf(absf(a.r - b.r), absf(a.g - b.g)), absf(a.b - b.b))


## A recording directory holding only `renders.tsv` with these lines.
func recording(name: String, lines: PackedStringArray) -> String:
	var dir := OS.get_user_data_dir().path_join("replay_clock").path_join(name)
	DirAccess.make_dir_recursive_absolute(dir)
	var file := FileAccess.open(dir.path_join("renders.tsv"), FileAccess.WRITE)
	file.store_string("\n".join(lines) + "\n")
	file.close()
	return dir


func run() -> void:
	root.size = Vector2i(SIZE, SIZE)
	var lines := PackedStringArray()
	for frame in RECORDED:
		lines.append("render/%04d.png\t%d\t0\t-\tstep\t%s" % [lines.size(), frame, RECORDED[frame]])
	var untimed: Variant = Reference.renders(recording("untimed", PackedStringArray(["render/0000.png\t75\t0\t-\tstep"])))
	check(untimed is String and "shader time" in untimed, "a renders.tsv without the shader time is refused: %s" % [untimed])
	var renders: Variant = Reference.renders(recording("timed", lines))
	if not (renders is Dictionary and renders.size() == RECORDED.size()):
		printerr("FAIL: the synthetic renders.tsv reads back: %s" % [renders])
		quit(1)
		return
	RenderState.set_clock(0.0)
	var held := {"time": 0.0}
	var still := await draw(held, 0.0, SPEED * 20.0)
	for frame in RECORDED:
		check(renders[frame].time == RECORDED[frame], "frame %d reads its recorded time %s: %s" % [frame, RECORDED[frame], renders[frame].time])
		var turned := await draw(renders[frame], 0.0, SPEED * 20.0)
		var expected := await draw(held, fmod(SPEED * RECORDED[frame], 1.0), 0.0)
		var at_rate := await draw(held, fmod(SPEED * frame / RATE, 1.0), 0.0)
		check(off(expected, still) > 0.2, "frame %d's hue differs from time 0's: %s, %s" % [frame, expected, still])
		check(off(expected, at_rate) > 0.2, "frame %d's recorded time draws apart from its frame over the rate: %s, %s" % [frame, expected, at_rate])
		check(off(turned, expected) < 0.02, "at frame %d the hue has turned %.2f: drew %s, expected %s" % [frame, fmod(SPEED * RECORDED[frame], 1.0), turned, expected])
	if failures == 0:
		print("tests: ok")
	quit(1 if failures > 0 else 0)
