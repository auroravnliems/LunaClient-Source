"""Sinh hiệu ứng hậu kỳ Motion blur của mod theo 5 mức độ mạnh.

Hiệu ứng hậu kỳ của game (1.21.6+) chỉ nhận uniform cố định trong JSON, nên mỗi mức là một cặp file riêng:
  mod/assets/src/main/resources/assets/lunaclient/post_effect/motion_blur_<kiểu><mức>.json
  mod/assets/src/main/resources/assets/lunaclient/shaders/post/motion_blur_<kiểu><mức>.fsh
Kiểu: a = 1.21.6–1.21.8 (vertex minecraft:post/blit), b = 1.21.9–26.2 (core/screenquad), c = 26.3 (GLSL có layout location).
Mức 3 = độ mạnh của bản cũ (trộn 50% khung trước). Chú thích trong GLSL phải là ASCII (driver khắt khe từ chối ký tự khác). Chạy: python -I scripts/make-motion-blur.py
"""
import json
import pathlib

ROOT = pathlib.Path(__file__).resolve().parent.parent / "mod/assets/src/main/resources/assets/lunaclient"
# Phần khung cũ giữ lại mỗi khung hình (mức 1 → 5).
LEVELS = {1: 0.30, 2: 0.42, 3: 0.50, 4: 0.62, 5: 0.75}
VERTEX = {"a": "minecraft:post/blit", "b": "minecraft:core/screenquad", "c": "minecraft:core/screenquad"}

SHADER = """#version {glsl}
{ext}
uniform sampler2D InSampler;
uniform sampler2D PrevSampler;

{inp}in vec2 texCoord;

{out}out vec4 fragColor;

// LunaClient motion blur (level {level}): blend the current frame with the previously blended frame (target "previous").
void main() {{
    vec4 cur = texture(InSampler, texCoord);
    vec4 prev = texture(PrevSampler, texCoord);
    fragColor = vec4(mix(cur.rgb, prev.rgb, {keep:.2f}), 1.0);
}}
"""

BLIT = {"BlitConfig": [{"name": "ColorModulate", "type": "vec4", "value": [1.0, 1.0, 1.0, 1.0]}]}


def effect(kind: str, level: int) -> dict:
    vs = VERTEX[kind]
    return {
        "targets": {"swap": {}, "previous": {"persistent": True}},
        "passes": [
            {
                "vertex_shader": vs,
                "fragment_shader": f"lunaclient:post/motion_blur_{kind}{level}",
                "inputs": [
                    {"sampler_name": "In", "target": "minecraft:main"},
                    {"sampler_name": "Prev", "target": "previous"},
                ],
                "output": "swap",
            },
            {
                "vertex_shader": vs,
                "fragment_shader": "minecraft:post/blit",
                "inputs": [{"sampler_name": "In", "target": "swap"}],
                "output": "previous",
                "uniforms": BLIT,
            },
            {
                "vertex_shader": vs,
                "fragment_shader": "minecraft:post/blit",
                "inputs": [{"sampler_name": "In", "target": "swap"}],
                "output": "minecraft:main",
                "uniforms": BLIT,
            },
        ],
    }


def main() -> None:
    post = ROOT / "post_effect"
    shaders = ROOT / "shaders/post"
    for old in list(post.glob("motion_blur_*.json")) + list(shaders.glob("motion_blur_*.fsh")):
        old.unlink()
    for kind in "abc":
        new = kind == "c"
        for level, keep in LEVELS.items():
            (post / f"motion_blur_{kind}{level}.json").write_text(json.dumps(effect(kind, level), indent=2) + "\n", "utf-8")
            src = SHADER.format(
                ext="#extension GL_ARB_separate_shader_objects : require\n" if new else "",
                inp="layout(location = 0) " if new else "",
                out="layout(location = 0) " if new else "",
                glsl="150" if kind == "a" else "330",
                level=level,
                keep=keep,
            )
            (shaders / f"motion_blur_{kind}{level}.fsh").write_text(src.replace("\n\n\nuniform", "\n\nuniform"), "utf-8")
    print("generated", 3 * len(LEVELS), "motion blur effects")


if __name__ == "__main__":
    main()
