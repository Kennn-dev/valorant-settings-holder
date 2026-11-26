//! Encoding of `Ares.PlayerSettings` blobs: base64(raw-deflate(JSON)).
//! Provisional until the Task 1 spike confirms it (see spike/README.md).
use anyhow::Context;
use base64::{engine::general_purpose::STANDARD, Engine as _};
use flate2::{read::DeflateDecoder, write::DeflateEncoder, Compression};
use serde_json::Value;
use std::io::{Read, Write};

/// Keys that change on every save (timestamps/versions) and must not count
/// as a difference. Filled from the spike's `-Mode diff` output.
pub const IGNORED_KEYS: &[&str] = &[];

pub fn decode(b64: &str) -> anyhow::Result<Value> {
    let bytes = STANDARD.decode(b64.trim()).context("settings: invalid base64")?;
    let mut json = String::new();
    DeflateDecoder::new(&bytes[..])
        .read_to_string(&mut json)
        .context("settings: invalid deflate stream")?;
    serde_json::from_str(&json).context("settings: invalid JSON")
}

pub fn encode(v: &Value) -> anyhow::Result<String> {
    let mut enc = DeflateEncoder::new(Vec::new(), Compression::default());
    enc.write_all(serde_json::to_string(v)?.as_bytes())?;
    Ok(STANDARD.encode(enc.finish()?))
}

pub fn settings_equal(a: &Value, b: &Value) -> bool {
    settings_equal_with(a, b, IGNORED_KEYS)
}

pub fn settings_equal_with(a: &Value, b: &Value, ignored: &[&str]) -> bool {
    strip(a, ignored) == strip(b, ignored)
}

fn strip(v: &Value, ignored: &[&str]) -> Value {
    match v {
        Value::Object(m) => Value::Object(
            m.iter()
                .filter(|(k, _)| !ignored.contains(&k.as_str()))
                .map(|(k, v)| (k.clone(), strip(v, ignored)))
                .collect(),
        ),
        Value::Array(a) => Value::Array(a.iter().map(|v| strip(v, ignored)).collect()),
        other => other.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn roundtrip() {
        let v = json!({"a": 1, "b": [true]});
        let b64 = encode(&v).unwrap();
        assert_eq!(decode(&b64).unwrap(), v);
    }

    #[test]
    fn decode_rejects_garbage() {
        assert!(decode("!!").is_err());
    }

    #[test]
    fn equal_ignores_ignored_keys() {
        let a = json!({"sens": 0.3, "meta": {"ts": 1}});
        let b = json!({"sens": 0.3, "meta": {"ts": 2}});
        let c = json!({"sens": 0.4, "meta": {"ts": 1}});
        assert!(settings_equal_with(&a, &b, &["ts"]));
        assert!(!settings_equal_with(&a, &c, &["ts"]));
        assert!(!settings_equal_with(&a, &b, &[]));
    }
}
