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
	return out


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
	u.light_floor = _float(record, "_LightingMinLightBrightness", 0.0)
	u.light_cap = _float(record, "_LightingCap", 1.0) if _float(record, "_LightingCapEnabled", 1.0) == 1.0 else 1e4
	u.monochrome = _float(record, "_LightingMonochromatic", 0.0)
	u.monochrome_weights = Vector3(0.299, 0.587, 0.114)
	_matcap(record, textures, u, defines)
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


## Poiyomi's first matcap, mixed into the base colour before lighting: its texture, colour, intensity, border, base
## colour share, mask and its replace, multiply, add, screen, mixed and emission shares, in its normal or top-pinch UV
## mode (the nearest of the two for the rest).
static func _matcap(record: Dictionary, textures: Array, u: Dictionary, defines: Array[String]) -> void:
	if _float(record, "_MatcapEnable", 0.0) != 1.0:
		return
	defines.append("MATCAP")
	if _float(record, "_MatcapUVMode", 1.0) == 1.0:
		defines.append("MATCAP_TOP_PINCH")
	var tex: Variant = RenderState.texture(record, "_Matcap")
	if tex != null:
		u.matcap_st = tex.st
		if _texture(textures, tex.texture) != null:
			u.matcap_texture = _texture(textures, tex.texture)
	var c: Color = _color(record, "_MatcapColor", Color.WHITE)
	var intensity := _float(record, "_MatcapIntensity", 1.0)
	u.matcap_color = Vector4(c.r * intensity, c.g * intensity, c.b * intensity, c.a)
	u.matcap_border = _float(record, "_MatcapBorder", 0.5)
	u.matcap_base_mix = _float(record, "_MatcapBaseColorMix", 0.0)
	u.matcap_blend = Vector4(_float(record, "_MatcapReplace", 1.0), _float(record, "_MatcapMultiply", 0.0), _float(record, "_MatcapAdd", 0.0), _float(record, "_MatcapMixed", 0.0))
	u.matcap_screen = _float(record, "_MatcapScreen", 0.0)
	u.matcap_emission = _float(record, "_MatcapEmissionStrength", 0.0)
	var mask: Variant = RenderState.texture(record, "_MatcapMask")
	if mask != null and _texture(textures, mask.texture) != null:
		u.matcap_mask = _texture(textures, mask.texture)
		u.matcap_mask_st = mask.st
		var channel := Vector4.ZERO
		channel[clampi(int(_float(record, "_MatcapMaskChannel", 0.0)), 0, 3)] = 1.0
		u.matcap_mask_channel = channel
	u.matcap_mask_invert = _float(record, "_MatcapMaskInvert", 0.0)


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
