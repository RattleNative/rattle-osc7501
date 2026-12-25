//! Measure the Rust bridge on the host. The Wasm memory ABI is tested in tests/wasm.mjs.
use super::*;

fn call(input: &[u8], operation: impl FnOnce() -> *const u8) -> Value {
    let ptr = reserve(input.len());
    assert!(!ptr.is_null());
    API.with_borrow_mut(|bridge| {
        assert_eq!(bridge.input.as_ptr(), ptr);
        bridge.input.copy_from_slice(input);
    });
    let result = operation();
    let len = response_len();
    API.with_borrow(|bridge| {
        assert_eq!(bridge.output.as_ptr(), result);
        assert_eq!(bridge.output.len(), len);
        serde_json::from_slice(&bridge.output).unwrap()
    })
}

fn command(input: Value) -> Value {
    call(&serde_json::to_vec(&input).unwrap(), || request())
}

#[test]
fn session_commands() {
    let ok = json!({"ok": null});
    assert_eq!(command(json!({"init": [false, 64, false]})), ok);
    let idle = json!({"report": {"state":"idle","app":"build"}});
    assert_eq!(command(json!({"apply": idle})), ok);
    assert_eq!(command(json!({"event":"soft_reset"})), ok);
    assert_eq!(command(json!({"get":null}))["ok"]["app"], "build");
    assert_eq!(
        command(json!({"effective_app":"a/b"})),
        json!({"ok":"build"})
    );
    assert_eq!(
        command(json!({"event":"unknown"})),
        json!({"error":"Input"})
    );
    assert_eq!(
        command(json!({"apply":{"clear":""}})),
        json!({"error":"Id"})
    );
    assert_eq!(command(json!({"drop_idle":true})), ok);
    for event in ["prompt", "process_exit", "reset"] {
        assert_eq!(command(json!({"apply": idle})), ok);
        assert_eq!(command(json!("records"))["ok"].as_array().unwrap().len(), 1);
        assert_eq!(command(json!({"event":event})), ok);
        assert_eq!(command(json!("records")), json!({"ok":[]}));
    }
}

#[test]
fn codec_and_scanner() {
    assert!(reserve(65537).is_null());
    assert!(!reserve(65536).is_null());
    assert_eq!(call(b"{", || request()), json!({"error":"Input"}));
    command(json!({"init": [false, 64, false]}));
    let frame = b"\x1b]7501;?\x07";
    assert_eq!(
        command(json!({"encode":["query","bel"]})),
        json!({"ok":frame})
    );
    assert_eq!(
        command(json!({"encode":[{"clear":""},"st"]})),
        json!({"error":"Id"})
    );
    assert_eq!(
        command(json!({"probe":"bel"}))["ok"],
        json!(crate::feature_probe(Terminator::Bel))
    );
    assert_eq!(
        call(frame, || decode()),
        json!({"ok":{"message":"query","terminator":"bel"}})
    );
    assert_eq!(call(b"?", || decode()), json!({"error":"Framing"}));
    assert_eq!(call(b"?", || decode_body(true)), json!({"ok":"query"}));
    assert_eq!(call(b"", || decode_body(false)), json!({"error":"State"}));
    assert_eq!(
        call(b"\xff\x1b]7501;?\x07\x1b]7501;bad\x1b\\\x1b]", || feed()),
        json!({"ok":[
            {"bytes":[255]}, {"message":"query","terminator":"bel"}, {"error":"State","terminator":"st"}
        ]})
    );
    assert_eq!(command(json!("finish")), json!({"ok":[27,93]}));
    command(json!({"init": [true, 64, false]}));
    let defaults = command(json!("defaults"));
    assert_eq!(
        call(b"?", || decode_body(false)),
        json!({"ok":{"reply":defaults["ok"]}})
    );
}
