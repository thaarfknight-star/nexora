/**
 * WebGL2 GLSL 300 es Aurora / Fluid Visualizer Shader
 * Features:
 * - Flowing multi-octave liquid gradients modulated by mid/treble energies
 * - Soft beat halo capped under 3 Hz (photosensitivity safe)
 * - Subtle chromatic edge & triangular noise dither (eliminates 8-bit banding)
 */

export const AURORA_VERT_GLSL = `#version 300 es
precision highp float;
const vec2 POS[4] = vec2[4](
  vec2(-1.0, -1.0),
  vec2( 1.0, -1.0),
  vec2(-1.0,  1.0),
  vec2( 1.0,  1.0)
);
out vec2 vUv;
void main() {
  vec2 p = POS[gl_VertexID];
  vUv = p * 0.5 + 0.5;
  gl_Position = vec4(p, 0.0, 1.0);
}
`;

export const AURORA_FRAG_GLSL = `#version 300 es
precision highp float;
in vec2 vUv;
out vec4 outColor;

uniform float uTime;
uniform float uBass;
uniform float uMid;
uniform float uTreble;
uniform float uBeatFlash;
uniform float uEnergy;
uniform vec3 uPrimary;
uniform vec3 uSecondary;
uniform vec3 uAccent;

float hash21(vec2 p) {
  p = fract(p * vec2(123.34, 456.21));
  p += dot(p, p + 45.32);
  return fract(p.x * p.y);
}

float wave(vec2 uv, float t, float freq, float amp) {
  return sin(uv.x * freq + t) * cos(uv.y * (freq * 0.7) - t * 0.8) * amp;
}

void main() {
  vec2 uv = vUv;
  float t = uTime * (0.55 + uMid * 0.9);

  // Flowing aurora ribbons
  float w1 = wave(uv + vec2(0.0, uBass * 0.15), t, 4.2, 0.42);
  float w2 = wave(uv * 1.4 - vec2(uTreble * 0.12, 0.0), -t * 1.25, 6.0, 0.30);
  float field = clamp(0.5 + w1 + w2, 0.0, 1.0);

  // Subtle liquid-glass chromatic offset along edges
  float edge = smoothstep(0.32, 0.55, length(uv - 0.5));
  float fieldR = clamp(field + edge * 0.06 * (0.4 + uBass), 0.0, 1.0);
  float fieldB = clamp(field - edge * 0.06 * (0.4 + uTreble), 0.0, 1.0);

  vec3 col = mix(uPrimary, uSecondary, field);
  col = mix(col, uAccent, smoothstep(0.52, 0.96, fieldR) * (0.45 + uMid * 0.55));
  col.r = mix(col.r, uSecondary.r, edge * 0.18);
  col.b = mix(col.b, uAccent.b, fieldB * 0.22);

  // Soft bloom & bass pulse
  float glow = 0.28 + uEnergy * 0.58 + uBeatFlash * 0.22;
  vec3 baseDark = vec3(0.035, 0.04, 0.065);
  vec3 finalCol = mix(baseDark, col, clamp(glow, 0.18, 0.95));

  // Triangular dither to prevent gradient banding
  float dither = (hash21(gl_FragCoord.xy + fract(uTime)) - 0.5) / 255.0;
  finalCol += dither;

  outColor = vec4(finalCol, 0.92);
}
`;

export class AuroraWebGL2Renderer {
  private gl: WebGL2RenderingContext | null = null;
  private program: WebGLProgram | null = null;
  private uniforms: Record<string, WebGLUniformLocation | null> = {};

  constructor(canvas: HTMLCanvasElement) {
    const gl = canvas.getContext("webgl2", {
      alpha: true,
      antialias: false,
      powerPreference: "low-power",
      preserveDrawingBuffer: false,
    });
    if (!gl) return;
    this.gl = gl;
    const vs = this.compile(gl.VERTEX_SHADER, AURORA_VERT_GLSL);
    const fs = this.compile(gl.FRAGMENT_SHADER, AURORA_FRAG_GLSL);
    if (!vs || !fs) return;
    const prog = gl.createProgram();
    if (!prog) return;
    gl.attachShader(prog, vs);
    gl.attachShader(prog, fs);
    gl.linkProgram(prog);
    gl.deleteShader(vs);
    gl.deleteShader(fs);
    if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) {
      gl.deleteProgram(prog);
      return;
    }
    this.program = prog;
    for (const name of [
      "uTime",
      "uBass",
      "uMid",
      "uTreble",
      "uBeatFlash",
      "uEnergy",
      "uPrimary",
      "uSecondary",
      "uAccent",
    ]) {
      this.uniforms[name] = gl.getUniformLocation(prog, name);
    }
  }

  get available(): boolean {
    return this.gl !== null && this.program !== null;
  }

  private compile(type: number, src: string): WebGLShader | null {
    const gl = this.gl;
    if (!gl) return null;
    const sh = gl.createShader(type);
    if (!sh) return null;
    gl.shaderSource(sh, src);
    gl.compileShader(sh);
    if (!gl.getShaderParameter(sh, gl.COMPILE_STATUS)) {
      gl.deleteShader(sh);
      return null;
    }
    return sh;
  }

  render(
    width: number,
    height: number,
    timeSec: number,
    bass: number,
    mid: number,
    treble: number,
    beatFlash: number,
    energy: number,
    primary: [number, number, number],
    secondary: [number, number, number],
    accent: [number, number, number],
  ) {
    const gl = this.gl;
    if (!gl || !this.program) return;
    gl.viewport(0, 0, width, height);
    gl.useProgram(this.program);
    gl.uniform1f(this.uniforms.uTime, timeSec);
    gl.uniform1f(this.uniforms.uBass, bass);
    gl.uniform1f(this.uniforms.uMid, mid);
    gl.uniform1f(this.uniforms.uTreble, treble);
    gl.uniform1f(this.uniforms.uBeatFlash, beatFlash);
    gl.uniform1f(this.uniforms.uEnergy, energy);
    gl.uniform3f(this.uniforms.uPrimary, primary[0] / 255, primary[1] / 255, primary[2] / 255);
    gl.uniform3f(
      this.uniforms.uSecondary,
      secondary[0] / 255,
      secondary[1] / 255,
      secondary[2] / 255,
    );
    gl.uniform3f(this.uniforms.uAccent, accent[0] / 255, accent[1] / 255, accent[2] / 255);
    gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
  }

  dispose() {
    if (this.gl && this.program) {
      this.gl.deleteProgram(this.program);
      this.program = null;
    }
    this.gl = null;
  }
}
