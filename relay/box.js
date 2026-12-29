// The boxes of friends. One computer puts something locked into a box, and the computer of a friend takes it out.
// The keys never come here, so all this knows of a box is its number, how big it is and when it was used. Who a box belongs to is not known either.
import { DurableObject } from "cloudflare:workers"

const DAY = 86_400_000, MOST = 20_000
/// How many new boxes there may be on one day, so that nobody can fill up the place of the bot.
const NEW = 5000
export const number = /^[A-Za-z0-9_-]{43}$/

export class Box extends DurableObject {
  async used() { return !!await this.ctx.storage.get("key") }

  /// Whoever puts something in first owns the box. Nobody else can change it then, not even the friend who can read it.
  async put(key, data, days, fresh) {
    const old = await this.ctx.storage.get("key")
    if (old ? old !== key : !fresh) return 403
    await this.ctx.storage.put({ key, data, at: Date.now() })
    await this.ctx.storage.setAlarm(Date.now() + days * DAY)
    return 200
  }

  async take() { return await this.ctx.storage.get("data") ?? null }

  async empty(key) {
    if (await this.ctx.storage.get("key") !== key) return 403
    await this.clear()
    return 200
  }

  /// Nobody has put anything in for a long time.
  async alarm() { await this.clear() }

  async clear() {
    await this.ctx.storage.deleteAlarm()
    await this.ctx.storage.deleteAll()
  }
}

/// Counts the new boxes of a day.
export async function room(storage) {
  const day = Math.floor(Date.now() / DAY), now = await storage.get("boxes")
  const count = now?.day === day ? now.count : 0
  if (count >= NEW) return false
  await storage.put("boxes", { day, count: count + 1 })
  return true
}

/// PUT, GET and DELETE /box/<number>. A box for getting to know each other is gone after a day, the one of a friend after 45 days without news.
export async function box(request, env, name, hash) {
  const answer = (status, body = null) => new Response(body, { status, headers: { "Cache-Control": "no-store", "Content-Type": "application/octet-stream", "X-Content-Type-Options": "nosniff" } })
  if (!number.test(name ?? "")) return answer(404)
  // The address is only used to slow down whoever asks too much. It is not kept.
  if (env.GATE && !(await env.GATE.limit({ key: "box " + request.headers.get("CF-Connecting-IP") })).success) return answer(429)
  const one = env.BOX.get(env.BOX.idFromName(name))
  if (request.method === "GET") { const data = await one.take(); return data ? answer(200, data) : answer(404) }
  const key = request.headers.get("X-Pen") ?? ""
  if (!number.test(key)) return answer(401)
  if (request.method === "DELETE") return answer(await one.empty(await hash("kavra pen " + key)))
  if (request.method !== "PUT") return answer(405)
  const size = Number(request.headers.get("Content-Length") ?? NaN)
  if (!(size > 0 && size <= MOST)) return answer(413)
  const data = new Uint8Array(await request.arrayBuffer())
  if (data.length !== size) return answer(400)
  const fresh = !await one.used()
  if (fresh && !await env.BOARD.get(env.BOARD.idFromName("board")).room()) return answer(503)
  return answer(await one.put(await hash("kavra pen " + key), data, request.headers.get("X-Days") === "1" ? 1 : 45, fresh))
}
