//! Theseus app analytics interface
use std::time::{Duration, Instant};

pub use modrinth_app_analytics_sdk::types::event::{
    AppEventType, InstanceInfo, MicrosoftSignInFailureReason,
    ModrinthSignInFailureReason,
};

use uuid::Uuid;

/// Queues an analytics event, if the app state and analytics are initialized.
///
/// `source` must be a PascalCase identifier of where in the app the action
/// was initiated from.
pub fn add_event(_source: &'static str, _event: AppEventType) {}

/// Replaces this installation's analytics ID with a new random one and
/// returns it.
///
/// Telemetry is disabled in Fewrinth, so this always fails.
pub async fn reset_installation_id() -> crate::Result<Uuid> {
    Err(crate::ErrorKind::InputError(
        "Telemetry is disabled in Fewrinth".to_string(),
    )
    .into())
}

/// Milliseconds since `start`, for an event's `duration_ms`.
#[must_use]
pub fn elapsed_ms(start: Instant) -> u64 {
    u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX)
}

/// Sends queued analytics events, waiting at most `timeout`.
///
/// Telemetry is disabled in Fewrinth, so this immediately returns `true`.
pub async fn drain_events(_timeout: Duration) -> bool {
    true
}
