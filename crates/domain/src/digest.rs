//! A short mark for a text, by which another version of it is told apart. The journal
//! keeps it for the skills that an agent was given.

use sha2::{Digest, Sha256};

/// Return the SHA-256 of a text in hexadecimal digits.
pub fn digest_of(text: &str) -> String {
    Sha256::digest(text).iter().map(|byte| format!("{byte:02x}")).collect()
}
