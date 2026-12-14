#!/usr/bin/env python3
"""S2 probe: drive a language server over stdio and time its answers.

usage: probe.py <config.json>   ($VARS in the config are taken from the environment)
config: {"cmd": [...], "root": "...", "file": "...", "language": "swift",
         "init_options": {...},
         "completion": [line, col], "hover": [line, col], "definition": [line, col],
         "expect_completion": ["isEmpty"], "wait_diagnostics": 60}
Lines and columns are 0-based. Prints one JSON object of measurements.
"""
import json, os, subprocess, sys, threading, time

cfg = json.loads(os.path.expandvars(open(sys.argv[1]).read()))
t0 = time.monotonic()
proc = subprocess.Popen(cfg["cmd"], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                        stderr=open(cfg.get("stderr", os.devnull), "w"), cwd=cfg["root"],
                        env={**os.environ, **cfg.get("env", {})})
lock = threading.Condition()
responses, notes = {}, []
peak = [0]


def rss_tree(pid):
    out = subprocess.run(["ps", "-A", "-o", "pid=,ppid=,rss="], capture_output=True, text=True).stdout
    rows = [tuple(int(x) for x in l.split()) for l in out.splitlines() if l.strip()]
    kids, total, todo = {}, 0, [pid]
    for p, pp, r in rows:
        kids.setdefault(pp, []).append((p, r))
    mine = {p: r for p, _, r in rows}
    total = mine.get(pid, 0)
    while todo:
        for p, r in kids.get(todo.pop(), []):
            total += r
            todo.append(p)
    return total // 1024


def sampler():
    while proc.poll() is None:
        peak[0] = max(peak[0], rss_tree(proc.pid))
        time.sleep(0.25)


def reader():
    f = proc.stdout
    while True:
        headers = {}
        while True:
            line = f.readline()
            if not line:
                return
            line = line.decode().strip()
            if not line:
                break
            k, v = line.split(":", 1)
            headers[k.lower()] = v.strip()
        body = json.loads(f.read(int(headers["content-length"])))
        with lock:
            if "id" in body and "method" not in body:
                responses[body["id"]] = (time.monotonic(), body)
            elif "id" in body:  # a request from the server: answer null
                send({"jsonrpc": "2.0", "id": body["id"], "result": None})
            else:
                notes.append((time.monotonic(), body))
            lock.notify_all()


def send(msg):
    data = json.dumps(msg).encode()
    proc.stdin.write(b"Content-Length: %d\r\n\r\n" % len(data) + data)
    proc.stdin.flush()


nid = [0]


def request(method, params, timeout=120):
    nid[0] += 1
    i = nid[0]
    start = time.monotonic()
    send({"jsonrpc": "2.0", "id": i, "method": method, "params": params})
    with lock:
        lock.wait_for(lambda: i in responses or proc.poll() is not None, timeout)
    if i not in responses:
        return None, time.monotonic() - start
    at, body = responses[i]
    return body, at - start


threading.Thread(target=reader, daemon=True).start()
threading.Thread(target=sampler, daemon=True).start()
root_uri = "file://" + cfg["root"]
file_uri = "file://" + cfg["file"]
caps = {"textDocument": {"completion": {"completionItem": {"snippetSupport": False}},
                         "hover": {"contentFormat": ["markdown", "plaintext"]},
                         "publishDiagnostics": {}, "definition": {},
                         "diagnostic": {}},
        "window": {"workDoneProgress": True}}
out = {"server": cfg["cmd"][0]}
res, dt = request("initialize", {"processId": os.getpid(), "rootUri": root_uri, "capabilities": caps,
                                 "workspaceFolders": [{"uri": root_uri, "name": "w"}],
                                 "initializationOptions": cfg.get("init_options", {})}, 300)
out["initialize_s"] = round(dt, 2)
send({"jsonrpc": "2.0", "method": "initialized", "params": {}})
send({"jsonrpc": "2.0", "method": "textDocument/didOpen", "params": {"textDocument": {
    "uri": file_uri, "languageId": cfg["language"], "version": 1, "text": open(cfg["file"]).read()}}})
doc = {"uri": file_uri}


def pos(p):
    return {"textDocument": doc, "position": {"line": p[0], "character": p[1]}}


# completion: retry until the expected names show up (the server may still be loading)
deadline = time.monotonic() + cfg.get("completion_deadline", 240)
attempts = 0
while True:
    attempts += 1
    res, dt = request("textDocument/completion", pos(cfg["completion"]))
    items = []
    if res and res.get("result"):
        r = res["result"]
        items = r["items"] if isinstance(r, dict) else r
    labels = [i.get("filterText") or i["label"] for i in items]
    hit = all(any(e in l for l in labels) for e in cfg.get("expect_completion", []))
    if hit or time.monotonic() > deadline:
        break
    time.sleep(1)
out["first_completion_s_since_spawn"] = round(time.monotonic() - t0, 2)
out["completion_attempts"] = attempts
out["completion_ok"] = hit
out["completion_count"] = len(items)
out["completion_sample"] = labels[:8]
res, dt = request("textDocument/completion", pos(cfg["completion"]))
out["warm_completion_ms"] = round(dt * 1000)
res, dt = request("textDocument/hover", pos(cfg["hover"]))
hv = (res or {}).get("result") or {}
c = hv.get("contents", "")
out["hover_ms"] = round(dt * 1000)
out["hover"] = (c.get("value") if isinstance(c, dict) else str(c))[:160]
res, dt = request("textDocument/definition", pos(cfg["definition"]))
d = (res or {}).get("result")
d = d[0] if isinstance(d, list) and d else d
out["definition_ms"] = round(dt * 1000)
out["definition"] = (d or {}).get("uri", (d or {}).get("targetUri", "none")).replace(root_uri, ".") + ":" + str(
    ((d or {}).get("range") or (d or {}).get("targetRange") or {}).get("start", {}).get("line"))
# diagnostics: pull if the server offers it, else the last push for the file
dl = time.monotonic() + cfg.get("diag_wait", 0)
while True:
    res, dt = request("textDocument/diagnostic", {"textDocument": doc}, 120)
    if (res and res.get("result") and res["result"].get("items")) or time.monotonic() > dl:
        break
    time.sleep(1)
diags = None
if res and "result" in res and res["result"]:
    diags = res["result"].get("items", [])
    out["diagnostics_via"] = "pull"
else:
    with lock:
        pushed = [n for _, n in notes if n.get("method") == "textDocument/publishDiagnostics"
                  and n["params"]["uri"] == file_uri]
    diags = pushed[-1]["params"]["diagnostics"] if pushed else []
    out["diagnostics_via"] = "push"
out["diagnostics_ms"] = round(dt * 1000)
out["diagnostics"] = [f'{x.get("severity")}:{x["range"]["start"]["line"]}:{x["message"][:90]}' for x in diags][:6]
out["diagnostics_count"] = len(diags)
time.sleep(cfg.get("settle", 2))
with lock:
    out["pushed"] = [(n["params"]["uri"].split("/")[-1], len(n["params"]["diagnostics"])) for _, n in notes if n.get("method") == "textDocument/publishDiagnostics"][-5:]
    out["other_notes"] = sorted({n.get("method") for _, n in notes})
    out["logs"] = [n["params"]["message"][:300] for _, n in notes if n.get("method") == "window/logMessage" and n["params"].get("type", 4) <= 2][:8]
out["rss_now_mb"] = rss_tree(proc.pid)
out["procs"] = subprocess.run(["ps","-A","-o","rss=,comm="],capture_output=True,text=True).stdout.count("sourcekit")
out["server_rss_mb"] = [int(l.split()[0])//1024 for l in subprocess.run(["ps","-A","-o","rss=,comm="],capture_output=True,text=True).stdout.splitlines() if l.strip().endswith("sourcekit-lsp")]
out["rss_peak_mb"] = peak[0]
request("shutdown", None, 20)
send({"jsonrpc": "2.0", "method": "exit"})
try:
    proc.wait(10)
except Exception:
    proc.kill()
print(json.dumps(out, indent=1))
