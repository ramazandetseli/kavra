// One mouse for two computers, on a real Mac: node across.mjs <Kavra> <folder for the photos>. The other computer is shared/peer.mjs.
import { execFileSync, spawn } from "node:child_process"
import { mkdirSync, mkdtempSync, readFileSync, statSync, writeFileSync } from "node:fs"
import { createServer } from "node:http"
import { deflateSync } from "node:zlib"
import { tmpdir } from "node:os"
import { dirname, join, resolve } from "node:path"
import { fileURLToPath } from "node:url"
import { Peer, seed } from "../shared/peer.mjs"
const [program, out] = process.argv.slice(2).map(path => resolve(path)), here = dirname(fileURLToPath(import.meta.url)), nap = time => new Promise(done => setTimeout(done, time))
mkdirSync(out, { recursive: true }); let bad = 0; const all = []
const say = (good, text) => { const line = `${good ? "ok  " : "FAIL"} ${String(text).slice(0, 700)}`; all.push(line); writeFileSync(join(out, "across.txt"), all.join("\n")); console.log(good ? line : `::error title=FAIL::${line}`); if (!good) bad++ }
const until = async (act, text, time = 10000) => { let last; for (const end = Date.now() + time; Date.now() < end; await nap(60)) { last = await act(); if (last) { say(true, text); return last } } say(false, `${text} (${JSON.stringify(last)})`) }
// Never in one piece: a peer that says nothing for four seconds is taken for gone.
const run = (tool, ...words) => new Promise(done => spawn(tool, words, { stdio: "ignore" }).on("exit", done)), photo = name => run("screencapture", "-x", join(out, name))
say(/ALL OK/.test(execFileSync(program, ["--across"], { encoding: "utf8" })), "words, keys and edges: " + execFileSync(program, ["--across"], { encoding: "utf8" }).trim())
const home = mkdtempSync(join(tmpdir(), "kavra-")), tool = join(home, "hands"); execFileSync("swiftc", ["-O", join(here, "across.swift"), "-o", tool], { stdio: "inherit" })
const hands = spawn(tool); let words = "", waits = []; hands.stdout.on("data", part => { words += part; for (let at; (at = words.indexOf("<")) >= 0; words = words.slice(at + 1)) waits.shift()?.(words.slice(0, at).trim()) }); hands.stderr.on("data", part => console.log("hands: " + part))
const hand = (...order) => new Promise(done => { waits.push(done); hands.stdin.write(order.join(" ") + "\n") }), spot = async () => (await hand("where")).split(" ").map(Number)
const push = async (x, y, steps = 1) => { for (let at = 0; at < steps; at++) { await hand("push", x, y); await nap(12) } }
const [wide, high] = (await hand("size")).split(" ").map(Number), near = (one, other, by = 3) => Math.abs(one - other) <= by
const folder = join(home, "Kavra"); mkdirSync(folder)
const env = { ...process.env, KAVRA_ACROSS: folder }, read = name => { try { return JSON.parse(readFileSync(join(folder, name), "utf8")) } catch { return null } }
let kavra; const start = () => { kavra = spawn(program, ["-AppleLanguages", "(en)"], { env, stdio: "ignore" }) }, stop = async () => { kavra.kill(); await nap(1500) }
const code = "ABCD-EFGH-JKLM", pair = host => writeFileSync(join(folder, "across.pair"), JSON.stringify({ code, host, until: Date.now() / 1000 + 500 }))
const crc = data => { let all = -1; for (const byte of data) { all ^= byte; for (let at = 0; at < 8; at++) all = all >>> 1 ^ (all & 1 ? 0xedb88320 : 0) } return ~all >>> 0 }, piece = (name, data) => { const body = Buffer.concat([Buffer.from(name), data]), out = Buffer.alloc(body.length + 8); out.writeUInt32BE(data.length); body.copy(out, 4); out.writeUInt32BE(crc(body), body.length + 4); return out }
const png = (w, h, colour) => { const head = Buffer.alloc(13); head.writeUInt32BE(w); head.writeUInt32BE(h, 4); head.set([8, 2], 8); return Buffer.concat([Buffer.from("89504e470d0a1a0a", "hex"), piece("IHDR", head), piece("IDAT", deflateSync(Buffer.concat(Array.from({ length: h }, () => Buffer.concat([Buffer.from([0]), Buffer.concat(Array(w).fill(Buffer.from(colour)))]))))), piece("IEND", Buffer.alloc(0))]) }

// Kavra shows the code, and a Windows computer comes
pair(true); start(); await nap(6000); const wrong = new Peer(seed("ABCD-EFGH-JKLN")).visit(); await until(() => wrong.closed || wrong.failed, "somebody with a wrong code does not come in"); say(!wrong.open && !wrong.about, "and learns nothing")
let peer = new Peer(seed(code), "PC of Ada"); peer.system = "windows"; peer.visit(); if (!await until(() => peer.open, "the one with the right code does", 20000)) { await photo("across-none.png"); process.exit(1) }
await until(() => read("across.json")?.key === peer.lasting.toString("base64"), "both keep the same key for the next time"); say((statSync(join(folder, "across.json")).mode & 0o777) === 0o600, "which nobody else may read"); say(peer.about.system === "mac" && peer.about.name, "it says who it is: " + JSON.stringify(peer.about)); await until(() => peer.get("stands")[0]?.side === "right", "and where the other one is")
const lasting = peer.lasting; peer.end(); await nap(600); const old = new Peer(seed(code)).visit(); await until(() => old.closed, "the code does not work twice"); say(!old.open, "nobody is let in")
const again = async () => { peer = new Peer(lasting, "PC of Ada"); peer.system = "windows"; peer.visit(); await until(() => peer.open, "the lasting key works", 20000); await nap(900) }; await again()
const ready = await until(() => read("across.state")?.tap, "Kavra may use the mouse and the keys here", 8000); say(true, JSON.stringify(read("across.state")))

// what was copied
peer.copy(Buffer.from("Merhaba dünya\nşğıİ"), false); await until(async () => await hand("text") === "Merhaba dünya\\nşğıİ", "a text from there is here: " + await hand("text"))
peer.copy(png(1400, 900, [20, 180, 90]), true); await until(async () => /^1400x900 1[78]\d [1-9]/.test(await hand("picture")), "a picture from there can be pasted here"); say(true, await hand("picture")); await nap(900); say(!peer.get("copied").length, "and does not come back")
await hand("copy", "from the Mac"); await until(() => peer.get("copied").some(word => word.data.toString() === "from the Mac"), "a text from here is there"); peer.clear(); await hand("paint", 640, 360); await until(() => peer.get("copied").some(word => word.picture && word.data.readUInt32BE(16) === 640 && word.data.readUInt32BE(20) === 360), "so is a picture")
peer.clear(); const file = join(home, "photo.png"); writeFileSync(file, png(50, 40, [1, 2, 3])); await hand("file", file); await until(() => peer.get("copied").some(word => word.picture && word.data.equals(readFileSync(file))), "and a picture that was copied as a file"); peer.clear(); await hand("secret"); await nap(1500); say(!peer.get("copied").length, "what a password manager marks stays here")

if (ready) {
  // the mouse of the other computer comes here
  await run("open", "-a", "TextEdit"); await nap(4000); await run("osascript", "-e", 'tell application "TextEdit" to make new document', "-e", 'tell application "TextEdit" to activate'); await nap(1500); say(peer.open && !peer.closed, "still connected after an app has started"); if (!peer.open) await again(); say(true, "in front: " + await hand("front"))
  await hand("set", 400, 200); peer.enter(.5); await until(async () => { const [x, y] = await spot(); return near(x, 1) && near(y, high / 2) }, "its mouse comes in at the left edge"); peer.move(300, 50); await until(async () => { const [x, y] = await spot(); return near(x, 301) && near(y, high / 2 + 50) }, "and moves: " + await hand("where"))
  for (const key of [0xb, 0x8, 0xf, 0xf, 0x12]) peer.tap(key); peer.tap(0xe1, 0x1e); peer.tap(0x2c); peer.tap(0x1c); peer.tap(0x28); await nap(600); await photo("across-guest.png"); peer.tap(0xe0, 0x04); await nap(300); peer.clear(); peer.tap(0xe0, 0x06); await until(() => peer.get("copied").some(word => word.data.toString().toLowerCase().trim() === "hello! y"), "its keys write here, and Ctrl C copies: " + JSON.stringify(peer.get("copied").map(word => word.data.toString())))
  peer.clear(); peer.key(0xe1, true); await nap(200); say(await hand("down", 56) === "true", "a key is held"); peer.move(-4000, 0); await until(() => peer.get("leave").length, "the mouse goes back over the edge"); await nap(200); say(await hand("down", 56) === "false", "and no key stays down here")
  peer.clear(); peer.enter(.5); await nap(200); await push(30, 0, 3); await until(() => peer.get("release").length, "who takes the mouse of this Mac has it")
  // the mouse of this Mac goes there
  await hand("set", 60, Math.round(high * .25)); await push(3, 0, 2); await run("screencapture", "-x", "-C", join(out, "across-arrow-1.png")); peer.clear(); await push(-40, 0, 4); const enter = await until(() => peer.get("enter")[0], "pushed over the edge the mouse goes there"); say(near(enter?.at * 100, 25, 2), `at the same height: ${enter?.at}`); await nap(300); const park = await spot(); await run("screencapture", "-x", "-C", join(out, "across-arrow-2.png"))
  peer.clear(); await push(25, 10, 12); await push(-25, 0, 4); await nap(200); const sum = name => peer.get("move").reduce((all, step) => all + step[name], 0); say(near(sum("x"), 200, 3) && near(sum("y"), 120, 3), `every step arrives there: ${sum("x")} ${sum("y")}`); say(true, `the one here waits: ${park} ${await spot()}`)
  await hand("mouse", 1); await hand("mouse", 0); await hand("wheel", 2); await hand("key", 55, 1); await hand("key", 8, 1); await hand("key", 8, 0); await hand("key", 55, 0); await nap(300)
  say(peer.get("button").map(word => +word.down).join() === "1,0" && peer.get("wheel").some(word => word.y > 0), "so do clicks and the wheel: " + JSON.stringify(peer.get("wheel"))); const keys = peer.get("key").map(word => word.key.toString(16) + (word.down ? "+" : "-")).join(" "); say(keys === "e3+ 6+ 6- e3-", "and the keys: " + keys); await photo("across-away.png")
  peer.leave(.75); await until(async () => { const [x, y] = await spot(); return near(x, 1) && near(y, high * .75, 4) }, "it comes back where it left there"); await push(40, 0, 3); await run("screencapture", "-x", "-C", join(out, "across-arrow-3.png")); peer.clear(); await push(-10, 0, 3); await nap(200); say(!peer.heard.length, "then everything stays here")
  await push(-60, 0, 4); await until(() => peer.get("enter").length, "over again"); await hand("key", 56, 1); await hand("key", 60, 1); await until(() => peer.get("release").length, "both Shift keys bring it back"); await hand("key", 56, 0); await hand("key", 60, 0); await nap(200)
  await push(50, 0, 3); await hand("mouse", 1); peer.clear(); await push(-60, 0, 6); await nap(300); say(!peer.get("enter").length, "who marks a text does not fall over the edge"); await hand("mouse", 0); await nap(200)
  await push(60, 0, 2); await push(-60, 0, 4); await until(() => peer.get("enter").length, "over once more"); peer.end(); await nap(700); const first = await spot(); await push(30, 0, 4); await nap(200); say((await spot())[0] > first[0] + 60, `the line breaks, and the mouse is here at once: ${first} > ${await spot()}`)
  await again(); await hand("set", 60, 300); await push(-40, 0, 4); await until(() => peer.get("enter").length, "over"); peer.silent = true; await nap(3600); await push(5, 0, 1); await until(() => peer.get("release").length, "after three seconds without a word it comes home"); const quiet = await spot(); await push(30, 0, 4); await nap(200); say((await spot())[0] > quiet[0] + 60, "and a computer that falls silent gives the mouse back"); peer.end(); await nap(500); await again()
  // the screen of this Mac sleeps
  await hand("set", 400, 200); await run("pmset", "displaysleepnow"); await nap(5000); say(true, "before: " + await hand("asleep")); peer.clear(); peer.enter(.5); peer.move(40, 0); await nap(300); peer.move(-400, 0); await until(() => peer.get("leave").length, "from a Mac whose screen sleeps the mouse comes back", 3000)
  peer.enter(.5); await until(async () => (await hand("asleep")).startsWith("false"), "and the screen wakes up when it comes: " + await hand("asleep"), 8000); peer.move(200, 0); await until(async () => near((await spot())[0], 201), "then it is seen where it is"); peer.release(); await nap(300)
  // a page
  const asked = []; createServer((ask, answer) => { asked.push(ask.url); answer.setHeader("content-type", "text/html"); answer.end("<title>Kavra page</title><h1>Hello</h1>") }).listen(9555, "127.0.0.1")
  peer.page("file:///etc/passwd"); peer.page("http://127.0.0.1:9555/hello?a=1"); await until(() => asked.includes("/hello?a=1"), "a page from there opens here", 40000); await nap(4000); say(true, "in front: " + await hand("front")); await photo("across-page.png")
}
peer.end(); await stop()
// the other way round: Kavra types the code
writeFileSync(join(folder, "across.json"), "{}"); pair(false); const other = await new Peer(seed(code), "Mac of Ada").host(); start(); await until(() => other.open, "Kavra finds the other computer with the code", 30000); say(other.asked || other.open, "without an address"); other.end(); await stop()
hands.stdin.end(); say(true, `fail=${bad} ok=${all.length + 1 - bad}`); process.exit(bad ? 1 : 0)
