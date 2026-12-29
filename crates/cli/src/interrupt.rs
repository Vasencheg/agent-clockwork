//! Hear Ctrl+C, and the signals by which a program is asked to end. The motor ends
//! after its round then, and the watched board gives the screen back.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use cwk_domain::failure::{Failure, Result};

/// Do this on Ctrl+C instead of ending the program. A program can set this once.
pub fn on_interrupt(act: impl FnMut() + Send + 'static) -> Result<()> {
    ctrlc::set_handler(act)
        .map_err(|error| Failure::new(format!("Ctrl-C cannot be heard: {error}")))
}

/// Return a flag that Ctrl+C sets, for a loop that ends by itself then.
pub fn stop_flag() -> Result<Arc<AtomicBool>> {
    let is_heard = Arc::new(AtomicBool::new(false));
    let seen = Arc::clone(&is_heard);
    on_interrupt(move || seen.store(true, Ordering::SeqCst))?;
    Ok(is_heard)
}
