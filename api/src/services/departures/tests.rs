use super::*;
use serde_json::{Value, json};
use wiremock::{Mock, MockServer, ResponseTemplate, matchers::method};

const STOP: StopId = StopId(1000);

fn at(value: &str) -> DateTime<Utc> {
    value.parse().unwrap()
}

fn now() -> DateTime<Utc> {
    at("2026-11-30T21:00:00Z")
}

fn row(line: &str, destination: &str, planned: &str, expected: &str) -> Value {
    json!({
        "plannedTime": planned,
        "time": expected,
        "line": line,
        "destination": destination,
        "stopNr": 1000,
        "stopName": "Amagerhallen",
    })
}

fn evening_rows() -> Value {
    json!([
        row(
            "34",
            "Vestamager",
            "2026-11-30T22:05:00",
            "2026-11-30T22:05:00"
        ),
        row(
            "32",
            "Lufthavnen",
            "2026-11-30T22:15:00",
            "2026-11-30T22:20:30.250"
        ),
        row(
            "34",
            "Vestamager",
            "2026-11-30T22:40:00",
            "2026-11-30T22:40:00"
        ),
    ])
}

fn board_at(offsets_minutes: &[i64]) -> Board {
    Board {
        stop: Stop {
            id: STOP,
            name: None,
        },
        fetched_at: now(),
        departures: offsets_minutes
            .iter()
            .map(|minutes| Departure {
                line: "34".to_owned(),
                destination: "Vestamager".to_owned(),
                planned_at: now() + chrono::Duration::minutes(*minutes),
                expected_at: now() + chrono::Duration::minutes(*minutes),
            })
            .collect(),
    }
}

fn service(server: &MockServer) -> DeparturesService {
    DeparturesService::configure(Some(&server.uri()), Some("1000"))
        .unwrap()
        .unwrap()
}

async fn serve(server: &MockServer, template: ResponseTemplate) {
    server.reset().await;
    Mock::given(method("GET"))
        .respond_with(template)
        .mount(server)
        .await;
}

async fn request_count(server: &MockServer) -> usize {
    server.received_requests().await.unwrap().len()
}

fn minutes(count: i64) -> chrono::Duration {
    chrono::Duration::minutes(count)
}

fn unavailable() -> Value {
    json!({ "state": "unavailable", "reason": "provider-unavailable" })
}

#[test]
fn refresh_waits_until_the_last_departure_leaves_clamped_to_ten_and_sixty_minutes() {
    let cases: [(&[i64], i64); 8] = [
        (&[2, 4, 6, 8, 10], 10),
        (&[10, 20, 30, 40, 50], 50),
        (&[30, 90, 150, 200, 300], 60),
        (&[5, 400], 60),
        (&[5], 10),
        (&[40], 40),
        (&[], 60),
        (&[3, 5, 7, 9, 12], 12),
    ];
    for (offsets, expected) in cases {
        assert_eq!(
            RefreshSchedule::after_fetch(Ok(&board_at(offsets)), now()),
            RefreshSchedule::Scheduled {
                at: now() + minutes(expected)
            },
            "{offsets:?}"
        );
    }
}

#[test]
fn refresh_after_a_failure_backs_off_five_minutes_and_is_due_exactly_then() {
    let schedule = RefreshSchedule::after_fetch(Err(()), now());
    assert_eq!(
        schedule,
        RefreshSchedule::Backoff {
            until: now() + minutes(5)
        }
    );
    assert!(!schedule.is_due(now() + minutes(5) - chrono::Duration::seconds(1)));
    assert!(schedule.is_due(now() + minutes(5)));
    assert!(RefreshSchedule::Unattempted.is_due(now()));
}

#[test]
fn naive_copenhagen_times_become_utc_across_winter_summer_and_fractions() {
    let body = json!([
        row(
            "34",
            "Vestamager",
            "2026-11-30T22:05:00",
            "2026-11-30T22:06:32.097"
        ),
        row(
            "32",
            "Lufthavnen",
            "2026-07-01T10:00:00",
            "2026-07-01T10:00:00"
        ),
    ]);
    let board = provider::parse_board(body.to_string().as_bytes(), STOP, now()).unwrap();
    let times: Vec<_> = board
        .departures
        .iter()
        .map(|d| (d.planned_at, d.expected_at))
        .collect();
    assert_eq!(
        times,
        [
            (at("2026-07-01T08:00:00Z"), at("2026-07-01T08:00:00Z")),
            (at("2026-11-30T21:05:00Z"), at("2026-11-30T21:06:32.097Z")),
        ]
    );
}

#[test]
fn nonexistent_local_times_are_dropped_and_ambiguous_ones_take_the_earliest_instant() {
    let body = json!([
        row(
            "34",
            "Vestamager",
            "2026-03-29T02:30:00",
            "2026-03-29T02:30:00"
        ),
        row(
            "34",
            "Vestamager",
            "2026-10-25T02:30:00",
            "2026-10-25T02:30:00"
        ),
    ]);
    let board = provider::parse_board(body.to_string().as_bytes(), STOP, now()).unwrap();
    assert_eq!(board.departures.len(), 1);
    assert_eq!(board.departures[0].expected_at, at("2026-10-25T00:30:00Z"));
}

#[test]
fn a_payload_whose_every_row_is_malformed_is_a_provider_failure() {
    let body = json!([
        row("34", "Vestamager", "not a time", "not a time"),
        json!({ "line": 34 }),
    ]);
    assert!(provider::parse_board(body.to_string().as_bytes(), StopId(1000), now()).is_err());
    assert!(provider::parse_board(b"[]", StopId(1000), now()).is_ok());
}

#[test]
fn malformed_rows_are_dropped_without_losing_the_board() {
    let mut missing_line = row(
        "34",
        "Vestamager",
        "2026-11-30T22:30:00",
        "2026-11-30T22:30:00",
    );
    missing_line.as_object_mut().unwrap().remove("line");
    let body = json!([
        row(
            "34",
            "Vestamager",
            "2026-11-30T22:50:00",
            "2026-11-30T22:50:00"
        ),
        row("34", "Vestamager", "not a time", "2026-11-30T22:10:00"),
        row(
            "34",
            "Vestamager",
            "2026-11-30T22:10:00",
            "2026-11-30T22:10:00Z"
        ),
        row("34", "  ", "2026-11-30T22:10:00", "2026-11-30T22:10:00"),
        row(
            "",
            "Vestamager",
            "2026-11-30T22:10:00",
            "2026-11-30T22:10:00"
        ),
        json!({ "line": 34, "destination": "Vestamager", "plannedTime": "2026-11-30T22:10:00", "time": "2026-11-30T22:10:00" }),
        missing_line,
        json!("garbage"),
        row(
            "32",
            "Lufthavnen",
            "2026-11-30T22:20:00",
            "2026-11-30T22:20:00"
        ),
    ]);
    let board = provider::parse_board(body.to_string().as_bytes(), STOP, now()).unwrap();
    let lines: Vec<_> = board
        .departures
        .iter()
        .map(|d| (d.line.as_str(), d.expected_at))
        .collect();
    assert_eq!(
        lines,
        [
            ("32", at("2026-11-30T21:20:00Z")),
            ("34", at("2026-11-30T21:50:00Z")),
        ]
    );
    assert_eq!(board.stop.name.as_deref(), Some("Amagerhallen"));
    assert!(provider::parse_board(b"{}", STOP, now()).is_err());
    assert!(provider::parse_board(b"not json", STOP, now()).is_err());
}

#[test]
fn configuration_is_both_variables_or_neither() {
    assert!(matches!(DeparturesService::configure(None, None), Ok(None)));
    assert!(DeparturesService::configure(Some("http://127.0.0.1:1"), None).is_err());
    assert!(DeparturesService::configure(None, Some("1000")).is_err());
    assert!(DeparturesService::configure(Some("not a url"), Some("1000")).is_err());
    assert!(DeparturesService::configure(Some("ftp://127.0.0.1"), Some("1000")).is_err());
    assert!(DeparturesService::configure(Some("http://127.0.0.1:1"), Some("-1")).is_err());
}

#[tokio::test]
async fn serves_one_fetch_filtered_to_upcoming_departures_soonest_first() {
    let server = MockServer::start().await;
    serve(
        &server,
        ResponseTemplate::new(200).set_body_json(evening_rows()),
    )
    .await;
    let service = service(&server);

    let first = serde_json::to_value(service.read_at(None, now()).await).unwrap();
    assert_eq!(
        first,
        json!({
            "state": "available",
            "board": {
                "stop": { "id": 1000, "name": "Amagerhallen" },
                "fetched_at": "2026-11-30T21:00:00Z",
                "departures": [
                    { "line": "34", "destination": "Vestamager",
                      "planned_at": "2026-11-30T21:05:00Z", "expected_at": "2026-11-30T21:05:00Z" },
                    { "line": "32", "destination": "Lufthavnen",
                      "planned_at": "2026-11-30T21:15:00Z", "expected_at": "2026-11-30T21:20:30.250Z" },
                    { "line": "34", "destination": "Vestamager",
                      "planned_at": "2026-11-30T21:40:00Z", "expected_at": "2026-11-30T21:40:00Z" },
                ],
            }
        })
    );
    let later = serde_json::to_value(service.read_at(None, now() + minutes(10)).await).unwrap();
    let lines: Vec<_> = later["board"]["departures"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["expected_at"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(lines, ["2026-11-30T21:20:30.250Z", "2026-11-30T21:40:00Z"]);
    assert_eq!(request_count(&server).await, 1);
    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests[0].url.path(), "/api/departures/stop/1000");
}

#[tokio::test]
async fn refetches_when_the_last_departure_leaves() {
    let server = MockServer::start().await;
    serve(
        &server,
        ResponseTemplate::new(200).set_body_json(evening_rows()),
    )
    .await;
    let service = service(&server);
    service.read_at(None, now()).await;
    service.read_at(None, now() + minutes(39)).await;
    assert_eq!(request_count(&server).await, 1);
    service.read_at(None, now() + minutes(40)).await;
    assert_eq!(request_count(&server).await, 2);
}

#[tokio::test]
async fn no_content_is_an_empty_board_without_a_stop_name() {
    let server = MockServer::start().await;
    serve(&server, ResponseTemplate::new(204)).await;
    let read = serde_json::to_value(service(&server).read_at(None, now()).await).unwrap();
    assert_eq!(
        read,
        json!({
            "state": "available",
            "board": {
                "stop": { "id": 1000, "name": null },
                "fetched_at": "2026-11-30T21:00:00Z",
                "departures": [],
            }
        })
    );
}

#[tokio::test]
async fn a_failed_refresh_with_nothing_upcoming_is_unavailable_and_backs_off_five_minutes() {
    let server = MockServer::start().await;
    let rows = json!([
        row(
            "34",
            "Vestamager",
            "2026-11-30T22:05:00",
            "2026-11-30T22:05:00"
        ),
        row(
            "34",
            "Vestamager",
            "2026-11-30T22:10:00",
            "2026-11-30T22:10:00"
        ),
    ]);
    serve(&server, ResponseTemplate::new(200).set_body_json(rows)).await;
    let service = service(&server);
    service.read_at(None, now()).await;

    serve(
        &server,
        ResponseTemplate::new(503).set_body_string("synthetic-private-error"),
    )
    .await;
    let failed = service.read_at(None, now() + minutes(15)).await;
    assert_eq!(serde_json::to_value(failed).unwrap(), unavailable());
    assert_eq!(request_count(&server).await, 1);
    let held = service.read_at(None, now() + minutes(19)).await;
    assert_eq!(serde_json::to_value(held).unwrap(), unavailable());
    assert_eq!(request_count(&server).await, 1);

    service.read_at(None, now() + minutes(20)).await;
    assert_eq!(request_count(&server).await, 2);
    serve(
        &server,
        ResponseTemplate::new(200).set_body_json(evening_rows()),
    )
    .await;
    let recovered = serde_json::to_value(service.read_at(None, now() + minutes(25)).await).unwrap();
    assert_eq!(recovered["state"], "available");
    assert_eq!(request_count(&server).await, 1);
}

#[tokio::test]
async fn a_failed_refresh_keeps_serving_departures_that_are_still_upcoming() {
    let server = MockServer::start().await;
    serve(
        &server,
        ResponseTemplate::new(200).set_body_json(evening_rows()),
    )
    .await;
    let service = service(&server);
    service.read_at(None, now()).await;
    serve(&server, ResponseTemplate::new(500)).await;
    let read = serde_json::to_value(service.read_at(None, now() + minutes(20)).await).unwrap();
    assert_eq!(read["state"], "available");
    assert_eq!(read["board"]["fetched_at"], "2026-11-30T21:00:00Z");
    assert_eq!(read["board"]["departures"].as_array().unwrap().len(), 2);
}

#[tokio::test]
async fn an_empty_refresh_keeps_the_last_known_stop_name() {
    let server = MockServer::start().await;
    let single = json!([row(
        "34",
        "Vestamager",
        "2026-11-30T22:05:00",
        "2026-11-30T22:05:00"
    )]);
    serve(&server, ResponseTemplate::new(200).set_body_json(single)).await;
    let service = service(&server);
    service.read_at(None, now()).await;
    serve(&server, ResponseTemplate::new(204)).await;
    let read = serde_json::to_value(service.read_at(None, now() + minutes(60)).await).unwrap();
    assert_eq!(read["state"], "available");
    assert_eq!(read["board"]["stop"]["name"], "Amagerhallen");
    assert_eq!(read["board"]["departures"], json!([]));
}

#[tokio::test]
async fn a_ninth_stop_evicts_the_stop_fetched_longest_ago() {
    let server = MockServer::start().await;
    serve(
        &server,
        ResponseTemplate::new(200).set_body_json(evening_rows()),
    )
    .await;
    let service = service(&server);
    for offset in 0..9_i64 {
        let stop = (offset != 0).then(|| StopId(1000 + u32::try_from(offset).unwrap()));
        service
            .read_at(stop, now() + chrono::Duration::seconds(offset))
            .await;
    }
    assert_eq!(service.caches.lock().await.len(), MAX_STOPS);
    assert_eq!(request_count(&server).await, 9);

    service
        .read_at(Some(StopId(1001)), now() + chrono::Duration::seconds(10))
        .await;
    assert_eq!(request_count(&server).await, 9);

    service
        .read_at(None, now() + chrono::Duration::seconds(11))
        .await;
    assert_eq!(request_count(&server).await, 10);
    assert_eq!(service.caches.lock().await.len(), MAX_STOPS);
}

#[tokio::test]
async fn an_oversized_body_is_a_provider_failure() {
    let server = MockServer::start().await;
    serve(
        &server,
        ResponseTemplate::new(200)
            .set_body_string("[".to_owned() + &" ".repeat(MAX_BODY_BYTES) + "]"),
    )
    .await;
    let read = serde_json::to_value(service(&server).read_at(None, now()).await).unwrap();
    assert_eq!(read, unavailable());
}
