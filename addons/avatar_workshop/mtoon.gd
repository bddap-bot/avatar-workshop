extends RefCounted

## MToon materials for Godot from the model's `mtoon` material records: VRM 1.0's as the `VRM10/MToon10` properties
## UniVRM gives it, VRM 0.x's as the `VRM/MToon` properties it saved, which take MToon 1.0's form as three-vrm's v0
## compatibility plugin converts them (LICENSE-three-vrm).

const INCLUDE := "res://addons/avatar_workshop/mtoon.gdshaderinc"

static var _shaders := {}
static var _lock := Mutex.new()


## The ShaderMaterial for a model material record, its outline the next pass, or null for a record that is not MToon.
## `textures` holds the model's textures by index. Safe off the main thread.
static func material(record: Dictionary, textures: Array) -> ShaderMaterial:
	if str(record.get("shader", "")) != "mtoon":
		return null
	var p: Dictionary = record.get("declared", {}).duplicate() if record.get("declared") is Dictionary else {}
	if record.get("properties") is Dictionary:
		p.merge(record.properties, true)
	var v0 := str(record.get("shaderName", "")) != "VRM10/MToon10"
	var u := _uniforms(p, v0)
	var defines: Array[String] = []
	var cull := str(record.get("cull", ""))
	var modes: Array[String] = ["cull_disabled" if cull == "off" else "cull_front" if cull == "front" else "cull_back"]
	var blended: bool = record.get("blend") is Dictionary
	var depth_write: bool = not (record.get("depthWrite") is bool) or record.depthWrite
	if blended:
		defines.append("BLEND")
		if depth_write:
			modes.append("depth_draw_always")
	elif _float(p, "_BlendMode" if v0 else "_AlphaMode", 0.0) == 1.0:
		defines.append("CUTOUT")
	var texture := func(name: String) -> Texture2D:
		var t: Variant = p.get(name)
		var i: Variant = t.texture.get("texture") if t is Dictionary and t.get("texture") is Dictionary else null
		return textures[int(i)] if (i is float or i is int) and i >= 0 and i < textures.size() and textures[int(i)] is Texture2D else null
	var features := [
		["base_texture", "_MainTex", "_MainTex", ""],
		["shade_texture", "_ShadeTexture", "_ShadeTex", ""],
		["shift_texture", "", "_ShadingShiftTex", "SHIFT_TEXTURE"],
		["normal_texture", "_BumpMap", "_BumpMap", "NORMAL_TEXTURE"],
		["emissive_texture", "_EmissionMap", "_EmissionMap", ""],
		["rim_texture", "_RimTexture", "_RimTex", "RIM_TEXTURE"],
		["matcap_texture", "_SphereAdd", "_MatcapTex", "MATCAP"],
		["uv_animation_mask", "_UvAnimMaskTexture", "_UvAnimMaskTex", ""],
	]
	for f: Array in features:
		var tex: Texture2D = texture.call(f[1] if v0 else f[2])
		if tex == null:
			continue
		u[f[0]] = tex
		if f[3] != "":
			defines.append(f[3])
	if v0 and u.has("matcap_texture"):
		u.matcap_color = Vector3.ONE
	if u.uv_animation_speed != Vector3.ZERO:
		defines.append("UV_ANIMATION")
	var out := _material(modes, defines, u)
	if blended:
		var q: Variant = record.get("renderQueue")
		var queue := int(q) if (q is int or q is float) and is_finite(float(q)) else 3000
		out.render_priority = 2 * (clampi(queue - 2501, 0, 9) - 19 if depth_write else clampi(queue - 3000, -9, 0))
	var mode := int(_float(p, "_OutlineWidthMode", 0.0))
	if mode in [1, 2] and u.outline_width > 0.0:
		var outline: Array[String] = defines.duplicate()
		outline.append("OUTLINE")
		if mode == 2:
			outline.append("OUTLINE_SCREEN")
		var tex: Texture2D = texture.call("_OutlineWidthTexture" if v0 else "_OutlineWidthTex")
		if tex != null:
			u.outline_width_texture = tex
			outline.append("OUTLINE_TEXTURE")
		out.next_pass = _material(["cull_front"] + modes.slice(1), outline, u)
		out.next_pass.render_priority = out.render_priority + (1 if blended else 0)
	return out


## The shader's uniforms but its textures, linear, from MToon 1.0's properties or MToon 0.x's in their 1.0 form.
static func _uniforms(p: Dictionary, v0: bool) -> Dictionary:
	var u := {}
	var base := _color(p, "_Color", [1, 1, 1, 1])
	u.base_color = Vector4(base.r, base.g, base.b, base.a)
	var st: Variant = p.get("_MainTex")
	var tiling: Array = st.texture.get("tiling", [1, 1]) if st is Dictionary and st.get("texture") is Dictionary else [1, 1]
	var offset: Array = st.texture.get("offset", [0, 0]) if st is Dictionary and st.get("texture") is Dictionary else [0, 0]
	if not _finite(tiling, 2) or not _finite(offset, 2):
		tiling = [1, 1]
		offset = [0, 0]
	u.uv_transform = Vector4(tiling[0], tiling[1], offset[0], 1.0 - offset[1] - tiling[1])
	u.alpha_cutoff = _float(p, "_Cutoff", 0.5)
	u.shade_color = _rgb(p, "_ShadeColor", [0.97, 0.81, 0.86, 1] if v0 else [0, 0, 0, 1])
	u.normal_scale = _float(p, "_BumpScale", 1.0)
	u.rim_color = _rgb(p, "_RimColor", [0, 0, 0, 1])
	u.rim_lighting_mix = _float(p, "_RimLightingMix", 0.0 if v0 else 1.0)
	u.rim_fresnel_power = _float(p, "_RimFresnelPower", 1.0 if v0 else 5.0)
	u.rim_lift = _float(p, "_RimLift", 0.0)
	u.outline_color = _rgb(p, "_OutlineColor", [0, 0, 0, 1])
	if v0:
		var shift := _float(p, "_ShadeShift", 0.0)
		var toony := lerpf(_float(p, "_ShadeToony", 0.9), 1.0, 0.5 + 0.5 * shift)
		u.shading_toony = toony
		u.shading_shift = -shift - (1.0 - toony)
		u.shift_texture_scale = 1.0
		u.emissive = _rgb(p, "_EmissionColor", [0, 0, 0, 1])
		u.matcap_color = Vector3.ZERO
		u.outline_width = 0.01 * _float(p, "_OutlineWidth", 0.5)
		u.outline_lighting_mix = _float(p, "_OutlineLightingMix", 1.0) if _float(p, "_OutlineColorMode", 0.0) == 1.0 else 0.0
		u.outline_screen_scale = 1.0
		u.outline_screen_max_distance = _float(p, "_OutlineScaledMaxDistance", 1.0)
		u.outline_screen_fade = 1.0
		u.uv_animation_speed = Vector3(_float(p, "_UvAnimScrollX", 0.0), -_float(p, "_UvAnimScrollY", 0.0), _float(p, "_UvAnimRotation", 0.0))
	else:
		u.shading_toony = _float(p, "_ShadingToonyFactor", 0.9)
		u.shading_shift = _float(p, "_ShadingShiftFactor", 0.0)
		u.shift_texture_scale = _float(p, "_ShadingShiftTexScale", 1.0)
		var e := _vector(p, "_EmissionColor", [0, 0, 0, 1])
		u.emissive = Vector3(e[0], e[1], e[2])
		u.matcap_color = _rgb(p, "_MatcapColor", [1, 1, 1, 1])
		u.outline_width = _float(p, "_OutlineWidth", 0.0)
		u.outline_lighting_mix = _float(p, "_OutlineLightingMix", 1.0)
		u.uv_animation_speed = Vector3(_float(p, "_UvAnimScrollXSpeed", 0.0), _float(p, "_UvAnimScrollYSpeed", 0.0), _float(p, "_UvAnimRotationSpeed", 0.0))
	return u


## A copy of an MToon material and its outline. Resource.duplicate reads the shader's uniforms back from the renderer,
## which waits on the main thread; this asks the renderer nothing, so a worker can copy while the main thread waits.
static func copy(m: ShaderMaterial) -> ShaderMaterial:
	var out := ShaderMaterial.new()
	out.shader = m.shader
	out.render_priority = m.render_priority
	var params: Dictionary = m.get_meta(&"mtoon")
	out.set_meta(&"mtoon", params)
	for k: String in params:
		out.set_shader_parameter(k, params[k])
	if m.next_pass is ShaderMaterial:
		out.next_pass = copy(m.next_pass)
	return out


static func _material(modes: Array, defines: Array, params: Dictionary) -> ShaderMaterial:
	var code := "shader_type spatial;\nrender_mode %s;\n%s#include \"%s\"\n" % [", ".join(modes), "".join(defines.map(func(d: String) -> String: return "#define %s\n" % d)), INCLUDE]
	_lock.lock()
	if not _shaders.has(code):
		var s := Shader.new()
		s.code = code
		_shaders[code] = s
	var shader: Shader = _shaders[code]
	_lock.unlock()
	var out := ShaderMaterial.new()
	out.shader = shader
	out.set_meta(&"mtoon", params.duplicate())
	for k: String in params:
		out.set_shader_parameter(k, params[k])
	return out


## A colour property, stored sRGB-encoded as Unity holds it, decoded to linear.
static func _color(p: Dictionary, key: String, default: Array) -> Color:
	var c := _vector(p, key, default)
	return Color(c[0], c[1], c[2], c[3]).srgb_to_linear()


static func _rgb(p: Dictionary, key: String, default: Array) -> Vector3:
	var c := _color(p, key, default)
	return Vector3(c.r, c.g, c.b)


static func _vector(p: Dictionary, key: String, default: Array) -> Array:
	var v: Variant = p.get(key)
	var c: Variant = v.get("color", v.get("vector")) if v is Dictionary else null
	return c if _finite(c, 4) else default


static func _float(p: Dictionary, key: String, default: float) -> float:
	var v: Variant = p.get(key)
	var f: Variant = v.get("float", v.get("int")) if v is Dictionary else null
	return float(f) if (f is float or f is int) and is_finite(float(f)) else default


static func _finite(v: Variant, n: int) -> bool:
	return v is Array and v.size() >= n and v.slice(0, n).all(func(e: Variant) -> bool: return (e is float or e is int) and is_finite(float(e)))
