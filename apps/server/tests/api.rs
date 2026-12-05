//! API 集成测试：认证、空间、文档、版本与权限主链路。

use axum::{
    Router,
    body::Body,
    http::{Method, Request, StatusCode, header},
};
use http_body_util::BodyExt;
use knowledgebase_server::{app::build_router, config::AppConfig, db, state::AppState};
use serde_json::{Value, json};
use tower::ServiceExt;

const TEST_DATABASE_URL: &str = "sqlite::memory:";

async fn test_state() -> AppState {
    let db = db::connect(TEST_DATABASE_URL)
        .await
        .expect("连接内存库失败");
    db::migrate(&db).await.expect("迁移失败");
    let mut config = AppConfig::for_testing(TEST_DATABASE_URL);
    config.media_dir =
        std::env::temp_dir().join(format!("kb-test-{}", knowledgebase_server::ids::next_id()));
    AppState::new(db, config)
}

async fn send(
    app: &Router,
    method: Method,
    uri: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(token) = token {
        builder = builder.header(header::AUTHORIZATION, format!("Bearer {token}"));
    }
    let body = match body {
        Some(body) => {
            builder = builder.header(header::CONTENT_TYPE, "application/json");
            Body::from(serde_json::to_vec(&body).unwrap())
        }
        None => Body::empty(),
    };
    let response = app
        .clone()
        .oneshot(builder.body(body).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let value = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes)
            .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&bytes).into_owned()))
    };
    (status, value)
}

async fn register(app: &Router, email: &str) -> (String, String) {
    let (status, body) = send(
        app,
        Method::POST,
        "/api/v1/auth/register",
        None,
        Some(json!({ "email": email, "password": "Passw0rd!", "name": "测试用户" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "注册失败: {body}");
    (
        body["access_token"].as_str().unwrap().to_owned(),
        body["user"]["id"].as_str().unwrap().to_owned(),
    )
}

#[tokio::test]
async fn auth_space_document_version_flow() {
    let app = build_router(test_state().await);
    let (alice_token, alice_id) = register(&app, "alice@example.com").await;

    let (status, me) = send(
        &app,
        Method::GET,
        "/api/v1/auth/me",
        Some(&alice_token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(me["email"], "alice@example.com");
    assert_eq!(me["id"], alice_id);

    // 空间
    let (status, space) = send(
        &app,
        Method::POST,
        "/api/v1/spaces",
        Some(&alice_token),
        Some(json!({ "name": "研发空间", "description": "测试" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "创建空间失败: {space}");
    let space_id = space["id"].as_str().unwrap().to_owned();

    let (status, list) = send(
        &app,
        Method::GET,
        "/api/v1/spaces",
        Some(&alice_token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{list}");
    assert_eq!(list["total"], 1);

    // 文档
    let (status, doc) = send(
        &app,
        Method::POST,
        &format!("/api/v1/spaces/{space_id}/documents"),
        Some(&alice_token),
        Some(json!({ "title": "新人指南", "format": "markdown" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "创建文档失败: {doc}");
    let doc_id = doc["id"].as_str().unwrap().to_owned();

    let (status, content) = send(
        &app,
        Method::PUT,
        &format!("/api/v1/documents/{doc_id}/content"),
        Some(&alice_token),
        Some(json!({ "content": "hello" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "保存失败: {content}");
    assert_eq!(content["revision"], 1);

    let (status, revision) = send(
        &app,
        Method::PATCH,
        &format!("/api/v1/documents/{doc_id}/content"),
        Some(&alice_token),
        Some(json!({
            "base_rev": 1,
            "ops": [{ "type": "insert", "pos": 5, "text": " world" }]
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "局部更新失败: {revision}");
    assert_eq!(revision["revision"], 2);

    let (status, content) = send(
        &app,
        Method::GET,
        &format!("/api/v1/documents/{doc_id}/content"),
        Some(&alice_token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(content["content"], "hello world");
    assert_eq!(content["revision"], 2);

    // 冲突
    let (status, conflict) = send(
        &app,
        Method::PATCH,
        &format!("/api/v1/documents/{doc_id}/content"),
        Some(&alice_token),
        Some(json!({
            "base_rev": 1,
            "ops": [{ "type": "insert", "pos": 0, "text": "x" }]
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(conflict["error"]["code"], "CONFLICT");
    assert_eq!(conflict["error"]["details"]["revision"], 2);

    // 版本
    let (status, versions) = send(
        &app,
        Method::GET,
        &format!("/api/v1/documents/{doc_id}/versions"),
        Some(&alice_token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{versions}");
    assert_eq!(versions["total"], 2);

    let (status, version) = send(
        &app,
        Method::GET,
        &format!("/api/v1/documents/{doc_id}/versions/1"),
        Some(&alice_token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{version}");
    assert_eq!(version["content"], "hello");

    let (status, diff) = send(
        &app,
        Method::GET,
        &format!("/api/v1/documents/{doc_id}/versions/2/diff?base=1"),
        Some(&alice_token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{diff}");
    assert!(diff["diff"].as_str().unwrap().contains("hello world"));

    let (status, rolled) = send(
        &app,
        Method::POST,
        &format!("/api/v1/documents/{doc_id}/versions/1/rollback"),
        Some(&alice_token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{rolled}");
    assert_eq!(rolled["revision"], 3);
    assert_eq!(rolled["content"], "hello");

    // 权限：非成员看不到空间
    let (bob_token, bob_id) = register(&app, "bob@example.com").await;
    let (status, _) = send(
        &app,
        Method::GET,
        &format!("/api/v1/spaces/{space_id}"),
        Some(&bob_token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // 邀请 bob 为 VIEWER，可读不可写
    let (status, member) = send(
        &app,
        Method::POST,
        &format!("/api/v1/spaces/{space_id}/members"),
        Some(&alice_token),
        Some(json!({ "user_id": bob_id, "role": "VIEWER" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{member}");

    let (status, _) = send(
        &app,
        Method::GET,
        &format!("/api/v1/spaces/{space_id}"),
        Some(&bob_token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let (status, forbidden) = send(
        &app,
        Method::PUT,
        &format!("/api/v1/documents/{doc_id}/content"),
        Some(&bob_token),
        Some(json!({ "content": "hacked" })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(forbidden["error"]["code"], "FORBIDDEN");

    // 软删除与还原
    let (status, _) = send(
        &app,
        Method::DELETE,
        &format!("/api/v1/documents/{doc_id}"),
        Some(&alice_token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, _) = send(
        &app,
        Method::GET,
        &format!("/api/v1/documents/{doc_id}"),
        Some(&alice_token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, trash) = send(
        &app,
        Method::GET,
        &format!("/api/v1/spaces/{space_id}/trash"),
        Some(&alice_token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{trash}");
    assert_eq!(trash["total"], 1);

    let (status, restored) = send(
        &app,
        Method::POST,
        &format!("/api/v1/documents/{doc_id}/restore"),
        Some(&alice_token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{restored}");
    assert_eq!(restored["id"], doc_id);

    // 重名文档
    let (status, _) = send(
        &app,
        Method::POST,
        &format!("/api/v1/spaces/{space_id}/documents"),
        Some(&alice_token),
        Some(json!({ "title": "新人指南" })),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
}

#[tokio::test]
async fn duplicate_registration_and_wrong_password_are_rejected() {
    let app = build_router(test_state().await);
    let _ = register(&app, "dup@example.com").await;

    let (status, body) = send(
        &app,
        Method::POST,
        "/api/v1/auth/register",
        None,
        Some(json!({ "email": "dup@example.com", "password": "Passw0rd!", "name": "重复" })),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");

    let (status, _) = send(
        &app,
        Method::POST,
        "/api/v1/auth/login",
        None,
        Some(json!({ "email": "dup@example.com", "password": "wrong-pass1" })),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}
