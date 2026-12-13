//! Fuzz target for the stroke format v1 decoder.
//!
//! The decoder must never panic, and it must reject every deviation from the format: whatever it
//! accepts has to re-encode to exactly the input bytes. A second, non-canonical encoding of the
//! same stroke would break that, so it is a bug here too.
#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(stroke) = paigares_ink::decode(data) {
        let again = paigares_ink::encode(&stroke).expect("a decoded stroke always encodes");
        assert_eq!(again, data, "the decoder accepted a non-canonical encoding");
    }
});
