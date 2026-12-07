extends RefCounted

## lilToon and Poiyomi materials lit from the shadow and light settings each record saved (README.md, "lilToon and
## Poiyomi"); emission is the glTF fallback's until the shaders' own is ported.

const MToon := preload("res://addons/avatar_workshop/mtoon.gd")
const Sps := preload("res://addons/avatar_workshop/sps.gd")
const RenderState := preload("res://addons/avatar_workshop/render_state.gd")
const INCLUDES: Array[String] = [RenderState.SQUARE_ROOT_BLEND, Sps.INCLUDE, RenderState.PARTICLE_BILLBOARD, "res://addons/avatar_workshop/toon.gdshaderinc"]

const POIYOMI_FLAT := 5
const POIYOMI_MULTILAYER := 1
const POIYOMI_REALISTIC := 6
const POIYOMI_SHADEMAP := 4
## The shadow defaults each shader declares; lilToon samples its shadow colour texture at the main texture's UVs and
## lets it replace the base colour, Poiyomi samples it through its own tiling and offset and tints the base colour.
const LILTOON_SHADOWS := {"color": Color(0.82, 0.76, 0.85), "second": Color(0.68, 0.66, 0.79, 1), "second_border": 0.15, "second_blur": 0.1, "edge": Color(1, 0.1, 0), "edge_range": 0.08, "own_st": false}
const POIYOMI_SHADOWS := {"color": Color(0.7, 0.75, 0.85), "second": Color(0, 0, 0, 0), "second_border": 0.5, "second_blur": 0.3, "edge": Color(1, 0, 0), "edge_range": 0.0, "own_st": true}


static func toon(record: Variant) -> bool:
	return record is Dictionary and str(record.get("shader", "")) in ["liltoon", "poiyomi"]


## `record`'s material, or null for a record that is neither lilToon nor Poiyomi. `textures` holds the model's textures
## by index, `fallback` is glTF's material for the record, `priority` its order among blended materials, and `plug`
## whether it bends a plug (`sps.gdshaderinc`). Asks the renderer nothing back, so it is safe on a worker.
static func material(record: Variant, textures: Array, fallback: Material, priority: int, plug: bool) -> ShaderMaterial:
	if not toon(record):
		return null
	var u := {}
	var defines: Array[String] = []
	if plug:
		defines.append_array(Sps.defines())
	var cull := str(record.get("cull", "back"))
	var modes: Array[String] = ["cull_disabled" if cull == "off" else "cull_front" if cull == "front" else "cull_back"]
	var pair := RenderState.blend(record)
	var cut: Variant = RenderState.cutoff(record)
	if not pair.is_empty():
		defines.append("BLEND")
		var mode: String = RenderState.godot_blend(pair)[1]
		if mode == "blend_mix" and ProjectSettings.get_setting(MToon.SQUARE_ROOT_SCENE_BUFFER, false):
			defines.append("SQUARE_ROOT_BLEND")
			mode = "blend_premul_alpha"
		modes.append(mode)
		if record.get("depthWrite") == true:
			modes.append("depth_draw_always")
	elif cut is float and cut >= 0.0:
		defines.append("CUTOUT")
		u.alpha_cutoff = cut
	var base: Color = _color(record, "_Color", Color.WHITE)
	u.base_color = Vector4(base.r, base.g, base.b, base.a)
	var main: Variant = RenderState.texture(record, "_MainTex")
	if main != null:
		u.uv_transform = main.st
		var tex: Variant = _texture(textures, main.texture)
		if tex != null:
			u.base_texture = tex
	if fallback is BaseMaterial3D and fallback.emission_enabled:
		var e: Color = (fallback.emission as Color).srgb_to_linear() * fallback.emission_energy_multiplier
		u.emission = Vector3(e.r, e.g, e.b)
		if fallback.emission_texture != null:
			u.emission_texture = fallback.emission_texture
		u.emission_uv = Vector4(fallback.uv1_scale.x, fallback.uv1_scale.y, fallback.uv1_offset.x, fallback.uv1_offset.y)
	if str(record.shader) == "liltoon":
		_liltoon(record, textures, u, defines)
	else:
		_poiyomi(record, textures, u, defines)
	var out := RenderState.shader_material(INCLUDES, modes, defines, u)
	if not pair.is_empty():
		out.render_priority = priority
	if str(record.shader) == "poiyomi":
		out.next_pass = _outline(record, textures, u, defines, modes)
		if out.next_pass != null:
			out.next_pass.render_priority = out.render_priority + (0 if pair.is_empty() else 1)
	return out


## Poiyomi's outline pass in its basic mode, or null (README.md, "lilToon and Poiyomi").
static func _outline(record: Dictionary, textures: Array, base: Dictionary, defines: Array[String], modes: Array[String]) -> ShaderMaterial:
	var width := _float(record, "_LineWidth", 1.0)
	if _float(record, "_EnableOutlines", 0.0) != 1.0 or width <= 0.0 or _float(record, "_OutlineExpansionMode", 1.0) != 1.0:
		return null
	var u := base.duplicate()
	var d: Array[String] = ["OUTLINE"]
	for x in defines:
		if not x in ["MATCAP", "MATCAP_TOP_PINCH", "RIM0", "RIM1"]:
			d.append(x)
	if _float(record, "_OutlineSpace", 0.0) == 1.0:
		d.append("OUTLINE_WORLD")
	u.outline_width = width / 100.0
	u.emission = Vector3.ZERO
	if _float(record, "_OutlineFixedSize", 1.0) == 1.0:
		u.outline_fixed_share = _float(record, "_OutlineFixWidth", 0.5)
		u.outline_max_distance = _float(record, "_OutlinesMaxDistance", 1.0)
	if _bind(record, textures, u, "_OutlineMask", "outline_mask"):
		u.outline_mask_channel = _channel(record, "_OutlineMaskChannel")
	var c: Color = _color(record, "_LineColor", Color.WHITE)
	u.outline_color = Vector3(c.r, c.g, c.b)
	u.outline_tint_mix = _float(record, "_OutlineTintMix", 0.0)
	u.shadow_strength = _float(record, "_ShadowStrength", 1.0) * _float(record, "_OutlineShadowStrength", 0.0)
	var cull := int(_float(record, "_OutlineCull", 1.0))
	var m: Array[String] = ["cull_disabled" if cull == 0 else "cull_back" if cull == 2 else "cull_front"]
	for x in modes.slice(1):
		if x != "depth_draw_always":
			m.append(x)
	# An opaque outline stays in the opaque pass, depth written whatever it records, so it draws before transparents.
	if "BLEND" in defines and _float(record, "_OutlineZWrite", 1.0) == 1.0:
		m.append("depth_draw_always")
	if _float(record, "_OutlineLit", 1.0) != 1.0:
		m.append("unshaded")
	return RenderState.shader_material(INCLUDES, m, d, u)


static func _liltoon(record: Dictionary, textures: Array, u: Dictionary, defines: Array[String]) -> void:
	u.light_floor = _float(record, "_LightMinLimit", 0.05)
	u.light_cap = _float(record, "_LightMaxLimit", 1.0)
	u.monochrome = _float(record, "_MonochromeLighting", 0.0)
	u.unlit = _float(record, "_AsUnlit", 0.0)
	if _float(record, "_UseShadow", 0.0) == 0.0:
		return
	defines.append("SHADOW")
	_shadows(record, textures, u, defines, LILTOON_SHADOWS)


static func _poiyomi(record: Dictionary, textures: Array, u: Dictionary, defines: Array[String]) -> void:
	u.alpha_offset = 1.0 if _float(record, "_AlphaForceOpaque", 0.0) == 1.0 else _float(record, "_AlphaMod", 0.0)
	if _float(record, "_AlphaDithering", 0.0) == 1.0:
		defines.append("DITHER")
		u.dither_gradient = _float(record, "_AlphaDitherGradient", 0.1)
		u.dither_bias = _float(record, "_AlphaDitherBias", 0.0)
	u.light_floor = _float(record, "_LightingMinLightBrightness", 0.0)
	u.light_cap = _float(record, "_LightingCap", 1.0) if _float(record, "_LightingCapEnabled", 1.0) == 1.0 else 1e4
	u.monochrome = _float(record, "_LightingMonochromatic", 0.0)
	u.monochrome_weights = Vector3(0.299, 0.587, 0.114)
	_color_adjust(record, textures, u, defines)
	_matcap(record, textures, u, defines)
	_rims(record, textures, u, defines)
	var mode := int(_float(record, "_LightingMode", POIYOMI_FLAT))
	match mode:
		POIYOMI_FLAT:
			pass
		POIYOMI_REALISTIC:
			defines.append("LAMBERT")
		POIYOMI_MULTILAYER:
			defines.append("SHADOW")
			_shadows(record, textures, u, defines, POIYOMI_SHADOWS)
		_:
			defines.append("SHADOW")
			var tint: Color = _color(record, "_1st_ShadeColor" if mode == POIYOMI_SHADEMAP else "_LightingShadowColor", Color.WHITE)
			u.shadow_color = Vector3(tint.r, tint.g, tint.b)
			u.shadow_border = 0.5
			u.shadow_blur = 0.2
			u.shadow_strength = _float(record, "_ShadowStrength", 1.0)
			u.shadow_receive = 1.0


## Poiyomi's colour adjustment (README.md, "lilToon and Poiyomi").
static func _color_adjust(record: Dictionary, textures: Array, u: Dictionary, defines: Array[String]) -> void:
	if _float(record, "_MainColorAdjustToggle", 0.0) != 1.0:
		return
	defines.append("COLOR_ADJUST")
	if _float(record, "_MainHueShiftToggle", 0.0) == 1.0:
		defines.append("HUE_SHIFT")
		u.hue_shift = _float(record, "_MainHueShift", 0.0)
		u.hue_shift_speed = _float(record, "_MainHueShiftSpeed", 0.0)
		u.hue_space = _float(record, "_MainHueShiftColorSpace", 0.0)
		if _float(record, "_MainHueShiftSelectOrShift", 1.0) == 0.0:
			defines.append("HUE_SET")
		if _float(record, "_MainHueShiftReplace", 1.0) == 0.0:
			defines.append("HUE_OFFSET")
	u.gamma = _float(record, "_MainGamma", 1.0)
	u.saturation = _float(record, "_Saturation", 0.0)
	u.brightness = _float(record, "_MainBrightness", 0.0)
	_bind(record, textures, u, "_MainColorAdjustTexture", "adjust_mask")


## Poiyomi's first matcap, mixed into the base colour before lighting: its texture, colour, intensity, border, base
## colour share, mask and its replace, multiply, add, screen, mixed and emission shares, in its normal or top-pinch UV
## mode (the nearest of the two for the rest).
static func _matcap(record: Dictionary, textures: Array, u: Dictionary, defines: Array[String]) -> void:
	if _float(record, "_MatcapEnable", 0.0) != 1.0:
		return
	defines.append("MATCAP")
	if _float(record, "_MatcapUVMode", 1.0) == 1.0:
		defines.append("MATCAP_TOP_PINCH")
	_bind(record, textures, u, "_Matcap", "matcap_texture", "matcap_st")
	var c: Color = _color(record, "_MatcapColor", Color.WHITE)
	var intensity := _float(record, "_MatcapIntensity", 1.0)
	u.matcap_color = Vector4(c.r * intensity, c.g * intensity, c.b * intensity, c.a)
	u.matcap_border = _float(record, "_MatcapBorder", 0.5)
	u.matcap_base_mix = _float(record, "_MatcapBaseColorMix", 0.0)
	u.matcap_blend = Vector4(_float(record, "_MatcapReplace", 1.0), _float(record, "_MatcapMultiply", 0.0), _float(record, "_MatcapAdd", 0.0), _float(record, "_MatcapMixed", 0.0))
	u.matcap_screen = _float(record, "_MatcapScreen", 0.0)
	u.matcap_emission = _float(record, "_MatcapEmissionStrength", 0.0)
	if _bind(record, textures, u, "_MatcapMask", "matcap_mask"):
		u.matcap_mask_channel = _channel(record, "_MatcapMaskChannel")
	u.matcap_mask_invert = _float(record, "_MatcapMaskInvert", 0.0)


## Poiyomi's two rim lights in its own style (README.md, "lilToon and Poiyomi"), each its own define, RIM0 and RIM1.
static func _rims(record: Dictionary, textures: Array, u: Dictionary, defines: Array[String]) -> void:
	var floats := {"power": PackedFloat32Array([1, 1]), "width": PackedFloat32Array([0.8, 0.8]), "sharpness": PackedFloat32Array([0.25, 0.25]), "blend": PackedFloat32Array([1, 1]), "base_mix": PackedFloat32Array([0, 0]), "brightness": PackedFloat32Array([1, 1]), "emission": PackedFloat32Array([0, 0]), "bias": PackedFloat32Array([0, 0])}
	var ints := {"invert": PackedInt32Array([0, 0]), "mode": PackedInt32Array([0, 0]), "mask_invert": PackedInt32Array([0, 0])}
	var vectors := {"color": PackedVector4Array([Vector4.ONE, Vector4.ONE]), "texture_st": PackedVector4Array([Vector4(1, 1, 0, 0), Vector4(1, 1, 0, 0)]), "mask_st": PackedVector4Array([Vector4(1, 1, 0, 0), Vector4(1, 1, 0, 0)]), "mask_channel": PackedVector4Array([Vector4(1, 0, 0, 0), Vector4(1, 0, 0, 0)])}
	var any := false
	for i in 2:
		var p := "_Rim" if i == 0 else "_Rim2"
		if _float(record, "_EnableRimLighting" if i == 0 else "_EnableRim2Lighting", 0.0) != 1.0 or _float(record, p + "Style", 0.0) != 0.0:
			continue
		any = true
		defines.append("RIM%d" % i)
		for k in ["power", "width", "sharpness", "brightness"]:
			floats[k][i] = _float(record, p + k.capitalize(), floats[k][i])
		floats.blend[i] = _float(record, p + "BlendStrength", 1.0)
		floats.base_mix[i] = _float(record, p + "BaseColorMix", 0.0)
		floats.emission[i] = _float(record, p + "Strength", 0.0)
		floats.bias[i] = _float(record, p + "BiasIntensity", 0.0)
		ints.invert[i] = int(_float(record, p + "LightingInvert", 0.0) != 0.0)
		ints.mask_invert[i] = int(_float(record, p + "MaskInvert", 0.0) != 0.0)
		ints.mode[i] = int(_float(record, "_RimPoiBlendMode" if i == 0 else "_RimPoi2BlendMode", 0.0))
		var c: Color = _color(record, p + "LightColor", Color.WHITE)
		vectors.color[i] = Vector4(c.r, c.g, c.b, c.a)
		var rim := {}
		if _bind(record, textures, rim, p + "Tex", "texture"):
			u["rim%d_texture" % i] = rim.texture
			vectors.texture_st[i] = rim.texture_st
		if _bind(record, textures, rim, p + "Mask", "mask"):
			u["rim%d_mask" % i] = rim.mask
			vectors.mask_st[i] = rim.mask_st
		vectors.mask_channel[i] = _channel(record, p + "MaskChannel")
	if not any:
		return
	for table: Dictionary in [floats, ints, vectors]:
		for k: String in table:
			u["rim_" + k] = table[k]


## Binds `property`'s texture, if the model holds it, to `uniform`, and its tiling and offset to `st`.
static func _bind(record: Dictionary, textures: Array, u: Dictionary, property: String, uniform: String, st := "") -> bool:
	var tex: Variant = RenderState.texture(record, property)
	if tex == null or _texture(textures, tex.texture) == null:
		return false
	u[uniform] = _texture(textures, tex.texture)
	u[st if st != "" else uniform + "_st"] = tex.st
	return true


## The channel `name` picks, red unless it names one.
static func _channel(record: Dictionary, name: String) -> Vector4:
	var out := Vector4(1, 0, 0, 0)
	var i := _float(record, name, 0.0)
	if i in [1.0, 2.0, 3.0]:
		out = Vector4.ZERO
		out[int(i)] = 1.0
	return out


## lilToon's shadows, which Poiyomi's Multilayer Math saves under the same names, each missing property at its own
## shader's default.
static func _shadows(record: Dictionary, textures: Array, u: Dictionary, defines: Array[String], defaults: Dictionary) -> void:
	var first: Color = _color(record, "_ShadowColor", defaults.color)
	u.shadow_color = Vector3(first.r, first.g, first.b)
	u.shadow_border = _float(record, "_ShadowBorder", 0.5)
	u.shadow_blur = _float(record, "_ShadowBlur", 0.1)
	u.shadow_strength = _float(record, "_ShadowStrength", 1.0)
	u.shadow_receive = _float(record, "_ShadowReceive", 0.0)
	u.shadow2_receive = _float(record, "_Shadow2ndReceive", 0.0)
	var second: Color = _color(record, "_Shadow2ndColor", defaults.second)
	u.shadow2_color = Vector4(second.r, second.g, second.b, second.a)
	u.shadow2_border = _float(record, "_Shadow2ndBorder", defaults.second_border)
	u.shadow2_blur = _float(record, "_Shadow2ndBlur", defaults.second_blur)
	u.shadow_main = _float(record, "_ShadowMainStrength", 0.0)
	var tex: Variant = RenderState.texture(record, "_ShadowColorTex")
	if tex != null and _texture(textures, tex.texture) != null:
		u.shadow_texture = _texture(textures, tex.texture)
		if defaults.own_st:
			defines.append("SHADOW_OWN_ST")
			u.shadow_st = tex.st
			u.shadow_texture_tints = 1.0
	var edge: Color = _color(record, "_ShadowBorderColor", defaults.edge)
	u.shadow_edge_color = Vector3(edge.r, edge.g, edge.b)
	u.shadow_edge_range = _float(record, "_ShadowBorderRange", defaults.edge_range)


static func _texture(textures: Array, i: int) -> Variant:
	return textures[i] if i >= 0 and i < textures.size() and textures[i] is Texture2D else null


static func _color(record: Dictionary, name: String, default: Color) -> Color:
	var c: Variant = RenderState.color(record, name)
	return c if c is Color else default.srgb_to_linear()


static func _float(record: Dictionary, name: String, default: float) -> float:
	var f: Variant = RenderState.number(record, name)
	return f if f is float else default
