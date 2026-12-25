use anyhow::Result;
use uefi::{
    Event,
    proto::console::text::{Input, Key},
    system,
};

/// The event of a key being pressed.
pub fn event() -> Result<Event> {
    Ok(system::with_stdin(|input| input.wait_for_key_event())?)
}

/// Returns the next pressed key. A broken keyboard counts as no key, so that it
/// does not keep the machine from booting.
pub fn read() -> Option<Key> {
    system::with_stdin(Input::read_key).ok().flatten()
}
