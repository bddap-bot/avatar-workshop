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
	var fade := RenderState.apply({"shader": "poiyomi", "renderQueue": 3000, "cull": "front", "blend": blend("srcAlpha", "oneMinusSrcAlpha"), "depthWrite": false}, StandardMaterial3D.new(), -4)
	check(fade.transparency == BaseMaterial3D.TRANSPARENCY_ALPHA and fade.blend_mode == BaseMaterial3D.BLEND_MODE_MIX and fade.depth_draw_mode == BaseMaterial3D.DEPTH_DRAW_OPAQUE_ONLY and fade.render_priority == -4 and fade.cull_mode == BaseMaterial3D.CULL_FRONT, "a blended pass mixes in its queue's order without depth writes")
	var premultiplied := RenderState.apply({"shader": "poiyomi", "blend": blend("one", "oneMinusSrcAlpha"), "depthWrite": true}, StandardMaterial3D.new(), 0)
	check(premultiplied.blend_mode == BaseMaterial3D.BLEND_MODE_PREMULT_ALPHA and premultiplied.depth_draw_mode == BaseMaterial3D.DEPTH_DRAW_ALWAYS, "a premultiplied blend with depth writes")
	var additive := RenderState.apply({"shader": "particles", "renderQueue": 3000, "declared": {"_SrcBlend": f(5), "_DstBlend": f(1)}}, StandardMaterial3D.new(), 0)
	check(additive.transparency == BaseMaterial3D.TRANSPARENCY_ALPHA and additive.blend_mode == BaseMaterial3D.BLEND_MODE_ADD, "an unread pass blends as its saved _SrcBlend and _DstBlend say")
	var bright := {"shader": "particles", "shaderName": "Particles/Standard Unlit", "declared": {"_Color": {"color": [1.5, 3.0, 0.5, 1.0]}}}
	var unlit := RenderState.apply(bright, StandardMaterial3D.new(), 0)
	check(unlit.albedo_color == Color(1.5, 3.0, 0.5, 1.0) and unlit.shading_mode == BaseMaterial3D.SHADING_MODE_UNSHADED, "Unity's unlit particle shader draws unshaded in its saved colour, past glTF's 0 to 1")
	bright.shaderName = "Legacy Shaders/Particles/Additive"
	check(RenderState.apply(bright, StandardMaterial3D.new(), 0).shading_mode == BaseMaterial3D.SHADING_MODE_UNSHADED, "so do the legacy particle shaders")
	bright.shaderName = "Particles/Standard Surface"
	check(RenderState.apply(bright, StandardMaterial3D.new(), 0).shading_mode == BaseMaterial3D.SHADING_MODE_PER_PIXEL, "the surface one stays lit")
	var toon := RenderState.apply({"shader": "poiyomi", "declared": bright.declared}, StandardMaterial3D.new(), 0)
	check(toon.albedo_color == Color.WHITE and toon.shading_mode == BaseMaterial3D.SHADING_MODE_PER_PIXEL, "other shaders keep the fallback's colour and shading")
	check(RenderState.blend({"blend": blend("dstColor", "zero")}) == ["dstColor", "zero"] and RenderState.apply({"blend": blend("dstColor", "zero")}, StandardMaterial3D.new(), 0).blend_mode == BaseMaterial3D.BLEND_MODE_MUL, "a multiplying blend")
	var records := [{"renderQueue": 3100, "blend": blend("srcAlpha", "oneMinusSrcAlpha")}, {"renderQueue": 2000}, {"renderQueue": 2460, "blend": blend("srcAlpha", "oneMinusSrcAlpha")}, {"renderQueue": 3100, "blend": blend("one", "one")}, "malformed"]
	var p := RenderState.priorities(records)
	check(p[2] < p[0] and p[0] == p[3] and p[1] == 0 and p[4] == 0 and p[0] <= 0 and p[0] - p[2] == 2, "blended materials draw in their queues' order, two steps apart; the rest keep 0")
	print("render state: %s (%d checks)" % ["ok" if failures == 0 else "FAILED", count])
	quit(0 if failures == 0 else 1)
