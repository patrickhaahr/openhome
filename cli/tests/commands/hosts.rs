use super::common::{StubServer, openhome, stderr, stdout, test_api_key};
use serde_json::{Value, json};
use std::process::Output;

const ID: &str = "d1aa0940-f8cb-4642-92d3-68d940c4b0d7";
const OTHER: &str = "5ca4504e-a219-4cb7-b02b-a131d70166b0";

fn invoke(server: &StubServer, args: &[&str]) -> Output {
    openhome()
        .args(["--url", &server.url, "hosts"])
        .args(args)
        .env("OPENHOME_API_KEY", test_api_key("hosts"))
        .output()
        .expect("run openhome")
}

#[test]
fn status_preserves_unknown_and_offline() {
    for status in ["unknown", "offline", "online"] {
        let reply =
            json!({"host":"nika","status":status,"action":null,"phase":"idle","operation_id":null});
        let server = StubServer::start("200 OK", reply.to_string());
        let output = invoke(&server, &["nika", "status"]);
        assert!(output.status.success(), "{}", stderr(&output));
        assert_eq!(
            serde_json::from_slice::<Value>(&output.stdout).unwrap(),
            reply
        );
        let request = server.request();
        assert!(request.starts_with("GET /api/hosts/nika/status HTTP/1.1\r\n"));
        assert!(request.contains("authorization: Bearer test-hosts-"));
    }
}

#[test]
fn host_and_action_must_be_known_and_disruptive_actions_must_be_confirmed() {
    let server = StubServer::start("202 Accepted", "{}");
    for args in [
        &["unknown", "wake"][..],
        &["nika", "exec"],
        &["nika", "reboot"],
        &["zaza", "shutdown"],
        &["nika", "wake", "--wait", "0"],
    ] {
        let output = invoke(&server, args);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
    }
    server.assert_no_request();
}

#[test]
fn each_dispatch_posts_once_with_no_body_and_returns_pending() {
    for action in ["wake", "shutdown", "reboot"] {
        let reply = json!({"host":"zaza","status":"unknown","action":action,"phase":"pending","operation_id":ID});
        let server = StubServer::start("202 Accepted", reply.to_string());
        let mut args = vec!["zaza", action];
        if action != "wake" {
            args.push("--confirm");
        }
        let output = invoke(&server, &args);
        assert!(output.status.success(), "{}", stderr(&output));
        assert_eq!(
            serde_json::from_slice::<Value>(&output.stdout).unwrap(),
            reply
        );
        let request = server.request();
        assert!(request.starts_with(&format!("POST /api/hosts/zaza/{action} HTTP/1.1\r\n")));
        assert!(request.ends_with("\r\n\r\n"));
    }
}

fn pending() -> Value {
    json!({"host":"nika","action":"wake","status":"offline","phase":"pending","operation_id":ID})
}

#[test]
fn wait_only_succeeds_for_the_dispatched_action() {
    for (action, phase, id, success) in [
        ("wake", "completed", ID, true),
        ("wake", "timed_out", ID, false),
        ("wake", "failed", ID, false),
        ("reboot", "completed", ID, false),
        ("wake", "completed", OTHER, false),
    ] {
        let reply = json!({"host":"nika","action":action,"status":"online","phase":phase,"operation_id":id});
        let server = StubServer::sequence(vec![
            ("202 Accepted".into(), pending().to_string()),
            ("200 OK".into(), reply.to_string()),
        ]);
        let output = invoke(&server, &["nika", "wake", "--wait"]);
        assert_eq!(output.status.success(), success, "{}", stderr(&output));
        if success {
            assert_eq!(
                serde_json::from_slice::<Value>(&output.stdout).unwrap(),
                reply
            );
        } else {
            assert!(stdout(&output).is_empty());
        }
        let requests = server.requests::<2>();
        assert!(requests[0].starts_with("POST /api/hosts/nika/wake "));
        assert!(requests[1].starts_with("GET /api/hosts/nika/status "));
        for request in requests {
            assert!(request.contains("authorization: Bearer test-hosts-"));
        }
    }
}

#[test]
fn wait_stops_at_the_local_deadline() {
    let server = StubServer::sequence(vec![
        ("202 Accepted".into(), pending().to_string()),
        ("200 OK".into(), pending().to_string()),
    ]);
    let output = invoke(&server, &["nika", "wake", "--wait", "1"]);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("timed out"), "{}", stderr(&output));
    assert!(stdout(&output).is_empty());
    let [_, poll] = server.requests();
    assert!(poll.starts_with("GET /api/hosts/nika/status "));
}

#[test]
fn unexpected_dispatch_status_or_mismatched_response_fails() {
    let mut wrong_host = pending();
    wrong_host["host"] = json!("zaza");
    let mut empty_id = pending();
    empty_id["operation_id"] = json!("");
    let mut missing_id = pending();
    missing_id.as_object_mut().unwrap().remove("operation_id");
    for (status, body) in [
        ("200 OK", pending()),
        ("409 Conflict", json!({})),
        ("202 Accepted", wrong_host),
        ("202 Accepted", empty_id),
        ("202 Accepted", missing_id),
    ] {
        let server = StubServer::start(status, body.to_string());
        let output = invoke(&server, &["nika", "wake"]);
        assert!(!output.status.success());
        assert!(stdout(&output).is_empty());
        server.request();
    }
}

#[test]
fn vivi_supports_status_and_confirmed_power_changes_but_never_wake() {
    let reply =
        json!({"host":"vivi","status":"online","phase":"idle","action":null,"operation_id":null});
    let status = StubServer::start("200 OK", reply.to_string());
    let output = invoke(&status, &["vivi", "status"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(
        status
            .request()
            .starts_with("GET /api/hosts/vivi/status HTTP/1.1")
    );
    let wake = StubServer::start("202 Accepted", "{}");
    let output = invoke(&wake, &["vivi", "wake"]);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("Vivi"));
    wake.assert_no_request();
    for action in ["reboot", "shutdown"] {
        let reply = json!({"host":"vivi","status":"online","action":action,"phase":"pending","operation_id":ID});
        let server = StubServer::start("202 Accepted", reply.to_string());
        assert_eq!(invoke(&server, &["vivi", action]).status.code(), Some(2));
        let output = invoke(&server, &["vivi", action, "--confirm"]);
        assert!(output.status.success(), "{}", stderr(&output));
        assert!(
            server
                .request()
                .starts_with(&format!("POST /api/hosts/vivi/{action} HTTP/1.1"))
        );
    }
}

#[test]
fn lili_shutdown_can_only_be_scheduled_and_never_awaited() {
    let mut scheduled = pending();
    scheduled["host"] = json!("lili");
    scheduled["action"] = json!("shutdown");
    let server = StubServer::start("202 Accepted", scheduled.to_string());
    let wake = invoke(&server, &["lili", "wake"]);
    assert!(!wake.status.success());
    assert!(stderr(&wake).contains("Lili"));
    let output = invoke(&server, &["lili", "shutdown", "--confirm", "--wait", "1"]);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("--wait"));
    server.assert_no_request();
    let output = invoke(&server, &["lili", "shutdown", "--confirm"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(
        serde_json::from_slice::<Value>(&output.stdout).unwrap(),
        scheduled
    );
    assert!(
        server
            .request()
            .starts_with("POST /api/hosts/lili/shutdown ")
    );
}

#[test]
fn lili_reboot_retries_only_status_after_a_temporary_outage() {
    let mut dispatch = pending();
    dispatch["host"] = json!("lili");
    dispatch["action"] = json!("reboot");
    let mut complete = dispatch.clone();
    complete["phase"] = json!("completed");
    complete["status"] = json!("online");
    let server = StubServer::sequence(vec![
        ("202 Accepted".into(), dispatch.to_string()),
        ("502 Bad Gateway".into(), String::new()),
        ("200 OK".into(), complete.to_string()),
    ]);
    let output = invoke(&server, &["lili", "reboot", "--confirm", "--wait", "8"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let [post, first, second] = server.requests();
    assert!(post.starts_with("POST /api/hosts/lili/reboot "));
    for poll in [first, second] {
        assert!(poll.starts_with("GET /api/hosts/lili/status "));
    }
}
