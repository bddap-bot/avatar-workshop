extends RefCounted

## Plug materials (`sps.gdshaderinc`): the evaluator's table bends a plug's vertices toward the sockets around it.

const STANDARD := "res://addons/avatar_workshop/sps_standard.gdshaderinc"
const CHANNELS := [Vector4(1, 0, 0, 0), Vector4(0, 1, 0, 0), Vector4(0, 0, 1, 0), Vector4(0, 0, 0, 1), Vector4(0.333333, 0.333333, 0.333333, 0)]

static var _shaders := {}
static var _lock := Mutex.new()


## The defines a shader including `sps.gdshaderinc` bends a plug with.
static func defines() -> Array[String]:
	return ["SPS", "SPS_SAMPLES %d" % AvatarEvaluator.sps_samples()]


## `base`, a material Godot's glTF importer made, drawn by a shader that bends a plug: its colour, metallic, roughness,
## normal, occlusion and emission textures and factors, UV scale and offset, vertex colour, alpha blend or scissor,
## culling and unshaded mode. Safe off the main thread.
static func standard(base: BaseMaterial3D) -> ShaderMaterial:
	var defines := defines()
	var modes: Array[String] = ["cull_disabled" if base.cull_mode == BaseMaterial3D.CULL_DISABLED else "cull_front" if base.cull_mode == BaseMaterial3D.CULL_FRONT else "cull_back"]
	if base.shading_mode == BaseMaterial3D.SHADING_MODE_UNSHADED:
		modes.append("unshaded")
	match base.transparency:
		BaseMaterial3D.TRANSPARENCY_ALPHA, BaseMaterial3D.TRANSPARENCY_ALPHA_DEPTH_PRE_PASS:
			defines.append("BLEND")
		BaseMaterial3D.TRANSPARENCY_ALPHA_SCISSOR, BaseMaterial3D.TRANSPARENCY_ALPHA_HASH:
			defines.append("SCISSOR")
	if base.vertex_color_use_as_albedo:
		defines.append("VERTEX_COLOR")
	var p := {
		"albedo": base.albedo_color, "metallic": base.metallic, "roughness": base.roughness,
		"metallic_channel": CHANNELS[base.metallic_texture_channel], "roughness_channel": CHANNELS[base.roughness_texture_channel],
		"alpha_scissor": base.alpha_scissor_threshold, "uv1_scale": base.uv1_scale, "uv1_offset": base.uv1_offset,
	}
	for slot: Array in [["albedo_texture", base.albedo_texture], ["metallic_texture", base.metallic_texture], ["roughness_texture", base.roughness_texture]]:
		if slot[1] != null:
			p[slot[0]] = slot[1]
	if base.normal_enabled and base.normal_texture != null:
		defines.append("NORMAL_TEXTURE")
		p.normal_texture = base.normal_texture
		p.normal_scale = base.normal_scale
	if base.ao_enabled and base.ao_texture != null:
		defines.append("AO")
		p.ao_texture = base.ao_texture
		p.ao_channel = CHANNELS[base.ao_texture_channel]
		p.ao_light_affect = base.ao_light_affect
	if base.emission_enabled:
		p.emission = Vector3(base.emission.r, base.emission.g, base.emission.b)
		p.emission_energy = base.emission_energy_multiplier
		if base.emission_texture != null:
			p.emission_texture = base.emission_texture
		if base.emission_operator == BaseMaterial3D.EMISSION_OP_MULTIPLY:
			defines.append("EMISSION_MULTIPLY")
	var code := "shader_type spatial;\nrender_mode %s;\n%s#include \"%s\"\n" % [", ".join(modes), "".join(defines.map(func(d: String) -> String: return "#define %s\n" % d)), STANDARD]
	_lock.lock()
	if not _shaders.has(code):
		var s := Shader.new()
		s.code = code
		_shaders[code] = s
	var shader: Shader = _shaders[code]
	_lock.unlock()
	var out := ShaderMaterial.new()
	out.shader = shader
	out.render_priority = base.render_priority
	for k: String in p:
		out.set_shader_parameter(k, p[k])
	return out
