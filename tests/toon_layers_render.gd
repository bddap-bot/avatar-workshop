extends "res://tests/toon_render.gd"

## Draws lilToon's second colour layer, alpha mask, normal map, matcaps, rim, rim shade, specular highlight and outline,
## and Poiyomi's metallic and specular layer, its third and fourth matcaps and the matcaps and rims that hide where the
## light does not reach, its glitter and its skin's scattering, against each shader's arithmetic worked here.


func texture(i: int) -> Dictionary:
	return {"texture": {"texture": i, "tiling": [1, 1], "offset": [0, 0]}}


func colour(c: Color, a := 1.0) -> Dictionary:
	var s := c.linear_to_srgb()
	return {"color": [s.r, s.g, s.b, a]}


## A normal map leaning `x` toward the tangent, as Unity decodes it.
func leaning(x: float) -> ImageTexture:
	return solid(Color(x * 0.5 + 0.5, 0.5, 1.0))


func single(x: float) -> float:
	return PackedFloat32Array([x])[0]


## The two numbers Poiyomi 9.3 hashes out of `seed`, rounded at each step as a shader rounds: a second hash magnifies the
## first one's last bits.
func hashed(seed: Vector2) -> Vector2:
	var p := single(fposmod(single(seed.x * single(0.1031)), 1.0))
	var q := single(fposmod(single(seed.y * single(0.1031)), 1.0))
	var k := single(33.33)
	var d := single(single(single(p * single(q + k)) + single(q * single(p + k))) + single(p * single(p + k)))
	p = single(p + d)
	q = single(q + d)
	return Vector2(fposmod(single(single(p + q) * p), 1.0), fposmod(single(single(p + p) * q), 1.0))


func lil_at(declared: Dictionary, textures: Array = [], light := Basis(), energy := 1.0, blended := false, turn := Basis(), extra := {}) -> Color:
	return centre(await draw(declared, blended, textures, null, light, [], [], turn, energy, 0.0, {"shader": "liltoon"}.merged(extra)))


func spares_a_varying(declared: Dictionary, keywords: Array, extra := {}) -> bool:
	var record := {"shader": "poiyomi", "keywords": keywords, "declared": declared, "blend": {"srcColor": "srcAlpha", "dstColor": "oneMinusSrcAlpha", "srcAlpha": "one", "dstAlpha": "one", "colorOp": "add", "alphaOp": "add"}}.merged(extra, true)
	var shader := Shader.new()
	shader.code = Toon.material(record, [], null, 0, false).shader.code + "varying float spare;\n"
	return not shader.get_shader_uniform_list().is_empty()


## A square of two triangles that each cross from tile (0, 0) on its left half into (1, 0) on its right.
func crossing() -> ArrayMesh:
	var tool := SurfaceTool.new()
	tool.begin(Mesh.PRIMITIVE_TRIANGLES)
	for corner: Vector2 in [Vector2(0, 0), Vector2(1, 1), Vector2(1, 0), Vector2(0, 0), Vector2(0, 1), Vector2(1, 1)]:
		tool.set_normal(Vector3.BACK)
		tool.set_uv(Vector2(corner.x * 2.0, 0.9 - corner.y * 0.8))
		tool.add_vertex(Vector3(corner.x * 2.0 - 1.0, corner.y * 2.0 - 1.0, 0.0))
	return tool.commit()


## A square whose tangent leans 0.8 on its normal.
func skewed() -> ArrayMesh:
	var tool := SurfaceTool.new()
	tool.begin(Mesh.PRIMITIVE_TRIANGLES)
	for corner: Vector2 in [Vector2(-1, -1), Vector2(1, 1), Vector2(1, -1), Vector2(-1, -1), Vector2(-1, 1), Vector2(1, 1)]:
		tool.set_normal(Vector3.BACK)
		tool.set_tangent(Plane(0.6, 0.0, 0.8, 1.0))
		tool.set_uv(corner)
		tool.add_vertex(Vector3(corner.x, corner.y, 0.0))
	return tool.commit()


## Two halves of a square side by side: on UV set `set_index`, the left lies in tile (0, 0) and the right in (1, 2).
func tiled(set_index: int) -> ArrayMesh:
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	var points := PackedVector3Array()
	var uvs := PackedVector2Array()
	for half in 2:
		for corner: Vector2 in [Vector2(0, 0), Vector2(1, 1), Vector2(1, 0), Vector2(0, 0), Vector2(0, 1), Vector2(1, 1)]:
			points.append(Vector3(corner.x - 1.0 + half, corner.y * 2.0 - 1.0, 0.0))
			var unity := Vector2(half, 2 * half) + Vector2(0.1, 0.1) + corner * 0.8
			uvs.append(Vector2(unity.x, 1.0 - unity.y))
	arrays[Mesh.ARRAY_VERTEX] = points
	var normals := PackedVector3Array()
	normals.resize(12)
	normals.fill(Vector3.BACK)
	arrays[Mesh.ARRAY_NORMAL] = normals
	if set_index < 2:
		arrays[Mesh.ARRAY_TEX_UV if set_index == 0 else Mesh.ARRAY_TEX_UV2] = uvs
	else:
		var custom := PackedFloat32Array()
		for uv in uvs:
			custom.append_array([uv.x, uv.y, 0, 0] if set_index == 2 else [0, 0, uv.x, uv.y])
		arrays[Mesh.ARRAY_CUSTOM0] = custom
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays, [], {}, Mesh.ARRAY_CUSTOM_RGBA_FLOAT << Mesh.ARRAY_FORMAT_CUSTOM0_SHIFT if set_index > 1 else 0)
	return mesh


func halves_drawn(declared: Dictionary, mesh: Mesh, extra := {}) -> Array:
	var image := await draw(declared, false, [], mesh, Basis(), [], [], Basis(), 1.0, 0.0, extra)
	var out := []
	for x in [SIZE / 4, SIZE * 3 / 4]:
		out.append(not close(linear(image, x, SIZE / 2), background))
	return out


func run() -> void:
	RenderState.set_clock(5.0)
	var base := Color(0.8, 0.4, 0.2).srgb_to_linear()
	var lil := {"shader": "liltoon"}
	var lilac := Color(0.4, 0.1, 0.5)
	var front := Basis()
	var side := Basis(Vector3.UP, PI / 2)
	var behind := Basis(Vector3.UP, PI)

	for shader: Array in [["poiyomi", "_EnableUDIMDiscardOptions"], ["liltoon", "_UDIMDiscardCompile"]]:
		var who := {"shader": shader[0]}
		for uv in 4:
			for mode in 2:
				var hidden := {shader[1]: f(1), "_UDIMDiscardMode": f(mode), "_UDIMDiscardUV": f(uv)}
				var called := "%s, UV set %d, mode %d" % [shader[0], uv, mode]
				check(await halves_drawn(hidden.merged({"_UDIMDiscardRow0_0": f(1), "_UDIMDiscardRow1_2": f(1)}), tiled(uv), who) == [false, true], "a discarded UV tile alone is not drawn: " + called)
				check(await halves_drawn(hidden.merged({"_UDIMDiscardRow2_1": f(1)}), tiled(uv), who) == [true, false], "nor is one in another row and column: " + called)
		var across := {shader[1]: f(1), "_UDIMDiscardRow0_0": f(1)}
		check(await halves_drawn(across.merged({"_UDIMDiscardMode": f(1)}), crossing(), who) == [false, true], "a triangle across tiles loses the pixels in the discarded one: " + shader[0])
		check(await halves_drawn(across, crossing(), who) == [false, false], "or all of it, where a corner of it lies there: " + shader[0])
		check(await halves_drawn({"_UDIMDiscardRow0_0": f(1)}, tiled(0), who) == [true, true], "with the discard off every tile is drawn: " + shader[0])

	var glow := {"_EnableEmission": f(1), "_EmissionStrength": f(0.5), "_EmissionColorThemeIndex": f(1), "_GlobalThemeColor0": colour(Color(0, 0.5, 0)), "_GlobalThemeHueSpeed0": f(1)}
	check(close(centre(await draw(glow)), plus(base, Color(0, 0.25, 0.5), 0.5)), "a theme colour turning once in twenty seconds is a quarter round after five, green towards blue")
	var themed_ball := {"_MatcapReplace": f(1), "_MatcapColor": colour(Color.WHITE), "_MatcapColorThemeIndex": f(1), "_GlobalThemeColor0": colour(Color(0, 0.5, 0)), "_GlobalThemeHueSpeed0": f(1)}
	check(close(centre(await draw(themed_ball, false, [], null, Basis(), ["POI_MATCAP0"])), Color(0, 0.25, 0.5)), "and so is a matcap's")

	var layer := {"_UseMain2ndTex": f(1), "_Color2nd": colour(lilac, 0.5)}
	check(close(centre(await draw(layer, false, [], null, front, [], [], Basis(), 0.5, 0.0, lil)), base.lerp(lilac, 0.5) * 0.5), "lilToon's second layer replaces the main colour by its alpha")
	check(close(centre(await draw(layer.merged({"_Main2ndTexBlendMode": f(3)}), false, [], null, front, [], [], Basis(), 1.0, 0.0, lil)), base.lerp(times(base, lilac), 0.5)), "and multiplies it in blend mode 3")
	check(close(centre(await draw(layer.merged({"_Main2ndEnableLighting": f(0)}), false, [], null, front, [], [], Basis(), 0.5, 0.0, lil)), (base * 0.5).lerp(lilac, 0.5)), "unlit, it shows its own colour over the lit one")

	var halves := Image.create(8, 8, false, Image.FORMAT_RGBA8)
	for x in 8:
		for y in 8:
			halves.set_pixel(x, y, Color(0, 0, 0) if x < 4 else Color(0, 0, 1))
	var two_sided := ImageTexture.create_from_image(halves)
	var whole := {"_UseMain2ndTex": f(1), "_Main2ndTex": texture(0)}
	var plain := await draw(whole, false, [two_sided], null, front, [], [], Basis(), 1.0, 0.0, lil)
	var turned_round := await draw(whole.merged({"_Main2ndTexAngle": f(PI)}), false, [two_sided], null, front, [], [], Basis(), 1.0, 0.0, lil)
	var arrays := QuadMesh.new().get_mesh_arrays()
	arrays[Mesh.ARRAY_TEX_UV2] = PackedVector2Array([Vector2.ONE * 0.25, Vector2.ONE * 0.25, Vector2.ONE * 0.25, Vector2.ONE * 0.25])
	var two_uvs := ArrayMesh.new()
	two_uvs.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	var elsewhere := await draw(whole.merged({"_Main2ndTex_UVMode": f(1)}), false, [two_sided], two_uvs, front, [], [], Basis(), 1.0, 0.0, lil)
	var left := SIZE / 4
	var right := SIZE * 3 / 4
	var middle := SIZE / 2
	check(close(linear(plain, left, middle), Color.BLACK) and close(linear(plain, right, middle), Color.BLUE), "its texture lies over the mesh's UVs")
	check(close(linear(turned_round, left, middle), Color.BLUE) and close(linear(turned_round, right, middle), Color.BLACK), "turned by its angle")
	check(close(linear(elsewhere, right, middle), Color.BLACK), "or over the second UV set")
	var stamp := {"_UseMain2ndTex": f(1), "_Color2nd": colour(lilac), "_Main2ndTexIsDecal": f(1), "_Main2ndTex": {"texture": {"texture": 0, "tiling": [4, 4], "offset": [-1.5, -1.5]}}}
	var white := [solid(Color.WHITE)]
	check(close(centre(await draw(stamp, false, white, null, front, [], [], Basis(), 1.0, 0.0, lil)), lilac), "a decal shows within its square")
	stamp._Main2ndTex.texture.offset = [0, 0]
	check(close(centre(await draw(stamp, false, white, null, front, [], [], Basis(), 1.0, 0.0, lil)), base), "and not outside it")
	check(close(centre(await draw(layer.merged({"_Main2ndTex_Cull": f(1)}), false, [], null, front, [], [], Basis(), 1.0, 0.0, lil)), base), "nor on a face it hides from")
	check(close(centre(await draw(layer.merged({"_Main2ndTexAlphaMode": f(2)}), true, [], null, front, [], [], Basis(), 1.0, 0.0, lil)), lilac * 0.5), "in alpha mode 2 it covers the surface and multiplies its alpha")

	var half := [solid(Color(0.5, 0.5, 0.5))]
	check(close(centre(await draw(layer.merged({"_Main2ndBlendMask": texture(0)}), false, half, null, front, [], [], Basis(), 1.0, 0.0, lil)), base.lerp(lilac, 0.25)), "its mask thins the second layer")
	var masked := {"_AlphaMask": texture(0), "_AlphaMaskMode": f(2)}
	check(close(centre(await draw(masked, true, half, null, front, [], [], Basis(), 1.0, 0.0, lil)), base * 0.5), "its alpha mask multiplies a blended surface's alpha")
	check(close(centre(await draw(masked.merged({"_AlphaMaskValue": f(0.5)}), true, half, null, front, [], [], Basis(), 1.0, 0.0, lil)), base), "after its scale and offset")
	check(close(centre(await draw(masked, false, half, null, front, [], [], Basis(), 1.0, 0.0, lil)), base), "an opaque surface reads no alpha mask")

	var quarter := await draw(whole.merged({"_Main2ndTexAngle": f(PI / 2)}), false, [two_sided], null, front, [], [], Basis(), 1.0, 0.0, lil)
	check(close(linear(quarter, middle, left), Color.BLACK) and close(linear(quarter, middle, right), Color.BLUE), "a quarter turn runs the right way")
	for turning: Array in [[0.1, 0.0], [0.0, PI / 5]]:
		var moved := await draw(whole.merged({"_Main2ndTex_ScrollRotate": {"vector": [turning[0], 0, 0, turning[1]]}}), false, [two_sided], null, front, [], [], Basis(), 1.0, 0.0, lil)
		check(close(linear(moved, left, middle), Color.BLUE) and close(linear(moved, right, middle), Color.BLACK), "it scrolls and turns with time: %s" % [turning])
	check(close(await lil_at(layer.merged({"_Main2ndTex_Cull": f(2)}), [], front, 1.0, false, behind, {"cull": "off"}), base), "hidden on back faces")
	check(close(await lil_at(layer.merged({"_Main2ndTexAlphaMode": f(1)}), [], front, 1.0, true), lilac * 0.5), "alpha mode 1 replaces the alpha")
	var quarter_alpha := layer.merged({"_Color": colour(base, 0.25)})
	check(close(await lil_at(quarter_alpha.merged({"_Main2ndTexAlphaMode": f(3)}), [], front, 1.0, true), lilac * 0.75), "alpha mode 3 adds")
	check(close(await lil_at(layer.merged({"_Color": colour(base, 0.5), "_Main2ndTexAlphaMode": f(2)}), [], front, 1.0, true), lilac * 0.25), "alpha mode 2 multiplies the surface's own alpha")
	check(close(await lil_at(layer.merged({"_Main2ndTexBlendMode": f(2)})), base.lerp(plus(plus(base, lilac), times(base, lilac), -1.0), 0.5)), "blend mode 2 screens")
	check(close(await lil_at(layer.merged({"_Main2ndEnableLighting": f(0), "_Main2ndTexBlendMode": f(3)}), [], front, 0.5), (base * 0.5).lerp(times(base * 0.5, lilac), 0.5)), "an unlit layer keeps its blend mode")
	check(close(await lil_at(masked.merged({"_AlphaMaskScale": f(0.5)}), half, front, 1.0, true), base * 0.25), "the alpha mask by its scale")
	var shifted := {"_UseMatCap": f(1), "_MatCapColor": colour(lilac), "_MatCapBlendMask": texture(0), "_MainTex": {"texture": {"texture": 1, "tiling": [1, 1], "offset": [0.5, 0]}}}
	var over_main := await draw(shifted, false, [two_sided, white[0]], null, front, [], [], Basis(), 1.0, 0.0, lil)
	check(close(linear(over_main, left, middle), plus(base, Color(0, 0, 0.5))) and close(linear(over_main, right, middle), base), "a mask lies over the main texture's tiling")

	# Leaning 0.8 toward the tangent leaves 0.6 of the normal along the view: a fresnel of 0.4.
	var bent := [leaning(0.8)]
	var bump := {"_UseBumpMap": f(1), "_BumpMap": texture(0)}
	var rim := {"_UseRim": f(1), "_RimColor": colour(lilac), "_RimBorder": f(0.2), "_RimBlur": f(0), "_RimFresnelPower": f(1)}
	check(close(centre(await draw(rim, false, bent, null, front, [], [], Basis(), 1.0, 0.0, lil)), base), "its rim leaves a surface that faces the view")
	check(close(centre(await draw(rim.merged(bump), false, bent, null, front, [], [], Basis(), 1.0, 0.0, lil)), plus(base, lilac)), "and adds its colour where the normal map turns the surface past its border")
	check(close(centre(await draw(rim.merged(bump).merged({"_RimBorder": f(0.5)}, true), false, bent, null, front, [], [], Basis(), 1.0, 0.0, lil)), base), "not short of it")
	check(close(centre(await draw(rim.merged(bump).merged({"_RimNormalStrength": f(0)}), false, bent, null, front, [], [], Basis(), 1.0, 0.0, lil)), base), "a rim that takes none of the normal map stays off")
	var m := Color(0.5, 0.5, 0.5).srgb_to_linear()
	var grey := solid(Color(0.5, 0.5, 0.5))
	check(close(centre(await draw(rim.merged(bump).merged({"_RimColorTex": texture(1)}), false, [bent[0], grey], null, front, [], [], Basis(), 1.0, 0.0, lil)), plus(base, times(lilac, m))), "tinted by its texture")
	check(close(centre(await draw(rim.merged(bump).merged({"_RimMainStrength": f(1)}), false, bent, null, front, [], [], Basis(), 1.0, 0.0, lil)), plus(base, times(lilac, base))), "and by the main colour")
	# Lit from behind, the bent normal's half lambert is 0.2: the lit side keeps 0.4 * 0.2 of the fresnel, the other 0.4 * 0.8.
	var sided := rim.merged(bump).merged({"_RimDirStrength": f(1), "_RimIndirColor": colour(Color(0, 0.5, 0)), "_RimIndirBorder": f(0.2), "_RimIndirBlur": f(0)})
	check(close(centre(await draw(sided, false, bent, null, behind, [], [], Basis(), 1.0, 0.0, lil)), plus(base, Color(0, 0.5, 0))), "away from the light it takes its indirect colour")
	check(close(centre(await draw(sided, false, bent, null, front, [], [], Basis(), 1.0, 0.0, lil)), plus(base, lilac)), "and toward it its own")
	var banded := {"_UseShadow": f(1), "_ShadowBlur": f(0)}
	var unlit := centre(await draw(banded, false, [], null, behind, [], [], Basis(), 1.0, 0.0, lil))
	check(unlit.r < base.r * 0.9, "lilToon's shadow darkens a surface lit from behind: %s" % unlit)
	check(close(centre(await draw(banded.merged(rim).merged(bump).merged({"_RimShadowMask": f(1)}), false, bent, null, behind, [], [], Basis(), 1.0, 0.0, lil)), centre(await draw(banded.merged(bump), false, bent, null, behind, [], [], Basis(), 1.0, 0.0, lil))), "a rim masked by shadow leaves it")
	check(close(centre(await draw(banded.merged(bump).merged({"_ShadowBorder": f(0.7)}), false, bent, null, side, [], [], Basis(), 1.0, 0.0, lil)), base), "the normal map turns a surface out of shadow")
	check(not close(centre(await draw(banded.merged(bump).merged({"_ShadowBorder": f(0.7), "_ShadowNormalStrength": f(0)}), false, bent, null, side, [], [], Basis(), 1.0, 0.0, lil)), base), "not where the shadow takes none of it")
	var both_faces := lil.merged({"cull": "off"})
	var round_about := Basis(Vector3.UP, PI)
	check(close(centre(await draw(banded, false, [], null, front, [], [], round_about, 1.0, 0.0, both_faces)), unlit), "a back face is lit by its own normal")
	check(close(centre(await draw(banded.merged({"_FlipNormal": f(1)}), false, [], null, front, [], [], round_about, 1.0, 0.0, both_faces)), base), "or by the one turned toward the view where the record asks")
	# A back face turned over leans to the side its front would, and up where its front would lean down; a mirrored mesh the reverse.
	var poi_ball := {"_BumpMap": texture(0), "_MatcapEnable": f(1), "_Matcap": texture(1), "_MatcapReplace": f(0), "_MatcapAdd": f(1)}
	var top_lit := Image.create(1, 2, false, Image.FORMAT_RGBA8)
	top_lit.set_pixel(0, 0, Color.BLUE)
	for lean: Array in [[leaning(0.8), leaning(-0.8), two_sided], [solid(Color(0.5, 0.9, 1.0)), solid(Color(0.5, 0.1, 1.0)), ImageTexture.create_from_image(top_lit)]]:
		var toward := centre(await draw(poi_ball, false, [lean[0], lean[2]], null, front, ["POI_MATCAP0"]))
		var away := centre(await draw(poi_ball, false, [lean[1], lean[2]], null, front, ["POI_MATCAP0"]))
		check(not close(toward, away), "Poiyomi's matcap follows the normal map")
		for cull in ["off", "front"]:
			check(close(centre(await draw(poi_ball, false, [lean[0], lean[2]], null, front, ["POI_MATCAP0"], [], round_about, 1.0, 0.0, {"cull": cull})), toward if lean[2] == two_sided else away), "and a back face turns it over, culling %s" % cull)
		for cull in ["back", "off"]:
			var mirrored := centre(await draw(poi_ball, false, [lean[0], lean[2]], null, front, ["POI_MATCAP0"], [], Basis.from_scale(Vector3(-1, 1, 1)), 1.0, 0.0, {"cull": cull}))
			check(close(mirrored, away if lean[2] == two_sided else toward), "a mirrored mesh mirrors its lean, culling %s" % cull)
	var lil_ball := {"_UseMatCap": f(1), "_MatCapTex": texture(1)}.merged(bump)
	var ball_lit := await lil_at(lil_ball, [leaning(0.8), two_sided])
	check(not close(ball_lit, base) and close(await lil_at(lil_ball.merged({"_FlipNormal": f(1)}), [leaning(0.8), two_sided], front, 1.0, false, round_about, {"cull": "off"}), ball_lit), "lilToon turns the map over where the record asks")
	check(close(await lil_at(lil_ball, [leaning(0.8), two_sided], front, 1.0, false, round_about, {"cull": "off"}), base), "and leaves it where it does not")
	# A tangent 0.8 along the normal leaves a bitangent 0.6 long: the map's lean of 0.8 up becomes 0.48 beside 0.6, a fresnel of 0.22.
	var up := [solid(Color(0.5, 0.9, 1.0))]
	var low_rim := rim.merged(bump).merged({"_RimBorder": f(0.3)}, true)
	check(close(centre(await draw(low_rim, false, up, null, front, [], [], Basis(), 1.0, 0.0, lil)), plus(base, lilac)) and close(centre(await draw(low_rim, false, up, skewed(), front, [], [], Basis(), 1.0, 0.0, lil)), base), "a tangent that leans on the normal shortens the bitangent")
	var shade := {"_UseRimShade": f(1), "_RimShadeColor": colour(lilac), "_RimShadeBorder": f(0.2), "_RimShadeBlur": f(0)}
	check(close(centre(await draw(shade.merged(bump), false, bent, null, front, [], [], Basis(), 1.0, 0.0, lil)), times(base, lilac)), "its rim shade multiplies by its colour there")
	check(close(centre(await draw(shade, false, bent, null, front, [], [], Basis(), 1.0, 0.0, lil)), base), "and nowhere else")

	var rb := rim.merged(bump)
	check(close(await lil_at(rb.merged({"_RimFresnelPower": f(2)}, true), bent), base), "the rim by its fresnel power")
	check(close(await lil_at(rb.merged({"_RimBlendMode": f(3)}), bent), times(base, lilac)), "it multiplies in blend mode 3")
	check(close(await lil_at(rb.merged({"_RimColor": colour(lilac, 0.5)}, true), bent), plus(base, lilac, 0.5)), "by its colour's alpha")
	check(close(await lil_at(rb, bent, front, 0.5), plus(base, lilac) * 0.5) and close(await lil_at(rb.merged({"_RimEnableLighting": f(0)}), bent, front, 0.5), plus(base * 0.5, lilac)), "lit by its share")
	var dim := Color(0.1, 0.1, 0.2)
	var faded := rb.merged({"_Color": colour(base, 0.5), "_RimColor": colour(dim)}, true)
	check(close(await lil_at(faded, bent, front, 1.0, true), plus(base, dim) * 0.5) and close(await lil_at(faded.merged({"_RimApplyTransparency": f(0)}), bent, front, 1.0, true), plus(base * 0.5, dim)), "fading with the surface where asked")
	check(close(await lil_at(rb, bent, front, 1.0, false, behind, {"cull": "off"}), base) and close(await lil_at(rb.merged({"_RimBackfaceMask": f(0)}), bent, front, 1.0, false, behind, {"cull": "off"}), plus(base, lilac)), "hidden on back faces unless told")
	check(close(await lil_at(rb.merged({"_RimBorder": f(0.5), "_RimBlur": f(0.4)}, true), bent), plus(base, lilac, 0.25)), "over its blur")
	check(close(await lil_at(rb.merged({"_RimDirStrength": f(1), "_RimDirRange": f(1), "_RimIndirBlur": f(0)}), bent, behind), plus(base, lilac)), "its direct range reaches round")
	check(close(await lil_at(sided.merged({"_RimIndirRange": f(1)}), bent, front), plus(plus(base, lilac), Color(0, 0.5, 0))), "as its indirect range does")
	check(close(await lil_at(rb.merged({"_BumpScale": f(0.25)}), bent), base), "the normal map by its scale")
	var twice := banded.merged(bump).merged({"_ShadowBorder": f(1), "_Shadow2ndBorder": f(0.7), "_Shadow2ndBlur": f(0), "_Shadow2ndColor": colour(Color.BLACK)})
	check((await lil_at(twice, bent, side)).r > 0.1 and (await lil_at(twice.merged({"_Shadow2ndNormalStrength": f(0)}), bent, side)).r < 0.02, "the second shadow takes its own share of the normal map")
	var sb := shade.merged(bump)
	var half_shaded := base.lerp(times(base, lilac), 0.5)
	check(close(await lil_at(sb.merged({"_RimShadeMask": texture(1)}), [bent[0], half[0]]), half_shaded), "the rim shade by its mask")
	check(close(await lil_at(sb.merged({"_RimShadeColor": colour(lilac, 0.5)}, true), bent), half_shaded), "by its alpha")
	for off: Dictionary in [{"_RimShadeFresnelPower": f(2)}, {"_RimShadeNormalStrength": f(0)}]:
		check(close(await lil_at(sb.merged(off), bent), base), "and not under %s" % off)

	var ball := [leaning(0.8), two_sided, leaning(-0.8)]
	var matcap := {"_UseMatCap": f(1), "_MatCapTex": texture(1), "_MatCapColor": colour(Color(1, 1, 0.5)), "_MatCapBlend": f(0.5)}
	check(close(centre(await draw(matcap.merged(bump), false, ball, null, front, [], [], Basis(), 1.0, 0.0, lil)), plus(base, Color(0, 0, 0.5), 0.5)), "its matcap adds the ball's right side to a surface leaning right, by its colour and blend")
	check(close(centre(await draw(matcap.merged(bump).merged({"_BumpMap": texture(2)}, true), false, ball, null, front, [], [], Basis(), 1.0, 0.0, lil)), base), "and its dark left side to one leaning left")
	var over := {"_UseMatCap": f(1), "_MatCapColor": colour(lilac)}
	check(close(centre(await draw(over.merged({"_MatCapBlendMask": texture(0)}), false, [grey], null, front, [], [], Basis(), 1.0, 0.0, lil)), plus(base, lilac, 0.5)), "by its mask's colour")
	check(close(centre(await draw(over, false, [], null, front, [], [], Basis(), 0.5, 0.0, lil)), plus(base, lilac) * 0.5) and close(centre(await draw(over.merged({"_MatCapEnableLighting": f(0)}), false, [], null, front, [], [], Basis(), 0.5, 0.0, lil)), plus(base * 0.5, lilac)), "lit by the light by its share")
	check(close(centre(await draw(over.merged(banded).merged({"_MatCapShadowMask": f(1)}), false, [], null, behind, [], [], Basis(), 1.0, 0.0, lil)), unlit), "and hidden by shadow by its share")
	var second := {"_UseMatCap2nd": f(1), "_MatCap2ndColor": colour(lilac), "_MatCap2ndBlendMode": f(3)}
	check(close(centre(await draw(second, false, [], null, front, [], [], Basis(), 1.0, 0.0, lil)), times(base, lilac)), "its second matcap multiplies in blend mode 3")

	var shine := {"_UseReflection": f(1), "_ReflectionColor": colour(lilac), "_Smoothness": f(0.5)}
	check(close(centre(await draw(shine, false, [], null, front, [], [], Basis(), 0.5, 0.0, lil)), plus(base, lilac) * 0.5), "its toon highlight adds its colour, lit, where the light mirrors into the view")
	check(close(centre(await draw(shine, false, [], null, side, [], [], Basis(), 0.5, 0.0, lil)), base * 0.5), "and nothing where it does not")
	check(close(centre(await draw(shine.merged({"_ApplySpecular": f(0), "_Metallic": f(0.5)}), false, [], null, front, [], [], Basis(), 1.0, 0.0, lil)), base * 0.5), "a metallic surface loses that share of its colour")

	check(close(centre(await draw({"_UseReflection": f(1), "_ApplySpecular": f(0), "_Metallic": f(1), "_MetallicGlossMap": texture(0)}, false, half, null, front, [], [], Basis(), 1.0, 0.0, lil)), base * 0.5), "by its map")
	# Light, view and normal agree, so the GGX term gives 1 / (4 r^2) at the squared roughness r, times the reflectance 0.04.
	var gloss := shine.merged({"_SpecularToon": f(0)})
	check(close(centre(await draw(gloss, false, [], null, front, [], [], Basis(), 1.0, 0.0, lil)), plus(base, lilac, 0.04 / (4.0 * pow(0.5, 4)))), "its other highlight is a GGX term")
	check(close(centre(await draw(gloss.merged({"_Smoothness": f(1), "_SmoothnessTex": texture(0)}, true), false, half, null, front, [], [], Basis(), 1.0, 0.0, lil)), plus(base, lilac, 0.04 / (4.0 * pow(0.5, 4)))), "whose smoothness its map scales")

	var upper := Image.create(8, 8, false, Image.FORMAT_RGBA8)
	upper.fill(Color.BLACK)
	upper.fill_rect(Rect2i(0, 0, 8, 4), Color.BLUE)
	var mb := matcap.merged(bump)
	var shown := plus(base, Color(0, 0, 0.5), 0.5)
	check(close(await lil_at(mb, [solid(Color(0.5, 0.9, 1)), ImageTexture.create_from_image(upper)]), shown), "a surface leaning up reads the ball's top")
	check(close(await lil_at(mb.merged({"_MatCapTex": {"texture": {"texture": 1, "tiling": [1, 1], "offset": [-1.5, 0]}}}, true), ball), base), "at its offset")
	check(close(await lil_at(mb.merged({"_BumpMap": texture(2), "_MatCapNormalStrength": f(0), "_MatCapTex": {"texture": {"texture": 1, "tiling": [1, 1], "offset": [0.5, 0]}}}, true), ball), shown), "by the mesh's normal where it takes no normal map")
	var mipped := two_sided.get_image()
	mipped.generate_mipmaps()
	check(close(await lil_at(mb.merged({"_MatCapLod": f(3)}), [ball[0], ImageTexture.create_from_image(mipped)]), plus(base, Color(0, 0, m.b * 0.5), 0.5)), "at its mip level")
	check(close(await lil_at(over.merged({"_MatCapMainStrength": f(1)})), plus(base, times(lilac, base))), "by the main colour")
	check(close(await lil_at(over.merged({"_MatCapBlendMask": texture(0)}), [solid(Color.BLUE)]), plus(base, Color(0, 0, 0.5))), "its mask weighs each channel")
	check(close(await lil_at(over.merged({"_MatCapBackfaceMask": f(1)}), [], front, 1.0, false, behind, {"cull": "off"}), base), "hidden on back faces")
	check(close(await lil_at(second.merged({"_MatCap2ndTex": texture(0)}), [grey]), times(base, times(lilac, m))), "the second reads its texture")
	check(close(await lil_at(second.merged({"_MatCap2ndBlendMask": texture(0)}), [grey]), base.lerp(times(base, lilac), 0.5)), "and its mask")
	check(close(await lil_at(shine.merged({"_ReflectionColorTex": texture(0)}), [grey]), plus(base, times(lilac, m))), "the highlight by its colour texture")
	check(close(await lil_at(shine.merged({"_ReflectionBlendMode": f(3)})), times(base, lilac)), "in its blend mode")
	check(close(await lil_at(shine.merged(bump).merged({"_SpecularNormalStrength": f(0)}), bent), plus(base, lilac)), "by its share of the normal map")
	check(close(await lil_at(shine.merged(bump).merged({"_SpecularBorder": f(0.1)}), bent), plus(base, lilac)), "past its border")
	check(close(await lil_at(gloss.merged({"_Metallic": f(0.5)})), plus(base * 0.5, times(lilac, Color(0.04, 0.04, 0.04).lerp(base, 0.5)), 4.0)), "a metal's highlight takes its colour")
	for unfaded: Dictionary in [over.merged({"_MatCapColor": colour(dim), "_MatCapApplyTransparency": f(0)}, true), shine.merged({"_ReflectionColor": colour(dim), "_ReflectionApplyTransparency": f(0)}, true)]:
		check(close(await lil_at(unfaded.merged({"_Color": colour(base, 0.5)}), [], front, 1.0, true), plus(base * 0.5, dim)), "a layer that does not fade shows past the alpha")

	var sphere := SphereMesh.new()
	sphere.radius = 0.25
	sphere.height = 0.5
	# One pixel is 1/64 m: the ball's edge lies 16 pixels from the centre, its 5 cm outline's 19.2.
	var line := {"_OutlineWidth": f(5), "_OutlineFixWidth": f(0), "_OutlineColor": colour(lilac)}
	var named := lil.merged({"shaderName": "Hidden/lilToonOutline"})
	var outlined := await draw(line, false, [], sphere, front, [], [], Basis(), 0.5, 0.0, named)
	check(close(centre(outlined), base * 0.5) and close(linear(outlined, SIZE / 2 + 18, SIZE / 2), lilac * 0.5) and close(linear(outlined, SIZE / 2 + 21, SIZE / 2), Color.BLACK), "its outline rings the surface its width out, in its own lit colour: %s" % linear(outlined, SIZE / 2 + 18, SIZE / 2))
	var ring := SIZE / 2 + 18
	check(close(linear(await draw(line.merged({"_OutlineTex": texture(0)}), false, [grey], sphere, front, [], [], Basis(), 1.0, 0.0, named), ring, SIZE / 2), times(lilac, m)), "tinted by its texture")
	check(close(linear(await draw(line.merged({"_OutlineWidthMask": texture(0)}), false, [solid(Color.BLACK)], sphere, front, [], [], Basis(), 1.0, 0.0, named), ring, SIZE / 2), Color.BLACK), "as wide as its mask lets it")
	check(close(linear(await draw(line.merged({"_OutlineLitColor": colour(Color(0, 0.5, 0)), "_OutlineLitScale": f(0), "_OutlineLitOffset": f(1)}), false, [], sphere, side, [], [], Basis(), 1.0, 0.0, named), ring, SIZE / 2), Color(0, 0.5, 0)), "and in its lit colour where that shows")
	check(close(linear(await draw(line, false, [], sphere, front, [], [], Basis(), 0.5, 0.0, lil), SIZE / 2 + 18, SIZE / 2), Color.BLACK), "a lilToon shader without an outline pass draws none")

	var green := {"_OutlineLitColor": colour(Color(0, 0.5, 0))}
	var split := await draw(line.merged(green).merged({"_OutlineLitScale": f(1000), "_OutlineLitOffset": f(-500)}), false, [], sphere, side, [], [], Basis(), 1.0, 0.0, named)
	check(close(linear(split, ring, middle), Color(0, 0.5, 0)) and close(linear(split, middle - 19, middle), lilac), "the outline is lit on the light's side")
	check(close(linear(await draw(line.merged({"_OutlineTex": texture(0), "_OutlineLitColor": colour(Color.WHITE), "_OutlineLitScale": f(0), "_OutlineLitOffset": f(1), "_OutlineLitApplyTex": f(1)}), false, [grey], sphere, side, [], [], Basis(), 1.0, 0.0, named), ring, middle), m), "its lit colour tints its texture")
	check(close(linear(await draw(line.merged({"_OutlineEnableLighting": f(0)}), false, [], sphere, front, [], [], Basis(), 0.5, 0.0, named), ring, middle), lilac), "unlit where asked")
	check(close(linear(await draw(line.merged({"_OutlineColor": colour(lilac, 0.5)}, true), true, [], sphere, front, [], [], Basis(), 1.0, 0.0, named), ring, middle), lilac * 0.25), "a blended line multiplies by its alpha twice")

	# Poiyomi's metallic and specular layer, worked from its MochieBRDF. Light, view and normal agree, so its GGX gives
	# 1 / (4 r^2) at the squared roughness r, times the reflectance: the base colour of a metal.
	var metal := {"_MochieMetallicMultiplier": f(1), "_MochieRoughnessMultiplier": f(0.2), "_MochieReflectionStrength": f(0)}
	var highlight := 1.0 / (4.0 * pow(0.8, 4))
	var polished := await draw(metal, false, [], null, front, ["MOCHIE_PBR"])
	check(close(centre(polished), base * (1.0 + highlight)), "Poiyomi's highlight adds the metal's own colour by its GGX: %s" % centre(polished))
	check(close(centre(await draw(metal, false, [], null, front, ["MOCHIE_PBR"], [], Basis(), 0.5)), base * (1.0 + highlight) * 0.5), "lit by the light")
	check(close(centre(await draw(metal, false, [], null, behind, ["MOCHIE_PBR"])), base), "none from behind")
	check(close(centre(await draw(metal)), base), "nor without its keyword")
	var mirror := {"_MochieMetallicMultiplier": f(1), "_MochieSpecularStrength": f(0), "_MochieReflCube": {"texture": {"cubemap": 0, "tiling": [1, 1], "offset": [0, 0]}}}
	var blue := cube([Color.BLACK, Color.BLACK, Color.BLACK, Color.BLACK, Color(1, 0.5, 0.5), Color.BLACK])
	check(close(centre(await draw(mirror, false, [], null, front, ["MOCHIE_PBR"], [blue])), times(base, Color(1, 0.5, 0.5))), "a mirror of metal shows its fallback cube in its own colour, and no lit colour")
	check(close(centre(await draw(mirror, false, [], null, front, ["MOCHIE_PBR"], [blue], Basis(), 0.5)), times(base, Color(1, 0.5, 0.5)) * 0.5), "lit by the light")
	var unbound := mirror.merged({"_MochieReflCube": {"texture": {"tiling": [1, 1], "offset": [0, 0]}}}, true)
	var grey_cube := Color(0.21763764082, 0.21763764082, 0.21763764082)
	check(close(centre(await draw(unbound, false, [], null, front, ["MOCHIE_PBR"])), times(base, grey_cube)), "with no fallback cube bound it mirrors an unassigned cube's grey")
	# Poiyomi 9.0's and 9.1's fresnel, seen 80 degrees aside on a smooth dielectric: from 0.04 to white.
	var dielectric := unbound.merged({"_MochieMetallicMultiplier": f(0), "_RefSpecFresnel": f(1)}, true)
	var aside := Basis(Vector3.UP, deg_to_rad(80))
	check(close(centre(await draw(dielectric, false, [], null, front, ["MOCHIE_PBR"], [], aside)), plus(base * 0.96, grey_cube, lerpf(0.04, 1.0, pow(1.0 - cos(deg_to_rad(80)), 5.0)))), "its 9.0 fresnel rises to white on a smooth surface")
	check(close(centre(await draw(dielectric.merged({"_RefSpecFresnel": f(0)}, true), false, [], null, front, ["MOCHIE_PBR"], [], aside)), plus(base * 0.96, grey_cube, 1.0)), "and at no share reflects the cube whole")
	var half_smooth := dielectric.merged({"_MochieRoughnessMultiplier": f(0.5), "_MochieGSAAEnabled": f(0), "_RefSpecFresnelBack": f(0)}, true)
	check(close(centre(await draw(half_smooth, false, [], null, front, ["MOCHIE_PBR"], [], aside)), plus(base * 0.96, grey_cube, lerpf(0.04, 0.54, pow(1.0 - cos(deg_to_rad(80)), 5.0)) / (1.0 + pow(0.5, 4)))), "on a rougher one to its smoothness")
	check(close(centre(await draw(half_smooth, false, [], null, front, ["MOCHIE_PBR"], [], Basis(Vector3.UP, deg_to_rad(100)), 1.0, 0.0, {"cull": "off"})), plus(base * 0.96, grey_cube, 1.0 / (1.0 + pow(0.5, 4)))), "and a back face by its own share")

	var realistic := {"_LightingMode": f(6)}
	check(close(centre(await draw(mirror.merged(realistic), false, [], null, front, ["MOCHIE_PBR"], [blue])), times(base, Color(1, 0.5, 0.5))) and close(centre(await draw(mirror.merged(realistic), false, [], null, behind, ["MOCHIE_PBR"], [blue])), Color.BLACK), "as the surface's own shading leaves it")
	var toned := {"_LightingMode": f(1), "_ShadowColor": colour(Color(0.5, 0.5, 0.5)), "_ShadowStrength": f(1)}
	check(close(centre(await draw(mirror.merged(toned), false, [], null, behind, ["MOCHIE_PBR"], [blue])), times(base, Color(1, 0.5, 0.5)) * 0.5), "in a shadow's colour")
	# Its packed maps: metallic, smoothness, reflection and highlight in the channels the record names.
	var packed := {"_MochieMetallicMaps": texture(0), "_MochieRoughnessMultiplier": f(0.5)}
	check(close(centre(await draw(metal.merged(packed, true), false, [solid(Color(1, 0.4, 1, 1))], null, front, ["MOCHIE_PBR"])), base * (1.0 + highlight)), "its smoothness map scales it")
	check(close(centre(await draw(metal.merged(packed, true).merged({"_MochieMetallicMultiplier": f(0), "_MochieMetallicMapInvert": f(1)}, true), false, [solid(Color(1, 0.4, 1, 1))], null, front, ["MOCHIE_PBR"])), base * (1.0 + highlight)), "and an inverted metallic map turns none into all")
	check(close(centre(await draw(metal.merged({"_MochieRoughnessMultiplier": f(0), "_Specular2ndLayer": f(1), "_MochieRoughnessMultiplier2": f(0.2), "_MochieSpecularStrength2": f(1)}, true), false, [], null, front, ["MOCHIE_PBR"])), base * (1.0 + highlight)), "the brighter of its two highlights shows")

	var pbr := ["MOCHIE_PBR"]
	var seen := times(base, Color(1, 0.5, 0.5))
	check(close(centre(await draw(metal.merged({"_MochieSpecularTint": colour(lilac)}), false, [], null, front, pbr)), plus(base, times(base, lilac), highlight)), "the highlight by its tint")
	check(close(centre(await draw(metal, false, [], null, Basis(Vector3.UP, PI / 3), pbr)), base * 1.125), "and by the light's angle")
	check(close(centre(await draw(mirror.merged({"_MochieReflectionTint": colour(lilac)}), false, [], null, front, pbr, [blue])), times(seen, lilac)), "the reflection by its tint")
	check(close(centre(await draw(mirror.merged({"_MochieMetallicMaps": texture(0)}), false, [solid(Color(1, 1, 0.5, 1))], null, front, pbr, [blue])), plus(base * 0.5, seen, 0.5)), "by its own channel")
	check(close(centre(await draw(mirror.merged({"_MochieLitFallback": f(0)}), false, [], null, front, pbr, [blue], Basis(), 0.5)), seen), "unlit where asked")
	check(close(centre(await draw(mirror.merged({"_MochieRoughnessMultiplier": f(0)}), false, [], null, front, pbr, [blue])), seen * 0.5), "halved on a rough surface")

	for slot: Array in [["_Matcap3", "POI_MATCAP2"], ["_Matcap4", "POI_MATCAP3"]]:
		var p: String = slot[0]
		var added := {p: texture(0), p + "Add": f(0.5)}
		check(close(centre(await draw(added, false, [grey], null, front, [slot[1]])), plus(base, m, 0.5)), "Poiyomi's %s adds by its share" % p)
		check(close(centre(await draw(added, false, [grey])), base), "only by its keyword")
	# Poiyomi's HSV hue shift turns red a third of the way round to green.
	var turned := {"_Matcap3Color": colour(Color(0.5, 0, 0)), "_Matcap3Replace": f(1), "_Matcap3HueShiftEnabled": f(1), "_Matcap3HueShift": f(1.0 / 3.0), "_Matcap3HueShiftColorSpace": f(1)}
	check(close(centre(await draw(turned, false, [], null, front, ["POI_MATCAP2"])), Color(0, 0.5, 0)), "a matcap's hue shift turns its colour")

	# Flat's forced light map is a smoothstep from 0.4 to 0.6 of the half lambert: 1 facing the light, 0.5 across it.
	var hidden := {"_MatcapReplace": f(1), "_MatcapColor": colour(lilac), "_MatcapLightMask": f(1)}
	check(close(centre(await draw(hidden, false, [], null, front, ["POI_MATCAP0"])), lilac), "a matcap that hides in shadow shows whole facing the light")
	check(close(centre(await draw(hidden, false, [], null, side, ["POI_MATCAP0"])), base.lerp(lilac, 0.5)), "half across it")
	check(close(centre(await draw(hidden, false, [], null, behind, ["POI_MATCAP0"])), base), "and not at all from behind")
	check(close(centre(await draw(hidden.merged({"_MatcapLightMask": f(0.5)}, true), false, [], null, behind, ["POI_MATCAP0"])), base.lerp(lilac, 0.5)), "by its share")
	check(close(centre(await draw(hidden.merged({"_ForceFlatRampedLightmap": f(0)}), false, [], null, behind, ["POI_MATCAP0"])), lilac), "Flat without its forced light map is lit throughout")
	var skin := hidden.merged({"_LightingMode": f(3)})
	check(close(centre(await draw(skin, false, [], null, Basis(Vector3.UP, PI / 3), ["POI_MATCAP0"])), base.lerp(lilac, 0.5)), "Skin's light map is the lambert term")
	var veiled := {"_AlphaMask": texture(0)}
	check(close(centre(await draw(veiled, true, half)), base * 0.5), "Poiyomi's alpha mask multiplies a blended surface's alpha")
	check(close(centre(await draw(veiled.merged({"_AlphaMaskInvert": f(1), "_AlphaMaskValue": f(0.25)}), true, half)), base * 0.75), "less its offset, inverted")
	check(close(centre(await draw(veiled.merged({"_MainAlphaMaskMode": f(4), "_AlphaMaskBlendStrength": f(0.5)}), true, half)), base * 0.75), "and subtracts by its strength in blend mode 4")
	check(close(centre(await draw(veiled.merged({"_MainAlphaMaskMode": f(0)}), true, half)), base), "switched off, it leaves the alpha")
	check(close(centre(await draw(veiled, false, half)), base), "as an opaque surface does")
	var one_over := {"blend": {"srcColor": "one", "dstColor": "oneMinusSrcAlpha", "srcAlpha": "one", "dstAlpha": "one", "colorOp": "add", "alphaOp": "max"}}
	var premultiplied := veiled.merged({"_AlphaPremultiply": f(1), "_MatcapReplace": f(0), "_MatcapAdd": f(1), "_MatcapColor": colour(lilac), "_MatcapLightMask": f(1)})
	check(close(centre(await draw(premultiplied, false, half, null, front, ["POI_MATCAP0"], [], Basis(), 1.0, 0.0, one_over)), plus(base, lilac) * 0.5), "its premultiplied blend takes the layered colour by its alpha")
	check(close(centre(await draw(premultiplied, false, half, null, behind, ["POI_MATCAP0"], [], Basis(), 1.0, 0.0, one_over)), base * 0.5), "with a layer that hides in shadow")

	var emitting := veiled.merged({"_AlphaPremultiply": f(1), "_EmissionStrength": f(0.5), "_EmissionBaseColorAsMap": f(1)})
	check(close(centre(await draw(emitting, false, half, null, front, ["_EMISSION"], [], Basis(), 1.0, 0.0, one_over)), base * 0.75), "it emits from the premultiplied colour")
	check(close(centre(await draw(emitting.merged({"_Anisotropy": f(0)}), false, half, null, front, ["_EMISSION"], [], Basis(), 1.0, 0.0, one_over)), base), "and 9.3 from the colour before it")

	# A replacing emission of half white takes half the base colour's place: past the light, or before it in 9.3.
	var replacing := {"_EmissionStrength": f(0.5), "_EmissionReplace0": f(1)}
	var half_white := Color(0.5, 0.5, 0.5)
	check(close(centre(await draw(replacing, false, [], null, front, ["_EMISSION"], [], Basis(), 0.5)), plus(plus(base * 0.25, half_white, 0.5), half_white)), "an emission that replaces the colour glows past the light")
	check(close(centre(await draw(replacing.merged({"_Anisotropy": f(0)}), false, [], null, front, ["_EMISSION"], [], Basis(), 0.5)), plus(plus(base * 0.25, half_white, 0.25), half_white)), "and 9.3 lights it")
	check(close(centre(await draw(replacing.merged(hidden).merged({"_Anisotropy": f(0)}), false, [], null, behind, ["_EMISSION", "POI_MATCAP0"], [], Basis(), 0.5)), plus(plus(base * 0.25, half_white, 0.25), half_white)), "as over a layer that hides in shadow")
	var black := {"_MatcapReplace": f(1), "_MatcapColor": colour(Color.BLACK), "_MatcapLightMask": f(1)}
	check(close(centre(await draw(black.merged(toned), false, [], null, behind, ["POI_MATCAP0"])), base * 0.5), "a black layer that hides leaves the shadow's colour")

	var glowing := {"_MatcapReplace": f(0), "_MatcapColor": colour(lilac), "_MatcapLightMask": f(1), "_MatcapEmissionStrength": f(0.5)}
	check(close(centre(await draw(glowing, false, [], null, front, ["POI_MATCAP0"])), plus(base, lilac, 0.5)) and close(centre(await draw(glowing, false, [], null, behind, ["POI_MATCAP0"])), base), "its emission hides with it")

	# An inverted rim covers a surface that faces the view.
	var poi_rim := {"_EnableRimLighting": f(1), "_RimLightingInvert": f(1), "_RimLightColor": colour(lilac)}
	var shadowed := poi_rim.merged({"_RimShadowToggle": f(1)})
	check(close(centre(await draw(poi_rim, false, [], null, behind)), plus(base, lilac)), "a rim light without a light direction mask shows from behind")
	check(close(centre(await draw(shadowed, false, [], null, front)), plus(base, lilac)) and close(centre(await draw(shadowed, false, [], null, side)), plus(base, lilac, 0.5)) and close(centre(await draw(shadowed, false, [], null, behind)), base), "with one it follows the light map")
	check(close(centre(await draw(shadowed.merged({"_RimShadowMaskInvert": f(1)}), false, [], null, behind)), plus(base, lilac)), "inverted, it shows from behind")
	var custom := shadowed.merged({"_RimShadowMaskRampType": f(1), "_RimShadowAlpha": {"vector": [0.2, 0.6, 0, 1]}})
	check(close(centre(await draw(custom, false, [], null, side)), plus(base, lilac, smoothstep(0.2, 0.6, 0.5))), "its own falloff runs between its two edges")
	var shrunk := shadowed.merged({"_RimShadowMaskStrength": f(0), "_RimShadowWidth": f(0.5), "_RimWidth": f(1), "_RimSharpness": f(0.5)})
	check(close(centre(await draw(shrunk, false, [], null, side)), plus(base, lilac, 0.5)), "and it shrinks in shadow by its width")
	var both := shadowed.merged(hidden)
	check(close(centre(await draw(both, false, [], null, front, ["POI_MATCAP0"])), plus(lilac, lilac)) and close(centre(await draw(both, false, [], null, behind, ["POI_MATCAP0"])), base), "a rim over a matcap that hides with it")

	var ball0 := ["POI_MATCAP0"]
	check(close(centre(await draw(hidden.merged({"_LightingMode": f(1), "_ShadowBorder": f(0.2)}), false, [], null, side, ball0)), lilac), "Multilayer Math's light map is its shadow band")
	check(close(centre(await draw(hidden.merged({"_LightingMode": f(7)}), false, [], null, Basis(Vector3.UP, PI / 3), ball0)), base.lerp(lilac, 0.5)), "Cloth's is the lambert term")
	check(close(centre(await draw(poi_rim.merged(hidden), false, [], null, behind, ball0)), plus(base, lilac)), "a rim that does not hide stays over a matcap that does")
	var rim2 := {"_EnableRim2Lighting": f(1), "_Rim2LightingInvert": f(1), "_Rim2LightColor": colour(lilac), "_Rim2ShadowToggle": f(1)}
	check(close(centre(await draw(rim2)), plus(base, lilac)) and close(centre(await draw(rim2, false, [], null, behind)), base), "the second rim follows the light map")
	var glow_rim := shadowed.merged({"_RimLightColor": colour(dim), "_RimStrength": f(0.5)}, true)
	check(close(centre(await draw(glow_rim)), plus(base, dim, 1.5)) and close(centre(await draw(glow_rim, false, [], null, behind)), base), "a rim's emission hides with it, counted once")
	check(close(centre(await draw(replacing.merged(hidden), false, [], null, behind, ["_EMISSION", "POI_MATCAP0"], [], Basis(), 0.5)), plus(plus(base * 0.25, half_white, 0.5), half_white)), "9.2's replacing emission over a hidden layer")
	check(close(centre(await draw(veiled.merged({"_AlphaPremultiply": f(1)}), false, half)), base), "an opaque premultiplied surface reads no alpha mask")
	check(close(centre(await draw(turned.merged({"_Matcap3HueShift": f(0), "_Matcap3HueShiftSpeed": f(4.0 / 3.0)}, true), false, [], null, front, ["POI_MATCAP2"])), Color(0, 0.5, 0)), "a matcap's hue turns with time")

	var light_ball := {"_MatcapReplace": f(0), "_MatcapAdd": f(1), "_MatcapColor": colour(lilac)}
	check(close(centre(await draw(light_ball, false, [], null, front, ["POI_MATCAP0"], [], Basis(), 0.5)), plus(base, lilac) * 0.5), "a matcap adds its own colour under any light")
	check(close(centre(await draw(light_ball.merged({"_MatcapLightColorMix": f(1)}), false, [], null, front, ["POI_MATCAP0"], [], Basis(), 0.5)), plus(base, lilac, 0.5) * 0.5), "one that takes the light's colour adds it tinted by the light")
	check(close(centre(await draw(light_ball.merged({"_MatcapLightColorMix": f(0.5), "_PPLightingMultiplier": f(0.5)}), false, [], null, front, ["POI_MATCAP0"])), plus(base, lilac, 0.75) * 0.5), "by its share, and as the light's multiplier leaves it")
	var lit_ball := light_ball.merged({"_MatcapLightColorMix": f(1)})
	for mode: float in [0.0, 6.0]:
		check(close(centre(await draw(lit_ball.merged({"_LightingMode": f(mode), "_LightingColorMode": f(3)}), false, [], null, front, ["POI_MATCAP0"], [], Basis(), 0.25, 0.25)), plus(base, lilac, 0.5) * 0.5), "with the ambient light its colour mode adds, in lighting mode %d" % mode)
	check(close(centre(await draw(lit_ball.merged({"_LightingCap": f(0.5)}), false, [], null, front, ["POI_MATCAP0"])), plus(base, lilac, 0.5) * 0.5), "and no brighter than the light's cap")
	sun_colour = Color(0.7, 0.7, 0.7)
	var sun_grey := sun_colour.srgb_to_linear().r
	check(close(centre(await draw(lit_ball, false, [], null, front, ["POI_MATCAP0"])), plus(base, lilac, sun_grey) * sun_grey), "the light's colour is taken in linear light")
	sun_colour = Color.WHITE

	var pane := {"srcColor": "srcAlpha", "dstColor": "oneMinusSrcAlpha", "srcAlpha": "one", "dstAlpha": "one", "colorOp": "add", "alphaOp": "add"}
	var added := pane.merged({"srcColor": "one"}, true)
	background = Color(0.6, 0.6, 0.6)
	for squared: bool in [false, true]:
		ProjectSettings.set_setting(RenderState.SQUARE_ROOT_SCENE_BUFFER, squared)
		var mixed := centre(await draw({"_Color": colour(lilac, 0.5)}, false, [], null, front, [], [], Basis(), 1.0, 0.0, {"blend": pane}))
		check(close(centre(await draw({"_Color": colour(lilac * 0.5, 0.5)}, false, [], null, front, [], [], Basis(), 1.0, 0.0, {"blend": added})), mixed), "a premultiplied colour blends as the one it was multiplied from, square roots stored: %s" % squared)
		check(close(await lil_at({"_Color": colour(lilac, 0.5)}, [], front, 1.0, false, Basis(), {"blend": added}), await lil_at({"_Color": colour(lilac, 0.5)}, [], front, 1.0, false, Basis(), {"blend": pane})), "lilToon premultiplies its own, square roots stored: %s" % squared)
		var line_pass := Toon.material({"blend": pane, "declared": line}.merged(named), [], null, 0, false).next_pass as ShaderMaterial
		check(line_pass != null and not line_pass.shader.get_shader_uniform_list().is_empty(), "lilToon's blended outline compiles, square roots stored: %s" % squared)
	background = Color.WHITE
	for squared: bool in [true, false]:
		ProjectSettings.set_setting(RenderState.SQUARE_ROOT_SCENE_BUFFER, squared)
		var taking := centre(await draw({"_Color": colour(Color(0.4, 0.4, 0.4), 0.5), "_PPBrightness": f(-0.5)}, false, [], null, front, ["POSTPROCESS"], [], Basis(), 1.0, 0.0, {"blend": pane}))
		check(close(taking, Color.WHITE * (sqrt(0.4) if squared else 0.4)), "a colour below zero takes its light from what is behind it, square roots stored: %s, %s" % [squared, taking])
	ProjectSettings.set_setting(RenderState.SQUARE_ROOT_SCENE_BUFFER, false)
	var under := {"_Color": colour(Color(0.4, 0.4, 0.4), 0.5), "_PPBrightness": f(-1), "_PPRGB": {"vector": [1.0, 1.0, -1.0, 1.0]}}
	var through := 1.0 - (0.5 + 0.5 * 0.4 * (0.2126 + 0.7152 - 0.0722))
	for blend: Dictionary in [pane, added]:
		var adds := 0.4 * (0.5 if blend == pane else 1.0)
		if blend == added:
			through = 1.0 - (0.5 + 0.4 * (0.2126 + 0.7152 - 0.0722))
		check(close(centre(await draw(under, false, [], null, front, ["POSTPROCESS"], [], Basis(), 1.0, 0.0, {"blend": blend})), Color(through, through, through + adds)), "where a channel stands above zero it adds its own light whole")
	background = Color(0.5, 0.5, 0.5)
	check(close(centre(await draw(under, false, [], null, front, ["POSTPROCESS"], [], Basis(), 1.0, 0.0, {"blend": pane.merged({"dstColor": "one"}, true)})), Color(0.5, 0.5, 0.7)), "an additive one takes nothing away")
	background = Color.BLACK

	# Poiyomi's glitter, worked from its glitter code. One grain a cell, unscattered, stands at each corner of a cell as
	# wide as the UV square, 0.71 from the centre, and leans nowhere.
	var glitter := {"_GlitterFrequency": f(1), "_GlitterRandomLocation": f(0), "_GlitterLayers": f(1), "_GlitterSize": f(1), "_GlitterSpeed": f(0), "_GlitterAngleRange": f(0), "_GlitterColor": colour(lilac), "_GlitterBrightness": f(0.5), "_GlitterBias": f(0), "_GlitterContrast": f(1)}
	var on := ["_SUNDISK_SIMPLE"]
	check(close(centre(await draw(glitter, false, [], null, front, on)), plus(base, lilac, 0.5)), "Poiyomi's glitter adds its colour by its brightness")
	check(close(centre(await draw(glitter, false, [], null, front)), base), "only by its keyword")
	check(close(centre(await draw(glitter.merged({"_GlitterSize": f(0.6)}, true), false, [], null, front, on)), base), "a smaller grain leaves the centre bare")
	check(close(centre(await draw(glitter.merged({"_GlitterLayers": f(2)}, true), false, [], null, front, on)), plus(base, lilac)), "a second layer adds as much")
	var leaned := Basis(Vector3.UP, PI / 3)
	check(close(centre(await draw(glitter, false, [], null, front, on, [], leaned)), plus(base, lilac, 0.25)), "a surface turned 60 degrees glints by its cosine")
	check(close(centre(await draw(glitter.merged({"_GlitterBias": f(1)}, true), false, [], null, front, on, [], leaned)), plus(base, lilac, 0.5)), "one biased toward the view glints whole")
	check(close(centre(await draw(glitter.merged({"_GlitterUseSurfaceColor": f(1)}), false, [], null, front, on)), plus(base, times(base, lilac), 0.5)), "it takes the surface's colour")
	check(close(centre(await draw(glitter.merged({"_GlitterMask": texture(0)}), false, half, null, front, on)), plus(base, lilac, 0.25)), "by its mask")
	check(close(centre(await draw(glitter.merged({"_GlitterHideInShadow": f(1)}), false, [], null, behind, on)), base), "and hides where the light does not reach")
	check(close(centre(await draw(glitter.merged({"_GlitterColorMap": texture(0)}), false, [grey], null, front, on)), plus(base, times(lilac, m), 0.5)) and close(centre(await draw(glitter.merged({"_GlitterTexture": texture(0)}), false, [grey], null, front, on)), plus(base, times(lilac, m), 0.5)), "tinted by its colour map and by its grains' texture")
	check(close(centre(await draw(glitter.merged({"_GlitterSize": f(0.1), "_GlitterRandomSize": f(1), "_GlitterMinMaxSize": {"vector": [1, 1, 0, 1]}}, true), false, [], null, front, on)), plus(base, lilac, 0.5)), "grains of random size take theirs from its range")
	check(close(centre(await draw(glitter.merged({"_GlitterHideInShadow": f(1), "_LightingType": f(1)}), false, [], null, behind, on, [], Basis(), 1.0, 0.0, {"declared": glitter.merged({"_GlitterHideInShadow": f(1), "_LightingType": f(2)})})), plus(Color.BLACK, lilac, 0.5)), "Poiyomi 7's does not hide")
	var veiled_glitter := glitter.merged({"_GlitterHideInShadow": f(1), "_AlphaMask": texture(0)})
	check(close(centre(await draw(veiled_glitter, true, half, null, behind, on)), centre(await draw(veiled, true, half, null, behind))), "it hides on a blended surface as it does on an opaque one")
	var halved := RenderState.halved_multiply()
	ProjectSettings.set_setting(RenderState.SQUARE_ROOT_SCENE_BUFFER, true)
	check(halved and not RenderState.halved_multiply(), "an engine that stores square roots draws a multiplying blend whole, where Godot's own Mobile renderer draws half")
	# The blend fits a line, which the grains the light then hides leave a little off.
	var shaded := centre(await draw(veiled_glitter, true, half, null, behind, on))
	var bare := centre(await draw(veiled, true, half, null, behind))
	var off := Color(absf(shaded.r - bare.r), absf(shaded.g - bare.g), absf(shaded.b - bare.b))
	check(maxf(off.r, maxf(off.g, off.b)) < 0.06, "and over a square-root buffer: %s against %s" % [shaded, bare])
	ProjectSettings.set_setting(RenderState.SQUARE_ROOT_SCENE_BUFFER, false)
	# 9.3 scatters its grains by a hash of their cells, worked here in the four cells the view sees whole.
	var scattered := glitter.merged({"_GlitterFrequency": f(8), "_GlitterRandomLocation": f(1), "_GlitterSize": f(0.2), "_Anisotropy": f(0)}, true)
	var strewn := await draw(scattered, false, [], null, front, on)
	var varied := await draw(scattered.merged({"_GlitterRandomColors": f(1), "_GlitterMinMaxSaturation": {"vector": [1, 1, 0, 1]}, "_GlitterMinMaxBrightness": {"vector": [1, 1, 0, 1]}, "_GlitterColor": colour(Color(0.5, 0.5, 0.5))}, true), false, [], null, front, on)
	check(close(centre(await draw(glitter.merged({"_GlitterMinBrightness": f(1)}), false, [], null, front, on, [], leaned)), plus(base, lilac, 0.75)), "glitter keeps its least brightness")
	check(close(centre(await draw(glitter.merged({"_GlitterUseNormals": f(1)}).merged({"_BumpMap": texture(0)}), false, bent, null, front, on)), plus(base, lilac, 0.3)), "takes the normal map by its share")
	check(close(centre(await draw(glitter.merged({"_GlitterMask": texture(0), "_GlitterMaskInvert": f(1)}), false, [solid(Color(0.25, 0, 0))], null, front, on)), plus(base, lilac, 0.375)), "inverts its mask")
	for other: String in ["_GlitterMode", "_GlitterShape", "_GlitterBlendType"]:
		check(close(centre(await draw(glitter.merged({other: f(1)}), false, [], null, front, on)), base), "no glitter is drawn for %s" % other)
	var sized := await draw(scattered.merged({"_GlitterRandomSize": f(1), "_GlitterMinMaxSize": {"vector": [-0.25, 1, 0, 1]}}), false, [], null, front, on)
	var tipped := await draw(scattered.merged({"_GlitterAngleRange": f(90)}, true), false, [], null, front, on)
	var dimmed := await draw(scattered.merged({"_GlitterRandomColors": f(1), "_GlitterMinMaxSaturation": {"vector": [1, 1, 0, 1]}, "_GlitterMinMaxBrightness": {"vector": [0, 1, 0, 1]}, "_GlitterColor": colour(Color(0.5, 0.5, 0.5))}, true), false, [], null, front, on)
	for cell: Vector2 in [Vector2(3, 3), Vector2(4, 3), Vector2(3, 4), Vector2(4, 4)]:
		var grain := hashed(cell)
		var at := (cell + grain) / 8.0
		var pixel := Vector2(at.x - 0.25, 0.75 - at.y) * 2.0 * SIZE
		check(close(linear(strewn, int(pixel.x), int(pixel.y)), plus(base, lilac, 0.5)), "a grain stands where 9.3's hash puts it in cell %s: %s" % [cell, linear(strewn, int(pixel.x), int(pixel.y))])
		var own := hashed(Vector2(1.0, 1.3) * (grain.x + grain.y))
		var hue := Color.from_hsv(hashed(Vector2(1.0, 1.3) * (own.x + own.y)).x, 1, 1)
		check(close(linear(varied, int(pixel.x), int(pixel.y)), plus(base, hue, 0.25)), "in the colour 9.3's hash gives it: %s against %s" % [linear(varied, int(pixel.x), int(pixel.y)), hue])
		var x := int(pixel.x)
		var y := int(pixel.y)
		var drawn := hashed(grain)
		check(close(linear(sized, x, y), plus(base, lilac, 0.5 if lerpf(-0.25, 1, drawn.x) > 0 else 0.0)), "a grain draws its size")
		var lean := (drawn * 2.0 - Vector2.ONE) * PI / 2
		# Unity's x runs opposite to Godot's.
		var facing := Vector3(sin(lean.y), -sin(lean.x) * cos(lean.y), cos(lean.x) * cos(lean.y))
		var view := Vector3(pixel.x / SIZE - 0.5, pixel.y / SIZE - 0.5, 1).normalized()
		check(close(linear(tipped, x, y), plus(base, lilac, 0.5 * maxf(facing.dot(view), 0))), "and its lean")
		check(close(linear(dimmed, x, y), plus(base, hue, 0.25 * own.y)), "and its brightness")

	# Skin's light map reads its lookup texture at the half lambert and its scattering, and lights by its product with the
	# half lambert.
	var lookup := Image.create(1, 2, false, Image.FORMAT_RGBA8)
	lookup.set_pixel(0, 0, Color(0.6, 0.6, 0.6))
	lookup.set_pixel(0, 1, Color(0.2, 0.2, 0.2))
	var luts := [ImageTexture.create_from_image(lookup)]
	var flesh := {"_LightingMode": f(3), "_SkinLUT": texture(0), "_LightingIgnoreAmbientColor": f(0), "_ShadowStrength": f(1), "_LightingShadowColor": {"color": [1, 1, 1, 1]}}
	check(close(centre(await draw(flesh, false, luts, null, front)), base * 0.6), "Poiyomi's skin takes its lookup's scattering facing the light")
	check(close(centre(await draw(flesh, false, luts, null, side)), base * 0.3), "half of it across the light")
	check(close(centre(await draw(flesh.merged({"_SssScale": f(0)}), false, luts, null, front)), base * 0.2), "its unscattered end where its scale is none")
	var thick := [luts[0], solid(Color.WHITE)]
	check(close(centre(await draw(flesh.merged({"_SkinThicknessMap": texture(1)}), false, thick, null, front)), base * 0.2) and close(centre(await draw(flesh.merged({"_SkinThicknessMap": texture(1), "_SkinThicknessMapInvert": f(1)}), false, thick, null, front)), base * 0.6), "and where its map is thick, or thin when inverted")
	check(close(centre(await draw(flesh.merged({"_LightingIgnoreAmbientColor": f(1)}, true), false, luts, null, behind)), base), "it is lit whole where it ignores the ambient light")
	check(close(centre(await draw(flesh, false, luts, null, behind, [], [], Basis(), 1.0, 0.2)), base * 0.2), "and by the ambient light alone from behind where it does not")
	check(close(centre(await draw(flesh.merged({"_SkinThicknessMap": texture(1), "_SkinThicknessPower": f(2)}), false, [luts[0], half[0]], null, front)), base * 0.4), "skin's thickness by its power")
	check(close(centre(await draw(flesh.merged({"_LightingShadowColor": colour(Color(0.5, 0.5, 0.5))}, true), false, luts, null, behind, [], [], Basis(), 1.0, 0.2)), base * 0.1), "its ambient light by its shadow colour")
	check(close(centre(await draw(flesh.merged({"_ShadowStrength": f(0.5)}, true), false, luts, null, front)), base * 0.8), "by its shadow strength")
	check(close(centre(await draw(flesh.merged({"_LightingIgnoreAmbientColor": f(1), "_LightingShadowColor": colour(Color(0.5, 0.25, 0.25))}, true), false, [solid(Color.BLACK)], null, behind)), times(base, Color(0.5, 0.25, 0.25))), "and its shadow colour")

	# Poiyomi's own light colour takes the ambient light under the cap in its shaded modes too.
	var layered := {"_LightingMode": f(1), "_ShadowColor": {"color": [1, 1, 1, 1]}, "_ShadowStrength": f(1)}
	check(close(centre(await draw(layered, false, [], null, front, [], [], Basis(), 1.0, 0.1)), base), "ambient light under a light at its cap leaves Multilayer Math there")
	check(close(centre(await draw(layered.merged({"_LightingIgnoreAmbientColor": f(0)}), false, [], null, behind, [], [], Basis(), 1.0, 0.2)), base * 0.2), "whose shadow the ambient light lights where it takes it")
	var uts := layered.merged({"_LightingIgnoreAmbientColor": f(0), "_LightingColorMode": f(2), "_Unlit_Intensity": f(2)})
	check(close(centre(await draw(uts, false, [], null, behind, [], [], Basis(), 1.0, 0.2)), base * 0.4), "UTS lights it by its unlit intensity")
	check(close(centre(await draw(uts, false, [], null, behind)), base * 0.1), "and by a twentieth of it in the dark")
	var openlit := layered.merged({"_LightingIgnoreAmbientColor": f(0), "_LightingColorMode": f(3), "_LightingMinLightBrightness": f(0.3)})
	check(close(centre(await draw(openlit, false, [], null, behind, [], [], Basis(), 1.0, 0.2)), base * 0.2), "OpenLit's least brightness leaves the shadow alone")
	check(close(centre(await draw(openlit.merged({"_LightingColorMode": f(1)}, true), false, [], null, behind, [], [], Basis(), 1.0, 0.2)), base * 0.3), "which Standard raises")
	var tinted := layered.merged({"_ShadowMainStrength": f(1)})
	check(close(centre(await draw(tinted.merged(replacing).merged({"_Anisotropy": f(0)}), false, [], null, behind, ["_EMISSION"])), plus(times(plus(base * 0.5, half_white, 0.5), base), half_white)), "a shadow takes the base colour's tint from under a replacing emission")
	check(close(centre(await draw(tinted.merged({"_MatcapReplace": f(1), "_MatcapColor": colour(lilac)}), false, [], null, behind, ["POI_MATCAP0"])), times(lilac, base)), "and from under a matcap")

	# Under a light of 0.5 and an ambient light of 0.2, uncapped.
	for mode: Array in [[1, 0.5, "Standard leaves the ambient light out"], [2, 0.5, "UTS takes the greater of the two"], [3, 0.7, "OpenLit adds them"]]:
		check(close(centre(await draw({"_LightingColorMode": f(mode[0])}, false, [], null, front, [], [], Basis(), 0.5, 0.2)), base * mode[1]), "Poiyomi's light colour by %s" % mode[2])
	check(close(centre(await draw({"_LightingColorMode": f(3)}, false, [], null, front, [], [], Basis(), 1.0, 0.2)), base), "under its cap")
	check(close(centre(await draw({"_LightingColorMode": f(2), "_Unlit_Intensity": f(4)}, false, [], null, front, [], [], Basis(), 0.5, 0.2)), base * 0.8), "UTS by its unlit intensity")

	# Every layer at once, on a device that passes one varying fewer than this one's 32.
	var full := {"_Anisotropy": f(0), "_ClearCoatBRDF": f(1), "_MochieBRDF": f(1), "_EnableRimLighting": f(1), "_RimShadowToggle": f(1), "_EnableRim2Lighting": f(1), "_Rim2ShadowToggle": f(1), "_GlitterEnable": f(1), "_GlitterHideInShadow": f(1), "_EnableEmission": f(1), "_EmissionReplace0": f(1), "_ScrollingEmission": f(1), "_EnableUDIMDiscardOptions": f(1), "_UDIMDiscardMode": f(1), "_UDIMDiscardUV": f(2), "_UDIMDiscardRow0_0": f(1)}
	var full_on := ["POI_CLEARCOAT", "MOCHIE_PBR", "_EMISSION", "_SUNDISK_SIMPLE", "POI_UDIMDISCARD"]
	for mode in [1, 3, 5]:
		check(spares_a_varying(full.merged({"_LightingMode": f(mode)}), full_on), "Poiyomi's lighting mode %d with every layer leaves a varying spare" % mode)
	check(spares_a_varying({"_UseShadow": f(1), "_UseMain2ndTex": f(1), "_UseRimShade": f(1), "_UseReflection": f(1), "_UseMatCap": f(1), "_UseMatCap2nd": f(1), "_UseRim": f(1)}, [], lil), "and so does lilToon")

	# Godot's sky lights each normal by its own; these shaders take the one ambient light they are given.
	engine_ambient = 0.05
	check(close(centre(await draw({}, false, [], null, front, [], [], Basis(), 0.5, 0.2, lil)), base * 0.7), "lilToon takes the ambient light it is given, not the scene's")
	check(close(centre(await draw({"_LightingColorMode": f(3)}, false, [], null, front, [], [], Basis(), 0.5, 0.2)), base * 0.7), "and so does Poiyomi")
	check(close(centre(await draw({}, false, [], null, front, [], [], Basis(), 0.5, 0.0, lil)), base * 0.55), "given none, the scene's adds to the light")
	engine_ambient = -1.0

	var data := PackedByteArray()
	for level in 5:
		for i in (16 >> level) * (16 >> level):
			data.append_array([255, 0, 0, 255] if level == 0 else [0, 255, 0, 255])
	var by_level := [ImageTexture.create_from_image(Image.create_from_data(16, 16, true, Image.FORMAT_RGBA8, data))]
	var flat_decal := {"_DecalTexture": texture(0), "_DecalScale": {"vector": [1, 0.02, 1, 0]}}
	check(close(centre(await draw(flat_decal, false, by_level, null, front, ["GEOM_TYPE_BRANCH"])), Color.GREEN), "a decal squashed down reads a coarser level")
	var slid := QuadMesh.new().get_mesh_arrays()
	var uvs: PackedVector2Array = slid[Mesh.ARRAY_TEX_UV]
	for i in uvs.size():
		uvs[i].x += 1.0 / SIZE
	slid[Mesh.ARRAY_TEX_UV] = uvs
	var off_grid := ArrayMesh.new()
	off_grid.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, slid)
	var seamed := await draw({"_DecalTexture": texture(0), "_DecalPosition": {"vector": [0.75, 0.5, 0, 0]}, "_DecalScale": {"vector": [0.5, 0.5, 1, 0]}, "_DecalSymmetryMode": f(2)}, false, by_level, off_grid, front, ["GEOM_TYPE_BRANCH"])
	check(close(linear(seamed, 30, 32), Color.RED) and close(linear(seamed, 31, 32), Color.RED), "a decal's UV seam reads its finest level")

	print("toon_layers_render: %s" % ("ok" if failures == 0 else "FAILED"))
	quit(0 if failures == 0 else 1)
