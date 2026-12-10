//! Authentication integration tests against real PostgreSQL (skipped without TEST_DATABASE_URL).

use axum::{
    body::{Body, to_bytes},
    http::{Request, StatusCode},
};
use serde_json::{Value, json};
use tikkit_api::auth::{Settings, verify_password};
use tower::ServiceExt;

mod support;
use support::{
    TestDb, call, call_from,
    fixtures::{self, PASSWORD, Role},
    login, test_app, test_app_with,
};

fn setup_body(username: &str) -> Value {
    json!({ "username": username, "email": "admin@example.com", "password": PASSWORD, "language": "de" })
}

async fn account(t: &TestDb, username: &str, role: Role) -> uuid::Uuid {
    fixtures::account(&t.pool, role, username).await
}

async fn audit_types(t: &TestDb) -> Vec<String> {
    sqlx::query_scalar("SELECT event_type FROM audit_events ORDER BY id")
        .fetch_all(&t.pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn setup_is_one_time_and_signs_in_the_first_admin() {
    let Some(t) = TestDb::new().await else { return };
    let app = test_app(&t.pool);
    let r = call(&app, "GET", "/api/setup", None, None).await;
    assert_eq!(r.body, json!({ "setup_required": true }));

    let bad = json!({ "username": "a b", "email": "nope", "password": "short", "language": "en" });
    let r = call(&app, "POST", "/api/setup", Some(bad), None).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        r.body["error"]["details"]["fields"],
        json!({ "username": ["invalid"], "email": ["invalid"], "password": ["too_short"] })
    );

    let r = call(&app, "POST", "/api/setup", Some(setup_body(" Root ")), None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(r.body["username"], "Root");
    assert_eq!(r.body["role"], "admin");
    assert_eq!(r.body["language"], "de");
    let me = call(&app, "GET", "/api/auth/me", None, Some(&r.session())).await;
    assert_eq!(me.body["id"], r.body["id"]);

    let r = call(&app, "GET", "/api/setup", None, None).await;
    assert_eq!(r.body, json!({ "setup_required": false }));
    let r = call(&app, "POST", "/api/setup", Some(setup_body("other")), None).await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    assert_eq!(r.code(), "setup_already_completed");
    // The replay is recorded, and created nothing.
    assert_eq!(audit_types(&t).await, ["setup_completed", "setup_rejected"]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn concurrent_setup_creates_exactly_one_admin() {
    let Some(t) = TestDb::new().await else { return };
    let app = test_app(&t.pool);
    let attempts = (0..20u8).map(|i| {
        let app = app.clone();
        tokio::spawn(async move {
            let body = setup_body(&format!("admin{i}"));
            call_from(&app, "POST", "/api/setup", Some(body), None, [10, 0, 0, i]).await
        })
    });
    let mut statuses = Vec::new();
    for attempt in attempts {
        statuses.push(attempt.await.unwrap().status);
    }
    assert_eq!(statuses.iter().filter(|s| **s == StatusCode::OK).count(), 1);
    assert!(
        statuses
            .iter()
            .all(|s| *s == StatusCode::OK || *s == StatusCode::CONFLICT)
    );
    let (admins, completed): (i64, bool) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM accounts WHERE role = 'admin'),
                (SELECT setup_completed_at IS NOT NULL FROM organization)",
    )
    .fetch_one(&t.pool)
    .await
    .unwrap();
    assert_eq!((admins, completed), (1, true));
    // One bootstrap; every loser is recorded as a rejected replay.
    let types = audit_types(&t).await;
    assert_eq!(types[0], "setup_completed");
    assert_eq!(types.len(), 20);
    assert!(types[1..].iter().all(|t| t == "setup_rejected"));
}

#[tokio::test]
async fn login_sets_a_hardened_cookie_and_normalizes_usernames() {
    let Some(t) = TestDb::new().await else { return };
    account(&t, "alice", Role::Operator).await;
    let r = login(&test_app(&t.pool), "  ALICE ", PASSWORD).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(r.body["username"], "alice");
    assert_eq!(r.body["role"], "operator");
    let cookie = r.cookie.unwrap();
    assert!(cookie.starts_with("tikkit_session="));
    for attribute in ["HttpOnly", "SameSite=Lax", "Path=/", "Max-Age=1209600"] {
        assert!(cookie.contains(attribute), "{cookie}");
    }
    assert!(!cookie.contains("Secure"), "{cookie}");

    let production = Settings {
        secure_cookie: true,
        ..Settings::default()
    };
    let r = login(&test_app_with(&t.pool, production), "alice", PASSWORD).await;
    assert!(r.cookie.unwrap().ends_with("; Secure"));
    // Only 32-byte SHA-256 hashes are stored, never the token.
    let stored: i64 =
        sqlx::query_scalar("SELECT count(*) FROM sessions WHERE length(token_hash) = 32")
            .fetch_one(&t.pool)
            .await
            .unwrap();
    assert_eq!(stored, 2);
}

#[tokio::test]
async fn login_failures_are_indistinguishable() {
    let Some(t) = TestDb::new().await else { return };
    let app = test_app(&t.pool);
    let id = account(&t, "bob", Role::User).await;
    account(&t, "carol", Role::User).await;
    sqlx::query("UPDATE accounts SET is_active = false WHERE username = 'carol'")
        .execute(&t.pool)
        .await
        .unwrap();
    let replies = [
        login(&app, "nobody", PASSWORD).await,
        login(&app, "bob", "wrong password!!").await,
        login(&app, "carol", PASSWORD).await,
    ];
    for r in &replies {
        assert_eq!(r.status, StatusCode::UNAUTHORIZED);
        assert_eq!(r.code(), "invalid_credentials");
        assert_eq!(
            r.body["error"]["message"],
            replies[0].body["error"]["message"]
        );
        assert!(r.cookie.is_none());
    }
    let failed: Vec<(Option<uuid::Uuid>, Value)> = sqlx::query_as(
        "SELECT subject_account_id, metadata FROM audit_events WHERE event_type = 'login_failed' ORDER BY id",
    )
    .fetch_all(&t.pool)
    .await
    .unwrap();
    assert_eq!(failed.len(), 3);
    assert_eq!(failed[1].0, Some(id));
    assert_eq!(failed[1].1["reason"], "wrong_password");
    assert_eq!(failed[0].0, None);
    // Neither passwords nor typed usernames (possibly a misplaced password) are kept.
    let all = failed.iter().map(|f| f.1.to_string()).collect::<String>();
    assert!(
        !all.contains("wrong password") && !all.contains("nobody"),
        "{all}"
    );
}

#[tokio::test]
async fn me_logout_and_deactivation() {
    let Some(t) = TestDb::new().await else { return };
    let app = test_app(&t.pool);
    let r = call(&app, "GET", "/api/auth/me", None, None).await;
    assert_eq!(
        (r.status, r.code()),
        (StatusCode::UNAUTHORIZED, "unauthorized")
    );
    let r = call(
        &app,
        "GET",
        "/api/auth/me",
        None,
        Some("tikkit_session=forged"),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);

    account(&t, "dave", Role::User).await;
    let first = login(&app, "dave", PASSWORD).await.session();
    let second = login(&app, "dave", PASSWORD).await.session();
    assert_ne!(first, second, "every login issues a new session");
    let r = call(&app, "GET", "/api/auth/me", None, Some(&first)).await;
    assert_eq!(r.body["username"], "dave");

    let r = call(&app, "POST", "/api/auth/logout", None, Some(&first)).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    assert!(r.cookie.unwrap().contains("Max-Age=0"));
    let r = call(&app, "GET", "/api/auth/me", None, Some(&first)).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    // Idempotent.
    let r = call(&app, "POST", "/api/auth/logout", None, Some(&first)).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);

    // Deactivation kills the remaining session on its next request.
    assert_eq!(
        call(&app, "GET", "/api/auth/me", None, Some(&second))
            .await
            .status,
        StatusCode::OK
    );
    sqlx::query("UPDATE accounts SET is_active = false WHERE username = 'dave'")
        .execute(&t.pool)
        .await
        .unwrap();
    let r = call(&app, "GET", "/api/auth/me", None, Some(&second)).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    assert!(audit_types(&t).await.contains(&"logout".to_owned()));
}

#[tokio::test]
async fn expired_sessions_are_rejected_and_old_sessions_rotate() {
    let Some(t) = TestDb::new().await else { return };
    let app = test_app(&t.pool);
    account(&t, "erin", Role::User).await;
    let expired = login(&app, "erin", PASSWORD).await.session();
    sqlx::query("UPDATE sessions SET expires_at = now() - interval '1 second'")
        .execute(&t.pool)
        .await
        .unwrap();
    let r = call(&app, "GET", "/api/auth/me", None, Some(&expired)).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);

    let old = login(&app, "erin", PASSWORD).await.session();
    let r = call(&app, "GET", "/api/auth/me", None, Some(&old)).await;
    assert!(r.cookie.is_none(), "young sessions are not rotated");
    sqlx::query(
        "UPDATE sessions SET created_at = now() - interval '25 hours' WHERE expires_at > now()",
    )
    .execute(&t.pool)
    .await
    .unwrap();
    let r = call(&app, "GET", "/api/auth/me", None, Some(&old)).await;
    assert_eq!(r.status, StatusCode::OK);
    let new = r.session();
    assert_ne!(new, old);
    assert!(r.cookie.unwrap().contains("HttpOnly"));
    let r = call(&app, "GET", "/api/auth/me", None, Some(&new)).await;
    assert_eq!((r.status, r.cookie), (StatusCode::OK, None));

    // In-flight requests still carrying the old token keep working briefly,
    // without rotating again...
    let r = call(&app, "GET", "/api/auth/me", None, Some(&old)).await;
    assert_eq!((r.status, r.cookie), (StatusCode::OK, None));
    // ...until the grace window has passed.
    age_rotation(&t, "2 minutes").await;
    let r = call(&app, "GET", "/api/auth/me", None, Some(&old)).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    assert_eq!(
        call(&app, "GET", "/api/auth/me", None, Some(&new))
            .await
            .status,
        StatusCode::OK
    );
}

async fn make_old(t: &TestDb) {
    sqlx::query("UPDATE sessions SET created_at = now() - interval '25 hours' WHERE revoked_at IS NULL AND rotated_at IS NULL")
        .execute(&t.pool)
        .await
        .unwrap();
}

async fn age_rotation(t: &TestDb, by: &str) {
    sqlx::query(&format!(
        "UPDATE sessions SET rotated_at = rotated_at - interval '{by}' WHERE rotated_at IS NOT NULL"
    ))
    .execute(&t.pool)
    .await
    .unwrap();
}

#[tokio::test]
async fn signing_out_with_a_rotated_token_ends_both_tokens() {
    let Some(t) = TestDb::new().await else { return };
    let app = test_app(&t.pool);
    account(&t, "ivan", Role::User).await;
    let old = login(&app, "ivan", PASSWORD).await.session();
    make_old(&t).await;
    let new = call(&app, "GET", "/api/auth/me", None, Some(&old))
        .await
        .session();
    let r = call(&app, "POST", "/api/auth/logout", None, Some(&old)).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    for token in [&old, &new] {
        assert_eq!(
            call(&app, "GET", "/api/auth/me", None, Some(token))
                .await
                .status,
            StatusCode::UNAUTHORIZED
        );
    }
}

#[tokio::test]
async fn a_rotated_cookie_survives_an_error_response() {
    let Some(t) = TestDb::new().await else { return };
    let app = test_app(&t.pool);
    account(&t, "judy", Role::User).await;
    let old = login(&app, "judy", PASSWORD).await.session();
    make_old(&t).await;
    let wrong =
        json!({ "current_password": "not my password", "new_password": "a brand new secret" });
    let r = call(&app, "POST", "/api/auth/password", Some(wrong), Some(&old)).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    let new = r.session();
    assert_ne!(new, old);
    age_rotation(&t, "2 minutes").await;
    assert_eq!(
        call(&app, "GET", "/api/auth/me", None, Some(&new))
            .await
            .status,
        StatusCode::OK
    );
}

#[tokio::test]
async fn signing_in_again_ends_the_presented_session() {
    let Some(t) = TestDb::new().await else { return };
    let app = test_app(&t.pool);
    account(&t, "kim", Role::User).await;
    let first = login(&app, "kim", PASSWORD).await.session();
    let body = json!({ "username": "kim", "password": PASSWORD });
    let second = call(&app, "POST", "/api/auth/login", Some(body), Some(&first))
        .await
        .session();
    assert_ne!(first, second);
    assert_eq!(
        call(&app, "GET", "/api/auth/me", None, Some(&first))
            .await
            .status,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        call(&app, "GET", "/api/auth/me", None, Some(&second))
            .await
            .status,
        StatusCode::OK
    );
}

#[test]
fn fixture_password_hash_matches_the_documented_password() {
    assert!(verify_password(PASSWORD, fixtures::PASSWORD_HASH));
}

#[tokio::test]
async fn password_change_revokes_every_other_session() {
    let Some(t) = TestDb::new().await else { return };
    let app = test_app(&t.pool);
    account(&t, "frank", Role::Specialist).await;
    let current = login(&app, "frank", PASSWORD).await.session();
    let other = login(&app, "frank", PASSWORD).await.session();

    let wrong =
        json!({ "current_password": "not my password", "new_password": "a brand new secret" });
    let r = call(
        &app,
        "POST",
        "/api/auth/password",
        Some(wrong),
        Some(&current),
    )
    .await;
    assert_eq!(
        r.body["error"]["details"]["fields"],
        json!({ "current_password": ["incorrect"] })
    );
    let weak = json!({ "current_password": PASSWORD, "new_password": "password1234" });
    let r = call(
        &app,
        "POST",
        "/api/auth/password",
        Some(weak),
        Some(&current),
    )
    .await;
    assert_eq!(
        r.body["error"]["details"]["fields"],
        json!({ "new_password": ["too_common"] })
    );

    let ok = json!({ "current_password": PASSWORD, "new_password": "a brand new secret" });
    let r = call(&app, "POST", "/api/auth/password", Some(ok), Some(&current)).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.body);
    let rotated = r.session();
    for old in [&current, &other] {
        assert_eq!(
            call(&app, "GET", "/api/auth/me", None, Some(old))
                .await
                .status,
            StatusCode::UNAUTHORIZED
        );
    }
    assert_eq!(
        call(&app, "GET", "/api/auth/me", None, Some(&rotated))
            .await
            .status,
        StatusCode::OK
    );
    assert_eq!(
        login(&app, "frank", PASSWORD).await.status,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        login(&app, "frank", "a brand new secret").await.status,
        StatusCode::OK
    );
    let types = audit_types(&t).await;
    assert!(
        types.contains(&"password_changed".to_owned())
            && types.contains(&"session_revoked".to_owned())
    );
}

#[tokio::test]
async fn state_changes_require_the_csrf_header() {
    let Some(t) = TestDb::new().await else { return };
    let app = test_app(&t.pool);
    let request = Request::post("/api/auth/login")
        .header("content-type", "application/json")
        .body(Body::from(r#"{"username":"x","password":"y"}"#))
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let body: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(body["error"]["code"], "csrf_rejected");
    // Safe methods need no header.
    let response = app
        .oneshot(Request::get("/api/setup").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn login_is_rate_limited_per_username_and_ip() {
    let Some(t) = TestDb::new().await else { return };
    let app = test_app(&t.pool);
    for _ in 0..5 {
        assert_eq!(
            login(&app, "grace", "nope nope nope").await.status,
            StatusCode::UNAUTHORIZED
        );
    }
    let r = login(&app, "Grace", "nope nope nope").await;
    assert_eq!(
        (r.status, r.code()),
        (StatusCode::TOO_MANY_REQUESTS, "rate_limited")
    );
    assert!(r.retry_after.unwrap().parse::<u64>().unwrap() >= 1);

    // Per IP: 10 failures per minute across usernames (5 used above; the
    // refused 6th attempt was not a failure and did not count).
    for i in 0..5 {
        let body = json!({ "username": format!("u{i}"), "password": "x" });
        let r = call(&app, "POST", "/api/auth/login", Some(body), None).await;
        assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    }
    let body = json!({ "username": "someone", "password": "x" });
    let r = call(&app, "POST", "/api/auth/login", Some(body.clone()), None).await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS);
    let r = call_from(
        &app,
        "POST",
        "/api/auth/login",
        Some(body),
        None,
        [10, 9, 9, 9],
    )
    .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
}

/// Fires `n` copies of one request at once, on separate worker threads, and
/// returns the status codes.
async fn burst(
    app: &axum::Router,
    n: usize,
    path: &'static str,
    body: Value,
    cookie: Option<String>,
    ip: [u8; 4],
) -> Vec<StatusCode> {
    let start = std::sync::Arc::new(tokio::sync::Barrier::new(n));
    let tasks: Vec<_> = (0..n)
        .map(|_| {
            let (app, body, cookie, start) =
                (app.clone(), body.clone(), cookie.clone(), start.clone());
            tokio::spawn(async move {
                start.wait().await;
                call_from(&app, "POST", path, Some(body), cookie.as_deref(), ip)
                    .await
                    .status
            })
        })
        .collect();
    let mut statuses = Vec::new();
    for task in tasks {
        statuses.push(task.await.unwrap());
    }
    statuses
}

fn count(statuses: &[StatusCode], status: StatusCode) -> usize {
    statuses.iter().filter(|s| **s == status).count()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn a_burst_of_sign_ins_cannot_outrun_the_failure_budget() {
    let Some(t) = TestDb::new().await else { return };
    account(&t, "judy", Role::User).await;
    let app = test_app(&t.pool);
    let attacker = [203, 0, 113, 5];

    // 40 guesses for one username arrive together. Before attempts were
    // reserved up front, each saw an unspent budget and had its password
    // verified; now only as many as the budget holds get that far.
    let wrong = json!({ "username": "judy", "password": "nope nope nope" });
    let statuses = burst(&app, 40, "/api/auth/login", wrong.clone(), None, attacker).await;
    assert_eq!(
        (
            count(&statuses, StatusCode::UNAUTHORIZED),
            count(&statuses, StatusCode::TOO_MANY_REQUESTS)
        ),
        (5, 35),
        "{statuses:?}"
    );
    let verified: i64 =
        sqlx::query_scalar("SELECT count(*) FROM audit_events WHERE event_type = 'login_failed'")
            .fetch_one(&t.pool)
            .await
            .unwrap();
    assert_eq!(verified, 5, "one audited failure per verified guess");
    // The refused ones counted nothing extra: the network budget (10) still
    // has room for exactly five other usernames.
    let spray = json!({ "username": "nobody", "password": "x" });
    let statuses = burst(&app, 20, "/api/auth/login", spray, None, attacker).await;
    assert_eq!(
        count(&statuses, StatusCode::UNAUTHORIZED),
        5,
        "{statuses:?}"
    );
    assert_eq!(count(&statuses, StatusCode::TOO_MANY_REQUESTS), 15);

    // Successes are given back, also when they arrive together: afterwards
    // the whole failure budget of that network is still there.
    let home = [198, 51, 100, 7];
    let right = json!({ "username": "judy", "password": PASSWORD });
    let statuses = burst(&app, 5, "/api/auth/login", right, None, home).await;
    assert_eq!(count(&statuses, StatusCode::OK), 5, "{statuses:?}");
    for _ in 0..5 {
        let r = call_from(
            &app,
            "POST",
            "/api/auth/login",
            Some(wrong.clone()),
            None,
            home,
        )
        .await;
        assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    }
    let r = call_from(&app, "POST", "/api/auth/login", Some(wrong), None, home).await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn a_burst_of_password_changes_cannot_outrun_the_failure_budget() {
    let Some(t) = TestDb::new().await else { return };
    account(&t, "kim", Role::User).await;
    let app = test_app(&t.pool);
    let session = login(&app, "kim", PASSWORD).await.session();

    let guess =
        json!({ "current_password": "nope nope nope", "new_password": "a new long passphrase" });
    let statuses = burst(
        &app,
        30,
        "/api/auth/password",
        guess,
        Some(session.clone()),
        [127, 0, 0, 1],
    )
    .await;
    assert_eq!(
        (
            count(&statuses, StatusCode::UNPROCESSABLE_ENTITY),
            count(&statuses, StatusCode::TOO_MANY_REQUESTS)
        ),
        (5, 25),
        "{statuses:?}"
    );
    assert!(verify_password(
        PASSWORD,
        &sqlx::query_scalar::<_, String>(
            "SELECT password_hash FROM accounts WHERE username_normalized = 'kim'"
        )
        .fetch_one(&t.pool)
        .await
        .unwrap()
    ));
}

#[tokio::test]
async fn accounts_sharing_an_email_stay_separate() {
    let Some(t) = TestDb::new().await else { return };
    let app = test_app(&t.pool);
    let ops = account(&t, "heidi", Role::Operator).await;
    let admin = account(&t, "heidi.admin", Role::Admin).await;
    let a = login(&app, "heidi", PASSWORD).await.session();
    let b = login(&app, "heidi.admin", PASSWORD).await.session();
    let me_a = call(&app, "GET", "/api/auth/me", None, Some(&a)).await.body;
    let me_b = call(&app, "GET", "/api/auth/me", None, Some(&b)).await.body;
    assert_eq!(
        (me_a["id"].as_str(), me_a["role"].as_str()),
        (Some(ops.to_string().as_str()), Some("operator"))
    );
    assert_eq!(
        (me_b["id"].as_str(), me_b["role"].as_str()),
        (Some(admin.to_string().as_str()), Some("admin"))
    );
    // Logging one out leaves the other signed in.
    call(&app, "POST", "/api/auth/logout", None, Some(&a)).await;
    assert_eq!(
        call(&app, "GET", "/api/auth/me", None, Some(&b))
            .await
            .status,
        StatusCode::OK
    );
}

#[tokio::test]
async fn audit_events_are_append_only() {
    let Some(t) = TestDb::new().await else { return };
    login(&test_app(&t.pool), "nobody", PASSWORD).await;
    for statement in [
        "UPDATE audit_events SET event_type = 'x'",
        "DELETE FROM audit_events",
    ] {
        let err = sqlx::query(statement).execute(&t.pool).await.unwrap_err();
        assert_eq!(err.as_database_error().unwrap().code().unwrap(), "23001");
    }
}

#[tokio::test]
async fn sign_in_limits_count_failures_and_cannot_lock_out_the_owner() {
    let Some(t) = TestDb::new().await else { return };
    account(&t, "ivan", Role::User).await;
    let app = test_app(&t.pool);
    let home = [198, 51, 100, 7];
    let sign_in = |password: &'static str, ip: [u8; 4]| {
        let app = app.clone();
        async move {
            let body = json!({ "username": "ivan", "password": password });
            call_from(&app, "POST", "/api/auth/login", Some(body), None, ip).await
        }
    };
    // Successful sign-ins never count against anyone.
    for _ in 0..12 {
        assert_eq!(sign_in(PASSWORD, home).await.status, StatusCode::OK);
    }
    // An attacker spread over many addresses burns the username's ceiling...
    for i in 0..40u8 {
        let r = sign_in("not the password", [203, 0, 113, i + 1]).await;
        assert!(
            matches!(
                r.status,
                StatusCode::UNAUTHORIZED | StatusCode::TOO_MANY_REQUESTS
            ),
            "{}",
            r.status
        );
    }
    let stranger = sign_in(PASSWORD, [192, 0, 2, 50]).await;
    assert_eq!(stranger.status, StatusCode::TOO_MANY_REQUESTS);
    // ...but the owner still signs in from where they signed in before.
    assert_eq!(sign_in(PASSWORD, home).await.status, StatusCode::OK);
    // Known and unknown usernames are refused alike under the ceiling.
    for i in 0..40u8 {
        let body = json!({ "username": "nobody-here", "password": "x" });
        call_from(
            &app,
            "POST",
            "/api/auth/login",
            Some(body),
            None,
            [203, 0, 113, i + 1],
        )
        .await;
    }
    let body = json!({ "username": "nobody-here", "password": "x" });
    let unknown = call_from(
        &app,
        "POST",
        "/api/auth/login",
        Some(body),
        None,
        [192, 0, 2, 50],
    )
    .await;
    assert_eq!(
        (unknown.status, unknown.code()),
        (stranger.status, stranger.code())
    );
}
