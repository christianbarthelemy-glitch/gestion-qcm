import re, subprocess, threading, time, functools, http.server, os
import uiautomator2 as u2
D="apps/concepteur/dist"
h=open(D+"/index.html").read()
open(D+"/essai.html","w").write(h.replace("<head>","<head><script src='/mock.js'></script>",1))
open(D+"/mock.js","w").write(open("provisoire/mock.js").read())
class H(http.server.SimpleHTTPRequestHandler):
    def log_message(self,*a): pass
threading.Thread(target=http.server.ThreadingHTTPServer(("0.0.0.0",8000),functools.partial(H,directory=D)).serve_forever,daemon=True).start()
adb=lambda *a: subprocess.run(["adb",*a],capture_output=True,text=True).stdout
print(adb("shell","pm list packages | grep -i -e webview -e chrome"))
shell="org.chromium.webview_shell" in adb("shell","pm list packages")
adb("shell","settings put global hide_error_dialogs 1; cmd uimode night yes; cmd uimode night no")
if not shell:
    adb("shell","echo 'chrome --disable-fre --no-first-run --no-default-browser-check' > /data/local/tmp/chrome-command-line; am set-debug-app --persistent com.android.chrome; appops set com.android.chrome POST_NOTIFICATION deny; pm grant com.android.chrome android.permission.POST_NOTIFICATIONS")
paquet="org.chromium.webview_shell" if shell else "com.android.chrome"
d=u2.connect()
os.makedirs("captures",exist_ok=True)
T="Ouvrir une ou plusieurs"
def cdp():
    import json, urllib.request, websocket
    adb("forward","tcp:9222","localabstract:chrome_devtools_remote")
    pages=json.load(urllib.request.urlopen("http://localhost:9222/json"))
    p=[x for x in pages if "essai.html" in x["url"]][0]
    w=websocket.create_connection(p["webSocketDebuggerUrl"],suppress_origin=True,timeout=10)
    w.send(json.dumps({"id":1,"method":"Accessibility.getFullAXTree"}))
    while True:
        r=json.loads(w.recv())
        if r.get("id")==1: break
    w.close()
    return [(n["ignored"],n.get("role",{}).get("value")) for n in r["result"]["nodes"] if T in str(n.get("name",{}).get("value"))]
for n,v in enumerate(["sansrole","sanstab","corps","bloc","absolu","tard","rattache","montre","sansrole","sansrole&sanstab","corps&sansrole"]):
    adb("shell","am","force-stop",paquet)
    adb("shell",f"am start -a android.intent.action.VIEW -d 'http://10.0.2.2:8000/essai.html?{v}' {paquet}")
    try:
        assert d(text="Questions").wait(timeout=40),"page absente"
        if v!="grand": d(textContains="Bases et domaines",classNameMatches=".*Button").click(timeout=10)
        time.sleep(1); d(text="Ouvrir…").click(timeout=10); time.sleep(4)
        a=T in d.dump_hierarchy()
        d.screenshot(f"captures/{n}-{v}.png")
        try: c=cdp()
        except Exception as e: c=repr(e)[:150]
        print("RESULTAT",v,"visible" if a else "ABSENT","| moteur :",c,"| ensuite :",T in d.dump_hierarchy(),flush=True)
    except Exception as e:
        d.screenshot(f"captures/{n}-{v}.png")
        print("RESULTAT",v,"erreur",repr(e)[:200],re.findall(r'text="([^"]+)"',d.dump_hierarchy())[:15],flush=True)
