//! Random names: for new tasks, proposals, rooms and conversations. They come from the
//! random source of the system.

use std::fs::File;
use std::io::Read;
use std::path::Path;

use cwk_domain::failure::Result;

use crate::store::file_failure;

/// Return four characters of 0 to 9 and a to f, as in `doo-1a2b`.
pub fn ending() -> Result<String> {
    Ok(format!("{:04x}", u16::from_be_bytes(random_bytes()?)))
}

/// Return the name of a new room, as `room-3ef047`.
pub fn room_name() -> Result<String> {
    let [first, second, third] = random_bytes()?;
    Ok(format!("room-{first:02x}{second:02x}{third:02x}"))
}

/// Return the name of a new conversation. It is a UUID of version 4, as `claude` wants
/// it.
pub fn session_name() -> Result<String> {
    let random = u128::from_be_bytes(random_bytes()?);
    let marked = random & !(0xf << 76) & !(0x3 << 62) | (0x4 << 76) | (0x2 << 62);
    let digits = format!("{marked:032x}");
    let parts = [&digits[..8], &digits[8..12], &digits[12..16], &digits[16..20]];
    Ok(format!("{}-{}", parts.join("-"), &digits[20..]))
}

fn random_bytes<const COUNT: usize>() -> Result<[u8; COUNT]> {
    let source = Path::new("/dev/urandom");
    let mut bytes = [0; COUNT];
    File::open(source)
        .and_then(|mut file| file.read_exact(&mut bytes))
        .map_err(|error| file_failure(source, &error))?;
    Ok(bytes)
}
