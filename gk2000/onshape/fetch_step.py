"""Export build B Part Studios to STEP via the translation API (storeInDocument false) and download them.

Usage: fetch_step.py OUT_DIR [STUDIO ...] (default: all studios; OUT_DIR is created).
Credentials: ONSHAPE_ACCESS_KEY and ONSHAPE_SECRET in the env file $ONSHAPE_ENV (default ~/dev/onshape/.env)."""
import base64
import json
import os
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path

DID = "776e545ddacb1b3f77986fa4"
WID = "3c7c7fff2a708ae866d283cf"
BASE = "https://cad.onshape.com/api/v10"
STUDIOS = {
    "holders": "1f018fe5740a5f1e908a59b2",
    "io_plates": "e38aee700745d11edf26ada8",
    "speakers": "83fdef4609f099a1b2b5bd6a",
    "screen_stack": "ae49490a927ecfb81e99f25b",
    "docking": "2e4e56e885a829a8e57587e0",
    "shell": "28cff2dab7d966d3864464da",
}
FIRST_WAIT_S = 20
NEXT_WAIT_S = 15
MAX_POLLS = 6


def load_env(path: Path) -> dict[str, str]:
    env = {}
    for line in path.read_text().splitlines():
        if "=" in line and not line.lstrip().startswith("#"):
            k, v = line.split("=", 1)
            env[k.strip()] = v.strip().strip("'\"")
    return env


class Client:
    def __init__(self, key: str, secret: str):
        self.auth = "Basic " + base64.b64encode(f"{key}:{secret}".encode()).decode()
        self.calls = 0

    def request(self, method: str, url: str, body: dict | None = None, accept: str = "application/json") -> bytes:
        self.calls += 1
        data = json.dumps(body).encode() if body is not None else None
        req = urllib.request.Request(url, data=data, method=method)
        req.add_header("Authorization", self.auth)
        req.add_header("Accept", accept)
        if data is not None:
            req.add_header("Content-Type", "application/json")
        try:
            with urllib.request.urlopen(req, timeout=120) as resp:
                return resp.read()
        except urllib.error.HTTPError as e:
            msg = e.read()[:500].decode(errors="replace")
            print(f"HTTP {e.code} on {method} {url}: {msg}", file=sys.stderr)
            if e.code == 429:
                print(f"STOP: rate limited after {self.calls} calls", file=sys.stderr)
            raise SystemExit(f"calls used: {self.calls}")


def main() -> None:
    out = Path(sys.argv[1])
    out.mkdir(parents=True, exist_ok=True)
    names = sys.argv[2:] or list(STUDIOS)
    unknown = [n for n in names if n not in STUDIOS]
    if unknown:
        sys.exit(f"unknown studios {unknown}; known: {list(STUDIOS)}")
    env = load_env(Path(os.environ.get("ONSHAPE_ENV", "~/dev/onshape/.env")).expanduser())
    client = Client(env["ONSHAPE_ACCESS_KEY"], env["ONSHAPE_SECRET"])
    pending: dict[str, str] = {}
    for name in names:
        eid = STUDIOS[name]
        body = {
            "formatName": "STEP",
            "storeInDocument": False,
            "stepVersionString": "AP242",
            "grouping": True,
            "destinationName": name,
        }
        r = json.loads(client.request("POST", f"{BASE}/partstudios/d/{DID}/w/{WID}/e/{eid}/translations", body))
        print(name, r["id"], r.get("requestState"))
        pending[r["id"]] = name
    results: dict[str, str] = {}
    time.sleep(FIRST_WAIT_S)
    for poll in range(MAX_POLLS):
        listing = json.loads(client.request("GET", f"{BASE}/translations/d/{DID}?limit=20"))
        by_id = {it["id"]: it for it in listing.get("items", [])}
        missing = [tid for tid in pending if tid not in by_id]
        if missing:
            print("not in listing:", [pending[t] for t in missing], file=sys.stderr)
            for tid in missing:
                by_id[tid] = json.loads(client.request("GET", f"{BASE}/translations/{tid}"))
        for tid in list(pending):
            it = by_id.get(tid)
            if it is None:
                continue
            state = it.get("requestState")
            if state == "DONE":
                results[pending.pop(tid)] = it["resultExternalDataIds"][0]
            elif state == "FAILED":
                print("FAILED", pending.pop(tid), it.get("failureReason"), file=sys.stderr)
        print(f"poll {poll + 1}: done {sorted(results)}, pending {sorted(pending.values())}")
        if not pending or poll == MAX_POLLS - 1:
            break
        time.sleep(NEXT_WAIT_S)
    for name, fid in results.items():
        data = client.request("GET", f"{BASE}/documents/d/{DID}/externaldata/{fid}", accept="application/octet-stream")
        (out / f"{name}.step").write_bytes(data)
        print(name, len(data), "bytes")
    print("API calls used:", client.calls)


if __name__ == "__main__":
    main()
