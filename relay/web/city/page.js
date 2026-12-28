// The city of somebody, in 3D. It comes with the address, behind the #, and that part of an address never leaves the browser.
"use strict"
const $ = id => document.getElementById(id), shapes = ["house", "block", "tower", "steps", "round"], roofs = ["none", "garden", "mast", "pool", "sign"]
const plain = text => Uint8Array.from(atob(text.replaceAll("-", "+").replaceAll("_", "/")), sign => sign.charCodeAt())

/// The same as pack() in windows/ui/city.js, the other way round. Nothing in it is trusted.
function unpack(text) {
  const all = plain(text), words = new TextDecoder(); let at = 0
  const byte = () => { if (at >= all.length) throw Error("short"); return all[at++] }, string = () => { const size = byte(), part = all.subarray(at, at + size); at += size; return words.decode(part).slice(0, 40) }
  if (byte() !== 1) throw Error("another version")
  const more = byte(), name = string(), houses = [], jobs = byte() | byte() << 8
  while (at < all.length && houses.length < 180) {
    const spot = byte(), look = byte(), high = byte(), now = byte(), title = string()
    houses.push({ key: String(houses.length), x: spot >> 4, y: spot & 15, shape: shapes[look >> 5] ?? "house", roof: roofs[look >> 2 & 7] ?? "none", light: look & 3, wall: Math.min(5, high >> 5), levels: Math.max(1, Math.min(16, high & 31)), flag: !!(now & 1), crane: !!(now & 2), asleep: !!(now & 4), own: !!(now & 8), live: ["", "work", "wait"][now >> 4 & 3] ?? "", name: title })
  }
  const taken = new Set(); return { snow: !!(more & 1), turkish: !!(more & 2), name, jobs, houses: houses.filter(house => house.x < 15 && house.y < 15 && !taken.has(house.x * 16 + house.y) && taken.add(house.x * 16 + house.y)) }
}
/// The same city without any names, for others.
function nameless(text) {
  const all = plain(text), kept = [all[0], all[1], 0]; let at = 3 + all[2]; kept.push(all[at++], all[at++])
  while (at < all.length) { kept.push(...all.subarray(at, at + 4), 0); at += 5 + all[at + 4] }
  return btoa(String.fromCharCode(...kept)).replaceAll("+", "-").replaceAll("/", "_").replaceAll("=", "")
}
const sample = () => ({ snow: false, turkish: navigator.language.startsWith("tr"), name: "", jobs: 0, sample: true, houses: [["house", "none", 2, 0, 6, 2, 4], ["round", "garden", 0, 0, 14, 2, 1, 1], ["tower", "sign", 3, 2, 11, 1, 4], ["block", "pool", 2, 1, 7, 4, 1], ["steps", "mast", 1, 1, 8, 4, 4], ["house", "garden", 4, 0, 3, 5, 5], ["block", "none", 5, 0, 9, 1, 1]].map(([shape, roof, wall, light, levels, x, y, crane], at) => ({ key: String(at), name: roof === "sign" ? "Kavra" : "", shape, roof, wall, light, levels, x, y, crane: !!crane, live: crane ? "work" : "", flag: false, asleep: false })) })

let text = location.hash.slice(1), city
// It stays out of the address bar and out of the list of visited pages, and is still there after a reload.
try { if (text) { sessionStorage.setItem("city", text); history.replaceState(null, "", location.pathname) } else text = sessionStorage.getItem("city") ?? "" } catch {}
try { city = /^[\w-]{4,20000}$/.test(text) ? unpack(text) : sample() } catch { city = sample() }
const L = (english, local) => city.turkish ? local : english, named = city.name || (city.sample ? "Kavra" : L("My city", "Şehrim"))
document.documentElement.lang = city.turkish ? "tr" : "en"; document.title = named
$("name").textContent = named
$("sum").textContent = city.sample ? L("An example. Open your own city from Kavra.", "Bu bir örnek. Kendi şehrini Kavra'dan aç.") : (projects => L(`${projects} ${projects === 1 ? "project" : "projects"}, ${city.jobs} finished ${city.jobs === 1 ? "job" : "jobs"}`, `${projects} proje, ${city.jobs} biten iş`))(city.houses.filter(house => !house.own).length)
$("note").textContent = L("3D takes up to 400 MB of memory in your browser. Close this tab when you have finished. The city came with the link, no server keeps it.", "3D, tarayıcında 400 MB'a kadar bellek kullanır. İşin bitince bu sekmeyi kapat. Şehir linkle geldi, hiçbir sunucu onu saklamaz.")
$("world").setAttribute("aria-label", L("The city. Drag or use the arrow keys to go around it, plus and minus to come closer.", "Şehir. Sürükleyerek ya da ok tuşlarıyla etrafında dönersin, artı ve eksiyle yaklaşırsın."))
$("told").textContent = L("The city is being built…", "Şehir kuruluyor…")

const side = () => city.houses.some(house => house.x > 10 || house.y > 10) ? 15 : city.houses.length > 32 || city.houses.some(house => house.x > 6 || house.y > 6) ? 11 : 7
const hour = () => { const now = new Date(); return now.getHours() + now.getMinutes() / 60 }
const script = file => new Promise((good, bad) => { const one = document.createElement("script"); one.src = file; one.onload = good; one.onerror = () => bad(Error(file)); document.head.append(one) })
let chosen = null, world = null
const draw = () => world.set({ size: side(), hour: hour(), snow: city.snow, chosen, houses: city.houses.map(house => ({ ...house })) })
/// Every house says its name: the chosen one first, then the nearest, and none covers another.
const signs = city.houses.filter(house => house.name && !house.own).map(house => { const sign = document.createElement("span"); sign.textContent = house.name; $("signs").append(sign); return { house, sign, wide: 0 } })
function hang() {
  const taken = [], all = []
  for (const one of signs) { const at = world.spot(one.house.key); one.wide ||= one.sign.offsetWidth; if (at) all.push([one, ...at]); else one.sign.style.visibility = "hidden" }
  all.sort((a, b) => (b[0].house.key === chosen) - (a[0].house.key === chosen) || b[2] - a[2])
  for (const [one, x, y] of all) {
    const free = !taken.some(([left, high, wide]) => Math.abs(left - x) < (wide + one.wide) / 2 + 4 && Math.abs(high - y) < 30); if (free) taken.push([x, y, one.wide])
    one.sign.style.visibility = free ? "visible" : "hidden"; one.sign.style.transform = `translate(${x.toFixed(1)}px, ${y.toFixed(1)}px) translate(-50%, 20%)`
  }
}
function choose(key) { chosen = key; for (const { house, sign } of signs) sign.className = house.key === key ? "chosen" : ""; draw(); hang() }

async function begin() {
  for (const file of ["three.js", "parts.js", "world.js"]) await script(file)
  world = await window.CityWorld($("world")); if (!world) throw Error("no graphics")
  window.kavraCity = world; world.follow(hang); draw(); hang(); $("told").textContent = ""
  setInterval(() => { if (document.visibilityState === "visible") draw() }, 300_000)
  const canvas = $("world"); let from = null
  canvas.addEventListener("webglcontextlost", () => { $("told").textContent = L("The graphics card has let go of the city. Load the page again.", "Ekran kartı şehri bıraktı. Sayfayı yenile.") })
  canvas.onpointerdown = event => { if (event.button) return; from = [event.clientX, event.clientY, false]; try { canvas.setPointerCapture(event.pointerId) } catch { /* It has been let go already. */ } }
  canvas.onpointermove = event => {
    if (!from) { canvas.className = world.at(event.clientX, event.clientY)?.house !== undefined ? "over" : ""; return }
    const dx = event.clientX - from[0], dy = event.clientY - from[1]; if (!from[2] && Math.hypot(dx, dy) < 5) return
    from = [event.clientX, event.clientY, true]; canvas.className = "held"; world.turn(dx, dy); hang()
  }
  canvas.onpointerup = event => { const moved = from?.[2]; from = null; canvas.className = ""; if (!moved) choose(world.at(event.clientX, event.clientY)?.house ?? null) }
  canvas.onpointercancel = () => { from = null; canvas.className = "" }
  canvas.addEventListener("wheel", event => { event.preventDefault(); world.zoom(Math.exp(event.deltaY * (event.ctrlKey ? .008 : .0012))); hang() }, { passive: false })
  canvas.onkeydown = event => { const way = { ArrowLeft: [-30, 0], ArrowRight: [30, 0], ArrowUp: [0, 24], ArrowDown: [0, -24] }[event.key], near = { "+": .88, "=": .88, "-": 1.14 }[event.key]; if (!way && !near) return; event.preventDefault(); if (way) world.turn(...way); else world.zoom(near); hang() }
}
begin().catch(trouble => { console.error(trouble); $("told").textContent = L("This browser cannot draw the city in 3D.", "Bu tarayıcı şehri 3D çizemiyor.") })

if (!city.sample) {
  const button = $("copy"); button.hidden = false; button.textContent = L("Copy the link", "Linki kopyala"); button.title = L("Without the names of your projects", "Projelerinin adı olmadan")
  button.onclick = async () => { try { await navigator.clipboard.writeText(`${location.origin}${location.pathname}#${nameless(text)}`); button.textContent = L("Copied, without names", "Kopyalandı, adlar gizli") } catch { button.textContent = L("Not copied", "Kopyalanamadı") } setTimeout(() => { button.textContent = L("Copy the link", "Linki kopyala") }, 2500) }
}
