//! Random ids and tokens, and the hashes under which tokens are stored.

use std::fmt::Write;

use sha2::{Digest, Sha256};

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::with_capacity(bytes.len() * 2), |mut text, byte| {
        write!(text, "{byte:02x}").expect("writing to a String works");
        text
    })
}

/// `byte_count` random bytes from the OS, as lower-case hex.
pub fn random_hex(byte_count: usize) -> String {
    let mut bytes = vec![0; byte_count];
    getrandom::fill(&mut bytes).expect("the OS random source works");
    hex(&bytes)
}

/// SHA-256 of `text`, as lower-case hex.
pub fn sha256_hex(text: &str) -> String {
    hex(&Sha256::digest(text.as_bytes()))
}
