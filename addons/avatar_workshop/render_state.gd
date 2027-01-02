extends RefCounted

## How a material record draws: its blend, alpha clip, culling, depth test and order in Godot's transparent pass, from the render
## state the exporter read and the properties its shader saved.

const SQUARE_ROOT_BLEND := "res://addons/avatar_workshop/square_root_blend.gdshaderinc"
const PARTICLE_BILLBOARD := "res://addons/avatar_workshop/particle_billboard.gdshaderinc"
const PARTICLES := "res://addons/avatar_workshop/particles.gdshaderinc"
const UNITY_SPACE := "res://addons/avatar_workshop/unity_space.gdshaderinc"
## A project whose scene buffer stores the square root of linear light sets this, so blended materials mix as Unity's.
const SQUARE_ROOT_SCENE_BUFFER := "avatar_workshop/rendering/square_root_scene_buffer"
## The global uniform Poiyomi's flat light reads the scene's ambient light from (`set_ambient`).
const AMBIENT_UNIFORM := &"avatar_ambient"
## The global uniform matcaps tinted by the light and fluorescent emissions read the sun from (`set_sun`).
const SUN_UNIFORM := &"avatar_sun"
## The global uniform materials built after the first `set_clock` read in place of `TIME`.
const CLOCK_UNIFORM := &"avatar_clock"
## AudioLink's texture of what the host plays, which Poiyomi's AudioLink terms read.
const AUDIO_LINK_UNIFORM := &"audio_link"
## The key under which `AvatarScene.pack` gives each material record the names its shader reads properties under
## (`AvatarModel.renamed_properties`).
const RENAMED := "renamed"
## Where `AvatarScene.pack` keeps the properties the avatar's clips set on a record (`AvatarModel.clipped_properties`).
const CLIPPED := "avatar_workshop_clipped"
## The record's Poiyomi AudioLink terms as the core reads them (`AvatarModel.audio_link`), where it has any.
const AUDIO_LINK_TERMS := "avatar_workshop_audio_link_terms"
## Where a record collects the property and keyword names its builder reads, which `AvatarScene.nearest_ports`
## reports the rest of as undrawn and `Restyler` skips a change to.
const READ := "avatar_workshop_read"
## The key under which `animated` keeps what clips set on its record: `names`, the properties, and `declared` and
## `properties`, those tables' entries with the clips' values in.
const ANIMATED := "avatar_workshop_animated"
## Where a record `animated` made keeps what its builder read of each property no clip sets, for the next build of the
## same record to take again: a build reads hundreds, and a clip changes a few.
const KNOWN := "avatar_workshop_known"
## The meta a texture holds whether its image is sRGB-encoded colour in (`AvatarModel.image_srgb`). A map an include
## declares `SRGB_<uniform>` before its other hints is decoded where it is, as Unity decodes a mask imported as colour.
const SRGB := &"avatar_srgb"
## The global uniform materials built after `record_terms` read: 0 draws their colour, K their Kth term
## (README.md, "Reference harness").
const TERM_UNIFORM := &"avatar_term"
## The keywords under which Unity's Standard shaders read smoothness from a texture rather than `_Glossiness`.
const SMOOTHNESS_MAPS := ["_METALLICGLOSSMAP", "_SPECGLOSSMAP", "_SMOOTHNESS_TEXTURE_ALBEDO_CHANNEL_A"]
## Unity's linear-space `unity_ColorSpaceDielectricSpec.a`: the share of light a non-metal's diffuse term keeps.
const DIELECTRIC_DIFFUSE := 0.96
## The meta a texture holds how it samples in (`AvatarModel.texture_sampling`): `Vector3i(nearest, one_level,
## anisotropy)`. A shader samples it so where an include declares its uniform's filter as `FILTER_<uniform>` and reads
## it through `aw_sample(<uniform>, SAMPLING_<uniform>, uv)`, under the anisotropy the project gives its viewports
## (`rendering/textures/default_filters/anisotropic_filtering_level`, read once), which must be at least the largest a
## texture asks.
const SAMPLING := &"avatar_workshop_sampling"
## The meta a material `shader_material` built holds the names of the uniforms it set in.
const PARAMS := &"avatar_workshop_params"
## How a texture without the meta samples: blended, from a blend of two levels, isotropic.
const BLENDED := Vector3i(0, 0, 1)
## Godot's samplers blend two mip levels at the viewports' one anisotropy, so a texture that reads one level, or blends
## at another anisotropy (`SAMPLING_<uniform>`, `vec2(one_level, anisotropy)`), is read with a level-of-detail bias that
## lands the sampler on the level, or the blend, Unity's sampler takes. Both are computed as llvmpipe computes a level of
## detail it clamps or biases: half the piecewise linear log2
## of the squared step, an anisotropic step the major axis over the ratio clamped to the anisotropy, an isotropic one
## the largest gradient component; the one level is that rounded. Exact where the GPU computes as llvmpipe does.
## Under explicit gradients (`aw_sample_grad`) llvmpipe filters isotropically at any anisotropy, so a one-level read
## scales the gradients to land on that level.
## Macros, since Godot takes no two samplers of different filters as one function's argument.
const _SAMPLE_FUNCTIONS := """float aw_lod(vec2 dx, vec2 dy, float anisotropy) {
	float x2 = dot(dx, dx);
	float y2 = dot(dy, dy);
	float major2 = max(max(x2, y2), 1e-12);
	float iso = max(max(abs(dx.x), abs(dx.y)), max(abs(dy.x), abs(dy.y)));
	float step2 = anisotropy > 1.0 ? major2 / clamp(major2 / max(min(x2, y2), 1e-12), 1.0, anisotropy * anisotropy) : max(iso * iso, 1e-12);
	float e = floor(log2(step2));
	return 0.5 * (e + step2 / exp2(e) - 1.0);
}
float aw_level(vec2 dx, vec2 dy, float anisotropy) {
	return max(floor(aw_lod(dx, dy, anisotropy) + 0.5), 0.0);
}
float aw_landed(vec2 dx, vec2 dy, float one_level) {
	float iso = max(max(max(abs(dx.x), abs(dx.y)), max(abs(dy.x), abs(dy.y))), 1e-6);
	return one_level > 0.0 ? exp2(aw_level(dx, dy, 1.0)) / iso : 1.0;
}
float aw_bias(vec2 dx, vec2 dy, vec2 sampling) {
	float lod = sampling.x > 0.0 ? aw_level(dx, dy, sampling.y) : aw_lod(dx, dy, sampling.y);
	return lod - aw_lod(dx, dy, sampling.y > 1.0 ? AW_SAMPLER_ANISOTROPY : 1.0);
}
#define aw_sample(T, S, UV) ((S).x == 0.0 && ((S).y == 1.0 || (S).y == AW_SAMPLER_ANISOTROPY) ? texture(T, UV) : texture(T, UV, aw_bias(dFdx(UV) * vec2(textureSize(T, 0)), dFdy(UV) * vec2(textureSize(T, 0)), S)))
#define aw_sample_grad(T, S, UV, DX, DY) textureGrad(T, UV, (DX) * aw_landed((DX) * vec2(textureSize(T, 0)), (DY) * vec2(textureSize(T, 0)), (S).x), (DY) * aw_landed((DX) * vec2(textureSize(T, 0)), (DY) * vec2(textureSize(T, 0)), (S).x))
"""
## The `BaseMaterial3D.TextureFilter` a texture sampling `how` (`SAMPLING`) takes where no shader biases its level.
static func texture_filter(how: Vector3i) -> BaseMaterial3D.TextureFilter:
	if how.x:
		return BaseMaterial3D.TEXTURE_FILTER_NEAREST_WITH_MIPMAPS_ANISOTROPIC if how.z > 1 else BaseMaterial3D.TEXTURE_FILTER_NEAREST_WITH_MIPMAPS
	return BaseMaterial3D.TEXTURE_FILTER_LINEAR_WITH_MIPMAPS_ANISOTROPIC if how.z > 1 else BaseMaterial3D.TEXTURE_FILTER_LINEAR_WITH_MIPMAPS


static var _shaders := {}
static var _sampled := {}
static var _sampled_token := RegEx.create_from_string("\\b(?:FILTER|SAMPLING|SRGB)_(\\w+)")
static var _lock := Mutex.new()
static var _ambient_declared := false
static var _sun_declared := false
static var _audio_link_declared := false
static var _clock_set := false
static var _built_on_time := false
static var _terms := false

## Unity's shader for transparent UI, which takes no light, and the one that draws by its passes.
const TRANSPARENT_UI := ["UI/Default", "UI/Unlit/Transparent"]
## The names of the compare function and the operations on a pass and on a failed depth test, after their prefix.
const _STENCIL_SUFFIXES := {"poiyomi": ["CompareFunction", "PassOp", "ZFailOp"], "liltoon": ["Comp", "Pass", "ZFail"]}
## Unity's `CompareFunction` values that test, as Godot names them, and its `StencilOp.Replace`.
const _STENCIL_COMPARES := {2: "less", 3: "equal", 4: "less_or_equal", 5: "greater", 6: "not_equal", 7: "greater_or_equal"}
const _STENCIL_REPLACE := 2.0
const _FACTORS := ["zero", "one", "dstColor", "srcColor", "oneMinusDstColor", "srcAlpha", "oneMinusSrcColor", "dstAlpha", "oneMinusDstAlpha", "srcAlphaSaturate", "oneMinusSrcAlpha"]


## The colour blend as [source factor, destination factor], or [] for a material that draws opaque. A shader whose
## pass the exporter could not read keeps its blend in the `_SrcBlend`/`_DstBlend` properties Unity's shaders bind.
static func blend(record: Dictionary) -> Array:
	var b: Variant = record.get("blend")
	var pair := []
	if b is Dictionary:
		pair = [str(b.get("srcColor", "one")), str(b.get("dstColor", "zero"))]
	elif number(record, "_SrcBlend") != null and number(record, "_DstBlend") != null:
		pair = [_factor(number(record, "_SrcBlend")), _factor(number(record, "_DstBlend"))]
	return [] if pair.is_empty() or pair == ["one", "zero"] else pair


## Whether `record` draws in Godot's transparent pass, in render-queue order there: blended, or testing depth always,
## which Godot draws in that pass whatever its blend, or using the stencil, whose writers and readers must keep that order.
static func sorted(record: Variant) -> bool:
	return record is Dictionary and (not blend(record).is_empty() or depth_always(record) or stenciled(record))


## The stencil state lilToon and Poiyomi save under `prefix`, their outline passes' under `_OutlineStencil`, as the
## arguments of Godot's `stencil_mode`, or "" for one that neither tests nor writes. Godot replaces the stencil or keeps
## it, compares it whole, and draws a surface's two sides alike: other operations, partial masks and per-side states are
## ignored.
static func stencil(record: Dictionary, prefix := "_Stencil") -> String:
	if not _STENCIL_SUFFIXES.has(record.get("shader")) or number_or(record, prefix + "Type", 0.0) == 1.0:
		return ""
	var names: Array = _STENCIL_SUFFIXES[record.shader]
	var function := int(number_or(record, prefix + names[0], 8.0))
	# Godot has no test that never passes, and no value of the stencil is above 255.
	if function == 1:
		return "read, compare_less, 255"
	var modes: Array[String] = []
	if _STENCIL_COMPARES.has(function):
		modes.append_array(["read", "compare_" + _STENCIL_COMPARES[function]])
	if number_or(record, prefix + "WriteMask", 255.0) != 0.0:
		if number_or(record, prefix + names[1], 0.0) == _STENCIL_REPLACE:
			modes.append("write")
		if number_or(record, prefix + names[2], 0.0) == _STENCIL_REPLACE:
			modes.append("write_depth_fail")
	if modes.is_empty():
		return ""
	modes.append(str(clampi(int(number_or(record, prefix + "Ref", 0.0)), 0, 255)))
	return ", ".join(modes)


## Whether a pass of `record` tests or writes the stencil, one that a clip gives a width or turns on among them, since
## its order (`priorities`) is set once.
static func stenciled(record: Dictionary) -> bool:
	if stencil(record) != "":
		return true
	var turned := ["_EnableOutlines", "_LineWidth", "_OutlineWidth"].any(func(k: String) -> bool: return clipped(record, k))
	return stencil(record, "_OutlineStencil") != "" and (outlined(record) or turned)


## Whether lilToon's or Poiyomi's outline pass draws: lilToon's shaders named Outline have one, and Poiyomi's is ported in
## its basic mode.
static func outlined(record: Dictionary) -> bool:
	match str(record.get("shader", "")):
		"poiyomi":
			return number_or(record, "_EnableOutlines", 0.0) == 1.0 and number_or(record, "_LineWidth", 1.0) > 0.0 and number_or(record, "_OutlineExpansionMode", 1.0) == 1.0
		"liltoon":
			return str(record.get("shaderName", "")).contains("Outline") and number_or(record, "_OutlineWidth", 0.08) > 0.0
	return false


## The alpha below which the shader discards a fragment, -1 where it discards none, or null for a shader whose modes
## are not known here.
static func cutoff(record: Dictionary) -> Variant:
	var name := str(record.get("shaderName", ""))
	var cut := keyword(record, "_ALPHATEST_ON")
	match str(record.get("shader", "")):
		"poiyomi":
			cut = cut or number(record, "_Mode") in [1.0, 9.0]
		"liltoon":
			cut = cut or number(record, "_TransparentMode") in [1.0, 2.0] or name.contains("Cutout") or name.contains("Transparent")
		"standard", "particles", "vrchat-mobile":
			cut = cut or number(record, "_Mode") == 1.0
		_:
			if not cut:
				return null
	var c: Variant = number(record, "_Cutoff")
	return float(c) if cut and c != null else -1.0


## Whether `record`'s depth test always passes. Godot draws every other test as its default less-or-equal.
static func depth_always(record: Dictionary) -> bool:
	return record.get("depthTest") == "always"


static func _cull(record: Dictionary) -> BaseMaterial3D.CullMode:
	match str(record.get("cull", "back")):
		"off":
			return BaseMaterial3D.CULL_DISABLED
		"front":
			return BaseMaterial3D.CULL_FRONT
	return BaseMaterial3D.CULL_BACK


## Each record's Godot render priority: `sorted` materials in their render queues' order, two steps apart so each may
## draw a pass right after itself; 0 for the rest. Unity draws every queue up to 2500 before any later one, so those rank
## below another avatar's later queues too.
static func priorities(records: Array) -> Array[int]:
	var queues := []
	for r: Variant in records:
		if sorted(r) and not queues.has(_queue(r)):
			queues.append(_queue(r))
	queues.sort()
	var span := 2 * queues.size()
	var out: Array[int] = []
	for r: Variant in records:
		out.append(maxi(2 * queues.find(_queue(r)) - (maxi(span, 128) if _queue(r) <= 2500 else span), -128) if sorted(r) else 0)
	return out


static func _queue(r: Dictionary) -> int:
	var q: Variant = r.get("renderQueue")
	return int(q) if (q is int or q is float) and is_finite(float(q)) else 3000


## The glTF fallback `source` drawn as `record` says: its `_Color` as Unity's shaders take it, sRGB-encoded and
## unclamped, where glTF holds it clamped and linear, `_MainTex`'s tiling and offset in Godot's flipped V, which
## glTF's import leaves out, a Standard record's `_Glossiness` as its roughness where no texture holds its
## smoothness, since Unity's diffuse term varies with that roughness too, and a metallic-setup Standard record's linear
## colour times `DIELECTRIC_DIFFUSE`, which Unity's diffuse takes and Godot's does not, and its depth test
## (`depth_always`), each `sorted` one at `priority`; an unknown shader without a blend or alpha test keeps the
## fallback's alpha mode.
static func apply(record: Dictionary, source: BaseMaterial3D, priority: int) -> BaseMaterial3D:
	var out := source.duplicate() as BaseMaterial3D
	var c: Variant = saved_color(record, "_Color")
	# The exporter marks the fallback of a shader that draws the scene behind it, whose tint and blend are of that scene.
	var extras: Variant = source.get_meta("extras", null)
	var clear: bool = extras is Dictionary and extras.get("clear") == true
	if c != null and not clear:
		out.albedo_color = c
	# A material keeps a saved `_Metallic` when its shader changes to the specular setup, which declares none.
	var declared: Variant = record.get("declared")
	if record.get("shader") == "standard" and declared is Dictionary and declared.has("_Metallic"):
		var alpha := out.albedo_color.a
		out.albedo_color = (out.albedo_color.srgb_to_linear() * DIELECTRIC_DIFFUSE).linear_to_srgb()
		out.albedo_color.a = alpha
	if texture(record, "_MainTex") != null:
		var st := tiling(record, "_MainTex")
		out.uv1_scale = Vector3(st.x, st.y, 1.0)
		# The exporter writes Unity's V as 1 - V, which turns Unity's offset o into 1 - tiling - o.
		out.uv1_offset = Vector3(st.z, 1.0 - st.y - st.w, 0.0)
	var smoothness: Variant = number(record, "_Glossiness") if record.get("shader") == "standard" else null
	if smoothness != null and not SMOOTHNESS_MAPS.any(func(k: String) -> bool: return keyword(record, k)):
		out.roughness = 1.0 - clampf(smoothness, 0.0, 1.0)
	out.cull_mode = _cull(record)
	out.no_depth_test = depth_always(record)
	var pair := blend(record)
	var cut: Variant = null if clear else cutoff(record)
	if not pair.is_empty():
		out.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
		out.blend_mode = BaseMaterial3D.BLEND_MODE_MIX if clear else godot_blend(pair)[0]
		out.depth_draw_mode = BaseMaterial3D.DEPTH_DRAW_ALWAYS if record.get("depthWrite") == true else BaseMaterial3D.DEPTH_DRAW_OPAQUE_ONLY
		out.render_priority = priority
	elif cut is float and cut >= 0.0:
		out.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA_SCISSOR
		out.alpha_scissor_threshold = cut
	elif cut is float:
		out.transparency = BaseMaterial3D.TRANSPARENCY_DISABLED
	if out.no_depth_test:
		out.depth_draw_mode = BaseMaterial3D.DEPTH_DRAW_ALWAYS if record.get("depthWrite") == true else BaseMaterial3D.DEPTH_DRAW_OPAQUE_ONLY
		out.render_priority = priority
	if record.get("shaderName") in TRANSPARENT_UI:
		out.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
		# The shader scales its colour by its alpha before its pass adds it whole.
		out.blend_mode = BaseMaterial3D.BLEND_MODE_MIX
	return out


## The state the toon, MToon and particle shaders share (`toon.gd`, `mtoon.gd`, `particles`): `record`'s culling and
## depth test; its blend, mixing fitted to linear light over a square-root scene buffer (`SQUARE_ROOT_SCENE_BUFFER`),
## with its depth writes, or else its alpha cutout at `cut` where that is 0 or more; `tint` linear times `scale` as
## `base_color` (white where the record saved none), and `_MainTex` from `textures` by index as `base_texture` with its
## Unity tiling and offset as `uv_transform`. {modes, defines, uniforms, sorted, stencil}.
static func base_state(record: Dictionary, textures: Array, cut: float, tint := "_Color", scale := 1.0) -> Dictionary:
	var cull := str(record.get("cull", "back"))
	var modes: Array[String] = ["cull_disabled" if cull == "off" else "cull_front" if cull == "front" else "cull_back"]
	if depth_always(record):
		modes.append("depth_test_disabled")
	var defines: Array[String] = []
	var u := {}
	var pair := blend(record)
	if not pair.is_empty():
		defines.append("BLEND")
		var mode: String = godot_blend(pair)[1]
		# lilToon multiplies its colour by its alpha itself before it adds it whole.
		if mode == "blend_premul_alpha" and record.get("shader") == "liltoon":
			mode = "blend_mix"
		if mode == "blend_premul_alpha":
			defines.append("BLEND_ADDS_WHOLE")
		if mode in ["blend_mix", "blend_premul_alpha"]:
			defines.append("BLEND_OVER")
		elif mode == "blend_add":
			defines.append("BLEND_ADD")
		if mode != "blend_mul" and ProjectSettings.get_setting(SQUARE_ROOT_SCENE_BUFFER, false):
			defines.append("SQUARE_ROOT_BLEND")
			if mode != "blend_add":
				mode = "blend_premul_alpha"
		modes.append(mode)
	elif cut >= 0.0:
		defines.append("CUTOUT")
		u.alpha_cutoff = cut
	if pair.is_empty() and stenciled(record):
		# An opaque colour under a blend, for the transparent pass.
		modes.append("blend_premul_alpha")
		# Keeps its shadow. Forward+ draws the depth such a mode writes before anything tests the stencil.
		if RenderingServer.get_current_rendering_method() == "mobile":
			modes.append("depth_prepass_alpha")
		defines.append("OPAQUE_SORTED")
	if sorted(record) and record.get("depthWrite") == true:
		modes.append("depth_draw_always")
	var c: Variant = color(record, tint)
	var base: Color = c if c != null else Color.WHITE
	u.base_color = Vector4(base.r, base.g, base.b, base.a) * scale
	u.uv_transform = tiling(record, "_MainTex")
	var main: Variant = bound_texture(record, textures, "_MainTex")
	if main != null:
		u.base_texture = main
	return {"modes": modes, "defines": defines, "uniforms": u, "sorted": sorted(record), "stencil": stencil(record)}


## Whether a multiplying blend draws half the product: Godot's Mobile renderer keeps its 3D buffer at half scale
## unless the project draws 2D in HDR, so the product of two stored values is half the product of the colours.
## Measured on lavapipe, which draws `dst * src / 2` there and `dst * src` with HDR 2D; a viewport that sets its own
## HDR 2D apart from the project's is not seen. An engine that stores square roots (`SQUARE_ROOT_SCENE_BUFFER`) draws
## the whole product.
static func halved_multiply() -> bool:
	return not ProjectSettings.get_setting(SQUARE_ROOT_SCENE_BUFFER, false) and RenderingServer.get_current_rendering_method() == "mobile" and not ProjectSettings.get_setting("rendering/viewport/hdr_2d", false)


## A material drawing `state` (`base_state`) with `includes`, `sorted` ones at `priority`.
static func state_material(includes: Array[String], state: Dictionary, priority: int) -> ShaderMaterial:
	var out := shader_material(includes, state.modes, state.defines, state.uniforms, state.stencil)
	if state.sorted:
		out.render_priority = priority
	return out


## A Unity particle shader's record, or a VRChat mobile one's, drawn as that shader draws it, in its render state (`base_state`): the main texture
## tinted by `_Color` (unclamped), or a legacy shader's doubled `_TintColor`, and each particle's colour, its colour
## premultiplied by its alpha where the shader's premultiplied mode does; plus `_EmissionColor` (HDR) times
## `_EmissionMap` where the record enables emission. Unlit but for Particles/Standard Surface, which takes `_BumpMap`
## at `_BumpScale`, `_Metallic` and `_Glossiness`. Null for any other record. A `BaseMaterial3D` cannot draw it:
## unshaded, it drops emission.
static func particles(record: Variant, textures: Array, priority: int) -> ShaderMaterial:
	if not particle_shader(record):
		return null
	var legacy := legacy_tint(record)
	var cut: Variant = cutoff(record)
	var state := base_state(record, textures, cut if cut is float else -1.0, "_TintColor" if legacy else "_Color", 2.0 if legacy else 1.0)
	var u: Dictionary = state.uniforms
	var name := str(record.get("shaderName", ""))
	if name == "Particles/Standard Surface":
		state.defines.append("LIT")
		var metal: Variant = number(record, "_Metallic")
		var gloss: Variant = number(record, "_Glossiness")
		u.metallic = metal if metal != null else 0.0
		u.smoothness = gloss if gloss != null else 0.5
		var bump: Variant = bound_texture(record, textures, "_BumpMap")
		if bump != null:
			state.defines.append("NORMAL_TEXTURE")
			u.normal_texture = bump
			var depth: Variant = number(record, "_BumpScale")
			u.normal_scale = depth if depth != null else 1.0
	else:
		state.modes.append("unshaded")
	if name.ends_with("Particles/Multiply"):
		state.defines.append("MULTIPLY")
	elif name.contains("Premultiply"):
		state.defines.append("LEGACY_PREMULTIPLY")
	elif keyword(record, "_ALPHAPREMULTIPLY_ON"):
		state.defines.append("PREMULTIPLY")
	if "blend_mul" in state.modes and halved_multiply():
		state.defines.append("HALVED_MULTIPLY")
	var glow: Variant = color(record, "_EmissionColor")
	if emits(record):
		u.emission = Vector3(glow.r, glow.g, glow.b) if glow != null else Vector3.ZERO
		var map: Variant = bound_texture(record, textures, "_EmissionMap")
		if map != null:
			u.emission_texture = map
	return state_material([SQUARE_ROOT_BLEND, PARTICLE_BILLBOARD, UNITY_SPACE, PARTICLES], state, priority)


static func particle_shader(record: Variant) -> bool:
	return record is Dictionary and (record.get("shader") == "particles" or str(record.get("shaderName", "")).begins_with("VRChat/Mobile/Particles/"))


## Whether a particle shader's record adds its emission colour, as its `_EMISSION` keyword or `_EmissionEnabled` says.
## Decided here alone: the particles' copies take a bound `_EmissionColor` only where `particles` set `emission`.
static func emits(record: Dictionary) -> bool:
	return number(record, "_EmissionEnabled") == 1.0 or keyword(record, "_EMISSION")


## Whether a particle shader's record tints by a legacy shader's `_TintColor`, which it doubles: its shader declares
## one. A saved but undeclared one is left over from another shader.
static func legacy_tint(record: Dictionary) -> bool:
	var declared: Variant = record.get("declared")
	return declared is Dictionary and (declared as Dictionary).has("_TintColor")


## A blend as Godot draws it: [BaseMaterial3D's blend mode, the spatial shader's render mode].
static func godot_blend(pair: Array) -> Array:
	match pair:
		["one", "oneMinusSrcAlpha"]:
			return [BaseMaterial3D.BLEND_MODE_PREMULT_ALPHA, "blend_premul_alpha"]
		["one", "one"], ["srcAlpha", "one"], ["oneMinusDstColor", "one"]:
			return [BaseMaterial3D.BLEND_MODE_ADD, "blend_add"]
		["dstColor", "zero"], ["zero", "srcColor"], ["dstColor", "srcColor"]:
			return [BaseMaterial3D.BLEND_MODE_MUL, "blend_mul"]
	return [BaseMaterial3D.BLEND_MODE_MIX, "blend_mix"]


static func _factor(n: float) -> String:
	return _FACTORS[int(n)] if n >= 0 and n < _FACTORS.size() else "one"


## A property's saved values in the order its shader reads them (`Material::resolve`): as it declares the name `RENAMED`
## reads it under, else its own, else as the material saved it.
static func _values(record: Dictionary, name: String) -> Array:
	var key := read_under(record, name)
	var read: Variant = record.get(READ)
	if read is Dictionary:
		read[name] = true
		read[key] = true
	var out := []
	if record.get("declared") is Dictionary:
		out.append(_held(record, "declared", key))
	if record.get("properties") is Dictionary:
		out.append(_held(record, "properties", name))
	return out


## Whether `record`'s shader declares property `name`, or, for a shader missing at export, the material saved it. A
## material also saves what its earlier shaders declared.
static func declares(record: Dictionary, name: String) -> bool:
	if record.get("declared"):
		return record.declared.has(read_under(record, name))
	return record.get("properties") is Dictionary and record.properties.has(name)


static func read_under(record: Dictionary, name: String) -> String:
	var renamed: Variant = record.get(RENAMED)
	return renamed.get(name, name) if renamed is Dictionary else name


## Whether `record`'s shader reads `name`, a property or a texture's `_ST`, from the material (`Material::reads`).
static func reads(record: Dictionary, name: String) -> bool:
	return not record.get("live") is Array or (record.live as Array).has(name)


## Whether a clip of `record`'s avatar sets property `name`, which its shader reads from the material, on it.
static func clipped(record: Dictionary, name: String) -> bool:
	var read := read_under(record, name)
	return record.get(CLIPPED, PackedStringArray()).has(read) and reads(record, read)


## Property `name` as clips set it, else as `record`'s table `at` holds it.
static func _held(record: Dictionary, at: String, name: String) -> Variant:
	var held: Variant = record[at].get(name)
	return record[ANIMATED][at].get(name, held) if record.has(ANIMATED) else held


## What `parse` makes of the first of property `name`'s values it makes anything of, or null.
static func _read(record: Dictionary, name: String, parse: Callable) -> Variant:
	var known: Variant = record.get(KNOWN)
	if known is Dictionary and not _set_by_clips(record, name):
		var by_name: Dictionary = known.get_or_add(parse, {})
		if not by_name.has(name):
			by_name[name] = _parsed(record, name, parse)
		return by_name[name]
	return _parsed(record, name, parse)


static func _parsed(record: Dictionary, name: String, parse: Callable) -> Variant:
	for v: Variant in _values(record, name):
		var out: Variant = parse.call(v) if v is Dictionary else null
		if out != null:
			return out
	return null


static func _set_by_clips(record: Dictionary, name: String) -> bool:
	return record[ANIMATED].names.has(read_under(record, name))


static func number(record: Dictionary, name: String) -> Variant:
	return _read(record, name, _number)


static func _number(v: Dictionary) -> Variant:
	for k: String in ["float", "int"]:
		if (v.get(k) is float or v.get(k) is int) and is_finite(float(v.get(k))):
			return float(v.get(k))
	return null


static func keyword(record: Dictionary, name: String) -> bool:
	if record.get(READ) is Dictionary:
		record[READ][name] = true
	return record.get("keywords") is Array and (record.keywords as Array).has(name)


## A vector property's four numbers, or null where the shader saved none.
static func vector(record: Dictionary, name: String) -> Variant:
	return _read(record, name, _vector)


static func _vector(v: Dictionary) -> Variant:
	var c: Variant = v.get("vector", v.get("color"))
	return Vector4(c[0], c[1], c[2], c[3]) if _numbers(c, 4) else null


## A number property's value, else `default`.
static func number_or(record: Dictionary, name: String, default: float) -> float:
	var f: Variant = number(record, name)
	return f if f is float else default


## A colour property, linear, else `default` given as Unity saves colours, sRGB-encoded.
static func color_or(record: Dictionary, name: String, default: Color) -> Color:
	var c: Variant = color(record, name)
	return c if c is Color else default.srgb_to_linear()


## The channel `name` picks as a mask over RGBA, else `default`.
static func channel(record: Dictionary, name: String, default := 0) -> Vector4:
	var i := number_or(record, name, default)
	var out := Vector4.ZERO
	out[int(i) if i in [0.0, 1.0, 2.0, 3.0] else default] = 1.0
	return out


## Binds `property`'s texture, if the model holds it, to `u[uniform]`, and its tiling and offset to `u[st]`
## (`<uniform>_st` by default).
static func bind(record: Dictionary, textures: Array, u: Dictionary, property: String, uniform: String, st := "") -> bool:
	var tex := bound_texture(record, textures, property)
	if tex == null:
		return false
	u[uniform] = tex
	u[st if st != "" else uniform + "_st"] = (texture(record, property) as Dictionary).st
	return true


## A cube texture property's index among the model's cubemaps, or -1 where it names none.
static func cubemap(record: Dictionary, name: String) -> int:
	var i: Variant = _read(record, name, _cubemap)
	return i if i != null else -1


static func _cubemap(v: Dictionary) -> Variant:
	var t: Variant = v.get("texture")
	return int(t.cubemap) if t is Dictionary and (t.get("cubemap") is float or t.get("cubemap") is int) else null


## A colour property as Unity holds it, sRGB-encoded and unclamped; null where the shader saved none.
static func saved_color(record: Dictionary, name: String) -> Variant:
	return _read(record, name, _saved_color)


static func _saved_color(v: Dictionary) -> Variant:
	var c: Variant = v.get("color")
	return Color(c[0], c[1], c[2], c[3]) if _numbers(c, 4) else null


## A colour property, stored sRGB-encoded as Unity holds it, decoded to linear; null where the shader saved none.
static func color(record: Dictionary, name: String) -> Variant:
	var c: Variant = saved_color(record, name)
	return (c as Color).srgb_to_linear() if c != null else null


## A texture property's Unity tiling and offset and the model's texture index: {texture, st}, or null where it names no
## texture.
static func texture(record: Dictionary, name: String) -> Variant:
	return _read(record, name, _texture)


static func _texture(v: Dictionary) -> Variant:
	var t: Variant = v.get("texture")
	return {"texture": int(t.texture), "st": _st(t)} if t is Dictionary and (t.get("texture") is float or t.get("texture") is int) else null


## A texture property's Unity tiling and offset, whether or not it names a texture; none where it saved none.
static func tiling(record: Dictionary, name: String) -> Vector4:
	var st: Variant = _read(record, name, _tiling)
	return st if st != null else Vector4(1, 1, 0, 0)


static func _tiling(v: Dictionary) -> Variant:
	return _st(v.texture) if v.get("texture") is Dictionary else null


static func _st(t: Dictionary) -> Vector4:
	var tiling: Variant = t.get("tiling")
	var offset: Variant = t.get("offset")
	return Vector4(tiling[0], tiling[1], offset[0], offset[1]) if _numbers(tiling, 2) and _numbers(offset, 2) else Vector4(1, 1, 0, 0)


## The texture a texture property names, from `textures` by index; null where it names none the model holds.
static func bound_texture(record: Dictionary, textures: Array, name: String) -> Texture2D:
	var t: Variant = texture(record, name)
	return textures[t.texture] if t != null and t.texture >= 0 and t.texture < textures.size() and textures[t.texture] is Texture2D else null


static func _numbers(v: Variant, n: int) -> bool:
	return v is Array and v.size() >= n and v.slice(0, n).all(func(e: Variant) -> bool: return (e is float or e is int) and is_finite(float(e)))


## `record` with the values a clip binds on its renderer, `{property: {channel: value}}` with channel -1 for a number
## and a `_ST` property's channels tiling then offset, read wherever it saved or declared that property, as Unity's
## renderer hands its shader those values in place of the material's. A property the shader does not read from the
## material (`reads`) keeps its value, as a locked shader's constant does. The record's own properties, thousands on
## some, are shared, not copied.
static func animated(record: Dictionary, values: Dictionary) -> Dictionary:
	var out := record.duplicate()
	var set_by_clips := {"names": {}, "declared": {}, "properties": {}}
	out[ANIMATED] = set_by_clips
	for name: String in values:
		if not reads(record, name):
			continue
		var st := name.ends_with("_ST")
		var key := name.trim_suffix("_ST") if st else name
		set_by_clips.names[key] = true
		for at: String in ["declared", "properties"]:
			var held: Variant = record.get(at)
			var v: Variant = set_by_clips[at].get(key, held.get(key) if held is Dictionary else null)
			if v is Dictionary:
				if not set_by_clips[at].has(key):
					v = v.duplicate(true)
					set_by_clips[at][key] = v
				_write(v, values[name], st)
	return out


## The properties `record`'s shader declares, as clips set them, every one counted as read: the caller reads the table
## itself.
static func declared(record: Dictionary) -> Dictionary:
	var out: Dictionary = record.get("declared") if record.get("declared") is Dictionary else {}
	if record.get(READ) is Dictionary:
		for name: String in out:
			record[READ][name] = true
	return out.merged(record[ANIMATED].declared, true) if record.has(ANIMATED) else out


static func _write(v: Dictionary, channels: Dictionary, st: bool) -> void:
	for c: int in channels:
		var x := float(channels[c])
		if st and v.get("texture") is Dictionary and c >= 0 and c < 4:
			var pair: Variant = v.texture.get("tiling" if c < 2 else "offset")
			if _numbers(pair, 2):
				pair[c % 2] = x
		elif c < 0 and (v.get("float") is float or v.get("float") is int):
			v.float = x
		elif c < 0 and (v.get("int") is float or v.get("int") is int):
			v.int = x
		elif c >= 0 and c < 4:
			for k: String in ["color", "vector"]:
				if _numbers(v.get(k), 4):
					v[k][c] = x


## A material drawn by the spatial shader that includes each of `includes` in turn under `modes` and `defines`, its
## uniforms set from `params` and listed in its `PARAMS` meta; materials with the same code share one shader. Safe on
## a worker: Godot 4.6 finishes an include that itself includes another only on a
## later main-thread frame, so no include here includes another and a shader names every one it needs.
static func shader_material(includes: Array[String], modes: Array, defines: Array, params: Dictionary, stencil_mode := "") -> ShaderMaterial:
	_lock.lock()
	var globals := "global uniform float %s;\n#define CLOCK %s\n" % [CLOCK_UNIFORM, CLOCK_UNIFORM] if _clock_set else "#define CLOCK TIME\n"
	_built_on_time = _built_on_time or not _clock_set
	var anisotropy := 1 << int(ProjectSettings.get_setting("rendering/textures/default_filters/anisotropic_filtering_level", 2))
	var sampling := "#define AW_SAMPLER_ANISOTROPY %d.0\n%s" % [anisotropy, _SAMPLE_FUNCTIONS]
	var sampled := {}
	for i in includes:
		if not _sampled.has(i):
			var names := {}
			for m in _sampled_token.search_all((load(i) as ShaderInclude).code):
				names[m.get_string(1)] = true
			_sampled[i] = names.keys()
		for u: String in _sampled[i]:
			sampled[u] = true
	for u: String in sampled:
		var t: Variant = params.get(u)
		var how: Vector3i = t.get_meta(SAMPLING) if t is Texture2D and t.has_meta(SAMPLING) else BLENDED
		sampling += "#define FILTER_%s filter_%s_mipmap%s\n#define SAMPLING_%s vec2(%.1f, %.1f)\n#define SRGB_%s%s\n" % [u, "nearest" if how.x else "linear", "_anisotropic" if how.z > 1 else "", u, how.y, how.z, u, " source_color," if t is Texture2D and t.get_meta(SRGB, false) else ""]
	if _terms:
		globals += "global uniform int %s;\n#define TERM %s\n" % [TERM_UNIFORM, TERM_UNIFORM]
	var code := "shader_type spatial;\nrender_mode %s;\n%s%s%s%s%s" % [", ".join(modes), "stencil_mode %s;\n" % stencil_mode if stencil_mode != "" else "", globals, "".join(defines.map(func(d: String) -> String: return "#define %s\n" % d)), sampling, "".join(includes.map(func(i: String) -> String: return "#include \"%s\"\n" % i))]
	var shader: Shader = _shaders.get(code)
	_lock.unlock()
	if shader == null:
		# Parsing one takes tens of milliseconds, in which the main thread may want another. Of two alike the first stays.
		shader = Shader.new()
		shader.code = code
		_lock.lock()
		shader = _shaders.get_or_add(code, shader)
		_lock.unlock()
	var out := ShaderMaterial.new()
	out.shader = shader
	for k: String in params:
		out.set_shader_parameter(k, params[k])
	out.set_meta(PARAMS, params.keys())
	return out


## Gives Poiyomi's flat-lit records `env`'s ambient light as it is now, which they take under their brightness cap as
## Poiyomi does, rather than past it as Godot adds it; call it again when it changes. Only an ambient light of a colour
## (`AMBIENT_SOURCE_COLOR`) is taken; any other source is refused and is black to them, as it is until this is called.
static func set_ambient(env: Environment) -> void:
	declare_ambient()
	var c := Color.BLACK
	if env.ambient_light_source == Environment.AMBIENT_SOURCE_COLOR:
		c = env.ambient_light_color.srgb_to_linear() * env.ambient_light_energy
	else:
		push_error("RenderState.set_ambient: only an ambient light of a colour is taken under Poiyomi's cap")
	RenderingServer.global_shader_parameter_set(AMBIENT_UNIFORM, Vector3(c.r, c.g, c.b))


## Gives Poiyomi's matcaps that take the light's colour and its fluorescent emissions `sun`'s as it is now; call it again
## when it changes. They read a white light until this is called.
static func set_sun(sun: DirectionalLight3D) -> void:
	declare_sun()
	var c := sun.light_color.srgb_to_linear() * sun.light_energy
	RenderingServer.global_shader_parameter_set(SUN_UNIFORM, Vector3(c.r, c.g, c.b))


## Draws the materials built after the first call as at `seconds`, in place of the engine's `TIME`, until called
## again: a host that draws a recorded frame gives it the time it was recorded at.
static func set_clock(seconds: float) -> void:
	_lock.lock()
	if not _clock_set:
		if _built_on_time:
			push_error("RenderState.set_clock: the materials built before its first call keep the engine's TIME")
		RenderingServer.global_shader_parameter_add(CLOCK_UNIFORM, RenderingServer.GLOBAL_VAR_TYPE_FLOAT, 0.0)
		_clock_set = true
	_lock.unlock()
	RenderingServer.global_shader_parameter_set(CLOCK_UNIFORM, seconds)


## Declares `AMBIENT_UNIFORM`, which a shader reading it needs before it compiles. Godot lists global uniforms only in
## the editor, so the project declares none of that name itself.
static func declare_ambient() -> void:
	_lock.lock()
	if not _ambient_declared:
		RenderingServer.global_shader_parameter_add(AMBIENT_UNIFORM, RenderingServer.GLOBAL_VAR_TYPE_VEC3, Vector3.ZERO)
		_ambient_declared = true
	_lock.unlock()


## Declares `SUN_UNIFORM`, white until it is set.
static func declare_sun() -> void:
	_lock.lock()
	if not _sun_declared:
		RenderingServer.global_shader_parameter_add(SUN_UNIFORM, RenderingServer.GLOBAL_VAR_TYPE_VEC3, Vector3.ONE)
		_sun_declared = true
	_lock.unlock()


## Declares `AUDIO_LINK_UNIFORM`, which a shader reading it needs before it compiles, unless the project declares it:
## one texel, which a material reads as a world without AudioLink.
static func declare_audio_link() -> void:
	_lock.lock()
	if not _audio_link_declared:
		if not ProjectSettings.has_setting("shader_globals/%s" % AUDIO_LINK_UNIFORM):
			var absent := ImageTexture.create_from_image(Image.create(1, 1, false, Image.FORMAT_RF))
			RenderingServer.global_shader_parameter_add(AUDIO_LINK_UNIFORM, RenderingServer.GLOBAL_VAR_TYPE_SAMPLER2D, absent)
		_audio_link_declared = true
	_lock.unlock()


## Has the materials built after it read `TERM_UNIFORM`, which a shader that records terms defines as `TERM`.
static func record_terms() -> void:
	_lock.lock()
	if not _terms:
		RenderingServer.global_shader_parameter_add(TERM_UNIFORM, RenderingServer.GLOBAL_VAR_TYPE_INT, 0)
		_terms = true
	_lock.unlock()
