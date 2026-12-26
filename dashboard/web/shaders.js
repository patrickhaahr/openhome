export const FIELDS = ["at", "paint", "spot"]

const VERTEX = `
attribute vec2 at;
attribute vec4 paint;
attribute vec2 spot;
uniform vec2 unit;
uniform float dustUnit;
varying vec4 ink;
varying vec2 seen;
varying vec2 dusty;

void main() {
  gl_Position = vec4(at.x * unit.x - 1.0, 1.0 - at.y * unit.y, 0.0, 1.0);
  ink = paint;
  seen = spot / 32768.0;
  dusty = at * dustUnit;
}`

const FRAGMENT = `
precision mediump float;
#ifdef GL_FRAGMENT_PRECISION_HIGH
#define PLACE highp
#else
#define PLACE mediump
#endif
uniform sampler2D picture;
uniform sampler2D dust;
varying vec4 ink;
varying PLACE vec2 seen;
varying PLACE vec2 dusty;
`

const paintedBy = (body) => ({ vertex: VERTEX, fragment: `${FRAGMENT}\nvoid main() {\n${body}\n}` })

export const BRUSHES = {
  ink: paintedBy("gl_FragColor = ink + (texture2D(dust, dusty) - 0.5) * vec4(vec3(0.0035), 0.0);"),
  grain: paintedBy(`float left = clamp(ink.a * 2.43 + 0.5 - texture2D(dust, dusty).r * 1.43, 0.0, 1.0);
  gl_FragColor = ink * (0.6 + left * left * (1.5 - left));`),
  picture: paintedBy("gl_FragColor = ink * texture2D(picture, seen);"),
  negative: paintedBy(`vec3 shown = texture2D(picture, seen).rgb;
  float turned = 1.0 - 2.0 * dot(shown, vec3(0.299, 0.587, 0.114));
  gl_FragColor = ink * vec4(0.15 + 0.85 * clamp(shown + turned, 0.0, 1.0), 1.0);`),
  letters: paintedBy("gl_FragColor = ink * texture2D(picture, seen).a;"),
}
