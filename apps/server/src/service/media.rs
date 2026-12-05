//! 媒体附件：图片 / 视频 / 文件上传与按空间权限下载（P1）。

use chrono::Utc;
use sea_orm::{ActiveModelTrait, EntityTrait, Set};

use crate::dto::{MediaMeta, SpaceRole};
use crate::entities::media;
use crate::error::{AppError, AppResult};
use crate::ids;
use crate::service::{documents, permissions};
use crate::state::AppState;
use crate::validation;

const IMAGE_EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "gif", "webp", "svg"];
const VIDEO_EXTENSIONS: &[&str] = &["mp4", "webm", "mov"];
const FILE_EXTENSIONS: &[&str] = &[
    "pdf", "zip", "txt", "md", "doc", "docx", "xls", "xlsx", "ppt", "pptx",
];

/// 上传结果。
pub struct UploadedFile {
    pub file_name: String,
    pub bytes: Vec<u8>,
}

/// 保存上传文件并写入元数据。
pub async fn upload(
    state: &AppState,
    user_id: i64,
    purpose: &str,
    doc_id: Option<&str>,
    file: UploadedFile,
) -> AppResult<MediaMeta> {
    if file.bytes.len() > state.config.max_upload_bytes {
        return Err(validation::invalid("file", "文件大小超过 20MB 限制"));
    }
    if file.bytes.is_empty() {
        return Err(validation::invalid("file", "文件不能为空"));
    }
    if file.file_name.chars().count() > 255 {
        return Err(validation::invalid("file", "文件名不能超过 255 个字符"));
    }

    let purpose = match purpose {
        "avatar" | "doc-image" | "doc-file" => purpose,
        _ => {
            return Err(validation::invalid(
                "purpose",
                "purpose 必须是 avatar / doc-image / doc-file",
            ));
        }
    };

    let extension = file
        .file_name
        .rsplit_once('.')
        .map(|(_, ext)| ext.to_lowercase())
        .filter(|ext| !ext.is_empty())
        .ok_or_else(|| validation::invalid("file", "文件缺少扩展名"))?;

    let allowed = match purpose {
        "avatar" => IMAGE_EXTENSIONS.contains(&extension.as_str()),
        "doc-image" => {
            IMAGE_EXTENSIONS.contains(&extension.as_str())
                || VIDEO_EXTENSIONS.contains(&extension.as_str())
        }
        _ => {
            IMAGE_EXTENSIONS.contains(&extension.as_str())
                || VIDEO_EXTENSIONS.contains(&extension.as_str())
                || FILE_EXTENSIONS.contains(&extension.as_str())
        }
    };
    if !allowed {
        return Err(validation::invalid(
            "file",
            "不支持的文件类型（图片 / 视频 / 文档 / 压缩包白名单）",
        ));
    }

    let doc_id = match doc_id.filter(|value| !value.trim().is_empty()) {
        Some(value) => {
            let id = ids::parse_id(value, "doc_id")?;
            let (document, _) = permissions::document_for_member(state.db(), id, user_id).await?;
            permissions::require_role(state.db(), document.space_id, user_id, SpaceRole::Editor)
                .await?;
            Some(id)
        }
        None => None,
    };

    let mime = mime_guess::from_path(&file.file_name)
        .first_or_octet_stream()
        .to_string();
    let key = format!("{}.{}", crate::crypto::random_hex(16), extension);
    let path = state.config.media_dir.join(&key);
    tokio::fs::create_dir_all(&state.config.media_dir).await?;
    tokio::fs::write(&path, &file.bytes).await?;

    let now = Utc::now().fixed_offset();
    let model = media::ActiveModel {
        key: Set(key.clone()),
        owner_id: Set(user_id),
        doc_id: Set(doc_id),
        purpose: Set(purpose.to_owned()),
        file_name: Set(file.file_name),
        size: Set(file.bytes.len() as i64),
        mime: Set(mime.clone()),
        created_at: Set(now),
    }
    .insert(state.db())
    .await?;

    Ok(MediaMeta {
        key: model.key.clone(),
        url: format!("/api/v1/media/{}", model.key),
        file_name: model.file_name,
        size: model.size,
        mime,
        created_at: crate::dto::format_time(&model.created_at),
    })
}

/// 读取媒体文件并校验空间权限。
pub async fn download(
    state: &AppState,
    key: &str,
    current_user: Option<i64>,
) -> AppResult<(String, Vec<u8>)> {
    let model = media::Entity::find_by_id(key.to_owned())
        .one(state.db())
        .await?
        .ok_or_else(|| AppError::NotFound("媒体文件不存在".to_owned()))?;

    if let Some(doc_id) = model.doc_id {
        let user_id = current_user
            .ok_or_else(|| AppError::Unauthorized("请先登录后访问该文件".to_owned()))?;
        let document = documents::document_by_id(state, doc_id).await?;
        permissions::require_member(state.db(), document.space_id, user_id).await?;
    }

    let path = state.config.media_dir.join(&model.key);
    let bytes = tokio::fs::read(&path)
        .await
        .map_err(|_| AppError::NotFound("媒体文件不存在".to_owned()))?;
    Ok((model.mime, bytes))
}
