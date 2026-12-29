extends RefCounted

## MToon materials for Godot from the `VRM10/MToon10` properties the model's `mtoon` material records declare. A 0.x
## record's textures keep 0.x's channels, and its screen outline 0.x's reach and fade.

const Sps := preload("res://addons/avatar_workshop/sps.gd")
const RenderState = preload("res://addons/avatar_workshop/render_state.gd")
const INCLUDES: Array[String] = [RenderState.SQUARE_ROOT_BLEND, Sps.INCLUDE, RenderState.PARTICLE_BILLBOARD, RenderState.UNITY_SPACE, "res://addons/avatar_workshop/mtoon.gdshaderinc"]

## For each record, its ShaderMaterial with the outline as its next pass, or null for a record that is not MToon.
## `textures` holds the model's textures by index; the records `plugs` holds the indices of bend a plug
## (`sps.gdshaderinc`). Blended materials draw in their render queues' order, each outline right after its own
## material. Asks the renderer nothing back, so it is safe on a worker while the main thread waits.
static func materials(records: Array, textures: Array, plugs := PackedInt32Array()) -> Array:
	var priorities := RenderState.priorities(records)
	var out := []
	for i in records.size():
		out.append(material(records[i], textures, priorities[i], i in plugs) if mtoon(records[i]) else null)
	return out


static func mtoon(r: Variant) -> bool:
	return r is Dictionary and str(r.get("shader", "")) == "mtoon"


## An MToon `record`'s material, sorted at `priority` (`RenderState.priorities`), bending a plug if `plug` says.
static func material(record: Dictionary, textures: Array, priority: int, plug: bool) -> ShaderMaterial:
	var p := RenderState.declared(record)
	var v0 := str(record.get("version", "")) == "0.x"
	var state := RenderState.base_state(record, textures, _float(p, "_Cutoff", 0.5) if _float(p, "_AlphaMode", 0.0) == 1.0 else -1.0)
	var u: Dictionary = state.uniforms
	u.merge(_uniforms(p, v0))
	var defines: Array[String] = state.defines
	var modes: Array[String] = state.modes
	if plug:
		defines.append_array(Sps.defines())
	if v0:
		defines.append("V0")
	var texture := func(name: String) -> Texture2D:
		var t: Variant = p.get(name)
		var i: Variant = t.texture.get("texture") if t is Dictionary and t.get("texture") is Dictionary else null
		return textures[int(i)] if (i is float or i is int) and i >= 0 and i < textures.size() and textures[int(i)] is Texture2D else null
	var slots := {
		"shade_texture": ["_ShadeTex", ""],
		"shift_texture": ["_ShadingShiftTex", "SHIFT_TEXTURE"],
		"normal_texture": ["_BumpMap", "NORMAL_TEXTURE"],
		"emissive_texture": ["_EmissionMap", ""],
		"rim_texture": ["_RimTex", "RIM_TEXTURE"],
		"matcap_texture": ["_MatcapTex", "MATCAP"],
		"uv_animation_mask": ["_UvAnimMaskTex", ""],
	}
	for uniform: String in slots:
		var slot: Array = slots[uniform]
		var tex: Texture2D = texture.call(slot[0])
		if tex == null:
			continue
		u[uniform] = tex
		if slot[1] != "":
			defines.append(slot[1])
	if u.uv_animation_speed != Vector3.ZERO:
		defines.append("UV_ANIMATION")
	var out := RenderState.state_material(INCLUDES, state, priority)
	var mode := int(_float(p, "_OutlineWidthMode", 0.0))
	if mode in [1, 2] and u.outline_width > 0.0:
		var outline: Array[String] = defines.duplicate()
		outline.append("OUTLINE")
		if mode == 2:
			outline.append("OUTLINE_SCREEN")
		var tex: Texture2D = texture.call("_OutlineWidthTex")
		if tex != null:
			u.outline_width_texture = tex
			outline.append("OUTLINE_TEXTURE")
		out.next_pass = RenderState.shader_material(INCLUDES, ["cull_front"] + modes.slice(1), outline, u)
		out.next_pass.render_priority = out.render_priority + (1 if state.sorted else 0)
	return out


## The shader's uniforms but its textures, linear. UVs stay in Unity's space, its origin bottom left, as MToon animates
## them.
static func _uniforms(p: Dictionary, v0: bool) -> Dictionary:
	var u := {}
	u.shade_color = _rgb(p, "_ShadeColor")
	u.normal_scale = _float(p, "_BumpScale", 1.0)
	u.rim_color = _rgb(p, "_RimColor")
	u.rim_lighting_mix = _float(p, "_RimLightingMix", 1.0)
	u.rim_fresnel_power = _float(p, "_RimFresnelPower", 5.0)
	u.rim_lift = _float(p, "_RimLift", 0.0)
	u.outline_color = _rgb(p, "_OutlineColor")
	u.shading_toony = _float(p, "_ShadingToonyFactor", 0.9)
	u.shading_shift = _float(p, "_ShadingShiftFactor", 0.0)
	u.shift_texture_scale = _float(p, "_ShadingShiftTexScale", 1.0)
	var e := _vector(p, "_EmissionColor")
	u.emissive = Vector3(e[0], e[1], e[2])
	u.matcap_color = _rgb(p, "_MatcapColor")
	u.outline_width = _float(p, "_OutlineWidth", 0.0)
	u.outline_lighting_mix = _float(p, "_OutlineLightingMix", 1.0)
	u.outline_screen_max_distance = _float(p, "_OutlineScaledMaxDistance", 0.0)
	u.outline_screen_fade = 1.0 if v0 else 2.0
	u.uv_animation_speed = Vector3(_float(p, "_UvAnimScrollXSpeed", 0.0), _float(p, "_UvAnimScrollYSpeed", 0.0), _float(p, "_UvAnimRotationSpeed", 0.0))
	return u


## A colour property, stored sRGB-encoded as Unity holds it, decoded to linear.
static func _color(p: Dictionary, key: String, default: Array) -> Color:
	var c := _vector(p, key, default)
	return Color(c[0], c[1], c[2], c[3]).srgb_to_linear()


static func _rgb(p: Dictionary, key: String) -> Vector3:
	var c := _color(p, key, [0, 0, 0, 1])
	return Vector3(c.r, c.g, c.b)


static func _vector(p: Dictionary, key: String, default := [0, 0, 0, 1]) -> Array:
	var v: Variant = p.get(key)
	var c: Variant = v.get("color", v.get("vector")) if v is Dictionary else null
	return c if _finite(c, 4) else default


static func _float(p: Dictionary, key: String, default: float) -> float:
	var v: Variant = p.get(key)
	var f: Variant = v.get("float", v.get("int")) if v is Dictionary else null
	return float(f) if (f is float or f is int) and is_finite(float(f)) else default


static func _finite(v: Variant, n: int) -> bool:
	return v is Array and v.size() >= n and v.slice(0, n).all(func(e: Variant) -> bool: return (e is float or e is int) and is_finite(float(e)))
