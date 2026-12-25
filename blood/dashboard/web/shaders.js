const PRELUDE = `#version 300 es
precision highp float;
precision highp int;
`

const VERTEX = `${PRELUDE}
uniform vec2 view;
uniform highp sampler2D clips;
flat out vec4 clipBox;
flat out vec4 clipRadii;
out vec2 at;

vec4 onScreen(vec2 point) {
  at = point;
  return vec4(point.x / view.x * 2.0 - 1.0, 1.0 - point.y / view.y * 2.0, 0.0, 1.0);
}

void clipBySlot(uint slot) {
  bool isOpen = slot == 0xFFFFFFFFu;
  clipBox = isOpen ? vec4(0.0) : texelFetch(clips, ivec2(0, int(slot)), 0);
  clipRadii = isOpen ? vec4(0.0) : texelFetch(clips, ivec2(1, int(slot)), 0);
}

vec4 toDisplay(vec4 light) {
  vec3 c = max(light.a > 0.0 ? light.rgb / light.a : light.rgb, 0.0);
  vec3 encoded = mix(1.055 * pow(max(c, 0.0031308), vec3(1.0 / 2.4)) - 0.055, c * 12.92, vec3(lessThanEqual(c, vec3(0.0031308))));
  return vec4(encoded * light.a, light.a);
}

vec2 unitCorner(int id) { return vec2(float((0x1A >> id) & 1), float((0x34 >> id) & 1)); }
`

const FRAGMENT = `${PRELUDE}
uniform float dpr;
flat in vec4 clipBox;
flat in vec4 clipRadii;
in vec2 at;
out vec4 color;

float roundedBox(vec2 p, vec2 extent, float radius) {
  vec2 q = abs(p) - extent + radius;
  return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - radius;
}

float cornerRadius(vec2 p, vec4 radii) {
  vec2 side = p.x > 0.0 ? radii.yz : radii.xw;
  return p.y > 0.0 ? side.y : side.x;
}

float insideClip() {
  if (clipBox == vec4(0.0)) return 1.0;
  vec2 extent = clipBox.zw * 0.5;
  vec2 p = at - clipBox.xy - extent;
  float radius = min(cornerRadius(p, clipRadii), min(extent.x, extent.y));
  return clamp(0.5 - roundedBox(p, extent, radius) * dpr, 0.0, 1.0);
}

float speckle(vec2 cell) {
  vec3 p = fract(vec3(cell.xyx) * 0.1031);
  p += dot(p, p.yzx + 33.33);
  return fract((p.x + p.y) * p.z);
}

vec4 dithered(vec4 c) {
  float noise = fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(0.06711056, 0.00583715)))) - 0.5;
  return vec4(max(c.rgb + noise / 255.0 * max(c.a, 0.2), 0.0), c.a);
}
`

export const MARK_SHAPE = 1 << 16
export const MARK_ROUND = 1 << 17
export const MARK_SOFT = 1 << 18
export const MARK_LIGHT = 1 << 19
export const MARK_GRAIN = 1 << 20
export const MARK_PICTURE = 1 << 21
export const MARK_NEGATIVE = 1 << 22
export const PICTURE_SLOT_SHIFT = 24

const has = (flag) => `(flags & ${flag}u) != 0u`

export const MARKS = {
  vertex: `${VERTEX}
layout(location = 0) in vec4 ab;
layout(location = 1) in vec2 c;
layout(location = 2) in vec4 inkA;
layout(location = 3) in vec4 inkB;
layout(location = 4) in vec4 inkC;
layout(location = 5) in uvec4 info;
out vec4 ink;
out vec2 local;
flat out vec4 inner;
flat out vec4 outer;
flat out vec4 extent;
flat out uint flags;

void main() {
  int id = gl_VertexID;
  gl_Position = onScreen(id == 0 ? ab.xy : id == 1 ? ab.zw : c);
  clipBySlot(info.x);
  flags = info.y;
  extent = vec4(unpackHalf2x16(info.z), unpackHalf2x16(info.w));
  local = vec2(id == 1 ? 3.0 : -1.0, id == 2 ? 3.0 : -1.0) * (extent.xy + 1.0 + extent.w);
  inner = toDisplay(inkA);
  outer = toDisplay(inkB);
  ink = id == 0 ? inner : id == 1 ? outer : toDisplay(inkC);
}`,
  fragment: `${FRAGMENT}
uniform sampler2D picture;
uniform float pictureAspect;
in vec4 ink;
in vec2 local;
flat in vec4 inner;
flat in vec4 outer;
flat in vec4 extent;
flat in uint flags;

float roundCover(float reach, float hole) {
  if (${has(MARK_SOFT)}) {
    float left = max(0.0, 1.0 - reach * reach);
    return left * left;
  }
  float edge = max(fwidth(reach), 1e-4);
  float cover = clamp(0.5 - (reach - 1.0) / edge, 0.0, 1.0);
  return hole > 0.0 ? cover * clamp(0.5 + (reach - hole) / edge, 0.0, 1.0) : cover;
}

float boxCover(float distance, float blur) {
  return blur > 0.0 ? 1.0 - smoothstep(-blur, blur, distance) : clamp(0.5 - distance * dpr, 0.0, 1.0);
}

vec4 pictured(vec4 tint) {
  float aspect = extent.x / extent.y;
  vec2 shown = pictureAspect > aspect ? vec2(aspect / pictureAspect, 1.0) : vec2(1.0, pictureAspect / aspect);
  vec3 seen = texture(picture, local / extent.xy * 0.5 * shown + 0.5).rgb;
  if (${has(MARK_NEGATIVE)}) seen = 0.15 + 0.85 * clamp(seen + 1.0 - 2.0 * dot(seen, vec3(0.299, 0.587, 0.114)), 0.0, 1.0);
  return vec4(seen * tint.rgb, tint.a);
}

void main() {
  vec4 paint = ink;
  float cover = 1.0;
  if (${has(MARK_SHAPE)}) {
    float along;
    if (${has(MARK_ROUND)}) {
      float reach = length(local / extent.xy);
      along = min(reach, 1.0);
      cover = roundCover(reach, extent.z);
    } else {
      along = clamp(local.y / extent.y * 0.5 + 0.5, 0.0, 1.0);
      cover = boxCover(roundedBox(local, extent.xy, extent.z), extent.w);
    }
    paint = mix(inner, outer, along);
    if (${has(MARK_PICTURE)}) paint = pictured(paint);
  }
  if (${has(MARK_GRAIN)}) {
    float dust = speckle(floor(gl_FragCoord.xy / max(1.0, dpr * 0.6)));
    cover *= mix(1.0, smoothstep(dust - 0.35, dust + 0.35, paint.a * cover * 1.7) * 1.25, 0.4);
  }
  paint *= cover * insideClip();
  color = dithered(${has(MARK_LIGHT)} ? vec4(paint.rgb, 0.0) : paint);
}`,
}

const OWN_FIELD_MARK = 64

export const QUADS = {
  vertex: `${VERTEX}
layout(location = 0) in vec4 rect;
layout(location = 1) in vec4 clip;
layout(location = 2) in uvec2 info;
layout(location = 3) in vec4 cornerRadii;
layout(location = 4) in vec4 border;
layout(location = 5) in vec4 fillInk;
layout(location = 6) in vec4 secondInk;
layout(location = 7) in vec4 shadow;
flat out vec2 extent;
flat out uint kind;
flat out vec4 radii;
flat out float borderWidth;
flat out vec4 fill;
flat out vec4 second;
flat out vec4 shade;
out vec2 local;

void main() {
  kind = info.x;
  bool castsShadow = kind == 0u && shadow.x > 0.01 && shadow.w > 0.001;
  float pad = castsShadow ? shadow.x * 2.4 + abs(shadow.y) + 2.0 : 1.5;
  extent = rect.zw * 0.5;
  vec2 corner = unitCorner(gl_VertexID) * 2.0 - 1.0;
  local = corner * (extent + pad);
  gl_Position = (info.y & ${OWN_FIELD_MARK}u) != 0u ? vec4(2.0, 2.0, 2.0, 1.0) : onScreen(rect.xy + extent + local);
  if ((info.y & 32u) != 0u) {
    clipBySlot(info.y >> 16);
  } else {
    clipBox = clip;
    clipRadii = vec4(0.0);
  }
  radii = cornerRadii;
  borderWidth = border.x;
  fill = toDisplay(fillInk);
  second = toDisplay(secondInk);
  shade = castsShadow || kind != 0u ? shadow : vec4(0.0);
}`,
  fragment: `${FRAGMENT}
flat in vec2 extent;
flat in uint kind;
flat in vec4 radii;
flat in float borderWidth;
flat in vec4 fill;
flat in vec4 second;
flat in vec4 shade;
in vec2 local;

void main() {
  float radius = min(max(cornerRadius(local, radii), 0.0), min(extent.x, extent.y));
  float edge = roundedBox(local, extent, radius);
  float inside = clamp(0.5 - edge * dpr, 0.0, 1.0);
  vec4 paint;
  if (kind == 4u) {
    float reach = dot(local / extent, local / extent);
    float left = max(0.0, 1.0 - reach);
    paint = fill * left * left;
  } else if (kind == 5u) {
    vec2 along = clamp(local / extent * 0.5 + 0.5, 0.0, 1.0);
    paint = mix(fill, second, shade.x > 0.5 ? along.y : along.x) * inside;
  } else {
    float rim = borderWidth > 0.01 ? clamp(inside - clamp(0.5 - (edge + borderWidth) * dpr, 0.0, 1.0), 0.0, 1.0) : 0.0;
    vec4 line = second * rim;
    paint = line + fill * max(inside - line.a, 0.0);
    if (shade.w > 0.0) {
      vec2 below = local - vec2(0.0, shade.y);
      float spread = roundedBox(below, extent, max(radius, min(shade.x, min(extent.x, extent.y))));
      paint += vec4(0.0, 0.0, 0.0, shade.w * (1.0 - smoothstep(-shade.x, shade.x * 1.6, spread))) * (1.0 - paint.a);
    }
  }
  color = dithered(paint * insideClip());
}`,
}

export const LETTERS = {
  vertex: `${VERTEX}
layout(location = 0) in vec4 rect;
layout(location = 1) in vec4 source;
layout(location = 2) in vec4 tint;
layout(location = 3) in vec4 pose;
layout(location = 4) in float slot;
flat out vec4 ink;
flat out float isMask;
out vec2 uv;

void main() {
  vec2 corner = unitCorner(gl_VertexID);
  vec2 point = rect.xy + corner * rect.zw - pose.xy;
  float c = cos(pose.z);
  float s = sin(pose.z);
  gl_Position = onScreen(pose.xy + vec2(point.x * c - point.y * s, point.x * s + point.y * c));
  clipBySlot(slot < 0.0 ? 0xFFFFFFFFu : uint(slot));
  uv = mix(source.xy, source.zw, corner);
  ink = tint;
  isMask = pose.w;
}`,
  fragment: `${FRAGMENT}
uniform sampler2D letters;
flat in vec4 ink;
flat in float isMask;
in vec2 uv;

void main() {
  vec4 drawn = texture(letters, uv);
  color = (isMask > 0.5 ? ink * drawn.a : drawn * ink.a) * insideClip();
}`,
}

export const STROKES = {
  vertex: `${VERTEX}
layout(location = 0) in vec4 ctrl;
layout(location = 1) in vec4 endAndWidth;
layout(location = 2) in vec4 arc;
layout(location = 3) in vec4 inkLight;
layout(location = 4) in uvec4 info;
flat out vec4 path;
flat out vec4 finish;
flat out vec4 span;
flat out vec4 ink;
flat out uvec4 how;

void main() {
  float pad = endAndWidth.z + 2.0;
  vec2 low = min(ctrl.xy, min(ctrl.zw, endAndWidth.xy)) - pad;
  vec2 high = max(ctrl.xy, max(ctrl.zw, endAndWidth.xy)) + pad;
  if (info.w == 2u) {
    low = ctrl.xy - endAndWidth.x - pad;
    high = ctrl.xy + endAndWidth.x + pad;
  }
  gl_Position = onScreen(mix(low, high, unitCorner(gl_VertexID)));
  clipBySlot(info.x);
  path = ctrl;
  finish = endAndWidth;
  span = arc;
  ink = toDisplay(inkLight);
  how = info;
}`,
  fragment: `${FRAGMENT}
flat in vec4 path;
flat in vec4 finish;
flat in vec4 span;
flat in vec4 ink;
flat in uvec4 how;
const float TURN = 6.2831853;

vec2 onCurve(float t) {
  float m = 1.0 - t;
  return m * m * path.xy + 2.0 * m * t * path.zw + t * t * finish.xy;
}

float nearestOnCurve(vec2 p) {
  float t = 0.5;
  for (int i = 0; i < 5; i++) {
    vec2 slope = 2.0 * (1.0 - t) * (path.zw - path.xy) + 2.0 * t * (finish.xy - path.zw);
    t = clamp(t - dot(onCurve(t) - p, slope) / (dot(slope, slope) + 1e-5), 0.0, 1.0);
  }
  return t;
}

vec2 onArc(float t) {
  float angle = path.z + (path.w - path.z) * t;
  return path.xy + finish.x * vec2(cos(angle), sin(angle));
}

float alongArc(vec2 p) {
  float sweep = path.w - path.z;
  float turned = mod((atan(p.y - path.y, p.x - path.x) - path.z) * sign(sweep), TURN);
  return sweep == 0.0 ? 0.0 : turned / abs(sweep);
}

void main() {
  bool isArc = how.w == 2u;
  float t = isArc ? alongArc(at) : nearestOnCurve(at);
  float distance = isArc ? abs(length(at - path.xy) - finish.x) : length(at - onCurve(t));
  bool isOutside = t < span.x || t > span.y;
  if ((how.z & 1u) != 0u) {
    float first = length(at - (isArc ? onArc(span.x) : onCurve(span.x)));
    float last = length(at - (isArc ? onArc(span.y) : onCurve(span.y)));
    distance = isOutside ? min(first, last) : min(distance, min(first, last));
    if (isOutside) t = first <= last ? span.x : span.y;
  } else if (isOutside) {
    distance = 1e6;
  }
  float cover = clamp((finish.z - distance) * dpr + 0.5, 0.0, 1.0);
  if (span.z > 0.01) {
    float fade = clamp((t - span.x) * max(finish.w * dpr, 1e-3) / span.z, 0.0, 1.0);
    cover *= fade * fade;
  }
  if ((how.z & 16u) != 0u && span.w > 0.01 && fract(t * finish.w / span.w) > float(how.y) / 255.0) cover = 0.0;
  color = dithered(ink * cover * insideClip());
}`,
}
