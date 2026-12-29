"""Uses the built app like Claude Code does: python3 check.py <Kavra> <folder for the photos>"""
import datetime, hashlib, http.server, json, os, pathlib, plistlib, re, shutil, subprocess, sys, tempfile, threading, time, urllib.request

program, out = sys.argv[1], pathlib.Path(sys.argv[2]).resolve()
out.mkdir(parents=True, exist_ok=True)
door = pathlib.Path.home() / "Library/Application Support/Kavra/door"
report, bad = out / "report.txt", 0

def say(good, text):
    global bad
    bad += not good
    line = ("ok   " if good else "FAIL ") + text
    print(line if good else "::error title=FAIL::" + line, flush=True)
    with report.open("a") as file: file.write("\n" + line)

def until(test, time_out=10):
    end = time.time() + time_out
    while time.time() < end:
        if test(): return True
        time.sleep(0.1)
    return False

def ask(command="npm run build", tool="Bash", transcript="", env=None, **more):
    data = {"tool_name": tool, "cwd": "/x/shop", "transcript_path": str(transcript), "tool_input": more or {"command": command, "description": "Build the shop"}}
    hook = subprocess.Popen([program, "--door"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, env={**os.environ, **(env or {})})
    hook.stdin.write(json.dumps(data).encode()); hook.stdin.close()
    return hook

def asked(): return [file for file in door.glob("*.json")]
def answer(value): asked()[0].with_suffix(".answer").write_text(json.dumps(value))
def ended(hook, time_out=8):
    try: hook.wait(time_out)
    except subprocess.TimeoutExpired: return None
    return hook.stdout.read().decode()
def ended_app(app, time_out):
    try: app.wait(time_out); return True
    except subprocess.TimeoutExpired: return False
def photo(name): subprocess.run(["screencapture", "-x", str(out / name)])

subprocess.run([program, "--demo", str(out), "-AppleLanguages", "(en)"], check=True)
bad += report.read_text().count("FAIL")
same = subprocess.run([program, "--risks", str(pathlib.Path(__file__).resolve().parent.parent / "shared/risks.json")], capture_output=True, text=True).stdout.strip(); say(same.startswith("ALL OK"), "it sees what is risky in a command, as on Windows: " + same); say(same.endswith("111 none 000 100 010 111"), "and counts each day, week and month once")

def agents():
    """A home folder with a little of every AI tool in it, the same as in windows/core/src/agents.rs."""
    import sqlite3
    home = pathlib.Path(tempfile.mkdtemp()); at = int(time.time()); day = datetime.datetime.now(datetime.timezone.utc).isoformat().replace("+00:00", "Z"); shelf = "Library/Application Support/"
    def write(name, text): path = home / name; path.parent.mkdir(parents=True, exist_ok=True); path.write_text(text); return path
    def lines(*rows): return "".join(json.dumps(row) + "\n" for row in rows)
    def base(name, orders): path = write(name, ""); link = sqlite3.connect(path); link.executescript(orders); link.commit(); link.close()
    task = json.dumps([{"type": "say", "say": "text", "ts": at * 1000, "text": "Fix it"}, {"type": "say", "say": "api_req_started", "ts": at * 1000, "text": json.dumps({"tokensIn": 1000, "tokensOut": 50, "cacheReads": 600, "cacheWrites": 100})}, {"type": "ask", "ask": "completion_result", "ts": at * 1000}])
    for editor, extension in (("Code", "kilocode.kilo-code"), ("Code", "saoudrizwan.claude-dev"), ("Cursor", "rooveterinaryinc.roo-cline")): write(f"{shelf}{editor}/User/globalStorage/{extension}/tasks/a/ui_messages.json", task)
    write(".cline/data/sessions/b/b.messages.json", json.dumps({"messages": [{"role": "user", "ts": at * 1000, "content": [{"type": "text", "text": "Hello"}]}, {"role": "assistant", "ts": at * 1000, "metrics": {"inputTokens": 30, "outputTokens": 3, "cacheReadTokens": 10}}]}))
    write(".qwen/projects/x/chats/q.jsonl", lines({"type": "user", "timestamp": day, "cwd": "/x", "message": {"role": "user", "parts": [{"text": "Write a test"}]}}, {"type": "assistant", "timestamp": day, "usageMetadata": {"promptTokenCount": 100, "cachedContentTokenCount": 40, "candidatesTokenCount": 20, "thoughtsTokenCount": 5, "totalTokenCount": 120}}))
    write(".kimi/sessions/g/s/wire.jsonl", lines(*[{"timestamp": float(at), "message": {"type": "StatusUpdate", "payload": {"message_id": "m1", "token_usage": {"input_other": 7, "output": out, "input_cache_read": 9, "input_cache_creation": 1}}}} for out in (1, 2)]))
    write(".kimi-code/sessions/w/s/agents/a/wire.jsonl", lines({"type": "usage.record", "usageScope": "turn", "time": at * 1000, "usage": {"inputOther": 10, "output": 10}}, {"type": "usage.record", "usageScope": "session", "time": at * 1000, "usage": {"inputOther": 999, "output": 999}}))
    pi = lambda name: {"type": "message", "id": name, "timestamp": day, "message": {"role": "assistant", "usage": {"input": 11, "output": 4, "cacheRead": 5, "cacheWrite": 1}}}
    write(".pi/agent/sessions/x/p.jsonl", lines({"type": "session", "id": "p", "cwd": "/y"}, pi("1"), pi("2"))); write(".openclaw/agents/main/sessions/c.jsonl", lines(pi("1")))
    write(".factory/sessions/d.settings.json", json.dumps({"tokenUsage": {"inputTokens": 5, "outputTokens": 5, "cacheReadTokens": 1}}))
    base(".local/share/kilo/kilo.db", "CREATE TABLE session (id TEXT, parent_id TEXT, directory TEXT); CREATE TABLE message (id TEXT, session_id TEXT, time_created INTEGER, data TEXT); CREATE TABLE part (id TEXT, message_id TEXT, data TEXT); INSERT INTO session VALUES ('s', NULL, '/z');"
         f"INSERT INTO message VALUES ('u', 's', {at * 1000}, '{{\"role\":\"user\"}}'), ('m', 's', {at * 1000}, '{{\"role\":\"assistant\",\"finish\":\"stop\",\"tokens\":{{\"input\":100,\"output\":10,\"reasoning\":1,\"cache\":{{\"read\":3,\"write\":2}}}}}}');" "INSERT INTO part VALUES ('p', 'u', '{\"type\":\"text\",\"text\":\"Use the free model\"}');")
    base(shelf + "Block/goose/data/sessions/sessions.db", f"CREATE TABLE usage_ledger (id INTEGER, session_id TEXT, created_timestamp INTEGER, input_tokens INTEGER, output_tokens INTEGER, cost_source TEXT); INSERT INTO usage_ledger VALUES (1, 's', {at}, 70, 7, NULL), (2, 's', {at}, 900, 9, 'carried_forward');")
    base(".hermes/state.db", f"CREATE TABLE sessions (id TEXT, started_at REAL, input_tokens INTEGER, output_tokens INTEGER, cache_read_tokens INTEGER, cache_write_tokens INTEGER); INSERT INTO sessions VALUES ('h', {at}.5, 40, 4, 0, 0);")
    stamp = datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%d %H:%M:%S.123456789+00:00")
    base(shelf + "Ollama/db.sqlite", f"CREATE TABLE messages (id INTEGER, role TEXT, content TEXT, thinking TEXT, created_at TIMESTAMP); INSERT INTO messages VALUES (1, 'user', 'abcdefgh', '', '{stamp}'), (2, 'assistant', 'abcdefghijkl', 'abcd', '{stamp}');")
    write(".lmstudio/server-logs/2026-12/2026-12-27.1.log", '[2026][INFO] {\n "id": "x",\n "usage": {\n "prompt_tokens": 8,\n "completion_tokens": 2,\n "total_tokens": 10\n }\n}\n[2026] {"usage": {"prompt_tokens": 1')
    return subprocess.run([program, "--agents", str(home)], capture_output=True, text=True, timeout=60).stdout.strip()

told = agents(); say("| 0010100 taken true given true lid" in told, "it keeps a Mac awake with its lid closed only when it may, and gives that up again: " + told.split(" | ")[3]); say(told.startswith("kilo 563, cline 1173, roo 450, qwen 80, kimi 30, goose 77, droid 10, openclaw 16, pi 32, hermes 44, ollama 6, lmstudio 10 | 90 true true 8800 90000 true | 20 text 20 text 25 text 6 false 5 | ") and "kilo:Use the free model" in told, "it finds and counts the 12 newer AI tools, as on Windows: " + told)

def doctor():
    home, noon = pathlib.Path(tempfile.mkdtemp()), datetime.datetime.now().astimezone().replace(hour=12, minute=0, second=0, microsecond=0)
    for name, rows in json.loads((shared / "doctor.json").read_text()).items():
        for row in rows: row["timestamp"] = (noon + datetime.timedelta(seconds=int(row["timestamp"][1:]))).isoformat()
        (home / name).parent.mkdir(parents=True, exist_ok=True); (home / name).write_text("".join(json.dumps(row) + "\n" for row in rows))
    return subprocess.run([program, "--doctor", str(home)], capture_output=True, text=True, timeout=60).stdout.rstrip("\n")
shared = pathlib.Path(__file__).resolve().parent.parent / "shared"
mine, theirs = doctor(), (shared / "doctor.txt").read_text(); say(mine == theirs, "the token doctor says the same as on Windows" + ("" if mine == theirs else ": " + next((f"{a!r} instead of {b!r}" for a, b in zip(mine.splitlines() + ["-"] * 99, theirs.splitlines()) if a != b), "more lines")))
home = pathlib.Path(tempfile.mkdtemp())
for name, rows in json.loads((shared / "week.json").read_text()).items(): (home / name).parent.mkdir(parents=True, exist_ok=True); (home / name).write_text("".join(json.dumps(row) + "\n" for row in rows))
told = subprocess.run([program, "--week", str(home)], capture_output=True, text=True, timeout=60).stdout.strip(); say(told == (shared / "week.txt").read_text().strip() + "\n2026-12-14 2026-12-21 2026-12-21 2026-12-21", "a week goes from Monday to Sunday, as on Windows: " + told)
home = pathlib.Path(tempfile.mkdtemp())
for name, rows in json.loads((shared / "town.json").read_text()).items(): (home / name).parent.mkdir(parents=True, exist_ok=True); (home / name).write_text("".join(json.dumps(row) + "\n" for row in rows))
told, wanted = subprocess.run([program, "--town", str(home)], capture_output=True, text=True, timeout=60).stdout.strip(), (shared / "town.txt").read_text().strip() + "\n---\n--resume 0a-1|||resume 01234567-89ab-cdef-0123-456789abcdef|"
say(told == wanted, "the houses of the city are the same as on Windows" + ("" if told == wanted else ": " + told))
told, wanted = subprocess.run([program, "--greet"], capture_output=True, text=True, timeout=60).stdout.strip(), (shared / "greet.txt").read_text().strip(); say(told == wanted, "it greets with the same words as on Windows" + ("" if told == wanted else ": " + told))
told, wanted = subprocess.run([program, "--friends"], capture_output=True, text=True, timeout=60).stdout.strip(), (shared / "friends.txt").read_text().strip(); say(told == wanted, "friends have the same keys, signs and cities as on Windows" + ("" if told == wanted else ": " + told))
place = pathlib.Path(tempfile.mkdtemp()) / "It's $HOME `x`"; (place / "bin").mkdir(parents=True); fake = place / "bin/claude"; fake.write_text('#!/bin/sh\npwd; printf "%s\\n" "$@"; cat "$3/notes.md"\n'); fake.chmod(0o755)
(place / ".zshrc").write_text('path=("$HOME/bin" $path)\n')
carried = subprocess.run([program, "--carry", str(place)], capture_output=True, text=True, timeout=60).stdout.strip(); run = subprocess.run([carried], capture_output=True, text=True, timeout=30, env={**os.environ, "HOME": str(place), "ZDOTDIR": str(place), "TERM": "xterm"})
say(str(place) in run.stdout and "Read the notes of my last chat first:" in run.stdout and run.stdout.strip().endswith("It's a note") and oct(pathlib.Path(carried).parent.stat().st_mode)[-3:] == "700", "a new chat opens in the project with the notes: " + (run.stdout + run.stderr)[-500:])

say(ended(ask()) == "", "without Kavra the question stays in the terminal")
app = subprocess.Popen([program, "-door", "YES", "-toured", "YES", "-agreed", "1", "-greetOn", "NO", "-AppleLanguages", "(en)"])
say(until((door / "here").exists, 20), "Kavra waits for questions")
time.sleep(2)

hook = ask(); say(until(asked), "a question arrives"); time.sleep(2); photo("door.png"); answer({"allow": True})
said = ended(hook); say('"behavior":"allow"' in (said or ""), f"allowed: {said}"); say(not asked(), "and it is cleared away")
hook = ask(); until(asked); answer({"allow": False}); say('"behavior":"deny"' in (ended(hook) or ""), "refused")
hook = ask(); until(asked); answer({}); say(ended(hook) == "", "left to the terminal")
questions = [{"question": "Which one?", "header": "One", "multiSelect": False, "options": [{"label": "A", "description": ""}, {"label": "B", "description": ""}]}]
hook = ask(tool="AskUserQuestion", questions=questions); until(asked); answer({"answers": {"Which one?": "B"}})
said = json.loads(ended(hook) or "{}").get("hookSpecificOutput", {}).get("decision", {}); say(said.get("updatedInput") == {"questions": questions, "answers": {"Which one?": "B"}}, f"a question is answered: {said}")
say(ended(ask(env={"KAVRA_JOB": "1"}), 3) == "", "a job from the phone does not ask here")

log = out / "log.jsonl"
row = lambda kind, part: json.dumps({"type": kind, "message": {"content": [part]}}) + "\n"
log.write_text(row("assistant", {"type": "tool_use", "name": "Edit", "id": "t1", "input": {"file_path": "/x/a.js", "old_string": "a", "new_string": "b"}}))
hook = ask(tool="Edit", transcript=log, file_path="/x/a.js", old_string="a", new_string="b"); until(asked); time.sleep(2.5); say(hook.poll() is None, "a question stays while nobody answers")
with log.open("a") as file: file.write(row("user", {"type": "tool_result", "tool_use_id": "t1", "content": "ok"}))
say(ended(hook) == "" and not asked(), "an answer in the terminal closes it here")
hook = ask("sleep 6 && echo 'it works'"); until(asked); time.sleep(1); other = subprocess.Popen(["/bin/sleep", "6"]); time.sleep(3); say(hook.poll() is None, "another program of Claude Code does not close it")
command = subprocess.Popen(["/bin/zsh", "-c", "true && eval 'sleep 6 && echo '\"'\"'it works'\"'\"''"]); say(ended(hook, 5) == "", "a command allowed in the terminal closes it too"); command.kill()
hook = ask(); until(asked); hook.kill(); hook.wait(); say(until(lambda: not asked(), 4), "a question whose Claude Code is gone disappears")
hook = ask(); until(asked); app.terminate(); app.wait(); say(ended(hook, 6) == "", "when Kavra ends, the question stays in the terminal")

app = subprocess.Popen([program, "-toured", "NO", "-agreed", "1", "-AppleLanguages", "(en)"]); time.sleep(5); photo("tour.png"); app.kill()
app = subprocess.Popen([program, "-toured", "YES", "-agreed", "0", "-AppleLanguages", "(tr)"]); time.sleep(5); photo("terms.png"); app.kill()
app = subprocess.Popen([program, "--why", "-AppleLanguages", "(tr)"]); time.sleep(5); photo("why.png"); press = subprocess.run(["osascript", "-e", 'tell application "System Events" to key code 36'], capture_output=True, text=True, timeout=60); time.sleep(2); photo("why-screen.png"); app.kill()
# An older Kavra finds this one on a small GitHub, takes its place and starts again.
image = pathlib.Path(__file__).resolve().parent / "build/Kavra-mac.dmg"
data, desk = image.read_bytes(), out.parent / "update"
shutil.rmtree(desk, ignore_errors=True); desk.mkdir(); mount = desk / "image"; mount.mkdir()
subprocess.run(["hdiutil", "attach", image, "-nobrowse", "-readonly", "-mountpoint", mount], check=True, stdout=subprocess.DEVNULL)
old = desk / "Kavra.app"; subprocess.run(["ditto", mount / "Kavra.app", old], check=True); subprocess.run(["hdiutil", "detach", mount, "-force"], check=True, stdout=subprocess.DEVNULL); mount.rmdir()
def version():  # For a moment, between the old one and the new one, there is none.
    try: return plistlib.loads((old / "Contents/Info.plist").read_bytes())["CFBundleShortVersionString"]
    except FileNotFoundError: return ""
new, about = version(), plistlib.loads((old / "Contents/Info.plist").read_bytes()); about["CFBundleShortVersionString"] = "0.0.1"
(old / "Contents/Info.plist").write_bytes(plistlib.dumps(about)); subprocess.run(["codesign", "--force", "--sign", "-", old], check=True)
right, there = [False], [False]
class GitHub(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        digest = hashlib.sha256(data).hexdigest()
        body = (data if right[0] else data[:-1] + b"x") if self.path == "/file" else json.dumps({"tag_name": "v" + (new if there[0] else "0.0.1"), "body": "## English\n\n- New things\n", "assets": [
            {"name": "Kavra-mac.dmg", "digest": "sha256:" + digest, "browser_download_url": f"http://127.0.0.1:{self.server.server_port}/file"}]}).encode()
        self.send_response(200); self.send_header("Content-Length", str(len(body))); self.end_headers(); self.wfile.write(body)
    def log_message(self, *_): pass
github = http.server.ThreadingHTTPServer(("127.0.0.1", 0), GitHub); threading.Thread(target=github.serve_forever, daemon=True).start()
def start(*more): return subprocess.Popen([old / "Contents/MacOS/Kavra", "-toured", "YES", *([] if "-greetOn" in more else ["-greetOn", "NO"]), "-agreed", "1", "-AppleLanguages", "(en)", "-releases", f"http://127.0.0.1:{github.server_port}/latest", *more])
def running(): return subprocess.run(["pgrep", "-f", str(old) + "/Contents/MacOS/Kavra"], capture_output=True, text=True).stdout.split()
# Copies of other apps: macOS may ask first, and nothing may freeze while it waits for an answer.
def read(name):
    try: return (out / name).read_text()
    except OSError: return ""
def key(code): subprocess.run(["osascript", "-e", f'tell application "System Events" to key code {code}'], capture_output=True, timeout=30)
print("macOS", subprocess.run(["sw_vers", "-productVersion"], capture_output=True, text=True).stdout.strip())
def windows():
    told = subprocess.run(["osascript", "-e", 'tell application "System Events" to count windows of process "Kavra"'], capture_output=True, text=True, timeout=30).stdout.strip()
    return int(told) if told.isdigit() else 0
def copy(text): subprocess.run(["pbcopy"], input=text, text=True)
def moving(what): stuck, still = map(float, (read("pulse.txt") or "99 0").split()); say(stuck < 1.5, f"{what} freezes nothing: stuck for {stuck} seconds at most, the Mac itself for {still}, {read('clips.txt')}, while opening {read('opening.txt')}")
for asks in [False, True]:
    for name in ["pulse.txt", "clips.txt"]: (out / name).unlink(missing_ok=True)
    if asks: subprocess.run(["defaults", "write", "com.ramazan.kavra", "EnablePasteboardPrivacyDeveloperPreview", "-bool", "yes"])
    # The program of macOS that finds icons may be slow, above all on a Mac that has just started. Held still, it shows whether Kavra waits for it.
    subprocess.run(["pkill", "-STOP", "-x", "iconservicesagent"]); copy("copied before"); app = start("--live", str(out), "--try-clips"); time.sleep(9); photo("clips-ask.png"); moving("the question before the copies"); key(36); time.sleep(4)
    if asks: moving("a question of macOS whose icon does not come"); subprocess.run(["pkill", "-CONT", "-x", "iconservicesagent"]); some = windows(); came = until(lambda: windows() > some, 60); time.sleep(2); photo("clips-macos.png"); say(came, "once the icon is there, macOS asks"); moving("a question of macOS"); key(36); time.sleep(3)
    say("copied before" in read("clips.txt"), "the copy that was there is in the list: " + read("clips.txt"))
    copy("copied in another app"); time.sleep(4); photo(f"clips-{'held' if asks else 'free'}.png"); moving("a new copy")
    if asks: say(read("clips.txt").startswith("asks"), "macOS is not made to ask at every copy: " + read("clips.txt"))
    else: say("copied in another app" in read("clips.txt"), "a new copy arrives: " + read("clips.txt"))
    if read("stuck.txt"): print("STUCK IN"); print("\n".join(line for line in read("stuck.txt").splitlines()[:140] if "+" in line or "Thread_" in line)); (out / "stuck.txt").rename(out / f"stuck-{'asks' if asks else 'free'}.txt")
    subprocess.run(["pkill", "-CONT", "-x", "iconservicesagent"]); app.kill(); app.wait(); subprocess.run(["defaults", "delete", "com.ramazan.kavra", "clipsOn"], capture_output=True)
subprocess.run(["defaults", "delete", "com.ramazan.kavra", "EnablePasteboardPrivacyDeveloperPreview"], capture_output=True)
subprocess.run(["open", "x-apple.systempreferences:com.apple.preference.security?Privacy_Pasteboard"]); time.sleep(6); photo("clips-settings.png"); subprocess.run(["killall", "System Settings"], capture_output=True)
# Without a phone a cloud waits for the week that is over, until somebody opens it.
logs = pathlib.Path.home() / ".claude/projects/kavra-check"; logs.mkdir(parents=True, exist_ok=True); before = (datetime.datetime.now().astimezone() - datetime.timedelta(days=7)).replace(hour=12)
(logs / "w.jsonl").write_text(json.dumps({"type": "assistant", "sessionId": "w", "cwd": "/x/shop", "timestamp": before.isoformat(), "requestId": "r", "message": {"id": "w", "role": "assistant", "content": [], "usage": {"input_tokens": 420000, "output_tokens": 9000}}}) + "\n")
subprocess.run(["defaults", "write", "com.ramazan.kavra", "weekTold", "2000-01-03"]); (out / "live.txt").unlink(missing_ok=True); app = start("--live", str(out))
def cloud():
    try: return (out / "live.txt").read_text().strip().splitlines()[-1].split("cloud ")[1].split(",")[0]
    except (OSError, IndexError): return ""
say(until(lambda: cloud().startswith("20"), 60), "without Telegram a cloud waits under the notch: " + cloud()); time.sleep(14); photo("cloud.png"); say(cloud().startswith("20"), "and it does not go away by itself")
app.kill(); app.wait(); (out / "live.txt").unlink(missing_ok=True); app = start("--live", str(out)); say(until(lambda: cloud().startswith("20"), 40), "not even when Kavra starts again"); time.sleep(2)
# A real click where the picture shows the cloud, in the middle of the screen.
click = "ObjC.import('CoreGraphics'); const at = $.CGPointMake($.CGDisplayBounds($.CGMainDisplayID()).size.width / 2, 105); for (const kind of [5, 1, 2]) { $.CGEventPost(0, $.CGEventCreateMouseEvent(null, kind, at, 0)); delay(0.2) }"
pressed = subprocess.run(["osascript", "-l", "JavaScript", "-e", click], capture_output=True, text=True, timeout=30); print("click", pressed.returncode, pressed.stderr.strip())
say(until(lambda: cloud() == "none", 30), "a click opens it, and only then it is gone"); time.sleep(4); photo("cloud-open.png"); app.kill(); app.wait(); shutil.rmtree(logs); subprocess.run(["killall", "Preview"], capture_output=True)
# It greets once, and not again in the same part of the day.
def greets():
    (out / "live.txt").unlink(missing_ok=True); app = start("-greetOn", "YES", "--live", str(out)); seen = until(lambda: "mode greet" in read("live.txt"), 25); time.sleep(2 if seen else 0); photo("greet.png") if seen else None; app.kill(); app.wait(); return seen
subprocess.run(["defaults", "delete", "com.ramazan.kavra", "greeted"], capture_output=True); say(greets(), "whoever comes back is greeted"); say(not greets(), "but only once in each part of the day")
# The city: a project that somebody works on is a house, and the window is used like a person does it.
shop = pathlib.Path.home() / "kavra-shop"; (shop / ".git").mkdir(parents=True, exist_ok=True); (shop / "web").mkdir(exist_ok=True); logs.mkdir(parents=True, exist_ok=True); noon = datetime.datetime.now().astimezone()
def line(kind, ago, message): return json.dumps({"type": kind, "sessionId": "c1ty-0001", "cwd": str(shop / "web"), "timestamp": (noon - ago).isoformat(), "requestId": message.get("id", ""), "message": message}) + "\n"
usage = {"input_tokens": 420000, "output_tokens": 9000}
(logs / "c1ty-0001.jsonl").write_text("".join(line("user", datetime.timedelta(days=day, minutes=5), {"content": "Build a shop <b>with</b> a cart"}) + line("assistant", datetime.timedelta(days=day, minutes=4), {"id": f"c{day}", "stop_reason": "end_turn", "content": [], "usage": usage}) for day in [40, 9, 2, 0]))
for name in ["city.json", "city-look.json"]: (door.parent / name).unlink(missing_ok=True)
fake = pathlib.Path.home() / "kavra-bin"; fake.mkdir(exist_ok=True); (fake / "claude").write_text('#!/bin/sh\n{ pwd; printf "%s\\n" "$@"; } > "$HOME/kavra-bin/said.txt"\n'); (fake / "claude").chmod(0o755)
zshrc = pathlib.Path.home() / ".zshrc"; kept = zshrc.read_text() if zshrc.exists() else None; zshrc.write_text((kept or "") + '\npath=("$HOME/kavra-bin" $path)\n')
for name in ["friends.json", "friends.old"]: (door.parent / name).unlink(missing_ok=True)
pals = subprocess.Popen(["node", str(shared / "pal.mjs"), "9446"])
def pal(what, body=""):
    with urllib.request.urlopen(urllib.request.Request("http://127.0.0.1:9446/pal/" + what, data=body.encode(), method="POST"), timeout=10) as answer: return json.loads(answer.read())
app = start("--live", str(out), "--try-city", "-cityWait", "60", "-relay", "http://127.0.0.1:9446", "-friendsWait", "2")
web = lambda: sum(int(line.split()[0]) for line in subprocess.run("ps -axo rss,comm | grep -i -e Kavra.app -e WebKit | grep -v grep", shell=True, capture_output=True, text=True).stdout.splitlines()) // 1024
def page(script):
    (out / "city.txt").unlink(missing_ok=True); (out / "city.new").write_text(script); (out / "city.new").rename(out / "city.js")
    return read("city.txt") if until(lambda: (out / "city.txt").exists(), 15) else "no answer"
house = f"[data-house='{shop}']"
say(until(lambda: page(f"document.querySelectorAll(\"{house}\").length") == "1", 60), "the project is a house in the city: " + page("[...document.querySelectorAll('[data-house]')].map(one => one.dataset.house).join()"))
page(f"document.querySelector(\"{house}\").dispatchEvent(new MouseEvent('click', {{ bubbles: true }})), 1"); story = page("document.querySelector('.story').innerText"); say("4 days" in story and "4 jobs" in story and "Build a shop <b>with</b> a cart" in story, "its story goes back to before Kavra was there: " + story.replace("\n", " "))
looks = lambda: json.loads((door.parent / "city-look.json").read_text())["all"].get(str(shop), {})
time.sleep(1); print("the city takes", web(), "MB"); photo("city.png"); page("document.querySelector('[data-set=shaperound]').click(), document.querySelector('[data-set=roofgarden]').click(), document.querySelector('#flag').click(), 1"); say(until(lambda: looks().get("shape") == "round" and looks().get("flag")), f"what the person chooses is kept: {looks()}"); time.sleep(1); photo("city-made.png")
page("document.querySelector('#share').click(), document.querySelector('#make').click(), 1"); picture = lambda: list((pathlib.Path.home() / "Pictures").glob("Kavra city *.png")); say(until(lambda: picture(), 15), "its picture is in Pictures"); time.sleep(3)
for one in picture(): shutil.copy(one, out / "city-shared.png"); one.unlink()
subprocess.run(["killall", "Preview"], capture_output=True)
answer = page("window.webkit.messageHandlers.kavra.postMessage({ name: 'town', wish: { open: '/etc' } }), fetch('https://example.com').then(() => document.title = 'out', () => document.title = 'shut'), location.href = 'https://example.com', 1"); time.sleep(3); shut = page("document.title + ' ' + location.href"); say(shut == "shut about:blank" and not (fake / "said.txt").exists(), "the page cannot leave, load anything, or open a folder that is no house: " + shut)
# Friends: the other one is shared/pal.mjs.
onpage = lambda what: page(f"document.querySelectorAll(\"{what}\").length") not in ("0", "no answer"); friends = door.parent / "friends.json"; before = (door.parent / "city-look.json").read_bytes()
say(not pal("log") and not friends.exists(), "without friends nothing goes to the server"); page("document.querySelector('#people').click(), 1"); time.sleep(1); photo("friends-start.png"); page("document.querySelector('#me').value = 'Ann', document.querySelector('#begin').click(), 1")
say(until(lambda: onpage("#invite"), 20), "a name for the friends"); page("document.querySelector('#invite').click(), 1"); until(lambda: onpage("[data-copy]"), 20); page("document.querySelector('[data-copy]').click(), 1"); time.sleep(1); photo("friends-link.png"); link = subprocess.run(["pbpaste"], capture_output=True, text=True).stdout
say(re.search(r"/friend/#[\w-]{43}$", link), "a link for a friend, and a click copies it"); say(until(lambda: link and pal("join", link) == "Ann", 20), "the friend opens it"); say(until(lambda: onpage(".signs"), 40), "the friend is here"); time.sleep(1); photo("friends-signs.png"); signs = page("document.querySelector('.signs').innerText")
say(signs == pal("signs"), "both see the same four signs: " + signs); time.sleep(5); say(pal("seen") is None, "and before a yes nobody sees anything"); page("document.querySelector('[data-yes]').click(), 1"); say(until(lambda: pal("seen"), 40), "after it the friend sees the city"); seen = pal("seen") or {"houses": []}
say(seen.get("who") == "Ann" and any(card["j"] == 4 for card in seen["houses"]) and not re.search("shop|cart|users", json.dumps(seen), re.I), "with its houses, but without names, folders or words: " + json.dumps(seen))
card = lambda x, y, **more: {"n": "", "o": False, "x": x, "y": y, "s": 0, "r": 0, "w": 1, "l": 0, "f": False, "j": 9, "d": 4, "t": 0, "a": int(time.time()), **more}
pal("city", json.dumps({"at": int(time.time()), "who": "Pal", "name": "", "day": noon.strftime("%Y-%m-%d"), "week": [1, 0, 4, 2, 0, 3, 5], "tokens": 7400000, "houses": [card(1, 1, o=True, w=2), card(2, 1, s=2, r=3, j=150, d=20, t=5), card(4, 1, n="<img src=x onerror=alert(1)>", s=4, r=1, j=60, f=True), card(1, 4, s=3, r=4, w=4, j=30, l=2), card(200, 9), card(5, 5, s=99, r=99)]}))
say(until(lambda: onpage("button[data-friend]"), 40), "his city arrives"); time.sleep(1); photo("friends.png"); page("document.querySelector('button[data-friend]').click(), 1"); say(until(lambda: page("document.querySelectorAll('[data-house]').length") == "5", 20), "and stands on the map"); time.sleep(1); photo("friends-city.png")
aside = page("document.querySelector('aside').innerText"); say("5 jobs today, 15 in seven days" in aside and not onpage("img"), "with what he did: " + aside.replace("\n", " ")[:200])
page("document.querySelector('#open-names').click(), 1"); say(until(lambda: "kavra-shop" in json.dumps(pal("seen")), 40), "names only if the person wants it"); say((door.parent / "city-look.json").read_bytes() == before, "a visit changes nothing in the own city")
say(oct(friends.stat().st_mode)[-3:] == "600", "nobody else on this Mac may read the keys"); say(all((size - 28) % 1024 == 0 and not plain for _, size, plain in pal("boxes")) and not any("authorization" in heads for _, _, heads in pal("log")), "the server sees neither who it is nor what is in it")
page("document.querySelector('#remove').click(), document.querySelector('#remove').click(), 1"); say(until(lambda: pal("seen") is None, 40), "whoever is removed sees nothing any more"); say(until(lambda: onpage(house), 20), "and the own city is back"); page("document.querySelector('#back').click(), 1"); time.sleep(1)
page(f"document.querySelector(\"{house}\").dispatchEvent(new MouseEvent('click', {{ bubbles: true }})), 1"); time.sleep(1)
page("document.querySelector('#open').click(), 1"); say(until(lambda: (fake / "said.txt").exists(), 30), "one click goes on where the work stopped"); time.sleep(1); said = (fake / "said.txt").read_text().split("\n") if (fake / "said.txt").exists() else []; say(said[:3] == [str(shop / "web"), "--resume", "c1ty-0001"], f"with the same chat, in the same folder: {said}"); photo("city-on.png")
print("cost of the city:", subprocess.run("ps -axo rss,comm | grep -i -e Kavra.app -e WebKit | grep -v grep", shell=True, capture_output=True, text=True).stdout.strip())
subprocess.run(["open", "-a", "Finder"]); say(until(lambda: page("1") == "no answer", 100), "when somebody goes on elsewhere, the city closes by itself"); time.sleep(3); print("without the city", web(), "MB")
app.kill(); app.wait(); subprocess.run(["killall", "Terminal"], capture_output=True); shutil.rmtree(logs); shutil.rmtree(shop); shutil.rmtree(fake); zshrc.write_text(kept) if kept is not None else zshrc.unlink()
pals.kill()
for name in ["city.json", "city-look.json", "friends.json"]: (door.parent / name).unlink(missing_ok=True)
# Nothing new when it starts, and a while later there is.
def mode():
    try: return (out / "live.txt").read_text().strip().splitlines()[-1].split()[2].strip(",")
    except OSError: return ""
(out / "live.txt").unlink(missing_ok=True); app = start("-lookEvery", "3", "--live", str(out)); time.sleep(10); say(mode() == "closed", "without a new version it stays quiet: " + mode())
there[0] = True; say(until(lambda: mode() == "news", 25), "a new version is told while Kavra runs: " + mode()); app.kill(); app.wait()
app = start(); time.sleep(9); photo("news.png"); app.kill(); app.wait()
app = start("--update"); time.sleep(12); say(app.poll() is None and version() == "0.0.1", "a changed file is not installed"); app.kill(); app.wait()
right[0] = True; app = start("--update")
say(ended_app(app, 60) and until(lambda: version() == new), f"the update takes the old one's place: {version()}")
say(until(lambda: running() and str(app.pid) not in running(), 20), "and Kavra starts again"); time.sleep(3)
say(until(lambda: [file.name for file in desk.iterdir()] == ["Kavra.app"], 5), "nothing is left behind: " + ", ".join(file.name for file in desk.iterdir()))
for one in running(): subprocess.run(["kill", one])

print(f"{bad} FAILED" if bad else "ALL OK"); sys.exit(bool(bad))
