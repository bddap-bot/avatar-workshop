// A mesh UV through a texture's Unity tiling (xy) and offset (zw), back in Godot's space: the exporter writes Unity's
// V as 1 - V.
vec2 unity_space(vec2 uv, vec4 st) {
	vec2 s = vec2(uv.x, 1.0 - uv.y) * st.xy + st.zw;
	return vec2(s.x, 1.0 - s.y);
}
