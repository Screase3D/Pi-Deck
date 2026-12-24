#version 440

// Does for Pi-Deck itself what the graphics hardware cannot do for the whole
// screen. The same steps as in crates/pideck-session/src/levels.rs.
// To build it: qsb --glsl "100 es,120,150" --hlsl 50 --msl 12 -o tint.frag.qsb tint.frag

layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float contrast;
    float black;
    float mid;
    float saturation;
    float red;
    float green;
    float blue;
};
layout(binding = 1) uniform sampler2D source;

void main()
{
    vec4 pixel = texture(source, qt_TexCoord0);
    vec3 deep = max((pixel.rgb - black) / (1.0 - black), 0.0);
    vec3 value = pow(deep, vec3(exp2(-mid)));
    value = mix(value, value * value * (3.0 - 2.0 * value), contrast);
    float grey = dot(value, vec3(0.2126, 0.7152, 0.0722));
    value = clamp(mix(vec3(grey), value, saturation), 0.0, 1.0) * vec3(red, green, blue);
    fragColor = vec4(value, pixel.a) * qt_Opacity;
}
