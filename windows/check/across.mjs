// One mouse for two computers, on a real Windows desktop: node across.mjs <kavra.exe> <folder for the photos>. The other computer is shared/peer.mjs.
import { spawn } from "node:child_process"
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { createServer } from "node:http"
import { deflateSync } from "node:zlib"
import { tmpdir } from "node:os"
import { dirname, join, resolve } from "node:path"
import { fileURLToPath } from "node:url"
import { Peer, seed } from "../../shared/peer.mjs"
const [program, out] = process.argv.slice(2).map(path => resolve(path)), here = dirname(fileURLToPath(import.meta.url)), nap = time => new Promise(done => setTimeout(done, time))
mkdirSync(out, { recursive: true }); let bad = 0; const all = []
const say = (good, text) => { const line = `${good ? "ok  " : "FAIL"} ${String(text).slice(0, 700)}`; all.push(line); writeFileSync(join(out, "across.txt"), all.join("\n")); console.log(good ? line : `::error title=FAIL::${line}`); if (!good) bad++ }
const until = async (act, text, time = 10000) => { let last; for (const end = Date.now() + time; Date.now() < end; await nap(60)) { last = await act(); if (last) { say(true, text); return last } } say(false, `${text} (${JSON.stringify(last)})`) }
// the hands
const hands = spawn("powershell", ["-NoProfile", "-STA", "-ExecutionPolicy", "Bypass", "-File", join(here, "across.ps1")]); let words = "", waits = []
hands.stdout.on("data", part => { words += part; for (let at; (at = words.indexOf("<")) >= 0; words = words.slice(at + 1)) waits.shift()?.(words.slice(0, at).trim()) }); hands.stderr.on("data", part => console.log("hands: " + part))
const hand = (...order) => new Promise(done => { waits.push(done); hands.stdin.write(order.join(" ") + "\n") }), spot = async () => (await hand("where")).split(" ").map(Number)
const push = async (x, y, steps = 1) => { for (let at = 0; at < steps; at++) { await hand("push", x, y); await nap(8) } }
const [wide, high] = (await hand("size")).split(" ").map(Number), near = (one, other, by = 3) => Math.abs(one - other) <= by
const home = join(tmpdir(), "kavra-across"), folder = join(home, "Kavra"); rmSync(home, { recursive: true, force: true }); mkdirSync(folder, { recursive: true })
writeFileSync(join(folder, "settings.json"), JSON.stringify({ taskbar: false, welcome: false, tour: 0, terms: 99, agreed: 99, greet: false, count: false, updates: false, island: true }))
const env = { ...process.env, KAVRA_HOME: home }, read = name => { try { return JSON.parse(readFileSync(join(folder, name), "utf8")) } catch { return null } }
let kavra; const start = () => kavra = spawn(program, { env, stdio: "ignore" }), stop = async () => { kavra.kill(); await new Promise(done => kavra.exitCode === null && kavra.signalCode === null ? kavra.on("exit", done) : done()); await nap(700) }
const code = "ABCD-EFGH-JKLM", pair = host => writeFileSync(join(folder, "across.pair"), JSON.stringify({ code: code.replaceAll("-", ""), host, until: Math.floor(Date.now() / 1000) + 500 }))
// a small picture without a library
const crc = data => { let all = -1; for (const byte of data) { all ^= byte; for (let at = 0; at < 8; at++) all = all >>> 1 ^ (all & 1 ? 0xedb88320 : 0) } return ~all >>> 0 }, piece = (name, data) => { const body = Buffer.concat([Buffer.from(name), data]), out = Buffer.alloc(body.length + 8); out.writeUInt32BE(data.length); body.copy(out, 4); out.writeUInt32BE(crc(body), body.length + 4); return out }
const png = (w, h, colour) => { const head = Buffer.alloc(13); head.writeUInt32BE(w); head.writeUInt32BE(h, 4); head.set([8, 2], 8); return Buffer.concat([Buffer.from("89504e470d0a1a0a", "hex"), piece("IHDR", head), piece("IDAT", deflateSync(Buffer.concat(Array.from({ length: h }, () => Buffer.concat([Buffer.from([0]), Buffer.concat(Array(w).fill(Buffer.from(colour)))]))))), piece("IEND", Buffer.alloc(0))]) }

const notes = spawn("notepad.exe", { detached: true, stdio: "ignore" }); notes.unref(); await nap(2500)
// they meet: Kavra types the code that the other one shows
pair(false); let peer = await new Peer(seed(code), "Mac of Ada").host(); start()
if (!await until(() => peer.open, "Kavra finds the other computer with the code", 40000)) { console.log(existsSync(join(folder, "kavra.log")) ? readFileSync(join(folder, "kavra.log"), "utf8") : "no log"); await hand("photo", join(out, "across-none.png")); process.exit(1) }
say(peer.about.system === "windows" && peer.about.name, "and says who it is: " + JSON.stringify(peer.about)); await until(() => read("across.json")?.key === peer.lasting.toString("base64") && read("across.json").name === "Mac of Ada", "both keep the same key for the next time"); say(!existsSync(join(folder, "across.pair")), "the code is used up")
const lasting = peer.lasting; peer.end(); await nap(300); peer = await new Peer(lasting, "Mac of Ada").host(); await until(() => peer.open, "they meet again without a code", 20000); await nap(600)

// the mouse of the other computer comes here
await hand("set", 200, 200); peer.enter(.5); await until(async () => { const [x, y] = await spot(); return near(x, wide - 2) && near(y, high / 2) }, "its mouse comes in at the right edge"); peer.move(-400, 50); await until(async () => { const [x, y] = await spot(); return near(x, wide - 402, 4) && near(y, high / 2 + 50, 4) }, "and moves: " + await hand("where"))
peer.move(-3000, 0); await until(async () => (await spot())[0] === 0, "it stops at the other edge"); peer.move(300, -high); peer.move(0, 300); await nap(200); peer.button(0, true); peer.button(0, false); await until(async () => /notepad/i.test(await hand("front")), "a click brings a window up: " + await hand("front")); await hand("photo", join(out, "across-guest.png"))
for (const key of [0xb, 0x8, 0xf, 0xf, 0x12]) peer.tap(key); peer.tap(0xe1, 0x1e); peer.key(0x2c, true); peer.key(0x2c, true); peer.key(0x2c, false); peer.tap(0x1c); await nap(400)
peer.tap(0xe3, 0x04); await nap(300); peer.clear(); peer.tap(0xe3, 0x06)
await until(() => peer.get("copied").some(word => word.data.toString() === "hello!  y"), "its keys write here, and Command C copies: " + JSON.stringify(peer.get("copied").map(word => word.data.toString()))); await nap(300); say(peer.get("copied").length === 1, "the text arrives there once")
// what was copied
peer.copy(Buffer.from("Merhaba dünya\nşğıİ"), false); await until(async () => await hand("text") === "Merhaba dünya\\nşğıİ" || (await hand("text")).includes("Merhaba"), "a text from there is here: " + await hand("text"))
const big = png(1400, 900, [20, 180, 90]); peer.copy(big, true); await until(async () => (await hand("picture")).startsWith("1400x900") && /G=180/.test(await hand("picture")), "a picture from there can be pasted here"); say(true, await hand("picture")); await nap(800); say(peer.get("copied").length === 1, "and does not come back")
peer.clear(); await hand("paint", 640, 360); await until(() => peer.get("copied").some(word => word.picture && word.data.readUInt32BE(16) === 640 && word.data.readUInt32BE(20) === 360), "a picture from here is there")
peer.clear(); const file = join(home, "photo.png"); writeFileSync(file, png(50, 40, [1, 2, 3])); await hand("file", file); await until(() => peer.get("copied").some(word => word.picture && word.data.equals(readFileSync(file))), "so is a picture that was copied as a file")
peer.clear(); await hand("secret"); await nap(1500); say(!peer.get("copied").length, "what a password manager marks stays here")
// back over the edge, and the hand on this computer
peer.clear(); peer.key(0xe1, true); await nap(200); say(await hand("down", 0x10) === "True", "a key is held"); peer.move(4000, 0); await until(() => peer.get("leave").length === 1, "the mouse goes back over the edge"); await nap(150); say(await hand("down", 0x10) === "False", "and no key stays down here")
peer.clear(); peer.enter(.5); await nap(200); await push(-30, 0, 3); await until(() => peer.get("release").length === 1, "who takes the mouse of this computer has it"); const rest = await spot(); peer.move(-100, 0); await nap(200); say((await spot())[0] === rest[0], "the other one does nothing any more")

// the mouse of this computer goes there
await hand("set", wide - 60, Math.round(high * .25)); peer.clear(); await push(40, 0, 4); const enter = await until(() => peer.get("enter")[0], "pushed over the edge the mouse goes there"); say(near(enter?.at * 100, 25, 2), `at the same height: ${enter?.at}`); await nap(200); const park = await spot()
peer.clear(); await push(-25, 10, 12); await push(25, 0, 4); await nap(200); const sum = name => peer.get("move").reduce((all, step) => all + step[name], 0); say(near(sum("x"), -200, 12) && near(sum("y"), 120, 8), `every step arrives there: ${sum("x")} ${sum("y")}`); say((await spot()).join() === park.join(), `and the one here waits: ${park}`)
await hand("mouse", 2); await hand("mouse", 4); await hand("mouse", 0x800, 120); await hand("mouse", 0x800, -240); await hand("key", 0x11, 1); await hand("key", 0x43, 1); await hand("key", 0x43, 0); await hand("key", 0x11, 0); await hand("key", 0x5b, 1); await hand("key", 0x5b, 0); await nap(200)
say(peer.get("button").map(word => +word.down).join() === "1,0" && peer.get("wheel").map(word => word.y).join() === "120,-240", "so do clicks and the wheel"); const keys = peer.get("key").map(word => word.key.toString(16) + (word.down ? "+" : "-")).join(" "); say(keys === "e0+ 6+ 6- e0- e3+ e3-", "and the keys: " + keys); say(/notepad/i.test(await hand("front")), "nothing of it happens here: " + await hand("front"))
await hand("photo", join(out, "across-away.png")); peer.leave(.75); await until(async () => { const [x, y] = await spot(); return near(x, wide - 2) && near(y, high * .75, 4) }, "it comes back where it left there"); peer.clear(); await push(-20, 0, 3); await hand("key", 0x41, 1); await hand("key", 0x41, 0); await nap(200); say(!peer.heard.length, "and then everything stays here")
await push(60, 0, 4); await until(() => peer.get("enter").length, "over again"); await hand("key", 0xa0, 1); await hand("key", 0xa1, 1); await until(() => peer.get("release").length, "both Shift keys bring it back"); await hand("key", 0xa0, 0); await hand("key", 0xa1, 0); await nap(150); say(await hand("down", 0x10) === "False", "without a Shift that stays")
await push(-50, 0, 3); await hand("mouse", 2); peer.clear(); await push(60, 0, 6); await nap(300); say(!peer.get("enter").length, "who marks a text does not fall over the edge"); await hand("mouse", 4); await nap(200)
// something goes wrong while the mouse is away
await push(-60, 0, 2); await push(60, 0, 4); await until(() => peer.get("enter").length, "over once more"); peer.end(); await nap(500); const first = await spot(); await push(-30, 0, 4); await nap(150); say((await spot())[0] < first[0] - 60, `the line breaks, and the mouse is here at once: ${first} > ${await spot()}`)
peer = await new Peer(lasting, "Mac of Ada").host(); await until(() => peer.open, "they find each other again", 20000); await nap(500); await hand("set", wide - 60, 300); await push(40, 0, 4); await until(() => peer.get("enter").length, "over"); peer.silent = true; await nap(3600); await push(-5, 0, 1); await until(() => peer.get("release").length, "after three seconds without a word it comes home"); const quiet = await spot(); await push(-30, 0, 4); await nap(150); say((await spot())[0] < quiet[0] - 60, "and a computer that falls silent gives the mouse back"); peer.end(); await nap(300)

// pages
peer = await new Peer(lasting, "Mac of Ada").host(); await until(() => peer.open, "here again", 20000); await nap(500); const asked = []; createServer((ask, answer) => { asked.push(ask.url); answer.setHeader("content-type", "text/html"); answer.end("<title>Kavra page</title><h1>Hello</h1>") }).listen(9555, "127.0.0.1")
peer.page("file:///C:/Windows/System32/calc.exe"); peer.page("calc.exe"); peer.page("http://127.0.0.1:9555/hello?a=1"); await until(() => asked.includes("/hello?a=1"), "a page from there opens here", 40000); await nap(4000); await hand("photo", join(out, "across-opened.png"))
spawn("C:/Program Files/Google/Chrome/Application/chrome.exe", ["--no-first-run", "--no-default-browser-check", "--user-data-dir=" + join(home, "chrome"), "http://127.0.0.1:9555/hello?a=1"], { detached: true, stdio: "ignore" }).unref(); await until(async () => /^chrome.*Kavra page/.test(await hand("browser")), "Chrome with the page", 40000); await nap(2500); await hand("photo", join(out, "across-page.png")); say(true, "browser: " + await hand("browser")); await nap(1500); const tab = await hand("tab"); say(/^\d/.test(tab), `its tab: ${tab}`)
if (/^\d/.test(tab)) { const [x, y] = tab.split(" ").map(Number); await hand("set", x, y); await nap(200); peer.clear(); await hand("mouse", 2); await nap(900); await push(12, 0, 20); await hand("photo", join(out, "across-tab.png")); await push(40, 0, 40)
  const page = await until(() => peer.get("page")[0], "a tab that is pushed over the edge opens there", 6000); say(page?.address === "http://127.0.0.1:9555/hello?a=1", "the same page: " + page?.address); await until(() => peer.get("enter").length, "and the mouse goes along"); await hand("mouse", 4); await nap(400); say(!peer.get("button").length, "a button that was never pressed there is not let go there"); peer.leave(.5); await nap(800); await hand("photo", join(out, "across-tab-after.png")); say(/Kavra page/.test(await hand("browser")), "and the tab is still here: " + await hand("browser")) }
// where the other computer stands
peer.stands("top"); await until(() => read("across.json").side === "top", "the other one says that it stands above"); await hand("set", 400, 40); peer.clear(); await push(0, -20, 5); await until(() => peer.get("enter").length, "the mouse goes over the upper edge"); peer.leave(.5); peer.end(); await stop()

// the other way round: Kavra shows the code, and the other one comes
rmSync(join(folder, "across.json")); pair(true); start(); await nap(6000); let wrong = new Peer(seed("ABCD-EFGH-JKLN")).visit(); await until(() => wrong.closed, "somebody with a wrong code does not come in"); say(!wrong.open && !wrong.about, "and learns nothing")
peer = new Peer(seed(code), "PC of Ada"); peer.system = "windows"; peer.visit(); await until(() => peer.open, "the one with the right code does"); await until(() => read("across.json")?.host === true && read("across.json").key === peer.lasting.toString("base64"), "and is known from then on"); await until(() => peer.get("stands")[0]?.side === "left", "it learns where it stands"); const last = peer.lasting; peer.end(); await nap(500)
const old = new Peer(seed(code)).visit(); await until(() => old.closed, "the code does not work twice"); say(!old.open, "nobody is let in"); peer = new Peer(last, "PC of Ada"); peer.visit(); await until(() => peer.open, "the lasting key does"); await nap(400); peer.enter(.5); await nap(200); peer.move(-100, 0); await nap(200); const here2 = await spot(); say(near(here2[0], wide - 102, 4), `and its mouse works: ${here2}`); peer.end(); await stop()
await until(async () => true, "done"); hands.stdin.end(); say(true, `fail=${bad} ok=${all.length + 1 - bad}`); process.exit(bad ? 1 : 0)
