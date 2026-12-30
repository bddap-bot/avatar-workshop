#if defined(BLEND_OVER) || defined(SQUARE_ROOT_BLEND)
// What a blended colour s at alpha a adds to what it lets through. Unity adds a premultiplied one whole.
vec3 blended_layer(vec3 s, float a) {
#ifdef BLEND_ADDS_WHOLE
	return s;
#else
	return a * s;
#endif
}

// How much less of what is behind it a layer below zero lets through: it takes light away, which a buffer that stores
// none below zero cannot. Exact over white, and never darker than Unity over less.
float taken_away(vec3 layer) {
	return max(-dot(layer, vec3(0.2126, 0.7152, 0.0722)), 0.0);
}

// The scale and the alpha that blend s at alpha a over a buffer of linear light.
vec4 linear_blend(vec3 s, float a) {
	float k = min(a + taken_away(blended_layer(s, a)), 1.0);
#ifdef BLEND_ADDS_WHOLE
	return vec4(vec3(1.0), k);
#else
	return vec4(vec3(a / max(k, 1e-6)), k);
#endif
}
#endif
#ifdef SQUARE_ROOT_BLEND
// The scene buffer holds the square root of linear light, so the blend mixes square roots, where Unity mixes linear
// light: a colour s at alpha a over d should store √(a·s + (1 - a)·d), or √(a·s + d) where it adds. The blend can draw a
// line in the stored value √d: this one is fitted at the two stored backgrounds FIT_AT, so that its error falls with a
// and a stack of faint layers stays near Unity's. Its slope, the share of the buffer kept, is one for all channels, as
// blending has one alpha: the largest channel's, so that a colour takes nothing from a channel it lacks, and exact for
// black layers. One that adds keeps all, since the light on it, which only light() sees, may be less than its colour.
// Each channel's intercept is what the colour, scaled by rgb, adds. s is the unlit colour; the scale applies to all that
// light() adds too, so a channel darker than FLOOR takes the scale of one that bright.
const vec2 FIT_AT = vec2(0.3, 0.8);
const float FLOOR = 0.05;
vec4 square_root_blend(vec3 s, float a) {
	vec3 layer = blended_layer(s, a);
#ifdef BLEND_ADD
	float k = 1.0;
	float kept = 1.0;
#else
	float k = max(1.0 - a - taken_away(layer), 0.0);
	vec3 c = max(layer, vec3(0.0));
	vec3 rise = sqrt(c + k * FIT_AT.y * FIT_AT.y) - sqrt(c + k * FIT_AT.x * FIT_AT.x);
	float kept = max(rise.r, max(rise.g, rise.b)) / (FIT_AT.y - FIT_AT.x);
#endif
	vec3 lit = max(layer, vec3(max(a * FLOOR, 1e-6)));
	vec3 fitted = sqrt(lit + k * FIT_AT.x * FIT_AT.x) + sqrt(lit + k * FIT_AT.y * FIT_AT.y);
	vec3 intercept = 0.5 * (fitted - kept * (FIT_AT.x + FIT_AT.y));
	vec3 scale = intercept * intercept / lit;
#ifdef BLEND_ADD
	// The blend multiplies the square root by this alpha, which fades what the scale does not reach, fog among it.
	return vec4(scale, sqrt(a));
#elif defined(BLEND_ADDS_WHOLE)
	return vec4(scale, 1.0 - kept);
#else
	return vec4(a * scale, 1.0 - kept);
#endif
}
#endif
