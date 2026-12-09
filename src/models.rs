use serde::{Deserialize, Serialize};
use sqlx::{
    decode::Decode,
    encode::Encode,
    error::BoxDynError,
    sqlite::{SqliteArgumentValue, SqliteTypeInfo, SqliteValueRef},
    Type,
};
use std::borrow::Cow;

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
    /// Optionaler Pfad zum privaten Schlüsseleines Benutzerzertifikats.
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