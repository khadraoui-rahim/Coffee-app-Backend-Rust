//! Cloudinary signed image upload endpoints (admin-only).

use axum::{extract::Multipart, http::StatusCode, Json};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use reqwest::multipart::{Form, Part};
use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};
use utoipa::ToSchema;

use crate::error::ApiError;

const MAX_IMAGE_BYTES: usize = 10 * 1024 * 1024; // 10 MB
const CLOUDINARY_FOLDER: &str = "coffee-app";

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct UploadImageResponse {
    pub url: String,
    pub public_id: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct Base64UploadRequest {
    pub filename: String,
    pub content_type: String,
    pub data_base64: String,
}

#[derive(Debug, Deserialize)]
struct CloudinaryUploadResult {
    secure_url: String,
    public_id: String,
}

struct CloudinaryConfig {
    cloud_name: String,
    api_key: String,
    api_secret: String,
}

fn load_cloudinary_config() -> Result<CloudinaryConfig, ApiError> {
    let cloud_name = std::env::var("CLOUDINARY_CLOUD_NAME")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| ApiError::InternalError("CLOUDINARY_CLOUD_NAME not configured".into()))?;
    let api_key = std::env::var("CLOUDINARY_API_KEY")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| ApiError::InternalError("CLOUDINARY_API_KEY not configured".into()))?;
    let api_secret = std::env::var("CLOUDINARY_API_SECRET")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| ApiError::InternalError("CLOUDINARY_API_SECRET not configured".into()))?;
    Ok(CloudinaryConfig {
        cloud_name,
        api_key,
        api_secret,
    })
}

fn sign_cloudinary(folder: &str, timestamp: i64, api_secret: &str) -> String {
    let to_sign = format!("folder={folder}&timestamp={timestamp}{api_secret}");
    let mut hasher = Sha1::new();
    hasher.update(to_sign.as_bytes());
    let digest = hasher.finalize();
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

fn is_allowed_mime(mime: &str) -> bool {
    matches!(
        mime.to_ascii_lowercase().as_str(),
        "image/png" | "image/jpeg" | "image/jpg" | "image/webp" | "image/gif"
    )
}

fn validate_image_payload(bytes: &[u8], content_type: &str) -> Result<(), ApiError> {
    if bytes.is_empty() {
        return Err(ApiError::BadRequest("Image file is empty".into()));
    }
    if bytes.len() > MAX_IMAGE_BYTES {
        return Err(ApiError::PayloadTooLarge(
            "Image exceeds 10 MB limit".into(),
        ));
    }
    if !is_allowed_mime(content_type) {
        return Err(ApiError::UnsupportedMediaType(format!(
            "Unsupported image type: {content_type}"
        )));
    }
    Ok(())
}

async fn upload_bytes_to_cloudinary(
    bytes: Vec<u8>,
    filename: String,
    content_type: String,
) -> Result<UploadImageResponse, ApiError> {
    validate_image_payload(&bytes, &content_type)?;

    let cfg = load_cloudinary_config()?;
    let timestamp = chrono::Utc::now().timestamp();
    let signature = sign_cloudinary(CLOUDINARY_FOLDER, timestamp, &cfg.api_secret);

    let file_part = Part::bytes(bytes)
        .file_name(filename)
        .mime_str(&content_type)
        .map_err(|e| ApiError::InternalError(format!("Invalid MIME type: {e}")))?;

    let form = Form::new()
        .part("file", file_part)
        .text("api_key", cfg.api_key)
        .text("folder", CLOUDINARY_FOLDER.to_string())
        .text("timestamp", timestamp.to_string())
        .text("signature", signature);

    let url = format!(
        "https://api.cloudinary.com/v1_1/{}/image/upload",
        cfg.cloud_name
    );

    let client = reqwest::Client::new();
    let resp = client
        .post(&url)
        .multipart(form)
        .send()
        .await
        .map_err(|e| ApiError::InternalError(format!("Cloudinary request failed: {e}")))?;

    let status = resp.status();
    if !status.is_success() {
        let body = resp.text().await.unwrap_or_default();
        tracing::error!("Cloudinary upload error ({}): {}", status, body);
        return Err(ApiError::InternalError(format!(
            "Cloudinary upload failed (HTTP {})",
            status.as_u16()
        )));
    }

    let result: CloudinaryUploadResult = resp
        .json()
        .await
        .map_err(|e| ApiError::InternalError(format!("Invalid Cloudinary response: {e}")))?;

    Ok(UploadImageResponse {
        url: result.secure_url,
        public_id: result.public_id,
    })
}

/// Upload an image via multipart/form-data (`file` field) to Cloudinary (admin only).
/// POST /api/uploads/image
#[utoipa::path(
    post,
    path = "/api/uploads/image",
    responses(
        (status = 200, description = "Image uploaded to Cloudinary", body = UploadImageResponse),
        (status = 401, description = "Unauthorized"),
        (status = 403, description = "Admin required"),
        (status = 500, description = "Upload failed")
    ),
    tag = "uploads",
    security(("bearer_auth" = []))
)]
pub async fn upload_image_multipart_handler(
    mut multipart: Multipart,
) -> Result<(StatusCode, Json<UploadImageResponse>), ApiError> {
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| ApiError::InternalError(format!("Invalid multipart payload: {e}")))?
    {
        if field.name() == Some("file") {
            let filename = field
                .file_name()
                .map(|s| s.to_string())
                .unwrap_or_else(|| "coffee.png".to_string());
            let content_type = field
                .content_type()
                .map(|s| s.to_string())
                .unwrap_or_else(|| "image/png".to_string());
            let bytes = field
                .bytes()
                .await
                .map_err(|e| ApiError::InternalError(format!("Failed reading upload: {e}")))?
                .to_vec();

            let res = upload_bytes_to_cloudinary(bytes, filename, content_type).await?;
            return Ok((StatusCode::OK, Json(res)));
        }
    }

    Err(ApiError::BadRequest(
        "Missing multipart field 'file'".into(),
    ))
}

/// Upload an image via base64 JSON payload to Cloudinary (admin only).
/// POST /api/uploads/image/base64
#[utoipa::path(
    post,
    path = "/api/uploads/image/base64",
    request_body = Base64UploadRequest,
    responses(
        (status = 200, description = "Image uploaded to Cloudinary", body = UploadImageResponse),
        (status = 401, description = "Unauthorized"),
        (status = 403, description = "Admin required"),
        (status = 500, description = "Upload failed")
    ),
    tag = "uploads",
    security(("bearer_auth" = []))
)]
pub async fn upload_image_base64_handler(
    Json(req): Json<Base64UploadRequest>,
) -> Result<(StatusCode, Json<UploadImageResponse>), ApiError> {
    let bytes = STANDARD
        .decode(req.data_base64.trim())
        .map_err(|e| ApiError::BadRequest(format!("Invalid base64 image: {e}")))?;
    let res = upload_bytes_to_cloudinary(bytes, req.filename, req.content_type).await?;
    Ok((StatusCode::OK, Json(res)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::StatusCode;

    #[test]
    fn test_sign_cloudinary_is_deterministic_hex() {
        let sig1 = sign_cloudinary("coffee-app", 1700000000, "secret123");
        let sig2 = sign_cloudinary("coffee-app", 1700000000, "secret123");
        let sig3 = sign_cloudinary("coffee-app", 1700000001, "secret123");
        assert_eq!(sig1, sig2);
        assert_ne!(sig1, sig3);
        assert_eq!(sig1.len(), 40);
        assert!(sig1.chars().all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn test_allowed_mime_types() {
        assert!(is_allowed_mime("image/png"));
        assert!(is_allowed_mime("IMAGE/JPEG"));
        assert!(is_allowed_mime("image/jpg"));
        assert!(is_allowed_mime("image/webp"));
        assert!(is_allowed_mime("image/gif"));
        assert!(!is_allowed_mime("image/svg+xml"));
        assert!(!is_allowed_mime("application/pdf"));
        assert!(!is_allowed_mime("text/plain"));
    }

    #[test]
    fn test_validate_image_payload_status_codes() {
        let empty = validate_image_payload(&[], "image/png").unwrap_err();
        assert_eq!(empty.status_code(), StatusCode::BAD_REQUEST);

        let bad_mime = validate_image_payload(&[1, 2, 3], "application/json").unwrap_err();
        assert_eq!(bad_mime.status_code(), StatusCode::UNSUPPORTED_MEDIA_TYPE);

        let oversized = vec![0u8; MAX_IMAGE_BYTES + 1];
        let too_big = validate_image_payload(&oversized, "image/png").unwrap_err();
        assert_eq!(too_big.status_code(), StatusCode::PAYLOAD_TOO_LARGE);

        assert!(validate_image_payload(&[1, 2, 3], "image/webp").is_ok());
    }
}
