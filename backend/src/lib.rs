use std::{convert::Infallible, env, net::SocketAddr, pin::Pin, str::FromStr, sync::Arc};

use async_stream::stream;
use async_trait::async_trait;
use axum::{
    Json, Router,
    body::{Body, Bytes},
    extract::{Path, State, rejection::JsonRejection},
    http::{HeaderValue, Method, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use chrono::Utc;
use futures_core::Stream;
use futures_util::StreamExt;
use reqwest::header::{AUTHORIZATION, CONTENT_TYPE, HeaderMap, HeaderValue as ReqwestHeaderValue};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{
    FromRow, SqlitePool,
    sqlite::{SqliteConnectOptions, SqlitePoolOptions},
};
use thiserror::Error;
use tower_http::{cors::CorsLayer, trace::TraceLayer};
use uuid::Uuid;

pub type ProviderStream = Pin<Box<dyn Stream<Item = Result<String, ProviderError>> + Send>>;

#[derive(Clone)]
pub struct AppConfig {
    pub model: String,
    pub frontend_origin: String,
}

#[derive(Clone)]
pub struct AppState {
    pool: SqlitePool,
    provider: Arc<dyn ChatProvider>,
    config: AppConfig,
}

impl AppState {
    pub fn new(pool: SqlitePool, provider: Arc<dyn ChatProvider>, config: AppConfig) -> Self {
        Self {
            pool,
            provider,
            config,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Clone, Error)]
pub enum ProviderError {
    #[error("provider configuration is missing")]
    MissingConfiguration,
    #[error("provider request failed: {0}")]
    Upstream(String),
}

#[async_trait]
pub trait ChatProvider: Send + Sync {
    async fn complete(
        &self,
        model: &str,
        messages: Vec<ChatMessage>,
    ) -> Result<String, ProviderError>;

    async fn stream(
        &self,
        model: &str,
        messages: Vec<ChatMessage>,
    ) -> Result<ProviderStream, ProviderError>;
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct Conversation {
    pub id: String,
    pub title: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct Message {
    pub id: String,
    pub conversation_id: String,
    pub role: String,
    pub content: String,
    pub created_at: String,
}

#[derive(Debug, Deserialize)]
struct CreateConversationRequest {
    title: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ChatRequest {
    conversation_id: Option<String>,
    message: String,
}

#[derive(Debug, Serialize)]
struct ChatResponse {
    conversation: Conversation,
    messages: Vec<Message>,
}

#[derive(Debug, Serialize)]
struct ErrorEnvelope {
    error: ErrorBody,
    #[serde(skip_serializing_if = "Option::is_none")]
    conversation_id: Option<String>,
}

#[derive(Debug, Serialize)]
struct ErrorBody {
    code: &'static str,
    message: String,
}

#[derive(Serialize)]
struct TokenEvent<'a> {
    #[serde(rename = "type")]
    event_type: &'static str,
    content: &'a str,
}

#[derive(Serialize)]
struct DoneEvent<'a> {
    #[serde(rename = "type")]
    event_type: &'static str,
    conversation_id: &'a str,
    message_id: &'a str,
}

#[derive(Debug, Error)]
enum ApiError {
    #[error("validation error: {0}")]
    Validation(String),
    #[error("conversation not found")]
    NotFound,
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),
    #[error("provider error: {0}")]
    Provider(#[from] ProviderError),
}

impl ApiError {
    fn status_code(&self) -> StatusCode {
        match self {
            Self::Validation(_) => StatusCode::BAD_REQUEST,
            Self::NotFound => StatusCode::NOT_FOUND,
            Self::Database(_) => StatusCode::INTERNAL_SERVER_ERROR,
            Self::Provider(_) => StatusCode::BAD_GATEWAY,
        }
    }

    fn code(&self) -> &'static str {
        match self {
            Self::Validation(_) => "validation_error",
            Self::NotFound => "not_found",
            Self::Database(_) => "database_error",
            Self::Provider(_) => "provider_error",
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let status = self.status_code();
        let body = Json(ErrorEnvelope {
            error: ErrorBody {
                code: self.code(),
                message: self.to_string(),
            },
            conversation_id: None,
        });
        (status, body).into_response()
    }
}

pub fn create_app(state: AppState) -> Router {
    let origin = state
        .config
        .frontend_origin
        .parse::<HeaderValue>()
        .unwrap_or_else(|_| HeaderValue::from_static("http://localhost:3000"));
    let cors = CorsLayer::new()
        .allow_origin(origin)
        .allow_methods([Method::GET, Method::POST, Method::OPTIONS])
        .allow_headers([header::CONTENT_TYPE]);

    Router::new()
        .route("/health", get(health))
        .route(
            "/api/conversations",
            get(list_conversations).post(create_conversation),
        )
        .route(
            "/api/conversations/{id}/messages",
            get(conversation_messages),
        )
        .route("/api/chat", post(chat))
        .route("/api/chat/stream", post(stream_chat))
        .layer(cors)
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

pub async fn init_db(pool: &SqlitePool) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS conversations (
            id TEXT PRIMARY KEY,
            title TEXT NOT NULL,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        )
        "#,
    )
    .execute(pool)
    .await?;

    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS messages (
            id TEXT PRIMARY KEY,
            conversation_id TEXT NOT NULL,
            role TEXT NOT NULL,
            content TEXT NOT NULL,
            created_at TEXT NOT NULL,
            FOREIGN KEY (conversation_id) REFERENCES conversations(id) ON DELETE CASCADE
        )
        "#,
    )
    .execute(pool)
    .await?;

    sqlx::query(
        "CREATE INDEX IF NOT EXISTS idx_messages_conversation_created ON messages(conversation_id, created_at)",
    )
    .execute(pool)
    .await?;

    Ok(())
}

pub async fn connect_db(database_url: &str) -> Result<SqlitePool, sqlx::Error> {
    let options = SqliteConnectOptions::from_str(database_url)?.create_if_missing(true);
    SqlitePoolOptions::new()
        .max_connections(5)
        .connect_with(options)
        .await
}

async fn health() -> Json<Value> {
    Json(json!({ "status": "ok" }))
}

async fn list_conversations(
    State(state): State<AppState>,
) -> Result<Json<Vec<Conversation>>, ApiError> {
    let conversations = sqlx::query_as::<_, Conversation>(
        r#"
        SELECT id, title, created_at, updated_at
        FROM conversations
        ORDER BY updated_at DESC
        "#,
    )
    .fetch_all(&state.pool)
    .await?;

    Ok(Json(conversations))
}

async fn create_conversation(
    State(state): State<AppState>,
    payload: Result<Json<CreateConversationRequest>, JsonRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let payload = parse_json(payload)?;
    let conversation = insert_conversation(&state.pool, payload.title).await?;
    Ok((StatusCode::CREATED, Json(conversation)))
}

async fn conversation_messages(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Vec<Message>>, ApiError> {
    ensure_conversation(&state.pool, &id).await?;
    Ok(Json(fetch_messages(&state.pool, &id).await?))
}

async fn chat(
    State(state): State<AppState>,
    payload: Result<Json<ChatRequest>, JsonRejection>,
) -> Result<Response, ApiError> {
    let payload = parse_json(payload)?;
    let prompt = validate_prompt(&payload.message)?;
    let conversation =
        get_or_create_conversation(&state.pool, payload.conversation_id, &prompt).await?;
    let user_message = insert_message(&state.pool, &conversation.id, "user", &prompt).await?;
    let provider_messages = provider_messages(&state.pool, &conversation.id).await?;

    let assistant_content = match state
        .provider
        .complete(&state.config.model, provider_messages)
        .await
    {
        Ok(content) => content,
        Err(error) => {
            let status = StatusCode::BAD_GATEWAY;
            let body = Json(ErrorEnvelope {
                error: ErrorBody {
                    code: "provider_error",
                    message: error.to_string(),
                },
                conversation_id: Some(conversation.id),
            });
            return Ok((status, body).into_response());
        }
    };

    let assistant_message = insert_message(
        &state.pool,
        &conversation.id,
        "assistant",
        &assistant_content,
    )
    .await?;
    let response = ChatResponse {
        conversation,
        messages: vec![user_message, assistant_message],
    };

    Ok(Json(response).into_response())
}

async fn stream_chat(
    State(state): State<AppState>,
    payload: Result<Json<ChatRequest>, JsonRejection>,
) -> Result<Response, ApiError> {
    let payload = parse_json(payload)?;
    let prompt = validate_prompt(&payload.message)?;
    let conversation =
        get_or_create_conversation(&state.pool, payload.conversation_id, &prompt).await?;
    insert_message(&state.pool, &conversation.id, "user", &prompt).await?;
    let provider_messages = provider_messages(&state.pool, &conversation.id).await?;
    let provider_stream = state
        .provider
        .stream(&state.config.model, provider_messages)
        .await?;
    let pool = state.pool;
    let conversation_id = conversation.id;

    let response_stream = stream! {
        let mut provider_stream = provider_stream;
        let mut assistant_content = String::new();
        let mut provider_failed = false;

        while let Some(next) = provider_stream.next().await {
            match next {
                Ok(token) => {
                    assistant_content.push_str(&token);
                    yield json_line(&TokenEvent { event_type: "token", content: &token });
                }
                Err(error) => {
                    provider_failed = true;
                    yield json_line(json!({
                        "type": "error",
                        "error": { "code": "provider_error", "message": error.to_string() }
                    }));
                    break;
                }
            }
        }

        if !provider_failed {
            match insert_message(&pool, &conversation_id, "assistant", &assistant_content).await {
                Ok(message) => yield json_line(&DoneEvent { event_type: "done", conversation_id: &conversation_id, message_id: &message.id }),
                Err(error) => yield json_line(json!({
                    "type": "error",
                    "error": { "code": "database_error", "message": error.to_string() }
                })),
            }
        }
    };

    Ok(Response::builder()
        .status(StatusCode::OK)
        .header("content-type", "application/x-ndjson")
        .body(Body::from_stream(response_stream))
        .expect("stream response"))
}

fn json_line<T: Serialize>(value: T) -> Result<Bytes, Infallible> {
    Ok(Bytes::from(format!(
        "{}\n",
        serde_json::to_string(&value).expect("serialize stream event")
    )))
}

fn parse_json<T>(payload: Result<Json<T>, JsonRejection>) -> Result<T, ApiError> {
    payload.map(|Json(value)| value).map_err(|error| {
        ApiError::Validation(format!("invalid JSON payload: {}", error.body_text()))
    })
}

fn validate_prompt(message: &str) -> Result<String, ApiError> {
    let prompt = message.trim();
    if prompt.is_empty() {
        return Err(ApiError::Validation("message is required".to_string()));
    }
    Ok(prompt.to_string())
}

async fn get_or_create_conversation(
    pool: &SqlitePool,
    id: Option<String>,
    prompt: &str,
) -> Result<Conversation, ApiError> {
    match id {
        Some(id) => ensure_conversation(pool, &id).await,
        None => {
            let title = prompt.chars().take(48).collect::<String>();
            Ok(insert_conversation(pool, Some(title)).await?)
        }
    }
}

async fn insert_conversation(
    pool: &SqlitePool,
    title: Option<String>,
) -> Result<Conversation, sqlx::Error> {
    let now = Utc::now().to_rfc3339();
    let conversation = Conversation {
        id: Uuid::new_v4().to_string(),
        title: title
            .and_then(|value| {
                let trimmed = value.trim().to_string();
                (!trimmed.is_empty()).then_some(trimmed)
            })
            .unwrap_or_else(|| "New conversation".to_string()),
        created_at: now.clone(),
        updated_at: now,
    };

    sqlx::query(
        r#"
        INSERT INTO conversations (id, title, created_at, updated_at)
        VALUES (?1, ?2, ?3, ?4)
        "#,
    )
    .bind(&conversation.id)
    .bind(&conversation.title)
    .bind(&conversation.created_at)
    .bind(&conversation.updated_at)
    .execute(pool)
    .await?;

    Ok(conversation)
}

async fn ensure_conversation(pool: &SqlitePool, id: &str) -> Result<Conversation, ApiError> {
    sqlx::query_as::<_, Conversation>(
        r#"
        SELECT id, title, created_at, updated_at
        FROM conversations
        WHERE id = ?1
        "#,
    )
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or(ApiError::NotFound)
}

async fn insert_message(
    pool: &SqlitePool,
    conversation_id: &str,
    role: &str,
    content: &str,
) -> Result<Message, sqlx::Error> {
    let now = Utc::now().to_rfc3339();
    let message = Message {
        id: Uuid::new_v4().to_string(),
        conversation_id: conversation_id.to_string(),
        role: role.to_string(),
        content: content.to_string(),
        created_at: now.clone(),
    };

    sqlx::query(
        r#"
        INSERT INTO messages (id, conversation_id, role, content, created_at)
        VALUES (?1, ?2, ?3, ?4, ?5)
        "#,
    )
    .bind(&message.id)
    .bind(&message.conversation_id)
    .bind(&message.role)
    .bind(&message.content)
    .bind(&message.created_at)
    .execute(pool)
    .await?;

    sqlx::query("UPDATE conversations SET updated_at = ?1 WHERE id = ?2")
        .bind(now)
        .bind(conversation_id)
        .execute(pool)
        .await?;

    Ok(message)
}

async fn fetch_messages(
    pool: &SqlitePool,
    conversation_id: &str,
) -> Result<Vec<Message>, sqlx::Error> {
    sqlx::query_as::<_, Message>(
        r#"
        SELECT id, conversation_id, role, content, created_at
        FROM messages
        WHERE conversation_id = ?1
        ORDER BY created_at ASC
        "#,
    )
    .bind(conversation_id)
    .fetch_all(pool)
    .await
}

async fn provider_messages(
    pool: &SqlitePool,
    conversation_id: &str,
) -> Result<Vec<ChatMessage>, sqlx::Error> {
    Ok(fetch_messages(pool, conversation_id)
        .await?
        .into_iter()
        .map(|message| ChatMessage {
            role: message.role,
            content: message.content,
        })
        .collect())
}

#[derive(Clone)]
pub struct OpenRouterProvider {
    api_key: Option<String>,
    client: reqwest::Client,
}

impl OpenRouterProvider {
    pub fn from_env() -> Self {
        Self {
            api_key: env::var("OPENROUTER_API_KEY")
                .ok()
                .filter(|value| !value.trim().is_empty()),
            client: reqwest::Client::new(),
        }
    }

    fn headers(&self) -> Result<HeaderMap, ProviderError> {
        let api_key = self
            .api_key
            .as_deref()
            .ok_or(ProviderError::MissingConfiguration)?;
        let mut headers = HeaderMap::new();
        headers.insert(
            CONTENT_TYPE,
            ReqwestHeaderValue::from_static("application/json"),
        );
        headers.insert(
            AUTHORIZATION,
            ReqwestHeaderValue::from_str(&format!("Bearer {api_key}"))
                .map_err(|error| ProviderError::Upstream(error.to_string()))?,
        );
        Ok(headers)
    }
}

#[async_trait]
impl ChatProvider for OpenRouterProvider {
    async fn complete(
        &self,
        model: &str,
        messages: Vec<ChatMessage>,
    ) -> Result<String, ProviderError> {
        let response = self
            .client
            .post("https://openrouter.ai/api/v1/chat/completions")
            .headers(self.headers()?)
            .json(&json!({
                "model": model,
                "messages": messages,
            }))
            .send()
            .await
            .map_err(|error| ProviderError::Upstream(error.to_string()))?;

        if !response.status().is_success() {
            return Err(ProviderError::Upstream(format!(
                "status {}",
                response.status()
            )));
        }

        let body: Value = response
            .json()
            .await
            .map_err(|error| ProviderError::Upstream(error.to_string()))?;
        body["choices"][0]["message"]["content"]
            .as_str()
            .map(ToString::to_string)
            .ok_or_else(|| ProviderError::Upstream("missing assistant content".to_string()))
    }

    async fn stream(
        &self,
        model: &str,
        messages: Vec<ChatMessage>,
    ) -> Result<ProviderStream, ProviderError> {
        let response = self
            .client
            .post("https://openrouter.ai/api/v1/chat/completions")
            .headers(self.headers()?)
            .json(&json!({
                "model": model,
                "messages": messages,
                "stream": true,
            }))
            .send()
            .await
            .map_err(|error| ProviderError::Upstream(error.to_string()))?;

        if !response.status().is_success() {
            return Err(ProviderError::Upstream(format!(
                "status {}",
                response.status()
            )));
        }

        let stream = stream! {
            let mut buffer = Vec::<u8>::new();
            let mut bytes = response.bytes_stream();
            let mut failed = false;

            while let Some(next) = bytes.next().await {
                let chunk = match next {
                    Ok(chunk) => chunk,
                    Err(error) => {
                        yield Err(ProviderError::Upstream(error.to_string()));
                        break;
                    }
                };
                buffer.extend_from_slice(&chunk);

                while let Some(index) = buffer.iter().position(|byte| *byte == b'\n') {
                    let mut line = buffer.drain(..=index).collect::<Vec<u8>>();
                    if line.last() == Some(&b'\n') {
                        line.pop();
                    }
                    if line.last() == Some(&b'\r') {
                        line.pop();
                    }
                    match openrouter_token_from_line(&line) {
                        Ok(Some(content)) => yield Ok(content),
                        Ok(None) => {}
                        Err(error) => {
                            failed = true;
                            yield Err(error);
                            break;
                        }
                    }
                }
                if failed {
                    break;
                }
            }

            if !failed && !buffer.is_empty() {
                match openrouter_token_from_line(&buffer) {
                    Ok(Some(content)) => yield Ok(content),
                    Ok(None) => {}
                    Err(error) => yield Err(error),
                }
            }
        };

        Ok(Box::pin(stream))
    }
}

fn openrouter_token_from_line(line: &[u8]) -> Result<Option<String>, ProviderError> {
    let line =
        std::str::from_utf8(line).map_err(|error| ProviderError::Upstream(error.to_string()))?;
    let line = line.trim();
    let Some(data) = line.strip_prefix("data:") else {
        return Ok(None);
    };
    let data = data.trim();
    if data == "[DONE]" {
        return Ok(None);
    }

    let value = serde_json::from_str::<Value>(data)
        .map_err(|error| ProviderError::Upstream(error.to_string()))?;
    Ok(value["choices"][0]["delta"]["content"]
        .as_str()
        .map(ToString::to_string))
}

pub async fn run() -> Result<(), Box<dyn std::error::Error>> {
    dotenvy::dotenv().ok();
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "backend=info,tower_http=info".into()),
        )
        .init();

    let database_url =
        env::var("DATABASE_URL").unwrap_or_else(|_| "sqlite://gpt-copy.db".to_string());
    let port = env::var("BACKEND_PORT")
        .ok()
        .and_then(|value| value.parse::<u16>().ok())
        .unwrap_or(8080);
    let model = env::var("OPENROUTER_MODEL").unwrap_or_else(|_| "openrouter/free".to_string());
    let frontend_origin =
        env::var("FRONTEND_ORIGIN").unwrap_or_else(|_| "http://localhost:3000".to_string());

    let pool = connect_db(&database_url).await?;
    init_db(&pool).await?;
    let state = AppState::new(
        pool,
        Arc::new(OpenRouterProvider::from_env()),
        AppConfig {
            model,
            frontend_origin,
        },
    );
    let app = create_app(state);
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let listener = tokio::net::TcpListener::bind(addr).await?;

    tracing::info!(%addr, "backend listening");
    axum::serve(listener, app).await?;
    Ok(())
}
