mod common;

use common::{StubServer, openhome, stderr, stdout, test_api_key};

const BOARD: &str = r#"{"state":"available","board":{"stop":{"id":1000,"name":"Amagerhallen"},"fetched_at":"2026-11-30T21:00:00Z","departures":[{"line":"34","destination":"Vestamager","planned_at":"2026-11-30T21:05:00Z","expected_at":"2026-11-30T21:05:00Z"}]}}"#;

#[test]
fn departures_gets_the_default_board_and_prints_json() {
    let api_key = test_api_key("departures");
    let server = StubServer::start("200 OK", BOARD);

    let output = openhome()
        .args(["--url", &server.url, "departures"])
        .env("OPENHOME_API_KEY", &api_key)
        .output()
        .expect("run openhome");

    let request = server.request();
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&stdout(&output)).expect("stdout is JSON"),
        serde_json::from_str::<serde_json::Value>(BOARD).expect("fixture is JSON")
    );
    assert!(request.starts_with("GET /api/departures HTTP/1.1\r\n"));
    assert!(
        request
            .to_ascii_lowercase()
            .contains(&format!("authorization: bearer {api_key}").to_ascii_lowercase())
    );
}

#[test]
fn departures_stop_flag_asks_for_that_stop() {
    let server = StubServer::start("200 OK", BOARD);

    let output = openhome()
        .args(["--url", &server.url, "departures", "--stop", "1000"])
        .env("OPENHOME_API_KEY", test_api_key("departures-stop"))
        .output()
        .expect("run openhome");

    let request = server.request();
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(request.starts_with("GET /api/departures?stop=1000 HTTP/1.1\r\n"));
}

#[test]
fn non_numeric_stop_is_rejected_before_any_request() {
    let server = StubServer::start("200 OK", BOARD);

    let output = openhome()
        .args(["--url", &server.url, "departures", "--stop", "abc"])
        .env("OPENHOME_API_KEY", test_api_key("departures-invalid"))
        .output()
        .expect("run openhome");

    server.assert_no_request();
    assert!(!output.status.success());
    assert!(stdout(&output).is_empty());
}

#[test]
fn departures_help_says_the_first_departure_is_the_next_bus() {
    let output = openhome()
        .args(["departures", "--help"])
        .output()
        .expect("run openhome");

    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stdout(&output).contains("soonest first"));
    assert!(stdout(&output).contains("the first one is the next bus"));
}
