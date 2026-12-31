//! Unresolved children of the Base98785 0x9708a0 replay dispatch.
//! Keep diagnostics separate from the computed word map.
use hots_replay_core::sync_checksum::subsystems::Field;
use serde_json::{Map, Value};

/// Missing serializers in the replay world, keyed by 0x9708a0 record offset.
/// A missing collection is not a zero-length collection.
const PENDING: [(u16, Field<'static>); 11] = [
    (0x54, Field::Missing(0x9d5730)),  // ordered player payloads
    (0x58, Field::Missing(0x20310f0)), // 0x9d2b50 -> 0xbf50e0 members
    (0x68, Field::Missing(0xa93b30)),  // behavior slots and virtual +118
    (0x70, Field::Missing(0xa18aa0)),  // intrusive list records
    (0x8c, Field::Missing(0xb687d0)),  // CUnit payload
    (0xa8, Field::Missing(0x9f8a50)),  // +60 rows
    (0xac, Field::Missing(0xa8b790)),  // live trigger entry
    (0xb4, Field::Missing(0xa362f0)),  // ordered virtual thread records
    (0xc4, Field::Missing(0x1ff1430)), // VM root words
    (0xd0, Field::Missing(0x1cf8e10)), // controller globals
    (0xfc, Field::Missing(0xa08f00)),  // both score banks
];

/// 0x9708a0 diagnostics use the same hex keys as the full-record words.
pub(super) fn missing_children(words: &Map<String, Value>) -> Value {
    let mut missing = Map::new();
    for (offset, field) in PENDING {
        let key = format!("{offset:x}");
        if let Field::Missing(rva) = field {
            if !words.contains_key(&key) {
                missing.insert(key, Value::String(format!("0x{rva:x}")));
            }
        }
    }
    Value::Object(missing)
}

/// Every unresolved 0x9708a0 child must abort its chain.
#[test]
fn crc_pending_children_fail_closed() {
    use hots_replay_core::sync_checksum::{
        subsystems::{Input, Missing},
        SUBSYSTEMS,
    };
    let missing = missing_children(&Map::new());
    assert_eq!(missing.as_object().unwrap().len(), PENDING.len());
    for (offset, child) in PENDING {
        assert!(SUBSYSTEMS.iter().any(|&(key, _)| key == offset));
        let Field::Missing(rva) = child else {
            panic!("expected missing child")
        };
        assert_eq!(Input::Objects(&[child]).checksum(), Err(Missing(rva)));
        assert_eq!(missing[format!("{offset:x}")], format!("0x{rva:x}"));
    }
}
