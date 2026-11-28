use serde::{Deserialize, Serialize};
use std::fmt;
use strum::{Display, EnumMessage, EnumString, VariantArray};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum SqlDialect {
    Postgresql,
    Sqlite,
}

impl fmt::Display for SqlDialect {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SqlDialect::Postgresql => write!(f, "PostgreSQL"),
            SqlDialect::Sqlite => write!(f, "SQLite"),
        }
    }
}

#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    Serialize,
    Deserialize,
    Display,
    EnumMessage,
    EnumString,
    VariantArray,
)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[strum(serialize_all = "SCREAMING_SNAKE_CASE")]
pub enum SourceType {
    #[strum(message = "PostgreSQL")]
    Postgresql,
    #[strum(message = "Supabase")]
    Supabase,
    #[strum(message = "SQLite")]
    Sqlite,
    #[strum(message = "Sopho demo data")]
    Demo,
}

impl SourceType {
    pub fn from_str(source_type_name: &str) -> Result<Self, String> {
        <Self as std::str::FromStr>::from_str(source_type_name)
            .map_err(|_| format!("Invalid source type: {source_type_name}"))
    }

    pub fn display_name(self) -> &'static str {
        self.get_message()
            .unwrap_or_else(|| panic!("{MISSING_SOURCE_TYPE_DISPLAY_NAME_MESSAGE}: {self}"))
    }

    pub fn to_sql_dialect(self) -> SqlDialect {
        match self {
            SourceType::Postgresql | SourceType::Supabase => SqlDialect::Postgresql,
            SourceType::Sqlite | SourceType::Demo => SqlDialect::Sqlite,
        }
    }

    pub fn is_offered_for_new_connections(self) -> bool {
        match self {
            SourceType::Postgresql | SourceType::Supabase | SourceType::Sqlite => true,
            SourceType::Demo => false,
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ConnectionStatus {
    Active,
    Inactive,
    Failed,
}

impl ConnectionStatus {
    pub fn from_str(s: &str) -> Result<Self, String> {
        match s {
            "ACTIVE" => Ok(ConnectionStatus::Active),
            "INACTIVE" => Ok(ConnectionStatus::Inactive),
            "FAILED" => Ok(ConnectionStatus::Failed),
            _ => Err(format!("Invalid connection status: {}", s)),
        }
    }
}

impl fmt::Display for ConnectionStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            ConnectionStatus::Active => "ACTIVE",
            ConnectionStatus::Inactive => "INACTIVE",
            ConnectionStatus::Failed => "FAILED",
        })
    }
}

pub const CONNECTION_NOT_FOUND_MESSAGE: &str = "Connection not found";
pub const MISSING_SOURCE_TYPE_DISPLAY_NAME_MESSAGE: &str =
    "a source type was declared without a display name";
pub const DEMO_CONNECTION_NAME: &str = "Ecommerce Sales Demo";
pub const DEMO_CONNECTION_DESCRIPTION: &str = "Demo database with ecommerce sales data";
pub const DEMO_CONNECTION_NOT_CHANGEABLE_MESSAGE: &str =
    "The Sopho demo data connection cannot be created, edited or shared.";

#[cfg(test)]
mod tests {
    use super::{SourceType, SqlDialect};
    use strum::VariantArray;

    #[test]
    fn every_source_type_has_its_display_name() {
        let display_names: Vec<&str> = SourceType::VARIANTS
            .iter()
            .map(|source_type| source_type.display_name())
            .collect();
        assert_eq!(
            display_names,
            ["PostgreSQL", "Supabase", "SQLite", "Sopho demo data"]
        );
    }

    #[test]
    fn the_demo_type_uses_the_sqlite_dialect_and_is_not_offered() {
        assert!(matches!(
            SourceType::Demo.to_sql_dialect(),
            SqlDialect::Sqlite
        ));
        assert_eq!(SourceType::Demo.to_string(), "DEMO");
        let offered_source_types: Vec<SourceType> = SourceType::VARIANTS
            .iter()
            .copied()
            .filter(|source_type| source_type.is_offered_for_new_connections())
            .collect();
        assert_eq!(
            offered_source_types,
            [
                SourceType::Postgresql,
                SourceType::Supabase,
                SourceType::Sqlite
            ]
        );
    }
}
