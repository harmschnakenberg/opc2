use super::ApiState;
use crate::notifications::SystemNotification;
use axum::{
    extract::State,
    response::{
        sse::{Event, KeepAlive, Sse},
        IntoResponse,
    },
    Json,
};
use futures_util::stream::Stream;
use std::{convert::Infallible, time::Duration};
use tokio::sync::broadcast;
use tokio_stream::{wrappers::BroadcastStream, StreamExt};

/// Liefert alle gespeicherten System- und Zertifikatsbenachrichtigungen als JSON.
pub(super) async fn list_notifications(State(state): State<ApiState>) -> impl IntoResponse {
    Json(state.notifications.list().await)
}

/// Wandelt einen `broadcast::Receiver<SystemNotification>` in einen SSE-Event-Stream um.
fn build_notification_sse_stream(
    rx: broadcast::Receiver<SystemNotification>,
) -> impl Stream<Item = Result<Event, Infallible>> {
    BroadcastStream::new(rx).filter_map(|item| match item {
        Ok(notification) => Event::default()
            .event("notification")
            .id(notification.id.to_string())
            .json_data(&notification)
            .map(Ok)
            .ok(),
        Err(_) => None,
    })
}

/// Öffnet einen Server-Sent-Events-Stream (`text/event-stream`) für Push-/Live-Benachrichtigungen.
pub(super) async fn stream_notifications(
    State(state): State<ApiState>,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let rx = state.notifications.subscribe();
    let stream = build_notification_sse_stream(rx);

    Sse::new(stream).keep_alive(
        KeepAlive::new()
            .interval(Duration::from_secs(15))
            .text("keepalive"),
    )
}
