extends SceneTree

## Draws a quad under a Poiyomi Flat material whose hue turns with time through `replay/render.gd`'s frame drawing, with
## the engine's clock held as the replay holds it, at two frames, and checks each against the same material with its
## hue set to where it has turned by that frame's time.

const Render = preload("res://replay/render.gd")
const Toon = preload("res://addons/avatar_workshop/toon.gd")
const RenderState = preload("res://addons/avatar_workshop/render_state.gd")
const SIZE := 16
const RATE := 60.0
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


## The centre of the root viewport's image of `frame`, drawn by the replay, under a quad whose hue starts at `hue`
## and turns `speed` in Poiyomi's units.
func draw(frame: int, hue: float, speed: float) -> Color:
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
	var image: Image = await Render.draw(self, frame, RATE)
	scene.free()
	return image.get_pixel(SIZE / 2, SIZE / 2)


func off(a: Color, b: Color) -> float:
	return maxf(maxf(absf(a.r - b.r), absf(a.g - b.g)), absf(a.b - b.b))


func run() -> void:
	root.size = Vector2i(SIZE, SIZE)
	Render.clock(0, RATE)
	var still := await draw(0, 0.0, SPEED * 20.0)
	for frame in [75, 270]:
		var turned := await draw(frame, 0.0, SPEED * 20.0)
		var expected := await draw(frame, fmod(SPEED * frame / RATE, 1.0), 0.0)
		check(off(expected, still) > 0.2, "frame %d's hue differs from frame 0's: %s, %s" % [frame, expected, still])
		check(off(turned, expected) < 0.02, "at frame %d the hue has turned %.2f: drew %s, expected %s" % [frame, fmod(SPEED * frame / RATE, 1.0), turned, expected])
	if failures == 0:
		print("tests: ok")
	quit(1 if failures > 0 else 0)
