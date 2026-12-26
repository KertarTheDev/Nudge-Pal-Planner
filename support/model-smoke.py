"""Exercise a disposable approval, RustE streaming and a staged write."""
import datetime, json, os, pty, re, select, subprocess, sys, tempfile, threading
from http.server import BaseHTTPRequestHandler, HTTPServer

stages = []
strategy_weeks = []
class Fixture(BaseHTTPRequestHandler):
    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        assert body["model"] == "fixture"
        if body.get("stream") is False:
            assert "tools" not in body
            content = body["messages"][1]["content"]
            if "scheduling constraints" in body["messages"][0]["content"]:
                project = re.search(r"PRJ-[0-9]+-[0-9]+", content)[0]
                choice = {"preferences":[{"id":project,"period":"evening"}],
                          "question":"When is the studio open?"}
            else:
                data=json.loads(content)
                assert "30-day outlook" in data["month"]
                stages.append(data["stage"])
                if data["stage"]=="strategy":
                    strategy_weeks.append(data["draft"])
                choice={"focus":[],"adjust":[]}
                if data["stage"]=="review":
                    assert data["draft"].count("# ")==7
                    target=re.search(r"(T-[0-9]+-[0-9]+) +Fictional test",data["draft"])[1]
                    choice["adjust"]=[{"id":target,"hours":"16:00-18:00"}]
            self.send_response(200)
            self.send_header("Content-Type","application/json")
            self.end_headers()
            self.wfile.write(json.dumps({"choices":[{"message":{"content":json.dumps(choice)}}]}).encode())
            return
        assert {t["function"]["name"] for t in body["tools"]} == {"read","add","edit","done","plan"}
        tool = body["messages"][-1]["role"] != "tool"
        request = body["messages"][1]["content"].split("Current request: ")[-1]
        if request == "offline" and not tool:
            self.send_error(503)
            return
        args = {"kind":"T","title":"Fictional test","estimate_min":15}
        if request == "offline":
            args["title"] = "Discard this proposal"
        elif request.startswith("Add task "):
            args = {"kind":"T","title":request[9:]}
        delta = {"content":"Ready to save."}
        if tool:
            delta = {"tool_calls":[{"index":0,"id":"call_1","type":"function",
                "function":{"name":"add","arguments":json.dumps(args)}}]}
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

    def run(message):
        return subprocess.run([sys.argv[1],"open",path,message],env=env,
                              capture_output=True,text=True,timeout=15)

    def head():
        return subprocess.check_output(["git","-C",path,"rev-parse","HEAD"])

    # The tool staged a write before the server failed. The host must discard it.
    old = head()
    result = run("offline")
    assert result.returncode and "currently unavailable" in result.stderr, result
    assert old == head() and "Discard this" not in open(path+"/data/tasks.md").read()
    assert "Saved." in run("Add task Buy suitcase").stdout and head() != old
    old = head()
    assert "Possible duplicate" in run("Add task Purchase luggage").stdout
    assert old == head()
    tomorrow = datetime.datetime.now(datetime.timezone.utc).date()+datetime.timedelta(days=1)
    assert run("/edit "+re.search(r"T-[0-9]+-[0-9]+",saved)[0]+" work_date "+str(tomorrow)).returncode==0
    assert run("/profile Evening=Studio first").returncode == 0
    assert run("/add PRJ Studio").returncode == 0
    old = head()
    result = run("/constraints review")
    assert "Prefer evening" in result.stdout and "When is the studio open?" in result.stdout, result
    assert head() == old
    result = subprocess.run([sys.argv[1],"open",path],env=env,input="/constraints review\n/confirm\n/exit\n",
                            capture_output=True,text=True,timeout=15)
    assert "Saved" in result.stdout and head() != old, result
    old = head()
    assert "preferred_windows: evening" in open(path+"/data/projects.md").read()
    result = subprocess.run([sys.argv[1],"open",path],env=env,
        input="/today\n/hour\n/now 5\n/horizon\n/preview tomorrow\n/profile Morning=high\n/preview tomorrow\n/exit\n",
        capture_output=True,text=True,timeout=20)
    assert result.stdout.count("16:00-16:15")==3, result
    assert stages == ["strategy","review"]*2, stages
    old=head()
    assert "Week " in run("/reconsider").stdout
    assert "16:00-16:15" in strategy_weeks[-1]
    assert "Week " in run("/rebuild").stdout
    assert strategy_weeks[-1]==""
    assert head()==old
    assert not os.path.exists(path+"/schedule")
    def baseline():
        return subprocess.check_output(["git","-C",path,"rev-parse","refs/heads/nudgepal-plans"])
    before_baseline=baseline()
    assert "Schedule history" in run("/plans").stdout
    assert "30-day outlook" in run("/plans 1 month").stdout
    assert "16:00-16:15" in run("/plans 1 day 2").stdout
    assert baseline()==before_baseline and head()==old
    old=head()
    server.shutdown()
    server.server_close()
    assert "currently unavailable" in run("Server down").stderr
    assert "Buy suitcase" in run("/list").stdout and old == head()
    assert "Kept the current plan" in run("/reconsider").stdout
    resumed=run("/preview tomorrow")
    assert "Previously reviewed" in resumed.stdout and "16:00-16:15" in resumed.stdout, resumed
    assert head()==old
    assert run("/adjust low 60").returncode==0
    assert "Previously reviewed" in run("/today").stdout
    assert run("/profile Morning=medium").returncode==0
    assert "no model review" in run("/preview tomorrow").stdout
    # Use an unusable state location without writing to it.
    env["XDG_STATE_HOME"]=path+"/data/tasks.md"
    previous=baseline()
    assert run("/add C Exhibit | date="+str(tomorrow)+" | start=14:00 | end=15:00").returncode==0
    assert "Exhibit" in run("/preview tomorrow").stdout
    assert baseline()!=previous and "Exhibit" in run("/plans 1 day 2").stdout
