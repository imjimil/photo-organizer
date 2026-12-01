use opal_core::types::ContentHash;

#[test]
fn content_hash_is_64_hex() {
    let h = ContentHash::from_bytes(b"opal");
    assert_eq!(h.0.len(), 64);
    assert!(h.0.chars().all(|c| c.is_ascii_hexdigit()));
}
