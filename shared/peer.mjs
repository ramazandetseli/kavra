// Plays the other computer for the checks of both apps. It knows the language of windows/core/src/across.rs from scratch, so a mistake there does not hide here.
import { createCipheriv, createDecipheriv, createHash, createHmac, createPublicKey, diffieHellman, generateKeyPairSync, hkdfSync } from "node:crypto"
import { connect, createServer } from "node:net"
import { createSocket } from "node:dgram"
export const PORT = 47113
const MARK = Buffer.from("KVA1"), der = Buffer.from("302a300506032b656e032100", "hex")
export const seed = code => createHash("sha256").update("kavra across code " + code.replaceAll("-", "")).digest()
const tag = (key, ...parts) => createHmac("sha256", key).update(Buffer.concat(parts.map(part => Buffer.from(part)))).digest().subarray(0, 16)
const float = (...all) => { const out = Buffer.alloc(all.length * 4); all.forEach((one, at) => out.writeFloatLE(one, at * 4)); return out }
const sides = ["left", "right", "top", "bottom"]

export class Peer {
  constructor(key, name = "Other") { this.secret = key; this.name = name; this.heard = []; this.open = false; this.silent = false }
  // Waits for Kavra to come.
  async host() {
    this.door = createServer(socket => this.begin(socket, true)).listen(PORT, "0.0.0.0"); this.ear = createSocket({ type: "udp4", reuseAddr: true })
    this.ear.on("message", (ask, from) => { if (ask.length === 36 && ask.subarray(0, 4).equals(MARK) && tag(this.secret, "where", ask.subarray(4, 20)).equals(ask.subarray(20))) { this.asked = true; this.ear.send(Buffer.concat([MARK, tag(this.secret, "here", ask.subarray(4, 20))]), from.port, from.address) } }).bind(PORT)
    await new Promise(done => this.door.on("listening", done)); return this
  }
  // Goes to a Kavra that waits.
  visit(address = "127.0.0.1") { const socket = connect(PORT, address, () => this.begin(socket, false)); socket.on("error", () => this.failed = true); return this }
  begin(socket, host) {
    socket.setNoDelay(true); this.socket = socket; this.out = this.back = 0n
    const pair = generateKeyPairSync("x25519"), mine = pair.publicKey.export({ type: "spki", format: "der" }).subarray(-32); let data = Buffer.alloc(0), ready = false
    const keys = theirs => {
      const shared = diffieHellman({ privateKey: pair.privateKey, publicKey: createPublicKey({ key: Buffer.concat([der, theirs]), type: "spki", format: "der" }) }), [guest, house] = host ? [theirs, mine] : [mine, theirs]
      const all = Buffer.from(hkdfSync("sha256", shared, this.secret, Buffer.concat([Buffer.from("kavra across"), guest, house]), 96)); this.lasting = all.subarray(64)
      ;[this.mouth, this.hearing] = host ? [all.subarray(32, 64), all.subarray(0, 32)] : [all.subarray(0, 32), all.subarray(32, 64)]; ready = true
      this.say(1, JSON.stringify({ name: this.name, system: this.system ?? "mac", version: "0" })); this.beat = setInterval(() => this.silent || this.say(2), 800)
    }
    if (!host) socket.write(Buffer.concat([MARK, mine, tag(this.secret, "hello", mine)]))
    socket.on("data", part => {
      data = Buffer.concat([data, part])
      if (!ready) {
        if (data.length < 52) return
        const theirs = data.subarray(4, 36), good = (host ? tag(this.secret, "hello", theirs) : tag(this.secret, "welcome", mine, theirs)).equals(data.subarray(36, 52)); data = data.subarray(52)
        if (!good) { this.refused = true; return socket.destroy() }
        if (host) socket.write(Buffer.concat([MARK, mine, tag(this.secret, "welcome", theirs, mine)]))
        keys(Buffer.from(theirs))
      }
      while (data.length >= 4 && data.length >= 4 + data.readUInt32LE(0)) { const size = data.readUInt32LE(0); this.hear(data.subarray(4, 4 + size)); data = data.subarray(4 + size) }
    })
    socket.on("close", () => { clearInterval(this.beat); this.open = false; this.closed = true }); socket.on("error", () => {})
  }
  nonce(count) { const out = Buffer.alloc(12); out.writeBigUInt64LE(count, 4); return out }
  say(mark, ...parts) {
    if (this.socket.destroyed) return
    const plain = Buffer.concat([Buffer.from([mark]), ...parts.map(part => Buffer.from(part))]), seal = createCipheriv("chacha20-poly1305", this.mouth, this.nonce(this.out++), { authTagLength: 16 })
    const body = Buffer.concat([seal.update(plain), seal.final(), seal.getAuthTag()]), size = Buffer.alloc(4); size.writeUInt32LE(body.length); this.socket.write(Buffer.concat([size, body]))
  }
  hear(sealed) {
    const open = createDecipheriv("chacha20-poly1305", this.hearing, this.nonce(this.back++), { authTagLength: 16 }); open.setAuthTag(sealed.subarray(-16))
    const plain = Buffer.concat([open.update(sealed.subarray(0, -16)), open.final()]), rest = plain.subarray(1), take = word => this.heard.push(word)
    switch (plain[0]) {
      case 1: this.about = JSON.parse(rest); this.open = true; break
      case 3: case 4: take({ what: plain[0] === 3 ? "enter" : "leave", at: rest.readFloatLE(0) }); break
      case 5: take({ what: "release" }); break
      case 6: case 8: take({ what: plain[0] === 6 ? "move" : "wheel", x: rest.readFloatLE(0), y: rest.readFloatLE(4) }); break
      case 7: take({ what: "button", which: rest[0], down: !!rest[1] }); break
      case 9: take({ what: "key", key: rest.readUInt16LE(0), down: !!rest[2] }); break
      case 10: this.parcel = { what: "copied", picture: rest[0] === 1, size: rest.readUInt32LE(1), data: Buffer.alloc(0) }; break
      case 11: this.parcel.data = Buffer.concat([this.parcel.data, rest]); if (this.parcel.data.length === this.parcel.size) take(this.parcel); break
      case 12: take({ what: "page", address: rest.toString() }); break
      case 13: take({ what: "stands", side: sides[rest[0]] })
    }
  }
  // What was heard since the last time.
  get(what) { return this.heard.filter(word => word.what === what) }
  clear() { this.heard = [] }
  enter(at = 0.5) { this.say(3, float(at)) } leave(at = 0.5) { this.say(4, float(at)) } release() { this.say(5) }
  move(x, y) { this.say(6, float(x, y)) } wheel(x, y) { this.say(8, float(x, y)) } button(which, down) { this.say(7, [which, +down]) }
  key(key, down) { this.say(9, [key & 255, key >> 8, +down]) } tap(...keys) { keys.forEach(key => this.key(key, true)); keys.toReversed().forEach(key => this.key(key, false)) }
  copy(data, picture) { const size = Buffer.alloc(4); size.writeUInt32LE(data.length); this.say(10, [+picture], size); for (let at = 0; at < data.length; at += 32768) this.say(11, data.subarray(at, at + 32768)) }
  page(address) { this.say(12, address) } stands(side) { this.say(13, [sides.indexOf(side)]) }
  end() { this.socket?.destroy(); this.door?.close(); this.ear?.close(); clearInterval(this.beat) }
}
