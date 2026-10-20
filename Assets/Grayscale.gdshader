shader_type canvas_item;

// The close it is to 1, the more gray the sprite becomes
// It's a float so that you can Tween it if you wish.
uniform float gray_percentage : hint_range(0.0, 1.0) = 0.0;

void fragment() {
	vec4 main_tex = texture(TEXTURE, UV);

	// Gets an average of the RGB values at a given pixel
	float avg = (main_tex.r + main_tex.g + main_tex.b) / 3.0;
	COLOR.a = main_tex.a;
	COLOR.rgb = mix(main_tex.rgb, vec3(avg, avg, avg), gray_percentage);
}