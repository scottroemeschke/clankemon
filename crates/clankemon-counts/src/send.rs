//! The only place that ever sends something.

use std::{sync::LazyLock, time::Duration};

use crate::keeps::Answer;

static AGENT: LazyLock<ureq::Agent> = LazyLock::new(|| {
    ureq::Agent::config_builder()
        .http_status_as_error(false)
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(15)))
        .user_agent("clankemon")
        .build()
        .into()
});

/// Sends one [`crate::Message::body`]. It waits for the answer, so never call it where something is drawn.
pub fn send(address: &str, body: &str) -> Answer {
    match AGENT.post(address).header("content-type", "application/json").send(body) {
        Ok(answer) => match answer.status().as_u16() {
            200..300 => Answer::Arrived,
            // It's too busy, or we send too much. Or it's not our server, but the page of a hotel where you log in.
            300..400 | 429 | 500.. => Answer::Later,
            _ => Answer::Refused,
        },
        Err(_) => Answer::Later,
    }
}
