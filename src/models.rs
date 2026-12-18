use serde::{Deserialize, Serialize};
use sqlx::{
    decode::Decode,
    encode::Encode,
    error::BoxDynError,
    sqlite::{SqliteArgumentValue, SqliteTypeInfo, SqliteValueRef},
    Type,
};
use std::borrow::Cow;
use std::fmt;

/// Benutzerrollen in aufsteigender Berechtigungsreihenfolge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UserRole {
    Viewer = 1,
    Basic = 2,
    Operator = 3,
    Admin = 4,
}

impl UserRole {
    pub fn from_db_str(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "admin" => Self::Admin,
            "operator" => Self::Operator,
            "basic" => Self::Basic,
            _ => Self::Viewer,
        }
    }

    pub fn parse_strict(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "viewer" => Some(Self::Viewer),
            "basic" => Some(Self::Basic),
            "operator" => Some(Self::Operator),
            "admin" => Some(Self::Admin),
            _ => None,
        }
    }

    /// Prüft, ob die Rolle den Sollwert eines Tags mit optionaler Mindestrolle schreiben darf.
    /// Standard-Mindestrolle (wenn `None` oder leer) ist `Operator`.
    pub fn can_write_setpoint(&self, min_write_role: Option<&str>) -> bool {
        let required = min_write_role
            .and_then(Self::parse_strict)
            .unwrap_or(Self::Operator);
        *self >= required
    }
}

/// Protokoll-Kategorie eines Tags (`none`, `alarm_p1`, `alarm_p2`, `event`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LogCategory {
    None,
    AlarmP1,
    AlarmP2,
    Event,
}

impl fmt::Display for LogCategory {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            LogCategory::AlarmP1 => write!(f, "Prio 1"),
            LogCategory::AlarmP2 => write!(f, "Prio 2"),
            LogCategory::Event => write!(f, "Ereignis"),
            LogCategory::None => write!(f, ""),
        }
    }
}

impl LogCategory {
    pub fn from_db_str(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "alarm_p1" | "alarm1" | "p1" => Self::AlarmP1,
            "alarm_p2" | "alarm2" | "p2" => Self::AlarmP2,
            "event" => Self::Event,
            _ => Self::None,
        }
    }

    pub fn parse_strict(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "none" | "" => Some(Self::None),
            "alarm_p1" => Some(Self::AlarmP1),
            "alarm_p2" => Some(Self::AlarmP2),
            "event" => Some(Self::Event),
            _ => None,
        }
    }

    pub fn as_db_str(&self) -> &'static str {
        match self {
            Self::None => "none",
            Self::AlarmP1 => "alarm_p1",
            Self::AlarmP2 => "alarm_p2",
            Self::Event => "event",
        }
    }
}

impl Type<sqlx::Sqlite> for LogCategory {
    fn type_info() -> SqliteTypeInfo {
        <String as Type<sqlx::Sqlite>>::type_info()
    }

    fn compatible(ty: &SqliteTypeInfo) -> bool {
        <String as Type<sqlx::Sqlite>>::compatible(ty)
    }
}

impl<'q> Encode<'q, sqlx::Sqlite> for LogCategory {
    fn encode_by_ref(
        &self,
        buf: &mut Vec<SqliteArgumentValue<'q>>,
    ) -> Result<sqlx::encode::IsNull, BoxDynError> {
        <String as Encode<'q, sqlx::Sqlite>>::encode_by_ref(&self.as_db_str().to_string(), buf)
    }
}

impl<'r> Decode<'r, sqlx::Sqlite> for LogCategory {
    fn decode(value: SqliteValueRef<'r>) -> Result<Self, BoxDynError> {
        let s: Cow<'r, str> = <Cow<'r, str> as Decode<'r, sqlx::Sqlite>>::decode(value)?;
        Ok(Self::from_db_str(&s))
    }
}

/// Konfigurationsdaten einer OPC-UA-fähigen SPS bzw. eines Endpoints.
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct PlcConfig {
    pub id: i64,
    pub name: String,
    pub endpoint_url: String,
    pub security_policy: String,
    pub message_mode: String,
    pub username: Option<String>,
    pub password: Option<String>,
    /// Optionaler Pfad zum Benutzerzertifikat (DER/PEM) für zertifikatsbasierte Anmeldung.
    pub user_cert_path: Option<String>,
    /// Optionaler Pfad zum privaten Schlüssel eines Benutzerzertifikats.
    pub user_private_key_path: Option<String>,
}

/// Konfigurationsdaten eines einzelnen OPC-UA-Messpunkts (Tags).
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct TagConfig {
    pub id: i64,
    pub plc_id: i64,
    pub name: String,
    pub node_id: String,
    pub data_type: ValueKind,
    /// Optionale physikalische Einheit des Messwerts (z. B. `°C`, `bar`, `rpm`).
    pub unit: Option<String>,
    pub deadband: f64,
    pub sampling_interval_ms: i64,
    /// `true`: dauerhaft in Tages-SQLite speichern; `false`: nur bei aktivem Dashboard abonnieren.
    pub log_enabled: bool,
    /// `true`: Tag darf in der SPS beschrieben werden (`false` = readonly).
    pub writable: bool,
    /// Optionale strengere Mindestrolle zum Schreiben (`None` = `operator`, sonst z. B. `basic` oder `admin`).
    pub min_write_role: Option<String>,
    /// Protokoll-Kategorie des Tags (`none`, `alarm_p1`, `alarm_p2`, `event`).
    pub log_category: LogCategory,
}

/// Eintrag im Alarm- und Ereignisprotokoll (Tagesdatenbank).
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct AlarmEventLogEntry {
    pub id: i64,
    pub timestamp_ms: i64,
    pub tag_id: i64,
    pub tag_name: String,
    /// `'alarm_p1'`, `'alarm_p2'` oder `'event'`
    pub category: String,
    /// `'came'`, `'went'`, `'ack'` oder `'event'`
    pub event_type: String,
    pub username: Option<String>,
    pub message: String,
}

/// Eintrag im Sollwertänderungs-Protokoll (Tagesdatenbank).
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct SetpointChangeLogEntry {
    pub id: i64,
    pub timestamp_ms: i64,
    pub tag_id: i64,
    pub tag_name: String,
    pub old_value: Option<f64>,
    pub new_value: f64,
    pub unit: Option<String>,
    pub username: Option<String>,
    /// `'ui'` oder `'plc'`
    pub source: String,
}

/// Knoten-Eintrag beim Browsen des OPC-UA-Adressraums.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrowseNodeItem {
    pub node_id: String,
    pub browse_name: String,
    pub display_name: String,
    pub node_class: String,
    pub is_variable: bool,
    pub suggested_data_type: ValueKind,
    pub opcua_data_type: Option<String>,
    pub writable: bool,
}

/// Gespeicherte Chart-Konfiguration (`/chart/:chart_id`).
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct ChartConfig {
    pub id: i64,
    pub title: String,
    pub tag_ids_json: String,
    pub default_range_hours: i64,
}

/// Gespeicherte Grid-Dashboard-Konfiguration (`/dashboard/:dashboard_id`).
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct DashboardConfig {
    pub id: i64,
    pub title: String,
    pub widgets_json: String,
}

/// Gespeicherte Sollwert-Seite (`/setpoint/:setpoint_id`).
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct SetpointViewConfig {
    pub id: i64,
    pub title: String,
}

/// Einzelne Sollwert-Zeile einer Setpoint-Seite.
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct SetpointItemConfig {
    pub id: i64,
    pub view_id: i64,
    pub description: String,
    pub actual_tag_id: i64,
    pub setpoint_tag_id: i64,
    pub min_val: f64,
    pub max_val: f64,
    pub sort_order: i64,
}

/// Aktueller Live-Wert eines Tags im Arbeitsspeicher.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LiveTagValue {
    pub tag_id: i64,
    pub timestamp_ms: i64,
    pub value: f64,
}

/// Unterstützte logische Datentypen für Tag-Werte.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ValueKind {
    Bool,
    Int,
    Real,
}

impl ValueKind {
    pub fn from_db_str(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "bool" | "boolean" => Self::Bool,
            "int" | "integer" => Self::Int,
            _ => Self::Real,
        }
    }

    pub fn as_db_str(&self) -> &'static str {
        match self {
            Self::Bool => "bool",
            Self::Int => "int",
            Self::Real => "real",
        }
    }
}

impl Type<sqlx::Sqlite> for ValueKind {
    fn type_info() -> SqliteTypeInfo {
        <String as Type<sqlx::Sqlite>>::type_info()
    }

    fn compatible(ty: &SqliteTypeInfo) -> bool {
        <String as Type<sqlx::Sqlite>>::compatible(ty)
    }
}

impl<'q> Encode<'q, sqlx::Sqlite> for ValueKind {
    fn encode_by_ref(
        &self,
        buf: &mut Vec<SqliteArgumentValue<'q>>,
    ) -> Result<sqlx::encode::IsNull, BoxDynError> {
        <String as Encode<'q, sqlx::Sqlite>>::encode_by_ref(&self.as_db_str().to_string(), buf)
    }
}

impl<'r> Decode<'r, sqlx::Sqlite> for ValueKind {
    fn decode(value: SqliteValueRef<'r>) -> Result<Self, BoxDynError> {
        let s: Cow<'r, str> = <Cow<'r, str> as Decode<'r, sqlx::Sqlite>>::decode(value)?;
        Ok(Self::from_db_str(&s))
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
pub enum TypedValue {
    Bool(bool),
    Int(i64),
    Real(f64),
}

impl TypedValue {
    pub fn as_f64(&self) -> f64 {
        match self {
            Self::Bool(b) => {
                if *b {
                    1.0
                } else {
                    0.0
                }
            }
            Self::Int(i) => *i as f64,
            Self::Real(r) => *r,
        }
    }

    pub fn from_storage(kind: ValueKind, raw_val: f64) -> Self {
        match kind {
            ValueKind::Bool => Self::Bool(raw_val != 0.0),
            ValueKind::Int => Self::Int(raw_val.round() as i64),
            ValueKind::Real => Self::Real(raw_val),
        }
    }
}

#[derive(Debug, Clone)]
pub struct DataPoint {
    pub tag_id: i64,
    pub timestamp_ms: i64,
    pub value: TypedValue,
}

#[derive(Debug, Clone, Serialize)]
pub struct ApiDataPoint {
    pub ts: i64,
    pub val: TypedValue,
}
