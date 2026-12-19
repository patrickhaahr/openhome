use crate::common::{StubServer, openhome, stderr, stdout, test_api_key};
use serde_json::{Value, json};

#[test]
fn weather_gets_the_home_forecast_and_preserves_each_state() {
    let api_key = test_api_key("weather");
    for reply in [
        json!({"state": "fresh", "forecast": {"current": {"temperature_c": 9.3}}}),
        json!({"state": "stale", "forecast": {"current": null, "days": [{"high_c": 12.6}]}}),
        json!({"state": "unavailable", "reason": "provider-unavailable"}),
    ] {
        let server = StubServer::start("200 OK", reply.to_string());
        let output = openhome()
            .args(["--url", &server.url, "weather"])
            .env("OPENHOME_API_KEY", &api_key)
            .output()
            .expect("run openhome");

        assert!(output.status.success(), "{}", stderr(&output));
        let request = server.request();
        assert!(request.starts_with("GET /api/weather HTTP/1.1\r\n"));
        assert!(
            request
                .to_ascii_lowercase()
                .contains(&format!("authorization: bearer {api_key}").to_ascii_lowercase())
        );
        assert_eq!(
            serde_json::from_str::<Value>(&stdout(&output)).expect("stdout is JSON"),
            reply
        );
    }
}
