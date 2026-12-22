extends SceneTree

## Lights a scene as `replay/render.gd` lights a recording from what `camera.json`'s `lighting` records, and checks
## it: the light's colour, the ambient probe's constant term as the ambient light, a probe that varies with
## direction refused, and the environment map drawn the way the harness lays it out (`reference/Editor/Lighting.cs`),
## seen as a sky along six directions.

const Reference = preload("res://addons/avatar_workshop/reference.gd")
const W := 256
const H := 128
var failures := 0


func check(ok: bool, label: String) -> void:
	if not ok:
		printerr("FAIL: " + label)
		failures += 1


func _initialize() -> void:
	run.call_deferred()


func flat_sh(constant: Vector3) -> Dictionary:
	var zero := [0.0, 0.0, 0.0, 0.0]
	return {
		"unity_SHAr": [0.0, 0.0, 0.0, constant.x], "unity_SHAg": [0.0, 0.0, 0.0, constant.y], "unity_SHAb": [0.0, 0.0, 0.0, constant.z],
		"unity_SHBr": zero, "unity_SHBg": zero, "unity_SHBb": zero, "unity_SHC": zero,
	}


## The harness's environment map with each texel's Unity direction as its colour, d * 0.5 + 0.5: column and row
## centres as `Lighting.shader` places them, rows written top first as Unity encodes a texture.
func direction_map() -> Image:
	var image := Image.create_empty(W, H, false, Image.FORMAT_RGBF)
	for row in H:
		var latitude := ((H - 1 - row + 0.5) / H - 0.5) * PI
		for column in W:
			var longitude := ((column + 0.5) / W - 0.5) * TAU
			var d := Vector3(sin(longitude) * cos(latitude), sin(latitude), cos(longitude) * cos(latitude))
			var c := d * 0.5 + Vector3.ONE * 0.5
			image.set_pixel(column, row, Color(c.x, c.y, c.z))
	return image


func run() -> void:
	var dir := OS.get_user_data_dir().path_join("replay_lighting")
	DirAccess.make_dir_recursive_absolute(dir)
	check(direction_map().save_exr(dir.path_join("environment.exr")) == OK, "the test's environment map saves")
	var spec := {"lighting": {"light_color": [2.0, 1.0, 0.5], "ambient_sh": flat_sh(Vector3(0.1, 0.2, 0.3)), "environment": "environment.exr"}}
	var lit: Variant = Reference.lighting(spec, dir)
	check(lit is Dictionary, "a flat probe lights: %s" % [lit])
	if failures > 0:
		quit(1)
		return
	var linear: Color = (lit.light_color as Color).srgb_to_linear()
	check(linear.is_equal_approx(Color(2.0, 1.0, 0.5)), "the light's colour, past 1 where Unity's is, in linear light: %s" % linear)
	var env: Environment = lit.environment
	var ambient := env.ambient_light_color.srgb_to_linear()
	check(env.ambient_light_source == Environment.AMBIENT_SOURCE_COLOR and ambient.is_equal_approx(Color(0.1, 0.2, 0.3)), "the ambient light is the probe's constant term, in linear light: %s" % ambient)
	check(env.reflected_light_source == Environment.REFLECTION_SOURCE_SKY, "reflections come from the environment map")
	for k in ["unity_SHAr", "unity_SHBb", "unity_SHC"]:
		var sh := flat_sh(Vector3(0.1, 0.1, 0.1))
		var v: Array = (sh[k] as Array).duplicate()
		v[1] = 0.01
		sh[k] = v
		var refused: Variant = Reference.lighting({"lighting": {"light_color": [1.0, 1.0, 1.0], "ambient_sh": sh, "environment": "environment.exr"}}, dir)
		check(refused is String and (refused as String).contains(k), "a probe whose %s varies with direction is refused: %s" % [k, refused])
	check(Reference.lighting({}, dir) is String, "a recording without lighting is refused")
	var partial := flat_sh(Vector3.ZERO)
	partial.erase("unity_SHBg")
	check(Reference.lighting({"lighting": {"light_color": [1.0, 1.0, 1.0], "ambient_sh": partial, "environment": "environment.exr"}}, dir) is String, "a probe missing a coefficient is refused")
	check(Reference.lighting({"lighting": {"light_color": [1.0, 1.0], "ambient_sh": flat_sh(Vector3.ZERO), "environment": "environment.exr"}}, dir) is String, "a short light colour is refused")
	check(Reference.lighting({"lighting": {"light_color": [1.0, 1.0, 1.0], "ambient_sh": flat_sh(Vector3.ZERO), "environment": "absent.exr"}}, dir) is String, "a missing environment map is refused")

	root.size = Vector2i(64, 64)
	env.background_mode = Environment.BG_SKY
	var world := WorldEnvironment.new()
	world.environment = env
	root.add_child(world)
	var camera := Camera3D.new()
	camera.fov = 10.0
	root.add_child(camera)
	camera.make_current()
	for godot in [Vector3.RIGHT, Vector3.LEFT, Vector3.UP, Vector3.DOWN, Vector3.FORWARD, Vector3.BACK]:
		var up := Vector3.BACK if absf(godot.y) > 0.5 else Vector3.UP
		camera.basis = Basis.looking_at(godot, up)
		for i in 4:
			await process_frame
		await RenderingServer.frame_post_draw
		var seen := root.get_texture().get_image().get_pixel(32, 32)
		var unity := Vector3(-godot.x, godot.y, godot.z) * 0.5 + Vector3.ONE * 0.5
		var expected := Color(unity.x, unity.y, unity.z).linear_to_srgb()
		var off := maxf(maxf(absf(seen.r - expected.r), absf(seen.g - expected.g)), absf(seen.b - expected.b))
		check(off < 0.03, "looking along Godot %s the sky shows Unity %s: %s, expected %s" % [godot, unity * 2.0 - Vector3.ONE, seen, expected])
	if failures == 0:
		print("tests: ok")
	quit(1 if failures > 0 else 0)
