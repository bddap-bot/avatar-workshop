## A recording of an avatar in Unity (`reference/run.sh`): the renders it holds, and the camera and light it was drawn by.

const AMBIENT_SH := ["unity_SHAr", "unity_SHAg", "unity_SHAb", "unity_SHBr", "unity_SHBg", "unity_SHBb", "unity_SHC"]
## An ambient probe coefficient past this, other than the constant term, is light that varies with direction.
const AMBIENT_FLAT := 1e-4

## The harness's environment map: linear light, its top row up, its centre column Unity's +Z, longitude turning toward
## Unity's +X, which is Godot's -X. Longitude wraps; latitude stops at the first and last rows' centres.
const ENVIRONMENT_SKY := "shader_type sky;\nuniform sampler2D map : filter_linear, repeat_enable;\nvoid sky() {\n\tvec3 d = vec3(-EYEDIR.x, EYEDIR.y, EYEDIR.z);\n\tfloat edge = 0.5 / float(textureSize(map, 0).y);\n\tvec2 uv = vec2(atan(d.x, d.z) / TAU + 0.5, clamp(0.5 - asin(clamp(d.y, -1.0, 1.0)) / PI, edge, 1.0 - edge));\n\tCOLOR = texture(map, uv).rgb;\n}\n"


## Each render `renders.tsv` names, by frame: its image's name and the shader time the harness drew it at. A string
## names what is missing.
static func renders(recording: String) -> Variant:
	var out := {}
	for line in FileAccess.get_file_as_string(recording.path_join("renders.tsv")).split("\n", false):
		var r := line.split("\t")
		if r.size() != 6 or not r[5].is_valid_float():
			return "the recording's renders.tsv records no shader time for %s: record it again" % r[0]
		out[int(r[1])] = {"name": r[0], "time": float(r[5])}
	if out.is_empty():
		return "the recording's renders.tsv names no render"
	return out


## What `camera.json`'s `lighting` records Unity handing its shaders, as Godot takes it: the light's colour, and an
## Environment whose ambient light is the ambient probe and whose sky, reflected and drawn by no background, is the
## environment map. A string names what the replay cannot light from.
static func lighting(spec: Dictionary, recording: String) -> Variant:
	var record: Variant = spec.get("lighting")
	if not record is Dictionary:
		return "the recording's camera.json records no lighting: record it again"
	var c: Variant = record.get("light_color")
	var sh: Variant = record.get("ambient_sh")
	if not (c is Array and c.size() == 3 and sh is Dictionary and record.get("environment") is String):
		return "the recording's lighting record is incomplete: %s" % [record]
	for k in AMBIENT_SH:
		if not (sh.get(k) is Array and sh[k].size() == 4):
			return "the recording's ambient probe lacks %s" % k
		for i in (4 if k.begins_with("unity_SHB") else 3):
			if absf(sh[k][i]) > AMBIENT_FLAT:
				return "the recording's ambient probe varies with direction (%s[%d] = %s), which the replay does not draw" % [k, i, sh[k][i]]
	var image := Image.load_from_file(recording.path_join(record.environment))
	if image == null:
		return "the recording's environment map %s does not load" % record.environment
	var sky_shader := Shader.new()
	sky_shader.code = ENVIRONMENT_SKY
	var sky_material := ShaderMaterial.new()
	sky_material.shader = sky_shader
	sky_material.set_shader_parameter("map", ImageTexture.create_from_image(image))
	var env := Environment.new()
	env.sky = Sky.new()
	env.sky.sky_material = sky_material
	env.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	env.ambient_light_color = Color(sh.unity_SHAr[3], sh.unity_SHAg[3], sh.unity_SHAb[3]).linear_to_srgb()
	env.reflected_light_source = Environment.REFLECTION_SOURCE_SKY
	env.tonemap_mode = Environment.TONE_MAPPER_LINEAR
	return {"light_color": Color(c[0], c[1], c[2]).linear_to_srgb(), "environment": env}


## The camera and light of `spec` (camera.json), lit as `lighting` read it, about the avatar root's pose `at` on the
## recording's first frame, where Unity's stay: a node holding a WorldEnvironment, the Camera3D `camera` and a light.
static func stage(spec: Dictionary, lit: Dictionary, at: Transform3D) -> Node3D:
	var out := Node3D.new()
	var env: Environment = lit.environment
	env.background_mode = Environment.BG_COLOR
	env.background_color = Color(spec.background[0], spec.background[1], spec.background[2])
	var world := WorldEnvironment.new()
	world.environment = env
	out.add_child(world)
	var camera := Camera3D.new()
	camera.name = "camera"
	camera.fov = float(spec.fov_vertical)
	camera.near = 0.05
	camera.far = 50.0
	var p: Array = spec.position
	# A Unity camera looks down its +Z, a Godot one down its -Z.
	camera.transform = at * Transform3D(_turn(spec.rotation_euler) * Basis(Vector3.UP, PI), Vector3(-p[0], p[1], p[2]))
	out.add_child(camera)
	var light := DirectionalLight3D.new()
	light.name = "sun"
	light.light_color = lit.light_color
	light.basis = at.basis * Basis.looking_at(_turn(spec.light_euler) * Vector3.BACK)
	out.add_child(light)
	return out


## Unity's Euler degrees, applied Z, then X, then Y, in these axes (X mirrored).
static func _turn(euler: Array) -> Basis:
	var q := Quaternion.from_euler(Vector3(deg_to_rad(euler[0]), deg_to_rad(euler[1]), deg_to_rad(euler[2])))
	return Basis(Quaternion(q.x, -q.y, -q.z, q.w))
