//! `/api/v1/documents` 路由（元数据、正文、版本、回收站还原）。

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::StatusCode,
    routing::{get, post},
};

use crate::auth::CurrentUser;
use crate::dto::{
    DiffQuery, DiffResult, DocumentContentDto, DocumentMetaDto, PageQuery, PageResult,
    PatchContentInput, PatchDocumentInput, PutContentInput, RevisionResponse, VersionMetaDto,
};
use crate::error::{AppResult, FieldError};
use crate::ids;
use crate::service;
use crate::state::AppState;

/// 文档模块路由。
pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/{id}",
            get(get_document)
                .patch(patch_document)
                .delete(delete_document),
        )
        .route("/{id}/restore", post(restore_document))
        .route(
            "/{id}/content",
            get(get_content)
                .post(put_content)
                .put(put_content)
                .patch(patch_content),
        )
        .route("/{id}/versions", get(list_versions))
        .route("/{id}/versions/{vid}", get(get_version))
        .route("/{id}/versions/{vid}/diff", get(diff_version))
        .route("/{id}/versions/{vid}/rollback", post(rollback_version))
}

async fn get_document(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<String>,
) -> AppResult<Json<DocumentMetaDto>> {
    let doc_id = ids::parse_id(&id, "id")?;
    Ok(Json(
        service::documents::get_document(&state, user.id, doc_id).await?,
    ))
}

async fn patch_document(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<String>,
    Json(input): Json<PatchDocumentInput>,
) -> AppResult<Json<DocumentMetaDto>> {
    let doc_id = ids::parse_id(&id, "id")?;
    Ok(Json(
        service::documents::patch_document(&state, user.id, doc_id, input).await?,
    ))
}

async fn delete_document(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<String>,
) -> AppResult<StatusCode> {
    let doc_id = ids::parse_id(&id, "id")?;
    service::documents::delete_document(&state, user.id, doc_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn restore_document(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<String>,
) -> AppResult<Json<DocumentMetaDto>> {
    let doc_id = ids::parse_id(&id, "id")?;
    Ok(Json(
        service::documents::restore_document(&state, user.id, doc_id).await?,
    ))
}

async fn get_content(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<String>,
) -> AppResult<Json<DocumentContentDto>> {
    let doc_id = ids::parse_id(&id, "id")?;
    Ok(Json(
        service::documents::get_content(&state, user.id, doc_id).await?,
    ))
}

async fn put_content(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<String>,
    Json(input): Json<PutContentInput>,
) -> AppResult<Json<DocumentContentDto>> {
    let doc_id = ids::parse_id(&id, "id")?;
    Ok(Json(
        service::documents::put_content(&state, user.id, doc_id, input).await?,
    ))
}

async fn patch_content(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<String>,
    Json(input): Json<PatchContentInput>,
) -> AppResult<Json<RevisionResponse>> {
    let doc_id = ids::parse_id(&id, "id")?;
    Ok(Json(
        service::documents::patch_content(&state, user.id, doc_id, input).await?,
    ))
}

async fn list_versions(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<String>,
    Query(query): Query<PageQuery>,
) -> AppResult<Json<PageResult<VersionMetaDto>>> {
    let doc_id = ids::parse_id(&id, "id")?;
    Ok(Json(
        service::versions::list_versions(&state, user.id, doc_id, &query).await?,
    ))
}

async fn get_version(
    State(state): State<AppState>,
    user: CurrentUser,
    Path((id, vid)): Path<(String, String)>,
) -> AppResult<Json<DocumentContentDto>> {
    let doc_id = ids::parse_id(&id, "id")?;
    let version = ids::parse_id(&vid, "vid")?;
    Ok(Json(
        service::versions::get_version(&state, user.id, doc_id, version).await?,
    ))
}

async fn diff_version(
    State(state): State<AppState>,
    user: CurrentUser,
    Path((id, vid)): Path<(String, String)>,
    Query(query): Query<DiffQuery>,
) -> AppResult<Json<DiffResult>> {
    let doc_id = ids::parse_id(&id, "id")?;
    let target = ids::parse_id(&vid, "vid")?;
    let base = query.base.ok_or_else(|| {
        crate::error::AppError::Validation(vec![FieldError::new("base", "缺少对比基准版本 base")])
    })?;
    Ok(Json(
        service::versions::diff(&state, user.id, doc_id, base, target).await?,
    ))
}

async fn rollback_version(
    State(state): State<AppState>,
    user: CurrentUser,
    Path((id, vid)): Path<(String, String)>,
) -> AppResult<Json<DocumentContentDto>> {
    let doc_id = ids::parse_id(&id, "id")?;
    let version = ids::parse_id(&vid, "vid")?;
    Ok(Json(
        service::versions::rollback(&state, user.id, doc_id, version).await?,
    ))
}
