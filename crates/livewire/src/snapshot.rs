//! The snapshot a component travels in between requests, in Livewire 4's wire format.

use hmac::{Hmac, Mac};
use laravel::{Result, abort_with};
use serde_json::{Map, Value, json};
use sha2::Sha256;

/// A component's serialised state, the metadata Livewire's client needs, and a signature over both.
#[derive(Debug, Clone, PartialEq)]
pub struct Snapshot {
    /// Public properties, already in wire encoding (see [`dehydrate`]).
    pub data: Map<String, Value>,
    pub memo: Map<String, Value>,
}

impl Snapshot {
    pub fn new(id: &str, name: &str, state: &Map<String, Value>) -> Self {
        let memo = json!({
            "id": id,
            "name": name,
            "path": "",
            "method": "GET",
            "release": "a-a-a",
            "children": [],
            "scripts": [],
            "assets": [],
            "errors": [],
            "locale": "en",
            "islands": [],
        });
        let Value::Object(memo) = memo else { unreachable!() };

        Self { data: state.iter().map(|(name, value)| (name.clone(), dehydrate(value))).collect(), memo }
    }

    pub fn id(&self) -> &str {
        self.memo.get("id").and_then(Value::as_str).unwrap_or_default()
    }

    pub fn name(&self) -> &str {
        self.memo.get("name").and_then(Value::as_str).unwrap_or_default()
    }

    /// The component's properties as plain JSON, with the wire encoding removed.
    pub fn state(&self) -> Map<String, Value> {
        self.data.iter().map(|(name, value)| (name.clone(), hydrate(value))).collect()
    }

    /// The JSON the client stores in `wire:snapshot` and sends back with each update.
    pub fn encode(&self, key: &[u8]) -> String {
        let mut snapshot = self.unsigned();
        snapshot.insert("checksum".into(), Value::String(self.checksum(key)));
        Value::Object(snapshot).to_string()
    }

    /// Parses a snapshot sent by the client and rejects it unless its checksum is ours.
    pub fn decode(encoded: &str, key: &[u8]) -> Result<Self> {
        let corrupt = || abort_with(419, "The Livewire snapshot is missing, malformed, or has been tampered with.");

        let Ok(Value::Object(mut snapshot)) = serde_json::from_str(encoded) else { return Err(corrupt()) };
        let (Some(Value::Object(data)), Some(Value::Object(memo)), Some(Value::String(checksum))) =
            (snapshot.remove("data"), snapshot.remove("memo"), snapshot.remove("checksum"))
        else {
            return Err(corrupt());
        };

        let snapshot = Self { data, memo };
        let signature = hex::decode(checksum).map_err(|_| corrupt())?;
        snapshot.mac(key).verify_slice(&signature).map_err(|_| corrupt())?;

        Ok(snapshot)
    }

    fn checksum(&self, key: &[u8]) -> String {
        hex::encode(self.mac(key).finalize().into_bytes())
    }

    fn mac(&self, key: &[u8]) -> Hmac<Sha256> {
        // Like upstream, child bookkeeping is left out of the signature: the client rewrites it.
        let mut signed = self.unsigned();
        if let Some(Value::Object(memo)) = signed.get_mut("memo") {
            memo.remove("children");
        }

        let mut mac = Hmac::<Sha256>::new_from_slice(key).expect("HMAC accepts keys of any length");
        mac.update(Value::Object(signed).to_string().as_bytes());
        mac
    }

    fn unsigned(&self) -> Map<String, Value> {
        let mut snapshot = Map::new();
        snapshot.insert("data".into(), Value::Object(self.data.clone()));
        snapshot.insert("memo".into(), Value::Object(self.memo.clone()));
        snapshot
    }
}

/// Encodes a value the way Livewire does: scalars as they are, arrays and objects as a
/// `[contents, {"s": "arr"}]` tuple so the client can tell data from metadata.
pub fn dehydrate(value: &Value) -> Value {
    match value {
        Value::Array(items) => json!([items.iter().map(dehydrate).collect::<Vec<_>>(), { "s": "arr" }]),
        Value::Object(fields) => {
            let fields: Map<String, Value> = fields.iter().map(|(name, value)| (name.clone(), dehydrate(value))).collect();
            json!([fields, { "s": "arr" }])
        }
        scalar => scalar.clone(),
    }
}

/// The inverse of [`dehydrate`].
pub fn hydrate(value: &Value) -> Value {
    let Value::Array(tuple) = value else { return value.clone() };
    let [contents, Value::Object(meta)] = tuple.as_slice() else { return value.clone() };
    if !meta.contains_key("s") {
        return value.clone();
    }

    match contents {
        Value::Array(items) => Value::Array(items.iter().map(hydrate).collect()),
        Value::Object(fields) => {
            Value::Object(fields.iter().map(|(name, value)| (name.clone(), hydrate(value))).collect())
        }
        scalar => scalar.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state() -> Map<String, Value> {
        let Value::Object(state) = json!({ "count": 1, "data": { "title": null, "tags": ["a", "b"] } }) else {
            unreachable!()
        };
        state
    }

    #[test]
    fn data_uses_livewires_tuple_encoding() {
        let snapshot = Snapshot::new("abc", "counter", &state());

        assert_eq!(
            Value::Object(snapshot.data.clone()),
            json!({ "count": 1, "data": [{ "title": null, "tags": [["a", "b"], { "s": "arr" }] }, { "s": "arr" }] })
        );
        assert_eq!(snapshot.state(), state());
    }

    #[test]
    fn a_snapshot_survives_the_round_trip() {
        let snapshot = Snapshot::new("abc", "counter", &state());

        assert_eq!(Snapshot::decode(&snapshot.encode(b"key"), b"key").unwrap(), snapshot);
    }

    #[test]
    fn tampering_and_foreign_keys_are_rejected() {
        let encoded = Snapshot::new("abc", "counter", &state()).encode(b"key");

        assert!(Snapshot::decode(&encoded.replace("\"count\":1", "\"count\":2"), b"key").is_err());
        assert!(Snapshot::decode(&encoded, b"other").is_err());
        assert!(Snapshot::decode("{}", b"key").is_err());
    }

    #[test]
    fn the_client_may_rewrite_children() {
        let mut snapshot = Snapshot::new("abc", "counter", &state());
        let encoded = snapshot.encode(b"key");
        snapshot.memo.insert("children".into(), json!({ "x": ["div", "id"] }));

        assert_eq!(snapshot.checksum(b"key"), Snapshot::decode(&encoded, b"key").unwrap().checksum(b"key"));
    }
}
