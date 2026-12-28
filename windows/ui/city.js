// The city. Every project is a house: how high it is comes from the work done there, how it looks is up to the person.
// The Mac shows this same page, see mac/Sources/Town.swift.
{
const mac = window.webkit?.messageHandlers?.kavra
const invoke = mac ? (name, about = {}) => mac.postMessage({ name, ...about }) : window.__TAURI__.core.invoke
const turkish = (window.kavraTongue ?? new URLSearchParams(location.search).get("lang") ?? "en").startsWith("tr")
document.documentElement.lang = turkish ? "tr" : "en"
const L = (english, local) => turkish ? local : english, $ = id => document.getElementById(id)
const safe = text => String(text).replace(/[&<>"']/g, sign => `&#${sign.charCodeAt()};`)
const node = (name, about, inside = "") => `<${name} ${Object.entries(about).map(([key, value]) => `${key}="${value}"`).join(" ")}>${inside}</${name}>`
const count = number => { for (const [size, unit] of [[1e6, L("million", "milyon")], [1e3, L("thousand", "bin")]]) if (number >= size) { const value = number / size, text = value.toFixed(value < 9.95 ? 1 : 0).replace(".0", ""); return (turkish ? text.replace(".", ",") : text) + " " + unit } return String(number) }
const date = time => new Date(time * 1000).toLocaleDateString(L("en-GB", "tr-TR"), { day: "numeric", month: "long", ...(new Date(time * 1000).getFullYear() !== new Date().getFullYear() && { year: "numeric" }) })

const shapes = { house: L("House", "Ev"), block: L("Block", "Blok"), tower: L("Tower", "Kule"), steps: L("Steps", "Teras"), round: L("Round", "Yuvarlak") }
const roofs = { none: L("Plain", "Düz"), garden: L("Garden", "Bahçe"), mast: L("Mast", "Anten"), pool: L("Pool", "Havuz"), sign: L("Sign", "Tabela") }
const walls = ["#7d73a8", "#b9614f", "#d9b48c", "#6b93ab", "#7fa38d", "#ebe6e0"], lights = ["#ffc871", "#86c2ff", "#ff93bd", "#9df0ac"]

let houses = [], looks = { town: "", all: {} }, at = "", past = [], settled = true, ready = false, snow = false, world = null, choosing = true
const own = house => house.key === ""
const look = house => looks.all[house.key]
const title = house => look(house)?.name || (own(house) ? L("My home", "Benim evim") : house.name)
const shown = () => houses.filter(house => look(house) && !look(house).hidden)
const picked = () => houses.find(house => house.key === at && !look(house)?.hidden) ?? shown()[0]
// Work makes it grow, not tokens: whoever wastes them would have the highest house.
const floors = house => Math.min(16, Math.round(1.6 + Math.sqrt(house.jobs + house.days * 2) * 1.05))

// Where houses may stand
const side = () => { const all = Object.values(looks.all).filter(one => !one.hidden); return all.length > 32 || all.some(one => one.x > 6 || one.y > 6) ? 11 : 7 }
const road = (x, y) => x % 4 === 3 || y % 4 === 3, parks = [[2, 2], [5, 2], [9, 6], [5, 9], [1, 8]], park = (x, y) => parks.some(one => one[0] === x && one[1] === y)
const taken = (x, y) => Object.values(looks.all).some(one => !one.hidden && one.x === x && one.y === y)
function lot() {
  for (const size of [7, 11, 15]) {
    const free = []
    for (let x = 0; x < size; x++) for (let y = 0; y < size; y++) if (!road(x, y) && !park(x, y) && !taken(x, y)) free.push([x, y])
    if (free.length) return free.sort((a, b) => Math.hypot(a[0] - 3, a[1] - 3) - Math.hypot(b[0] - 3, b[1] - 3) || a[0] - b[0])[0]
  }
  return null
}
const seeded = text => { let seed = 7; for (const sign of text) seed = Math.imul(seed ^ sign.charCodeAt(), 16777619) >>> 0; return () => (seed = Math.imul(seed ^ seed >>> 15, 2246822519) + 0x9e3779b9 >>> 0, (seed ^ seed >>> 13) >>> 0) / 4294967296 }
const design = dice => { const from = list => list[Math.floor(dice() * list.length)]; return { shape: from(Object.keys(shapes)), roof: from(Object.keys(roofs)), wall: Math.floor(dice() * walls.length), light: Math.floor(dice() * lights.length) } }
/// New projects get a house and a place by themselves.
function settle() {
  let changed = false
  for (const house of [...houses].sort((a, b) => own(b) - own(a) || a.born - b.born)) {
    if (look(house)) continue
    const place = lot(); if (!place) break
    looks.all[house.key] = { x: place[0], y: place[1], ...(own(house) ? { shape: "house", roof: "none", wall: 2, light: 0 } : design(seeded(house.key))) }; changed = true
  }
  return changed
}

// Drawing
const wide = 124, tall = 62, floor = 13
const mix = (a, b, part) => { const parts = colour => [1, 3, 5].map(at => parseInt(colour.slice(at, at + 2), 16)), one = parts(a), two = parts(b); return "#" + one.map((value, at) => Math.round(value + (two[at] - value) * part).toString(16).padStart(2, "0")).join("") }
let middle = 500
const point = (x, y, z = 0) => [middle + (x - y) * wide / 2, 196 + (x + y) * tall / 2 - z]
const text = list => list.map(spot => spot.map(value => value.toFixed(1)).join()).join(" ")
const flat = (list, fill, more = {}) => node("polygon", { points: text(list), fill, ...more })
const line = (path, stroke, width, more = {}) => node("path", { d: path, stroke, "stroke-width": width, fill: "none", ...more })
const dark = (colour, sky, part = .62) => mix(colour, "#100c24", sky.night * part)
function tree(x, y, size, sky) { return line(`M${x} ${y}v${-9 * size}`, dark("#6b4a3a", sky, .55), 3 * size) + node("circle", { cx: x, cy: y - 17 * size, r: 10 * size, fill: dark("#4f9160", sky, .55) }) + node("circle", { cx: x - 3 * size, cy: y - 20 * size, r: 6 * size, fill: dark("#6fb079", sky, .55) }) }
function box(x0, y0, x1, y1, z, levels, paint, dice, lit) {
  const high = levels * floor + 5, left = (part, up) => point(x0 + (x1 - x0) * part, y1, z + up), right = (part, up) => point(x1, y1 - (y1 - y0) * part, z + up), columns = Math.max(2, Math.round((x1 - x0) * 5))
  let on = "", off = ""
  for (const wall of [left, right]) for (let level = 0; level < levels; level++) for (let column = 0; column < columns; column++) {
    const a = (column + .24) / columns, b = (column + .76) / columns, up = level * floor + 4, pane = "M" + text([wall(a, up), wall(b, up), wall(b, up + 7), wall(a, up + 7)]).replace(/ /g, "L") + "Z"
    if (dice() < lit) on += pane; else off += pane
  }
  return flat([left(0, 0), left(1, 0), left(1, high), left(0, high)], paint.left) + flat([right(0, 0), right(1, 0), right(1, high), right(0, high)], paint.right) + flat([point(x0, y0, z + high), point(x1, y0, z + high), point(x1, y1, z + high), point(x0, y1, z + high)], paint.top)
    + (off && node("path", { d: off, fill: paint.glass })) + (on && node("path", { d: on, fill: paint.glow }))
}
function build(one, levels, sky, about = {}) {
  const wall = walls[one.wall] ?? walls[0], { x, y } = one, dice = seeded(about.key ?? "x"), lit = about.asleep ? .03 : sky.lit
  const paint = { left: dark(mix(wall, "#1b1440", .28), sky), right: dark(mix(wall, "#1b1440", .5), sky), top: dark(mix(wall, "#ffffff", .14), sky), glass: mix("#a9cbe2", "#17132e", .25 + sky.night * .6), glow: lights[one.light] ?? lights[0] }
  let art = "", top = 0, edge = .18
  const stack = (space, z, levels) => { art += box(x + space, y + space, x + 1 - space, y + 1 - space, z, levels, paint, dice, lit); return z + levels * floor + 5 }
  if (one.shape === "tower") { const foot = stack(.1, 0, 1); top = stack(edge = .25, foot, Math.round(levels * 1.15)) }
  else if (one.shape === "steps") { const part = Math.max(1, Math.round(levels / 3)); top = stack(edge = .29, stack(.19, stack(.08, 0, part), part), part + 1) }
  else if (one.shape === "house") {
    const high = stack(edge = .14, 0, Math.max(1, Math.min(6, Math.round(levels * .55)))), out = .1
    art += flat([point(x + 1 - out, y + 1 - out, high), point(x + 1 - out, y + out, high), point(x + 1 - out, y + .5, high + 26)], paint.right) + flat([point(x + out, y + 1 - out, high), point(x + 1 - out, y + 1 - out, high), point(x + 1 - out, y + .5, high + 26), point(x + out, y + .5, high + 26)], dark("#b5524e", sky)); top = high + 26
  } else if (one.shape === "round") {
    edge = .22; const [cx, cy] = point(x + .5, y + .5), rx = 44, ry = 22, high = levels * floor + 5; let on = "", off = ""
    art += node("path", { d: `M${cx - rx} ${cy}A${rx} ${ry} 0 0 0 ${cx + rx} ${cy}V${cy - high}H${cx - rx}Z`, fill: paint.left }) + node("path", { d: `M${cx} ${cy + ry}A${rx} ${ry} 0 0 0 ${cx + rx} ${cy}V${cy - high}H${cx}Z`, fill: paint.right, opacity: .75 })
    for (let level = 0; level < levels; level++) for (let column = 0; column < 7; column++) {
      const turn = (column + .5) / 7 * Math.PI, spot = at => [cx - rx * Math.cos(at), cy + ry * Math.sin(at) - level * floor - 5], a = spot(turn - .13), b = spot(turn + .13), pane = `M${text([a, b, [b[0], b[1] - 7], [a[0], a[1] - 7]]).replace(/ /g, "L")}Z`
      if (dice() < lit) on += pane; else off += pane
    }
    art += (off && node("path", { d: off, fill: paint.glass })) + (on && node("path", { d: on, fill: paint.glow })) + node("ellipse", { cx, cy: cy - high, rx, ry, fill: paint.top }); top = high
  } else top = stack(edge = .12, 0, Math.max(2, Math.round(levels * .85)))
  const [cx, cy] = point(x + .5, y + .5, top), round = one.shape === "round"
  const bed = (space, fill) => round ? node("ellipse", { cx, cy, rx: 40 - space * 90, ry: 20 - space * 45, fill }) : flat([point(x + edge + space, y + edge + space, top), point(x + 1 - edge - space, y + edge + space, top), point(x + 1 - edge - space, y + 1 - edge - space, top), point(x + edge + space, y + 1 - edge - space, top)], fill)
  let end = top
  if (one.shape !== "house" && one.roof === "garden") { art += bed(.05, dark("#5fa56a", sky)) + tree(cx - 12, cy + 2, .6, sky) + tree(cx + 11, cy - 3, .75, sky); end += 22 }
  if (one.shape !== "house" && one.roof === "pool") art += bed(.1, mix("#52c5e8", "#2b6fae", sky.night))
  if (one.roof === "mast" && !one.flag) { art += line(`M${cx} ${cy}V${cy - 46}M${cx - 8} ${cy - 20}H${cx + 8}M${cx - 5} ${cy - 32}H${cx + 5}`, dark("#e8e4f2", sky), 2.4) + node("circle", { cx, cy: cy - 47, r: 3.6, fill: "#ff6b6b" }); end += 50 }
  if (one.roof === "sign") {
    const words = about.name.length > 17 ? about.name.slice(0, 16) + "…" : about.name, size = Math.max(46, words.length * 8 + 20)
    art += line(`M${cx - size / 3} ${cy}v-14M${cx + size / 3} ${cy}v-14`, paint.right, 3) + node("rect", { x: cx - size / 2, y: cy - 36, width: size, height: 23, rx: 5, fill: "#17112e", stroke: paint.glow, "stroke-width": 1.6 })
      + (about.secret ? node("rect", { x: cx - size / 2 + 9, y: cy - 27, width: size - 18, height: 5, rx: 2.5, fill: paint.glow }) : node("text", { x: cx, y: cy - 20, "text-anchor": "middle", "font-size": 14, "font-weight": 600, fill: paint.glow }, safe(words))); end += 37
  }
  if (one.flag) art += line(`M${cx} ${point(x + .5, y + .5, end)[1]}v-44`, dark("#f0ecf8", sky, .3), 2.6) + node("path", { d: `M${cx} ${point(x + .5, y + .5, end)[1] - 44}q9 -5 17 0t17 0v17q-9 5 -17 0t-17 0z`, fill: "#ff6b5c" })
  else if (about.crane) {
    const [px, py] = point(x + .92, y + .12), head = py - end - 44
    art += line(`M${px} ${py}V${head}M${px + 26} ${head + 8}H${px - 72}M${px} ${head - 12}L${px - 60} ${head + 8}M${px} ${head - 12}L${px + 24} ${head + 8}`, "#ffb84d", 3.4) + line(`M${px - 52} ${head + 8}v20m-5 0h10v7h-10z`, "#ffb84d", 2.6, about.live === "work" ? { class: "hook" } : {})
  }
  if (about.live === "wait") {
    const [px, py] = point(x + .72, y + 1.02)
    art += node("circle", { cx: px, cy: py - 27, r: 5.5, fill: "#ffd9b8" }) + line(`M${px} ${py - 21}v13l-4 9m4 -9l4 9M${px} ${py - 17}l-7 7`, "#fff", 3.2, { "stroke-linecap": "round" }) + line(`M${px} ${py - 17}l8 -11`, "#fff", 3.2, { "stroke-linecap": "round", class: "wave" })
      + node("path", { d: `M${px + 14} ${py - 44}h20a6 6 0 0 1 6 6v10a6 6 0 0 1 -6 6h-14l-8 6v-6a6 6 0 0 1 -4 -6v-10a6 6 0 0 1 6 -6z`, fill: "#ffb357" }) + node("text", { x: px + 24, y: py - 28, "text-anchor": "middle", "font-size": 15, "font-weight": 700, fill: "#17112e" }, "?")
  }
  return art
}
function hour() { const now = new Date(); return now.getHours() + now.getMinutes() / 60 }
function paint(picture = null) {
  const size = side(), now = hour(), night = Math.max(0, Math.min(1, now < 12 ? (8.5 - now) / 3 : (now - 16.5) / 3)), dusk = Math.max(0, 1 - Math.abs(now - 18) / 2.2, 1 - Math.abs(now - 7) / 1.8), sky = { night, lit: .14 + night * .54 }
  const width = size * wide + 132, height = size * tall + 262, sea = 330; middle = width / 2
  const shade = colour => mix(colour, "#120e28", night * .7), up = mix(mix("#5fa8dc", "#0f1130", night), "#51417f", dusk * .6), low = mix(mix("#cfe6f2", "#2b2358", night), "#ff9f7a", dusk * .85)
  // The page may be wider than the city, so sky and sea go on beside it.
  const x0 = -900, all = width + 1800
  let art = node("defs", {}, node("linearGradient", { id: "sky", x2: 0, y2: 1 }, node("stop", { "stop-color": up }) + node("stop", { offset: 1, "stop-color": low }))) + node("rect", { x: x0, y: -700, width: all, height: 700 + 1, fill: up }) + node("rect", { x: x0, y: 0, width: all, height: sea, fill: "url(#sky)" })
  if (night > .4) { const dice = seeded("stars"); for (let star = 0; star < 90; star++) art += node("circle", { cx: x0 + dice() * all, cy: -120 + dice() * 330, r: .7 + dice() * 1.1, fill: "#fff", opacity: ((night - .3) * dice()).toFixed(2) }) }
  art += night > .5 ? node("circle", { cx: width - 130, cy: 80, r: 27, fill: "#f4ecd2" }) + node("circle", { cx: width - 142, cy: 74, r: 24, fill: mix(up, low, .24) }) : node("circle", { cx: 100 + (now - 8) * 70, cy: 90 + Math.abs(now - 13) * 9, r: 30, fill: dusk > .3 ? "#ffd2a0" : "#fff3cf" })
  let far = `M${x0} ${sea}`; { const dice = seeded("far"); for (let x = x0; x < x0 + all; x += 34) far += `V${(sea - 80 + dice() * 70).toFixed()}H${x + 34}` }
  art += node("path", { d: far + `V${sea}Z`, fill: mix(low, "#241c4a", .34) }) + node("rect", { x: x0, y: sea, width: all, height: height + 900, fill: mix(shade("#3f86ad"), low, .16) })
  { const dice = seeded("sea"); for (let wave = 0; wave < 90; wave++) art += node("rect", { x: x0 + dice() * all, y: sea + 14 + dice() * (height - sea + 260), width: 16 + dice() * 46, height: 2, rx: 1, fill: "#fff", opacity: .09 }) }
  const out = size + .15
  art += flat([point(-.15, out), point(out, out), point(out, out, -20), point(-.15, out, -20)], shade("#8d7f86")) + flat([point(out, -.15), point(out, out), point(out, out, -20), point(out, -.15, -20)], shade("#6f6470")) + flat([point(-.15, -.15), point(out, -.15), point(out, out), point(-.15, out)], shade("#c9bfb4"))
  const here = new Map(shown().map(house => [look(house).x + "," + look(house).y, house])), chosen = picked()
  for (let x = 0; x < size; x++) for (let y = 0; y < size; y++) {
    const gap = .04, busy = here.has(x + "," + y)
    if (road(x, y)) art += flat([point(x, y), point(x + 1, y), point(x + 1, y + 1), point(x, y + 1)], shade("#5b5668"))
    else art += flat([point(x + gap, y + gap), point(x + 1 - gap, y + gap), point(x + 1 - gap, y + 1 - gap), point(x + gap, y + 1 - gap)], shade(park(x, y) ? "#6fa873" : busy ? "#b3a9a6" : "#8fae83"), park(x, y) || busy ? {} : { "data-lot": x + "," + y })
  }
  let marks = ""; for (let street = 3; street < size; street += 4) for (let at = 0; at < size; at++) if (at % 4 !== 3) marks += "M" + text([point(at + .25, street + .5), point(at + .75, street + .5)]).replace(" ", "L") + "M" + text([point(street + .5, at + .25), point(street + .5, at + .75)]).replace(" ", "L")
  art += line(marks, shade("#efe9da"), 2.4)
  const car = (x, y, colour, along) => { const [px, py] = point(x, y), way = along ? 1 : -1; return node("path", { d: `M${px - 13} ${py - 6.5 * way}l26 ${13 * way}v-9l-26 ${-13 * way}z`, fill: shade(colour) }) + node("circle", { cx: px + 13, cy: py + 6.5 * way - 4, r: 2.8, fill: "#ffe9b0" }) }
  for (let row = 0; row < size * 2 - 1; row++) for (let x = 0; x < size; x++) {
    const y = row - x; if (y < 0 || y >= size) continue
    if (park(x, y)) for (const [a, b, big] of [[.25, .3, 1], [.7, .25, 1.2], [.3, .75, 1.15], [.72, .72, .95]]) art += tree(...point(x + a, y + b), big, sky)
    if (x === 3 && y % 2 === 0) { const [px, py] = point(3.06, y + .5); art += line(`M${px} ${py}v-26`, shade("#3a3547"), 2.4) + (night > .3 ? node("circle", { cx: px, cy: py - 28, r: 9, fill: "#ffe2a0", opacity: .22 }) : "") + node("circle", { cx: px, cy: py - 28, r: 3.4, fill: night > .3 ? "#ffe9b8" : shade("#dddddd") }) }
    if (y === 3 && x === 1) art += car(1.5, 3.68, "#e0605f", true); if (y === 3 && x === 5) art += car(5.4, 3.32, "#f0ecf8", true); if (x === 3 && y === 5) art += car(3.7, 5.4, "#58a6e0", false)
    const house = here.get(x + "," + y); if (!house) continue
    const one = look(house), ring = !picture && house === chosen ? flat([point(x, y), point(x + 1, y), point(x + 1, y + 1), point(x, y + 1)], "none", { stroke: "#fff", "stroke-width": 4, "stroke-linejoin": "round", class: "ring" }) : ""
    const asleep = !own(house) && !one.flag && Date.now() / 1000 - house.last > 14 * 86400
    art += node("g", picture ? {} : { "data-house": safe(house.key), tabindex: 0, role: "button", "aria-label": safe(title(house)) }, ring + build(one, floors(house), sky, { key: house.key || "own", name: title(house), secret: picture && !picture.names, live: picture ? "" : house.live, crane: house.live === "work" || house.today > 0, asleep }))
  }
  if (!picture && chosen) { const one = look(chosen), [px, py] = point(one.x + .5, one.y + 1.02), words = title(chosen), size = Math.min(220, words.length * 9.6 + 28); art += node("g", { "pointer-events": "none" }, node("rect", { x: px - size / 2 - 28, y: py - 2, width: size, height: 29, rx: 14.5, fill: "#fff" }) + node("text", { x: px - 28, y: py + 18, "text-anchor": "middle", "font-size": 16, "font-weight": 600, fill: "#1b1633" }, safe(words))) }
  return { art, width, height }
}
/// Everything that the three dimensions need to know.
const scene = (more = {}) => ({ size: side(), hour: hour(), snow, chosen: picked()?.key, houses: shown().map(house => ({ ...look(house), key: house.key, name: title(house), levels: floors(house), live: house.live, crane: house.live === "work" || house.today > 0, asleep: !own(house) && !look(house).flag && Date.now() / 1000 - house.last > 14 * 86400, ...more })) })
/// The names and questions above the houses follow them when the camera moves.
function hang() {
  for (const sign of $("signs").children) { const at = world.spot(sign.dataset.of, sign.className === "asks"); if (at) sign.style.transform = `translate(${at[0].toFixed(1)}px, ${at[1].toFixed(1)}px) translate(-50%, ${sign.className === "asks" ? -100 : 20}%)` }
}
function draw() {
  if (choosing) return
  if (world) {
    const chosen = picked(), held = document.activeElement?.dataset?.house, sign = (house, words, kind) => { const one = make("span", { "data-of": house.key, ...(kind && { class: kind }) }, words); return one }
    world.set(scene()); $("signs").replaceChildren(...(chosen ? [sign(chosen, title(chosen))] : []), ...shown().filter(house => house.live === "wait").map(house => sign(house, "?", "asks"))); hang()
    $("list").replaceChildren(...shown().map(house => make("button", { "data-house": house.key, "aria-pressed": house === chosen }, title(house))))
    if (held !== undefined) $("list").querySelector(`[data-house="${CSS.escape(held)}"]`)?.focus({ preventScroll: true })
    return
  }
  const held = document.activeElement?.closest?.("[data-house]")?.dataset.house, { art, width, height } = paint()
  $("map").setAttribute("viewBox", `0 40 ${width} ${height - 40}`); $("map").setAttribute("preserveAspectRatio", "xMidYMid meet"); $("map").innerHTML = art
  if (held !== undefined) $("map").querySelector(`[data-house="${CSS.escape(held)}"]`)?.focus({ preventScroll: true })
}

// The panel beside it
const make = (tag, about = {}, ...inside) => { const one = document.createElement(tag); for (const [name, value] of Object.entries(about)) if (name.startsWith("on")) one[name] = value; else if (value !== undefined) one.setAttribute(name, value); one.append(...inside.filter(part => part != null && part !== false)); return one }
const keep = () => invoke("town_keep", { looks })
const tell = words => { $("told").textContent = words }
function change(work, words = "") { past.push(JSON.stringify(looks)); if (past.length > 60) past.shift(); work(); tell(words); keep(); all() }
function pick(title, name, options, inside, kind = "") {
  const house = picked(), one = look(house)
  return make("section", {}, make("h2", {}, title), make("div", { class: "pick " + kind }, ...options.map(([value, words, about]) => { const button = make("button", { "aria-pressed": one[name] === value, "data-set": name + value, ...about, onclick: () => { change(() => { one[name] = value }); $("side").querySelector(`[data-set="${name + value}"]`)?.focus() } }); if (inside) button.innerHTML = inside(value) + words; else button.textContent = words; return button })))
}
function story(house) {
  const lines = []
  if (house.live) lines.push(make("p", { class: "live" }, house.live === "work" ? L("An AI is working here right now.", "Şu an burada bir yapay zeka çalışıyor.") : L("Somebody at the door waits for your answer.", "Kapıda biri senin cevabını bekliyor.")))
  if (own(house) && !house.born) lines.push(make("p", {}, L("This is your home. Work outside of any project makes it grow. When you begin a project with Claude Code or Codex, a new house comes by itself.", "Burası senin evin. Projelerin dışında yaptığın işler onu büyütür. Claude Code ya da Codex ile yeni bir projeye başlayınca yanına kendiliğinden bir ev kurulur.")))
  if (house.born) {
    const text = make("p"); text.innerHTML = L(`Built on <b>${date(house.born)}</b>. You worked here on <b>${house.days}</b> ${house.days === 1 ? "day" : "days"} and finished <b>${house.jobs}</b> ${house.jobs === 1 ? "job" : "jobs"} with ${count(house.tokens)} tokens.`, `<b>${date(house.born)}</b> tarihinde kuruldu. Burada <b>${house.days}</b> gün çalıştın, <b>${house.jobs}</b> iş bitirdin, ${count(house.tokens)} token kullandın.`); lines.push(text)
    if (house.first) lines.push(make("p", {}, L("It all began with ", "Her şey şununla başladı: "), make("q", {}, house.first)))
  }
  return make("div", { class: "story" }, ...lines)
}
function panel() {
  const house = picked(); if (!house) return $("side").replaceChildren(make("p", { class: "story" }, L("Looking for your projects…", "Projelerin aranıyor…")))
  const one = look(house), held = document.activeElement?.id === "name"; at = house.key
  if (held) return
  const small = { night: .35, lit: .5 }, was = middle
  const sample = shape => { middle = 500; const art = `<svg viewBox="434 92 132 172" aria-hidden="true">${build({ ...one, x: 0, y: 0, shape, roof: "none", flag: false }, 5, small, { key: "sample", name: "" })}</svg>`; middle = was; return art }
  const name = make("input", { id: "name", maxlength: 24, autocomplete: "off", spellcheck: "false", "aria-label": L("Name of the house", "Evin adı"), oninput: () => { one.name = name.value.trim(); draw() }, onfocus: () => past.push(JSON.stringify(looks)), onblur: () => { keep(); all() }, onkeydown: event => { if (event.key === "Enter") name.blur() } }); name.value = title(house)
  const spot = $("side").scrollTop
  $("side").replaceChildren(...[
    make("div", {}, name, story(house)),
    !own(house) && make("button", { class: "strong", id: "open", onclick: async () => { tell(L(`${title(house)} opens…`, `${title(house)} açılıyor…`)); await consult({ open: house.key }) } }, L("Go on where I stopped", "Kaldığım yerden devam et")),
    pick(L("Shape", "Biçim"), "shape", Object.entries(shapes).map(([value, words]) => [value, words]), sample, "shapes"),
    pick(L("Roof", "Çatı"), "roof", Object.entries(roofs)),
    pick(L("Walls", "Duvar"), "wall", walls.map((colour, at) => [at, "", { class: "dot", style: `--c:${colour}`, "aria-label": L(`Wall colour ${at + 1}`, `Duvar rengi ${at + 1}`) }])),
    pick(L("Light in the windows", "Pencere ışığı"), "light", lights.map((colour, at) => [at, "", { class: "dot", style: `--c:${colour}`, "aria-label": L(`Light ${at + 1}`, `Işık rengi ${at + 1}`) }])),
    make("div", { class: "end" }, make("button", { class: "soft", id: "luck", onclick: () => change(() => Object.assign(one, design(Math.random))) }, L("Design it for me", "Benim yerime tasarla")), make("button", { class: "soft", id: "undo", ...(!past.length && { disabled: "" }), onclick: () => { looks = JSON.parse(past.pop()); settle(); keep(); tell(""); all() } }, L("Undo", "Geri al")),
      !own(house) && make("button", { class: "soft", id: "flag", onclick: () => change(() => { one.flag = !one.flag }, one.flag ? "" : L(`${title(house)} is finished. The flag is up.`, `${title(house)} bitti. Bayrak dikildi.`)) }, one.flag ? L("Take the flag down", "Bayrağı indir") : L("Finished: put up the flag", "Proje bitti, bayrak dik")),
      !own(house) && make("button", { class: "soft", id: "hide", onclick: () => change(() => { one.hidden = true; at = "" }, L(`${title(house)} is hidden. It goes on counting.`, `${title(house)} gizlendi. Saymaya devam eder.`)) }, L("Hide it", "Gizle")),
      Object.values(looks.all).some(one => one.hidden) && make("button", { class: "soft", id: "unhide", onclick: () => change(() => { for (const one of Object.values(looks.all)) if (one.hidden) { delete one.hidden; one.x = one.y = -1; [one.x, one.y] = lot() ?? [0, 0] } }) }, L("Show hidden houses", "Gizlenenleri göster"))),
  ].filter(Boolean)); $("side").scrollTop = spot
}
function all() {
  const seen = shown(), jobs = seen.reduce((sum, house) => sum + house.jobs, 0), projects = seen.filter(house => !own(house)).length
  $("sum").textContent = settled ? L(`${projects} ${projects === 1 ? "project" : "projects"}, ${jobs} finished ${jobs === 1 ? "job" : "jobs"}`, `${projects} proje, ${jobs} biten iş`) : L("Reading the last weeks…", "Son haftalar okunuyor…")
  draw(); panel()
}
async function consult(wish = null) {
  const now = await invoke("town", { wish }); if (!now?.houses) return
  const same = JSON.stringify([now.houses, now.settled]) === JSON.stringify([houses, settled]); houses = now.houses; settled = now.settled; snow = !!now.snow
  if (settle()) keep(); else if (same && ready) return
  ready = true; all()
}

$("town").value = ""; $("town").setAttribute("aria-label", L("Name of the city", "Şehrin adı")); $("town").placeholder = L("My city", "Şehrim")
$("town").oninput = () => { looks.town = $("town").value.trim() }; $("town").onblur = keep; $("town").onkeydown = event => { if (event.key === "Enter") $("town").blur() }
$("map").setAttribute("aria-label", L("Map of your city", "Şehrinin haritası")); $("share").textContent = L("Share a picture", "Resmini paylaş")
const choose = key => { at = key; $("side").scrollTop = 0; tell(""); all() }
const settleAt = (x, y) => { const house = picked(); change(() => Object.assign(look(house), { x, y }), L(`${title(house)} has moved.`, `${title(house)} taşındı.`)) }
const press = event => {
  const spot = event.target.closest("[data-house], [data-lot]"); if (!spot) return
  if (spot.dataset.house !== undefined) choose(spot.dataset.house); else settleAt(...spot.dataset.lot.split(",").map(Number))
}
$("place").onclick = event => { if (event.target !== $("world")) press(event) }; $("map").onkeydown = event => { if (event.key === "Enter" || event.key === " ") { event.preventDefault(); press(event) } }

// Drag to go around, turn the wheel to come closer.
{ const canvas = $("world"); let from = null
  canvas.onpointerdown = event => { if (event.button) return; from = [event.clientX, event.clientY, false]; try { canvas.setPointerCapture(event.pointerId) } catch { /* It has been let go already. */ } }
  canvas.onpointermove = event => {
    if (!world) return
    if (!from) { canvas.className = world.at(event.clientX, event.clientY) ? "over" : ""; return }
    const dx = event.clientX - from[0], dy = event.clientY - from[1]; if (!from[2] && Math.hypot(dx, dy) < 5) return
    from = [event.clientX, event.clientY, true]; canvas.className = "held"; world.turn(dx, dy); hang()
  }
  canvas.onpointerup = event => {
    const moved = from?.[2]; from = null; canvas.className = ""; if (moved || !world) return
    const hit = world.at(event.clientX, event.clientY); if (hit?.house !== undefined) choose(hit.house); else if (hit?.lot && !road(...hit.lot) && !park(...hit.lot)) settleAt(...hit.lot)
  }
  canvas.onpointercancel = () => { from = null; canvas.className = "" }
  canvas.onwheel = event => { event.preventDefault(); world?.zoom(Math.exp(event.deltaY * (event.ctrlKey ? .008 : .0012))); hang() }
  canvas.onkeydown = event => { const way = { ArrowLeft: [-30, 0], ArrowRight: [30, 0], ArrowUp: [0, 24], ArrowDown: [0, -24] }[event.key], near = { "+": .88, "=": .88, "-": 1.14 }[event.key]; if (!world || !way && !near) return; event.preventDefault(); if (way) world.turn(...way); else world.zoom(near); hang() }
}

/// Brings in the three dimensions, for those who want them. Otherwise the city is a drawing, which is much lighter.
const script = async file => { const one = document.createElement("script"); if (mac) one.textContent = await invoke("town_script", { file }); else { one.src = file; one.async = false } const there = mac ? null : new Promise((good, bad) => { one.onload = good; one.onerror = () => bad(new Error(file)) }); document.head.append(one); await there }
async function rise() {
  choosing = true; $("view").disabled = true; tell(L("The city is being built…", "Şehir kuruluyor…"))
  try {
    if (!window.CityWorld) for (const file of ["three.js", "city-parts.js", "city-3d.js"]) await script(file)
    $("world").hidden = false; world = await window.CityWorld($("world"), { copy: !!mac }); window.kavraCity = world; world?.follow(hang)
  } catch (trouble) { console.error(trouble); world = null }
  if (!world) renew()
  choosing = false; $("view").disabled = false; dress(); tell(world ? "" : L("This computer cannot draw it in 3D.", "Bu bilgisayar şehri 3D çizemiyor.")); if (ready) all()
}
function dress() {
  $("map").toggleAttribute("hidden", !!world); $("world").hidden = !world; if (world) $("map").replaceChildren(); else { $("signs").replaceChildren(); $("list").replaceChildren() }
  $("note").textContent = L(`This window takes ${world ? "up to 400" : "about 150"} MB of memory. When you go to another window it stops at once, and closes by itself after 20 seconds.`, `Bu pencere ${world ? "400 MB'a kadar" : "yaklaşık 150 MB"} bellek kullanır. Başka pencereye geçince hemen durur, 20 saniye sonra kendiliğinden kapanır.`)
  $("view").textContent = world ? L("2D view", "2D görünüm") : L("3D view", "3D görünüm")
  $("view").title = world ? L("About 150 MB of memory", "Yaklaşık 150 MB bellek") : L("Takes up to 400 MB of memory", "400 MB'a kadar bellek kullanır")
}
/// A canvas that has been drawn on once is of no use for a new start.
function renew() {
  const old = $("world"), next = old.cloneNode(); for (const name of ["pointerdown", "pointermove", "pointerup", "pointercancel", "wheel", "keydown"]) next["on" + name] = old["on" + name]
  next.addEventListener("webglcontextlost", lost); old.replaceWith(next)
}
function flatten() { world?.end(); world = null; renew(); dress(); if (ready) all() }
const lost = () => { if (world) flatten() }
$("world").addEventListener("webglcontextlost", lost); $("world").setAttribute("aria-label", L("Your city. Drag or use the arrow keys to go around it, plus and minus to come closer.", "Şehrin. Sürükleyerek ya da ok tuşlarıyla etrafında dönersin, artı ve eksiyle yaklaşırsın."))
$("view").onclick = () => { const on = !world; invoke("town_deep", { on }); if (on) rise(); else flatten() }

/// A picture to share. The names of projects can be nobody's business, so they stay out unless the person wants them in.
async function share(names) {
  if (world) {
    const canvas = world.picture({ ...scene({ secret: !names, live: "" }), chosen: null }, 1600, 1100), sheet = make("canvas", { width: 1600, height: 1250 }), pen = sheet.getContext("2d")
    pen.drawImage(canvas, 0, 0); pen.fillStyle = "#0d1017"; pen.fillRect(0, 1100, 1600, 150)
    const write = (words, x, y, size, tint, weight = 400, side = "left") => { pen.font = `${weight} ${size}px "Segoe UI", system-ui, sans-serif`; pen.fillStyle = tint; pen.textAlign = side; pen.fillText(words, x, y) }
    write(looks.town || L("My city", "Şehrim"), 54, 1174, 46, "#edf2fa", 600); write($("sum").textContent, 54, 1217, 26, "#aab4c6"); write("Kavra", 1546, 1194, 36, "#edf2fa", 600, "right"); hang()
    return invoke("town_picture", { data: sheet.toDataURL("image/png") })
  }
  const { art, width, height } = paint({ names }), high = height + 96, words = looks.town || L("My city", "Şehrim")
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${width} ${high}" width="${width * 1.6}" height="${high * 1.6}" font-family="Segoe UI, system-ui, sans-serif">${art}<rect x="0" y="${height}" width="${width}" height="96" fill="#0d1017"/><text x="34" y="${height + 47}" font-size="30" font-weight="600" fill="#edf2fa">${safe(words)}</text><text x="34" y="${height + 75}" font-size="17" fill="#aab4c6">${safe($("sum").textContent)}</text><text x="${width - 34}" y="${height + 60}" text-anchor="end" font-size="22" font-weight="600" fill="#edf2fa">Kavra</text></svg>`
  const image = new Image(); image.src = "data:image/svg+xml;charset=utf-8," + encodeURIComponent(svg); await image.decode()
  const canvas = make("canvas", { width: Math.round(width * 1.6), height: Math.round(high * 1.6) }); canvas.getContext("2d").drawImage(image, 0, 0, canvas.width, canvas.height)
  return invoke("town_picture", { data: canvas.toDataURL("image/png") })
}
$("share").onclick = () => {
  const box = make("input", { type: "checkbox", id: "names" }), shut = () => dialog.remove()
  const dialog = make("dialog", { onclose: shut }, make("h1", {}, L("Picture of your city", "Şehrinin resmi")), make("p", {}, L("It is saved in Pictures and opens. Nothing is sent anywhere, you share it yourself.", "Resimler klasörüne kaydedilir ve açılır. Hiçbir yere gönderilmez, sen paylaşırsın.")), make("label", {}, box, L("Show the names on the signs", "Tabelalardaki adlar görünsün")),
    make("div", { class: "end" }, make("button", { class: "soft", onclick: () => dialog.close() }, L("Cancel", "Vazgeç")), make("button", { class: "strong", id: "make", onclick: async () => { const names = box.checked; dialog.close(); const good = await share(names).catch(() => false); tell(good ? L("The picture is in Pictures.", "Resim, Resimler klasöründe.") : L("I could not save the picture.", "Resmi kaydedemedim.")) } }, L("Make the picture", "Resmi hazırla"))))
  document.body.append(dialog); dialog.showModal()
}
document.oncontextmenu = event => event.preventDefault()
Promise.all([invoke("town_looks"), invoke("town_deep")]).then(([kept, deep]) => { if (kept?.all) looks = { town: "", ...kept }; $("town").value = looks.town; dress(); panel(); if (deep) rise(); else choosing = false; consult() })
setInterval(() => { if (document.visibilityState === "visible") consult() }, 4000)
setInterval(() => { if (ready && document.visibilityState === "visible") draw() }, 300000)
}
