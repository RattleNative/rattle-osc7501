"""Check that Rattle rejects deliberately broken specifications and code."""
import argparse
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
BAZEL = os.getenv("BAZEL", "../rattle/rattle/build/bazel")


def reject(path, old, new, diagnostic):
    # Use a new Bazel package so a failed check never edits the library.
    with tempfile.TemporaryDirectory(dir=ROOT, prefix="proof_check_") as directory:
        package = Path(directory)
        shutil.copytree(ROOT / "osc7501", package, dirs_exist_ok=True)
        source = package / path
        text = source.read_text()
        if text.count(old) != 1:
            raise RuntimeError(f"Expected exactly one mutation site in {path}")
        source.write_text(text.replace(old, new))
        result = subprocess.run(
            [BAZEL, "build", "--jobs=" + os.getenv("BAZEL_JOBS", "6"),
             f"//{package.name}:osc7501"],
            cwd=ROOT, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
        )
        if (result.returncode != 1 or path not in result.stdout
                or diagnostic not in result.stdout):
            raise RuntimeError(f"Unexpected proof result for {path}\n{result.stdout}")
        print(f"Rejected the mutation in {path} ({old!r} → {new!r})")


def mutations():
    cases = []

    def reject(path, old, new, diagnostic):
        cases.append((path, old, new, diagnostic))


    reject("src/model.rt", "            state,", "            state: State::Idle,",
           "`model-impl-Report-new` has goals")
    reject("src/model.rt", "progress: None,", "progress: Some(0),",
           "`model-impl-Report-new` has goals")
    constructor = "        ensures { result ≡ specs.new_report state }\n    {"
    for invalid in ("loop {}", "panic!()"):
        reject("src/model.rt", constructor,
               constructor + "\n        if state == State::Done { " + invalid + " }",
               "`model-impl-Report-new` has goals")
    reject("src/encode.rt", "out.push(b'?')", "out.push(b'!')", "`encode-encode` has goals")
    reject("src/encode.rt", 'b"state=clear"', 'b"state=idle"', "`encode-clear` has goals")
    reject("src/encode.rt", 'b":kinds="', 'b":states="', "`encode-reply` has goals")
    reject("src/encode.rt", "out.len() > MAX_SEQUENCE { return Err",
           "out.len() >= MAX_SEQUENCE { return Err", "`encode-bounded` has goals")
    reject("src/scan.rt", "self.wire_len > end", "self.wire_len >= end",
           "`scan-impl-Scanner-complete` has goals")
    reject("src/scan.rt", "flush(&mut events, &mut bytes);", "",
           "`scan-impl-Scanner-feed` has goals")
    reject("src/scan.rt", "self.wire_len = len;", "self.wire_len = 0;",
           "`scan-impl-Scanner-step` has goals")
    reject("src/store.rt", "self.window.tags.push(tag);", "", "`store-impl-Store-put` has goals")
    reject("src/records.rt", "bytes.len().saturating_sub(3)", "bytes.len().saturating_sub(2)",
           "`records-tag` has goals")
    reject("src/records.rt", "if !contains(tags, needle)", "if contains(tags, needle)",
           "`records-indexed` has goals")
    reject("src/store.rt", "self.window.head += 1;", "", "`store-impl-Store-put` has goals")
    reject("src/store.rt", "self.window.rows.split_at(self.window.head).1", "self.window.rows.split_at(0).1",
           "`store-impl-Store-records` has goals")
    reject("src/store.rt", "capacity.clamp(64, 256)", "capacity.clamp(65, 256)",
           "`store-impl-Store-new` has goals")
    reject("src/store.rt", "Event::SoftReset => {}", "Event::SoftReset => self.window.rows.clear(),",
           "`store-impl-Store-event` has goals")
    reject("src/store.rt", "self.window.rows), parent", 'self.window.rows), b""',
           "`store-impl-Store-apply` has goals")
    reject("src/records.rt", "if a != b", "if a == b", "`records-equal_path` has goals")
    reject("src/decode.rt", "b != b'?'", "b != b'!'", "`decode-markers` has goals")
    reject("src/base64.rt", "b'P' => 15", "b'P' => 14", "`base64-digit` has goals")
    reject("src/decode.rt", "Some(String::from(s))", 'Some(String::from(""))',
           "`decode-own` has goals")
    reject("src/parser.rt", "low >= 28", "low >= 27", "`parser-intact` has goals")
    reject("src/parser.rt", "c == 27", "c == 25", "`parser-intact` has goals")
    reject("src/parser.rt", "wrapping_sub(b'+') <= 14", "wrapping_sub(b'+') <= 15",
           "`parser-long_value` has goals")
    reject("src/text.rt", "high < 127", "high <= 127", "`text-single_line` has goals")
    reject("src/parser.rt", "b > b'9'", "b > b'8'", "`parser-value` has goals")
    reject("src/lib.rt", "specs.value_bytes id.now ≡ true", "specs.value_bytes id.now ≡ false",
           "`valid_id` has goals")
    reject("src/parser.rt", "skipped += 128", "skipped += 127", "`parser-next_colon` has goals")
    reject("src/parser.rt", "b == sep", "b != sep", "`parser-first` has goals")
    reject("src/parser.rt", "k.len() > 16 {\n", "k.len() > 17 {\n", "`parser-field` has goals")
    reject("src/parser.rt", "raw.msg = v", "raw.title = v", "`parser-apply` has goals")
    reject("src/parser.rt", "equal.min(end)", "equal", "`parser-offsets` has goals")
    reject("src/parser.rt", "lanes::find(input, b'=')", "lanes::find(input, b':')",
           "`parser-offsets` has goals")
    reject("src/parser.rt", "apply(raw, pair, key_width)?;", "", "`parser-collect` has goals")
    reject("src/text.rt", "b <= 159", "b < 159", "`text-single_line` has goals")
    reject("src/text.rt", "Err(_) => None", "Err(_) => Some(String::new())",
           "`text-utf8` has goals")
    reject("src/caps.rt", "list(caps, true, val)", "list(caps, false, val)",
           "`caps-apply` has goals")
    reject("src/decode.rt", "MAX_TITLE, Error::Title", "MAX_TITLE, Error::Message",
           "`decode-report` has goals")
    reject("src/decode.rt", "body_ref(body, end, direction)?, end",
           "body_ref(body, end, direction)?, Terminator::Bel", "`decode-decode_ref` has goals")
    reject("src/decode.rt", "id: own(r.id)", "id: own(r.app)",
           "`decode-impl-MessageRef-a-into_owned` has goals")
    reject("src/decode.rt", "body.len() > end", "body.len() >= end",
           "`decode-body_ref` has goals")
    reject("src/decode.rt", "decode_body(body, end, direction)?, end", "decode_body(body, end, direction)?, Terminator::St",
           "`decode-decode` has goals")
    reject("src/encode.rt", "frame(r, end)", "frame(r, Terminator::Bel)",
           "`encode-encode` has goals")
    reject("proofs/Lib.antt", "MakeReport (s.new_report st)", "MakeReport (s.new_report Idle)",
           "state_only")
    reject("proofs/Roundtrip.antt", "Ok (MakeReport r, end))", "Ok (MakeReport r, St))",
           "public_roundtrip r end h")
    reject("src/wire.rt", "first > b' '", "first >= b' '", "`wire-trim` has goals")
    reject("src/wire.rt", "saturating_sub(2)", "saturating_sub(3)", "`wire-unframe` has goals")
    reject("src/wire.rt", "b\":title=\"", "b\":msg=\"", "`wire-title` has goals")
    reject("specs/Wire.antt", "eqb b 105", "eqb b 106", "collect_id (Some xs)")
    reject("specs/Lib.antt", "read_progress s w.3", "read_progress s w.4",
           "no occurrence of the path")
    reject("specs/Base64.antt", "x * 4096", "x * 2048", "the goal does not follow")
    reject("specs/Base64.antt", "recover (emit xs) ≡ Some xs", "recover (emit xs) ≡ Some []",
           "the goal does not follow")
    reject("src/base64.rt", "decode_block(w, x, y, z) else", "decode_block(w, x, z, y) else",
           "`base64-recover` has goals")
    reject("src/base64.rt", "size > limit", "size >= limit", "`base64-decode` has goals")
    reject("src/base64.rt", "out.push(z);", "out.push(y);", "`base64-append` has goals")
    reject("src/base64.rt", "digit(y), digit(z)", "digit(z), digit(y)",
           "`base64-decode_block` has goals")
    reject("src/base64.rt", "y == 0 && z == 0", "y == 0 || z == 0",
           "`base64-canonical_tail` has goals")
    reject("src/tokens.rt", "return Some(Self::Idle)", "return Some(Self::Done)",
           "`tokens-impl-State-parse` has goals")
    reject("src/lib.rt", "app.len() > 32", "app.len() > 33", "`valid_app` has goals")
    reject("src/framing.rt", "if current { bytes.push(b); }", "if !current { bytes.push(b); }",
           "`framing-buffer` has goals")
    reject("src/framing.rt", "b == 24 || b == 26", "b == 24 || b == 25",
           "`framing-step` has goals")
    reject("src/lib.rt", "b >= 0x20", "b > 0x20", "`body_step` has goals")
    reject("src/lib.rt", "n <= 4088", "n <= 4089", "`count_body` has goals")
    reject("src/records.rt", "crate::State::Idle => !drop_idle", "crate::State::Idle => drop_idle",
           "`records-survives` has goals")
    reject("proofs/Events.antt", "drive dir out.0 (consume table out.1) more",
           "drive dir out.0 table more", "pipeline_chunks d st t xs")
    reject("src/store.rt", "if same_id(&row.id, id)", "if !same_id(&row.id, id)",
           "`store-impl-Store-get` has goals")
    reject("src/store.rt", "if !crate::valid_id(path.as_bytes())", "if crate::valid_id(path.as_bytes())",
           "`store-impl-Store-effective_app` has goals")
    reject("proofs/StoreBounds.antt", "drop_idle = flag }) rest\n", "drop_idle = flag; capacity = 0 }) rest\n",
           "preserves cap (record t")
    reject("proofs/StoreOrder.antt", "(drop 1 xs) (erase xs r)", "(drop 0 xs) (erase xs r)",
           "update_order")
    reject("proofs/StoreOrder.antt", "absent (key x) xs && unique xs",
           "absent (key x) xs && not (unique xs)", "append_unique")
    reject("proofs/StoreOrder.antt", "replay (ordered_step t m) rest", "replay t rest",
           "store_order")
    reject("src/encode.rt", "bytes.push(b'?')", "bytes.push(b'!')",
           "`encode-feature_probe` has goals")
    reject("src/encode.rt", r'b"\x1b[c"', r'b"\x1b[d"',
           "`encode-feature_probe` has goals")
    reject("src/lanes.rt", "u8x32::splat(4)", "u8x32::splat(3)", "`lanes-digits32` has goals")
    reject("src/base64.rt", "check_block(rest, lo, low)", "check_block(rest, lo, high)",
           "`base64-recover` has goals")
    reject("src/base64.rt", "compact32(low, high)", "compact32(low, low)",
           "`base64-recover` has goals")
    reject("src/parser.rt", "key.min(end)", "key", "`parser-offsets` has goals")
    reject("src/lanes.rt", "u8x16::splat(4)", "u8x16::splat(3)", "`lanes-digits` has goals")
    reject("src/lanes.rt", "simd_lt(u8x16::splat(64))", "simd_lt(u8x16::splat(63))",
           "`lanes-valid` has goals")
    reject("src/lanes.rt", "14, 13, 12, 0, 0", "13, 14, 12, 0, 0",
           "`lanes-compact` has goals")
    reject("src/base64.rt", "Some([a, b].to_vec())", "Some([b, a].to_vec())",
           "`base64-small` has goals")
    reject("src/base64.rt", "if !crate::lanes::valid(", "if crate::lanes::valid(",
           "`base64-recover` has goals")
    reject("src/base64.rt", "if !crate::lanes::valid32(", "if crate::lanes::valid32(",
           "`base64-recover` has goals")
    reject("specs/Packing.antt", "u32.shl x 24) 6", "u32.shl x 24) 7",
           "the goal does not follow")

    return cases


def subset(cases, index, total):
    if not 1 <= index <= total <= len(cases):
        raise ValueError("Expected 1 <= shard <= shards <= mutation count")
    return cases[index - 1::total]


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--shard", type=int, default=1)
    parser.add_argument("--shards", type=int, default=1)
    args = parser.parse_args()
    cases = subset(mutations(), args.shard, args.shards)
    for case in cases:
        reject(*case)
    print(f"Rejected {len(cases)} mutations in shard {args.shard}/{args.shards}")
