extends SceneTree

## Textures sample as Unity samples them. The Unity fixture's model, its one image named by a Bilinear texture at
## anisotropy level 1 and a Point texture at level 16 under a forced Anisotropic Textures setting, packs into two
## textures, one anisotropic at 9 and blended within a level, one nearest and isotropic, each reading one mip level, and
## a toon material built on them defines each uniform's filter and sampling so, and a fallback material its own texture's filter. Drawn in 3D on lavapipe, a texture whose
## every level is one colour reads, through `aw_sample`, exactly the one level llvmpipe's `*_MIPMAP_NEAREST` sampler
## takes at the anisotropy asked, under isotropic and anisotropic gradients, and a blend of two levels mixes them as
## llvmpipe's `*_MIPMAP_LINEAR` sampler does at that anisotropy; and a sampler declared anisotropic reads a sharper
## level than one that is not, at the project's anisotropy; explicit gradients read the isotropic level under either.

const AvatarScene = preload("res://addons/avatar_workshop/avatar_scene.gd")
const RenderState = preload("res://addons/avatar_workshop/render_state.gd")
const Toon = preload("res://addons/avatar_workshop/toon.gd")
const FIXTURES := "res://avatar-core/fixtures/"
const SIDE := 256
const VIEW := 16
const LEVELS: Array[Color] = [Color(1, 0, 0), Color(0, 1, 0), Color(0, 0, 1), Color(1, 1, 0), Color(0, 1, 1), Color(1, 0, 1), Color(1, 1, 1), Color(0, 0, 0)]
var failures := 0
var checks := 0


func check(ok: bool, label: String) -> void:
	checks += 1
	if not ok:
		printerr("FAIL: " + label)
		failures += 1


func _initialize() -> void:
	run.call_deferred()


## The Unity fixture's model with a second texture of its one image, the first Bilinear at anisotropy level 1 and the
## second Point at level 16, exported under a forced Anisotropic Textures setting; its textured material draws the Point
## one, and a copy of it appended last the Bilinear one.
func model() -> Variant:
	var glb := FileAccess.get_file_as_bytes(FIXTURES + "unity-synthetic.glb")
	var length := glb.decode_u32(12)
	var json: Dictionary = JSON.parse_string(glb.slice(20, 20 + length).get_string_from_utf8())
	var bin := glb.slice(20 + length + 8)
	json.samplers = [{"magFilter": 9729, "minFilter": 9985}, {"magFilter": 9728, "minFilter": 9984}]
	json.textures = [{"source": 0, "sampler": 0}, {"source": 0, "sampler": 1}]
	json.extensions.AW_avatar.textureAnisoLevels = [1, 16]
	var textured := (json.materials as Array).find_custom(func(f: Dictionary) -> bool: return f.get("pbrMetallicRoughness", {}).has("baseColorTexture"))
	json.materials[textured].pbrMetallicRoughness.baseColorTexture.index = 1
	var bilinear: Dictionary = json.materials[textured].duplicate(true)
	bilinear.pbrMetallicRoughness.baseColorTexture.index = 0
	json.materials.append(bilinear)
	json.extensions.AW_avatar.materials.append(json.extensions.AW_avatar.materials[textured].duplicate(true))
	json.extensions.AW_avatar.anisotropicTextures = "forceEnable"
	# JSON parses every number as a float; the model's integers must be written back without a fraction.
	var whole := RegEx.create_from_string("(?<=[\\[:,])(-?\\d+)\\.0(?=[,\\]}])")
	var text := whole.sub(JSON.stringify(json), "$1", true).to_utf8_buffer()
	while text.size() % 4 != 0:
		text.append(0x20)
	var out := PackedByteArray()
	out.append_array(PackedInt32Array([0x46546C67, 2, 12 + 8 + text.size() + 8 + bin.size(), text.size(), 0x4E4F534A]).to_byte_array())
	out.append_array(text)
	out.append_array(PackedInt32Array([bin.size(), 0x004E4942]).to_byte_array())
	out.append_array(bin)
	return AvatarModel.read(out)


## A texture whose every mip level is one solid colour of `LEVELS`, level by level.
func levelled() -> ImageTexture:
	var data := PackedByteArray()
	var side := SIDE
	var level := 0
	while side >= 1:
		var c := LEVELS[mini(level, LEVELS.size() - 1)]
		for i in side * side:
			data.append_array(PackedByteArray([c.r8, c.g8, c.b8, 255]))
		side >>= 1
		level += 1
	return ImageTexture.create_from_image(Image.create_from_data(SIDE, SIDE, true, Image.FORMAT_RGBA8, data))


## llvmpipe's level of detail with `anisotropy` where a pixel steps `dx` and `dy` texels along the texture's axes: half
## the piecewise linear log2 of the squared step, the major step over the ratio clamped to the anisotropy or for none
## the larger step.
func lod(dx: float, dy: float, anisotropy: float) -> float:
	var major := maxf(dx, dy)
	var step := major / clampf(major / minf(dx, dy), 1.0, anisotropy) if anisotropy > 1 else major
	var e := floorf(log(step * step) / log(2.0))
	return 0.5 * (e + step * step / pow(2.0, e) - 1.0)


## The level llvmpipe's `*_MIPMAP_NEAREST` sampler reads there, its level of detail clamped as OpenGL clamps it.
func nearest_level(dx: float, dy: float, anisotropy: float) -> int:
	return maxi(int(floorf(lod(dx, dy, anisotropy) + 0.5)), 0)


func draw(material: ShaderMaterial) -> Image:
	var view := SubViewport.new()
	view.size = Vector2i(VIEW, VIEW)
	view.render_target_update_mode = SubViewport.UPDATE_ALWAYS
	view.own_world_3d = true
	var camera := Camera3D.new()
	camera.projection = Camera3D.PROJECTION_ORTHOGONAL
	camera.size = 2.0
	camera.position = Vector3(0, 0, 1)
	view.add_child(camera)
	var quad := MeshInstance3D.new()
	quad.mesh = QuadMesh.new()
	(quad.mesh as QuadMesh).size = Vector2(4, 4)
	quad.material_override = material
	view.add_child(quad)
	root.add_child(view)
	for i in 4:
		await process_frame
	await RenderingServer.frame_post_draw
	var drawn := view.get_texture().get_image()
	view.free()
	return drawn


## Each pixel's distance to the nearest of `LEVELS` and which it is, over the whole image: [worst distance, levels].
func levels_in(image: Image) -> Array:
	var worst := 0.0
	var seen := {}
	for y in image.get_height():
		for x in image.get_width():
			var c := image.get_pixel(x, y)
			var best := INF
			var at := -1
			for i in LEVELS.size():
				var d := maxf(maxf(absf(c.r - LEVELS[i].r), absf(c.g - LEVELS[i].g)), absf(c.b - LEVELS[i].b))
				if d < best:
					best = d
					at = i
			worst = maxf(worst, best)
			seen[at] = true
	return [worst, seen.keys()]


func run() -> void:
	var anisotropy := 1 << int(ProjectSettings.get_setting("rendering/textures/default_filters/anisotropic_filtering_level"))
	check(anisotropy >= 9, "the project samples anisotropic textures at 9 or more, as Unity forces them: %d" % anisotropy)
	var m: Variant = model()
	check(m is AvatarModel, "the fixture with two samplers reads: %s" % [m])
	if failures > 0:
		quit(1)
		return
	var state := GLTFState.new()
	var packed := AvatarScene.pack(m, state)
	var textures: Array = packed.textures
	var bilinear := Vector3i(0, 1, 9)
	var point := Vector3i(1, 1, 1)
	check(textures.size() == 2 and textures[0].get_meta(RenderState.SAMPLING) == bilinear, "the Bilinear texture at level 1, forced, reads one level at anisotropy 9: %s" % [textures[0].get_meta(RenderState.SAMPLING, null)])
	check(textures.size() == 2 and textures[1].get_meta(RenderState.SAMPLING) == point, "the Point texture at level 16, forced, is nearest, isotropic and reads one level: %s" % [textures[1].get_meta(RenderState.SAMPLING, null)])
	check(textures.size() == 2 and textures[0] != textures[1], "the image's two samplings are two textures")
	var fallback: Array = state.get_materials().filter(func(f: Material) -> bool: return f is BaseMaterial3D and f.albedo_texture != null)
	var filters: Array = fallback.map(func(f: BaseMaterial3D) -> int: return f.texture_filter)
	check(filters == [BaseMaterial3D.TEXTURE_FILTER_NEAREST_WITH_MIPMAPS, BaseMaterial3D.TEXTURE_FILTER_LINEAR_WITH_MIPMAPS_ANISOTROPIC], "fallback materials take their own texture's filter, the Point one nearest and the forced Bilinear one anisotropic: %s" % [filters])
	var record := {"shader": "liltoon", "declared": {"_MainTex": {"texture": {"texture": 0}}, "_UseShadow": {"float": 1.0}, "_ShadowColorTex": {"texture": {"texture": 1}}}}
	var toon := Toon.material(record, textures, null, 0, false)
	var code := toon.shader.code if toon != null else ""
	check(code.contains("#define FILTER_base_texture filter_linear_mipmap_anisotropic\n#define SAMPLING_base_texture vec2(1.0, 9.0)\n"), "the base texture samples anisotropically from one level")
	check(code.contains("#define FILTER_shadow_texture filter_nearest_mipmap\n#define SAMPLING_shadow_texture vec2(1.0, 1.0)\n"), "the shadow colour texture samples nearest from one level")
	check(code.contains("#define FILTER_emission_texture filter_linear_mipmap\n#define SAMPLING_emission_texture vec2(0.0, 1.0)\n"), "an unbound texture blends as before")

	var shader := Shader.new()
	shader.code = "shader_type spatial;\nrender_mode unshaded;\nuniform sampler2D aniso : filter_linear_mipmap_anisotropic;\nuniform sampler2D plain : filter_linear_mipmap;\nuniform vec2 steps;\nuniform vec2 how;\nuniform bool anisotropic;\nuniform bool graded;\n#define AW_SAMPLER_ANISOTROPY %d.0\n" % anisotropy + RenderState._SAMPLE_FUNCTIONS + """
void fragment() {
	vec2 uv = FRAGCOORD.xy * steps / %d.0;
	vec2 across = dFdx(uv);
	vec2 down = dFdy(uv);
	if (graded) {
		ALBEDO = (anisotropic ? aw_sample_grad(aniso, how, uv, across, down) : aw_sample_grad(plain, how, uv, across, down)).rgb;
	} else {
		ALBEDO = (anisotropic ? aw_sample(aniso, how, uv) : aw_sample(plain, how, uv)).rgb;
	}
}
""" % SIDE
	var levels := levelled()
	for steps: Vector2 in [Vector2(2.6, 2.6), Vector2(3.3, 3.3), Vector2(9.0, 9.0), Vector2(20.0, 5.0), Vector2(40.0, 3.0), Vector2(5.0, 60.0)]:
		for anisotropic in [false, true]:
			var material := ShaderMaterial.new()
			material.shader = shader
			material.set_shader_parameter("aniso", levels)
			material.set_shader_parameter("plain", levels)
			material.set_shader_parameter("steps", steps)
			material.set_shader_parameter("anisotropic", anisotropic)
			var a := 9.0 if anisotropic else 1.0
			material.set_shader_parameter("how", Vector2(1.0, a))
			var one: Array = levels_in(await draw(material))
			var want := nearest_level(steps.x, steps.y, a)
			check(one[0] < 2.0 / 255 and one[1] == [want], "steps %s, anisotropy %d: one level, %d, read; %s within %.4f" % [steps, a, want, one[1], one[0]])
			material.set_shader_parameter("graded", true)
			one = levels_in(await draw(material))
			want = nearest_level(steps.x, steps.y, 1.0)
			check(one[0] < 0.06 and one[1] == [want], "steps %s, anisotropy %d, explicit gradients: the isotropic level, %d, read; %s within %.4f" % [steps, a, want, one[1], one[0]])
			material.set_shader_parameter("graded", false)
			material.set_shader_parameter("how", Vector2(0.0, a))
			var at := clampf(lod(steps.x, steps.y, a), 0.0, LEVELS.size() - 1.0)
			var below := mini(int(at), LEVELS.size() - 2)
			var mixed := LEVELS[below].lerp(LEVELS[below + 1], at - below).linear_to_srgb()
			var blend := (await draw(material)).get_pixel(VIEW / 2, VIEW / 2)
			var off := maxf(maxf(absf(blend.r - mixed.r), absf(blend.g - mixed.g)), absf(blend.b - mixed.b))
			check(off < 4.0 / 255, "steps %s, anisotropy %d: a blend of levels %d and %d at %.3f; read %s, %.4f off" % [steps, a, below, below + 1, at - below, blend, off])
			material.set_shader_parameter("graded", true)
			at = clampf(lod(steps.x, steps.y, 1.0), 0.0, LEVELS.size() - 1.0)
			below = mini(int(at), LEVELS.size() - 2)
			mixed = LEVELS[below].lerp(LEVELS[below + 1], at - below).linear_to_srgb()
			blend = (await draw(material)).get_pixel(VIEW / 2, VIEW / 2)
			check(maxf(maxf(absf(blend.r - mixed.r), absf(blend.g - mixed.g)), absf(blend.b - mixed.b)) < 0.06, "steps %s, explicit gradients blend at the isotropic level" % steps)
	var sharper := ShaderMaterial.new()
	sharper.shader = shader
	sharper.set_shader_parameter("aniso", levels)
	sharper.set_shader_parameter("plain", levels)
	sharper.set_shader_parameter("steps", Vector2(64.0, 4.0))
	sharper.set_shader_parameter("how", Vector2(0.0, anisotropy))
	sharper.set_shader_parameter("anisotropic", false)
	var isotropic: Array = levels_in(await draw(sharper))
	sharper.set_shader_parameter("anisotropic", true)
	var filtered: Array = levels_in(await draw(sharper))
	check(isotropic[1] == [6] and filtered[1] == [2], "64 by 4 texels a pixel: level 6 isotropic, level 2 at the project's anisotropy; read %s and %s" % [isotropic[1], filtered[1]])
	print("sampling: %s (%d checks)" % ["ok" if failures == 0 else "FAILED", checks])
	quit(1 if failures > 0 else 0)
