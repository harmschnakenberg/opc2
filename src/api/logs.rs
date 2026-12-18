use super::ApiState;
use crate::{db::AuthUser, models::AlarmEventLogEntry};
use axum::{
    extract::{Query, State},
    http::{header::HeaderName, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    Extension, Json,
};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Deserialize)]
pub struct AlarmQueryParams {
    pub category: Option<String>, // "all", "alarm_p1", "alarm_p2"
    pub name: Option<String>,
    pub from_ms: Option<i64>,
    pub to_ms: Option<i64>,
}

#[derive(Deserialize)]
pub struct EventQueryParams {
    pub name: Option<String>,
    pub from_ms: Option<i64>,
    pub to_ms: Option<i64>,
}

#[derive(Deserialize)]
pub struct SetpointLogQueryParams {
    pub name: Option<String>,
    pub from_ms: Option<i64>,
    pub to_ms: Option<i64>,
}

#[derive(Deserialize)]
pub struct AcknowledgeAlarmsRequest {
    pub tag_ids: Vec<i64>,
}

#[derive(Serialize)]
pub struct AcknowledgeAlarmsResponse {
    pub acknowledged_count: usize,
    pub entries: Vec<AlarmEventLogEntry>,
}

pub(super) async fn get_active_alarms(
    State(state): State<ApiState>,
    Query(params): Query<AlarmQueryParams>,
) -> Response {
    match state
        .db
        .query_active_alarms_with_status(params.category.as_deref(), params.name.as_deref())
        .await
    {
        Ok((list, has_active_alarms)) => {
            let mut response = Json(list).into_response();
            response.headers_mut().insert(
                HeaderName::from_static("x-has-active-alarms"),
                HeaderValue::from_static(if has_active_alarms { "true" } else { "false" }),
            );
            response
        }
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

pub(super) async fn get_alarm_history(
    State(state): State<ApiState>,
    Query(params): Query<AlarmQueryParams>,
) -> Response {
    let cats: Vec<&str> = match params.category.as_deref() {
        Some("alarm_p1") => vec!["alarm_p1"],
        Some("alarm_p2") => vec!["alarm_p2"],
        _ => vec!["alarm_p1", "alarm_p2"],
    };
    match state
        .db
        .query_alarm_event_logs(
            &cats,
            Some(&["came", "went", "ack"]), //, "event"
            params.name.as_deref(),
            params.from_ms,
            params.to_ms,
        )
        .await
    {
        Ok(list) => Json(list).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

pub(super) async fn acknowledge_alarms(
    State(state): State<ApiState>,
    Extension(user): Extension<AuthUser>,
    Json(payload): Json<AcknowledgeAlarmsRequest>,
) -> Response {
    if payload.tag_ids.is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            "Bitte mindestens einen Alarm auswählen.",
        )
            .into_response();
    }

    let active = match state.db.query_active_alarms(None, None).await {
        Ok(list) => list,
        Err(e) => return (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    };

    let active_by_tag: HashMap<i64, _> = active.into_iter().map(|a| (a.tag_id, a)).collect();
    let now_ms = Utc::now().timestamp_millis();
    let mut seen_ids: HashSet<i64> = HashSet::new();
    let mut created = Vec::new();

    for tag_id in payload.tag_ids {
        if !seen_ids.insert(tag_id) {
            continue;
        }
        let Some(alarm) = active_by_tag.get(&tag_id) else {
            print!(
                "TagId {} kann nicht quittiert werden, da es kein aktiver Alarm ist",
                &tag_id
            );
            continue;
        };

        let entry = AlarmEventLogEntry {
            id: 0,
            timestamp_ms: now_ms,
            tag_id: alarm.tag_id,
            tag_name: alarm.tag_name.clone(),
            category: alarm.category.clone(),
            event_type: "ack".to_string(),
            username: Some(user.username.clone()),
            message: format!(
                "Alarm '{}' quittiert durch '{}'",
                alarm.tag_name, user.username
            ),
        };

        if let Err(e) = state.db.append_alarm_event_log(entry.clone()).await {
            return (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response();
        }
        created.push(entry);
    }

    // Falls mehrere tag_ids gesendet wurden, sauberer und schneller über HashMap:
    let count = created.len();
    Json(AcknowledgeAlarmsResponse {
        acknowledged_count: count,
        entries: created,
    })
    .into_response()
}

pub(super) async fn get_event_logs(
    State(state): State<ApiState>,
    Query(params): Query<EventQueryParams>,
) -> Response {
    match state
        .db
        .query_alarm_event_logs(
            &["event"],
            Some(&["event"]),
            params.name.as_deref(),
            params.from_ms,
            params.to_ms,
        )
        .await
    {
        Ok(list) => Json(list).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

pub(super) async fn get_setpoint_change_logs(
    State(state): State<ApiState>,
    Query(params): Query<SetpointLogQueryParams>,
) -> Response {
    match state
        .db
        .query_setpoint_change_logs(params.name.as_deref(), params.from_ms, params.to_ms)
        .await
    {
        Ok(list) => Json(list).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}
