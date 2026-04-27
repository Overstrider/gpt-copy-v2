use std::sync::Arc;

use async_trait::async_trait;
use axum::{
    body::Body,
    http::{Method, Request, StatusCode},
};
use backend::{
    AppConfig, AppState, ChatMessage, ChatProvider, ProviderError, ProviderStream, create_app,
    init_db,
};
use futures_util::stream;
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::sqlite::SqlitePoolOptions;
use tower::ServiceExt;

#[derive(Clone)]
struct FakeProvider {
    completion: Result<String, ProviderError>,
    stream_tokens: Vec<Result<String, ProviderError>>,
}

#[async_trait]
impl ChatProvider for FakeProvider {
    async fn complete(
        &self,
        _model: &str,
        _messages: Vec<ChatMessage>,
    ) -> Result<String, ProviderError> {
        self.completion.clone()
    }

    async fn stream(
        &self,
        _model: &str,
        _messages: Vec<ChatMessage>,
    ) -> Result<ProviderStream, ProviderError> {
        Ok(Box::pin(stream::iter(self.stream_tokens.clone())))
    }
}

async fn app_with(provider: FakeProvider) -> axum::Router {
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .expect("connect sqlite");
    init_db(&pool).await.expect("initialize schema");

    create_app(AppState::new(
        pool,
        Arc::new(provider),
        AppConfig {
            model: "test-model".to_string(),
            frontend_origin: "http://localhost:3000".to_string(),
        },
    ))
}

async fn request(
    app: axum::Router,
    method: Method,
    uri: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let body = body.map_or_else(Body::empty, |value| Body::from(value.to_string()));
    let response = app
        .oneshot(
            Request::builder()
                .method(method)
                .uri(uri)
                .header("content-type", "application/json")
                .body(body)
                .unwrap(),
        )
        .await
        .unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, value)
}

async fn stream_request(app: axum::Router, body: Value) -> (StatusCode, String) {
    let response = app
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/chat/stream")
                .header("content-type", "application/json")
                .body(Body::from(body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (status, String::from_utf8(bytes.to_vec()).unwrap())
}

#[tokio::test]
async fn health_returns_ok_status() {
    let app = app_with(FakeProvider {
        completion: Ok("unused".to_string()),
        stream_tokens: vec![],
    })
    .await;

    let (status, body) = request(app, Method::GET, "/health", None).await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!({ "status": "ok" }));
}

#[tokio::test]
async fn chat_rejects_empty_message_with_structured_validation_error() {
    let app = app_with(FakeProvider {
        completion: Ok("unused".to_string()),
        stream_tokens: vec![],
    })
    .await;

    let (status, body) = request(
        app,
        Method::POST,
        "/api/chat",
        Some(json!({ "message": "   " })),
    )
    .await;

    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"]["code"], "validation_error");
}

#[tokio::test]
async fn chat_rejects_missing_message_with_structured_validation_error() {
    let app = app_with(FakeProvider {
        completion: Ok("unused".to_string()),
        stream_tokens: vec![],
    })
    .await;

    let (status, body) = request(app, Method::POST, "/api/chat", Some(json!({}))).await;

    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"]["code"], "validation_error");
}

#[tokio::test]
async fn chat_rejects_malformed_json_with_structured_validation_error() {
    let app = app_with(FakeProvider {
        completion: Ok("unused".to_string()),
        stream_tokens: vec![],
    })
    .await;

    let response = app
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/chat")
                .header("content-type", "application/json")
                .body(Body::from("{"))
                .unwrap(),
        )
        .await
        .unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let body: Value = serde_json::from_slice(&bytes).unwrap();

    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"]["code"], "validation_error");
}

#[tokio::test]
async fn conversations_are_created_and_listed_with_stable_fields() {
    let app = app_with(FakeProvider {
        completion: Ok("unused".to_string()),
        stream_tokens: vec![],
    })
    .await;

    let (create_status, created) = request(
        app.clone(),
        Method::POST,
        "/api/conversations",
        Some(json!({ "title": "First chat" })),
    )
    .await;
    let (list_status, listed) = request(app, Method::GET, "/api/conversations", None).await;

    assert_eq!(create_status, StatusCode::CREATED);
    assert_eq!(created["title"], "First chat");
    assert!(created["id"].as_str().unwrap().len() > 10);
    assert!(created["created_at"].as_str().unwrap().contains('T'));
    assert_eq!(list_status, StatusCode::OK);
    assert_eq!(listed.as_array().unwrap().len(), 1);
    assert_eq!(listed[0]["id"], created["id"]);
}

#[tokio::test]
async fn chat_persists_user_and_assistant_messages() {
    let app = app_with(FakeProvider {
        completion: Ok("Hello from fake".to_string()),
        stream_tokens: vec![],
    })
    .await;

    let (chat_status, chat) = request(
        app.clone(),
        Method::POST,
        "/api/chat",
        Some(json!({ "message": "Hello" })),
    )
    .await;
    let conversation_id = chat["conversation"]["id"].as_str().unwrap();
    let (messages_status, messages) = request(
        app,
        Method::GET,
        &format!("/api/conversations/{conversation_id}/messages"),
        None,
    )
    .await;

    assert_eq!(chat_status, StatusCode::OK);
    assert_eq!(chat["messages"][0]["role"], "user");
    assert_eq!(chat["messages"][1]["role"], "assistant");
    assert_eq!(messages_status, StatusCode::OK);
    assert_eq!(messages.as_array().unwrap().len(), 2);
    assert_eq!(messages[1]["content"], "Hello from fake");
}

#[tokio::test]
async fn streaming_chat_emits_tokens_done_and_persists_assistant_message() {
    let app = app_with(FakeProvider {
        completion: Ok("unused".to_string()),
        stream_tokens: vec![Ok("Hel".to_string()), Ok("lo".to_string())],
    })
    .await;

    let (stream_status, stream_body) =
        stream_request(app.clone(), json!({ "message": "Say hi" })).await;
    let conversation_id = stream_body
        .lines()
        .find_map(|line| {
            let value: Value = serde_json::from_str(line).ok()?;
            (value["type"] == "done")
                .then(|| value["conversation_id"].as_str().unwrap().to_string())
        })
        .unwrap();
    let (_messages_status, messages) = request(
        app,
        Method::GET,
        &format!("/api/conversations/{conversation_id}/messages"),
        None,
    )
    .await;

    assert_eq!(stream_status, StatusCode::OK);
    assert!(stream_body.contains(r#""type":"token","content":"Hel""#));
    assert!(stream_body.contains(r#""type":"token","content":"lo""#));
    assert!(stream_body.contains(r#""type":"done""#));
    assert_eq!(messages[1]["role"], "assistant");
    assert_eq!(messages[1]["content"], "Hello");
}

#[tokio::test]
async fn provider_failure_returns_error_without_assistant_success() {
    let app = app_with(FakeProvider {
        completion: Err(ProviderError::Upstream("provider unavailable".to_string())),
        stream_tokens: vec![],
    })
    .await;

    let (chat_status, chat) = request(
        app.clone(),
        Method::POST,
        "/api/chat",
        Some(json!({ "message": "Hello" })),
    )
    .await;
    let conversation_id = chat["conversation_id"].as_str().unwrap();
    let (_messages_status, messages) = request(
        app,
        Method::GET,
        &format!("/api/conversations/{conversation_id}/messages"),
        None,
    )
    .await;

    assert_eq!(chat_status, StatusCode::BAD_GATEWAY);
    assert_eq!(chat["error"]["code"], "provider_error");
    assert_eq!(messages.as_array().unwrap().len(), 1);
    assert_eq!(messages[0]["role"], "user");
}
