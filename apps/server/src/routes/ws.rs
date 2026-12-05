//! Yjs 实时协作 WebSocket 路由：一次性票据 + 文档房间。

use std::sync::Arc;

use axum::{
    Json, Router,
    extract::{
        Path, Query, State,
        ws::{WebSocket, WebSocketUpgrade},
    },
    response::Response,
    routing::{get, post},
};
use futures_util::StreamExt;
use serde::Deserialize;
use tokio::sync::Mutex;
use yrs_axum::ws::{AxumSink, AxumStream};

use crate::auth::CurrentUser;
use crate::dto::{SpaceRole, TicketInput, TicketResponse};
use crate::error::AppResult;
use crate::ids;
use crate::service::permissions;
use crate::state::AppState;

#[derive(Debug, Deserialize)]
struct TicketQuery {
    ticket: String,
}

/// `/api/v1/ws` 路由。
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/ticket", post(issue_ticket))
        .route("/documents/{id}", get(connect))
}

async fn issue_ticket(
    State(state): State<AppState>,
    user: CurrentUser,
    Json(input): Json<TicketInput>,
) -> AppResult<Json<TicketResponse>> {
    let doc_id = ids::parse_id(&input.doc_id, "doc_id")?;
    let (document, _) = permissions::document_for_member(state.db(), doc_id, user.id).await?;
    permissions::require_role(state.db(), document.space_id, user.id, SpaceRole::Editor).await?;
    let ticket = state.collab.issue_ticket(doc_id, user.id).await?;
    Ok(Json(TicketResponse {
        ticket,
        expires_in: 30,
    }))
}

async fn connect(
    State(state): State<AppState>,
    ws: WebSocketUpgrade,
    Path(id): Path<String>,
    Query(query): Query<TicketQuery>,
) -> AppResult<Response> {
    let doc_id = ids::parse_id(&id, "id")?;
    let user_id = state.collab.consume_ticket(&query.ticket, doc_id).await?;
    let (document, _) = permissions::document_for_member(state.db(), doc_id, user_id).await?;
    permissions::require_role(state.db(), document.space_id, user_id, SpaceRole::Editor).await?;
    let room = state.collab.room(&document).await?;

    Ok(ws.on_upgrade(move |socket| peer(socket, room)))
}

async fn peer(socket: WebSocket, room: Arc<yrs_axum::broadcast::BroadcastGroup>) {
    let (sink, stream) = socket.split();
    let sink = Arc::new(Mutex::new(AxumSink::from(sink)));
    let stream = AxumStream::from(stream);
    let subscription = room.subscribe(sink, stream);
    match subscription.completed().await {
        Ok(()) => tracing::debug!("collab websocket closed"),
        Err(error) => tracing::debug!(%error, "collab websocket closed with error"),
    }
}
