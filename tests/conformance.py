"""Check public library behavior against the pinned OSC 7501 examples."""
import base64
import json
import os
import random
from pathlib import Path
import subprocess
import unittest

ROOT = Path(__file__).resolve().parent
DRIVER = os.getenv("DRIVER", ROOT.parent / "bazel-bin/tests/driver/driver")
DEFAULTS = {"states": ["idle", "working", "done", "blocked", "error"],
            "kinds": ["permission", "question", "auth"]}


def cases(name):
    return json.loads((ROOT / "fixtures" / f"{name}.json").read_bytes())["cases"]


def run(mode, data, *args):
    raw = subprocess.run([DRIVER, mode, *args], input=data,
                         stdout=subprocess.PIPE, check=True).stdout
    return raw.decode().removesuffix("\n").split("\n")


def message(line):
    label, *args = line.split("\t")
    if label == "report":
        keys = ["state", "id", "kind", "progress", "app", "title", "msg", "effective_app"]
        assert len(args) == len(keys), line
        return {"report": {k: int(v) if k == "progress" else v
                           for k, v in zip(keys, args) if v}}
    if label == "clear":
        return {"clear": {"id": args[0]} if args[0] else {}}
    if label == "discard":
        return {"discard": True}
    if label == "query":
        return {"feature": DEFAULTS}
    if label == "reply":
        return {"feature": {key: list(filter(None, value.split(",")))
                            for key, value in zip(["states", "kinds"], args)}}
    raise ValueError(line)


class Protocol(unittest.TestCase):
    def test_full_store_order(self):
        for requested, size in [(1, 64), (97, 97), (300, 256)]:
            keys = [f"job/{i}" for i in range(size)]
            steps = [f"report state=done:id={key}" for key in keys]

            def check(expected):
                lines = run("store", "\n".join(steps).encode(), str(requested))
                actual = [message(line)["report"].get("id") for line in lines if line]
                self.assertEqual(actual, expected, (requested, steps[-1]))

            check(keys)
            # Refresh the oldest and a middle key while full. Neither evicts.
            for index in (0, size // 2):
                key = keys.pop(index)
                steps.append(f"report state=idle:id={key}")
                keys.append(key)
                check(keys)
            steps.append("report state=done")
            check(keys[1:] + [None])
            steps.extend(["drop_idle", "process_exit"])
            check(keys[1:-2] + [None])
            steps.append("report state=clear:id=job")
            check([None])
            steps.append("reset")
            check([])

    def test_mixed_updates(self):
        # Separate reference model using insertion order and parent path lookups.
        for seed in range(12):
            rng = random.Random(seed)
            rows = {}
            steps = []
            paths = ["", "a", "ab", "b"] + [f"{p}/{i}" for p in ("a", "ab", "b")
                                            for i in range(50)]
            for _ in range(300):
                path = rng.choice(paths)
                suffix = f":id={path}" if path else ""
                action = rng.randrange(100)
                if action < 2:
                    steps.append("prompt")
                    rows = {k: v for k, v in rows.items()
                            if v["state"] not in ("working", "blocked")}
                elif action < 5:
                    steps.append("report state=clear" + suffix)
                    rows = {k: v for k, v in rows.items()
                            if path and k != path and not k.startswith(path + "/")}
                elif action < 10:
                    steps.append("report state=clear" + suffix + ":msg=AA==")
                else:
                    state = rng.choice(DEFAULTS["states"])
                    row = {"state": state}
                    if path:
                        row["id"] = path
                    if rng.randrange(3) == 0:
                        row["app"] = f"app-{rng.randrange(5)}"
                    steps.append("report " + ":".join(f"{k}={v}" for k, v in row.items()))
                    rows.pop(path, None)
                    rows[path] = row
                    if len(rows) > 64:
                        del rows[next(iter(rows))]
            for path, row in rows.items():
                while True:
                    if "app" in rows.get(path, {}):
                        row["effective_app"] = rows[path]["app"]
                        break
                    if not path:
                        break
                    path = path.rpartition("/")[0]
            lines = run("store", "\n".join(steps).encode(), "64")
            actual = [message(line)["report"] for line in lines if line]
            self.assertEqual(actual, list(rows.values()), f"seed={seed}")

    def test_non_utf8_and_controls(self):
        for raw in (b"\xff", b"\xc0\x80", b"\xed\xa0\x80", b"\xf4\x90\x80\x80"):
            self.assertEqual(run("parse", b"state=clear:id=" + raw), ["discard"])
            self.assertEqual(run("parse", b"state=idle:msg=" + base64.b64encode(raw)), ["discard"])
        for code in [*range(32), *range(127, 160)]:
            text = f"abc{chr(code)}xyz".encode()
            for key in (b"msg", b"title"):
                self.assertEqual(run("parse", b"state=clear:" + key + b"=" + base64.b64encode(text)),
                                 ["discard"])

    def test_scan(self):
        vectors = cases("scan")
        self.assertEqual(len(vectors), 21)
        for case in vectors:
            data = case["stream"].encode()
            widths = range(1, len(data) + 1) if len(data) < 100 else (
                1, 2, 3, 7, 13, 4095, 4096, len(data) - 1, len(data))
            for width in widths:
                with self.subTest(case=case["name"], width=width):
                    events = []
                    pending = bytearray()
                    for line in run("scan", data, str(width)):
                        if not line:
                            continue
                        kind, payload = line.split("\t", 1)
                        if kind == "bytes":
                            pending.extend(bytes.fromhex(payload))
                            continue
                        if pending:
                            events.append({"passthrough": pending.decode()})
                            pending.clear()
                        value = message(payload)
                        event = value if "discard" in value else {"sequence": value}
                        events.append(dict(event, terminator=kind))
                    if pending:
                        events.append({"passthrough": pending.decode()})
                    self.assertEqual(events, case["expect"])

    def test_parse(self):
        vectors = cases("parse")
        self.assertEqual(len(vectors), 145)
        for case in vectors:
            with self.subTest(case=case["name"]):
                mode = case.get("direction", "parse")
                line, = run(mode, case["body"].encode())
                self.assertEqual(message(line), case["expect"])
                if line == "query":
                    self.assertEqual(message(run("reply", case["body"].encode())[0]),
                                     case["expect"])

    def test_store(self):
        vectors = cases("store")
        self.assertEqual(len(vectors), 19)
        for case in vectors:
            with self.subTest(case=case["name"]):
                steps = []
                for step in case["steps"]:
                    if "report" in step:
                        steps.append("report " + step["report"])
                    elif "event" in step:
                        steps.append(step["event"])
                    else:
                        self.assertEqual(step, {"config": {"drop_idle": True}})
                        steps.append("drop_idle")
                lines = run("store", "\n".join(steps).encode(), str(case.get("capacity", 256)))
                rows = [message(line)["report"] for line in lines if line]
                for row in rows:
                    row.setdefault("id", None)
                ids = [row["id"] for row in rows]
                self.assertEqual(len(set(ids)), len(ids))
                expected = case["expect"]
                if "records" in expected:
                    rows.sort(key=lambda row: row["id"] or "")
                    self.assertEqual(rows, expected["records"])
                if "count" in expected:
                    self.assertEqual(len(rows), expected["count"])
                for path in expected.get("present", []):
                    self.assertIn(path, ids)
                for path in expected.get("absent", []):
                    self.assertNotIn(path, ids)

    def test_base64_boundaries(self):
        for limit, key in [(192, "title"), (2048, "msg")]:
            for size in (1, 2, 3, limit - 1, limit, limit + 1):
                text = ("✓" * (size // 3)) + ("a" * (size % 3))
                encoded = base64.b64encode(text.encode())
                for raw in (encoded, encoded.rstrip(b"=")):
                    line, = run("parse", f"state=done:{key}=".encode() + raw)
                    self.assertEqual(message(line), {"discard": True} if size > limit
                                     else {"report": {"state": "done", key: text}})


if __name__ == "__main__":
    unittest.main(verbosity=2)
