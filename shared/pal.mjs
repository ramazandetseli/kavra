// A friend for the checks: node pal.mjs <port>. It is the server with the boxes, and behind it somebody with a Kavra of his own.
// It is written apart from the two apps, only after the description in windows/core/src/friends.rs, so all three have to agree.
import { createServer } from "node:http"
import { createCipheriv, createDecipheriv, createHash, createPrivateKey, createPublicKey, diffieHellman, hkdfSync, randomBytes } from "node:crypto"
import { readFileSync } from "node:fs"

const boxes = new Map(), log = [], text = data => Buffer.from(data).toString("base64url"), key = words => Buffer.from(words, "base64url")
const derive = (secret, salt, purpose) => Buffer.from(hkdfSync("sha256", secret, salt, purpose, 32)), hash = (...parts) => parts.reduce((sum, part) => sum.update(part), createHash("sha256")).digest()
const spot = (secret, who) => ({ place: text(derive(secret, "kavra friends 1", `place of the ${who}`)), lock: derive(secret, "kavra friends 1", `lock of the ${who}`) })
function seal({ place, lock }, value) {
  const data = Buffer.from(JSON.stringify(value)), plain = Buffer.alloc(Math.ceil((data.length + 2) / 1024) * 1024), nonce = randomBytes(12); plain.writeUInt16LE(data.length); data.copy(plain, 2)
  const work = createCipheriv("chacha20-poly1305", lock, nonce, { authTagLength: 16 }); work.setAAD(Buffer.from(place), { plaintextLength: plain.length }); return Buffer.concat([nonce, work.update(plain), work.final(), work.getAuthTag()])
}
function open({ place, lock }) {
  const all = boxes.get(place)?.data; if (!all) return null
  const work = createDecipheriv("chacha20-poly1305", lock, all.subarray(0, 12), { authTagLength: 16 }); work.setAAD(Buffer.from(place), { plaintextLength: all.length - 28 }); work.setAuthTag(all.subarray(-16))
  const plain = Buffer.concat([work.update(all.subarray(12, -16)), work.final()]); return JSON.parse(plain.subarray(2, 2 + plain.readUInt16LE()))
}
const own = createPrivateKey({ key: Buffer.concat([Buffer.from("302e020100300506032b656e04220420", "hex"), randomBytes(32)]), format: "der", type: "pkcs8" }), mine = createPublicKey(own).export({ format: "der", type: "spki" }).subarray(-32)
const marks = readFileSync(new URL("../windows/core/src/friends.rs", import.meta.url), "utf8").split("const SIGNS")[1].split("];")[0].match(/"([^"]+)"/g).map(one => one.slice(1, -1))
let secret, promise, lock
const does = {
  /// Opens a link and puts the own key into the box.
  join(link) { secret = key(link.split("#")[1]); const first = open(spot(secret, "first")); if (!first) return "nothing there"; promise = first.promise; if (first.key) return "a key too early"; const second = spot(secret, "second"); boxes.set(second.place, { pen: "pal", data: seal(second, { who: "Pal\u202e", promise: "", key: text(mine), salt: "" }) }); return first.who },
  /// The four signs, once the other one has shown his key.
  signs() {
    const first = open(spot(secret, "first")); if (!first?.key) return ""
    if (text(hash("kavra friends 1 promise", key(first.key), key(first.salt))) !== promise) return "another key than promised"
    const both = diffieHellman({ privateKey: own, publicKey: createPublicKey({ key: Buffer.concat([Buffer.from("302a300506032b656e032100", "hex"), key(first.key)]), format: "der", type: "spki" }) })
    lock = derive(both, secret, "friends " + text(hash(key(first.key), mine))); return [...derive(lock, "kavra friends 1", "signs").subarray(0, 4)].map(one => marks[one & 63]).join(" ")
  },
  /// What this friend can see, and all of it as it lies there.
  seen() { return lock ? open(spot(lock, "first")) : null },
  boxes() { return [...boxes].map(([place, one]) => [place, one.data.length, one.data.includes("shop")]) },
  city(given) { const place = spot(lock, "second"); boxes.set(place.place, { pen: "pal", data: seal(place, JSON.parse(given)) }); return true },
  log() { return log },
}
createServer(async (ask, answer) => {
  const parts = []; for await (const part of ask) parts.push(part); const body = Buffer.concat(parts), [, door, name] = ask.url.split("/"), end = (code, data) => { answer.statusCode = code; answer.end(data) }
  if (door === "pal") { try { return end(200, JSON.stringify(does[name](body.toString()))) } catch (trouble) { return end(500, JSON.stringify(String(trouble.stack))) } }
  if (door !== "box") return end(404, "{}")
  log.push([ask.method, name, Object.keys(ask.headers).join()]); const box = boxes.get(name), pen = ask.headers["x-pen"]
  if (ask.method === "GET") return box ? end(200, box.data) : end(404)
  if (!pen || box && box.pen !== pen) return end(403)
  if (ask.method === "PUT") boxes.set(name, { pen, data: body }); else boxes.delete(name)
  end(200)
}).listen(Number(process.argv[2]), "127.0.0.1")
