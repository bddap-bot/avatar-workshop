#ifdef SQUARE_ROOT_BLEND
// The scene buffer holds the square root of linear light, so the blend mixes square roots, where Unity mixes linear
// light: a colour s at alpha a over d should store √(a·s + (1 - a)·d). Fitted by least squares as a line in the stored
// value √d over 0-1, its slope is the share of the buffer kept, one for all channels (luminance-weighted) as blending
// has one alpha, and each channel's intercept is what the colour, scaled by rgb, adds under premultiplied blending.
// Exact for black layers. s is the unlit colour, as light() alone sees the lit one; the scale applies to the lit one.
vec4 square_root_blend(vec3 s, float a) {
	vec3 c = max(a * s, vec3(1e-6));
	float k = max(1.0 - a, 1e-6);
	vec3 mean = 0.5 * (sqrt(c + k) + c / sqrt(k) * asinh(sqrt(k / c)));
	// ((c + k)^1.5 - c^1.5) / 3k without the difference, which an opaque texel's k near 0 would cancel away.
	vec3 moment = (2.0 * c + k + sqrt(c * (c + k))) / (3.0 * (sqrt(c + k) + sqrt(c)));
	float kept = clamp(dot(12.0 * moment - 6.0 * mean, vec3(0.2126, 0.7152, 0.0722)), 0.0, 1.0);
	vec3 intercept = max(mean - 0.5 * kept, vec3(0.0));
	return vec4(min(intercept * intercept / max(s, vec3(1e-4)), vec3(1.0)), 1.0 - kept);
}
#endif
