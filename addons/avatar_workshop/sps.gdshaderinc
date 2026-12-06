// A plug bent into the sockets around it: the evaluation core's table for this frame (avatar_core::sps) applied to the
// plug's rest pose, looked up by vertex id. SPS_SAMPLES is the core's sample count, AvatarEvaluator.sps_samples().
#ifdef SPS

// Per vertex: position and bend weight, normal, tangent; then each blendshape's deltas, three per vertex.
uniform sampler2D sps_bake : filter_nearest, repeat_disable;
uniform int sps_vertices = 0;
// Weight, the bake's scale, the span the samples cover in metres, blendshapes.
uniform vec4 sps_frame = vec4(0.0);
uniform vec4 sps_shapes[4];
// Per sample in the world: position and the share of the cross-section left, forward, up.
uniform vec4 sps_table[SPS_SAMPLES * 3];

vec4 sps_texel(int i) {
	int width = textureSize(sps_bake, 0).x;
	return texelFetch(sps_bake, ivec2(i % width, i / width), 0);
}

void sps_bend(int id, mat4 model, inout vec3 vertex, inout vec3 normal, inout vec3 tangent) {
	if (sps_frame.x <= 0.0 || id >= sps_vertices) {
		return;
	}
	vec4 rest = sps_texel(3 * id);
	vec3 n = sps_texel(3 * id + 1).xyz;
	vec3 t = sps_texel(3 * id + 2).xyz;
	float weight = sps_frame.x * rest.w;
	if (weight <= 0.0) {
		return;
	}
	for (int s = 0; s < int(sps_frame.w); s++) {
		float change = sps_shapes[s / 4][s % 4];
		int at = 3 * sps_vertices * (s + 1) + 3 * id;
		rest.xyz += sps_texel(at).xyz * change;
		n += sps_texel(at + 1).xyz * change;
		t += sps_texel(at + 2).xyz * change;
	}
	vec3 b = rest.xyz * sps_frame.y;
	float d = max(b.z, 0.0);
	float u = clamp(d / sps_frame.z, 0.0, 1.0) * float(SPS_SAMPLES - 1);
	int k = min(int(u), SPS_SAMPLES - 2);
	float f = u - float(k);
	vec4 a0 = sps_table[3 * k];
	vec4 a1 = sps_table[3 * k + 3];
	vec3 forward = normalize(mix(sps_table[3 * k + 1].xyz, sps_table[3 * k + 4].xyz, f));
	vec3 up = mix(sps_table[3 * k + 2].xyz, sps_table[3 * k + 5].xyz, f);
	up = normalize(up - forward * dot(up, forward));
	vec3 right = cross(up, forward);
	vec3 axis = mix(a0.xyz, a1.xyz, f) + forward * max(d - sps_frame.z, 0.0);
	vec3 world = axis + (right * b.x + up * b.y) * mix(a0.w, a1.w, f);
	mat4 local = inverse(model);
	vertex = mix(vertex, (local * vec4(world, 1.0)).xyz, weight);
	if (n != vec3(0.0)) {
		normal = normalize(mix(normal, normalize(transpose(mat3(model)) * (right * n.x + up * n.y + forward * n.z)), weight));
	}
	if (t != vec3(0.0)) {
		tangent = normalize(mix(tangent, normalize(mat3(local) * (right * t.x + up * t.y + forward * t.z)), weight));
	}
}

#endif
