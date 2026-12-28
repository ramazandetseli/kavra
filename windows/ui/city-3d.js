// The city in three dimensions. The houses are put together from the parts that city/parts.py models in Blender; every part is drawn once for all
// of its copies. The light, the windows, the fog and the smoke are worked out here, on the graphics card, and only while the window is in front.
"use strict"
window.CityWorld = async (front, { soft = false, copy = false } = {}) => {
// Not every Mac puts such a canvas on the screen. There it is drawn out of sight, and each picture is copied to a plain one.
const canvas = copy ? document.createElement("canvas") : front, page = copy ? front.getContext("2d", { alpha: false }) : null
if (copy) canvas.addEventListener("webglcontextlost", () => front.dispatchEvent(new Event("webglcontextlost")))
const context = canvas.getContext("webgl2", { antialias: false, alpha: false, powerPreference: "low-power", failIfMajorPerformanceCaveat: !soft })
if (!context) return null
// Drawn by the processor instead of a graphics card it would only warm the computer.
const card = context.getExtension("WEBGL_debug_renderer_info"); if (!soft && card && /swiftshader|llvmpipe|basic render|software/i.test(context.getParameter(card.UNMASKED_RENDERER_WEBGL))) { context.getExtension("WEBGL_lose_context")?.loseContext(); return null }
const { parts, reliefs, maps, data } = window.cityParts, T = window.THREE, F = .17
const seeded = text => { let seed = 7; for (const sign of text) seed = Math.imul(seed ^ sign.charCodeAt(), 16777619) >>> 0; return () => (seed = Math.imul(seed ^ seed >>> 15, 2246822519) + 0x9e3779b9 >>> 0, (seed ^ seed >>> 13) >>> 0) / 4294967296 }
const clamp = (value, low = 0, high = 1) => Math.max(low, Math.min(high, value)), mix = (a, b, part) => a + (b - a) * part, soften = value => value * value * (3 - 2 * value)
const colour = (hex, more = 1) => { const one = new T.Color(hex); return [one.r * more, one.g * more, one.b * more] }

const view = new T.WebGLRenderer({ canvas, context })
view.autoClear = false; view.toneMapping = T.NoToneMapping; view.outputColorSpace = T.LinearSRGBColorSpace
view.shadowMap.enabled = true; view.shadowMap.type = T.PCFShadowMap; view.shadowMap.autoUpdate = false

// ---- what Blender made
const bytes = Uint8Array.from(atob(data), sign => sign.charCodeAt()).buffer
const linear = Float32Array.from({ length: 256 }, (_, at) => { const part = at / 255; return part <= .04045 ? part / 12.92 : ((part + .055) / 1.055) ** 2.4 })
const shapes = {}
for (const [name, { n, i, low, size, at }] of Object.entries(parts)) {
  let from = at; const take = (Type, count) => { const all = new Type(bytes, from, count); from += Math.ceil(all.byteLength / 4) * 4; return all }
  const spots = take(Uint16Array, n * 3), normals = take(Int8Array, n * 4), colours = take(Uint8Array, n * 4), stuff = take(Uint8Array, n * 4), order = take(Uint16Array, i)
  const shape = shapes[name] = new T.BufferGeometry()
  shape.setAttribute("position", new T.BufferAttribute(Float32Array.from(spots, (value, at) => value / 65535 * size[at % 3] + low[at % 3]), 3))
  shape.setAttribute("normal", new T.BufferAttribute(Float32Array.from({ length: n * 3 }, (_, at) => normals[Math.floor(at / 3) * 4 + at % 3] / 127), 3))
  shape.setAttribute("aColour", new T.BufferAttribute(Float32Array.from(colours, (value, at) => at % 4 === 3 ? value / 255 : linear[value]), 4))
  shape.setAttribute("aStuff", new T.BufferAttribute(Float32Array.from(stuff, (value, at) => at % 4 < 2 ? value / 255 : value), 4))
  shape.setIndex(new T.BufferAttribute(order, 1))
}
const picture = async (name, size) => {
  const image = new Image(); image.src = maps[name]; await image.decode()
  const sheet = Object.assign(document.createElement("canvas"), { width: size, height: size }), pen = sheet.getContext("2d", { willReadFrequently: true })
  pen.translate(0, size); pen.scale(1, -1); pen.drawImage(image, 0, 0, size, size); return pen.getImageData(0, 0, size, size).data
}
const tidy = map => { map.wrapS = map.wrapT = T.RepeatWrapping; map.magFilter = T.LinearFilter; map.minFilter = T.LinearMipmapLinearFilter; map.generateMipmaps = true; map.anisotropy = 4; map.needsUpdate = true; return map }
const layers = reliefs.slice(1), all = new Uint8Array(256 * 256 * 4 * layers.length)
for (const [at, name] of layers.entries()) all.set(await picture(name, 256), at * 256 * 256 * 4)
const relief = tidy(new T.DataArrayTexture(all, 256, 256, layers.length)), ocean = tidy(new T.DataTexture(await picture("sea", 256), 256, 256))

// ---- the one material of everything that stands on the island
const now = { uTime: { value: 0 }, uNight: { value: 0 }, uSnow: { value: 0 }, uClip: { value: -99 }, uRelief: { value: relief } }
const NOISE = /* glsl */`
float hash(vec3 p) { p = fract(p * .1031); p += dot(p, p.zyx + 31.32); return fract((p.x + p.y) * p.z); }
float mist(vec3 p) { vec3 i = floor(p), f = fract(p); f = f * f * (3. - 2. * f);
  return mix(mix(mix(hash(i), hash(i + vec3(1, 0, 0)), f.x), mix(hash(i + vec3(0, 1, 0)), hash(i + vec3(1, 1, 0)), f.x), f.y), mix(mix(hash(i + vec3(0, 0, 1)), hash(i + vec3(1, 0, 1)), f.x), mix(hash(i + vec3(0, 1, 1)), hash(i + vec3(1, 1, 1)), f.x), f.y), f.z); }
float cloud(vec3 p) { return mist(p) * .5 + mist(p * 2.03) * .27 + mist(p * 4.1) * .15 + mist(p * 8.3) * .08; }`
const matter = new T.MeshStandardMaterial({ color: 0xffffff, roughness: 1, metalness: 1 })
matter.customProgramCacheKey = () => "city"
matter.onBeforeCompile = shader => {
  Object.assign(shader.uniforms, now)
  shader.vertexShader = shader.vertexShader.replace("#include <common>", `#include <common>
attribute vec4 aColour, aStuff, iColour, iGlow;
varying vec4 vColour, vStuff, vTint, vGlow; varying vec3 vPlace, vAcross, vUpward, vFace, vOwn; varying vec2 vMap;
uniform float uTime;`).replace("#include <begin_vertex>", `#include <begin_vertex>
vColour = aColour; vStuff = aStuff; vTint = iColour; vGlow = iGlow; vOwn = position;
if (abs(aStuff.w - 5.) < .5) transformed.z += sin(position.x * 26. - uTime * 6. + iColour.w * 9.) * .09 * position.x + sin(position.x * 11. - uTime * 3.7) * .1 * position.x;
if (abs(aStuff.w - 6.) < .5) transformed.x += sin(uTime * 1.3 + iColour.w * 20. + position.y * 9.) * .012 * position.y;
vec3 face = normalize(mat3(modelMatrix * instanceMatrix) * (normal / vec3(dot(instanceMatrix[0].xyz, instanceMatrix[0].xyz), dot(instanceMatrix[1].xyz, instanceMatrix[1].xyz), dot(instanceMatrix[2].xyz, instanceMatrix[2].xyz))));
vPlace = (modelMatrix * instanceMatrix * vec4(transformed, 1.)).xyz; vFace = face;
vAcross = abs(face.y) > .96 ? vec3(1, 0, 0) : normalize(cross(vec3(0, 1, 0), face)); vUpward = cross(face, vAcross); vMap = vec2(dot(vPlace, vAcross), dot(vPlace, vUpward));`)
  shader.fragmentShader = shader.fragmentShader.replace("#include <common>", `#include <common>
varying vec4 vColour, vStuff, vTint, vGlow; varying vec3 vPlace, vAcross, vUpward, vFace, vOwn; varying vec2 vMap;
uniform float uTime, uNight, uSnow, uClip; uniform mediump sampler2DArray uRelief; ${NOISE}
float sort, wear, snow, shines;`).replace("#include <color_fragment>", `if (vPlace.y < uClip) discard;
sort = floor(vStuff.z + .5); shines = floor(vStuff.w + .5); wear = cloud(vPlace * 5.); float fine = mist(vPlace * 70.);
vec3 own = vColour.rgb * mix(vec3(1), vTint.rgb, vColour.a);
if (sort == 1. || sort == 3.) own *= mix(.8, 1.1, wear) * mix(.93, 1.05, fine) * mix(.82, 1., smoothstep(0., .16, vPlace.y));
if (sort == 2.) own *= mix(.62, 1.25, hash(vec3(floor(vMap.x * 16. + .5 * mod(floor(vMap.y * 16.), 2.)), floor(vMap.y * 16.), 3.))) * mix(.8, 1.1, wear);
if (sort == 4.) own *= mix(vec3(.62, .75, .6), vec3(1.28, 1.16, .85), wear) * mix(.75, 1.2, fine);
if (sort == 5.) own *= mix(.72, 1.12, wear) * mix(.8, 1.18, mist(vPlace * 160.));
if (sort == 6.) own *= mix(.65, 1.15, mist(vPlace * vec3(90, 12, 90)));
snow = uSnow * smoothstep(.45, .8, vFace.y + (wear - .5) * .5) * step(.5, sort + (shines > 0. ? 0. : 1.)) * step(shines, .5) ;
if (shines == 6.) snow = uSnow * smoothstep(.2, .75, vFace.y + (fine - .5) * .6);
if (sort == 5. && vPlace.y < .04) snow *= .35 * smoothstep(.45, .7, wear);
diffuseColor.rgb = mix(own, vec3(.86, .9, .96), snow);`).replace("#include <roughnessmap_fragment>", `float roughnessFactor = vStuff.x;
if (sort > 0.) roughnessFactor = clamp(roughnessFactor + (wear - .5) * .35, .05, 1.);
if (sort == 5. && vPlace.y < .04) roughnessFactor = mix(.32, .95, smoothstep(.38, .56, wear));
roughnessFactor = mix(roughnessFactor, .7, snow);`).replace("#include <metalnessmap_fragment>", "float metalnessFactor = vStuff.y * (1. - snow);")
.replace("#include <normal_fragment_maps>", `if (sort > 0.) {
float often = sort == 1. ? 1. / .68 : sort == 2. ? 2. : sort == 3. ? 1.7 : sort == 4. ? 3. : sort == 5. ? 2.4 : 5.;
vec3 bump = texture(uRelief, vec3(vMap * often, sort - 1.)).xyz * 2. - 1.; float far = 1. / (1. + dot(vViewPosition, vViewPosition) * .004);
bump.xy *= (sort == 1. ? .7 : sort == 3. ? .8 : 1.) * (1. - snow * .75) * mix(.45, 1., far);
normal = normalize(mat3(viewMatrix) * (vAcross * bump.x + vUpward * bump.y) + normal * bump.z); }`)
.replace("#include <emissivemap_fragment>", `if (shines == 1.) {
// A room behind the glass: a lamp somewhere in it, a curtain on some, a blind on others.
float who = vTint.w, side = abs(vOwn.x) / .05; vec2 in_room = vec2(vOwn.x, vOwn.y);
float curtain = smoothstep(.35 + .5 * fract(who * 7.), .4 + .5 * fract(who * 7.), side), folds = .8 + .2 * sin(vOwn.x * 520.);
float blind = step(.72, fract(who * 13.)) * step(.05 + .08 * fract(who * 29.), in_room.y) * (.55 + .45 * step(.5, fract(in_room.y * 130.)));
float lampy = .5 + .9 * exp(-dot(in_room - vec2((fract(who * 3.) - .5) * .06, .1), in_room - vec2((fract(who * 3.) - .5) * .06, .1)) * 900.);
vec3 room = vGlow.rgb * vGlow.w * lampy * mix(1., .55 * folds, curtain) * mix(1., .45, blind) * mix(.85, 1.15, fract(who * 17.));
totalEmissiveRadiance += room * mix(.75, 2.3, uNight); }
else if (shines == 2.) totalEmissiveRadiance += vTint.rgb * mix(1.1, 3.2, uNight);
else if (shines == 3.) totalEmissiveRadiance += vColour.rgb * uNight * 9.;
else if (shines == 4.) totalEmissiveRadiance += vColour.rgb * (.4 + 9. * pow(max(0., sin(uTime * 2.4 + vPlace.x * 3.)), 12.));`)
}
const stage = new T.Scene(), island = new T.Group(); stage.add(island)

// ---- light and sky
const sun = new T.DirectionalLight(0xffffff, 3), air = new T.HemisphereLight(0xffffff, 0x667755, .5); stage.add(sun, sun.target, air)
sun.castShadow = true; sun.shadow.mapSize.set(1536, 1536); sun.shadow.bias = -.0004; sun.shadow.normalBias = .012; sun.shadow.radius = 2.2
const heaven = { uSun: { value: new T.Vector3() }, uUp: { value: new T.Vector3() }, uLow: { value: new T.Vector3() }, uWarm: { value: new T.Vector3() }, uDusk: { value: 0 }, uBare: { value: 0 }, uNight: now.uNight, uTime: now.uTime }
const sky = new T.Mesh(new T.SphereGeometry(1, 48, 32), new T.ShaderMaterial({ side: T.BackSide, depthWrite: false, depthTest: false, uniforms: heaven,
  vertexShader: `varying vec3 way; void main() { way = position; vec4 at = projectionMatrix * mat4(mat3(viewMatrix)) * vec4(position, 1.); gl_Position = at.xyww; }`,
  fragmentShader: `varying vec3 way; uniform vec3 uSun, uUp, uLow, uWarm; uniform float uDusk, uNight, uBare, uTime; ${NOISE}
void main() { vec3 d = normalize(way); float high = clamp(d.y, 0., 1.), near = max(0., dot(d, uSun));
vec3 c = mix(uLow, uUp, pow(high, .55)); c += uWarm * (pow(near, 5.) * .55 + pow(near, 40.) * .8) * (1. - uNight * .75);
if (uBare < .5) { c += mix(uWarm * 14., vec3(1.5, 1.6, 1.9), uNight) * smoothstep(.99935, .9996, near) * (uNight > .5 ? .7 + .5 * mist(d * 60.) : 1.);
  float s = hash(floor(d * 210.)); c += vec3(.9, .95, 1.) * step(.9972, s) * uNight * smoothstep(0., .25, d.y) * (.35 + .65 * sin(uTime * 2. + s * 9e3) * .5 + .3); }
if (d.y > .015) { vec2 p = d.xz / (d.y + .12); float k = smoothstep(.5, .82, cloud(vec3(p * 1.5 + uTime * .004, 4.))) * smoothstep(.015, .2, d.y); c = mix(c, mix(uLow * 1.15 + uWarm * (.12 + near * .5), uUp * 1.6 + .015, uNight), k * .62); }
gl_FragColor = vec4(c, 1.); }` }))
sky.frustumCulled = false; sky.renderOrder = -10; stage.add(sky)
const studio = new T.Scene(), dome = new T.Mesh(sky.geometry, sky.material); dome.frustumCulled = false; studio.add(dome)
const mirror = new T.PMREMGenerator(view); let around = null

// ---- the sea, with a mirror image of the island in it
const LEVEL = -.24, still = new T.WebGLRenderTarget(4, 4, { type: T.HalfFloatType, generateMipmaps: false }), under = new T.PerspectiveCamera()
const wet = { uMirror: { value: still.texture }, uInto: { value: new T.Matrix4() }, uOcean: { value: ocean }, uDeep: { value: new T.Vector3() }, uShore: { value: new T.Vector3() }, uSize: { value: 7 }, uGlint: { value: new T.Vector3() }, uSun: heaven.uSun, uTime: now.uTime, uSnow: now.uSnow }
const sea = new T.Mesh(new T.PlaneGeometry(400, 400).rotateX(-Math.PI / 2), new T.ShaderMaterial({ uniforms: wet,
  vertexShader: `varying vec3 at; varying vec4 seen; uniform mat4 uInto; void main() { at = (modelMatrix * vec4(position, 1.)).xyz; seen = uInto * vec4(at, 1.); gl_Position = projectionMatrix * viewMatrix * vec4(at, 1.); }`,
  fragmentShader: `varying vec3 at; varying vec4 seen; uniform sampler2D uMirror, uOcean; uniform vec3 uDeep, uShore, uSun, uGlint; uniform float uSize, uTime; ${NOISE}
void main() { vec3 eye = cameraPosition - at; float far = length(eye); eye /= far;
vec3 a = texture2D(uOcean, at.xz * .21 + uTime * vec2(.011, .007)).xyz * 2. - 1., b = texture2D(uOcean, at.zx * .47 - uTime * vec2(.013, .017)).xyz * 2. - 1., c = texture2D(uOcean, at.xz * .043 + uTime * .003).xyz * 2. - 1.;
vec2 tilt = (a.xy * .5 + b.xy * .45 + c.xy * .4) * mix(1., .35, clamp(far / 60., 0., 1.)); vec3 n = normalize(vec3(tilt.x * .42, 1., tilt.y * .42));
vec2 spot = seen.xy / seen.w + n.xz * .06; vec3 image = texture2D(uMirror, spot).rgb;
float bare = pow(1. - max(0., dot(eye, n)), 4.) * .88 + .055; vec2 q = abs(at.xz) - uSize * .5 - .1; float off = length(max(q, 0.)) + min(max(q.x, q.y), 0.);
vec3 body = mix(uShore, uDeep, 1. - exp(-off * 1.5)); body *= .8 + .4 * cloud(vec3(at.xz * .5, uTime * .03));
vec3 light = mix(body, image, clamp(bare * 1.35, 0., 1.)); float glint = pow(max(0., dot(reflect(-eye, normalize(vec3(tilt.x * .2, 1., tilt.y * .2))), uSun)), 180.); light += uGlint * glint * 1.6;
float foam = smoothstep(.34, 0., off + (cloud(vec3(at.xz * 7., uTime * .25)) - .5) * .55 + sin(uTime * .9 + at.x + at.z) * .04); light = mix(light, (uShore + .25) * 1.7, foam * .55);
gl_FragColor = vec4(light, 1.); }` }))
sea.position.y = LEVEL; sea.frustumCulled = false; stage.add(sea)

// ---- smoke, sparks, fireflies and snow: all in one, moved by the graphics card
const dust = { uTime: now.uTime, uNight: now.uNight, uTall: { value: 800 }, uDay: { value: new T.Vector3(1, 1, 1) } }
const specks = new T.Points(new T.BufferGeometry(), new T.ShaderMaterial({ uniforms: dust, transparent: true, depthWrite: false, blending: 5, blendSrc: 201, blendDst: 205, blendEquation: 100,
  vertexShader: `attribute vec4 aWay, aKind; uniform float uTime, uTall, uNight; uniform vec3 uDay; varying vec4 vPaint; varying float vSoft;
void main() { float kind = aKind.x, age = fract(uTime / aKind.y + aKind.z), t = age * aKind.y; vec3 p = position; float size = aKind.w; vSoft = 1.;
if (kind < .5) { p += aWay.xyz * t + vec3(sin(t * .8 + aKind.z * 40.), 0., cos(t * .7 + aKind.z * 50.)) * .05 * t * .5; p.x += t * t * .012; size *= 1. + age * 3.6; float a = smoothstep(0., .12, age) * (1. - age) * .3; vPaint = vec4(uDay * a, a); }
else if (kind < 1.5) { p += aWay.xyz * t; p.y -= .55 * t * t; float a = (1. - age) * step(age, .8); vPaint = vec4(vec3(1., .55, .16) * 14. * a, 0.); vSoft = 3.; }
else if (kind < 2.5) { p += vec3(sin(uTime * aWay.x + aKind.z * 30.), sin(uTime * aWay.y + aKind.z * 70.) * .5, cos(uTime * aWay.z + aKind.z * 50.)) * .22; float a = pow(max(0., sin(uTime * 1.7 + aKind.z * 60.)), 2.) * uNight; vPaint = vec4(vec3(.75, 1., .3) * 4. * a, 0.); vSoft = 2.; }
else { p.y -= t * aWay.y; p.x += sin(t * 1.1 + aKind.z * 30.) * .16 + t * aWay.x; p.z += cos(t * .9 + aKind.z * 44.) * .16; float a = .8 * smoothstep(0., .08, age) * smoothstep(1., .92, age); vPaint = vec4((uDay * .9 + .12) * a, a); vSoft = 1.6; }
vec4 at = viewMatrix * vec4(p, 1.); gl_Position = projectionMatrix * at; gl_PointSize = clamp(size * uTall / -at.z, 1., 160.); }`,
  fragmentShader: `varying vec4 vPaint; varying float vSoft; void main() { float far = length(gl_PointCoord - .5) * 2.; float a = pow(max(0., 1. - far * far), vSoft); gl_FragColor = vPaint * a; }` }))
specks.frustumCulled = false; specks.renderOrder = 5; stage.add(specks)

// ---- pools of light on the ground at night
const poolShape = new T.PlaneGeometry(1, 1).rotateX(-Math.PI / 2)
const poolPaint = new T.ShaderMaterial({ uniforms: { uNight: now.uNight }, transparent: true, depthWrite: false, blending: 5, blendSrc: 208, blendDst: 201, blendEquation: 100, polygonOffset: true, polygonOffsetFactor: -2, polygonOffsetUnits: -2,
  vertexShader: `attribute vec4 iColour; varying vec2 at; varying vec3 tint; void main() { at = uv * 2. - 1.; tint = iColour.rgb; gl_Position = projectionMatrix * viewMatrix * instanceMatrix * vec4(position, 1.); }`,
  fragmentShader: `varying vec2 at; varying vec3 tint; uniform float uNight; void main() { float a = max(0., 1. - dot(at, at)); gl_FragColor = vec4(tint * pow(a, 1.6) * uNight * 15., 1.); }` })

// ---- after the scene: fog with the light in it, glow, and the look of a lens
const screen = new T.PerspectiveCamera(), sheet = new T.BufferGeometry(); sheet.setAttribute("position", new T.BufferAttribute(new Float32Array([-1, -1, 0, 3, -1, 0, -1, 3, 0]), 3)); sheet.setAttribute("uv", new T.BufferAttribute(new Float32Array([0, 0, 2, 0, 0, 2]), 2))
const pass = (uniforms, fragmentShader) => { const mesh = new T.Mesh(sheet, new T.ShaderMaterial({ uniforms, fragmentShader: "varying vec2 at;\n" + fragmentShader, vertexShader: "varying vec2 at; void main() { at = uv; gl_Position = vec4(position.xy, 0., 1.); }", depthTest: false, depthWrite: false, blending: T.NoBlending })); mesh.frustumCulled = false; const room = new T.Scene(); room.add(mesh); return { uniforms, onto(target) { view.setRenderTarget(target); view.render(room, screen) } } }
const film = () => new T.WebGLRenderTarget(4, 4, { type: T.HalfFloatType, depthBuffer: false })
const shot = new T.WebGLRenderTarget(4, 4, { type: T.HalfFloatType, samples: 4 }); shot.depthTexture = new T.DepthTexture(4, 4, T.UnsignedIntType)
const hazy = film(), glows = [film(), film(), film(), film(), film()]
const haze = pass({ uDepth: { value: shot.depthTexture }, uShadow: { value: null }, uShade: { value: new T.Matrix4() }, uBack: { value: new T.Matrix4() }, uEye: { value: new T.Vector3() }, uSun: heaven.uSun, uBeam: { value: new T.Vector3() }, uAir: { value: new T.Vector3() }, uTown: { value: new T.Vector3() }, uFar: { value: new T.Vector3() }, uThick: { value: .1 }, uSize: wet.uSize, uTime: now.uTime },
`uniform sampler2D uDepth; uniform sampler2DShadow uShadow; uniform mat4 uShade, uBack; uniform vec3 uEye, uSun, uBeam, uAir, uTown, uFar; uniform float uThick, uSize, uTime; ${NOISE}
void main() { float depth = texture2D(uDepth, at).x; vec4 p = uBack * vec4(at * 2. - 1., depth * 2. - 1., 1.); p /= p.w; vec3 way = p.xyz - uEye; float far = length(way); way /= far;
// Only where the fog lies: from its upper edge down to what is seen.
float top = 2.6, a = uEye.y > top ? (top - uEye.y) / min(way.y, -1e-4) : 0., b = min(far, 60.); if (uEye.y > top && way.y > -1e-4) a = b;
float reach = max(0., b - a), jitter = fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(.06711056, .00583715)))), step_ = reach / 18.;
float turn = dot(way, uSun), phase = .35 + 1.7 * pow(max(0., turn * .5 + .5), 5.); vec3 light = vec3(0.); float left = 1.;
for (int i = 0; i < 18; i++) { vec3 q = uEye + way * (a + (float(i) + jitter) * step_); float high = max(0., q.y + .24);
  float thick = uThick * exp(-high * 2.1) * smoothstep(.28, .8, mist(q * vec3(.9, 1.6, .9) + vec3(uTime * .05, 0., uTime * .03)) * .65 + mist(q * 2.6 - uTime * .04) * .35) * 2.2 + uThick * .05 * exp(-high * .7);
  vec4 s = uShade * vec4(q, 1.); float lit = 1.; if (s.x > 0. && s.x < 1. && s.y > 0. && s.y < 1. && s.z < 1.) lit = texture(uShadow, vec3(s.xy, s.z - .001));
  float town = exp(-high * 1.6) * smoothstep(uSize * .62, uSize * .2, length(q.xz)); float fade = exp(-thick * step_ * 1.5);
  light += left * (1. - fade) * (uBeam * lit * phase + uAir + uTown * town); left *= fade; }
float away = depth >= 1. ? 0. : 1. - exp(-pow(max(0., far - 17.) / 42., 1.35)); gl_FragColor = vec4(mix(light, uFar * (.72 + 1.1 * pow(max(0., turn * .5 + .5), 3.)), away), left * (1. - away)); }`)
const bright = pass({ uFilm: { value: shot.texture }, uDot: { value: new T.Vector2() } }, `uniform sampler2D uFilm; uniform vec2 uDot; vec3 get(vec2 o) { vec3 c = min(texture2D(uFilm, at + o * uDot).rgb, vec3(24.)); float l = max(c.r, max(c.g, c.b)); return c * smoothstep(1., 2.4, l) / (1. + l * .12); } void main() { gl_FragColor = vec4((get(vec2(-1, -1)) + get(vec2(1, -1)) + get(vec2(-1, 1)) + get(vec2(1, 1))) * .25, 1.); }`)
const shrink = pass({ uFilm: { value: null }, uDot: { value: new T.Vector2() } }, `uniform sampler2D uFilm; uniform vec2 uDot; void main() { vec3 c = texture2D(uFilm, at).rgb * 4.; for (int i = 0; i < 4; i++) c += texture2D(uFilm, at + (vec2(i & 1, i >> 1) * 2. - 1.) * uDot).rgb; gl_FragColor = vec4(c / 8., 1.); }`)
const grow = pass({ uFilm: { value: null }, uOver: { value: null }, uDot: { value: new T.Vector2() } }, `uniform sampler2D uFilm, uOver; uniform vec2 uDot; void main() { vec3 c = vec3(0.); for (int i = 0; i < 4; i++) { vec2 o = (vec2(i & 1, i >> 1) * 2. - 1.) * uDot; c += texture2D(uFilm, at + o).rgb * 2.; c += texture2D(uFilm, at + vec2(i < 2 ? (i == 0 ? 2. : -2.) : 0., i < 2 ? 0. : (i == 2 ? 2. : -2.)) * uDot).rgb; } gl_FragColor = vec4(c / 12. + texture2D(uOver, at).rgb, 1.); }`)
const lens = pass({ uFilm: { value: shot.texture }, uHaze: { value: hazy.texture }, uGlow: { value: null }, uDot: { value: new T.Vector2() }, uOpen: { value: 1 }, uNight: now.uNight }, `uniform sampler2D uFilm, uHaze, uGlow; uniform vec2 uDot; uniform float uOpen, uNight;
vec3 curve(vec3 x) { x = mat3(.84248, .04233, .04238, .07843, .87847, .07843, .07922, .07917, .87914) * x; x = clamp((log2(max(x, 1e-6)) + 12.47393) / 16.5, 0., 1.); vec3 b = x * x, c = b * b; x = 15.5 * c * b - 40.14 * c * x + 31.96 * c - 6.868 * b * x + .4298 * b + .1191 * x - .00232;
float l = dot(x, vec3(.2126, .7152, .0722)); x = l + (pow(max(x, 0.), vec3(1.3)) - l) * 1.36; return mat3(1.19688, -.0529, -.05297, -.09802, 1.1519, -.09804, -.09903, -.09896, 1.15107) * x; }
void main() { vec4 h = vec4(0.); for (int i = 0; i < 4; i++) h += texture2D(uHaze, at + (vec2(i & 1, i >> 1) - .5) * uDot * 1.6) * .25;
vec3 c = texture2D(uFilm, at).rgb * h.a + h.rgb + texture2D(uGlow, at).rgb * mix(.045, .11, uNight); vec2 m = at - .5; c *= 1. - dot(m, m) * .42; c = curve(c * uOpen);
gl_FragColor = vec4(c + (fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(.06711056, .00583715)))) - .5) / 255., 1.); }`)

// ---- putting the island together. A pile holds all copies of one part.
const piles = {}, moving = [], white = [1, 1, 1], dark = [0, 0, 0, 0]
const pile = name => piles[name] ??= { places: [], tints: [], glows: [], room: 0, mesh: null }
/// Puts a copy of a part somewhere: turned around the upright axis, and stretched.
function put(name, x, y, z, turn = 0, a = 1, b = a, c = a, tint = white, who = 0, glow = dark) {
  const one = pile(name), cos = Math.cos(turn), sin = Math.sin(turn)
  one.places.push(cos * a, 0, -sin * a, 0, 0, b, 0, 0, sin * c, 0, cos * c, 0, x, y, z, 1); one.tints.push(...tint, who); one.glows.push(...glow)
  return one.tints.length / 4 - 1
}
function settle() {
  for (const [name, one] of Object.entries(piles)) {
    const many = one.tints.length / 4
    if (many > one.room) {
      if (one.mesh) { island.remove(one.mesh); one.mesh.geometry.dispose(); one.mesh.dispose() }
      one.room = Math.ceil(many * 1.4) + 4; const shape = new T.BufferGeometry(), base = name === "pool of light" ? poolShape : shapes[name]
      for (const [part, values] of Object.entries(base.attributes)) shape.setAttribute(part, values.clone()); shape.setIndex(base.index)
      shape.setAttribute("iColour", new T.InstancedBufferAttribute(new Float32Array(one.room * 4), 4)); shape.setAttribute("iGlow", new T.InstancedBufferAttribute(new Float32Array(one.room * 4), 4))
      one.mesh = new T.InstancedMesh(shape, name === "pool of light" ? poolPaint : matter, one.room); one.mesh.frustumCulled = false; one.mesh.castShadow = one.mesh.receiveShadow = name !== "pool of light"; if (name.startsWith("hill")) one.mesh.castShadow = false; if (name === "pool of light") one.mesh.renderOrder = 2; island.add(one.mesh)
    }
    if (one.mesh) { one.mesh.count = many; one.mesh.visible = many > 0; one.mesh.instanceMatrix.array.set(one.places); one.mesh.instanceMatrix.needsUpdate = true; const { iColour, iGlow } = one.mesh.geometry.attributes; iColour.array.set(one.tints); iGlow.array.set(one.glows); iColour.needsUpdate = iGlow.needsUpdate = true }
  }
}
const spin = new T.Matrix4(), tip = new T.Matrix4()
function move(name, at, x, y, z, turn = 0, lean = 0, tall = 1) { spin.makeRotationY(turn); if (lean) spin.multiply(tip.makeRotationZ(lean)); if (tall !== 1) spin.multiply(tip.makeScale(1, tall, 1)); spin.setPosition(x, y, z); const { mesh } = piles[name]; mesh.setMatrixAt(at, spin); mesh.instanceMatrix.needsUpdate = true }
const shine = (x, z, wide, tint, y = .034) => put("pool of light", x, y, z, 0, wide, 1, wide, tint)

const wallColours = ["#7d73a8", "#b9614f", "#d9b48c", "#6b93ab", "#7fa38d", "#ebe6e0"], lightColours = ["#ffc871", "#86c2ff", "#ff93bd", "#9df0ac"]
const signs = [], paper = new Map()
function letters(text, tint, secret, wide) {
  const key = text + tint + secret; if (paper.has(key)) return paper.get(key)
  const sheet = Object.assign(document.createElement("canvas"), { width: 512, height: 96 }), pen = sheet.getContext("2d"); pen.fillStyle = "#fff"
  if (secret) { pen.beginPath(); pen.roundRect(150, 38, 212, 20, 10); pen.fill() } else { let size = 60; do pen.font = `600 ${size -= 3}px system-ui, "Segoe UI", sans-serif`; while (pen.measureText(text).width > 480 && size > 22); pen.textAlign = "center"; pen.textBaseline = "middle"; pen.fillText(text, 256, 51) }
  const flat = pen.getImageData(0, 0, 512, 96).data, grey = new Uint8Array(512 * 96); for (let at = 0; at < grey.length; at++) grey[(95 - Math.floor(at / 512)) * 512 + at % 512] = flat[at * 4 + 3]
  const map = new T.DataTexture(grey, 512, 96, T.RedFormat); map.magFilter = T.LinearFilter; map.minFilter = T.LinearMipmapLinearFilter; map.generateMipmaps = true; map.needsUpdate = true
  const ink = new T.ShaderMaterial({ transparent: true, depthWrite: false, uniforms: { uText: { value: map }, uTint: { value: new T.Vector3(...colour(tint)) }, uWide: { value: wide / .907 }, uNight: now.uNight, uClip: now.uClip }, vertexShader: "varying vec2 at; varying float high; void main() { at = uv; vec4 p = modelMatrix * vec4(position, 1.); high = p.y; gl_Position = projectionMatrix * viewMatrix * p; }", fragmentShader: "varying vec2 at; varying float high; uniform sampler2D uText; uniform vec3 uTint; uniform float uNight, uClip, uWide; void main() { if (high < uClip) discard; float a = texture2D(uText, vec2((at.x - .5) * uWide + .5, at.y)).r; gl_FragColor = vec4(uTint * mix(1.6, 5., uNight), a); }" })
  if (paper.size > 80) { for (const old of paper.values()) { old.uniforms.uText.value.dispose(); old.dispose() } paper.clear() }
  paper.set(key, ink); return ink
}
const plate = new T.PlaneGeometry(1, .17)

/// The four walls of a house, floor by floor and window by window.
function walls(cx, cz, wide, deep, y, levels, about, ground = false) {
  for (let side = 0; side < 4; side++) {
    const turn = side * Math.PI / 2, long = side % 2 ? deep : wide, half = (side % 2 ? wide : deep) / 2, many = Math.max(1, Math.round(long / .16)), stretch = long / many / .16, door = Math.floor(many / 2)
    const balconies = about.dice() < .45 ? Math.floor(about.dice() * many) : -1
    for (let level = 0; level < levels; level++) for (let at = 0; at < many; at++) {
      const off = (at + .5) * long / many - long / 2, first = ground && level === 0
      put(first ? side < 2 && at === door ? "door" : about.shop ? "shop" : "bay" : level > 0 && (at === balconies || at === many - 1 - balconies) && about.balconies ? "balcony" : "bay",
        cx + off * Math.cos(turn) + half * Math.sin(turn), y + level * F, cz - off * Math.sin(turn) + half * Math.cos(turn), turn, stretch, 1, 1, about.tint, about.dice(), about.pane(first && about.shop))
    }
    put("corner", cx + long / 2 * Math.cos(turn) + half * Math.sin(turn), y, cz - long / 2 * Math.sin(turn) + half * Math.cos(turn), turn, 1, levels, 1, about.tint)
  }
  put("body", cx, y, cz, 0, wide - .012, levels * F, deep - .012, about.tint)
}
function lid(cx, cz, wide, deep, y, tint) {
  put("slab", cx, y - .006, cz, 0, wide + .05, .02, deep + .05, tint); put("deck", cx, y + .012, cz, 0, wide - .01, .01, deep - .01, tint)
  for (let side = 0; side < 4; side++) { const turn = side * Math.PI / 2, half = (side % 2 ? wide : deep) / 2; put("coping", cx + half * Math.sin(turn), y + .012, cz + half * Math.cos(turn), turn, (side % 2 ? deep : wide) + .03, 1, 1, tint) }
}
const green = (x, y, z, size, dice) => put(dice() < .28 ? "pine" : dice() < .5 ? "tree" : "oak", x, y, z, dice() * 7, size * (.85 + dice() * .35), size * (.85 + dice() * .4), size * (.85 + dice() * .35), white, dice())

function build(house, half, puffs) {
  const dice = seeded(house.key || "own"), tint = colour(wallColours[house.wall] ?? wallColours[0]), lamp = colour(lightColours[house.light] ?? lightColours[0]), lit = house.asleep ? .03 : mix(.16, .66, now.uNight.value)
  const cx = house.x + .5 - half, cz = house.y + .5 - half, base = .03, { levels } = house
  const about = { tint, dice, shop: true, balconies: true, pane: shop => { const on = dice() < (shop && !house.asleep ? mix(.3, .92, now.uNight.value) : lit) ? 1 : 0; return [...lamp, on * (shop ? 1.15 : .75 + dice() * .5)] } }
  let top = base, roof = [.6, .6], shift = 0, round = false
  if (house.shape === "house") {
    const floors = Math.max(1, Math.min(6, Math.round(levels * .55))), wide = .5, deep = .58; shift = -.06
    Object.assign(about, { shop: false, balconies: false }); put("plinth", cx + shift, base, cz + shift, 0, wide + .05, .025, deep + .05); walls(cx + shift, cz + shift, wide, deep, base + .02, floors, about, true); top = base + .02 + floors * F
    put("gable", cx + shift, top, cz + shift, 0, wide + .01, .52, deep + .01, tint); put("chimney", cx + shift + .13, top + .1, cz + shift - .15, 0, 1, 1.1, 1)
    put("attic", cx + shift + .15, top + .05, cz + shift + .08, Math.PI / 2, .9, .9, .9, tint, dice(), about.pane())
    if (!house.asleep) for (let puff = 0; puff < 7; puff++) puffs.push([cx + shift + .13, top + .4, cz + shift - .15, .02, .085, .012, 0, 0, 7.5, puff / 7 + dice() * .05, .055])
    // The garden: a path to the door, a fence of bushes, a tree.
    for (let step = 0; step < 4; step++) put("slab", cx + shift, base + .001, cz + .29 + step * .055, 0, .085, .006, .04)
    for (let at = 0; at < 7; at++) put("bush", cx + .4, base, cz - .36 + at * .12, dice() * 6, .8, .8, .8, white, dice())
    green(cx + .3, base, cz + .32, .95, dice); green(cx - .4, base, cz + .36, .7, dice); roof = [wide, deep]
    if (house.roof === "pool") put("pool", cx + .32, base, cz - .06, Math.PI / 2, .72, 1, .62); if (house.roof === "garden") { green(cx + .32, base, cz - .3, 1.1, dice); green(cx - .4, base, cz - .38, 1, dice); green(cx + .28, base, cz + .06, .7, dice) }
    top += .27
  } else if (house.shape === "tower") {
    walls(cx, cz, .8, .8, base, 1, about, true); lid(cx, cz, .8, .8, base + F, tint); for (const [x, z] of [[-.31, -.31], [.31, -.31], [-.31, .31]]) put("bush", cx + x, base + F + .02, cz + z, dice() * 6, 1, 1, 1, white, dice())
    const floors = Math.max(2, Math.round(levels * 1.15)); walls(cx, cz, .5, .5, base + F + .02, floors, about); top = base + F + .02 + floors * F; for (let at = 4; at < floors; at += 4) put("slab", cx, base + F + .014 + at * F, cz, 0, .55, .014, .55, tint); roof = [.5, .5]
  } else if (house.shape === "steps") {
    const part = Math.max(1, Math.round(levels / 3)), tiers = [[.82, part], [.6, part], [.4, part + 1]]
    for (const [at, [wide, floors]] of tiers.entries()) { walls(cx, cz, wide, wide, top, floors, about, at === 0); top += floors * F; lid(cx, cz, wide, wide, top, tint); if (at < 2) for (let bush = 0; bush < 6; bush++) { const side = bush % 4 * Math.PI / 2, off = (dice() - .5) * wide * .7; put("bush", cx + off * Math.cos(side) + (wide / 2 - .055) * Math.sin(side), top + .02, cz - off * Math.sin(side) + (wide / 2 - .055) * Math.cos(side), dice() * 6, .8, .8, .8, white, dice()) } top += .02 }
    top -= .02; roof = [.4, .4]
  } else if (house.shape === "round") {
    round = true; const radius = .37, many = 14, flat = radius * Math.cos(Math.PI / many), long = 2 * radius * Math.sin(Math.PI / many)
    for (let level = 0; level < levels; level++) for (let at = 0; at < many; at++) { const turn = at / many * Math.PI * 2; put(level === 0 ? at === 1 ? "door" : "shop" : (at % 5 === 2) && level % 2 ? "balcony" : "bay", cx + flat * Math.sin(turn), base + level * F, cz + flat * Math.cos(turn), turn, long / .16, 1, 1, tint, dice(), about.pane(level === 0)) }
    for (let at = 0; at < many; at++) { const turn = (at + .5) / many * Math.PI * 2; put("corner", cx + radius * Math.sin(turn), base, cz + radius * Math.cos(turn), turn, .8, levels, .8, tint) }
    top = base + levels * F; put("disc", cx, base, cz, 0, flat - .005, levels * F + .012, flat - .005, tint); put("hoop", cx, top - .004, cz, 0, radius + .028, .06, radius + .028, tint); for (let at = 1; at < levels; at += 3) put("hoop", cx, base + at * F - .006, cz, 0, radius + .026, .012, radius + .026, tint); roof = [.5, .5]
  } else {
    const floors = Math.max(2, Math.round(levels * .85)); walls(cx, cz, .76, .64, base, floors, about, true); top = base + floors * F; roof = [.76, .64]; put("slab", cx, base + F - .006, cz, 0, .81, .014, .69, tint)
  }
  if (house.shape !== "house" && !round && house.shape !== "steps") lid(cx, cz, roof[0], roof[1], top, tint)
  const deck = house.shape === "house" ? top : top + .022
  if (house.shape !== "house") {
    if (house.roof === "garden") { if (round) put("disc", cx, deck - .01, cz, 0, .31, .016, .31); put("lawn", cx, deck, cz, 0, roof[0] * .86, .012, roof[1] * .86); for (let at = 0; at < 6; at++) { const turn = at * 1.05 + dice(), far = .36 * (.6 + dice() * .4); at < 3 ? green(cx + Math.cos(turn) * roof[0] * far, deck + .01, cz + Math.sin(turn) * roof[1] * far, .55, dice) : put("bush", cx + Math.cos(turn) * roof[0] * far, deck + .01, cz + Math.sin(turn) * roof[1] * far, dice() * 6, .8, .8, .8, white, dice()) } }
    else if (house.roof === "pool") put("pool", cx, deck, cz - .02, 0, roof[0] / .56, 1, roof[1] / .6)
    else { if (house.roof !== "sign" && roof[0] > .45) put("tank", cx - roof[0] * .27, deck, cz - roof[1] * .24, .4, .9); put("cooler", cx + roof[0] * .24, deck, cz - roof[1] * .26, 0, .9); if (roof[0] > .45) { put("cooler", cx + roof[0] * .24, deck, cz + roof[1] * .02, 0, .9); if (house.roof === "none") put("stairs", cx - roof[0] * .2, deck, cz + roof[1] * .16, 0, .9, .9, .9, tint) } }
  }
  if (house.roof === "mast" && !house.flag) put("antenna", house.shape === "house" ? cx + shift : cx + .02, house.shape === "house" ? top - .03 : deck, house.shape === "house" ? cz + shift + .12 : cz + .02, .3, house.shape === "house" ? .7 : 1)
  if (house.roof === "sign") {
    const onGround = house.shape === "house", turn = Math.PI / 4, wide = Math.max(.5, Math.min(.92, house.name.length * .058 + .16)), x = onGround ? cx + .1 : cx, z = onGround ? cz + .43 : cz, y = onGround ? base : deck, lean = onGround ? 0 : turn
    put("frame", x, y, z, lean, wide, 1, 1, lamp)
    for (const back of [0, Math.PI]) { const mesh = new T.Mesh(plate, letters(house.name, lightColours[house.light] ?? lightColours[0], house.secret, wide * .94)); mesh.scale.set(wide * .94, 1, 1); mesh.rotation.y = lean + back; mesh.position.set(x + Math.sin(lean + back) * .0095, y + .125, z + Math.cos(lean + back) * .0095); mesh.renderOrder = 1; island.add(mesh); signs.push(mesh) }
    if (!onGround) shine(cx + .1, cz + .1, 1.3, lamp.map(value => value * .5), top + .04)
  }
  if (house.flag) { const x = cx + (house.shape === "house" ? shift : -.02), y = house.shape === "house" ? top - .03 : deck; put("pole", x, y, cz + (house.shape === "house" ? shift : 0), 0, 1.15); put("banner", x, y, cz + (house.shape === "house" ? shift : 0), -Math.PI / 4, 1.15, 1.15, 1.15, white, dice()) }
  else if (house.crane) {
    const x = cx + .44, z = cz - .44, floors = Math.ceil((top + .42) / .24), high = base + floors * .24, turn = 2.2 + dice() * .8
    put("plinth", x, base, z, 0, .12, .03, .12); for (let at = 0; at < floors; at++) put("mast", x, base + at * .24, z)
    const arm = put("jib", x, high, z, turn), rope = put("hook", x, high, z)
    const swing = time => { const work = house.live === "work", to = work ? turn + Math.sin(time * .21 + house.x) * .75 : turn, reach = work ? .4 + .18 * Math.sin(time * .33) : .45, tall = work ? 1.05 + .5 * Math.sin(time * .47 + 1) : .8; move("jib", arm, x, high, z, to); move("hook", rope, x + Math.sin(to) * reach, high + .02, z + Math.cos(to) * reach, to, 0, tall) }
    moving.push(swing)
    if (house.live === "work") for (let spark = 0; spark < 34; spark++) { const turn = dice() * 6.28, fast = .12 + dice() * .3; puffs.push([cx + (dice() < .5 ? -.12 : .16), top + .06, cz + .12, Math.cos(turn) * fast, .2 + dice() * .35, Math.sin(turn) * fast, 0, 1, .9 + dice() * .5, dice(), .014]) }
  }
  if (house.live === "wait") { const x = cx + .12, z = cz + .47; put("person", x, base, z, .5); const hand = put("arm", x + .021, base + .08, z); moving.push(time => move("arm", hand, x + .02, base + .078, z - .004, .5, -.25 + Math.sin(time * 7) * .55)) }
  house.top = deck + (house.roof === "sign" || house.flag ? .35 : .12); house.at = [cx, cz]
}

const cars = ["#d8453c", "#f2efe8", "#3c86d6", "#f0b429", "#2e3138", "#59a86c", "#e6e9ee", "#8e5bd0"]
/// There and back on a street, with a turn at each end. Says where the car is and where it looks.
function drive(way, long) {
  const straight = long - .56, bend = Math.PI * .17, all = 2 * (straight + bend), s = ((way % all) + all) % all, half = straight / 2
  if (s < straight) return [half - s, .17, Math.PI]
  if (s < straight + bend) { const turn = (s - straight) / .17; return [-half - Math.sin(turn) * .17, Math.cos(turn) * .17, Math.PI + turn] }
  if (s < 2 * straight + bend) return [-half + s - straight - bend, -.17, 0]
  const turn = (s - 2 * straight - bend) / .17; return [half + Math.sin(turn) * .17, -Math.cos(turn) * .17, turn]
}
function lay({ size, houses, chosen, snow }) {
  for (const one of Object.values(piles)) { one.places.length = one.tints.length = one.glows.length = 0 }
  for (const sign of signs) island.remove(sign); signs.length = moving.length = 0
  const half = size / 2, dice = seeded("island" + size), road = (x, y) => x % 4 === 3 || y % 4 === 3, parks = [[2, 2], [5, 2], [9, 6], [5, 9], [1, 8]], puffs = [], glowing = colour("#ffcf8a", .5), here = new Set(houses.map(house => house.x + "," + house.y))
  put("deck", 0, -.42, 0, 0, size + .2, .425, size + .2)
  for (let side = 0; side < 4; side++) { const turn = side * Math.PI / 2; for (let at = 0; at < size; at++) { const off = at + .5 - half; put((at + side) % 2 ? "cliff" : "cliff2", off * Math.cos(turn) + (half + .15) * Math.sin(turn), -.07, -off * Math.sin(turn) + (half + .15) * Math.cos(turn), turn, 1.04, .8 + dice() * .15, .75 + dice() * .35) }
    put("cliff", (half + .1) * (Math.cos(turn) + Math.sin(turn)), -.07, (half + .1) * (Math.cos(turn) - Math.sin(turn)), turn + Math.PI / 4, .5, .85, 1)
    put("slab", (half + .045) * Math.sin(turn), 0, (half + .045) * Math.cos(turn), turn, size + .16, .05, .07) }
  for (let x = 0; x < size; x++) for (let y = 0; y < size; y++) {
    const cx = x + .5 - half, cz = y + .5 - half
    if (road(x, y)) {
      const along = x % 4 === 3, across = y % 4 === 3
      if (along && across) for (const [side, turn] of [[-1, 0], [1, 0], [-1, 1], [1, 1]]) for (let bar = 0; bar < 6; bar++) { const off = (bar - 2.5) * .13; put("line", cx + (turn ? off : side * .42), .0055, cz + (turn ? side * .42 : off), 0, turn ? .065 : .1, .002, turn ? .1 : .065) }
      else for (const off of [-.3, .2]) put("line", cx + (along ? 0 : off + .05), .0055, cz + (along ? off + .05 : 0), 0, along ? .018 : .2, .002, along ? .2 : .018)
      continue
    }
    const inPark = parks.some(one => one[0] === x && one[1] === y), busy = here.has(x + "," + y)
    put("slab", cx, 0, cz, 0, .99, .026, .99); put("plinth", cx, .002, cz, 0, .955, .027, .955)
    if (!busy) put("lawn", cx, .004, cz, 0, inPark ? .84 : .8, .034, inPark ? .84 : .8); else if (houses.find(house => house.x === x && house.y === y).shape === "house") put("lawn", cx, .004, cz, 0, .9, .0265, .9)
    if (inPark) {
      for (const [a, b, big] of [[.26, .28, 1.25], [.72, .24, 1.5], [.28, .74, 1.4], [.76, .74, 1.15], [.5, .2, .9], [.2, .5, .85]]) green(cx + a - .5, .036, cz + b - .5, big, dice)
      for (const [a, b, turn] of [[.5, .78, 0], [.8, .5, Math.PI / 2]]) put("bench", cx + a - .5, .036, cz + b - .5, turn); put("lamp", cx, .036, cz + .02, Math.PI / 4, .8); shine(cx + .04, cz + .06, .95, glowing, .041)
      for (let fly = 0; fly < 14; fly++) puffs.push([cx + dice() - .5, .14 + dice() * .35, cz + dice() - .5, .5 + dice(), .7 + dice(), .4 + dice(), 0, 2, 9, dice(), .022])
    } else if (!busy) { for (let at = 0; at < 3; at++) if (dice() < .4) put("bush", cx + (dice() < .5 ? -.3 : .3), .036, cz + (dice() - .5) * .6, dice() * 6, .9, .9, .9, white, dice()); if (dice() < .22) green(cx - .28, .036, cz - .28, 1, dice) }
    // Lamps and trees along the street.
    for (const [dx, dz, turn] of [[-1, 0, -Math.PI / 2], [1, 0, Math.PI / 2], [0, -1, Math.PI], [0, 1, 0]]) if (x + dx >= 0 && y + dz >= 0 && x + dx < size && y + dz < size && road(x + dx, y + dz) && (x + y) % 2 === (dx + dz > 0 ? 0 : 1)) { const lx = cx + dx * .455 + dz * .3, lz = cz + dz * .455 + dx * .3; put("lamp", lx, .028, lz, turn); shine(lx + dx * .1, lz + dz * .1, 1.05, glowing, .0125) }
  }
  // Cars: two on every street, one there and one back.
  let number = 0; for (let street = 3; street < size; street += 4) for (const flat of [0, 1]) for (let car = 0; car < 2; car++) {
    const at = put("car", 0, 0, 0, 0, 1, 1, 1, colour(cars[number % cars.length])), beam = shine(0, 0, .42, colour("#fff0cc", .55), .0135), all = 2 * (size - .56 + Math.PI * .17), start = number++ * all / 4 + street, line = street + .5 - half
    moving.push(time => { const [far, off, turn] = drive(start + time * .32, size), x = flat ? line + off : far, z = flat ? -far : line + off, look = turn + (flat ? Math.PI : Math.PI / 2); move("car", at, x, .005, z, look)
      const one = piles["pool of light"]; spin.makeRotationY(look).multiply(tip.makeScale(.36, 1, .62)); spin.setPosition(x + Math.sin(look) * .33, .0135, z + Math.cos(look) * .33); one.mesh.setMatrixAt(beam, spin); one.mesh.instanceMatrix.needsUpdate = true })
  }
  // The sea around: a landing stage, two boats, and land behind the haze.
  put("quay", 3 - half - .35, 0, half + .1, 0, 1.1); put("quay", half + .1, 0, 1 - half + .3, Math.PI / 2, 1.1)
  for (const [far, fast, start] of [[half + 1.6, .05, 1.1], [half + 3.4, -.033, 4]]) { const at = put("boat", 0, 0, 0); moving.push(time => { const turn = start + time * fast; move("boat", at, Math.sin(turn) * far * 1.15, LEVEL + .005 + Math.sin(time * 1.1 + start) * .008, Math.cos(turn) * far * 1.15, turn + (fast > 0 ? Math.PI / 2 : -Math.PI / 2), Math.sin(time * .9 + start) * .05) }) }
  { const at = put("boat", 0, 0, 0); moving.push(time => move("boat", at, 3 - half - .16, LEVEL + .005 + Math.sin(time * 1.3) * .006, half + .52, Math.PI, Math.sin(time) * .04)) }
  for (let at = 0; at < 15; at++) { const turn = at / 15 * Math.PI * 2 + dice() * .3, far = half * 3 + 38 + dice() * 22, wide = 9 + dice() * 9; put(at % 2 ? "hill" : "hill2", Math.sin(turn) * far, LEVEL - .1, Math.cos(turn) * far, dice() * 7, wide, 2.4 + dice() * 3.4, wide * .7) }
  for (const house of houses) build(house, half, puffs)
  if (chosen) { const [cx, cz] = chosen.at; for (let side = 0; side < 4; side++) { const turn = side * Math.PI / 2; put("strip", cx + .49 * Math.sin(turn), .024, cz + .49 * Math.cos(turn), turn, .995, .012, .013, [1, .93, .78]) } }
  if (snow) for (let flake = 0; flake < 1500; flake++) puffs.push([(dice() - .5) * size * 1.9, 4.6, (dice() - .5) * size * 1.9, .05 + dice() * .06, .32 + dice() * .22, 0, 0, 3, 10.5 + dice() * 4, dice(), .017 + dice() * .013])
  settle()
  const spots = new Float32Array(puffs.length * 3), ways = new Float32Array(puffs.length * 4), kinds = new Float32Array(puffs.length * 4)
  puffs.forEach((puff, at) => { spots.set(puff.slice(0, 3), at * 3); ways.set(puff.slice(3, 7), at * 4); kinds.set(puff.slice(7), at * 4) })
  specks.geometry.dispose(); specks.geometry = new T.BufferGeometry(); specks.geometry.setAttribute("position", new T.BufferAttribute(spots, 3)); specks.geometry.setAttribute("aWay", new T.BufferAttribute(ways, 4)); specks.geometry.setAttribute("aKind", new T.BufferAttribute(kinds, 4)); specks.visible = puffs.length > 0
  const wide = half * 1.5 + .6; Object.assign(sun.shadow.camera, { left: -wide, right: wide, top: wide, bottom: -wide, near: 1, far: 40 }); sun.shadow.camera.updateProjectionMatrix()
  wet.uSize.value = size
}

/// The light of an hour of the day.
function daylight(hour) {
  const night = soften(clamp(hour < 12 ? (7.6 - hour) / 2 : (hour - 17) / 2.2)), dusk = clamp(Math.max(1 - Math.abs(hour - 17.6) / 1.9, 1 - Math.abs(hour - 7.4) / 1.5)), moon = night > .6
  const part = clamp((hour - 6.6) / 11.6), high = moon ? .82 : Math.max(.13, Math.sin(part * Math.PI) * 1.02), turn = moon ? 1.25 : mix(1.8, -.42, part), way = heaven.uSun.value.set(Math.sin(turn) * Math.cos(high), Math.sin(high), Math.cos(turn) * Math.cos(high))
  const blend = (day, late, dark) => day.map((value, at) => mix(mix(value, late[at], dusk), dark[at], night)), set = (one, values) => one.value.set(...values)
  now.uNight.value = night; const warm = blend([1, .9, .74], [1, .5, .2], [.5, .65, 1]); sun.color.setRGB(...warm); sun.intensity = moon ? .75 * clamp((night - .6) / .3) : mix(6.2, 5.2, dusk) * (1 - night * .9); sun.position.copy(way).multiplyScalar(18)
  set(heaven.uUp, blend([.09, .23, .58], [.1, .16, .42], [.008, .014, .05])); set(heaven.uLow, blend([.5, .68, .9], [.98, .5, .36], [.045, .055, .13])); set(heaven.uWarm, blend([.5, .42, .28], [1.5, .62, .2], [.05, .07, .13]))
  air.color.setRGB(...blend([.62, .76, 1], [.8, .55, .6], [.16, .2, .42])); air.groundColor.setRGB(...blend([.3, .28, .22], [.3, .19, .16], [.05, .045, .07])); air.intensity = mix(.42, 1, night)
  set(wet.uDeep, blend([.012, .085, .16], [.015, .045, .11], [.003, .008, .024])); set(wet.uShore, blend([.05, .3, .34], [.12, .17, .22], [.01, .028, .05])); set(wet.uGlint, blend([3, 2.8, 2.4], [5, 2.4, .9], [.55, .7, 1]))
  set(haze.uniforms.uBeam, blend([.5, .47, .4], [1.5, .75, .36], [.06, .08, .15])); set(haze.uniforms.uAir, blend([.15, .2, .27], [.26, .17, .2], [.016, .02, .045])); set(haze.uniforms.uTown, blend([0, 0, 0], [.1, .055, .02], [.13, .075, .035])); set(haze.uniforms.uFar, blend([.42, .62, .9], [.95, .46, .26], [.032, .04, .1])); haze.uniforms.uThick.value = mix(mix(.05, .075, dusk), .13, night)
  set(dust.uDay, blend([.8, .84, .9], [.85, .6, .52], [.13, .15, .24])); lens.uniforms.uOpen.value = mix(mix(1.16, 1.2, dusk), 1.95, night)
  heaven.uBare.value = 1; const old = around; around = mirror.fromScene(studio, .03); heaven.uBare.value = 0; stage.environment = around.texture; stage.environmentIntensity = mix(.55, 1.1, night); old?.dispose()
}

// ---- the camera, which goes around the island
const eye = new T.PerspectiveCamera(34, 1, .5, 200), look = { turn: Math.PI / 4, high: .31, near: 1 }, aim = new T.Vector3(); let state = null, quality = 3, clock = 0, wide = 4, tall = 4
function stand() {
  const { size, chosen } = state, zoom = clamp((1 - look.near) * 1.5), fit = Math.max(1, 1.36 / eye.aspect), away = (size * .5 + .75) * .84 / Math.tan(eye.fov * Math.PI / 360) * look.near * fit
  aim.set(0, size * .13 + zoom * .1, 0); if (chosen) aim.lerp(new T.Vector3(chosen.at[0], .5, chosen.at[1]), zoom)
  eye.position.set(aim.x + Math.sin(look.turn) * Math.cos(look.high) * away, aim.y + Math.sin(look.high) * away, aim.z + Math.cos(look.turn) * Math.cos(look.high) * away); eye.lookAt(aim); eye.updateMatrixWorld()
}
function measure(w, h, sharp) {
  const a = Math.max(2, Math.round(w * sharp)), b = Math.max(2, Math.round(h * sharp)); if (a === wide && b === tall) return
  wide = a; tall = b; view.setPixelRatio(1); view.setSize(a, b, false); shot.setSize(a, b); hazy.setSize(Math.ceil(a / 2), Math.ceil(b / 2)); still.setSize(Math.ceil(a / 2), Math.ceil(b / 2)); glows.forEach((one, at) => one.setSize(Math.max(2, a >> at + 1), Math.max(2, b >> at + 1)))
  eye.aspect = a / b; eye.updateProjectionMatrix(); dust.uTall.value = b / (2 * Math.tan(eye.fov * Math.PI / 360))
}
function frame(full = true) {
  now.uTime.value = clock; for (const act of moving) act(clock); stand()
  if (full) view.shadowMap.needsUpdate = true
  // The mirror image first, seen from below the sea.
  // From down there everything stands on its head, so the picture is turned over when it is looked up.
  under.fov = eye.fov; under.aspect = eye.aspect; under.near = eye.near; under.far = eye.far; under.updateProjectionMatrix(); under.position.set(eye.position.x, 2 * LEVEL - eye.position.y, eye.position.z); under.up.set(0, 1, 0); under.lookAt(aim.x, 2 * LEVEL - aim.y, aim.z)
  under.updateMatrixWorld(); wet.uInto.value.set(.5, 0, 0, .5, 0, .5, 0, .5, 0, 0, .5, .5, 0, 0, 0, 1).multiply(under.projectionMatrix).multiply(under.matrixWorldInverse)
  if (full) { sea.visible = specks.visible = false; now.uClip.value = LEVEL - .02; heaven.uBare.value = 1; view.setRenderTarget(still); view.clear(); view.render(stage, under); heaven.uBare.value = 0; now.uClip.value = -99; sea.visible = true; specks.visible = specks.geometry.attributes.position?.count > 0 }
  view.setRenderTarget(shot); view.clear(); view.render(stage, eye)
  const h = haze.uniforms; h.uShadow.value = sun.shadow.map?.depthTexture ?? null; h.uShade.value.copy(sun.shadow.matrix); h.uBack.value.copy(eye.matrixWorld).multiply(eye.projectionMatrixInverse); h.uEye.value.copy(eye.position); haze.onto(hazy)
  bright.uniforms.uDot.value.set(1 / wide, 1 / tall); bright.onto(glows[0])
  for (let at = 1; at < glows.length; at++) { shrink.uniforms.uFilm.value = glows[at - 1].texture; shrink.uniforms.uDot.value.set(1 / glows[at - 1].width, 1 / glows[at - 1].height); shrink.onto(glows[at]) }
  let last = glows.at(-1); for (let at = glows.length - 2; at >= 0; at--) { ups[at] ??= film(); ups[at].setSize(glows[at].width, glows[at].height); grow.uniforms.uFilm.value = last.texture; grow.uniforms.uOver.value = glows[at].texture; grow.uniforms.uDot.value.set(.5 / last.width, .5 / last.height); grow.onto(ups[at]); last = ups[at] }
  lens.uniforms.uGlow.value = last.texture; lens.uniforms.uDot.value.set(2 / wide, 2 / tall); lens.onto(null)
  if (page) { if (front.width !== wide || front.height !== tall) { front.width = wide; front.height = tall } page.drawImage(canvas, 0, 0) }
}
const ups = []
const fitting = () => { const box = front.getBoundingClientRect(); measure(box.width, box.height, Math.min(devicePixelRatio || 1, quality > 2 ? 1.35 : 1)) }

// ---- it moves only while somebody looks at it, thirty times a second at most
const calm = matchMedia("(prefers-reduced-motion: reduce)"); let stirred = false, run = 0, before = 0, slow = 0, told = () => {}
const awake = () => state && document.visibilityState === "visible" && document.hasFocus() && (stirred || !calm.matches) && quality > 0
function tick(time) {
  run = 0; if (!awake()) return; run = requestAnimationFrame(tick)
  const gap = time - before; if (gap < 31) return; before = time
  // A weak computer gets less: first a coarser picture, then one that stands still.
  if (gap < 5000) { slow = mix(slow, Math.min(gap, 400), .08); clock += Math.min(gap, 100) / 1000; if (slow > 58) { quality -= 1; slow = 30; fitting() } }
  beat++; frame(quality > 1 || beat % 3 === 0); told()
}
let beat = 0
const go = () => { if (!run && awake()) { before = performance.now(); slow = 33; run = requestAnimationFrame(tick) } }
const once = () => { if (state && !run) { fitting(); frame(); told() } }
new ResizeObserver(() => { if (state) { fitting(); frame(); told() } }).observe(front); addEventListener("focus", go); document.addEventListener("visibilitychange", go); calm.addEventListener("change", go)

function under_mouse(x, y) {
  const box = front.getBoundingClientRect(), ray = new T.Vector3((x - box.left) / box.width * 2 - 1, 1 - (y - box.top) / box.height * 2, .5).unproject(eye).sub(eye.position).normalize(), from = eye.position, half = state.size / 2; let best = null, near = Infinity
  for (const house of state.houses) { let a = 0, b = Infinity; for (const [axis, low, high] of [["x", house.at[0] - .42, house.at[0] + .42], ["y", 0, house.top], ["z", house.at[1] - .42, house.at[1] + .42]]) { const one = (low - from[axis]) / ray[axis], two = (high - from[axis]) / ray[axis]; a = Math.max(a, Math.min(one, two)); b = Math.min(b, Math.max(one, two)) } if (a < b && a < near) { near = a; best = { house: house.key } } }
  if (best || ray.y >= 0) return best
  const far = (.03 - from.y) / ray.y, lx = Math.floor(from.x + ray.x * far + half), ly = Math.floor(from.z + ray.z * far + half); return lx >= 0 && ly >= 0 && lx < state.size && ly < state.size ? { lot: [lx, ly] } : null
}

let hour = -1
const world = {
  /// Shows the city as it is now. `chosen` is the key of a house.
  set(next) {
    state = { ...next, chosen: next.houses.find(house => house.key === next.chosen) ?? null }
    now.uSnow.value = next.snow ? 1 : 0; if (Math.abs(hour - next.hour) > .05) daylight(hour = next.hour)
    lay(state); once(); go()
  },
  at: under_mouse,
  /// Where the foot or the head of a house is on the screen.
  spot(key, head = false) { const house = state?.houses.find(house => house.key === key); if (!house) return null; const to = new T.Vector3(house.at[0] + (head ? 0 : .3), head ? house.top + .16 : .02, house.at[1] + (head ? 0 : .3)).project(eye), box = front.getBoundingClientRect(); return [(to.x + 1) / 2 * box.width, (1 - to.y) / 2 * box.height] },
  turn(dx, dy) { look.turn -= dx * .006; look.high = clamp(look.high + dy * .005, .16, 1.25); once() },
  zoom(by) { look.near = clamp(look.near * by, .3, 1.35); once() },
  follow(work) { told = work },
  /// A picture for sharing, drawn once in its own size and with other words on the signs.
  picture(next, w, h) {
    const kept = state; cancelAnimationFrame(run); run = 1
    this.set(next); measure(w, h, 1); frame(); const sheet = Object.assign(document.createElement("canvas"), { width: w, height: h }); sheet.getContext("2d").drawImage(canvas, 0, 0)
    run = 0; this.set({ ...kept, chosen: kept.chosen?.key }); return sheet
  },
  /// For the check, whose computer wants no motion: move all the same. And how it draws, and whether anything can be seen.
  stir() { stirred = true; go() },
  about() { const box = front.getBoundingClientRect(); if (state) frame(); const probe = Object.assign(document.createElement("canvas"), { width: 8, height: 8 }), pen = probe.getContext("2d"); pen.drawImage(canvas, 0, 0, 8, 8); return JSON.stringify({ card: card && context.getParameter(card.UNMASKED_RENDERER_WEBGL), quality, slow: Math.round(slow), beat, run: !!run, clock: Math.round(clock * 10) / 10, focus: document.hasFocus(), seen: document.visibilityState, calm: calm.matches, size: [canvas.width, canvas.height, Math.round(box.width), Math.round(box.height)], trouble: context.getError(), lost: context.isContextLost(), colours: [...pen.getImageData(0, 0, 8, 8).data].filter((_, at) => at % 4 === 0).slice(0, 12) }) },
  end() { cancelAnimationFrame(run); state = null; view.dispose(); context.getExtension("WEBGL_lose_context")?.loseContext() },
}
return world
}
