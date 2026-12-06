use serde::{Deserialize, Serialize};
use std::time::Duration;

use crate::hub::normalize_server_address;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ServerStatus {
    #[serde(default)]
    pub name: String,
    #[serde(default, rename = "statusMessage", alias = "status_message")]
    pub status_message: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default, rename = "softMaxPlayers", alias = "soft_max_players")]
    pub soft_max_players: i64,
    #[serde(
        default,
        rename = "playerCount",
        alias = "players",
        deserialize_with = "deserialize_player_count"
    )]
    pub player_count: i64,
    #[serde(default, rename = "roundStartTime", alias = "round_start_time")]
    pub round_start_time: String,
    #[serde(default, rename = "runLevel", alias = "run_level")]
    pub run_level: i64,
    #[serde(default, rename = "roundId", alias = "round_id")]
    pub round_id: i64,
}

fn deserialize_player_count<'de, D>(deserializer: D) -> Result<i64, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(match value {
        serde_json::Value::Number(number) => number
            .as_i64()
            .or_else(|| number.as_f64().map(|value| value as i64))
            .unwrap_or(0),
        serde_json::Value::String(text) => text.trim().parse().unwrap_or(0),
        serde_json::Value::Array(items) => items.len() as i64,
        _ => 0,
    })
}

pub fn status_url(server_url: &str) -> String {
    format!(
        "{}/status",
        normalize_server_address(server_url).trim_end_matches('/')
    )
}

pub fn fetch_status(server_url: &str) -> Result<ServerStatus, String> {
    let client = crate::http::with_route(
        reqwest::blocking::Client::builder(),
        crate::http::Route::Launcher,
    )
    .timeout(Duration::from_secs(15))
    .build()
    .map_err(|error| error.to_string())?;
    let response = client
        .get(status_url(server_url))
        .send()
        .map_err(|error| error.to_string())?;
    let response = response
        .error_for_status()
        .map_err(|error| format!("сервер ответил с ошибкой: {error}"))?;
    response
        .json::<ServerStatus>()
        .map_err(|error| format!("не удалось разобрать статус: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_snake_case_status() {
        let raw = r#"{
            "name": "Зона 14",
            "players": 6,
            "tags": ["lang:en", "rp:high"],
            "map": "StalkerMap",
            "soft_max_players": 50,
            "panic_bunker": false,
            "run_level": 1,
            "round_start_time": "2026-12-06T11:45:10.9796533Z"
        }"#;
        let status: ServerStatus = serde_json::from_str(raw).expect("parse failed");
        assert_eq!(status.name, "Зона 14");
        assert_eq!(status.player_count, 6);
        assert_eq!(status.soft_max_players, 50);
        assert_eq!(status.run_level, 1);
        assert_eq!(status.round_start_time, "2026-12-06T11:45:10.9796533Z");
    }

    #[test]
    fn parses_camel_case_and_player_lists() {
        let raw = r#"{
            "name": "Legacy",
            "playerCount": 42,
            "softMaxPlayers": 80,
            "roundStartTime": "2026-01-01T10:00:00Z"
        }"#;
        let status: ServerStatus = serde_json::from_str(raw).expect("parse failed");
        assert_eq!(status.player_count, 42);
        assert_eq!(status.soft_max_players, 80);
        assert_eq!(status.round_start_time, "2026-01-01T10:00:00Z");
        let raw = r#"{"name":"Fresh","players":["a","b"]}"#;
        let status: ServerStatus = serde_json::from_str(raw).expect("parse failed");
        assert_eq!(status.player_count, 2);
    }
}
