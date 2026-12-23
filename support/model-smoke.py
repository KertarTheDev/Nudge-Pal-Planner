"""Exercise a disposable approval, RustE streaming and a staged write."""
import json, os, pty, re, select, subprocess, sys, tempfile, threading
from http.server import BaseHTTPRequestHandler, HTTPServer

class Fixture(BaseHTTPRequestHandler):
    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        assert body["model"] == "fixture" and body["tools"]
        tool = body["messages"][-1]["role"] != "tool"
        delta = {"content":"Ready to save."}
        if tool:
            delta = {"tool_calls":[{"index":0,"id":"call_1","type":"function",
                "function":{"name":"add","arguments":json.dumps({"kind":"T","title":"Fictional test","estimate_min":15})}}]}
        self.send_response(200)
        self.send_header("Content-Type","text/event-stream")
        self.end_headers()
        for action,reason in [(delta,None),({}, "tool_calls" if tool else "stop")]:
            chunk = {"choices":[{"index":0,"delta":action,"finish_reason":reason}]}
            self.wfile.write(b"data: "+json.dumps(chunk).encode()+b"\n\n")
        trailer = {"choices":[{"index":0,"delta":{"role":"assistant"},"finish_reason":reason}],
                   "usage":{"prompt_tokens":130,"completion_tokens":30}}
        self.wfile.write(b"data: "+json.dumps(trailer).encode()+b"\n\n")
        self.wfile.write(b"data: [DONE]\n\n")

with tempfile.TemporaryDirectory() as root, HTTPServer(("127.0.0.1",0),Fixture) as server:
    threading.Thread(target=server.serve_forever,daemon=True).start()
    master, child = pty.openpty()
    path = root+"/private"
    env = dict(PATH=os.environ["PATH"],XDG_STATE_HOME=root+"/state",
        NUDGEPAL_MODEL="fixture",NUDGEPAL_URL="http://127.0.0.1:%d/v1"%server.server_port)
    with subprocess.Popen([sys.argv[1],"init",path],stdin=child,stdout=child,stderr=child,env=env) as proc:
        try:
            os.write(master,b"Add fictional test\n")
            buf = b""
            for pattern,response in [(b"Type (approve [0-9a-f]+): ",None),(b"/confirm or /cancel",b"/confirm"),(b"Saved",b"/exit")]:
                while not (match:=re.search(pattern,buf)):
                    if not select.select([master],[],[],8)[0]:
                        raise RuntimeError(buf[-500:])
                    buf+=os.read(master,4096)
                os.write(master,(response or match[1])+b"\n")
            assert proc.wait(timeout=5)==0
            saved = open(path+"/data/tasks.md").read()
            assert "Fictional test" in saved and "- estimate_min: 15" in saved
        finally:
            proc.kill()
