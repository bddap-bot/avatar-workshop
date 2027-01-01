extends SceneTree

const RenderState = preload("res://addons/avatar_workshop/render_state.gd")
var failures := 0
var count := 0


func check(ok: bool, label: String) -> void:
	count += 1
	if not ok:
		printerr("FAIL: " + label)
		failures += 1


func blend(src: String, dst: String) -> Dictionary:
	return {"srcColor": src, "dstColor": dst, "srcAlpha": "one", "dstAlpha": "oneMinusSrcAlpha", "colorOp": "add", "alphaOp": "add"}


func f(v: float) -> Dictionary:
	return {"float": v}


func _init() -> void:
	var source := StandardMaterial3D.new()
	source.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	var opaque := RenderState.apply({"shader": "liltoon", "renderQueue": 2000, "cull": "back", "blend": blend("one", "zero"), "depthWrite": true, "declared": {"_Cutoff": f(0.5)}}, source, 0)
	check(opaque.transparency == BaseMaterial3D.TRANSPARENCY_DISABLED and opaque.cull_mode == BaseMaterial3D.CULL_BACK, "a pass blending only destination alpha draws opaque, whatever glTF's fallback says")
	check(opaque != source and source.transparency == BaseMaterial3D.TRANSPARENCY_ALPHA, "the fallback is copied, not changed")
	var cut := RenderState.apply({"shader": "poiyomi", "renderQueue": 2450, "cull": "off", "blend": blend("one", "zero"), "declared": {"_Mode": f(1), "_Cutoff": f(0.35)}}, source, 0)
	check(cut.transparency == BaseMaterial3D.TRANSPARENCY_ALPHA_SCISSOR and is_equal_approx(cut.alpha_scissor_threshold, 0.35) and cut.cull_mode == BaseMaterial3D.CULL_DISABLED, "Poiyomi's cut-out mode clips at its cutoff, two-sided")
	check(RenderState.cutoff({"shader": "poiyomi", "declared": {"_Mode": f(0), "_Cutoff": f(0.5)}}) == -1.0, "an opaque Poiyomi material clips nothing at its saved cutoff")
	check(RenderState.cutoff({"shader": "liltoon", "shaderName": "Hidden/lilToonCutoutOutline", "declared": {"_Cutoff": f(0.5)}}) == 0.5, "lilToon's cut-out shader clips")
	check(RenderState.cutoff({"shader": "standard", "keywords": ["_ALPHATEST_ON"], "declared": {"_Cutoff": f(0.2)}}) == 0.2, "Standard's alpha-test keyword clips")
	var unknown := RenderState.apply({"shader": "unknown", "declared": {"_Cutoff": f(0.5)}}, source, 0)
	check(unknown.transparency == BaseMaterial3D.TRANSPARENCY_ALPHA and RenderState.cutoff({"shader": "unknown", "keywords": ["_ALPHATEST_ON"], "declared": {"_Cutoff": f(0.3)}}) == 0.3, "an unknown shader keeps the fallback's alpha mode unless its alpha-test keyword clips")
	source.albedo_color = Color(0, 0, 0, 0)
	var tinted := {"shader": "unknown", "keywords": ["_ALPHATEST_ON"], "blend": blend("dstColor", "zero"), "declared": {"_Color": {"color": [1, 0, 0, 1]}}}
	check(RenderState.apply(tinted, source, 0).albedo_color == Color.RED, "an unknown shader's colour replaces a fallback that was clear at rest")
	source.set_meta("extras", {"clear": true})
	var glass := RenderState.apply(tinted, source, 0)
	check(glass.albedo_color.a == 0.0 and glass.blend_mode == BaseMaterial3D.BLEND_MODE_MIX, "but one the exporter marked clear stays so, whatever its shader's colour and blend")
	tinted.erase("blend")
	check(RenderState.apply(tinted, source, 0).transparency == BaseMaterial3D.TRANSPARENCY_ALPHA, "nor does an alpha test make it opaque")
	var fade := RenderState.apply({"shader": "poiyomi", "renderQueue": 3000, "cull": "front", "blend": blend("srcAlpha", "oneMinusSrcAlpha"), "depthWrite": false}, StandardMaterial3D.new(), -4)
	check(fade.transparency == BaseMaterial3D.TRANSPARENCY_ALPHA and fade.blend_mode == BaseMaterial3D.BLEND_MODE_MIX and fade.depth_draw_mode == BaseMaterial3D.DEPTH_DRAW_OPAQUE_ONLY and fade.render_priority == -4 and fade.cull_mode == BaseMaterial3D.CULL_FRONT, "a blended pass mixes in its queue's order without depth writes")
	var premultiplied := RenderState.apply({"shader": "poiyomi", "blend": blend("one", "oneMinusSrcAlpha"), "depthWrite": true}, StandardMaterial3D.new(), 0)
	check(premultiplied.blend_mode == BaseMaterial3D.BLEND_MODE_PREMULT_ALPHA and premultiplied.depth_draw_mode == BaseMaterial3D.DEPTH_DRAW_ALWAYS, "a premultiplied blend with depth writes")
	var named := func(shader: String) -> BaseMaterial3D:
		return RenderState.apply({"shader": "unknown", "shaderName": shader, "cull": "off", "blend": blend("one", "oneMinusSrcAlpha"), "depthWrite": false}, StandardMaterial3D.new(), 0)
	for shader: String in ["UI/Default", "UI/Unlit/Transparent"]:
		var panel: BaseMaterial3D = named.call(shader)
		check(panel.shading_mode == BaseMaterial3D.SHADING_MODE_UNSHADED and panel.blend_mode == BaseMaterial3D.BLEND_MODE_MIX and panel.cull_mode == BaseMaterial3D.CULL_DISABLED and panel.depth_draw_mode == BaseMaterial3D.DEPTH_DRAW_OPAQUE_ONLY, "%s draws unlit from both sides, its colour scaled by its alpha" % shader)
	var other: BaseMaterial3D = named.call("Test/Glass")
	check(other.shading_mode == BaseMaterial3D.SHADING_MODE_PER_PIXEL and other.blend_mode == BaseMaterial3D.BLEND_MODE_PREMULT_ALPHA, "another unknown shader of the same blend is lit and added whole")
	var additive := RenderState.apply({"shader": "particles", "renderQueue": 3000, "declared": {"_SrcBlend": f(5), "_DstBlend": f(1)}}, StandardMaterial3D.new(), 0)
	check(additive.transparency == BaseMaterial3D.TRANSPARENCY_ALPHA and additive.blend_mode == BaseMaterial3D.BLEND_MODE_ADD, "an unread pass blends as its saved _SrcBlend and _DstBlend say")
	var standard := RenderState.apply({"shader": "standard", "declared": {"_Color": {"color": [1.5, 0.5, 0.25, 1.0]}, "_MainTex": {"texture": {"texture": 0, "tiling": [2, 3], "offset": [0.25, 0.5]}}}}, StandardMaterial3D.new(), 0)
	check(standard.albedo_color == Color(1.5, 0.5, 0.25, 1.0), "the fallback draws the record's colour as Unity holds it, sRGB-encoded, past glTF's 0 to 1: %s" % standard.albedo_color)
	check(standard.uv1_scale == Vector3(2, 3, 1) and standard.uv1_offset == Vector3(0.25, -2.5, 0), "the fallback takes the main texture's tiling and offset, V flipped: %s %s" % [standard.uv1_scale, standard.uv1_offset])
	var metallic_setup := RenderState.apply({"shader": "standard", "shaderName": "Copied", "declared": {"_Color": {"color": [1.5, 0.5, 0.25, 0.5]}, "_Metallic": f(0.0)}}, StandardMaterial3D.new(), 0)
	var kept := Color(1.5, 0.5, 0.25).srgb_to_linear()
	var drawn := metallic_setup.albedo_color.srgb_to_linear()
	check(is_equal_approx(drawn.r, kept.r * 0.96) and is_equal_approx(drawn.g, kept.g * 0.96) and is_equal_approx(drawn.b, kept.b * 0.96) and metallic_setup.albedo_color.a == 0.5, "a metallic-setup Standard record's diffuse keeps 0.96 of its linear colour, its alpha whole: %s" % metallic_setup.albedo_color)
	var untinted := RenderState.apply({"shader": "standard", "declared": {"_Metallic": f(0.0)}}, StandardMaterial3D.new(), 0)
	check(is_equal_approx(untinted.albedo_color.srgb_to_linear().g, 0.96) and untinted.albedo_color.a == 1.0, "without a saved colour it scales the fallback's: %s" % untinted.albedo_color)
	var translucent := StandardMaterial3D.new()
	translucent.albedo_color = Color(1, 1, 1, 0.5)
	check(RenderState.apply({"shader": "standard", "declared": {"_Metallic": f(0.0)}}, translucent, 0).albedo_color.a == 0.5, "without a saved colour the fallback's alpha is kept")
	check(RenderState.apply({"shader": "standard", "shaderName": "Standard (Specular setup)", "properties": {"_Metallic": f(0.0)}, "declared": {"_Color": {"color": [0.5, 0.5, 0.5, 1.0]}}}, StandardMaterial3D.new(), 0).albedo_color == Color(0.5, 0.5, 0.5, 1.0), "the specular setup's colour is left as saved")
	check(is_equal_approx(RenderState.apply({"shader": "standard", "declared": {"_Glossiness": f(0.75)}}, StandardMaterial3D.new(), 0).roughness, 0.25), "a Standard record's smoothness sets the fallback's roughness")
	for k in ["_METALLICGLOSSMAP", "_SPECGLOSSMAP", "_SMOOTHNESS_TEXTURE_ALBEDO_CHANNEL_A"]:
		check(RenderState.apply({"shader": "standard", "keywords": [k], "declared": {"_Glossiness": f(0.75)}}, source, 0).roughness == source.roughness, "smoothness read from a texture under %s leaves the fallback's roughness" % k)
	check(RenderState.apply({"shader": "standard", "declared": {"_Glossiness": f(1.5)}}, source, 0).roughness == 0.0, "a smoothness past 1 draws as 1")
	check(RenderState.apply({"shader": "unknown", "declared": {"_Glossiness": f(0.75)}}, source, 0).roughness == source.roughness, "another shader's _Glossiness leaves the fallback's roughness")
	var bare := RenderState.apply({"shader": "unknown"}, source, 0)
	check(bare.albedo_color == source.albedo_color and bare.uv1_scale == source.uv1_scale, "a record saving neither keeps the fallback's colour and UVs")
	var bright := {"shader": "particles", "shaderName": "Particles/Standard Unlit", "declared": {"_Color": {"color": [1.5, 3.0, 0.5, 1.0]}, "_EmissionColor": {"color": [0.25, 0.5, 4.0, 1.0]}}}
	var unlit := RenderState.particles(bright, [], 0)
	var linear := Color(1.5, 3.0, 0.5, 1.0).srgb_to_linear()
	check(unlit.get_shader_parameter("base_color") == Vector4(linear.r, linear.g, linear.b, 1.0) and "unshaded" in unlit.shader.code and not "#define LIT" in unlit.shader.code, "Unity's unlit particle shader draws unshaded in its saved colour, linear, past glTF's 0 to 1")
	check(unlit.get_shader_parameter("emission") == null, "without its emission keyword it adds no emission, whatever colour it saved")
	bright.keywords = ["_EMISSION"]
	var glow := Color(0.25, 0.5, 4.0).srgb_to_linear()
	var emitting := RenderState.particles(bright, [], 0)
	check(emitting.get_shader_parameter("emission") == Vector3(glow.r, glow.g, glow.b) and glow.b > 4.0, "with it, it adds its emission colour, linear and unclamped")
	bright.erase("keywords")
	bright.declared._EmissionEnabled = f(1)
	check(RenderState.particles(bright, [], 0).get_shader_parameter("emission") == Vector3(glow.r, glow.g, glow.b), "as it does with _EmissionEnabled on")
	bright.shaderName = "Legacy Shaders/Particles/Additive"
	check("unshaded" in RenderState.particles(bright, [], 0).shader.code, "the legacy particle shaders draw unshaded too")
	bright.shaderName = "Particles/Standard Surface"
	var surface := RenderState.particles(bright, [], 0)
	check(not "unshaded" in surface.shader.code and "#define LIT" in surface.shader.code and surface.get_shader_parameter("emission") == Vector3(glow.r, glow.g, glow.b), "the surface one stays lit, its emission lit apart")
	var tex := ImageTexture.create_from_image(Image.create(1, 1, false, Image.FORMAT_RGBA8))
	var additive_particles := RenderState.particles({"shader": "particles", "cull": "off", "declared": {"_SrcBlend": f(5), "_DstBlend": f(1), "_MainTex": {"texture": {"texture": 0, "tiling": [2, 2], "offset": [0.5, 0]}}}}, [tex], -2)
	check("blend_add" in additive_particles.shader.code and "cull_disabled" in additive_particles.shader.code and "#define BLEND" in additive_particles.shader.code and additive_particles.render_priority == -2, "a blended particle material blends, culls and orders as its record says")
	check(additive_particles.get_shader_parameter("base_texture") == tex and additive_particles.get_shader_parameter("uv_transform") == Vector4(2, 2, 0.5, 0), "it draws its main texture at Unity's tiling and offset")
	check(RenderState.particles({"shader": "poiyomi", "declared": bright.declared}, [], 0) == null, "other shaders draw no particle material")
	var legacy := RenderState.particles({"shader": "particles", "shaderName": "Legacy Shaders/Particles/Additive", "declared": {"_TintColor": {"color": [0.5, 0.25, 1.0, 0.5]}}, "properties": {"_Color": {"color": [0, 0, 0, 0]}}}, [], 0)
	var half := Color(0.5, 0.25, 1.0, 0.5).srgb_to_linear()
	check(legacy.get_shader_parameter("base_color") == 2.0 * Vector4(half.r, half.g, half.b, 0.5), "a legacy shader tints by its declared _TintColor, linear and doubled, alpha too: %s" % [legacy.get_shader_parameter("base_color")])
	var stale := RenderState.particles({"shader": "particles", "declared": {"_Color": {"color": [0.5, 0.25, 1.0, 0.5]}}, "properties": {"_TintColor": {"color": [1, 1, 1, 1]}}}, [], 0)
	check(stale.get_shader_parameter("base_color") == Vector4(half.r, half.g, half.b, 0.5), "a _TintColor saved but not declared is another shader's, ignored")
	var premultiplied_particles := RenderState.particles({"shader": "particles", "keywords": ["_ALPHAPREMULTIPLY_ON"], "declared": {"_SrcBlend": f(1), "_DstBlend": f(10)}}, [], 0)
	check("#define PREMULTIPLY" in premultiplied_particles.shader.code and "blend_premul_alpha" in premultiplied_particles.shader.code, "the standard particle shaders' premultiplied mode premultiplies")
	check("#define LEGACY_PREMULTIPLY" in RenderState.particles({"shader": "particles", "shaderName": "Legacy Shaders/Particles/Alpha Blended Premultiply"}, [], 0).shader.code and not "PREMULTIPLY" in RenderState.particles({"shader": "particles"}, [], 0).shader.code, "so does the legacy premultiplied one; others do not")
	var maps := {"_EmissionMap": {"texture": {"texture": 0, "tiling": [1, 1], "offset": [0, 0]}}, "_BumpMap": {"texture": {"texture": 0, "tiling": [1, 1], "offset": [0, 0]}}, "_BumpScale": f(0.5)}
	var mapped := RenderState.particles({"shader": "particles", "shaderName": "Particles/Standard Surface", "keywords": ["_EMISSION"], "declared": maps}, [tex], 0)
	check(mapped.get_shader_parameter("emission_texture") == tex and mapped.get_shader_parameter("emission") == Vector3.ZERO, "an emitting record's emission map multiplies its colour, black where it saved none")
	check(mapped.get_shader_parameter("normal_texture") == tex and mapped.get_shader_parameter("normal_scale") == 0.5 and "#define NORMAL_TEXTURE" in mapped.shader.code, "the surface shader takes its normal map at its bump scale")
	var flat := RenderState.particles({"shader": "particles", "declared": maps}, [tex], 0)
	check(flat.get_shader_parameter("emission_texture") == null and flat.get_shader_parameter("normal_texture") == null, "an unlit record without emission takes neither map")
	var setting: Variant = ProjectSettings.get_setting(RenderState.SQUARE_ROOT_SCENE_BUFFER, false)
	ProjectSettings.set_setting(RenderState.SQUARE_ROOT_SCENE_BUFFER, true)
	var fitted := RenderState.particles({"shader": "particles", "declared": {"_SrcBlend": f(5), "_DstBlend": f(10)}}, [], 0)
	var premixed := RenderState.particles({"shader": "particles", "declared": {"_SrcBlend": f(1), "_DstBlend": f(10)}}, [], 0)
	check("#define SQUARE_ROOT_BLEND" in premixed.shader.code and "#define BLEND_ADDS_WHOLE" in premixed.shader.code and not "#define BLEND_ADDS_WHOLE" in fitted.shader.code, "a premultiplied one fits its colour as it is")
	var summed := RenderState.particles({"shader": "particles", "declared": {"_SrcBlend": f(5), "_DstBlend": f(1)}}, [], 0)
	ProjectSettings.set_setting(RenderState.SQUARE_ROOT_SCENE_BUFFER, setting)
	check("#define SQUARE_ROOT_BLEND" in fitted.shader.code and "blend_premul_alpha" in fitted.shader.code and not "BLEND_ADD" in fitted.shader.code, "over a square-root scene buffer, an alpha-mixed particle material fits linear mixing")
	check("#define SQUARE_ROOT_BLEND" in summed.shader.code and "#define BLEND_ADD" in summed.shader.code and "blend_add" in summed.shader.code, "and an additive one fits what it adds")
	check(RenderState.blend({"blend": blend("dstColor", "zero")}) == ["dstColor", "zero"] and RenderState.apply({"blend": blend("dstColor", "zero")}, StandardMaterial3D.new(), 0).blend_mode == BaseMaterial3D.BLEND_MODE_MUL, "a multiplying blend")
	var records := [{"renderQueue": 3100, "blend": blend("srcAlpha", "oneMinusSrcAlpha")}, {"renderQueue": 2000}, {"renderQueue": 2460, "blend": blend("srcAlpha", "oneMinusSrcAlpha")}, {"renderQueue": 3100, "blend": blend("one", "one")}, "malformed"]
	var p := RenderState.priorities(records)
	check(p[2] < p[0] and p[0] == p[3] and p[1] == 0 and p[4] == 0 and p[0] == -2, "blended materials draw in their queues' order; the rest keep 0")
	var later := RenderState.priorities(range(2501, 2531).map(func(q: int) -> Dictionary: return {"renderQueue": q, "blend": blend("srcAlpha", "oneMinusSrcAlpha")}))
	check(later[1] - later[0] == 2 and p[2] < later[0], "two steps apart, and one of a queue up to 2500 before every later queue of another avatar")
	# A record that uses no stencil keeps the code it had, whatever an outline it does not draw saved.
	for shader: String in ["liltoon", "poiyomi"]:
		var pass_op: String = "Pass" if shader == "liltoon" else "PassOp"
		var function: String = "Comp" if shader == "liltoon" else "CompareFunction"
		var state := func(values: Dictionary) -> String: return RenderState.stencil({"shader": shader, "declared": values})
		check(not RenderState.sorted({"shader": shader, "shaderName": "Test", "declared": {"_OutlineStencil" + pass_op: f(2)}}), shader + ": an outline that does not draw brings no stencil")
		check(RenderState.sorted({"shader": shader, "shaderName": "Test Outline", "declared": {"_EnableOutlines": f(1), "_OutlineStencil" + pass_op: f(2)}}), shader + ": one that draws does")
		check(RenderState.sorted({"shader": shader, "shaderName": "Test Outline", "declared": {"_OutlineWidth": f(0), "_LineWidth": f(0), "_OutlineStencil" + pass_op: f(2)}, RenderState.CLIPPED: PackedStringArray(["_OutlineWidth", "_LineWidth"])}), shader + ": and so does one a clip gives a width")
		var passes := ["", "read, compare_less, 255", "read, compare_less, 7", "read, compare_equal, 7", "read, compare_less_or_equal, 7", "read, compare_greater, 7", "read, compare_not_equal, 7", "read, compare_greater_or_equal, 7", ""]
		for i in passes.size():
			check(state.call({"_Stencil" + function: f(i), "_StencilRef": f(7)}) == passes[i], "%s: Unity's comparison %d" % [shader, i])
		check(state.call({"_Stencil" + function: f(1), "_Stencil" + pass_op: f(2)}) == "read, compare_less, 255", shader + ": Never writes nothing")
		check(state.call({"_Stencil" + pass_op: f(3), "_StencilZFail" + ("" if shader == "liltoon" else "Op"): f(3)}) == "", shader + ": other operations are ignored")
		check(state.call({"_Stencil" + pass_op: f(2), "_StencilRef": f(300)}) == "write, 255", shader + ": the reference is held to a byte")
		check(state.call({"_Stencil" + function: f(6), "_StencilZFail" + ("" if shader == "liltoon" else "Op"): f(2), "_StencilRef": f(7)}) == "read, compare_not_equal, write_depth_fail, 7", shader + ": a failed depth test writes")
		check(state.call({"_Stencil" + pass_op: f(2), "_StencilWriteMask": f(0)}) == "", shader + ": a write mask of 0 writes nothing")
		check(state.call({"_Stencil" + pass_op: f(2), "_StencilType": f(1)}) == "", shader + ": separate front and back states are ignored")
	# A property is read under the name its record says the shader reads it under, else as saved.
	var locked := {"declared": {"_Alpha_Locked": f(1), "_Beta": f(3)}, "properties": {"_Alpha": f(0), "_Beta": f(5), "_Gamma": f(2)}, RenderState.RENAMED: {"_Alpha": "_Alpha_Locked"}}
	check(RenderState.number(locked, "_Alpha") == 1.0 and RenderState.number(locked, "_Gamma") == 2.0, "a property is read under its renamed name, one no longer declared as saved")
	check(RenderState.number(locked, "_Beta") == 3.0, "a declared name is read as declared")
	# Clips' values are read over the record's, which stays as it was.
	var bound := {"declared": {"_Color": {"color": [1, 1, 1, 1]}, "_MainTex": {"texture": {"texture": 0, "tiling": [1, 1], "offset": [0, 0]}}, "_Alpha_Locked": f(1)}, "properties": {"_Glow": f(1)}, RenderState.RENAMED: {"_Alpha": "_Alpha_Locked"}}
	var untouched := bound.duplicate(true)
	var set_by_clips := RenderState.animated(bound, {"_Color": {1: 0.5}, "_MainTex_ST": {0: 2.0, 3: 0.25}, "_Alpha_Locked": {-1: 0.5}, "_Glow": {-1: 3.0}, "_Unsaved": {-1: 1.0}})
	check(RenderState.saved_color(set_by_clips, "_Color") == Color(1, 0.5, 1, 1) and RenderState.tiling(set_by_clips, "_MainTex") == Vector4(2, 1, 0, 0.25) and RenderState.number(set_by_clips, "_Glow") == 3.0, "a clip's channels, tiling and saved numbers are read over the record's")
	check(RenderState.number(set_by_clips, "_Alpha") == 0.5 and RenderState.number(set_by_clips, "_Unsaved") == null, "one read under another name is set under it, and one the record holds nowhere stays unset")
	check(bound == untouched, "and the record keeps its own")
	var partly := RenderState.animated(bound.merged({"live": ["_Color", "_MainTex"]}), {"_Color": {1: 0.5}, "_MainTex_ST": {0: 2.0}, "_Alpha_Locked": {-1: 0.5}, "_Glow": {-1: 3.0}})
	check(RenderState.saved_color(partly, "_Color") == Color(1, 0.5, 1, 1) and RenderState.tiling(partly, "_MainTex") == Vector4(1, 1, 0, 0) and RenderState.number(partly, "_Alpha") == 1.0 and RenderState.number(partly, "_Glow") == 1.0, "a clip moves nothing a locked shader holds as a constant, a texture's tiling among it")
	var tiled := RenderState.animated(bound.merged({"live": ["_MainTex_ST"]}), {"_MainTex_ST": {0: 2.0, 3: 0.25}})
	check(RenderState.tiling(tiled, "_MainTex") == Vector4(2, 1, 0, 0.25), "and moves a texture's tiling its code reads")
	print("render state: %s (%d checks)" % ["ok" if failures == 0 else "FAILED", count])
	quit(0 if failures == 0 else 1)
