"""Exercise the Windows schedule worker with a disposable DPAPI database."""
import ctypes as c
import json
import os
import nt
from pathlib import Path
import sqlite3
import subprocess
import sys
import tempfile
import time


class Blob(c.Structure):
    _fields_ = [("size", c.c_uint32), ("data", c.c_void_p)]


def transform(data, protect):
    buf = c.create_string_buffer(data)
    source = Blob(len(data), c.addressof(buf))
    dest = Blob()
    dll = c.windll.crypt32
    fn = dll.CryptProtectData if protect else dll.CryptUnprotectData
    if not fn(c.byref(source), None, None, None, None, 1, c.byref(dest)):
        raise c.WinError()
    try:
        return c.string_at(dest.data, dest.size)
    finally:
        c.windll.kernel32.LocalFree(c.c_void_p(dest.data))


def seal(value):
    return transform(json.dumps(value).encode(), True)


def smoke(exe, base):
    folder = base / "labs.orbyte.relay"
    folder.mkdir()
    project = base / "fixture"
    project.mkdir()
    (project / "check.js").write_text("console.log('worker-check-passed')")
    db = sqlite3.connect(folder / "relay.sqlite")
    db.executescript("""
        CREATE TABLE sessions(id TEXT PRIMARY KEY, data BLOB, status TEXT);
        CREATE TABLE jobs(id TEXT PRIMARY KEY, session TEXT, due INTEGER,
                          enabled INTEGER, data BLOB, claim TEXT, expires INTEGER);
    """)
    session = dict(id="s", root=nt._getfinalpathname(str(project)), title="Fixture", events=[],
                   provider="Ollama", model="demo", local=True, status="Ready")
    job = dict(id="j", session="s", interval=0, due=1, last=None, enabled=True,
               task=dict(kind="check", args=["node", "check.js"]),
               status="Scheduled", result="")
    db.execute("INSERT INTO sessions VALUES('s', ?, 'Ready')", (seal(session),))
    db.execute("INSERT INTO jobs VALUES('j','s',1,1,?,NULL,0)", (seal(job),))
    db.commit()
    marker = folder / "background.enabled"

    def launch():
        return subprocess.Popen(
            [str(exe), "--schedule-worker"], cwd=folder,
            env=dict(os.environ, LOCALAPPDATA=str(base)),
            creationflags=subprocess.CREATE_NO_WINDOW,
        )

    try:
        assert launch().wait(timeout=15) == 0
        assert db.execute("SELECT enabled FROM jobs").fetchone() == (1,)
        marker.touch()
        worker = launch()
        try:
            for _ in range(120):
                assert worker.poll() is None
                data = db.execute("SELECT data FROM jobs").fetchone()[0]
                report = json.loads(transform(data, False))
                if report["status"] in ("Passed", "Failed"):
                    break
                time.sleep(0.5)
            assert report["status"] == "Passed", report
            assert "worker-check-passed" in report["result"]
            assert not report["enabled"]
            assert launch().wait(timeout=15) == 0
        finally:
            marker.unlink(missing_ok=True)
            assert worker.wait(timeout=20) == 0
    finally:
        db.close()
    print("Passed disabled startup, headless Docker job, encrypted report, singleton and shutdown")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as temp:
        smoke(Path(sys.argv[1]).resolve(strict=True), Path(temp))
