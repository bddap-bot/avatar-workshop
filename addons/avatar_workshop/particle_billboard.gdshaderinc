#if defined(PARTICLE_BILLBOARD) || defined(PARTICLE_BILLBOARD_Y)
// A particle system's copy turns each instance as BaseMaterial3D's particle and Y billboards do, keeping the instance's
// scale, with the roll the Godot extension writes to the instance's custom data.
void particle_billboard(mat4 model, mat4 view, mat4 inv_view, float roll, inout mat4 modelview, inout mat3 modelview_normal) {
#ifdef PARTICLE_BILLBOARD
	mat4 world = mat4(normalize(inv_view[0]), normalize(inv_view[1]), normalize(inv_view[2]), model[3]);
	world = world * mat4(vec4(cos(roll), -sin(roll), 0.0, 0.0), vec4(sin(roll), cos(roll), 0.0, 0.0), vec4(0.0, 0.0, 1.0, 0.0), vec4(0.0, 0.0, 0.0, 1.0));
	modelview = view * world;
#else
	modelview = view * mat4(vec4(normalize(cross(vec3(0.0, 1.0, 0.0), inv_view[2].xyz)), 0.0), vec4(0.0, 1.0, 0.0, 0.0), vec4(normalize(cross(inv_view[0].xyz, vec3(0.0, 1.0, 0.0))), 0.0), model[3]);
#endif
	modelview = modelview * mat4(vec4(length(model[0].xyz), 0.0, 0.0, 0.0), vec4(0.0, length(model[1].xyz), 0.0, 0.0), vec4(0.0, 0.0, length(model[2].xyz), 0.0), vec4(0.0, 0.0, 0.0, 1.0));
	modelview_normal = mat3(modelview);
}
#endif
