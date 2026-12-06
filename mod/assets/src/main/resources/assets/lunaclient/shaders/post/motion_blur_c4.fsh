#version 330
#extension GL_ARB_separate_shader_objects : require

uniform sampler2D InSampler;
uniform sampler2D PrevSampler;

layout(location = 0) in vec2 texCoord;

layout(location = 0) out vec4 fragColor;

// LunaClient motion blur (level 4): blend the current frame with the previously blended frame (target "previous").
void main() {
    vec4 cur = texture(InSampler, texCoord);
    vec4 prev = texture(PrevSampler, texCoord);
    fragColor = vec4(mix(cur.rgb, prev.rgb, 0.62), 1.0);
}
