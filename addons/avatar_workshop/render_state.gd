extends RefCounted

## How a material record draws: its blend, alpha clip, culling and order among blended materials, from the render
## state the exporter read and the properties its shader saved.

const SQUARE_ROOT_BLEND := "res://addons/avatar_workshop/square_root_blend.gdshaderinc"
const PARTICLE_BILLBOARD := "res://addons/avatar_workshop/particle_billboard.gdshaderinc"
static var _shaders := {}
static var _lock := Mutex.new()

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


static func blended(record: Variant) -> bool:
	return record is Dictionary and not blend(record).is_empty()


## The alpha below which the shader discards a fragment, -1 where it discards none, or null for a shader whose modes
## are not known here.
static func cutoff(record: Dictionary) -> Variant:
	var mode: Variant = number(record, "_Mode")
	var name := str(record.get("shaderName", ""))
	var cut := keyword(record, "_ALPHATEST_ON")
	match str(record.get("shader", "")):
		"poiyomi":
			cut = cut or mode in [1.0, 9.0]
		"liltoon":
			cut = cut or number(record, "_TransparentMode") in [1.0, 2.0] or name.contains("Cutout") or name.contains("Transparent")
		"standard", "particles", "vrchat-mobile":
			cut = cut or mode == 1.0
		_:
			if not cut:
				return null
	var c: Variant = number(record, "_Cutoff")
	return float(c) if cut and c != null else -1.0


static func _cull(record: Dictionary) -> BaseMaterial3D.CullMode:
	match str(record.get("cull", "back")):
		"off":
			return BaseMaterial3D.CULL_DISABLED
		"front":
			return BaseMaterial3D.CULL_FRONT
	return BaseMaterial3D.CULL_BACK


## Each record's Godot render priority: blended materials in their render queues' order, two steps apart so each may
## draw a pass right after itself; 0 for the rest.
static func priorities(records: Array) -> Array[int]:
	var queues := []
	for r: Variant in records:
		if blended(r) and not queues.has(_queue(r)):
			queues.append(_queue(r))
	queues.sort()
	var out: Array[int] = []
	for r: Variant in records:
		out.append(maxi(2 * queues.find(_queue(r)) - 2 * queues.size(), -128) if blended(r) else 0)
	return out


static func _queue(r: Dictionary) -> int:
	var q: Variant = r.get("renderQueue")
	return int(q) if (q is int or q is float) and is_finite(float(q)) else 3000


## The glTF fallback `source` drawn as `record` says; an unknown shader without a blend or alpha test keeps the
## fallback's alpha mode. A Unity particle shader's record takes its own `_Color`, which glTF's colour factor clamps to
## 1; all but Particles/Standard Surface draw unlit.
static func apply(record: Dictionary, source: BaseMaterial3D, priority: int) -> BaseMaterial3D:
	var out := source.duplicate() as BaseMaterial3D
	out.cull_mode = _cull(record)
	if record.get("shader") == "particles":
		var tint: Variant = saved_color(record, "_Color")
		if tint != null:
			out.albedo_color = tint
		if record.get("shaderName") != "Particles/Standard Surface":
			out.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	var pair := blend(record)
	var cut: Variant = cutoff(record)
	if not pair.is_empty():
		out.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
		out.blend_mode = godot_blend(pair)[0]
		out.depth_draw_mode = BaseMaterial3D.DEPTH_DRAW_ALWAYS if record.get("depthWrite") == true else BaseMaterial3D.DEPTH_DRAW_OPAQUE_ONLY
		out.render_priority = priority
	elif cut is float and cut >= 0.0:
		out.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA_SCISSOR
		out.alpha_scissor_threshold = cut
	elif cut is float:
		out.transparency = BaseMaterial3D.TRANSPARENCY_DISABLED
	return out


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


static func number(record: Dictionary, name: String) -> Variant:
	for section: String in ["declared", "properties"]:
		var props: Variant = record.get(section)
		var v: Variant = props.get(name) if props is Dictionary else null
		if v is Dictionary:
			for k: String in ["float", "int"]:
				if (v.get(k) is float or v.get(k) is int) and is_finite(float(v.get(k))):
					return float(v.get(k))
	return null


## Whether the record's shader keywords, as Unity compiles it, include `name`.
static func keyword(record: Dictionary, name: String) -> bool:
	return record.get("keywords") is Array and (record.keywords as Array).has(name)


## A vector property's four numbers, or null where the shader saved none.
static func vector(record: Dictionary, name: String) -> Variant:
	for section: String in ["declared", "properties"]:
		var props: Variant = record.get(section)
		var v: Variant = props.get(name) if props is Dictionary else null
		var c: Variant = v.get("vector", v.get("color")) if v is Dictionary else null
		if _numbers(c, 4):
			return Vector4(c[0], c[1], c[2], c[3])
	return null


## A cube texture property's index among the model's cubemaps, or -1 where it names none.
static func cubemap(record: Dictionary, name: String) -> int:
	for section: String in ["declared", "properties"]:
		var props: Variant = record.get(section)
		var v: Variant = props.get(name) if props is Dictionary else null
		var t: Variant = v.get("texture") if v is Dictionary else null
		if t is Dictionary and (t.get("cubemap") is float or t.get("cubemap") is int):
			return int(t.cubemap)
	return -1


## A colour property as Unity holds it, sRGB-encoded and unclamped; null where the shader saved none.
static func saved_color(record: Dictionary, name: String) -> Variant:
	for section: String in ["declared", "properties"]:
		var props: Variant = record.get(section)
		var v: Variant = props.get(name) if props is Dictionary else null
		var c: Variant = v.get("color") if v is Dictionary else null
		if _numbers(c, 4):
			return Color(c[0], c[1], c[2], c[3])
	return null


## A colour property, stored sRGB-encoded as Unity holds it, decoded to linear; null where the shader saved none.
static func color(record: Dictionary, name: String) -> Variant:
	var c: Variant = saved_color(record, name)
	return (c as Color).srgb_to_linear() if c != null else null


## A texture property's Unity tiling and offset and the model's texture index: {texture, st}, or null where it names no
## texture.
static func texture(record: Dictionary, name: String) -> Variant:
	for section: String in ["declared", "properties"]:
		var props: Variant = record.get(section)
		var v: Variant = props.get(name) if props is Dictionary else null
		var t: Variant = v.get("texture") if v is Dictionary else null
		if not t is Dictionary or not (t.get("texture") is float or t.get("texture") is int):
			continue
		var tiling: Variant = t.get("tiling")
		var offset: Variant = t.get("offset")
		var st := Vector4(1, 1, 0, 0)
		if _numbers(tiling, 2) and _numbers(offset, 2):
			st = Vector4(tiling[0], tiling[1], offset[0], offset[1])
		return {"texture": int(t.texture), "st": st}
	return null


static func _numbers(v: Variant, n: int) -> bool:
	return v is Array and v.size() >= n and v.slice(0, n).all(func(e: Variant) -> bool: return (e is float or e is int) and is_finite(float(e)))


## A material drawn by the spatial shader that includes each of `includes` in turn under `modes` and `defines`, its
## uniforms set from `params`; materials with the same code share one shader. Safe on a worker while the main thread
## waits for it: Godot 4.6 finishes an include that itself includes another only on a later main-thread frame, so no
## include here includes another and a shader names every one it needs.
static func shader_material(includes: Array[String], modes: Array, defines: Array, params: Dictionary) -> ShaderMaterial:
	var code := "shader_type spatial;\nrender_mode %s;\n%s%s" % [", ".join(modes), "".join(defines.map(func(d: String) -> String: return "#define %s\n" % d)), "".join(includes.map(func(i: String) -> String: return "#include \"%s\"\n" % i))]
	_lock.lock()
	if not _shaders.has(code):
		var s := Shader.new()
		s.code = code
		_shaders[code] = s
	var shader: Shader = _shaders[code]
	_lock.unlock()
	var out := ShaderMaterial.new()
	out.shader = shader
	for k: String in params:
		out.set_shader_parameter(k, params[k])
	return out
