use illusio::status::{status_url, ServerStatus};

#[test]
fn builds_status_url() {
    assert_eq!(status_url("example.com"), "http://example.com:1212/status");
    assert_eq!(status_url("example.com/"), "http://example.com:1212/status");
    assert_eq!(
        status_url("ss14://game.example.com"),
        "http://game.example.com:1212/status"
    );
    assert_eq!(
        status_url("ss14s://game.example.com"),
        "https://game.example.com/status"
    );
    assert_eq!(
        status_url("https://example.com/"),
        "https://example.com/status"
    );
}

#[test]
fn parses_full_status_payload() {
    let raw = r#"{
        "name": "Тестовый сервер",
        "statusMessage": "<p>Добро пожаловать</p>",
        "tags": ["roleplay", "ru"],
        "softMaxPlayers": 80,
        "playerCount": 42
    }"#;
    let status: ServerStatus = serde_json::from_str(raw).expect("parse failed");
    assert_eq!(status.name, "Тестовый сервер");
    assert_eq!(status.tags.len(), 2);
    assert_eq!(status.soft_max_players, 80);
    assert_eq!(status.player_count, 42);
}

#[test]
fn parses_raw_snake_case_status() {
    let raw = r#"{
        "name": "S.T.A.L.K.E.R. Zona 14",
        "players": 6,
        "tags": ["lang:en", "rp:high"],
        "soft_max_players": 50,
        "run_level": 1,
        "round_start_time": "2026-12-06T11:45:10.9796533Z"
    }"#;
    let status: ServerStatus = serde_json::from_str(raw).expect("parse failed");
    assert_eq!(status.player_count, 6);
    assert_eq!(status.soft_max_players, 50);
    assert_eq!(status.run_level, 1);
    assert_eq!(status.round_start_time, "2026-12-06T11:45:10.9796533Z");
}

#[test]
fn parses_player_list_as_count() {
    let raw = r#"{"name":"Old","players":["alpha","beta","gamma"]}"#;
    let status: ServerStatus = serde_json::from_str(raw).expect("parse failed");
    assert_eq!(status.player_count, 3);
}

#[test]
fn tolerates_missing_fields() {
    let status: ServerStatus = serde_json::from_str("{}").expect("parse failed");
    assert_eq!(status.name, "");
    assert_eq!(status.player_count, 0);
    assert!(status.tags.is_empty());
}
