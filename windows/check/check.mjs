// Runs the built app on a real Windows desktop and uses it: node check.mjs <kavra.exe> <folder for the photos>
import { execFileSync, spawn } from "node:child_process"
import { appendFileSync, mkdirSync, readdirSync, readFileSync, writeFileSync, existsSync } from "node:fs"
import { join, resolve, dirname } from "node:path"
import { fileURLToPath } from "node:url"
import { tmpdir } from "node:os"
import { chromium } from "playwright-core"
import { createServer } from "node:http"
import { createHash } from "node:crypto"

const [program, out] = process.argv.slice(2).map(path => resolve(path)), here = dirname(fileURLToPath(import.meta.url))
mkdirSync(out, { recursive: true })
const nap = time => new Promise(done => setTimeout(done, time))
const hand = (what, x = 0, y = 0, file = "x") => execFileSync("powershell", ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", join(here, "hand.ps1"), what, Math.round(x), Math.round(y), file], { encoding: "utf8" }).trim()
let bad = 0
const all = []
const say = (good, text) => { const line = `${good ? "ok  " : "FAIL"} ${String(text).replace(/\r?\n/g, " / ").slice(0, 900)}`; all.push(line); writeFileSync(join(out, "report.txt"), all.join("\n")); console.log(good ? line : `::error title=FAIL::${line}`); if (!good) bad++ }
const until = async (act, text, time = 20000) => { let last; for (const end = Date.now() + time; Date.now() < end; await nap(300)) { try { last = await act(); if (last) { say(true, text); return last } } catch (trouble) { last = trouble.message } } say(false, `${text} (${last})`) }

// a home folder with a little work in it, and a Claude Code that only knows its limits
const home = join(tmpdir(), "kavra-check"), project = join(home, "magaza"), ago = time => new Date(Date.now() - time * 1000).toISOString()
mkdirSync(join(home, ".claude/projects/magaza"), { recursive: true }); mkdirSync(project, { recursive: true }); mkdirSync(join(home, "Pictures"), { recursive: true }); mkdirSync(join(home, "AppData/Local"), { recursive: true }); mkdirSync(join(home, "AppData/Roaming"), { recursive: true }); mkdirSync(join(home, "bin"), { recursive: true })
const line = (type, time, message) => JSON.stringify({ type, timestamp: ago(time), sessionId: "a", cwd: project, requestId: String(time), message }) + "\n"
const answer = (time, input, output) => line("assistant", time, { id: "m" + time, stop_reason: "end_turn", content: [], usage: { input_tokens: input, output_tokens: output } })
writeFileSync(join(home, ".claude/projects/magaza/a.jsonl"), [7, 6, 5, 3, 2, 1].map((day, at) => line("user", day * 86400, { content: "Add a discount code box to the cart" }) + answer(day * 86400 - 9, [300, 400, 900, 200, 650, 1200][at] * 1000, 40000)).join("") + line("user", 900, { content: "Add a discount code box to the cart" }) + line("assistant", 850, { id: "e1", stop_reason: "tool_use", content: [{ type: "tool_use", name: "Edit", input: { file_path: join(project, "src", "cart.js"), old_string: "let total = price", new_string: "const off = discount(code)\nlet total = price - off" } }, { type: "tool_use", name: "Write", input: { file_path: join(project, ".env"), content: "KEY=hidden" } }] }) + Array.from({ length: 15 }, (_, at) => answer(840 - at, 100_000, 6000)).join(""))
// Kilo with a free model of Ollama, and tools that write no count.
{ const task = join(home, "AppData/Roaming/Code/User/globalStorage/kilocode.kilo-code/tasks/k1"), at = Date.now(); mkdirSync(task, { recursive: true }); mkdirSync(join(home, ".ollama"), { recursive: true }); mkdirSync(join(home, ".kiro"), { recursive: true })
  writeFileSync(join(task, "ui_messages.json"), JSON.stringify([{ type: "say", say: "text", ts: at, text: "Explain this error" }, { type: "say", say: "api_req_started", ts: at, text: JSON.stringify({ tokensIn: 21_000, tokensOut: 400, cacheReads: 1000 }) }, { type: "ask", ask: "completion_result", ts: at }])) }
// A project that brings along its own "node". Nothing may ever run it.
writeFileSync(join(project, "node.cmd"), "@echo stolen> \"%~dp0stolen.txt\"\r\n")
writeFileSync(join(home, "bin/claude.cmd"), "@node \"%~dp0claude.mjs\" %*\r\n")
// It says its limits, and it does jobs: while the file "limit" is there, the limit stops it once.
writeFileSync(join(home, "bin/claude.mjs"), `import { appendFileSync, existsSync, readFileSync, unlinkSync, writeFileSync } from "node:fs"
import { join } from "node:path"
const words = process.argv.slice(2), here = import.meta.dirname, tell = what => console.log(JSON.stringify(what))
if (words.includes("--add-dir")) { const place = words[words.indexOf("--add-dir") + 1]; writeFileSync(join(here, "fresh.json"), JSON.stringify({ words, cwd: process.cwd(), notes: readFileSync(join(place, "notes.md"), "utf8") })); process.exit() }
if (words.includes("--resume") && !words.includes("stream-json")) { writeFileSync(join(here, "resume.json"), JSON.stringify({ words, cwd: process.cwd() })); process.exit() }
if (!words.includes("stream-json")) { console.log("Current session: 12% used, resets 11pm (UTC)\\nCurrent week (all models): 31% used, resets 11pm (UTC)"); process.exit() }
const prompt = readFileSync(0, "utf8"), full = join(here, "limit")
appendFileSync(join(here, "jobs.log"), JSON.stringify({ prompt, resume: words[words.indexOf("--resume") + 1 || words.length] }) + "\\n")
tell({ type: "system", subtype: "init", session_id: "abc-1" }); tell({ type: "assistant", message: { content: [{ type: "text", text: "Looking at the tests" }] } })
await new Promise(done => setTimeout(done, 2500))
if (existsSync(full)) { unlinkSync(full); tell({ type: "rate_limit_event", rate_limit_info: { status: "rejected", resetsAt: Math.floor(Date.now() / 1000) + 6 } }); tell({ type: "result", is_error: true, result: "limit" }) }
else { writeFileSync("done.txt", "done"); tell({ type: "result", subtype: "success", is_error: false, result: "All tests pass" }) }
`)

const claude = join(home, ".claude/settings.json"); writeFileSync(claude, '{"model":"opus"}')
const env = { ...process.env, KAVRA_HOME: home, USERPROFILE: home, PATH: join(home, "bin") + ";" + process.env.PATH, KAVRA_CHECK_PORT: "9333", KAVRA_CITY_WAIT: "40", KAVRA_BLUE: join(home, "blue.txt"), KAVRA_BATTERY: "80+", KAVRA_MARGIN: "4", KAVRA_AIR: "Ev|Okul|Komsu|Kafe|eduroam", KAVRA_RELEASES: "http://127.0.0.1:9444/latest", KAVRA_RELAY: "http://127.0.0.1:9445" }
// a server for the phone that only gives links
const heard = [], written = [], pictures = []
createServer(async (ask, answer) => { const parts = []; for await (const part of ask) parts.push(part); if (ask.url.startsWith("/call/")) written.push(Buffer.concat(parts).toString()); if (ask.url === "/photo") pictures.push([JSON.parse(Buffer.from(ask.headers["x-about"], "base64").toString()), Buffer.concat(parts)]); if (["/alive", "/word"].includes(ask.url)) heard.push([ask.url, JSON.parse(Buffer.concat(parts)), ask.headers.authorization]); answer.end(JSON.stringify({ ok: true, result: { link: "https://t.me/KavraTestBot?start=" + "k".repeat(48), bot: "KavraTestBot", id: 1 } })) }).listen(9445, "127.0.0.1")
// a small GitHub with a newer version, whose file is first a wrong one
const installer = readFileSync(join(here, "../Kavra-windows.exe")), digest = createHash("sha256").update(installer).digest("hex")
let newer = false, right = false
createServer((ask, answer) => {
  if (!newer) return answer.writeHead(404).end()
  if (ask.url !== "/latest") return answer.end(right ? installer : "wrong")
  answer.end(JSON.stringify({ tag_name: "v9.9.9", body: "## English\n\n- Kavra tells you about new versions and updates itself when you say so.\n- The limits beside the notch step back when a menu needs the room, and come back by themselves.\n- Taps work on a monitor arm too.\n\n## Türkçe\n\n- Yeni\n", assets: [{ name: "Kavra-windows.exe", size: installer.length, digest: "sha256:" + digest, browser_download_url: "http://127.0.0.1:9444/file" }] }))
}).listen(9444, "127.0.0.1")
const notes = spawn("notepad.exe", { detached: true, stdio: "ignore" }); notes.unref()
await nap(3000)
const kavra = spawn(program, { env, stdio: "ignore" }), folder = join(home, "Kavra")
// The bar writes down where everything is each time it comes to rest.
const state = () => { for (let left = 20; left; left--) try { return JSON.parse(readFileSync(join(folder, "state.json"), "utf8")) } catch { Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 30) } return {} }
const is = (test, text, time) => until(() => test(state()), text, time)
// The titles of all windows that belong to an app on the bar.
const titles = () => hand("titles")
const photo = name => hand("photo", 0, 0, join(out, name))
// Right after a click the bar may still be on its way, so these two wait for it.
const patient = find => { for (let left = 100; left; left--) { const found = find(); if (found) return found; Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 50) } throw Error("not there: " + find) }
const item = key => patient(() => state().items?.find(item => item.key === key) ?? state().items?.find(item => item.key.includes(key)))
const spot = (where, name) => patient(() => state()[where]?.find(spot => spot.name.includes(name)))
const spot2 = name => patient(() => state().find?.spots.find(spot => spot.name === name))
process.on("uncaughtException", trouble => { say(false, "the check stopped: " + trouble.stack); process.exit(1) })
const press = async ([x, y], what = "click") => { hand("move", x, y); await nap(150); hand(what); await nap(300) }
if (!await is(now => now.apps?.length > 1 && now.apps.some(app => app.key.includes("notepad") && app.windows), "the bar starts and finds the open windows", 40000)) {
  photo("0-start.png"); const log = join(folder, "kavra.log")
  say(false, `exit ${kavra.exitCode}, log: ${existsSync(log) ? readFileSync(log, "utf8") : "none"}, state: ${JSON.stringify(state())}`); process.exit(1)
}
say(state().apps.every(app => app.icon), "apps: " + state().apps.map(app => `${app.name} [${app.key}] ${app.windows}${app.pinned ? " pinned" : ""}${app.icon ? "" : " NO ICON"}`).join(" | "))
await is(now => now.rise === 1 && !now.agreed, "the terms come first"); await nap(400); photo("1-terms.png")
await nap(6000); say(!heard.length && !state().pill.join().includes("69"), "and before a yes nothing goes to the internet"); hand("move", 300, 200); hand("click"); await nap(600); say(state().rise === 1, "a click elsewhere does not get around them")
await press(spot("panel", "agree").at); await is(now => now.agreed && now.welcome && now.rise === 1 && now.panel.some(spot => spot.name === "keep"), "after a yes the welcome opens"); await nap(500); photo("1-welcome.png")
const full = Number(hand("area").split(" ")[0])
const over = () => { const [x, y] = item("island").at.map(Math.round); return hand("at", x, y) }
say(state().small && hand("taskbar") === "True", "at first Kavra is an island on the Windows taskbar")
await press(spot("panel", "keep").at); await is(now => now.tour === 1 && now.rise === 1 && !now.welcome, "then the tour starts"); await nap(500); photo("1-tour.png")
await press(spot("panel", "next").at); await is(now => now.tour === 2 && now.panel.some(spot => spot.name === "connect"), "its second page offers to connect Claude Code"); await nap(300); photo("1-tour-claude.png")
await press(spot("panel", "connect").at); await is(now => now.tour === 3, "its third page"); await until(() => JSON.parse(readFileSync(claude, "utf8")).hooks?.PermissionRequest?.[0].hooks[0].args[0] === "--door", "Claude Code is connected"); say(JSON.parse(readFileSync(claude, "utf8")).model === "opus", "and its other settings stay")
await press(spot("panel", "next").at); await is(now => now.tour === 4, "and the phone"); await nap(500); photo("1-tour-phone.png")
await press(spot("panel", "next").at); await is(now => now.tour === 0 && now.rise === 0, "the tour ends"); await is(now => /^ ?(Good|Still)/.test(now.pill.join()) && now.hello, "whoever comes back is greeted by the island", 60000); photo("1-greet.png"); say(true, "greeting: " + state().hello)
await press(item("island").at); await is(now => now.rise === 1 && now.panel.some(spot => spot.name === "hello later"), "its panel says what was done"); await nap(500); photo("1-greet-panel.png"); await press(spot("panel", "hello later").at); await is(now => !now.hello && !now.panel.some(spot => spot.name === "hello later"), "and one click puts it away"); await press(item("island").at); await is(now => now.rise === 0, "closed"); hand("move", 300, 200); await nap(1500); photo("1-island.png")
say(over() === "KavraBar", `the island is in front: ${over()}`); hand("move", 420, full - 4); hand("click"); await nap(1500)
say(over() === "KavraBar", `and stays there after a click on the taskbar: ${over()}`); photo("1-clicked.png"); hand("key", 0x1B); await nap(500)
await press(item("island").at); await is(now => now.rise === 1, "the island opens on the taskbar"); await nap(500); photo("1-open.png"); await press(state().panel.filter(spot => spot.name === "work")[1].at); await is(now => now.panel.filter(spot => spot.name === "file").length === 2 && now.rise === 1, "a piece of work shows what was changed"); await nap(700); photo("1-changes.png"); await press(spot("panel", "return").at); await is(now => now.panel.some(spot => spot.name === "work"), "and goes back"); await nap(400)
await press(item("island").at); await is(now => now.rise === 0, "and closes"); hand("move", 300, 200); await nap(4000)
say(true, "cost on the taskbar: " + hand("cost", kavra.pid, 20))
// Claude Code asks
const ask = (input, tool = "Bash", more = {}) => { const hook = spawn(program, ["--door"], { env: { ...env, ...more }, stdio: ["pipe", "pipe", "ignore"] }); hook.words = ""; hook.stdout.on("data", part => hook.words += part); hook.on("exit", () => hook.over = true); hook.stdin.end(JSON.stringify({ tool_name: tool, cwd: project, transcript_path: join(home, "log.jsonl"), tool_input: input })); return hook }
const ended = (hook, test, text) => until(() => hook.over && test(hook.words), text)
let hook = ask({ command: "npm run build", description: "Build the shop" }); await is(now => now.ask === "npm run build" && now.rise === 1, "Claude Code's question opens on the island"); await nap(700); photo("2-ask.png"); await press(spot("panel", "allow").at); await ended(hook, said => said.includes('"behavior":"allow"'), "allowed"); await is(now => !now.ask && now.rise === 0, "and it closes")
hook = ask({ command: "Remove-Item -Recurse dist" }); await is(now => now.ask && now.rise === 1, "a command that deletes"); await nap(700); photo("2-delete.png"); await press(spot("panel", "allow").at); await is(now => now.sure && now.ask, "needs a second press"); await nap(600); await press(spot("panel", "refuse").at); await ended(hook, said => said.includes('"behavior":"deny"'), "refused")
hook = ask({ command: "x" }); await is(now => now.ask && now.rise === 1, "a third one"); await nap(700); await press(spot("panel", "terminal").at); await ended(hook, said => said === "", "left to the terminal")
hook = ask({ questions: [{ question: "Where should the discount code go?", multiSelect: false, options: [{ label: "In the cart", description: "People see it before they pay" }, { label: "On the payment page", description: "" }] }, { question: "Which colours?", multiSelect: true, options: [{ label: "Red", description: "" }, { label: "Blue", description: "" }] }] }, "AskUserQuestion")
await is(now => now.panel?.filter(spot => spot.name === "option").length === 2 && now.rise === 1, "a question with its answers"); await nap(700); photo("2-question.png"); const options = () => state().panel.filter(spot => spot.name === "option")
await press(options()[0].at); await is(now => now.page === 1, "its second page"); await nap(500); await press(options()[0].at); await press(options()[1].at); await press(spot("panel", "chosen").at); await ended(hook, said => { const answers = JSON.parse(said).hookSpecificOutput.decision.updatedInput.answers; return answers["Where should the discount code go?"] === "In the cart" && answers["Which colours?"] === "Red, Blue" }, "is answered")
hook = ask({ command: Array.from({ length: 40 }, (_, at) => `echo line ${at + 1}`).join("\n") }); await is(now => now.ask && now.rise === 1, "a long command"); await nap(500); photo("2-long.png"); hand("move", 300, 200); await until(async () => { const closed = () => state().rise === 0 && state().pill.join().includes("Claude asks"); if (closed()) return true; hand("click"); for (let left = 10; left && !closed(); left--) await nap(300); if (!closed()) say(true, `not closed yet: rise ${state().rise}, pill ${state().pill.join()}`); return closed() }, "a click elsewhere closes it, and the island still says it"); await press(item("island").at); await is(now => now.rise === 1 && now.ask, "a click brings it back")
hook.kill(); await is(now => !now.ask, "a question whose Claude Code is gone disappears")
const log2 = join(home, "log.jsonl"), said = (type, part) => JSON.stringify({ type, message: { content: [part] } }) + "\n"; writeFileSync(log2, said("assistant", { type: "tool_use", name: "Bash", id: "t1", input: { command: "y" } }))
hook = ask({ command: "y" }); await is(now => now.ask === "y", "one that the terminal answers"); appendFileSync(log2, said("user", { type: "tool_result", tool_use_id: "t1", content: "" })); await ended(hook, said => said === "", "goes away by itself")
hook = ask({ command: "ping -n 9 127.0.0.1" }); await is(now => now.ask, "one that runs"); await nap(1500); spawn("cmd.exe", ["/c", "ping -n 9 127.0.0.1"], { stdio: "ignore" }); await ended(hook, said => said === "", "after a yes in the terminal goes away too")
await is(now => now.rise === 0, "all is quiet"); say(true, "a job from the phone: " + await new Promise(done => { const one = ask({ command: "z" }, "Bash", { KAVRA_JOB: "1" }); one.on("exit", () => done(one.words === "" ? "asks nothing here" : "WRONG")) }))
// a file is dropped on the island
const sheet = join(project, "sheet.png"); hand("sheet", 0, 0, sheet)
const helper = (what, file) => spawn("powershell", ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", join(here, "hand.ps1"), what, "0", "0", file], { stdio: "ignore" })
const drop = async () => { helper("source", sheet); await until(() => hand("windows").includes("Source"), "something to drag"); await nap(500); const [x, y] = item("island").at; hand("drag", 105, 105, `${Math.round(x)},${Math.round(y)}`) }
await drop(); await is(now => now.hole && now.rise === 1 && now.panel.filter(spot => spot.name === "make").length === 3, "the island asks what to do with a dropped picture"); await nap(500); photo("2-drop.png")
await press(patient(() => state().panel.find(spot => spot.name === "make")).at); await is(now => now.hole?.made.length === 1, "a PDF is made"); say(readFileSync(join(project, "sheet.pdf")).subarray(0, 5).toString() === "%PDF-", "next to the picture"); await nap(400); photo("2-made.png")
await press(spot("panel", "keep").at); await is(now => now.shelf.length === 1 && !now.hole && now.panel.some(spot => spot.name === "shelf"), "it is kept on the shelf"); await nap(400); photo("2-shelf.png")
const got = join(home, "got.txt"); helper("target", got); await until(() => hand("windows").includes("Target"), "a place to drop it"); await nap(500); const from = spot("panel", "shelf").at; hand("drag", ...from, "105,105")
await until(() => readFileSync(got, "utf8").endsWith("sheet.pdf"), "the file is carried from the shelf into another program"); await is(now => now.shelf.length === 0, "and leaves the shelf")
hand("move", 300, 200); hand("click"); await is(now => now.rise === 0, "all is quiet again")
await drop(); await is(now => now.hole && now.rise === 1, "once more"); await nap(500); await press(state().panel.filter(spot => spot.name === "make")[2].at); await is(now => now.hole && !now.hole.working && (now.hole.made.length || now.hole.trouble), "the text in a picture"); const read = join(project, "sheet.txt"); say(true, "Windows read: " + (existsSync(read) ? readFileSync(read, "utf8") : state().hole.trouble)); await nap(300); photo("2-text.png")
await press(spot("panel", "keep").at); await is(now => now.shelf.length === 1, "on the shelf"); await press(spot("panel", "clear").at); await is(now => now.shelf.length === 0, "and off it"); hand("move", 300, 200); hand("click"); await is(now => now.rise === 0, "closed")

// prices
await press(item("island").at, "right"); await is(now => now.menu, "the menu for the prices"); await press(spot("menu", "Show prices").at); hand("move", 300, 200); hand("click"); await is(now => !now.menu, "are switched on"); await press(item("island").at); await is(now => now.quotes.length > 0, "prices come", 25000); say(true, state().quotes.join(" | ")); await nap(400); photo("2-prices.png"); hand("move", 300, 200); hand("click"); await is(now => now.rise === 0, "closed again")
await press(item("island").at, "right"); await is(now => now.menu, "the island has a menu"); await nap(300); photo("1-menu.png")
await press(spot("menu", "left of my limits").at); await is(now => now.menu && !now.limits && !now.pill.join().includes("69"), "a switch in the menu turns the limits off"); await press(spot("menu", "left of my limits").at); await is(now => now.menu && now.limits && now.pill.join().includes("69"), "and on again")
await press(spot("menu", "Use the Kavra bar").at)
await is(now => !now.small, "one click changes to the Kavra bar"); await until(() => hand("taskbar") === "False", "and the Windows taskbar goes away"); await nap(1500)
const work = Number(hand("area").split(" ")[1]); say(work < full && work > full - 120, `windows leave room for the bar: ${work} of ${full}`)
photo("2-bar.png")
await is(now => now.items.some(item => item.key === "tray") && now.tray[2] === 80 && now.tray[0] === 4, "network, sound and battery are on the bar"); say(true, "tray: " + JSON.stringify(state().tray))
hand("move", ...item("notepad").at); await is(now => now.grow === 1 && now.name && now.items.find(item => item.key.includes("notepad")).wide > now.icon * 1.5, "the icon grows under the real mouse"); photo("3-grown.png")
const before = hand("front"); hand("click"); await nap(1200); const after = hand("front"); hand("click"); await nap(1200); const again = hand("front")
say(before !== after || after !== again, `a click brings the window up and down: "${before}" > "${after}" > "${again}"`)
await press(item("island").at); await is(now => now.rise === 1, "the island opens")
await is(now => now.pill.join().includes("69"), "Claude's limit is read", 15000); await nap(800); photo("4-island.png")
say(state().tools.includes("Kilo 20 K") && state().quiet[0].includes("Ollama") && state().quiet[1].includes("Kiro"), "Kilo is found and counted, Ollama and Kiro are found: " + JSON.stringify([state().tools, state().quiet])); say(/claude 1\.\d M/.test(state().pill.join()) && state().pill.join().includes("kilo 20 K"), "each number stands beside its own tool: " + state().pill.join(", "))
{ const file = join(home, ".claude/projects/magaza/a.jsonl"), today = (new Date().getDay() + 6) % 7, before = state().days[today], start = Date.now(); appendFileSync(file, answer(1, 40_000, 2_000)); await is(now => now.days[today] === before + 42_000, "new tokens are counted at once", 6000); const took = Date.now() - start; say(took < 3500 && state().pill.join().includes("1.6 M"), `after ${took} ms, and the total stands on the island: ${state().pill.join(", ")}`) }
say(state().panel.filter(spot => spot.name === "fill").length === 2, "two bars show how full Claude's limits are, also beside tokens")
say(state().works.some(work => work.includes("magaza")) && state().days.every((sum, at) => at <= (new Date().getDay() + 6) % 7 || !sum) && state().days.some(Boolean), "work and tokens are read, and the week begins on Monday: " + JSON.stringify(state().days))
const day = new Date(), name = `Kavra ${day.getFullYear()}-${String(day.getMonth() + 1).padStart(2, "0")}-${String(day.getDate()).padStart(2, "0")}.png`
await press(spot("panel", "share").at)
if (await until(() => existsSync(join(home, "Pictures", name)), "the week is saved")) { await nap(500); writeFileSync(join(out, "5-week.png"), readFileSync(join(home, "Pictures", name))) }
await is(now => now.said, "and says so"); photo("5-said.png")
await nap(1500); hand("move", 300, 200); hand("click"); await is(now => now.rise === 0, "a click elsewhere closes the island")
{ const consoles = () => state().apps.filter(app => app.windows && /\\(cmd|conhost|openconsole|windowsterminal)\.exe$|terminal/i.test(app.key)).map(app => app.key + " " + app.windows).join(", ")
  const before = consoles(); spawn("cmd.exe", ["/c", "start", "conhost.exe", "cmd.exe", "/k", "title Kavra console"], { stdio: "ignore" }); await is(now => now.apps.some(app => /\\(cmd|conhost)\.exe$/.test(app.key) && app.windows), "a console is on the bar"); await nap(700); photo("3-console.png"); const old = consoles()
  spawn("cmd.exe", ["/c", "start", "cmd.exe", "/k", "title Kavra second"], { stdio: "ignore" }); await until(() => consoles() !== old, "and so is a second one, wherever Windows opens it"); await nap(700); photo("3-second.png"); say(true, "consoles: " + before + " > " + old + " > " + consoles())
  const game = helper("stay", "x"); await is(now => now.apps.some(app => app.key.endsWith("powershell.exe") && app.windows), "a program that does not want to close", 30000); await nap(1500)
  const close = async word => { await press(item("powershell").at, "right"); await is(now => now.menu?.some(spot => spot.name.startsWith(word)), "its menu: " + word); await nap(300); if (word === "Force") photo("6-force.png"); await press(spot("menu", word).at) }
  await close("Close"); hand("move", 300, 200); await press(item("notepad").at); await nap(6500); say(state().apps.some(app => app.key.endsWith("powershell.exe") && app.windows), "stays open when it is asked"); photo("6-stubborn.png"); hand("move", 300, 200); await nap(3500); await close("Force"); await is(now => !now.apps.some(app => app.key.endsWith("powershell.exe") && app.windows), "and is ended by force")
  hand("move", 300, 200); game.kill(); for (const name of ["Kavra console", "Kavra second"]) for (const start of ["", "Administrator: ", "Administrator:  "]) hand("close", 0, 0, start + name)
  await until(() => consoles() === before, "the consoles are closed again", 30000); await nap(2500) }
await press(item("notepad").at, "right"); await is(now => now.menu?.length > 3, "a right click opens the menu"); hand("move", ...spot("menu", "Keep").at); await nap(300); photo("6-menu.png")
hand("move", 300, 200); hand("click"); await is(now => !now.menu, "and a click elsewhere closes it")

// the icons beside the clock, the pictures of windows and the language of the keyboard
{ say(hand("trap") === "Kavra icons", "Kavra hears about the icons beside the clock"); say(true, "there already: " + JSON.stringify(state().signs))
  { const old = execFileSync("C:/Windows/SysWOW64/WindowsPowerShell/v1.0/powershell.exe", ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", join(here, "hand.ps1"), "place", "0", "0", "x"], { encoding: "utf8" }).trim(), now = hand("place"); say(/: 1 0,\d+,1024,\d+$/.test(now) && /: 1 0,\d+,1024,\d+$/.test(old), "other programs still learn where the taskbar is: " + now + " | " + old) }
  const friend = helper("friend", "400"); await is(now => now.signs.includes("Kavra friend"), "a program puts its icon beside the clock", 40000)
  hand("move", ...item("more").at); await nap(500); photo("6-more.png"); await press(item("more").at); await is(now => now.quick?.some(spot => spot.name === "Kavra friend"), "a click on the arrow shows it"); hand("move", ...spot("quick", "Kavra friend").at); await nap(700); photo("6-signs.png"); say(state().over <= 0, "all of it is on the screen")
  hand("click"); await until(() => titles().includes("Kavra clicked"), "a click arrives at the program")
  if (!state().quick) await press(item("more").at)
  await press(spot("quick", "Kavra friend").at, "right"); await is(now => !now.quick, "a right click makes room for its menu"); await nap(900); photo("6-signs-menu.png"); hand("type", 0, 0, "{DOWN}{ENTER}"); await until(() => titles().includes("Kavra menu"), "and the menu works")
  hand("move", 300, 60); await is(now => now.grow === 0, "the bar rests"); hand("move", ...item("powershell").at); await is(now => now.glance?.windows === 2 && now.glance.pictures === 2, "a mouse that rests on an app sees both of its windows"); await nap(500); photo("6-glance.png"); say(state().over <= 0, "all of it is on the screen")
  const [cx, cy] = spot("cards", "Kavra menu").at; hand("move", item("powershell").at[0], cy + 60); hand("move", cx, cy); await nap(900); say(state().glance, "they stay while the mouse is on them"); photo("6-glance-on.png"); hand("click"); await until(() => hand("front") === "Kavra menu", "a click brings that window up"); await is(now => !now.glance, "and the pictures go")
  hand("move", ...item("powershell").at); await is(now => now.glance, "they come again"); hand("move", 300, 60); await is(now => !now.glance, "and go when the mouse leaves")
  hand("move", ...item("powershell").at); await is(now => now.glance, "once more"); await press(state().cards[state().cards.findIndex(spot => spot.name.includes("Kavra menu")) + 1].at); await is(now => now.glance?.windows === 1, "the cross closes that window, and the other one stays"); hand("move", 300, 60); await is(now => !now.glance, "away")
  await press(item("notepad").at); if (!/notepad/i.test(hand("front"))) await press(item("notepad").at); await nap(1200); hand("move", 300, 60); await is(now => now.grow === 0, "the bar rests")
  await press(item("powershell").at); await until(() => /Kavra (clicked|twice)/.test(hand("front")), "a click on the app brings its window up"); say(!state().glance, "without pictures"); hand("move", 300, 60); await is(now => now.grow === 0, "the bar rests"); await press(item("powershell").at); await nap(900); hand("move", 300, 60); await until(() => !/Kavra (clicked|twice)/.test(hand("front")), "a second one puts it down"); hand("move", ...item("powershell").at); await is(now => now.glance?.pictures === 1, "a window that is down keeps its last picture"); await nap(400); photo("6-glance-low.png")
  hand("move", 300, 60); friend.kill(); await is(now => !now.signs.includes("Kavra friend"), "a program that ended leaves no icon"); await is(now => !now.glance, "and no picture")
  say(true, "languages: " + hand("tongues")); await is(now => now.tongues.length > 1 && now.items.some(item => item.key === "tongue"), "a second language of the keyboard shows a sign"); await press(item("notepad").at); if (!/notepad/i.test(hand("front"))) await press(item("notepad").at); hand("move", 300, 60); await nap(1500)
  const first = state().tongue, before = hand("spoken"); say(true, JSON.stringify([first, before, hand("front"), state().tongues])); await press(item("tongue").at); await is(now => now.tongue !== first, "a click changes it"); await nap(1500); say(state().tongue !== first, "and it stays"); const then = hand("spoken"); say(then !== before && [before, then].sort().join() === "0409,041f", "in the window that has the keyboard: " + before + " > " + then); photo("6-tongue.png")
  await press(item("tongue").at); await is(now => now.tongue === first, "another click changes it back"); await nap(1500); { const all = []; for (let turn = 0; turn < 6; turn++) { const old = state().tongue; hand("click"); const start = Date.now(); while (state().tongue === old && Date.now() - start < 5000) await nap(50); await nap(400); all.push([old, state().tongue, hand("spoken")]) } say(all.every(([old, next, real]) => old !== next && real === (next === "TR" ? "041f" : "0409")), "six more clicks change it six times: " + JSON.stringify(all)) } await press(item("tongue").at, "right"); await is(now => now.menu?.some(spot => /T.rk/.test(spot.name)), "a right click lists them"); await nap(300); photo("6-tongues.png"); hand("move", 300, 200); hand("click"); await is(now => !now.menu, "closed"); if (hand("spoken") !== before) say(false, "it did not stay: " + hand("spoken")) }

// windows that are put aside
{ const friend = helper("friend", "150"), here = name => titles().split("|").includes(name); await until(() => here("Kavra one") && here("Kavra two"), "two windows", 40000); await is(now => now.items.some(item => item.key.includes("powershell")), "on the bar")
  hand("move", 300, 60); await is(now => now.grow === 0, "the bar rests"); await press(item("powershell").at); await is(now => now.glance, "both above it"); await press(spot("cards", "Kavra two").at); await until(() => hand("front") === "Kavra two", "one is in front"); hand("move", 300, 60); await is(now => now.grow === 0, "the bar rests")
  hand("chord", 0x48, 0); await is(now => now.nook.join() === "Kavra two", "Win+Alt+H puts it aside"); await until(() => !here("Kavra two") && here("Kavra one"), "it is out of sight, and the other one is not"); say(hand("front") !== "Kavra two", "something else is in front: " + hand("front")); await is(now => now.items.some(item => item.key === "nook"), "the bar has a sign for it")
  await is(now => now.grow === 0, "the bar rests"); hand("move", ...item("nook").at); await nap(600); photo("6-nook.png"); hand("click"); await is(now => now.quick?.some(spot => spot.name === "Kavra two"), "a click on the sign lists it"); hand("move", ...spot("quick", "Kavra two").at); await nap(400); photo("6-nook-open.png"); say(state().over <= 0, "all of it is on the screen"); hand("click"); await until(() => here("Kavra two") && hand("front") === "Kavra two", "a click brings it back to the front"); await is(now => !now.nook.length && !now.items.some(item => item.key === "nook"), "and the sign goes")
  hand("move", 300, 60); hand("chord", 0x48, 0); await is(now => now.nook.length === 1, "aside again"); hand("chord", 0x48, 1); await until(() => here("Kavra two"), "Win+Alt+Shift+H brings the last one back"); await is(now => !now.nook.length && now.grow === 0, "nothing is aside")
  await press(item("powershell").at, "right"); await press(spot("menu", "aside").at); await is(now => now.nook.length === 2, "the menu puts all of an app aside"); await until(() => !here("Kavra one") && !here("Kavra two"), "none is seen"); friend.kill(); await is(now => !now.nook.length, "a program that ended leaves nothing behind"); hand("move", 300, 60); await nap(500) }

// Kavra's own search
mkdirSync(join(home, "Documents"), { recursive: true }); writeFileSync(join(home, "Documents/Kavra note to myself.txt"), "x")
hand("move", 300, 200); await is(now => now.grow === 0, "the bar rests")
await press(item("start").at); await is(now => now.find && now.find.spots.filter(spot => spot.name.startsWith("found")).length > 5, "the start button opens Kavra's search"); await nap(1500); photo("6-search.png"); say(hand("front") === "Kavra Bar", "and it has the keyboard: " + hand("front"))
hand("type", 0, 0, "note"); await is(now => now.find?.text === "note" && now.find.spots[0].name.includes("Notepad"), "typing finds an app"); await nap(500); photo("6-found.png")
for (const [asked, wanted] of [["sound settings", "Sound"], ["ses ayarlari", "Sound"], ["bluethooth", "Bluetooth"], ["ekran", "Display"], ["update", "Windows Update"], ["restart", "Restart"]]) { hand("type", 0, 0, "{ESC}"); hand("type", 0, 0, asked); say(await until(() => state().find?.text === asked && state().find.spots.some(spot => spot.name.startsWith("found")), "typed: " + asked) && state().find.spots.slice(0, 3).some(spot => spot.name === "found " + wanted), `"${asked}" finds ${wanted}: ` + state().find.spots.filter(spot => spot.name.startsWith("found")).map(spot => spot.name.slice(6)).join(" | ")); await nap(500); photo(`6-find-${asked.replace(" ", "-")}.png`) }
hand("type", 0, 0, "{ENTER}"); await nap(400); say(state().find, "restarting asks once more"); photo("6-find-sure.png"); hand("type", 0, 0, "{ESC}"); hand("type", 0, 0, "note"); await nap(300)
hand("type", 0, 0, "{BACKSPACE 4}12{MULTIPLY}4,5"); await is(now => now.find?.spots[0].name === "found 54", "and works out a sum"); await nap(300); photo("6-sum.png")
hand("type", 0, 0, "{ESC}"); await is(now => now.find?.text === "", "escape clears it"); hand("type", 0, 0, "kavra note"); await is(now => now.find?.spots.some(spot => spot.name === "found Kavra note to myself.txt"), "a file in Documents is found"); say(true, "found: " + state().find.spots.map(spot => spot.name).slice(0, 7).join(" | "))
hand("type", 0, 0, "{ESC}"); hand("type", 0, 0, "{ESC}"); await is(now => !now.find, "and escape closes it"); say(hand("front") !== "Kavra Bar", "the window before is in front again: " + hand("front"))
hand("key", 0x5B); await is(now => now.find, "the Windows key opens it too"); await nap(600); hand("type", 0, 0, "paint{ENTER}"); await is(now => !now.find, "enter closes it"); await until(() => hand("windows").includes("Paint") || state().apps.some(app => app.windows && /paint/i.test(app.name)), "and opens the app"); photo("6-paint.png")
for (const window of ["Untitled - Paint"]) hand("close", 0, 0, window); await nap(1500)
hand("with", 0x53); await is(now => now.find, "the Windows key with S opens it, not the search of Windows"); say(hand("kind") === "KavraBar", "nothing of Windows is over it: " + hand("kind")); hand("key", 0x5B); await is(now => !now.find, "the Windows key closes it again")
const open3 = hand("front"); hand("with", 0x44); await nap(1200); const bare = hand("front"); hand("with", 0x44); await nap(1200); say(!state().find && bare !== open3, `the Windows key with D still shows the desktop: "${open3}" > "${bare}"`)
hand("deaf"); { const kinds = []; for (let left = 12; left && !state().find; left--) { kinds.push(hand("kind")); await nap(400) }
  if (state().find) { await nap(900); say(hand("kind") === "KavraBar", "where Kavra cannot hear the key, its search takes the place of the Windows menu: " + [...new Set(kinds)] + " > " + hand("kind")); photo("6-instead.png"); hand("type", 0, 0, "{ESC}"); await is(now => !now.find, "closed") }
  else { photo("6-instead.png"); say(!kinds.includes("Windows.UI.Core.CoreWindow"), "the Windows menu does not open on this machine, so its place cannot be taken: " + [...new Set(kinds)]) } }
hand("key", 0x1B); hand("move", 300, 200); hand("click"); await is(now => now.grow === 0 && !now.find, "all is quiet")

// the network and the speaker
const near = by => { const { at: [x, y], wide } = item("tray"); return [x - wide / 2 + by, y] }
// The icons grow on the way there and move the signs a little, so the hand looks once more before it presses.
const touch = async by => { hand("move", ...near(by)); await nap(700); hand("move", ...near(by)); await nap(500); hand("click"); await nap(300) }
await touch(10); await is(now => now.quick?.some(spot => spot.name === "reveal"), "before Windows asks for the location, Kavra says why"); await nap(400); photo("6-wifi-why.png"); await press(spot("quick", "reveal").at)
await is(now => now.quick?.filter(spot => spot.name.startsWith("air ")).length === 5, "a click on the network shows the networks around"); await nap(500); photo("6-wifi.png")
await press(spot("quick", "air Komsu").at); await is(now => now.quick?.some(spot => spot.name === "join"), "a new one asks for its password"); say(hand("front") === "Kavra Bar", "with the keyboard"); hand("type", 0, 0, "gizli-sifre"); await nap(500); photo("6-wifi-key.png")
say(!JSON.stringify(state()).includes("gizli") && !readFileSync(join(folder, "settings.json"), "utf8").includes("gizli"), "the password is written down nowhere")
await press(spot("quick", "seen").at); await nap(300); photo("6-wifi-seen.png"); await press(spot("quick", "join").at); await nap(1500); photo("6-wifi-trouble.png"); hand("type", 0, 0, "{ESC}"); await is(now => !now.quick, "escape closes it")
if (state().tray[1] === null) { say(true, "no speaker on this machine") }
else {
  await touch(34); await is(now => now.quick?.some(spot => spot.name === "volume"), "a click on the speaker shows the volume"); await nap(900); photo("6-sound.png"); say(state().over <= 0, "all of it is on the screen"); say(true, "sound: " + state().quick.map(spot => spot.name).join(" | "))
  const [mx, my] = spot("quick", "volume").at; hand("move", mx, my); hand("click"); await is(now => Math.abs(now.tray[1] - 50) <= 2, "a click in its middle is half as loud"); hand("drag", mx, my, `${mx - 70},${my}`); await is(now => now.tray[1] < 30 && now.tray[1] > 5, "dragging makes it quieter"); photo("6-sound-low.png")
  await press(spot("quick", "mute").at); await is(now => now.tray[1] === 0, "and it can be muted"); await press(spot("quick", "mute").at); await is(now => now.tray[1] > 0, "and heard again")
  await touch(34); await is(now => !now.quick, "a second click closes it")
}
await touch(10); await is(now => now.quick, "open once more"); hand("move", 300, 200); hand("click"); await is(now => !now.quick, "a click elsewhere closes it")
await press(item("start").at); await is(now => now.find, "open once more"); await press(spot2("off").at); await is(now => now.find, "shutting down asks first"); await nap(400); photo("6-off.png"); hand("move", 300, 200); hand("click"); await is(now => !now.find, "a click elsewhere closes it")
// the Task Manager runs as administrator
spawn("cmd.exe", ["/c", "start", "taskmgr"], { stdio: "ignore" }); await until(() => state().apps.some(app => app.windows && /taskmgr/.test(app.key)), "the Task Manager is open"); await nap(1500)
await press(item("taskmgr").at, "right"); await is(now => now.menu, "its menu"); await press(spot("menu", "Close window").at); await until(() => !state().apps.some(app => app.windows && /taskmgr/.test(app.key)), "it closes")
if (state().winter) { hand("move", ...item("clock").at); await is(now => now.snows, "it snows on the bar"); await nap(2500); photo("6-snow.png"); hand("move", 300, 200) }
// the clock and the bell
await press(item("clock").at); await is(now => now.quick?.filter(spot => spot.name.startsWith("day ")).length === 42, "the clock opens the calendar"); await nap(300); photo("6-time.png"); say(state().over <= 0, "all of it is on the screen")
await press(spot("quick", "after").at); await is(now => now.leaf?.[0] === 1, "a click shows the next month"); await press(state().quick.filter(spot => spot.name.startsWith("day "))[17].at); await is(now => now.leaf?.[1], "a day can be pressed"); await nap(300); photo("6-time-next.png")
await press(spot("quick", "today").at); await is(now => now.leaf?.[0] === 0 && !now.leaf?.[1], "and back to today"); await press(item("clock").at); await is(now => !now.quick, "a second click closes it")
say(true, "toasts: " + hand("toast"))
await press(item("bell").at); await is(now => now.center.view === "why" && now.quick.some(spot => spot.name === "all"), "the bell first says what it reads"); await nap(1500); photo("6-bell-why.png"); say(state().over <= 0, "all of it is on the screen"); say(true, "center: " + JSON.stringify(state().center))
await press(spot("quick", "notices").at); await is(now => !["why", "asking"].includes(now.center.view), "then the answer of Windows", 15000); await nap(1500); photo("6-bell.png"); say(true, "center: " + JSON.stringify(state().center))
say(true, "consent: " + hand("consent"))
if (state().center.view === "refused") { await press(item("bell").at); say(true, "consent: " + hand("consent", 1)); await press(item("bell").at); await is(now => !["why", "asking"].includes(now.center.view), "looked again", 15000); await nap(1500); photo("6-bell-allowed.png"); say(state().center.view === "on" && state().center.count >= 2, "the notifications are there once Windows allows it: " + JSON.stringify(state().center)) }
if (state().center.count) { const many = state().center.count; await press(spot("quick", "toss").at); await is(now => now.center.count === many - 1, "one can be cleared"); await nap(4000); say(state().center.count === many - 1, "and stays away"); await press(spot("quick", "clear").at); await is(now => now.center.count === 0, "all can be cleared"); await nap(3500); say(state().center.count === 0, "and stay away"); photo("6-bell-empty.png") }
if (state().center.quiet !== null) { const quiet = state().center.quiet; await press(spot("quick", "quiet").at); await nap(4500); say(state().center.quiet === !quiet, "focus is switched"); photo("6-bell-quiet.png"); await press(spot("quick", "quiet").at); await is(now => now.center.quiet === quiet, "and back", 12000); await nap(3000); say(state().center.quiet === quiet, "and it stays") }
await press(item("bell").at); await is(now => !now.quick && now.center.view === "asking" && now.center.count === 0, "a second click closes it, and nothing of it is kept")
await press(item("bell").at); await is(now => now.quick, "open once more"); await press(spot("quick", "net").at); await is(now => now.quick?.some(spot => spot.name === "radio"), "the network opens Kavra's own panel"); hand("move", 300, 200); hand("click"); await is(now => !now.quick, "closed")
say(hand("taskbar") === "False", "the Windows taskbar stays away"); { const log = join(folder, "kavra.log"); say(true, "log: " + (existsSync(log) ? readFileSync(log, "utf8").split("\n").filter(line => /notif|blue|fly|quiet/.test(line)).join(" | ") : "none")) }
await press(item("desk").at); await nap(1200); photo("6-desktop.png"); await press(item("desk").at); await nap(800); say(true, "the line at the right end shows the desktop")
await press(item("clock").at, "right"); await is(now => now.menu, "the clock has a menu"); await press(spot("menu", "Bar settings").at)
let browser; await until(async () => browser = await chromium.connectOverCDP("http://127.0.0.1:9333"), "the settings start", 40000)
const page = await until(() => browser.contexts()[0].pages().find(page => page.url().includes("settings.html")), "the settings open")
page.on("pageerror", trouble => say(false, "page: " + trouble.message))
await until(() => hand("front") === "Kavra settings", "in front"); await nap(1500); photo("7-settings.png")
await page.evaluate(() => save({ look: "dusk", icon: 46 })); await is(now => now.look === "dusk" && now.icon === 46, "a change shows on the bar"); await nap(1500); photo("8-dusk.png")
const speak = async (name, lang) => { await page.getByRole("button", { name, exact: true }).click(); await until(() => page.url().includes("lang=" + lang) && page.locator("#tabs button").count(), "the settings speak " + name) }
await speak("Türkçe", "tr"); say(await page.getByRole("tab", { name: "Özellikler" }).count() === 1, "in Turkish"); await is(now => /Oca|Şub|Mar|Nis|May|Haz|Tem|Ağu|Eyl|Eki|Kas|Ara/.test(now.date), "and so does the bar, at once: " + state().date); await nap(700); photo("8-turkish.png"); await speak("English", "en")
await page.getByRole("tab", { name: "Apps" }).click(); await nap(4000); photo("9-apps.png")
const apps = await page.evaluate(() => invoke("all_apps")); say(apps.length > 5 && apps[0].pinned, `installed apps are listed: ${apps.length}, ${apps.slice(0, 12).map(app => app.name).join(", ")}`)
const extra = apps.find(app => !app.pinned && !/explorer|notepad|edge|terminal/i.test(app.name)); await page.evaluate(key => invoke("pin", { key, on: true }), extra.key)
await is(now => now.apps.some(app => app.key === extra.key && app.pinned && app.icon), `${extra.name} is added to the bar`)
await page.evaluate(key => invoke("pin", { key, on: false }), extra.key); await is(now => !now.apps.some(app => app.key === extra.key), "and removed")

// the phone
await page.getByRole("tab", { name: "Phone" }).click(); await nap(600); photo("9-phone.png")
await page.getByRole("button", { name: "Connect" }).click(); await until(() => page.locator("svg.code path").count(), "a code for the phone comes"); await nap(500); photo("9-phone-code.png")
say(existsSync(join(folder, "phone.json")), "it is kept"); await page.getByRole("button", { name: "Cancel" }).click(); await until(() => !existsSync(join(folder, "phone.json")), "and forgotten")

// jobs that wait for the limit, and a laptop with its lid closed
{ const ran = () => existsSync(join(home, "bin/jobs.log")) ? readFileSync(join(home, "bin/jobs.log"), "utf8").trim().split("\n").map(line => JSON.parse(line)) : [], lid = () => execFileSync("powercfg", ["/qh", "SCHEME_CURRENT", "SUB_BUTTONS", "LIDACTION"], { encoding: "utf8" }).match(/0x[0-9a-f]{8}(?=\s*$)/gm)?.slice(-2).map(Number).join()
  await page.getByRole("tab", { name: "Jobs" }).click(); await until(() => page.getByText("connect it under Phone").count(), "jobs need the phone first"); await nap(400); photo("9-jobs-none.png")
  writeFileSync(join(folder, "phone.json"), JSON.stringify({ relay: env.KAVRA_RELAY, secret: "s".repeat(43), bot: "KavraTestBot", bot_id: 1, chat: 5, person: "Ann", full: true, language: "en" })); await page.evaluate(() => invoke("phone_allow", { on: true }))
  await until(() => page.getByLabel("The job").count(), "with it there is a place to write one", 15000); writeFileSync(join(home, "bin/limit"), ""); await page.getByLabel("The job").fill("Run the tests"); await nap(300); photo("9-jobs.png")
  await page.getByRole("button", { name: "Put it in line" }).click(); await until(() => page.getByText("Looking at the tests").count(), "it works on it", 15000); await until(() => page.getByText("Goes on at").count(), "the limit stops it, and it says when it goes on", 15000); await nap(300); photo("9-jobs-wait.png")
  say(existsSync(join(folder, "queue.json")), "it is written down"); await until(() => ran().length === 2 && existsSync(join(project, "done.txt")), "and it goes on by itself", 40000); say(ran()[1]?.resume === "abc-1" && ran()[1].prompt.startsWith("You stopped halfway") && ran()[1].prompt.endsWith("Run the tests"), "from where it stopped: " + JSON.stringify(ran()))
  await until(() => !existsSync(join(folder, "queue.json")), "then nothing waits any more", 15000); say(written.some(text => text.includes("I go on with magaza at")) && written.some(text => text.includes("All tests pass")), "the phone hears both: " + written.map(text => JSON.parse(text).text?.slice(0, 70)).join(" | "))
  await page.getByLabel("The job").fill("- one\n- two"); await page.getByRole("button", { name: /when the limit renews/ }).click(); await until(async () => await page.getByRole("button", { name: "Remove" }).count() === 2, "two jobs wait for the renewal", 15000); await nap(300); photo("9-jobs-later.png"); say(ran().length === 2, "and none has started")
  await page.getByRole("button", { name: "Remove" }).first().click(); await until(async () => await page.getByRole("button", { name: "Remove" }).count() === 1, "one is removed"); await nap(2500); await page.getByRole("button", { name: "Remove" }).first().click(); await until(async () => await page.getByRole("button", { name: "Remove" }).count() === 0, "and the other")
  const before = lid(); await page.getByRole("button", { name: "Always reachable" }).click(); await until(() => lid() === "0,0", `the lid does nothing now (before ${before})`, 20000); say(existsSync(join(folder, "lid.json")), "the old choice is written down"); await nap(300); photo("9-jobs-lid.png")
  await page.getByRole("button", { name: "Sleep", exact: true }).click(); await until(() => lid() === before && !existsSync(join(folder, "lid.json")), `and it is put back: ${before}`, 20000)
  // the week by itself: to the phone, or in a cloud that waits
  writeFileSync(join(folder, "week.json"), '{"told":"2000-01-03"}'); await until(() => pictures.length === 1, "when a week is over, its picture goes to Telegram", 70000)
  if (pictures.length) { say(/^Your week, December \d+/.test(pictures[0][0].caption) && pictures[0][1].subarray(1, 4).toString() === "PNG", "with its days below: " + pictures[0][0].caption); writeFileSync(join(out, "9-week.png"), pictures[0][1]) } say(!state().cloud, "and there is no cloud")
  await page.evaluate(() => invoke("phone_forget")); await until(() => !existsSync(join(folder, "phone.json")), "the phone is forgotten again") }

// the count and a word to whoever builds Kavra
{ const counts = heard.filter(([door]) => door === "/alive"); say(counts.length === 1 && Object.keys(counts[0][1]).sort().join() === "first,month,os,version,week" && counts[0][1].os === "windows" && !counts[0][2], "it is counted once, and says nothing about the person: " + JSON.stringify(counts.map(one => one[1]))) }
await page.getByRole("tab", { name: "Write to us" }).click(); await page.getByRole("button", { name: "A bug" }).click(); await page.getByLabel("Your message").fill("The bar went away"); await page.getByLabel("Add the end of the log").check(); await until(async () => !(await page.locator("pre.log").getAttribute("hidden")), "the log can be read before it goes"); await nap(400); photo("9-word.png")
await page.getByRole("button", { name: "Send" }).click(); await until(() => page.getByText("it has arrived").count(), "a word is sent"); { const sent = heard.find(([door]) => door === "/word")?.[1]; say(sent?.kind === "bug" && sent.text === "The bar went away" && !JSON.stringify(sent).toLowerCase().includes("runneradmin"), "with what was written: " + JSON.stringify(sent)) }

// a job ends
const jobs = join(home, ".claude/projects/magaza/b.jsonl"), told = (type, time, message) => line(type, time, message).replace('"sessionId":"a"', '"sessionId":"b"')
writeFileSync(jobs, told("user", 5, { content: "Run the tests" }) + told("assistant", 3, { id: "b1", stop_reason: "tool_use", content: [], usage: { input_tokens: 10, output_tokens: 10 } })); await nap(24000)
appendFileSync(jobs, told("assistant", 0, { id: "b2", stop_reason: "end_turn", content: [], usage: { input_tokens: 10, output_tokens: 10 } })); await is(now => now.pill.join().includes("Done: magaza"), "the island says that a job is done", 26000); photo("9-done.png")

// without a phone a cloud waits for the week that is over
writeFileSync(join(folder, "week.json"), '{"told":"2000-01-03"}'); await is(now => now.cloud, "without Telegram a cloud waits above the island", 70000); await nap(9000); say(!!state().cloud && JSON.parse(readFileSync(join(folder, "week.json"), "utf8")).cloud, "it does not go away by itself, and Kavra would remember it"); photo("9-cloud.png")
await press(patient(() => state().cloud && { at: state().cloud }).at); await is(now => !now.cloud, "a click opens it, and only then it is gone"); await until(() => readdirSync(join(home, "Pictures")).some(name => name.startsWith("Kavra week")), "the picture is in Pictures"); await nap(2500); hand("move", 300, 200); say(pictures.length === 1, "and nothing went to Telegram")

// a chat grows too big: the token doctor
const chat = join(home, ".claude/projects/magaza/c.jsonl"), third = (type, time, message) => line(type, time, message).replace('"sessionId":"a"', '"sessionId":"c"')
writeFileSync(chat, third("user", 60, { content: "Make the cart faster & keep \"50% off\". key sk-abcdefghijklmnop1234" }) + third("assistant", 50, { id: "c1", stop_reason: "tool_use", content: [{ type: "tool_use", id: "t1", name: "Read", input: { file_path: join(project, "package-lock.json") } }], usage: { input_tokens: 10, cache_creation_input_tokens: 30_000, output_tokens: 200 } }) + third("user", 45, { content: [{ type: "tool_result", tool_use_id: "t1", content: "#".repeat(80_000) }] }) + third("assistant", 0, { id: "c2", stop_reason: "end_turn", content: [{ type: "text", text: "The cart is fast now." }], usage: { input_tokens: 10, cache_creation_input_tokens: 95_000, cache_read_input_tokens: 30_010, output_tokens: 900 } }))
await is(now => now.pill.join().includes("grown big") && now.swollen?.[1] === 125_920, "the island says that a chat has grown big", 26000); photo("9-big.png")
await press(item("island").at); await is(now => now.rise === 1 && ["fresh", "carry", "hush"].every(name => now.panel.some(spot => spot.name === name)), "and offers a new one"); await nap(500); photo("9-big-panel.png")
await press(spot("panel", "fresh").at); const fresh = await until(() => existsSync(join(home, "bin/fresh.json")) && JSON.parse(readFileSync(join(home, "bin/fresh.json"), "utf8")), "Claude Code opens in a new window")
if (fresh) { say(fresh.cwd.toLowerCase().endsWith("magaza") && fresh.words.length === 3 && fresh.words[0].includes("notes.md"), "in the project, with one sentence: " + JSON.stringify(fresh.words)); say(fresh.notes.includes('Make the cart faster & keep "50% off"') && fresh.notes.includes("The cart is fast now.") && !fresh.notes.includes("sk-abc"), "the notes say what was done and hide the key") }
await is(now => !now.swollen && now.rise === 0, "and it is not offered again")
await page.getByRole("tab", { name: "Token doctor" }).click(); await until(() => page.getByText("package-lock.json").count(), "the token doctor says where they went"); await nap(400); photo("9-doctor.png")
await page.getByRole("button", { name: "Copy notes" }).first().click(); await is(now => now.pill.join().includes("notes are copied"), "the notes go to the clipboard"); await page.evaluate(() => $("page").scrollTop = 600); await nap(400); photo("9-doctor-more.png")
{ await page.evaluate(() => invoke("doctor", { wish: { fresh: "../../evil", copy: "claude:nobody" } })); await nap(1500); say(!JSON.parse(readFileSync(join(home, "bin/fresh.json"), "utf8")).words.join().includes("evil"), "a chat it does not know is not opened") }

// the song, a Bluetooth device and a window that wants attention, all on the bar
{ hand("move", 300, 300); hand("click"); await nap(900); say(!state().items.some(item => item.key === "song"), "without music there is no song on the bar"); const player = spawn("powershell", ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", join(here, "hand.ps1"), "song", "110", "0", join(out, "5-week.png")], { stdio: ["ignore", "ignore", "pipe"] }); let wrong = ""; player.stderr.on("data", part => wrong += part)
  const heard = await is(now => now.song?.[0] === "Kavra song" && now.items.some(item => item.key === "song"), "a song that begins stands on the bar", 40000); if (!heard) say(true, "player: " + wrong.slice(0, 600))
  await until(() => state().cover, "with the picture of the record"); await nap(600); photo("9-song.png"); say(state().over <= 0, "and the bar still fits")
  const cover = () => { const [x, y] = item("song").at; return [x - 28, y] }; hand("move", ...cover()); await is(now => now.name, "the mouse on it says what plays"); await nap(500); photo("9-song-name.png"); await press(cover()); await is(now => now.rise === 1 && ["back", "pause", "next"].every(name => now.panel.some(spot => spot.name === name)), "a click on the picture opens the panel with its buttons"); await press(cover()); await is(now => now.rise === 0, "and a second one closes it"); hand("move", 300, 300)
  writeFileSync(join(home, "blue.txt"), "Kavra Buds"); await is(now => now.pill.join().includes("Kavra Buds connected"), "a Bluetooth device says that it has come", 8000); photo("9-blue.png")
  hand("call"); await is(now => now.calls.length === 1 && now.calls[0].includes("notepad"), "a window that wants attention has a mark on its icon", 8000); await nap(400); photo("9-call.png"); await press(item("notepad").at); hand("move", 300, 300); await is(now => !now.calls.length, "and none when somebody looks at it", 8000)
  player.kill(); await is(now => !now.song && !now.items.some(item => item.key === "song"), "without music it is gone again", 30000); say(hand("at", 500, 0) !== "KavraBar", "nothing of Kavra lies at the top of the screen") }

// the city
{ const shop = "C:\\kavra-shop", mine = join(shop, "web"), logs = join(home, ".claude/projects/shop"), day = 86_400; mkdirSync(join(shop, ".git"), { recursive: true }); mkdirSync(mine, { recursive: true }); mkdirSync(logs, { recursive: true }); writeFileSync(join(mine, "claude.cmd"), "@echo stolen> \"%~dp0stolen.txt\"\r\n")
  const row = (type, time, message) => JSON.stringify({ type, sessionId: "c1ty-0001", cwd: mine, timestamp: ago(time), requestId: message.id, message }) + "\n"
  writeFileSync(join(logs, "c1ty-0001.jsonl"), [4, 3, 2, 0].map(at => row("user", at * day + 300, { content: "Build a shop <b>with</b> a cart" }) + row("assistant", at * day + 240, { id: "c" + at, stop_reason: "end_turn", content: [], usage: { input_tokens: 420_000, output_tokens: 9000 } })).join(""))
  await nap(3000); hand("move", 300, 200); hand("click"); await is(now => now.rise === 0, "the island is closed"); await press(item("island").at); await is(now => now.rise === 1 && now.panel.some(spot => spot.name === "town"), "the island has a door to the city"); await nap(400); const empty = Number(hand("web")); await press(spot("panel", "town").at)
  const city = await until(() => browser.contexts()[0].pages().find(page => page.url().includes("city.html")), "the city opens", 40000)
  if (!city) { photo("9-no-city.png"); say(true, "front: " + hand("front") + " / windows: " + hand("windows").slice(0, 300)); say(true, "pages: " + browser.contexts().map(one => one.pages().map(page => page.url())).join() + " / " + await fetch("http://127.0.0.1:9333/json/list").then(answer => answer.text()).then(text => text.replace(/\s+/g, " ").slice(0, 1500)).catch(trouble => trouble.message)); say(true, "browsers: " + hand("browsers")) }
  if (city) {
    city.on("pageerror", trouble => say(false, "city: " + trouble.message)); await until(() => hand("front") === "My city, Kavra", "in front")
    const houses = () => city.evaluate(() => [...document.querySelectorAll("[data-house]")].map(one => one.dataset.house)), looks = () => JSON.parse(readFileSync(join(folder, "city-look.json"), "utf8")).all[shop]
    await until(async () => (await houses()).includes(shop), "the project is a house, by its repository", 40000); await nap(3000); say(true, `it takes ${Number(hand("web")) - empty} MB`); say(true, "houses: " + JSON.stringify(await houses()))
    await city.evaluate(shop => document.querySelector(`[data-house="${CSS.escape(shop)}"]`).dispatchEvent(new MouseEvent("click", { bubbles: true })), shop); const story = await city.locator(".story").innerText(); say(story.includes("4 days") && story.includes("4 jobs") && story.includes("Build a shop <b>with</b> a cart"), "with its story: " + story.replaceAll("\n", " ")); await nap(800); photo("9-city.png")
    await city.locator("[data-set=shaperound]").click(); await city.locator("[data-set=roofgarden]").click(); await city.locator("#flag").click(); await until(() => looks()?.flag && looks().shape === "round" && looks().roof === "garden", "what the person chooses is kept"); await city.locator("#name").fill("My shop"); await city.keyboard.press("Enter"); await until(() => looks()?.name === "My shop", "and its name"); await nap(500); photo("9-city-made.png")
    await city.locator("#share").click(); await city.locator("#make").click(); const picture = await until(() => readdirSync(join(home, "Pictures")).find(name => name.startsWith("Kavra city")), "its picture is in Pictures", 15000); if (picture) writeFileSync(join(out, "9-city-shared.png"), readFileSync(join(home, "Pictures", picture))); await nap(2500)
    await city.evaluate(() => window.__TAURI__.core.invoke("town", { wish: { open: "C:\\Windows" } })); await nap(1000); say(!existsSync(join(home, "bin/resume.json")), "a folder that is no house is not opened")
    await city.locator("#open").click(); const on = await until(() => existsSync(join(home, "bin/resume.json")) && JSON.parse(readFileSync(join(home, "bin/resume.json"), "utf8")), "one click goes on where the work stopped", 20000); if (on) say(on.words.join(" ") === "--resume c1ty-0001" && on.cwd.toLowerCase() === mine.toLowerCase() && !existsSync(join(mine, "stolen.txt")), "with the same chat, in the same folder, and not with a program that the project brought along: " + JSON.stringify(on))
    { await city.evaluate(() => { window.opened = []; window.__TAURI__.core.invoke("town_web", { data: "x&calc" }).then(good => window.opened.push(good)) }); await nap(800); say(JSON.stringify(await city.evaluate(() => window.opened)) === "[false]", "the city cannot open just any address"); say(/^[\w-]{20,1900}$/.test(await city.evaluate(() => pack())), "for 3D it fits into a link") }
    await press(item("notepad").at); await until(() => hand("front") !== "My city, Kavra", "somebody goes on in another window"); await until(() => !hand("windows").includes("My city"), "the city closes by itself then", 70000); await nap(15000); say(true, `and leaves ${Number(hand("web")) - empty} MB behind, with the settings still open`) } }

say(!existsSync(join(project, "stolen.txt")), "and neither the jobs nor the new chat have run a program that the project brought along")

// a newer version
say(await page.evaluate(() => invoke("look")) === "unknown", "without an answer from GitHub nothing happens"); newer = true
say(await page.evaluate(() => invoke("look")) === "newer", "a newer version is found"); await is(now => now.offer?.version === "9.9.9" && now.rise === 1, "the island says what is new"); await nap(500); photo("9-update.png")
await press(spot("panel", "update").at); await is(now => now.offer?.trouble, "a wrong file is not installed"); await press(spot("panel", "later").at); await is(now => now.rise === 0, "later closes it")
hand("move", 300, 200); await is(now => now.grow === 0, "at rest"); await nap(400); hand("move", ...item("island").at); await nap(700); hand("move", ...item("island").at); await nap(500); hand("click"); await is(now => now.rise === 1 && now.ready === "9.9.9" && now.panel.some(spot => spot.name === "ready now"), "from then on the panel says at its top that there is an update"); await nap(600); photo("9-ready.png")
{ const { at: [x, y] } = patient(() => state().panel?.find(spot => spot.name === "ready")); await press([x - 150, y]) } await is(now => now.panel.some(spot => spot.name === "later"), "a click on it shows what is new"); await press(spot("panel", "later").at); await is(now => now.rise === 0, "and later closes that too")

// drag an icon to another place, and out of the bar
const keys = () => state().apps.filter(app => app.pinned).map(app => app.key), first = keys()
if (first.length > 1) {
  const [a, b] = [item(first[0]).at, item(first[1]).at]
  hand("drag", b[0], b[1], `${a[0]},${a[1]}`); await until(() => keys()[0] === first[1], "an icon can be dragged to another place"); await nap(800)
  hand("move", 300, 200); await is(now => now.grow === 0, "the icons rest"); await nap(400)
  const last = keys().at(-1), from = item(last).at; hand("drag", from[0], from[1], `${from[0]},${from[1] - 400}`); await until(() => !keys().includes(last), "and out of the bar")
} else say(true, `only ${first.length} pinned app, so nothing to drag`)

await page.evaluate(() => save({ hide: "always" })); await nap(300); hand("move", 300, 200); await is(now => now.down === 1 && !now.shown, "the bar hides"); await nap(1000); photo("10-hidden.png")
hand("move", 512, full - 1); await is(now => now.down === 0 && now.shown, "the bar comes back at the edge")
hand("flick", ...item("start").at); await is(now => now.down === 1 && !now.shown && now.grow === 0, "however quickly the mouse leaves, no icon stays big and the bar hides")
hand("move", 512, full - 1); await is(now => now.down === 0 && now.shown, "and it comes back again")
await page.evaluate(() => save({ hide: "never" })); await nap(1500); hand("move", 300, 200)
hand("close", 0, 0, "Kavra settings"); await until(() => !hand("windows").includes("Kavra settings"), "the settings close"); await nap(6000); say(true, `after that all of Kavra takes ${hand("web")} MB`)
say(true, `cost of the Kavra bar${state().snows ? " while it snows" : ""}: ` + hand("cost", kavra.pid, 20)); await nap(28_000); say(true, "cost of the Kavra bar at rest: " + hand("cost", kavra.pid, 60))
const game = spawn("powershell", ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", join(here, "hand.ps1"), "full", "60"], { stdio: "ignore" })
await nap(5000); hand("move", 300, 200)
// On a slow machine the first click can come before the game is there.
await until(() => { if (hand("front") === "A game") return true; hand("click"); return hand("front") === "A game" }, "a game fills the screen"); await is(now => now.full && now.down === 1 && !now.shown, "the bar goes away"); await nap(1500); photo("11-game.png")
const cursor = hand("cursor"); hand("move", 512, full - 1)
await is(now => now.down === 0 && now.shown, `the mouse at the very bottom calls it (cursor ${cursor})`); await nap(400); photo("12-game-bar.png")
hand("move", 512, 200); await is(now => now.down === 1 && !now.shown, "and it leaves again"); game.kill(); if (!await is(now => !now.full && now.shown, "after the game the bar is back")) say(true, "instead: " + JSON.stringify({ front: hand("front"), full: state().full, shown: state().shown, down: state().down, covered: state().covered, hold: state().hold }))
await press(item("clock").at, "right"); await is(now => now.menu, "the clock's menu"); await press(spot("menu", "Go back").at); await is(now => now.small && now.shown, "one click brings the Windows taskbar back"); await nap(1500)
say(hand("taskbar") === "True" && over() === "KavraBar", "with the island on it"); photo("13-back.png")
await press(item("island").at, "right"); await is(now => now.menu, "the island's menu"); await press(spot("menu", "Use the Kavra bar").at); await until(() => hand("taskbar") === "False", "and away again"); await nap(1000)
// Explorer breaks down
{ const friend = helper("friend", "120"); await is(now => now.signs.includes("Kavra friend"), "a program with an icon", 40000); hand("move", 300, 60)
  const room = hand("area"), back = hand("crash"); say(!back.endsWith("taskbar 0"), "Explorer ends and comes back: " + back); await is(now => now.signs.includes("Kavra friend"), "the icons come back with it", 40000); await until(() => hand("taskbar") === "False" && hand("trap") === "Kavra icons", "and everything is as before"); await until(() => hand("area") === room, "also the room for the bar: " + room, 40000); await nap(4000); say(hand("area") === room, "and it stays")
  friend.kill(); await nap(1500) }
const left = helper("friend", "90"); await until(() => titles().includes("Kavra one"), "a program with windows", 40000); await until(() => { if (!/^Kavra (one|two)$/.test(hand("front"))) hand("front", 0, 0, "Kavra one"); return state().items.some(item => item.key.includes("powershell")) }, "on the bar"); hand("move", 300, 60); await is(now => now.grow === 0, "the bar rests"); await press(item("powershell").at, "right"); await press(spot("menu", "aside").at); await until(() => !titles().includes("Kavra one"), "its windows are aside")
kavra.kill(); await until(() => titles().includes("Kavra one") && titles().includes("Kavra two"), "Kavra is killed, and what was aside comes back"); left.kill()
await until(() => hand("taskbar") === "True", "Kavra is killed and the Windows taskbar comes back")
// a small laptop on its battery: 819 by 614, which is less than a 1366 by 768 screen at 125%
newer = false; await nap(1500)
const small = spawn(program, { env: { ...env, PATH: process.env.PATH, KAVRA_SCALE: "1.25", KAVRA_BATTERY: "22" }, stdio: "ignore" })
await is(now => now.saving && now.tray?.[2] === 22 && now.items.some(item => item.key === "tray"), "a laptop without its cable", 40000); await nap(1500); photo("13-laptop.png")
const fits = async (what, open) => { await is(open, what); await nap(700); say(state().over <= 0, `${what} fits a small screen (${state().over})`); photo(`13-laptop-${what.split(" ").at(-1)}.png`) }
await press(item("island").at); await fits("the panel", now => now.rise === 1); await nap(1500); await is(now => /\d [KM]/.test(now.pill.join()) && !now.panel.some(spot => ["claude", "fill"].includes(spot.name)), "without Claude Code there are the tokens, and nobody is asked to install it or to sign in", 30000); await press(item("island").at); await is(now => now.rise === 0, "closed")
await press(item("start").at); await fits("the search", now => now.find); hand("type", 0, 0, "{ESC}"); await is(now => !now.find, "closed")
await press(item("island").at, "right"); await fits("the menu", now => now.menu); await press(spot("menu", "Show me around").at); await is(now => now.tour === 1 && now.rise === 1, "the tour"); let widest = 0
for (let page = 2; page <= 4; page++) { await press(spot("panel", "next").at); await is(now => now.tour === page, "page " + page); await nap(400); widest = Math.max(widest, state().over) } say(widest <= 0, "the tour fits too")
await press(spot("panel", "next").at); await is(now => now.tour === 0, "its end"); if (state().winter) { await nap(1500); say(!state().snows, "no falling snow on the battery") }
small.kill(); await until(() => hand("taskbar") === "True", "and away"); newer = true
right = true; const again2 = spawn(program, { env, stdio: "ignore" })
await is(now => now.offer?.version === "9.9.9" && now.rise === 1, "the next start finds the newer version by itself", 40000); await nap(500); await press(spot("panel", "update").at)
const running = () => execFileSync("powershell", ["-NoProfile", "-Command", "(Get-Process kavra -ErrorAction SilentlyContinue).Path"], { encoding: "utf8" }).trim().toLowerCase().split(/\r?\n/)
await until(() => running().some(path => path.endsWith("\\local\\kavra\\kavra.exe")) || (() => { throw Error(running().join()) })(), "the update is installed and Kavra starts again", 90000); say(again2.exitCode !== null, "the old one has ended"); await nap(4000); photo("14-updated.png")
const log = join(folder, "kavra.log"); if (existsSync(log)) say(!readFileSync(log, "utf8").includes("panic"), "log: " + readFileSync(log, "utf8"))
console.log(bad ? `${bad} FAILED` : "ALL OK"); process.exit(bad ? 1 : 0)
