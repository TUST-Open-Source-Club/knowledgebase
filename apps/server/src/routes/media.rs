//! `/api/v1/media` 路由。

use axum::{
    Json, Router,
    body::Body,
    extract::{DefaultBodyLimit, Multipart, Path, State},
    http::{StatusCode, header},
    response::Response,
    routing::{get, post},
};

use crate::auth::{CurrentUser, OptionalCurrentUser};
use crate::dto::MediaMeta;
use crate::error::{AppError, AppResult};
use crate::service;
use crate::service::media::UploadedFile;
use crate::state::AppState;
use crate::validation;

/// 媒体路由；请求体上限略高于 20MB 以容纳 multipart 开销。
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", post(upload))
        .route("/{key}", get(download))
        .layer(DefaultBodyLimit::max(25 * 1024 * 1024))
}

async fn upload(
    State(state): State<AppState>,
    user: CurrentUser,
    mut multipart: Multipart,
) -> AppResult<(StatusCode, Json<MediaMeta>)> {
    let mut purpose: Option<String> = None;
    let mut doc_id: Option<String> = None;
    let mut file: Option<UploadedFile> = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|_| validation::invalid("file", "multipart 解析失败"))?
    {
        let name = field.name().unwrap_or("").to_owned();
        match name.as_str() {
            "purpose" => {
                purpose = Some(
                    field
                        .text()
                        .await
                        .map_err(|_| validation::invalid("purpose", "purpose 读取失败"))?,
                );
            }
            "doc_id" => {
                doc_id = Some(
                    field
                        .text()
                        .await
                        .map_err(|_| validation::invalid("doc_id", "doc_id 读取失败"))?,
                );
            }
            "file" => {
                let file_name = field
                    .file_name()
                    .ok_or_else(|| validation::invalid("file", "缺少文件名"))?
                    .to_owned();
                let bytes = field
                    .bytes()
                    .await
                    .map_err(|_| validation::invalid("file", "文件读取失败"))?;
                file = Some(UploadedFile {
                    file_name,
                    bytes: bytes.to_vec(),
                });
            }
            _ => {
                let _ = field.bytes().await;
            }
        }
    }

    let purpose = purpose.ok_or_else(|| validation::invalid("purpose", "缺少 purpose 字段"))?;
    let file = file.ok_or_else(|| validation::invalid("file", "缺少 file 字段"))?;
    let meta = service::media::upload(&state, user.id, &purpose, doc_id.as_deref(), file).await?;
    Ok((StatusCode::CREATED, Json(meta)))
}

async fn download(
    State(state): State<AppState>,
    OptionalCurrentUser(user): OptionalCurrentUser,
    Path(key): Path<String>,
) -> AppResult<Response> {
    let (mime, bytes) = service::media::download(&state, &key, user.map(|user| user.id)).await?;
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, mime)
        .header(header::CACHE_CONTROL, "public, max-age=31536000, immutable")
        .body(Body::from(bytes))
        .map_err(|error| AppError::Internal(anyhow::anyhow!("构造媒体响应失败: {error}")))
}
