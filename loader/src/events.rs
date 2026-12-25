use anyhow::{Error, Result};
use uefi::{
    Event,
    boot::{self, EventType, TimerTrigger, Tpl},
};

pub fn timer(trigger: TimerTrigger) -> Result<Event> {
    // SAFETY: without a callback, the event refers to no code or data.
    let timer = unsafe { boot::create_event(EventType::TIMER, Tpl::APPLICATION, None, None) }?;
    boot::set_timer(&timer, trigger)?;
    Ok(timer)
}

/// Returns the index of the first event that happened.
pub fn wait(events: &[Event]) -> Result<usize> {
    boot::wait_for_event(events).map_err(|error| Error::new(error.to_err_without_payload()))
}
