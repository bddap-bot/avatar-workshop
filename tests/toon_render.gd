extends SceneTree

## Draws a quad facing the camera under lilToon and Poiyomi materials from `toon.gd`, one white light at its cap and no ambient
## light, and checks the drawn colours against Poiyomi's light colour, colour adjustment, alpha dithering, rim light, CubeMap,
## Poiyomi 6 and 7's ramp lighting and rim, a locked shader's renamed decal alpha, and outline worked here.

const Toon = preload("res://addons/avatar_workshop/toon.gd")
const RenderState = preload("res://addons/avatar_workshop/render_state.gd")
const BAYER := [
	0.015625, 0.765625, 0.203125, 0.953125, 0.0625, 0.8125, 0.25, 1.0,
	0.515625, 0.265625, 0.703125, 0.453125, 0.5625, 0.3125, 0.75, 0.5,
	0.140625, 0.890625, 0.078125, 0.828125, 0.1875, 0.9375, 0.125, 0.875,
	0.640625, 0.390625, 0.578125, 0.328125, 0.6875, 0.4375, 0.625, 0.375,
	0.046875, 0.796875, 0.234375, 0.984375, 0.03125, 0.78125, 0.21875, 0.96875,
	0.546875, 0.296875, 0.734375, 0.484375, 0.53125, 0.28125, 0.71875, 0.46875,
	0.171875, 0.921875, 0.109375, 0.859375, 0.15625, 0.90625, 0.09375, 0.84375,
	0.671875, 0.421875, 0.609375, 0.359375, 0.65625, 0.40625, 0.59375, 0.34375]
const SIZE := 64
var failures := 0


func check(ok: bool, label: String) -> void:
	if not ok:
		printerr("FAIL: " + label)
		failures += 1


## Where not negative, the ambient light the scene is drawn in, past the one `RenderState` was given.
var engine_ambient := -1.0
var background := Color.BLACK
var sun_colour := Color.WHITE
var outline_alone := false


func f(v: float) -> Dictionary:
	return {"float": v}


func _initialize() -> void:
	run.call_deferred()


## A square whose normals lean 45 degrees left on its left edge and right on its right.
func ridge() -> ArrayMesh:
	var tool := SurfaceTool.new()
	tool.begin(Mesh.PRIMITIVE_TRIANGLES)
	for corner: Vector2 in [Vector2(-1, -1), Vector2(1, 1), Vector2(1, -1), Vector2(-1, -1), Vector2(-1, 1), Vector2(1, 1)]:
		tool.set_normal(Vector3(corner.x, 0.0, 1.0).normalized())
		tool.set_uv(corner * 0.5 + Vector2.ONE * 0.5)
		tool.add_vertex(Vector3(corner.x, corner.y, 0.0))
	return tool.commit()


## The image `declared` draws on a quad filling the view, or on `mesh`, with `textures` and `cubemaps` by index, its
## shader compiled with `keywords`, turned by `turn`. `energy` scales the light, and `ambient` is the scene's linear ambient light.
## `extra` adds to the record.
func draw(declared: Dictionary, blended := false, textures: Array = [], mesh: Mesh = null, light := Basis(), keywords: Array = [], cubemaps: Array = [], turn := Basis(), energy := 1.0, ambient := 0.0, extra := {}) -> Image:
	var record := {"shader": "poiyomi", "keywords": keywords, "declared": declared.merged({"_LightingMode": f(5), "_Color": {"color": [0.8, 0.4, 0.2, 1.0]}})}.merged(extra, true)
	if blended:
		record.blend = {"srcColor": "srcAlpha", "dstColor": "oneMinusSrcAlpha", "srcAlpha": "one", "dstAlpha": "one", "colorOp": "add", "alphaOp": "add"}
	var view := SubViewport.new()
	view.size = Vector2i(SIZE, SIZE)
	view.render_target_update_mode = SubViewport.UPDATE_ALWAYS
	var env := WorldEnvironment.new()
	env.environment = Environment.new()
	env.environment.background_mode = Environment.BG_COLOR
	env.environment.background_color = background.linear_to_srgb()
	env.environment.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	env.environment.ambient_light_color = Color(ambient, ambient, ambient).linear_to_srgb()
	RenderState.set_ambient(env.environment)
	if engine_ambient >= 0.0:
		env.environment.ambient_light_color = Color(engine_ambient, engine_ambient, engine_ambient).linear_to_srgb()
	view.add_child(env)
	var sun := DirectionalLight3D.new()
	sun.basis = light
	sun.light_energy = energy
	sun.light_color = sun_colour
	RenderState.set_sun(sun)
	view.add_child(sun)
	var camera := Camera3D.new()
	camera.projection = Camera3D.PROJECTION_ORTHOGONAL
	camera.size = 1.0
	camera.position.z = 1.0
	view.add_child(camera)
	camera.current = true
	var quad := MeshInstance3D.new()
	quad.mesh = mesh
	if mesh == null:
		quad.mesh = QuadMesh.new()
		quad.scale = Vector3.ONE * 2.0
	quad.basis = turn * quad.basis
	var material := Toon.material(record, textures, null, 0, false, cubemaps)
	quad.material_override = material.next_pass if outline_alone else material
	view.add_child(quad)
	root.add_child(view)
	for i in 4:
		await process_frame
	await RenderingServer.frame_post_draw
	var image := view.get_texture().get_image()
	view.free()
	return image


func solid(c: Color) -> ImageTexture:
	var image := Image.create(1, 1, false, Image.FORMAT_RGBA8)
	image.fill(c)
	return ImageTexture.create_from_image(image)


## A cube texture whose faces, in Unity's order, are `faces`' linear colours.
func cube(faces: Array) -> Cubemap:
	var images: Array[Image] = []
	for c: Color in faces:
		var image := Image.create(4, 4, true, Image.FORMAT_RGBAH)
		image.fill(c)
		images.append(image)
	var out := Cubemap.new()
	out.create_from_images(images)
	return out


func times(a: Color, b: Color) -> Color:
	return Color(a.r * b.r, a.g * b.g, a.b * b.b)


func plus(a: Color, b: Color, k := 1.0) -> Color:
	return Color(a.r + b.r * k, a.g + b.g * k, a.b + b.b * k)


func linear(image: Image, x: int, y: int) -> Color:
	return image.get_pixel(x, y).srgb_to_linear()


func close(a: Color, b: Color) -> bool:
	return absf(a.r - b.r) < 0.02 and absf(a.g - b.g) < 0.02 and absf(a.b - b.b) < 0.02


func adjusted(c: Color, gamma: float, saturation: float, brightness: float) -> Color:
	var g := Color(pow(c.r, gamma), pow(c.g, gamma), pow(c.b, gamma))
	var grey := g.r * 0.3 + g.g * 0.59 + g.b * 0.11
	var s := Color(lerpf(g.r, grey, -saturation), lerpf(g.g, grey, -saturation), lerpf(g.b, grey, -saturation))
	return Color(clampf(s.r * (1 + brightness), 0, 1), clampf(s.g * (1 + brightness), 0, 1), clampf(s.b * (1 + brightness), 0, 1))


func centre(image: Image) -> Color:
	return linear(image, SIZE / 2, SIZE / 2)


func run() -> void:
	var base := Color(0.8, 0.4, 0.2).srgb_to_linear()
	var lil := {"shader": "liltoon"}
	var add := {"_UseEmission": f(1), "_EmissionBlendMode": f(1), "_EmissionColor": {"color": [0, 0.5, 1, 0.6]}, "_EmissionBlend": f(0.75), "_EmissionMap": {"texture": {"texture": 0, "tiling": [1, 1], "offset": [0, 0.25]}}}
	var stripes := Image.create(8, 8, false, Image.FORMAT_RGBA8)
	stripes.fill(Color.BLACK)
	stripes.fill_rect(Rect2i(0, 1, 8, 2), Color(1, 1, 0.8, 0.5))
	var map := ImageTexture.create_from_image(stripes)
	var glow := times(Color(0, 0.5, 1).srgb_to_linear(), Color(1, 1, 0.8).srgb_to_linear())
	check(close(centre(await draw(add, false, [map], null, Basis(), [], [], Basis(), 0.5, 0.0, lil)), plus(base * 0.5, glow, 0.6 * 0.75 * 0.5)), "lilToon adds the linear tint times its map, weighted by both alphas and blend")
	add._UseEmission = f(0)
	check(close(centre(await draw(add, false, [map], null, Basis(), [], [], Basis(), 1.0, 0.0, lil)), base), "a disabled lilToon layer adds nothing")

	check(close(centre(await draw({})), base), "a Flat quad at its cap draws its base colour")
	check(close(centre(await draw({}, false, [], null, Basis(), [], [], Basis(), 1.0, 0.1)), base), "ambient light under a light at its cap leaves it there")
	# Poiyomi's own light colour: the light and the ambient probe, (L + 2A) times (A² + (L + A)²) over (L + 2A)², in luminance.
	var weighed := 1.0 * (0.09 + 0.49) / 1.0
	check(close(centre(await draw({}, false, [], null, Basis(), [], [], Basis(), 0.4, 0.3)), base * weighed), "a light of 0.4 with ambient light of 0.3 lights it %.2f, as Poiyomi weighs them, not 0.7" % weighed)

	var adjust := {"_MainColorAdjustToggle": f(1), "_MainGamma": f(1.5), "_Saturation": f(-0.5), "_MainBrightness": f(0.5)}
	check(close(centre(await draw(adjust)), adjusted(base, 1.5, -0.5, 0.5)), "gamma, then saturation, then brightness")
	var hue := adjust.merged({"_MainHueShiftToggle": f(1), "_MainHueShiftColorSpace": f(0)})
	for turn in [0.0, 1.0]:
		check(close(centre(await draw(hue.merged({"_MainHueShift": f(turn)}))), adjusted(base, 1.5, -0.5, 0.5)), "an OKLab hue turn of %s returns the colour" % turn)
	# Poiyomi's OKLab turn of a quarter of this base colour, worked from its HLSL.
	check(close(centre(await draw(hue.merged({"_MainHueShift": f(0.25)}))), Color(0.11799658, 0.22597339, 0.09542875)), "an OKLab hue turn of a quarter")
	var turned := Color(base)
	turned.h = fposmod(turned.h + 0.5, 1.0)
	check(close(centre(await draw(hue.merged({"_MainHueShift": f(0.5), "_MainHueShiftColorSpace": f(1)}, true))), adjusted(turned, 1.5, -0.5, 0.5)), "an HSV hue shift by half a turn")
	var set := Color(base)
	set.h = 0.25
	check(close(centre(await draw(hue.merged({"_MainHueShift": f(0.25), "_MainHueShiftColorSpace": f(1), "_MainHueShiftSelectOrShift": f(0)}, true))), adjusted(set, 1.5, -0.5, 0.5)), "an HSV hue set to a quarter turn")

	var dithered := await draw({"_AlphaMod": f(-0.6), "_AlphaDithering": f(1), "_AlphaDitherGradient": f(1.0), "_AlphaDitherBias": f(0.1)}, true)
	var worst := 0.0
	for y in SIZE:
		for x in SIZE:
			var alpha := clampf(0.4 - (BAYER[(SIZE - 1 - y) % 8 * 8 + x % 8] - 0.1) * 0.6, 0.0, 1.0)
			worst = maxf(worst, absf(linear(dithered, x, y).r - base.r * alpha))
	check(worst < 0.02, "dithering lowers each pixel's alpha by its Bayer threshold less the bias, counted up from the bottom: %f off" % worst)

	var red := {"_EnableRimLighting": f(1), "_RimPoiBlendMode": f(1), "_RimLightColor": {"color": [1.0, 0.0, 0.0, 1.0]}}
	check(close(centre(await draw(red.merged({"_RimLightingInvert": f(1)}))), Color.RED) and close(centre(await draw(red)), base), "an inverted rim light replaces a surface facing the view, an upright one leaves it")
	var image := Image.create(1, 1, false, Image.FORMAT_RGBA8)
	image.fill(Color(0.25, 0.5, 0.75, 1.0))
	check(close(centre(await draw(red.merged({"_RimLightingInvert": f(1), "_RimWidth": f(0.25), "_RimSharpness": f(0)}), false, [], ridge())), Color.RED), "a normal interpolated between two leaning apart is of unit length")
	var masked := await draw(red.merged({"_RimLightingInvert": f(1), "_RimMask": {"texture": {"texture": 0, "tiling": [1, 1], "offset": [0, 0]}}, "_RimMaskChannel": f(2), "_RimMaskInvert": f(1)}), false, [ImageTexture.create_from_image(image)])
	check(close(centre(masked), base.lerp(Color.RED, 0.25)), "its mask's blue, inverted, scales it")
	# Grey 0.5 is 0.214 decoded from sRGB, which leaves alpha alone.
	var grey_mask := Image.create(1, 1, false, Image.FORMAT_RGBA8)
	grey_mask.fill(Color(0.5, 0.5, 0.5, 0.5))
	var stored := ImageTexture.create_from_image(grey_mask)
	var colour := ImageTexture.create_from_image(grey_mask)
	colour.set_meta(RenderState.SRGB, true)
	var slot := {"texture": {"texture": 0, "tiling": [1, 1], "offset": [0, 0]}}
	for how: Array in [[stored, 0.5, "as stored"], [colour, Color(0.5, 0.5, 0.5).srgb_to_linear().r, "decoded"]]:
		for channel in [0, 3]:
			var share: float = 0.5 if channel == 3 else how[1]
			check(close(centre(await draw(red.merged({"_RimLightingInvert": f(1), "_RimMask": slot, "_RimMaskChannel": f(channel)}), false, [how[0]])), base.lerp(Color.RED, share)), "a Poiyomi mask is read %s by its import, channel %d" % [how[2], channel])
		check(close(centre(await draw({"_AlphaMask": slot, "_AlphaMaskMode": f(2)}, true, [how[0]], null, Basis(), [], [], Basis(), 1.0, 0.0, lil)), base * float(how[1])), "a lilToon mask is read %s by its import" % how[2])

	# A locked shader reads a decal's alpha under the name it renamed it to, past the value the material saved.
	var black_decal := {"_DecalEnabled": f(1), "_DecalColor": {"color": [0.0, 0.0, 0.0, 1.0]}, "_DecalBlendAlpha_Locked": f(1)}
	var stale := {"properties": {"_DecalBlendAlpha": f(0)}, RenderState.RENAMED: {"_DecalBlendAlpha": "_DecalBlendAlpha_Locked"}}
	check(close(centre(await draw(black_decal, false, [], null, Basis(), [], [], Basis(), 1.0, 0.0, stale)), Color.BLACK), "a locked shader's renamed decal alpha draws the decal")
	check(close(centre(await draw(black_decal, false, [], null, Basis(), [], [], Basis(), 1.0, 0.0, {"properties": {"_DecalBlendAlpha": f(0)}})), base), "read as saved, its alpha of 0 leaves the base colour")

	# Poiyomi 6 and 7 save `_LightingType` in place of `_LightingMode`. Their ramp lighting, worked from their
	# calculateBasePassLighting: the light map runs from 0 facing away from the light to 1 facing it, the ramp is read at
	# it plus the offset, clamped, and the shadow strength mixes it from white.
	var ramp_image := Image.create(64, 1, false, Image.FORMAT_RGBA8)
	ramp_image.fill(Color.WHITE)
	ramp_image.fill_rect(Rect2i(0, 0, 32, 1), Color.BLACK)
	var ramps := [ImageTexture.create_from_image(ramp_image)]
	var legacy := {"_LightingMode": null, "_LightingType": f(1), "_ShadowStrength": f(0.5), "_LightingIndirectContribution": f(0)}
	var ramped := legacy.merged({"_ToonRamp": {"texture": {"texture": 0, "tiling": [1, 1], "offset": [0, 0]}}, "_ShadowOffset": f(-0.2)})
	var away := Basis(Vector3.UP, PI)
	check(close(centre(await draw(ramped, false, ramps)), base), "facing the light, the ramp's white leaves the base colour")
	check(close(centre(await draw(ramped, false, ramps, null, Basis(), [], [], Basis(), 0.5, 0.2)), base * 0.7), "a light of 0.5 under ambient light of 0.2 lights it 0.7, the ambient taken into the light")
	# A ramp of grey 0.5 is ramped at 0.75 and lights it 0.9375 as linear data, at 0.607 and 0.846 decoded from sRGB.
	var grey_ramp := Image.create(4, 1, false, Image.FORMAT_RGBA8)
	grey_ramp.fill(Color(0.5, 0.5, 0.5))
	var linear_ramp := ImageTexture.create_from_image(grey_ramp)
	var srgb_ramp := ImageTexture.create_from_image(grey_ramp)
	srgb_ramp.set_meta(RenderState.SRGB, true)
	var srgb_ramped := 1.0 - 0.5 * (1.0 - 0.5 ** 2.2)
	check(close(centre(await draw(ramped, false, [linear_ramp])), base * 0.9375) and close(centre(await draw(ramped, false, [srgb_ramp])), base * srgb_ramped * (2.0 - srgb_ramped)), "the ramp is decoded as its image was imported")
	check(close(centre(await draw(ramped, false, ramps, null, away)), base * 0.75), "facing away, half the ramp's first texel darkens it to three quarters, the ramp times the light")
	check(close(centre(await draw(ramped.merged({"_LightingType": f(0)}, true), false, ramps, null, away, [], [], Basis(), 1.0, 0.2)), base * 0.6), "lit from the indirect light, half way from an ambient light of 0.2 to the light")
	# Their rim leans the colour toward the rim's by its bias and brightens it, and emits the leaned colour by its strength.
	# Its width is the edge itself, widened by half the noise strength where no noise texture is bound: 0.8 here.
	var old_rim := legacy.merged({"_EnableRimLighting": f(1), "_RimLightColorBias": f(0), "_RimBrighten": f(0), "_RimStrength": f(0.2), "_RimWidth": f(0.75), "_RimSharpness": f(0.2), "_RimWidthNoiseStrength": f(0.1)})
	var grazing := Basis(Vector3.UP, deg_to_rad(80))
	check(close(centre(await draw(old_rim, false, [], null, Basis(), [], [], grazing)), base * 1.2), "at no bias, a grazing rim keeps the base colour and emits a fifth of it")
	check(close(centre(await draw(old_rim)), base), "facing the view it adds nothing")
	var leaned := old_rim.merged({"_RimLightColorBias": f(1), "_RimBrighten": f(0.5), "_RimStrength": f(0), "_RimLightColor": {"color": [0.5, 0.5, 0.5, 1.0]}}, true)
	var grey_rim := Color(0.5, 0.5, 0.5).srgb_to_linear()
	check(close(centre(await draw(leaned, false, [], null, Basis(), [], [], grazing)), grey_rim * 1.5), "at full bias it takes the rim's colour, brightened by half")
	var brightened := old_rim.merged({"_RimBrighten": f(0.25)}, true)
	check(close(centre(await draw(brightened, false, [], null, Basis(), [], [], grazing)), base * 1.25 * 1.2), "it emits the brightened colour, not the one before")
	# At 45 degrees the view term 0.707 sits inside the edge's band, 0.2 to 0.8: a black rim at full bias takes 6.4%.
	var band := old_rim.merged({"_RimLightColorBias": f(1), "_RimStrength": f(0), "_RimLightColor": {"color": [0.0, 0.0, 0.0, 1.0]}}, true)
	var t := (cos(PI / 4) - 0.2) / 0.6
	check(close(centre(await draw(band, false, [], null, Basis(), [], [], Basis(Vector3.UP, PI / 4))), base * (t * t * (3.0 - 2.0 * t))), "the unbound noise texture widens the edge to 0.8")
	# The normal map turns the quad's normal about 78° along its tangent, so the rim sees it nearly edge on.
	var bump := solid(Color(0.99, 0.5, 0.6))
	var bumped := red.merged({"_BumpMap": {"texture": {"texture": 0, "tiling": [1, 1], "offset": [0, 0]}}})
	check(close(centre(await draw(bumped, false, [bump])), Color.RED) and close(centre(await draw(bumped.merged({"_Is_NormalMapToRimLight": f(0)}), false, [bump])), base), "a rim light reads the normal map's normal by its strength")
	var grey := Color(0.5, 0.5, 0.5).srgb_to_linear().r
	var multiplied := await draw({"_EnableRim2Lighting": f(1), "_Rim2LightingInvert": f(1), "_RimPoi2BlendMode": f(2), "_Rim2BlendStrength": f(0.5), "_Rim2BaseColorMix": f(1), "_Rim2Brightness": f(2), "_Rim2Strength": f(0.5), "_Rim2LightColor": {"color": [0.5, 0.5, 0.5, 1.0]}})
	var c := Color(base.r * grey * 2, base.g * grey * 2, base.b * grey * 2)
	var mixed := base.lerp(Color(base.r * c.r, base.g * c.g, base.b * c.b), 0.5)
	check(close(centre(multiplied), Color(mixed.r + c.r * 0.5, mixed.g + c.g * 0.5, mixed.b + c.b * 0.5)), "the second rim light multiplies by its base-tinted colour at its blend alpha and glows by its emission")

	# Poiyomi's emissions, worked from its applyEmission: strength times mask times colour, added past the lit colour;
	# the replacing share first moves the lit colour toward the clamped emission by its greatest channel.
	check(close(centre(await draw({"_EnableEmission": f(1), "_EmissionStrength": f(0.25), "_EmissionColor": {"color": [1.0, 0.0, 0.0, 1.0]}})), plus(base, Color.RED, 0.25)), "an emission adds its colour at its strength")
	check(close(centre(await draw({"_EnableEmission": f(1), "_EmissionStrength": f(0.5), "_EmissionColor": {"color": [0.0, 0.0, 1.0, 1.0]}, "_EmissionReplace0": f(1)})), plus(base * 0.5, Color.BLUE, 0.75)), "a replacing emission of 0.5 halves the lit colour, adds its clamped colour by half and itself")
	check(close(centre(await draw({"_PPLightingMultiplier": f(0.5)})), base * 0.5) and close(centre(await draw({"_PPLightingMultiplier": f(0.5), "_PPLightingAddition": f(0.25)})), base * 0.75), "Poiyomi's light multiplier scales the capped light, then its addition adds to it")
	check(close(centre(await draw({"_PPLightingAddition": f(0.5)}, false, [], null, Basis(), [], [], Basis(), 0.4, 0.3)), base * (weighed + 0.5)), "with ambient light under the cap, the addition adds once")
	check(close(centre(await draw({"_LightingColorMode": f(2), "_PPLightingMultiplier": f(0.5)}, false, [], null, Basis(), [], [], Basis(), 0.2, 0.6)), base * 0.3), "a colour mode that takes the greater of light and ambient multiplies it once")
	check(close(centre(await draw({"_LightingMode": f(6), "_PPFinalColorMultiplier": f(0.5)}, false, [], null, Basis(), [], [], Basis(), 0.0, 0.4)), base * 0.2), "ambient light alone takes the final multiplier")
	var glowing := {"_EnableEmission": f(1), "_EmissionStrength": f(0.25), "_EmissionColor": {"color": [0.0, 0.0, 1.0, 1.0]}}
	var fluorescent := glowing.merged({"_EmissionStrength": f(1), "_EmissionFluorescence": f(0.5)}, true)
	check(close(centre(await draw(fluorescent)), plus(base, Color.BLUE, 0.5)), "full sun takes a fluorescent emission's whole share")
	check(close(centre(await draw(fluorescent, false, [], null, Basis(), [], [], Basis(), 0.25)), plus(base * 0.25, Color.BLUE, 0.5 + 0.5 * 0.75 * 0.5)), "and dim light part of it")
	check(close(centre(await draw(glowing.merged({"_PPFinalColorMultiplier": f(0.5)}), false, [], null, Basis(), [], [], Basis(), 0.4, 0.3)), plus(base * weighed * 0.5, Color.BLUE, 0.25)), "its final multiplier scales the lit colour, ambient light included, and not the emission")
	var posted := {"_PPBrightness": f(0.5), "_PPRGB": {"vector": [1.0, 0.5, 1.0, 1.0]}, "_PPLightness": f(0.125)}
	check(close(centre(await draw(glowing.merged(posted), false, [], null, Basis(), ["POSTPROCESS"])), Color(base.r * 0.5 + 0.125, base.g * 0.25 + 0.125, base.b * 0.5 + 0.375)) and close(centre(await draw(glowing.merged(posted))), plus(base, Color.BLUE, 0.25)), "its brightness, channel scales and lightness reach the lit colour where its post-processing is compiled in")
	check(close(centre(await draw({"_EnableEmission": f(1), "_EmissionStrength": f(0.5), "_EmissionColor": {"color": [1.0, 1.0, 1.0, 1.0]}, "_PPBrightness": f(-0.5)}, false, [], null, Basis(), ["POSTPROCESS"])), Color(0.5 - base.r * 0.5, 0.5 - base.g * 0.5, 0.5 - base.b * 0.5)), "a brightness below zero darkens what the material emits")
	outline_alone = true
	var lined := {"_EnableOutlines": f(1), "_LineWidth": f(0.001), "_OutlineCull": f(2), "_LineColor": {"color": [1.0, 1.0, 1.0, 1.0]}, "_OutlineTintMix": f(1), "_PPBrightness": f(0.5), "_PPLightness": f(0.125)}
	for lit: float in [1.0, 0.0]:
		var line := lined.merged({"_OutlineLit": f(lit)})
		check(close(centre(await draw(line, false, [], null, Basis(), ["POSTPROCESS"])), base), "an outline before 9.3 takes no post-processing")
		check(close(centre(await draw(line.merged({"_Anisotropy": f(0)}), false, [], null, Basis(), ["POSTPROCESS"])), plus(base * 0.5, Color.WHITE, 0.125)), "9.3's takes it as its base does, lit at %s" % lit)
	outline_alone = false
	check(close(centre(await draw({"_LightingMode": f(6), "_PPLightingMultiplier": f(0.5), "_PPLightingAddition": f(0.25)}, false, [], null, Basis(), [], [], Basis(), 0.4, 0.2)), base * (0.4 * 0.5 + 0.25 + 0.2 * 0.5 + 0.25)), "a Realistic record's ambient light takes both as its light does")
	check(close(centre(await draw({"_EnableEmission": f(1), "_EmissionStrength": f(2), "_EmissionColor": {"color": [1.0, 0.0, 0.0, 1.0]}, "_EmissionReplace0": f(1)})), Color.RED), "a replacing emission past one leaves none of the lit colour")
	check(close(centre(await draw({"_EnableEmission": f(1), "_EmissionStrength": f(0.25), "_EmissionColor": {"color": [1.0, 0.0, 0.0, 1.0]}, "_PPEmissionMultiplier": f(0.5)})), plus(base, Color.RED, 0.125)), "the post-processing multiplier scales what it emits")
	var half_blue := [solid(Color(0.0, 0.0, 1.0, 0.5))]
	check(close(centre(await draw({"_EnableEmission1": f(1), "_EmissionStrength1": f(1), "_EmissionMap1": {"texture": {"texture": 0, "tiling": [1, 1], "offset": [0, 0]}}}, false, half_blue)), plus(base, Color.BLUE, 0.5)), "the second slot's map colours it and its alpha scales its strength")
	var globally := {"_EnableEmission3": f(1), "_EmissionStrength3": f(0.5), "_EmissionMask3GlobalMask": f(7), "_GlobalMaskTexture1": {"texture": {"texture": 0, "tiling": [1, 1], "offset": [0, 0]}}}
	check(close(centre(await draw(globally, false, [solid(Color(0.25, 0.5, 0.75, 1.0))], null, Basis(), ["POI_GLOBALMASK_TEXTURES"])), plus(base, Color.WHITE, 0.375)), "the fourth slot without a mask of its own by global mask 7")
	var quarter := [solid(Color(0.25, 0.5, 0.75, 1.0))]
	var themed := {"_EnableEmission2": f(1), "_EmissionStrength2": f(0.5), "_EmissionColor2ThemeIndex": f(2), "_GlobalThemeColor1": {"color": [0.0, 1.0, 0.0, 1.0]}, "_EmissionMask2": {"texture": {"texture": 0, "tiling": [1, 1], "offset": [0, 0]}}, "_EmissionMask2Channel": f(2), "_EmissionMaskInvert2": f(1)}
	check(close(centre(await draw(themed, false, quarter)), plus(base, Color.GREEN, 0.125)), "the third slot in theme colour 1 by its mask's blue, inverted")

	# Poiyomi's decals, worked from its applyDecals: a slot without a texture is its colour over the whole UV square,
	# its alpha its colour's alpha times its mask channel, global mask, blend alpha and alpha intensity.
	var tint := Color(0.25, 0.5, 1.0)
	var decal := {"_DecalColor2": {"color": [0.25, 0.5, 1.0, 1.0]}, "_DecalBlendType2": f(2), "_DecalBlendAlpha2": f(0.5), "_DecalAlphaIntensity2": f(1.5)}
	check(close(centre(await draw(decal, false, [], null, Basis(), ["GEOM_TYPE_FROND"])), base.lerp(times(base, tint.srgb_to_linear()), 0.75)), "a multiplying decal without a texture at its blend alpha times its alpha intensity")
	var masks := [solid(Color(0.25, 0.5, 0.75, 1.0))]
	var global := decal.merged({"_Decal2GlobalMask": f(7), "_Decal2GlobalMaskBlendType": f(2), "_GlobalMaskTexture1": {"texture": {"texture": 0, "tiling": [1, 1], "offset": [0, 0]}}})
	check(close(centre(await draw(global, false, masks, null, Basis(), ["GEOM_TYPE_FROND", "POI_GLOBALMASK_TEXTURES"])), base.lerp(times(base, tint.srgb_to_linear()), 0.75 * 0.75)), "multiplied by global mask 7, the second mask texture's blue")
	check(close(centre(await draw(decal.merged({"_Decal2FaceMask": f(2)}), false, [], null, Basis(), ["GEOM_TYPE_FROND"])), base), "a decal on back faces only leaves the front")
	var hued := {"_DecalColor2": {"color": [0.25, 0.5, 1.0, 1.0]}, "_DecalHueShiftEnabled2": f(1), "_DecalHueShift2": f(0.1), "_Decal2HueAngleStrength": f(0.15), "_DecalHueShiftColorSpace2": f(1)}
	var turned_tint := tint.srgb_to_linear()
	turned_tint.h = fposmod(turned_tint.h + 0.25, 1.0)
	check(close(centre(await draw(hued, false, [], null, Basis(), ["GEOM_TYPE_FROND"])), turned_tint), "a decal's HSV hue shift of 0.1 turn, and 0.15 more facing the view")
	var set_tint := tint.srgb_to_linear()
	set_tint.h = 0.25
	check(close(centre(await draw(hued.merged({"_DecalHueShiftSelectOrShift2": f(0)}, true), false, [], null, Basis(), ["GEOM_TYPE_FROND"])), set_tint), "a decal's HSV hue set to 0.25 turn facing the view")
	check(close(centre(await draw(hued.merged({"_DecalHueShiftEnabled2": f(0)}, true), false, [], null, Basis(), ["GEOM_TYPE_FROND"])), tint.srgb_to_linear()), "a decal's hue shift left off leaves its colour")
	var by_facing := {"_DecalColor2": {"color": [0.25, 0.5, 1.0, 1.0]}, "_DecalHueShiftEnabled2": f(1), "_Decal2HueAngleStrength": f(0.5), "_DecalHueShiftColorSpace2": f(1)}
	var at_60 := tint.srgb_to_linear()
	at_60.h = fposmod(at_60.h + 0.25, 1.0)
	check(close(centre(await draw(by_facing, false, [], null, Basis(), ["GEOM_TYPE_FROND"], [], Basis(Vector3.UP, PI / 3))), at_60), "turned 60° from the view, half its angle strength turns the hue")
	var tilt := solid(Color(0.99, 0.5, 1.0))
	var nx := roundf(0.99 * 255.0) / 255.0 * 2.0 - 1.0
	var at_bump := tint.srgb_to_linear()
	at_bump.h = fposmod(at_bump.h + sqrt(1.0 - nx * nx), 1.0)
	var bumped_decal := by_facing.merged({"_Decal2HueAngleStrength": f(1), "_BumpMap": {"texture": {"texture": 0, "tiling": [1, 1], "offset": [0, 0]}}}, true)
	var got := centre(await draw(bumped_decal, false, [tilt], null, Basis(), ["GEOM_TYPE_FROND"]))
	check(absf(got.h - at_bump.h) < 0.02, "the facing is the normal map's normal's: hue %.4f, %.4f by the normal map's texel" % [got.h, at_bump.h])
	var reds := [solid(Color.RED)]
	var placed := {"_DecalTexture": {"texture": {"texture": 0, "tiling": [1, 1], "offset": [0, 0]}}, "_DecalPosition": {"vector": [0.25, 0.75, 0, 0]}, "_DecalScale": {"vector": [0.5, 0.5, 1, 0]}}
	var at := await draw(placed, false, reds, null, Basis(), ["GEOM_TYPE_BRANCH"])
	check(close(linear(at, 16, 16), Color.RED) and close(linear(at, 48, 16), base) and close(linear(at, 16, 48), base), "a textured decal at its position and scale in Unity's UVs, upward from the bottom, nothing outside it")
	var turned_decal := await draw(placed.merged({"_DecalPosition": {"vector": [0.5, 0.5, 0, 0]}, "_DecalScale": {"vector": [0.5, 0.1, 1, 0]}, "_DecalRotation": f(90)}, true), false, reds, null, Basis(), ["GEOM_TYPE_BRANCH"])
	check(close(linear(turned_decal, 32, 20), Color.RED) and close(linear(turned_decal, 20, 32), base), "turned a quarter, a wide decal stands tall")

	# Poiyomi's second matcap, worked from its blendMatcap: its colour times its intensity and the base colour by its
	# base colour share, multiplied in at its multiply share, then mixed at its mixed share.
	var grey_matcap := [solid(Color(0.5, 0.5, 0.5))]
	var second := {"_Matcap2": {"texture": {"texture": 0, "tiling": [1, 1], "offset": [0, 0]}}, "_Matcap2Intensity": f(0.8), "_Matcap2Multiply": f(0.5), "_Matcap2Mixed": f(0.25), "_Matcap2BaseColorMix": f(1)}
	var m := times(Color(grey * 0.8, grey * 0.8, grey * 0.8), base)
	var multiplied_base := times(base, Color(1, 1, 1).lerp(m, 0.5))
	check(close(centre(await draw(second, false, grey_matcap, null, Basis(), ["COLOR_GRADING_HDR_3D"])), multiplied_base.lerp(plus(multiplied_base, times(multiplied_base, m)), 0.25)), "the second matcap multiplies, then mixes")
	check(close(centre(await draw(second, false, grey_matcap)), base), "it draws only by its keyword")

	# Poiyomi's clear coat, worked from its poiClearCoat: the fallback cube texture seen in the mirrored view, times the
	# fresnel of its dielectric reflectance, lit by the light, added past the lit base.
	var f0 := 0.220916301
	var coat := {"_ClearCoatFallback": {"texture": {"cubemap": 0, "tiling": [1, 1], "offset": [0, 0]}}, "_ClearCoatStrength": f(0.5)}
	var aside := Basis(Vector3.UP, PI / 3)
	var blue := cube([Color.BLACK, Color.BLACK, Color.BLACK, Color.BLACK, Color(0, 0, 0.5), Color.BLACK])
	check(close(centre(await draw(coat, false, [], null, aside, ["POI_CLEARCOAT"], [blue])), plus(base, Color(0, 0, 0.5), f0 * 0.5)), "a surface facing the view reflects the cube's +Z face at its reflectance, by the coat's strength")
	# Turned an eighth about Y, the view mirrors to glTF's +X, Unity's -X.
	var sides := cube([Color(0, 0.5, 0), Color(0.5, 0, 0), Color.BLACK, Color.BLACK, Color.BLACK, Color.BLACK])
	var f90 := f0 + lerpf(f0, 1.0, 0.5) * 0.5
	var glancing := lerpf(f0, f90, pow(1.0 - cos(PI / 4), 5.0))
	check(close(centre(await draw(coat, false, [], null, aside, ["POI_CLEARCOAT"], [sides], Basis(Vector3.UP, PI / 4))), plus(base, Color(0.5, 0, 0), glancing * 0.5)), "turned toward +X it reflects Unity's -X face, its reflectance raised toward the fresnel's")
	var grey_cube := Color(0.21763764082, 0.21763764082, 0.21763764082)
	check(close(centre(await draw({}, false, [], null, aside, ["POI_CLEARCOAT"], [])), plus(base, grey_cube, f0)), "with no fallback cube bound the coat reflects an unassigned cube's grey")
	# Smoothness 0.5 is a BRDF roughness of 0.25: at the mirror direction GGX is 0.25 * 16 / PI and the fresnel F0.
	var shine := await draw({"_ClearCoatReflectionStrength": f(0), "_ClearCoatSmoothness": f(0.5), "_ClearCoatGSAAEnabled": f(0)}, false, [], null, Basis(), ["POI_CLEARCOAT"], [])
	var spec := 0.25 * 16.0 / PI * f0
	check(close(centre(shine), plus(base, Color(1, 1, 1), spec)), "a light behind the view adds its GGX highlight at the fresnel's reflectance: %s" % centre(shine))
	# Smoothness 0.8 makes that highlight about 11; Poiyomi masks it by the coat's strength before saturating it.
	var masked_shine := await draw({"_ClearCoatReflectionStrength": f(0), "_ClearCoatSmoothness": f(0.8), "_ClearCoatStrength": f(0.5), "_ClearCoatGSAAEnabled": f(0)}, false, [], null, Basis(), ["POI_CLEARCOAT"], [])
	check(close(centre(masked_shine), Color(1, 1, 1)), "a highlight past one is masked by the coat's strength, then saturated: %s" % centre(masked_shine))
	# Poiyomi's ambient occlusion maps darken the reflection and the highlight by the least of their channels, each weighed
	# by its strength.
	var shaded := [solid(Color(0.5, 0.25, 1, 1))]
	var ao := {"_LightingAOMaps": {"texture": {"texture": 0, "tiling": [1, 1], "offset": [0, 0]}}}
	var bright := cube([Color.BLACK, Color.BLACK, Color.BLACK, Color.BLACK, Color(0, 0, 2), Color.BLACK])
	var occluded := coat.merged(ao, true).merged({"_ClearCoatStrength": f(1)}, true)
	check(close(centre(await draw(occluded, false, shaded, null, aside, ["POI_CLEARCOAT"], [bright])), plus(base, Color(0, 0, 2), f0 * 0.5)), "the red channel at strength 1 halves the reflection")
	check(close(centre(await draw(occluded.merged({"_LightDataAOStrengthG": f(1)}, true), false, shaded, null, aside, ["POI_CLEARCOAT"], [bright])), plus(base, Color(0, 0, 2), f0 * 0.25)), "with the green channel weighed in, the darker channel sets it")
	var occluded_shine := await draw({"_ClearCoatReflectionStrength": f(0), "_ClearCoatSmoothness": f(0.5), "_ClearCoatGSAAEnabled": f(0)}.merged(ao), false, shaded, null, Basis(), ["POI_CLEARCOAT"], [])
	check(close(centre(occluded_shine), plus(base, Color(1, 1, 1), spec * 0.5)), "and halves the highlight: %s" % centre(occluded_shine))

	# Poiyomi's CubeMap, worked from its applyCubemap: the cube seen in the mirrored view times its brightness, blended into
	# the base colour by its mask and blend alpha, and added to the emission by its emission strength and mask.
	var cubed := {"_CubeMap": {"texture": {"cubemap": 0, "tiling": [1, 1], "offset": [0, 0]}}, "_CubeMapIntensity": f(0.5), "_CubeMapEmissionStrength": f(2)}
	var lit := plus(Color(0, 0, 0.25), Color(0, 0, 0.25), 2.0)
	check(close(centre(await draw(cubed, false, [], null, Basis(), ["_CUBEMAP"], [blue])), lit), "a surface facing the view replaces its colour by the cube's +Z face and glows by it")
	check(close(centre(await draw(cubed, false, [], null, Basis(), [], [blue])), base), "the cube draws only by its keyword")
	check(close(centre(await draw(cubed, false, [], null, Basis(), ["_CUBEMAP"], [sides], Basis(Vector3.UP, PI / 4))), Color(0.75, 0, 0)), "turned toward +X it shows Unity's -X face")
	var white := cube([Color(0.5, 0.5, 0.5), Color(0.5, 0.5, 0.5), Color(0.5, 0.5, 0.5), Color(0.5, 0.5, 0.5), Color(0.5, 0.5, 0.5), Color(0.5, 0.5, 0.5)])
	var half_blend := cubed.merged({"_CubeMapIntensity": f(1), "_CubeMapEmissionStrength": f(0), "_CubeMapBlendAmount": f(0.5)}, true)
	check(close(centre(await draw(half_blend.merged({"_CubemapBlendType": f(1)}, true), false, [], null, Basis(), ["_CUBEMAP"], [white])), base * 0.75), "multiplied, it darkens the base by its blend alpha")
	check(close(centre(await draw(half_blend.merged({"_CubemapBlendType": f(2)}, true), false, [], null, Basis(), ["_CUBEMAP"], [white])), plus(base, Color(0.5, 0.5, 0.5), 0.5)), "added, it brightens the base by its blend alpha")
	var faint := [solid(Color(0.25, 0.25, 0.25, 1))]
	var cube_mask := {"_CubeMapMask": {"texture": {"texture": 0, "tiling": [1, 1], "offset": [0, 0]}}}
	var gray := Color(0.5, 0.5, 0.5)
	check(close(centre(await draw(cubed.merged(cube_mask), false, faint, null, Basis(), ["_CUBEMAP"], [white])), plus(base.lerp(gray * 0.5, 0.25), gray * 0.5, 2.0 * 0.25)), "its mask weighs both the blend and the glow")
	check(close(centre(await draw(cubed.merged(cube_mask).merged({"_CubeMapMaskInvert": f(1)}), false, faint, null, Basis(), ["_CUBEMAP"], [white])), plus(base.lerp(gray * 0.5, 0.75), gray * 0.5, 2.0 * 0.75)), "inverted, the mask weighs them by its complement")
	# With no cube texture bound Poiyomi draws a constant grey at alpha one half.
	var constant := grey_cube * 0.5
	check(close(centre(await draw(cubed, false, [], null, Basis(), ["_CUBEMAP"], [])), plus(base.lerp(constant, 0.5), constant, 2.0 * 0.5)), "with no cube bound it blends Poiyomi's constant grey")

	var ball := SphereMesh.new()
	ball.radius = 0.25
	ball.height = 0.5
	var outlined := await draw({"_EnableOutlines": f(1), "_LineWidth": f(5), "_OutlineFixedSize": f(0), "_OutlineTintMix": f(1), "_LineColor": {"color": [0.5, 0.5, 0.5, 1.0]}}, false, [], ball)
	var line := Color(base.r * grey, base.g * grey, base.b * grey)
	# One pixel is 1/64 m: the ball's edge lies 16 pixels from the centre, its 5 cm outline's 19.2.
	check(close(centre(outlined), base) and close(linear(outlined, SIZE / 2 + 18, SIZE / 2), line) and close(linear(outlined, SIZE / 2, SIZE / 2 - 19), line) and close(linear(outlined, SIZE / 2 + 21, SIZE / 2), Color.BLACK), "the outline rings the surface its width out, in the base colour times the line colour")
	# The light shines toward -X: the ring's right side faces it and the ball's front faces across it.
	var side := await draw({"_LightingMode": f(6), "_EnableOutlines": f(1), "_LineWidth": f(5), "_OutlineFixedSize": f(0), "_OutlineTintMix": f(1), "_LineColor": {"color": [0.5, 0.5, 0.5, 1.0]}}, false, [], ball, Basis(Vector3.UP, PI / 2))
	check(close(linear(side, SIZE / 2 + 18, SIZE / 2), line) and close(linear(side, SIZE / 2 - 18, SIZE / 2), Color.BLACK) and close(linear(side, SIZE / 2 - 8, SIZE / 2), Color.BLACK), "a Realistic outline is lit by its back faces' own normals, dark on the side facing away")
	print("toon_render: %s" % ("ok" if failures == 0 else "FAILED"))
	quit(0 if failures == 0 else 1)
