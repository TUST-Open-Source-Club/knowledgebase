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

#[tokio::test]
async fn comments_and_search_flow() {
    let app = build_router(test_state().await);
    let (token, _) = register(&app, "comment@example.com").await;
    let (_, space) = send(
        &app,
        Method::POST,
        "/api/v1/spaces",
        Some(&token),
        Some(json!({ "name": "评论空间" })),
    )
    .await;
    let space_id = space["id"].as_str().unwrap().to_owned();
    let (_, doc) = send(
        &app,
        Method::POST,
        &format!("/api/v1/spaces/{space_id}/documents"),
        Some(&token),
        Some(json!({ "title": "评论文档" })),
    )
    .await;
    let doc_id = doc["id"].as_str().unwrap().to_owned();
    let (status, _) = send(
        &app,
        Method::PUT,
        &format!("/api/v1/documents/{doc_id}/content"),
        Some(&token),
        Some(json!({ "content": "hello world 评论内容" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let (status, comment) = send(
        &app,
        Method::POST,
        &format!("/api/v1/documents/{doc_id}/comments"),
        Some(&token),
        Some(json!({
            "anchor": { "type": "text", "start": 0, "end": 5 },
            "body": "这里需要补充"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{comment}");
    let comment_id = comment["id"].as_str().unwrap().to_owned();
    assert_eq!(comment["resolved"], false);

    let (status, reply) = send(
        &app,
        Method::POST,
        &format!("/api/v1/comments/{comment_id}/replies"),
        Some(&token),
        Some(json!({ "body": "收到" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{reply}");

    let (status, list) = send(
        &app,
        Method::GET,
        &format!("/api/v1/documents/{doc_id}/comments?resolved=false"),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{list}");
    assert_eq!(list.as_array().unwrap().len(), 1);
    assert_eq!(list[0]["replies"].as_array().unwrap().len(), 1);

    let (status, resolved) = send(
        &app,
        Method::POST,
        &format!("/api/v1/comments/{comment_id}/resolve"),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{resolved}");
    assert_eq!(resolved["resolved"], true);

    let (status, search) = send(
        &app,
        Method::GET,
        "/api/v1/search?q=hello",
        Some(&token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{search}");
    assert_eq!(search["total"], 1);
    assert!(
        search["items"][0]["snippet"]
            .as_str()
            .unwrap()
            .contains("<mark>hello</mark>")
    );

    let (status, _) = send(
        &app,
        Method::DELETE,
        &format!("/api/v1/comments/{comment_id}"),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn totp_login_challenge_flow() {
    use base32::Alphabet;
    use hmac::{Hmac, Mac};
    use sha1::Sha1;

    let app = build_router(test_state().await);
    let (token, _) = register(&app, "totp@example.com").await;

    let (status, setup) = send(
        &app,
        Method::POST,
        "/api/v1/auth/totp/setup",
        Some(&token),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{setup}");
    let secret = setup["secret"].as_str().unwrap().to_owned();
    assert!(
        setup["otpauth_url"]
            .as_str()
            .unwrap()
            .starts_with("otpauth://")
    );

    let key = base32::decode(Alphabet::Rfc4648 { padding: false }, &secret).unwrap();
    let counter = chrono::Utc::now().timestamp() / 30;
    let mut mac = <Hmac<Sha1> as Mac>::new_from_slice(&key).unwrap();
    mac.update(&counter.to_be_bytes());
    let digest = mac.finalize().into_bytes();
    let offset = (digest[19] & 0x0f) as usize;
    let binary = ((digest[offset] & 0x7f) as u32) << 24
        | (digest[offset + 1] as u32) << 16
        | (digest[offset + 2] as u32) << 8
        | digest[offset + 3] as u32;
    let code = format!("{:06}", binary % 1_000_000);

    let (status, body) = send(
        &app,
        Method::POST,
        "/api/v1/auth/totp/enable",
        Some(&token),
        Some(json!({ "code": code })),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{body}");

    let (status, challenge) = send(
        &app,
        Method::POST,
        "/api/v1/auth/login",
        None,
        Some(json!({ "email": "totp@example.com", "password": "Passw0rd!" })),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(challenge["error"]["code"], "TWO_FACTOR_REQUIRED");
    let challenge_id = challenge["error"]["details"]["challenge_id"]
        .as_str()
        .unwrap()
        .to_owned();

    let (status, logged_in) = send(
        &app,
        Method::POST,
        "/api/v1/auth/login/2fa",
        None,
        Some(json!({ "challenge_id": challenge_id, "code": code })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{logged_in}");
    assert!(logged_in["access_token"].as_str().unwrap().len() > 20);

    let (status, _) = send(
        &app,
        Method::POST,
        "/api/v1/auth/login/2fa",
        None,
        Some(json!({ "challenge_id": challenge_id, "code": code })),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "挑战必须一次性使用");
}

#[tokio::test]
async fn media_upload_and_permission_flow() {
    let app = build_router(test_state().await);
    let (alice_token, _) = register(&app, "media@example.com").await;
    let (_, space) = send(
        &app,
        Method::POST,
        "/api/v1/spaces",
        Some(&alice_token),
        Some(json!({ "name": "媒体空间" })),
    )
    .await;
    let space_id = space["id"].as_str().unwrap().to_owned();
    let (_, doc) = send(
        &app,
        Method::POST,
        &format!("/api/v1/spaces/{space_id}/documents"),
        Some(&alice_token),
        Some(json!({ "title": "媒体文档" })),
    )
    .await;
    let doc_id = doc["id"].as_str().unwrap().to_owned();

    let boundary = "----kb-test-boundary";
    let file_content = "attachment-body";
    let body = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"purpose\"\r\n\r\ndoc-file\r\n\
         --{boundary}\r\nContent-Disposition: form-data; name=\"doc_id\"\r\n\r\n{doc_id}\r\n\
         --{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"notes.txt\"\r\n\
         Content-Type: text/plain\r\n\r\n{file_content}\r\n--{boundary}--\r\n"
    );
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/media")
                .header(header::AUTHORIZATION, format!("Bearer {alice_token}"))
                .header(
                    header::CONTENT_TYPE,
                    format!("multipart/form-data; boundary={boundary}"),
                )
                .body(Body::from(body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::CREATED);
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let meta: Value = serde_json::from_slice(&bytes).unwrap();
    let key = meta["key"].as_str().unwrap().to_owned();
    assert_eq!(meta["file_name"], "notes.txt");
    assert_eq!(meta["size"], file_content.len());

    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/api/v1/media/{key}"))
                .header(header::AUTHORIZATION, format!("Bearer {alice_token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response.headers().get(header::CONTENT_TYPE).unwrap(),
        "text/plain"
    );

    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/api/v1/media/{key}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);

    // 浏览器原生 <img>/<a> 请求通过 Cookie 携带访问令牌。
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/api/v1/media/{key}"))
                .header(header::COOKIE, format!("kb_access_token={alice_token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);

    let (bob_token, _) = register(&app, "media-bob@example.com").await;
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/api/v1/media/{key}"))
                .header(header::AUTHORIZATION, format!("Bearer {bob_token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn login_is_rate_limited_per_email() {
    let app = build_router(test_state().await);
    let _ = register(&app, "ratelimit@example.com").await;

    for _ in 0..5 {
        let (status, _) = send(
            &app,
            Method::POST,
            "/api/v1/auth/login",
            None,
            Some(json!({ "email": "ratelimit@example.com", "password": "wrong-pass1" })),
        )
        .await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
    }
    let (status, body) = send(
        &app,
        Method::POST,
        "/api/v1/auth/login",
        None,
        Some(json!({ "email": "ratelimit@example.com", "password": "wrong-pass1" })),
    )
    .await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "{body}");
    assert_eq!(body["error"]["code"], "RATE_LIMITED");
}

#[tokio::test]
async fn expired_trash_is_cleaned_up() {
    use chrono::{Duration, Utc};
    use knowledgebase_server::entities::document;
    use sea_orm::{ActiveModelTrait, EntityTrait, Set};

    let state = test_state().await;
    let app = build_router(state.clone());
    let (token, _) = register(&app, "cleanup@example.com").await;
    let (_, space) = send(
        &app,
        Method::POST,
        "/api/v1/spaces",
        Some(&token),
        Some(json!({ "name": "清理空间" })),
    )
    .await;
    let space_id = space["id"].as_str().unwrap().to_owned();
    let (_, doc) = send(
        &app,
        Method::POST,
        &format!("/api/v1/spaces/{space_id}/documents"),
        Some(&token),
        Some(json!({ "title": "过期文档" })),
    )
    .await;
    let doc_id = doc["id"].as_str().unwrap().parse::<i64>().unwrap();

    let model = document::Entity::find_by_id(doc_id)
        .one(&state.db)
        .await
        .unwrap()
        .unwrap();
    let mut active: document::ActiveModel = model.into();
    active.deleted_at = Set(Some((Utc::now() - Duration::days(31)).fixed_offset()));
    active.update(&state.db).await.unwrap();

    let removed = knowledgebase_server::service::maintenance::cleanup(&state.db)
        .await
        .unwrap();
    assert_eq!(removed, 1);
    assert!(
        document::Entity::find_by_id(doc_id)
            .one(&state.db)
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn tree_share_and_audit_flow() {
    let app = build_router(test_state().await);
    let (owner_token, _) = register(&app, "p2@example.com").await;
    let (_, space) = send(
        &app,
        Method::POST,
        "/api/v1/spaces",
        Some(&owner_token),
        Some(json!({ "name": "P2 空间" })),
    )
    .await;
    let space_id = space["id"].as_str().unwrap().to_owned();

    let create = |title: &str, parent: Option<&str>| json!({ "title": title, "parent_id": parent });
    let (_, root) = send(
        &app,
        Method::POST,
        &format!("/api/v1/spaces/{space_id}/documents"),
        Some(&owner_token),
        Some(create("根文档", None)),
    )
    .await;
    let root_id = root["id"].as_str().unwrap().to_owned();
    let (_, child) = send(
        &app,
        Method::POST,
        &format!("/api/v1/spaces/{space_id}/documents"),
        Some(&owner_token),
        Some(create("子文档", Some(&root_id))),
    )
    .await;
    let child_id = child["id"].as_str().unwrap().to_owned();
    assert_eq!(child["parent_id"], root_id);
    assert_eq!(child["sort_order"], 1);

    // 环检测：把根文档移到自己的子文档下应失败。
    let (status, body) = send(
        &app,
        Method::PATCH,
        &format!("/api/v1/documents/{root_id}"),
        Some(&owner_token),
        Some(json!({ "parent_id": child_id })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");

    // 排序：根文档 sort_order 改为 5。
    let (status, patched) = send(
        &app,
        Method::PATCH,
        &format!("/api/v1/documents/{root_id}"),
        Some(&owner_token),
        Some(json!({ "sort_order": 5 })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{patched}");
    assert_eq!(patched["sort_order"], 5);

    // 文档分享与公开读取。
    let (status, share) = send(
        &app,
        Method::POST,
        &format!("/api/v1/documents/{root_id}/share"),
        Some(&owner_token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{share}");
    let token = share["token"].as_str().unwrap().to_owned();
    let (status, public_doc) = send(
        &app,
        Method::GET,
        &format!("/api/v1/public/documents/{token}"),
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{public_doc}");
    assert_eq!(public_doc["document"]["title"], "根文档");

    // 空间分享与空间内公开文档。
    let (status, space_share) = send(
        &app,
        Method::POST,
        &format!("/api/v1/spaces/{space_id}/share"),
        Some(&owner_token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{space_share}");
    let _space_token = space_share["token"].as_str().unwrap().to_owned();
    let public_slug = format!("tree-space-{space_id}");
    let (status, public_setting) = send(
        &app,
        Method::PUT,
        &format!("/api/v1/spaces/{space_id}/public"),
        Some(&owner_token),
        Some(json!({ "public": true, "slug": public_slug })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{public_setting}");
    assert_eq!(public_setting["slug"], public_slug);

    let (status, public_list) = send(&app, Method::GET, "/api/v1/public/spaces", None, None).await;
    assert_eq!(status, StatusCode::OK, "{public_list}");
    assert!(public_list["total"].as_i64().unwrap() >= 1);
    assert!(
        public_list["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["slug"] == public_slug),
        "{public_list}"
    );

    let (status, public_space) = send(
        &app,
        Method::GET,
        &format!("/api/v1/public/spaces/{public_slug}"),
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{public_space}");
    assert_eq!(public_space["documents"].as_array().unwrap().len(), 2);
    let (status, _) = send(
        &app,
        Method::GET,
        &format!("/api/v1/public/spaces/{public_slug}/documents/{child_id}"),
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    // 审计：删除、回滚、成员变更。
    let (_, version) = send(
        &app,
        Method::PUT,
        &format!("/api/v1/documents/{root_id}/content"),
        Some(&owner_token),
        Some(json!({ "content": "hello" })),
    )
    .await;
    assert_eq!(version["revision"], 1);
    let (status, _) = send(
        &app,
        Method::POST,
        &format!("/api/v1/documents/{root_id}/versions/1/rollback"),
        Some(&owner_token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = send(
        &app,
        Method::DELETE,
        &format!("/api/v1/documents/{child_id}"),
        Some(&owner_token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, audit) = send(
        &app,
        Method::GET,
        &format!("/api/v1/spaces/{space_id}/audit"),
        Some(&owner_token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{audit}");
    let actions: Vec<String> = audit["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["action"].as_str().unwrap().to_owned())
        .collect();
    assert!(actions.contains(&"version.rollback".to_owned()));
    assert!(actions.contains(&"document.delete".to_owned()));
    assert!(actions.contains(&"share.create".to_owned()));

    // 非管理员不能看审计。
    let (bob_token, bob_id) = register(&app, "p2-bob@example.com").await;
    let (status, _) = send(
        &app,
        Method::POST,
        &format!("/api/v1/spaces/{space_id}/members"),
        Some(&owner_token),
        Some(json!({ "user_id": bob_id, "role": "VIEWER" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, _) = send(
        &app,
        Method::GET,
        &format!("/api/v1/spaces/{space_id}/audit"),
        Some(&bob_token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // 撤销分享后公开读取失效。
    let (status, _) = send(
        &app,
        Method::DELETE,
        &format!("/api/v1/documents/{root_id}/share"),
        Some(&owner_token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _) = send(
        &app,
        Method::GET,
        &format!("/api/v1/public/documents/{token}"),
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn websocket_ticket_requires_editor() {
    let app = build_router(test_state().await);
    let (owner_token, _) = register(&app, "ws@example.com").await;
    let (_, space) = send(
        &app,
        Method::POST,
        "/api/v1/spaces",
        Some(&owner_token),
        Some(json!({ "name": "WS 空间" })),
    )
    .await;
    let space_id = space["id"].as_str().unwrap().to_owned();
    let (_, doc) = send(
        &app,
        Method::POST,
        &format!("/api/v1/spaces/{space_id}/documents"),
        Some(&owner_token),
        Some(json!({ "title": "实时文档" })),
    )
    .await;
    let doc_id = doc["id"].as_str().unwrap().to_owned();

    let (status, ticket) = send(
        &app,
        Method::POST,
        "/api/v1/ws/ticket",
        Some(&owner_token),
        Some(json!({ "doc_id": doc_id })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{ticket}");
    assert_eq!(ticket["expires_in"], 30);

    let (bob_token, bob_id) = register(&app, "ws-bob@example.com").await;
    let (status, _) = send(
        &app,
        Method::POST,
        &format!("/api/v1/spaces/{space_id}/members"),
        Some(&owner_token),
        Some(json!({ "user_id": bob_id, "role": "VIEWER" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, body) = send(
        &app,
        Method::POST,
        "/api/v1/ws/ticket",
        Some(&bob_token),
        Some(json!({ "doc_id": doc_id })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
}

#[tokio::test]
async fn site_identity_is_customizable_by_site_admin() {
    let app = build_router(test_state().await);
    let (admin_token, _) = register(&app, "siteadmin@example.com").await;

    let (status, me) = send(
        &app,
        Method::GET,
        "/api/v1/auth/me",
        Some(&admin_token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(me["is_site_admin"], true);

    let (status, site) = send(&app, Method::GET, "/api/v1/site", None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(site["site_name"], "天穹 KnowledgeBase");

    let (status, updated) = send(
        &app,
        Method::PATCH,
        "/api/v1/site",
        Some(&admin_token),
        Some(json!({
            "site_name": "自定义知识库",
            "site_short_name": "自定义",
            "creator_name": "自定义协会",
            "footer_text": "自定义页脚"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{updated}");
    assert_eq!(updated["site_name"], "自定义知识库");
    assert_eq!(updated["creator_name"], "自定义协会");

    let (_, anonymous) = send(&app, Method::GET, "/api/v1/site", None, None).await;
    assert_eq!(anonymous["site_name"], "自定义知识库");

    let (user_token, _) = register(&app, "normaluser@example.com").await;
    let (status, _) = send(
        &app,
        Method::PATCH,
        "/api/v1/site",
        Some(&user_token),
        Some(json!({ "site_name": "越权修改" })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn site_admin_can_manage_accounts_and_close_registration() {
    let app = build_router(test_state().await);
    let (admin_token, _) = register(&app, "accounts-admin@example.com").await;
    let (normal_token, _) = register(&app, "accounts-normal@example.com").await;

    let (status, _) = send(
        &app,
        Method::GET,
        "/api/v1/admin/users",
        Some(&normal_token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, created) = send(
        &app,
        Method::POST,
        "/api/v1/admin/users",
        Some(&admin_token),
        Some(json!({
            "email": "manual@example.com",
            "name": "手工账号",
            "password": "Passw0rd!"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    let manual_id = created["user"]["id"].as_str().unwrap().to_owned();
    assert_eq!(created["user"]["is_disabled"], false);

    let (status, _) = send(
        &app,
        Method::POST,
        "/api/v1/auth/login",
        None,
        Some(json!({ "email": "manual@example.com", "password": "Passw0rd!" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let (status, disabled) = send(
        &app,
        Method::PATCH,
        &format!("/api/v1/admin/users/{manual_id}"),
        Some(&admin_token),
        Some(json!({ "is_disabled": true })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{disabled}");
    assert_eq!(disabled["is_disabled"], true);

    let (status, body) = send(
        &app,
        Method::POST,
        "/api/v1/auth/login",
        None,
        Some(json!({ "email": "manual@example.com", "password": "Passw0rd!" })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    assert_eq!(body["error"]["code"], "ACCOUNT_DISABLED");

    let (status, reset) = send(
        &app,
        Method::POST,
        &format!("/api/v1/admin/users/{manual_id}/reset-password"),
        Some(&admin_token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{reset}");
    let temp = reset["password"].as_str().unwrap().to_owned();
    assert!(temp.len() >= 8);

    let (status, _) = send(
        &app,
        Method::POST,
        "/api/v1/auth/login",
        None,
        Some(json!({ "email": "manual@example.com", "password": temp })),
    )
    .await;
    // 账号仍被禁用，但密码已更新；重新启用后即可登录。
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, _) = send(
        &app,
        Method::PATCH,
        &format!("/api/v1/admin/users/{manual_id}"),
        Some(&admin_token),
        Some(json!({ "is_disabled": false })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = send(
        &app,
        Method::POST,
        "/api/v1/auth/login",
        None,
        Some(json!({ "email": "manual@example.com", "password": temp })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let (status, closed) = send(
        &app,
        Method::PATCH,
        "/api/v1/site",
        Some(&admin_token),
        Some(json!({ "allow_registration": false })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{closed}");
    assert_eq!(closed["allow_registration"], false);

    let (status, body) = send(
        &app,
        Method::POST,
        "/api/v1/auth/register",
        None,
        Some(json!({
            "email": "blocked@example.com",
            "password": "Passw0rd!",
            "name": "被阻止"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
}

#[tokio::test]
async fn autosave_does_not_create_versions() {
    let app = build_router(test_state().await);
    let (token, _) = register(&app, "versions@example.com").await;
    let (_, space) = send(
        &app,
        Method::POST,
        "/api/v1/spaces",
        Some(&token),
        Some(json!({ "name": "版本空间" })),
    )
    .await;
    let space_id = space["id"].as_str().unwrap().to_owned();
    let (_, doc) = send(
        &app,
        Method::POST,
        &format!("/api/v1/spaces/{space_id}/documents"),
        Some(&token),
        Some(json!({ "title": "版本文档" })),
    )
    .await;
    let doc_id = doc["id"].as_str().unwrap().to_owned();

    let (status, _) = send(
        &app,
        Method::PUT,
        &format!("/api/v1/documents/{doc_id}/content"),
        Some(&token),
        Some(json!({ "content": "auto 1", "create_version": false })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (_, versions) = send(
        &app,
        Method::GET,
        &format!("/api/v1/documents/{doc_id}/versions"),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(versions["total"], 0);

    let (status, _) = send(
        &app,
        Method::PUT,
        &format!("/api/v1/documents/{doc_id}/content"),
        Some(&token),
        Some(json!({ "content": "manual", "create_version": true })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (_, versions) = send(
        &app,
        Method::GET,
        &format!("/api/v1/documents/{doc_id}/versions"),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(versions["total"], 1);

    let (status, _) = send(
        &app,
        Method::PATCH,
        &format!("/api/v1/documents/{doc_id}/content"),
        Some(&token),
        Some(json!({
            "base_rev": 2,
            "create_version": false,
            "ops": [{ "type": "insert", "pos": 0, "text": "x" }]
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (_, versions) = send(
        &app,
        Method::GET,
        &format!("/api/v1/documents/{doc_id}/versions"),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(versions["total"], 1);
}

#[tokio::test]
async fn public_space_slug_can_be_toggled() {
    let app = build_router(test_state().await);
    let (token, _) = register(&app, "public-space@example.com").await;
    let (_, space) = send(
        &app,
        Method::POST,
        "/api/v1/spaces",
        Some(&token),
        Some(json!({ "name": "公开知识库" })),
    )
    .await;
    let space_id = space["id"].as_str().unwrap().to_owned();
    let (_, doc) = send(
        &app,
        Method::POST,
        &format!("/api/v1/spaces/{space_id}/documents"),
        Some(&token),
        Some(json!({ "title": "公开文档" })),
    )
    .await;
    let doc_id = doc["id"].as_str().unwrap().to_owned();

    let (status, setting) = send(
        &app,
        Method::PUT,
        &format!("/api/v1/spaces/{space_id}/public"),
        Some(&token),
        Some(json!({ "public": true, "slug": "open-handbook" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{setting}");
    assert_eq!(setting["slug"], "open-handbook");

    let (status, list) = send(&app, Method::GET, "/api/v1/public/spaces", None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        list["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["slug"] == "open-handbook")
    );

    let (status, public_space) = send(
        &app,
        Method::GET,
        "/api/v1/public/spaces/open-handbook",
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{public_space}");
    assert_eq!(public_space["space"]["is_public"], true);
    assert_eq!(public_space["documents"].as_array().unwrap().len(), 1);
    let (status, _) = send(
        &app,
        Method::GET,
        &format!("/api/v1/public/spaces/open-handbook/documents/{doc_id}"),
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let (status, _) = send(
        &app,
        Method::PUT,
        &format!("/api/v1/spaces/{space_id}/public"),
        Some(&token),
        Some(json!({ "public": false })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = send(
        &app,
        Method::GET,
        "/api/v1/public/spaces/open-handbook",
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn totp_accepts_pasted_secret_and_admin_can_disable() {
    use base32::Alphabet;
    use hmac::{Hmac, Mac};
    use sha1::Sha1;

    fn code_for(secret: &str) -> String {
        let key = base32::decode(Alphabet::Rfc4648 { padding: false }, secret).unwrap();
        let counter = chrono::Utc::now().timestamp() / 30;
        let mut mac = <Hmac<Sha1> as Mac>::new_from_slice(&key).unwrap();
        mac.update(&counter.to_be_bytes());
        let digest = mac.finalize().into_bytes();
        let offset = (digest[19] & 0x0f) as usize;
        let binary = ((digest[offset] & 0x7f) as u32) << 24
            | (digest[offset + 1] as u32) << 16
            | (digest[offset + 2] as u32) << 8
            | digest[offset + 3] as u32;
        format!("{:06}", binary % 1_000_000)
    }

    let app = build_router(test_state().await);
    let (admin_token, _) = register(&app, "totp-admin@example.com").await;
    let (status, user) = send(
        &app,
        Method::POST,
        "/api/v1/admin/users",
        Some(&admin_token),
        Some(json!({
            "email": "totp-user@example.com",
            "name": "TOTP 用户",
            "password": "Passw0rd!"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{user}");
    let user_id = user["user"]["id"].as_str().unwrap().to_owned();
    let (_, auth) = send(
        &app,
        Method::POST,
        "/api/v1/auth/login",
        None,
        Some(json!({ "email": "totp-user@example.com", "password": "Passw0rd!" })),
    )
    .await;
    let user_token = auth["access_token"].as_str().unwrap().to_owned();

    // 粘贴带空格的小写密钥也应被规范化。
    let secret = "JBSWY3DPEHPK3PXP".to_lowercase();
    let spaced = format!(
        "{} {} {} {}",
        &secret[0..4],
        &secret[4..8],
        &secret[8..12],
        &secret[12..16]
    );
    let (status, _) = send(
        &app,
        Method::POST,
        "/api/v1/auth/totp/setup",
        Some(&user_token),
        Some(json!({ "secret": spaced })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = send(
        &app,
        Method::POST,
        "/api/v1/auth/totp/enable",
        Some(&user_token),
        Some(json!({ "code": code_for("JBSWY3DPEHPK3PXP") })),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    // 管理员强制关闭 2FA 后，用户重新登录不再进入挑战。
    let (status, disabled) = send(
        &app,
        Method::POST,
        &format!("/api/v1/admin/users/{user_id}/totp/disable"),
        Some(&admin_token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{disabled}");
    assert_eq!(disabled["totp_enabled"], false);
    let (status, logged_in) = send(
        &app,
        Method::POST,
        "/api/v1/auth/login",
        None,
        Some(json!({ "email": "totp-user@example.com", "password": "Passw0rd!" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{logged_in}");
    assert!(logged_in["access_token"].as_str().is_some());
}

#[tokio::test]
async fn global_search_highlights_unicode_and_respects_read_grants() {
    let app = build_router(test_state().await);
    let (owner, _) = register(&app, "search-owner@example.com").await;
    let (viewer, viewer_id) = register(&app, "search-viewer@example.com").await;
    let mut spaces = Vec::new();
    for name in ["共享空间", "私有空间"] {
        let (status, space) = send(
            &app,
            Method::POST,
            "/api/v1/spaces",
            Some(&owner),
            Some(json!({ "name": name })),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED, "{space}");
        let id = space["id"].as_str().unwrap();
        let (status, doc) = send(
            &app,
            Method::POST,
            &format!("/api/v1/spaces/{id}/documents"),
            Some(&owner),
            Some(json!({ "title": name })),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED, "{doc}");
        let doc_id = doc["id"].as_str().unwrap();
        let (status, body) = send(
            &app,
            Method::PUT,
            &format!("/api/v1/documents/{doc_id}/content"),
            Some(&owner),
            Some(json!({ "content": "前İ中文后" })),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        spaces.push(id.to_owned());
    }
    let uri = format!("/api/v1/search?q={}", urlencoding::encode("中文"));
    let (status, results) = send(&app, Method::GET, &uri, Some(&owner), None).await;
    assert_eq!(status, StatusCode::OK, "{results}");
    assert_eq!(results["total"], 2);
    assert_eq!(results["items"][0]["snippet"], "前İ<mark>中文</mark>后");

    let (status, group) = send(
        &app,
        Method::POST,
        "/api/v1/admin/groups",
        Some(&owner),
        Some(json!({ "name": "搜索读者" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{group}");
    let group_id = group["id"].as_str().unwrap();
    let (status, body) = send(
        &app,
        Method::POST,
        &format!("/api/v1/admin/groups/{group_id}/members"),
        Some(&owner),
        Some(json!({ "user_id": viewer_id })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (status, grant) = send(
        &app,
        Method::POST,
        &format!("/api/v1/spaces/{}/group-grants", spaces[0]),
        Some(&owner),
        Some(json!({ "group_id": group_id, "permission": "READ" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{grant}");

    let (status, results) = send(&app, Method::GET, &uri, Some(&viewer), None).await;
    assert_eq!(status, StatusCode::OK, "{results}");
    assert_eq!(results["total"], 1, "{results}");
    assert_eq!(results["items"].as_array().unwrap().len(), 1);
    assert_eq!(results["items"][0]["space_id"], spaces[0]);
    assert_eq!(results["items"][0]["snippet"], "前İ<mark>中文</mark>后");

    let (status, scoped) = send(
        &app,
        Method::GET,
        &format!("{uri}&space_id={}", spaces[0]),
        Some(&viewer),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{scoped}");
    assert_eq!(scoped["total"], 1, "{scoped}");
    assert_eq!(scoped["items"][0]["space_id"], spaces[0]);

    let (status, unauthorized_space) = send(
        &app,
        Method::GET,
        &format!("{uri}&space_id={}", spaces[1]),
        Some(&viewer),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{unauthorized_space}");

    let (status, _) = send(
        &app,
        Method::DELETE,
        &format!("/api/v1/spaces/{}/group-grants/{group_id}", spaces[0]),
        Some(&owner),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, after_revoke) = send(&app, Method::GET, &uri, Some(&viewer), None).await;
    assert_eq!(status, StatusCode::OK, "{after_revoke}");
    assert_eq!(after_revoke["total"], 0, "{after_revoke}");
    assert!(after_revoke["items"].as_array().unwrap().is_empty());
}

#[tokio::test]
async fn search_escapes_like_wildcards() {
    let app = build_router(test_state().await);
    let (owner, _) = register(&app, "search-like@example.com").await;
    let (status, space) = send(
        &app,
        Method::POST,
        "/api/v1/spaces",
        Some(&owner),
        Some(json!({ "name": "通配符空间" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{space}");
    let space_id = space["id"].as_str().unwrap();

    for (title, content) in [
        ("普通文档", "包含 spaceXid 和 pathXname"),
        ("字面量文档", "包含 space_id、100% 与 path\\name"),
    ] {
        let (status, doc) = send(
            &app,
            Method::POST,
            &format!("/api/v1/spaces/{space_id}/documents"),
            Some(&owner),
            Some(json!({ "title": title })),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED, "{doc}");
        let doc_id = doc["id"].as_str().unwrap();
        let (status, body) = send(
            &app,
            Method::PUT,
            &format!("/api/v1/documents/{doc_id}/content"),
            Some(&owner),
            Some(json!({ "content": content })),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
    }

    for (keyword, expected_mark) in [
        ("%", "<mark>%</mark>"),
        ("space_id", "<mark>space_id</mark>"),
        ("path\\name", "<mark>path\\name</mark>"),
    ] {
        let uri = format!(
            "/api/v1/search?q={}&space_id={space_id}",
            urlencoding::encode(keyword)
        );
        let (status, results) = send(&app, Method::GET, &uri, Some(&owner), None).await;
        assert_eq!(status, StatusCode::OK, "{results}");
        assert_eq!(results["total"], 1, "keyword={keyword}, results={results}");
        assert_eq!(results["items"][0]["doc_title"], "字面量文档");
        assert!(
            results["items"][0]["snippet"]
                .as_str()
                .unwrap()
                .contains(expected_mark),
            "{results}"
        );
    }
}

#[tokio::test]
async fn global_group_grants_posix_permissions_on_space() {
    let app = build_router(test_state().await);
    let (owner_token, _) = register(&app, "group-owner@example.com").await;
    let (viewer_token, viewer_id) = register(&app, "group-viewer@example.com").await;
    let (_, space) = send(
        &app,
        Method::POST,
        "/api/v1/spaces",
        Some(&owner_token),
        Some(json!({ "name": "分组权限空间" })),
    )
    .await;
    let space_id = space["id"].as_str().unwrap().to_owned();

    let (status, group) = send(
        &app,
        Method::POST,
        "/api/v1/admin/groups",
        Some(&owner_token),
        Some(json!({ "name": "编辑组", "description": "全局用户组" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{group}");
    let group_id = group["id"].as_str().unwrap().to_owned();
    let (status, _) = send(
        &app,
        Method::POST,
        &format!("/api/v1/admin/groups/{group_id}/members"),
        Some(&owner_token),
        Some(json!({ "user_id": viewer_id })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let (status, grant) = send(
        &app,
        Method::POST,
        &format!("/api/v1/spaces/{space_id}/group-grants"),
        Some(&owner_token),
        Some(json!({ "group_id": group_id, "permission": "WRITE" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{grant}");
    let (status, doc) = send(
        &app,
        Method::POST,
        &format!("/api/v1/spaces/{space_id}/documents"),
        Some(&viewer_token),
        Some(json!({ "title": "组权限文档" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{doc}");

    let (status, _) = send(
        &app,
        Method::POST,
        &format!("/api/v1/spaces/{space_id}/group-grants"),
        Some(&owner_token),
        Some(json!({ "group_id": group_id, "permission": "MANAGE" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, members) = send(
        &app,
        Method::GET,
        &format!("/api/v1/spaces/{space_id}/members"),
        Some(&viewer_token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{members}");

    let (status, _) = send(
        &app,
        Method::DELETE,
        &format!("/api/v1/spaces/{space_id}/group-grants/{group_id}"),
        Some(&owner_token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _) = send(
        &app,
        Method::POST,
        &format!("/api/v1/spaces/{space_id}/documents"),
        Some(&viewer_token),
        Some(json!({ "title": "撤销后文档" })),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}
