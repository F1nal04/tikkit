//! Screenshot uploads, previews, and downloads. See docs/screenshots.md.
//!
//! Uploads are untrusted: the magic bytes pick PNG/JPEG/WebP, the declared type
//! and file extension must agree, and the image is fully decoded under pixel
//! limits and re-encoded, so only clean raster bytes (plus the colour profile)
//! are stored. Pending uploads belong to their uploader; [`attach`] binds them to
//! a ticket, after which every read follows [`authz::ticket_view`].
use std::{
    collections::HashSet,
    io::{self, Cursor, Write},
    path::{Path as FsPath, PathBuf},
    time::{Duration, SystemTime},
};

use axum::{
    body::{Body, Bytes},
    extract::{FromRequest, Request, State},
    http::{
        HeaderMap, HeaderName, HeaderValue, StatusCode,
        header::{
            CACHE_CONTROL, CONTENT_DISPOSITION, CONTENT_LENGTH, CONTENT_SECURITY_POLICY,
            CONTENT_TYPE, X_CONTENT_TYPE_OPTIONS,
        },
    },
    response::{IntoResponse, Response},
};
use image::{
    DynamicImage, ImageDecoder, ImageEncoder, ImageFormat, ImageResult, Limits,
    codecs::{
        jpeg::{JpegDecoder, JpegEncoder},
        png::PngDecoder,
        webp::{WebPDecoder, WebPEncoder},
    },
    metadata::Orientation,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;
use tokio::sync::{Semaphore, SemaphorePermit};
use tokio_util::io::ReaderStream;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use crate::{
    AppState,
    api::{ApiError, FieldErrors, Json, Path, Query},
    auth::{CurrentUser, audit, ident},
    authz::{self, Actor, TicketScope},
};

/// Largest accepted upload body.
pub const MAX_BYTES: usize = 10 * 1024 * 1024;
/// Largest stored file. Re-encoding can grow an upload (fast PNG compression,
/// lossless WebP from a lossy one, JPEG at quality 90), so the result has its
/// own cap: encoding stops once it is passed and the upload is rejected.
pub const MAX_STORED_BYTES: usize = 32 * 1024 * 1024;
/// Largest decoded image (width × height), against decompression bombs.
pub const MAX_PIXELS: u64 = 40_000_000;
/// Longest accepted side in pixels.
pub const MAX_SIDE: u32 = 16_384;
/// Screenshots per submitted intake (and, later, per message).
pub const MAX_PER_TICKET: usize = 10;
/// Unattached uploads per account, including those referenced by drafts.
pub const MAX_PENDING: i64 = 50;
/// Unattached uploads not referenced by a draft are deleted after this long.
pub const ORPHAN_TTL: Duration = Duration::from_secs(24 * 3600);

// Bound buffered uploads and decoding together; wait fairly before reading bodies.
static DECODING: Semaphore = Semaphore::const_new(2);

/// Acquire capacity before buffering a request body. The decoder keeps the
/// permit even if its HTTP request is cancelled (spawn_blocking cannot abort).
pub struct UploadBody {
    bytes: Bytes,
    permit: SemaphorePermit<'static>,
}

impl FromRequest<AppState> for UploadBody {
    type Rejection = ApiError;

    async fn from_request(request: Request, state: &AppState) -> Result<Self, ApiError> {
        let permit = DECODING.acquire().await.map_err(|_| ApiError::Internal)?;
        let bytes =
            tokio::time::timeout(Duration::from_secs(30), Bytes::from_request(request, state))
                .await
                .map_err(|_| ApiError::BadRequest)?
                .map_err(|error| {
                    if error.status() == StatusCode::PAYLOAD_TOO_LARGE {
                        ApiError::PayloadTooLarge
                    } else {
                        ApiError::BadRequest
                    }
                })?;
        Ok(Self { bytes, permit })
    }
}

impl UploadBody {
    async fn normalize(
        self,
        kind: Kind,
    ) -> Result<(Normalized, SemaphorePermit<'static>), ApiError> {
        blocking(move || {
            let permit = self.permit;
            normalize(&self.bytes, kind).map(|image| (image, permit))
        })
        .await?
        .map_err(|code| field("file", code))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Png,
    Jpeg,
    WebP,
}

impl Kind {
    fn detect(bytes: &[u8]) -> Option<Self> {
        match image::guess_format(bytes).ok()? {
            ImageFormat::Png => Some(Self::Png),
            ImageFormat::Jpeg => Some(Self::Jpeg),
            ImageFormat::WebP => Some(Self::WebP),
            _ => None,
        }
    }

    fn from_mime(mime: &str) -> Option<Self> {
        match mime.split(';').next()?.trim().to_ascii_lowercase().as_str() {
            "image/png" => Some(Self::Png),
            "image/jpeg" => Some(Self::Jpeg),
            "image/webp" => Some(Self::WebP),
            _ => None,
        }
    }

    fn mime(self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Jpeg => "image/jpeg",
            Self::WebP => "image/webp",
        }
    }

    fn extensions(self) -> &'static [&'static str] {
        match self {
            Self::Png => &["png"],
            Self::Jpeg => &["jpg", "jpeg", "jpe", "jfif"],
            Self::WebP => &["webp"],
        }
    }
}

/// Metadata of a validated screenshot. The bytes are only served by the
/// preview/download endpoints.
#[derive(Debug, Serialize, ToSchema, sqlx::FromRow)]
pub struct Screenshot {
    pub id: Uuid,
    /// Normalized server-side; the extension matches `content_type`.
    pub filename: String,
    /// `image/png`, `image/jpeg`, or `image/webp`, from the decoded content.
    pub content_type: String,
    /// Size of the stored, re-encoded file.
    pub byte_size: i32,
    pub width: i32,
    pub height: i32,
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String, format = DateTime)]
    pub created_at: OffsetDateTime,
}

const COLUMNS: &str =
    "s.id, s.filename, s.content_type, s.byte_size, s.width, s.height, s.created_at";

#[derive(Deserialize, IntoParams)]
#[serde(deny_unknown_fields)]
#[into_params(parameter_in = Query)]
pub struct UploadParams {
    /// Original file name; only a safe base name is kept. Its extension, if
    /// any, must match the image format.
    pub filename: Option<String>,
}

fn field(name: &str, code: &'static str) -> ApiError {
    ApiError::Validation(FieldErrors::from([(name.into(), vec![code])]))
}

fn invalid_ids() -> ApiError {
    field("screenshot_ids", "invalid")
}

struct Normalized {
    bytes: Vec<u8>,
    width: u32,
    height: u32,
}

/// Fully decode untrusted bytes of `kind` and re-encode them in the same format,
/// dropping everything but pixels and the colour profile. Error = field code.
fn normalize(bytes: &[u8], kind: Kind) -> Result<Normalized, &'static str> {
    normalize_within(bytes, kind, MAX_STORED_BYTES)
}

/// [`normalize`] with the stored-size cap as a parameter (tests use a small one).
fn normalize_within(bytes: &[u8], kind: Kind, cap: usize) -> Result<Normalized, &'static str> {
    let corrupt = |_| "corrupt";
    let reader = Cursor::new(bytes);
    let mut decoder: Box<dyn ImageDecoder + '_> = match kind {
        Kind::Png => {
            // set_limits() does not update the PNG reader's internal limits.
            // Bound metadata inflation during construction, before pixel decoding.
            let mut limits = Limits::default();
            limits.max_image_width = Some(MAX_SIDE);
            limits.max_image_height = Some(MAX_SIDE);
            limits.max_alloc = Some(16 << 20);
            let decoder = PngDecoder::with_limits(reader, limits).map_err(|error| {
                if matches!(error, image::ImageError::Limits(_)) {
                    "dimensions_too_large"
                } else {
                    "corrupt"
                }
            })?;
            if decoder.is_apng().map_err(corrupt)? {
                return Err("animated");
            }
            Box::new(decoder)
        }
        Kind::Jpeg => Box::new(JpegDecoder::new(reader).map_err(corrupt)?),
        Kind::WebP => {
            validate_webp_chunks(bytes)?;
            let decoder = WebPDecoder::new(reader).map_err(corrupt)?;
            if decoder.has_animation() {
                return Err("animated");
            }
            Box::new(decoder)
        }
    };
    // Header dimensions are checked before any pixel buffer is allocated.
    let (width, height) = decoder.dimensions();
    if width > MAX_SIDE || height > MAX_SIDE || u64::from(width) * u64::from(height) > MAX_PIXELS {
        return Err("dimensions_too_large");
    }
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    limits.max_alloc = Some(MAX_PIXELS * 8 + (64 << 20));
    decoder
        .set_limits(limits)
        .map_err(|_| "dimensions_too_large")?;
    let icc = decoder.icc_profile().ok().flatten();
    let orientation = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let mut image = DynamicImage::from_decoder(decoder).map_err(corrupt)?;
    image.apply_orientation(orientation);
    let (width, height) = (image.width(), image.height());
    let image = match kind {
        Kind::Png => image,
        Kind::Jpeg => DynamicImage::ImageRgb8(image.into_rgb8()),
        Kind::WebP if image.color().has_alpha() => DynamicImage::ImageRgba8(image.into_rgba8()),
        Kind::WebP => DynamicImage::ImageRgb8(image.into_rgb8()),
    };
    // PNG is first written with fast compression, as most screenshots fit that
    // way. Fast compression barely shrinks some images that ordinary deflate
    // shrinks a lot, so only a result over the cap is encoded a second time.
    let attempts: &[png::DeflateCompression] = match kind {
        Kind::Png => &[PNG_FAST, PNG_RETRY],
        Kind::Jpeg | Kind::WebP => &[PNG_FAST],
    };
    for &compression in attempts {
        let mut out = Capped::new(cap);
        let written = match kind {
            Kind::Png => encode_png(&mut out, icc.as_deref(), &image, compression).is_ok(),
            Kind::Jpeg => encode(
                JpegEncoder::new_with_quality(&mut out, 90),
                icc.clone(),
                &image,
            )
            .is_ok(),
            // Builds the whole frame in memory before writing it, so the cap
            // rejects an oversized result but does not stop the encoder early.
            Kind::WebP => encode(WebPEncoder::new_lossless(&mut out), icc.clone(), &image).is_ok(),
        };
        if written {
            return Ok(Normalized {
                bytes: out.bytes,
                width,
                height,
            });
        }
        if !out.over {
            return Err("corrupt");
        }
    }
    Err("stored_too_large")
}

const PNG_FAST: png::DeflateCompression = png::DeflateCompression::FdeflateUltraFast;
/// Ordinary deflate for a PNG that fast compression left over the cap. Level 4
/// was measured about three times faster than level 6 on slow inputs for
/// results about a tenth larger.
const PNG_RETRY: png::DeflateCompression = png::DeflateCompression::Level(4);

/// Writes `image` as PNG row by row through the stream writer, so compressed
/// data reaches `out` (and its cap) while encoding instead of being collected
/// in memory first, as `image`'s own PNG encoder does.
fn encode_png(
    out: &mut Capped,
    icc: Option<&[u8]>,
    image: &DynamicImage,
    compression: png::DeflateCompression,
) -> io::Result<()> {
    use image::ColorType as C;
    use png::{BitDepth, ColorType};
    let (color, depth) = match image.color() {
        C::L8 => (ColorType::Grayscale, BitDepth::Eight),
        C::La8 => (ColorType::GrayscaleAlpha, BitDepth::Eight),
        C::Rgb8 => (ColorType::Rgb, BitDepth::Eight),
        C::Rgba8 => (ColorType::Rgba, BitDepth::Eight),
        C::L16 => (ColorType::Grayscale, BitDepth::Sixteen),
        C::La16 => (ColorType::GrayscaleAlpha, BitDepth::Sixteen),
        C::Rgb16 => (ColorType::Rgb, BitDepth::Sixteen),
        C::Rgba16 => (ColorType::Rgba, BitDepth::Sixteen),
        // The PNG decoder yields none of the other layouts.
        _ => return Err(io::Error::other("unsupported pixel layout")),
    };
    let mut info = png::Info::with_size(image.width(), image.height());
    info.icc_profile = icc.map(Into::into);
    let mut encoder = png::Encoder::with_info(out, info)?;
    encoder.set_color(color);
    encoder.set_depth(depth);
    encoder.set_filter(png::Filter::Adaptive);
    encoder.set_deflate_compression(compression);
    let mut writer = encoder.write_header()?;
    let mut stream = writer.stream_writer_with_size(64 * 1024)?;
    let pixels = image.as_bytes();
    if depth == BitDepth::Sixteen {
        // Samples are native-endian in memory and big-endian in the file.
        let row_len = pixels.len() / image.height() as usize;
        let mut row = Vec::with_capacity(row_len);
        for native in pixels.chunks_exact(row_len) {
            row.clear();
            let samples = native.as_chunks::<2>().0;
            row.extend(
                samples
                    .iter()
                    .flat_map(|s| u16::from_ne_bytes(*s).to_be_bytes()),
            );
            stream.write_all(&row)?;
        }
    } else {
        stream.write_all(pixels)?;
    }
    stream.finish()?;
    Ok(writer.finish()?)
}

/// Collects encoder output up to `cap` bytes and fails the write that would
/// pass it, so an oversized result is never built in memory first.
struct Capped {
    bytes: Vec<u8>,
    cap: usize,
    over: bool,
}

impl Capped {
    fn new(cap: usize) -> Self {
        Self {
            bytes: Vec::new(),
            cap,
            over: false,
        }
    }
}

impl Write for Capped {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.over || buf.len() > self.cap - self.bytes.len() {
            self.over = true;
            return Err(io::Error::other("stored size cap"));
        }
        self.bytes.extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

// The WebP decoder allocates metadata using the declared chunk length before
// reading it, and its image::Limits do not constrain those allocations.
fn validate_webp_chunks(bytes: &[u8]) -> Result<(), &'static str> {
    let size = bytes.get(4..8).ok_or("corrupt")?;
    let end = u64::from(u32::from_le_bytes(size.try_into().unwrap())) + 8;
    if end < 12 || end > bytes.len() as u64 {
        return Err("corrupt");
    }
    let mut offset = 12u64;
    while offset < end {
        if end - offset < 8 {
            return Err("corrupt");
        }
        let size = &bytes[offset as usize + 4..offset as usize + 8];
        let size = u64::from(u32::from_le_bytes(size.try_into().unwrap()));
        offset += 8 + size + size % 2;
        if offset > end {
            return Err("corrupt");
        }
    }
    Ok(())
}

fn encode(
    mut encoder: impl ImageEncoder,
    icc: Option<Vec<u8>>,
    image: &DynamicImage,
) -> ImageResult<()> {
    if let Some(icc) = icc {
        // Encoders without ICC support drop it; the pixels are unaffected.
        let _ = encoder.set_icc_profile(icc);
    }
    image.write_with_encoder(encoder)
}

/// Safe base name with the canonical extension of `kind`. A present extension
/// (1-5 ASCII alphanumerics with a letter) must belong to `kind`.
fn normalize_filename(raw: Option<&str>, kind: Kind) -> Result<String, &'static str> {
    let base = raw
        .unwrap_or_default()
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or_default();
    let stem = match base.rsplit_once('.') {
        Some((stem, ext))
            if (1..=5).contains(&ext.len())
                && ext.bytes().all(|b| b.is_ascii_alphanumeric())
                && ext.bytes().any(|b| b.is_ascii_alphabetic()) =>
        {
            if !kind
                .extensions()
                .contains(&ext.to_ascii_lowercase().as_str())
            {
                return Err("type_mismatch");
            }
            stem
        }
        _ => base,
    };
    let clean: String = stem
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.' | '(' | ')') {
                c
            } else {
                '_'
            }
        })
        .take(100)
        .collect();
    let clean = clean.trim_matches([' ', '.']);
    let clean = if clean.is_empty() {
        "screenshot"
    } else {
        clean
    };
    Ok(format!("{clean}.{}", kind.extensions()[0]))
}

pub(crate) fn file_path(dir: &FsPath, id: Uuid) -> PathBuf {
    dir.join(id.to_string())
}

/// Durable write: temp file, fsync, atomic rename. Never leaves a partial `<id>`.
fn write_file(dir: &FsPath, id: Uuid, bytes: &[u8]) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let tmp = dir.join(format!("{id}.tmp"));
    let written = std::fs::File::create_new(&tmp)
        .and_then(|mut f| f.write_all(bytes).and_then(|()| f.sync_all()))
        .and_then(|()| std::fs::rename(&tmp, file_path(dir, id)))
        .and_then(|()| std::fs::File::open(dir)?.sync_all());
    if written.is_err() {
        let _ = std::fs::remove_file(&tmp);
        let _ = std::fs::remove_file(file_path(dir, id));
    }
    written
}

async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> T + Send + 'static,
) -> Result<T, ApiError> {
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|_| ApiError::Internal)
}

/// Upload one screenshot as the raw request body (`Content-Type: image/png`,
/// `image/jpeg`, or `image/webp`). It stays private to the uploader until
/// attached by submission; unreferenced uploads expire after 24 hours.
#[utoipa::path(post, path = "/api/screenshots", tag = "screenshots", params(UploadParams),
    request_body(description = "Raw image bytes, at most 10 MiB", content(("image/png"), ("image/jpeg"), ("image/webp"))),
    responses(
        (status = 201, body = Screenshot),
        (status = 401, description = "`unauthorized`", body = crate::api::ErrorEnvelope),
        (status = 413, description = "`payload_too_large` (over 10 MiB)", body = crate::api::ErrorEnvelope),
        (status = 422, description = "`validation_failed`: `file` is `required`, `unsupported_type`, `type_mismatch`, `corrupt`, `animated`, `dimensions_too_large`, `stored_too_large`, or `too_many`; `filename` is `type_mismatch`", body = crate::api::ErrorEnvelope),
        (status = 400, description = "`bad_request` (incomplete upload or body read exceeded 30 seconds)", body = crate::api::ErrorEnvelope),
        (status = 500, description = "`internal` (storage or database failure; a commit acknowledgement may be lost)", body = crate::api::ErrorEnvelope),
    ))]
pub async fn upload(
    State(state): State<AppState>,
    user: CurrentUser,
    Query(params): Query<UploadParams>,
    headers: HeaderMap,
    body: UploadBody,
) -> Result<(StatusCode, Json<Screenshot>), ApiError> {
    let declared = headers
        .get(CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .and_then(Kind::from_mime)
        .ok_or_else(|| field("file", "unsupported_type"))?;
    if body.bytes.is_empty() {
        return Err(field("file", "required"));
    }
    let kind = Kind::detect(&body.bytes).ok_or_else(|| field("file", "unsupported_type"))?;
    if kind != declared {
        return Err(field("file", "type_mismatch"));
    }
    let filename =
        normalize_filename(params.filename.as_deref(), kind).map_err(|c| field("filename", c))?;
    let mut tx = state.pool.begin().await?;
    crate::auth::lock_active_account(&mut tx, user.account_id()).await?;
    // Share the quota across API processes, not just the decoding semaphore.
    sqlx::query("SELECT pg_advisory_xact_lock(hashtext('screenshot_upload'), hashtext($1))")
        .bind(user.account_id().to_string())
        .execute(&mut *tx)
        .await?;
    let pending: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM screenshots WHERE uploader_account_id = $1 AND ticket_id IS NULL",
    )
    .bind(user.account_id())
    .fetch_one(&mut *tx)
    .await?;
    if pending >= MAX_PENDING {
        return Err(field("file", "too_many"));
    }
    let (image, permit) = body.normalize(kind).await?;

    let id = Uuid::new_v4();
    let dir = state.screenshot_dir.clone();
    let bytes = image.bytes;
    // At most `MAX_STORED_BYTES`, so it always fits.
    let byte_size = i32::try_from(bytes.len()).map_err(|_| ApiError::Internal)?;
    let (written, _permit) = blocking(move || (write_file(&dir, id, &bytes), permit)).await?;
    if let Err(error) = written {
        tracing::error!(kind = ?error.kind(), "screenshot storage write failed");
        return Err(ApiError::Internal);
    }
    let screenshot: Screenshot = sqlx::query_as(&format!(
        "INSERT INTO screenshots AS s (id, uploader_account_id, filename, content_type, byte_size, width, height)
         VALUES ($1, $2, $3, $4, $5, $6, $7) RETURNING {COLUMNS}"))
        .bind(id).bind(user.account_id()).bind(&filename).bind(kind.mime()).bind(byte_size)
        .bind(image.width as i32).bind(image.height as i32).fetch_one(&mut *tx).await?;
    audit(
        &mut *tx,
        "screenshot_uploaded",
        Some(user.account_id()),
        Some(user.account_id()),
        json!({"screenshot_id": id, "content_type": kind.mime(), "byte_size": byte_size}),
    )
    .await?;
    // A commit error can mean a lost acknowledgement after a successful commit.
    // Leave the file for cleanup, which checks committed records after the TTL.
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(screenshot)))
}

#[derive(sqlx::FromRow)]
struct AccessRow {
    #[sqlx(flatten)]
    screenshot: Screenshot,
    uploader_account_id: Uuid,
    ticket_id: Option<Uuid>,
    requester_account_id: Option<Uuid>,
    team_id: Option<Uuid>,
    assignee_account_id: Option<Uuid>,
    status: Option<String>,
    message_kind: Option<String>,
}

/// The screenshot if the caller may read it now: a pending upload only by its
/// uploader; an attached one under the ticket's current visibility (team
/// isolation, AI-solved records for the requester and Admins only). Authorship
/// grants nothing once attached. Otherwise `404`, same as a missing ID.
async fn readable(pool: &PgPool, user: &CurrentUser, id: Uuid) -> Result<Screenshot, ApiError> {
    // Scope and current membership must agree, even across a concurrent transfer.
    let mut tx = pool.begin().await?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY")
        .execute(&mut *tx)
        .await?;
    let row: AccessRow = sqlx::query_as(&format!(
        "SELECT {COLUMNS}, s.uploader_account_id, s.ticket_id, t.requester_account_id, t.team_id,
                t.assignee_account_id, t.status::text AS status, m.kind AS message_kind
         FROM screenshots s LEFT JOIN tickets t ON t.id = s.ticket_id
         LEFT JOIN ticket_messages m ON m.id = s.message_id WHERE s.id = $1"
    ))
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(ApiError::NotFound)?;
    let allowed = match (row.ticket_id, row.requester_account_id, row.status) {
        (None, ..) => row.uploader_account_id == user.account_id(),
        (Some(_), Some(requester_account_id), Some(status)) => {
            let actor = Actor::load(&mut *tx, user).await?;
            let scope = TicketScope {
                requester_account_id,
                team_id: row.team_id,
                assignee_account_id: row.assignee_account_id,
                status: ident(status)?,
            };
            if row.message_kind.as_deref() == Some("internal_note") {
                crate::messages::can_read_notes(&actor, &scope)
            } else {
                authz::ticket_view(&actor, &scope).is_some()
            }
        }
        _ => false,
    };
    if allowed {
        Ok(row.screenshot)
    } else {
        Err(ApiError::NotFound)
    }
}

/// Metadata of a screenshot the caller may currently read.
#[utoipa::path(get, path = "/api/screenshots/{id}", tag = "screenshots", params(("id" = Uuid, Path)),
    responses((status = 200, body = Screenshot),
        (status = 401, description = "`unauthorized`", body = crate::api::ErrorEnvelope),
        (status = 404, description = "`not_found` (missing or not visible)", body = crate::api::ErrorEnvelope)))]
pub async fn metadata(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<Uuid>,
) -> Result<Response, ApiError> {
    Ok((
        [(CACHE_CONTROL, "private, no-store")],
        Json(readable(&state.pool, &user, id).await?),
    )
        .into_response())
}

/// Inline image for `<img>` previews. Access is rechecked on every request and
/// never cached, so revoked access applies to old URLs immediately.
#[utoipa::path(get, path = "/api/screenshots/{id}/preview", tag = "screenshots", params(("id" = Uuid, Path)),
    responses((status = 200, description = "Validated image bytes", content(("image/png"), ("image/jpeg"), ("image/webp"))),
        (status = 401, description = "`unauthorized`", body = crate::api::ErrorEnvelope),
        (status = 404, description = "`not_found` (missing or not visible)", body = crate::api::ErrorEnvelope)))]
pub async fn preview(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<Uuid>,
) -> Result<Response, ApiError> {
    serve(&state, &user, id, "inline").await
}

/// The same bytes as an attachment download.
#[utoipa::path(get, path = "/api/screenshots/{id}/download", tag = "screenshots", params(("id" = Uuid, Path)),
    responses((status = 200, description = "Validated image bytes (`Content-Disposition: attachment`)", content(("image/png"), ("image/jpeg"), ("image/webp"))),
        (status = 401, description = "`unauthorized`", body = crate::api::ErrorEnvelope),
        (status = 404, description = "`not_found` (missing or not visible)", body = crate::api::ErrorEnvelope)))]
pub async fn download(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<Uuid>,
) -> Result<Response, ApiError> {
    serve(&state, &user, id, "attachment").await
}

async fn serve(
    state: &AppState,
    user: &CurrentUser,
    id: Uuid,
    disposition: &str,
) -> Result<Response, ApiError> {
    let screenshot = readable(&state.pool, user, id).await?;
    // Streamed in small chunks: a request never holds the whole file in memory,
    // whatever its size (files stored before `MAX_STORED_BYTES` can exceed it).
    let unreadable = |error: io::Error| {
        tracing::error!(kind = ?error.kind(), screenshot_id = %id, "screenshot file unreadable");
        ApiError::Internal
    };
    let file = tokio::fs::File::open(file_path(&state.screenshot_dir, id))
        .await
        .map_err(unreadable)?;
    let length = file.metadata().await.map_err(unreadable)?.len();
    let body = Body::from_stream(ReaderStream::with_capacity(file, 64 * 1024));
    let name = &screenshot.filename;
    let ascii: String = name
        .chars()
        .map(|c| if c.is_ascii() { c } else { '_' })
        .collect();
    let disposition = format!(
        "{disposition}; filename=\"{ascii}\"; filename*=UTF-8''{}",
        percent_encode(name)
    );
    let header = |v: &str| HeaderValue::from_str(v).map_err(|_| ApiError::Internal);
    Ok((
        [
            (CONTENT_TYPE, header(&screenshot.content_type)?),
            (CONTENT_LENGTH, HeaderValue::from(length)),
            (CONTENT_DISPOSITION, header(&disposition)?),
            (X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff")),
            (
                CONTENT_SECURITY_POLICY,
                HeaderValue::from_static("default-src 'none'; frame-ancestors 'none'; sandbox"),
            ),
            (CACHE_CONTROL, HeaderValue::from_static("private, no-store")),
            (
                HeaderName::from_static("cross-origin-resource-policy"),
                HeaderValue::from_static("same-origin"),
            ),
        ],
        body,
    )
        .into_response())
}

/// RFC 5987 `attr-char` encoding for `filename*`.
fn percent_encode(value: &str) -> String {
    value
        .bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"!#$&+-.^_`|~".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

/// Delete an own pending upload immediately. Attached screenshots are frozen
/// (`409`); so are uploads still referenced by an editable draft: save the draft
/// without it first (or just save it; unreferenced uploads expire on their own).
#[utoipa::path(delete, path = "/api/screenshots/{id}", tag = "screenshots", params(("id" = Uuid, Path)),
    responses((status = 204, description = "Deleted"),
        (status = 401, description = "`unauthorized`", body = crate::api::ErrorEnvelope),
        (status = 404, description = "`not_found` (missing or another account's upload)", body = crate::api::ErrorEnvelope),
        (status = 409, description = "`conflict` (attached to a ticket or referenced by a draft)", body = crate::api::ErrorEnvelope)))]
pub async fn delete(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    let mut tx = state.pool.begin().await?;
    let attached: Option<bool> = sqlx::query_scalar(
        "SELECT ticket_id IS NOT NULL FROM screenshots WHERE id = $1 AND uploader_account_id = $2 FOR UPDATE",
    )
    .bind(id)
    .bind(user.account_id())
    .fetch_optional(&mut *tx)
    .await?;
    match attached {
        None => return Err(ApiError::NotFound),
        Some(true) => return Err(ApiError::Conflict),
        Some(false) => {}
    }
    let referenced: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM ticket_drafts WHERE requester_account_id = $2
                        AND intake->'screenshot_ids' ? $1::text)",
    )
    .bind(id)
    .bind(user.account_id())
    .fetch_one(&mut *tx)
    .await?;
    if referenced {
        return Err(ApiError::Conflict);
    }
    sqlx::query("DELETE FROM screenshots WHERE id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    audit(
        &mut *tx,
        "screenshot_deleted",
        Some(user.account_id()),
        Some(user.account_id()),
        json!({"screenshot_id": id}),
    )
    .await?;
    tx.commit().await?;
    // A failed or deferred removal leaves a stray file for `cleanup`; the record is already gone.
    remove_files(&state.pool, &state.screenshot_dir, &[id]).await;
    Ok(StatusCode::NO_CONTENT)
}

fn distinct(ids: &[Uuid]) -> bool {
    ids.iter().collect::<HashSet<_>>().len() == ids.len()
}

/// Field errors for a screenshot ID list before touching the database.
pub fn check_ids(errors: &mut FieldErrors, ids: &[Uuid]) {
    if ids.len() > MAX_PER_TICKET {
        errors.insert("screenshot_ids".into(), vec!["too_many"]);
    } else if !distinct(ids) {
        errors.insert("screenshot_ids".into(), vec!["invalid"]);
    }
}

/// Draft save: every ID must be a pending upload of `uploader`. Refreshes their
/// expiry clock under a row lock, so a concurrent [`cleanup`] cannot remove them.
pub async fn keep_pending(
    db: &mut PgConnection,
    uploader: Uuid,
    ids: &[Uuid],
) -> Result<(), ApiError> {
    if ids.is_empty() {
        return Ok(());
    }
    let touched = sqlx::query(
        "UPDATE screenshots SET touched_at = now()
         WHERE id = ANY($1) AND uploader_account_id = $2 AND ticket_id IS NULL",
    )
    .bind(ids)
    .bind(uploader)
    .execute(db)
    .await?
    .rows_affected();
    if touched as usize == ids.len() && distinct(ids) {
        Ok(())
    } else {
        Err(invalid_ids())
    }
}

/// Bind pending uploads of `uploader` to `ticket_id`, once and for good, inside
/// the caller's transaction. Each ID must be an unattached upload of `uploader`
/// (a concurrent attach of the same ID loses): otherwise `422 screenshot_ids:
/// invalid`. Visibility from then on is the ticket's. The caller decides whether
/// the ticket accepts new content (status, lifecycle, message permissions).
pub async fn attach(
    db: &mut PgConnection,
    uploader: Uuid,
    ids: &[Uuid],
    ticket_id: Uuid,
) -> Result<(), ApiError> {
    attach_with_message(db, uploader, ids, ticket_id, None).await
}

/// Bind a message and its screenshots atomically, before the rows are frozen.
/// The caller has authorized and inserted the message in this transaction.
pub async fn attach_message(
    db: &mut PgConnection,
    uploader: Uuid,
    ids: &[Uuid],
    ticket_id: Uuid,
    message_id: Uuid,
) -> Result<(), ApiError> {
    attach_with_message(db, uploader, ids, ticket_id, Some(message_id)).await
}

async fn attach_with_message(
    db: &mut PgConnection,
    uploader: Uuid,
    ids: &[Uuid],
    ticket_id: Uuid,
    message_id: Option<Uuid>,
) -> Result<(), ApiError> {
    if ids.is_empty() {
        return Ok(());
    }
    if ids.len() > MAX_PER_TICKET || !distinct(ids) {
        return Err(invalid_ids());
    }
    let attached = sqlx::query(
        "UPDATE screenshots SET ticket_id = $3, message_id = $4, attached_at = now()
         WHERE id = ANY($1) AND uploader_account_id = $2 AND ticket_id IS NULL",
    )
    .bind(ids)
    .bind(uploader)
    .bind(ticket_id)
    .bind(message_id)
    .execute(db)
    .await?
    .rows_affected();
    if attached as usize == ids.len() {
        Ok(())
    } else {
        Err(invalid_ids())
    }
}

/// Reduces the frozen intake's screenshot IDs to those that still exist and
/// returns how many the retention policy has removed, so views neither link
/// to missing images nor hide that there were some.
pub(crate) async fn existing_intake(
    db: &mut PgConnection,
    ticket: Uuid,
    ids: &mut Vec<Uuid>,
) -> Result<i64, sqlx::Error> {
    if ids.is_empty() {
        return Ok(0);
    }
    let stored: HashSet<Uuid> =
        sqlx::query_scalar("SELECT id FROM screenshots WHERE ticket_id = $1 AND id = ANY($2)")
            .bind(ticket)
            .bind(&*ids)
            .fetch_all(db)
            .await?
            .into_iter()
            .collect();
    let before = ids.len();
    ids.retain(|id| stored.contains(id));
    Ok((before - ids.len()) as i64)
}

/// Runs `work`, which deletes files from the screenshot directory, unless a
/// backup holds the file lock: `pg_advisory_lock(screenshot_files_lock_key())`
/// in some session (docs/retention.md#backups). Every file deletion of the API
/// goes through here. It takes the lock in shared mode for the duration, so
/// deletions do not block each other and a backup that asks for the lock waits
/// until those in flight are done. `None`: deferred, nothing was deleted. The
/// rows are already gone by then, so the files are strays that [`cleanup`]
/// removes later. Database work never waits for this lock.
pub(crate) async fn deleting_files<T>(pool: &PgPool, work: impl Future<Output = T>) -> Option<T> {
    let mut tx = pool.begin().await.ok()?;
    let free: bool =
        sqlx::query_scalar("SELECT pg_try_advisory_xact_lock_shared(screenshot_files_lock_key())")
            .fetch_one(&mut *tx)
            .await
            .ok()?;
    if !free {
        return None;
    }
    let out = work.await;
    // Ends the transaction and with it the lock; so does dropping it.
    let _ = tx.commit().await;
    Some(out)
}

/// Deletes the files of screenshot rows that are already gone. Best effort:
/// returns whether it ran (see [`deleting_files`]); a file that stays behind
/// has no row and is removed by [`cleanup`].
pub async fn remove_files(pool: &PgPool, dir: &FsPath, ids: &[Uuid]) -> bool {
    if ids.is_empty() {
        return true;
    }
    let paths: Vec<PathBuf> = ids.iter().map(|id| file_path(dir, *id)).collect();
    let work = blocking(move || {
        for path in paths {
            let _ = std::fs::remove_file(path);
        }
    });
    deleting_files(pool, work).await.is_some()
}

/// Delete expired pending uploads (unreferenced by any draft for [`ORPHAN_TTL`])
/// and stray files without a record (crash between write and insert). Safe to
/// run concurrently from several API processes. Returns the expired uploads.
pub async fn cleanup(pool: &PgPool, dir: &FsPath) -> Result<Vec<Uuid>, ApiError> {
    let mut tx = pool.begin().await?;
    // ponytail: scans draft JSON per candidate; index draft screenshot refs if drafts grow huge.
    let expired: Vec<Uuid> = sqlx::query_scalar(
        "DELETE FROM screenshots s
         WHERE s.ticket_id IS NULL AND s.touched_at < now() - make_interval(secs => $1)
           AND NOT EXISTS (SELECT 1 FROM ticket_drafts d WHERE d.intake->'screenshot_ids' ? s.id::text)
         RETURNING s.id",
    )
    .bind(ORPHAN_TTL.as_secs_f64())
    .fetch_all(&mut *tx)
    .await?;
    if !expired.is_empty() {
        crate::audit::system(
            &mut *tx,
            "screenshot_cleanup",
            "screenshots_expired",
            json!({"screenshot_ids": expired}),
        )
        .await?;
    }
    tx.commit().await?;

    // Not while a backup copies the volume: the next run does it.
    match deleting_files(pool, sweep(pool, dir, expired.clone())).await {
        Some(result) => result?,
        None => tracing::info!("screenshot file clean-up deferred: a backup holds the file lock"),
    }
    Ok(expired)
}

/// The file half of [`cleanup`]: the files of `gone` rows, then old files
/// without a row and leftover temp files.
async fn sweep(pool: &PgPool, dir: &FsPath, gone: Vec<Uuid>) -> Result<(), ApiError> {
    let owned = dir.to_owned();
    let stale: Vec<(Uuid, PathBuf)> = blocking(move || {
        for id in gone {
            let _ = std::fs::remove_file(file_path(&owned, id));
        }
        let cutoff = SystemTime::now() - ORPHAN_TTL;
        let Ok(entries) = std::fs::read_dir(&owned) else {
            return Vec::new();
        };
        entries
            .filter_map(|e| {
                let e = e.ok()?;
                let name = e.file_name().into_string().ok()?;
                let id = name.strip_suffix(".tmp").unwrap_or(&name).parse().ok()?;
                (e.metadata().ok()?.modified().ok()? < cutoff).then(|| (id, e.path()))
            })
            .collect()
    })
    .await?;
    if !stale.is_empty() {
        let ids: Vec<Uuid> = stale.iter().map(|(id, _)| *id).collect();
        let known: HashSet<Uuid> =
            sqlx::query_scalar("SELECT id FROM screenshots WHERE id = ANY($1)")
                .bind(&ids)
                .fetch_all(pool)
                .await?
                .into_iter()
                .collect();
        blocking(move || {
            for (id, path) in stale {
                let tmp = path.extension().is_some();
                if tmp || !known.contains(&id) {
                    let _ = std::fs::remove_file(path);
                }
            }
        })
        .await?;
    }
    Ok(())
}

/// Runs [`cleanup`] at startup and then hourly.
pub async fn cleanup_loop(pool: PgPool, dir: PathBuf) {
    let mut every = tokio::time::interval(Duration::from_secs(3600));
    loop {
        every.tick().await;
        match cleanup(&pool, &dir).await {
            Ok(expired) if !expired.is_empty() => {
                tracing::info!(count = expired.len(), "expired orphaned screenshots");
            }
            Ok(_) => {}
            Err(_) => tracing::warn!("screenshot cleanup failed; retrying in an hour"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upload_capacity_waits_before_buffering_and_survives_cancellation() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .max_blocking_threads(1)
            .build()
            .unwrap();
        runtime.block_on(async {
            let pool = sqlx::postgres::PgPoolOptions::new()
                .connect_lazy("postgres://tikkit@127.0.0.1:1/tikkit")
                .unwrap();
            let state = AppState::new(pool, std::env::temp_dir().into());
            let body = || Request::new(axum::body::Body::from(vec![0u8; 32]));
            let first = UploadBody::from_request(body(), &state).await.unwrap();
            let second = UploadBody::from_request(body(), &state).await.unwrap();
            assert!(
                tokio::time::timeout(
                    Duration::from_millis(10),
                    UploadBody::from_request(body(), &state)
                )
                .await
                .is_err()
            );
            let (release, wait) = std::sync::mpsc::channel();
            let (started, ready) = tokio::sync::oneshot::channel();
            let blocker = tokio::task::spawn_blocking(move || {
                started.send(()).unwrap();
                let _ = wait.recv();
            });
            ready.await.unwrap();
            let mut decode = Box::pin(first.normalize(Kind::Png));
            tokio::select! {
                biased;
                _ = &mut decode => panic!("decoder must be queued behind the blocking worker"),
                () = std::future::ready(()) => {}
            }
            drop(decode);
            assert_eq!(
                DECODING.available_permits(),
                0,
                "cancelled HTTP future must not free a running decoder's capacity"
            );
            release.send(()).unwrap();
            blocker.await.unwrap();
            let _finished = tokio::time::timeout(Duration::from_secs(2), DECODING.acquire())
                .await
                .unwrap()
                .unwrap();
            drop(second);
        });
    }

    #[test]
    fn webp_chunk_lengths_must_fit_the_uploaded_bytes() {
        let mut frame = Vec::new();
        DynamicImage::new_rgb8(2, 2)
            .write_to(&mut Cursor::new(&mut frame), ImageFormat::WebP)
            .unwrap();
        let mut bytes = b"RIFF\0\0\0\0WEBPVP8X\x0a\0\0\0\x20\0\0\0\x01\0\0\x01\0\0".to_vec();
        bytes.extend_from_slice(&frame[12..]);
        bytes.extend_from_slice(b"ICCP");
        bytes.extend_from_slice(&(16u32 * 1024 * 1024).to_le_bytes());
        let len = (bytes.len() - 8) as u32;
        bytes[4..8].copy_from_slice(&len.to_le_bytes());
        assert!(
            normalize(&bytes, Kind::WebP).is_err(),
            "a truncated metadata chunk must not allocate its claimed length or be silently dropped"
        );
    }

    #[test]
    fn compressed_icc_profiles_cannot_expand_without_a_constructor_limit() {
        let pixels = DynamicImage::new_rgb8(2, 2);
        let mut bytes = Vec::new();
        let mut encoder = image::codecs::png::PngEncoder::new(&mut bytes);
        encoder.set_icc_profile(vec![42; 17 * 1024 * 1024]).unwrap();
        pixels.write_with_encoder(encoder).unwrap();
        assert!(bytes.len() < MAX_BYTES);
        let clean = normalize(&bytes, Kind::Png).unwrap();
        let mut stored = PngDecoder::new(Cursor::new(&clean.bytes)).unwrap();
        assert!(
            stored.icc_profile().unwrap().is_none(),
            "oversized metadata must not survive normalization"
        );
    }

    /// Rows that are rotated copies of one noise row: ordinary deflate finds
    /// each row in the one before, fast PNG compression leaves them almost raw.
    fn amplifying_image(width: u32, height: u32) -> DynamicImage {
        let row_len = width as usize * 8;
        let mut state = 0x9e37_79b9_7f4a_7c15_u64;
        let noise: Vec<u8> = (0..row_len)
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                state as u8
            })
            .collect();
        let samples = (0..height as usize)
            .flat_map(|y| {
                let (head, tail) = noise.split_at((y * 8) % row_len);
                tail.iter().chain(head).copied().collect::<Vec<u8>>()
            })
            .collect::<Vec<u8>>()
            .as_chunks::<2>()
            .0
            .iter()
            .map(|s| u16::from_be_bytes(*s))
            .collect();
        DynamicImage::ImageRgba16(image::ImageBuffer::from_raw(width, height, samples).unwrap())
    }

    #[test]
    fn a_png_that_fast_compression_cannot_shrink_is_stored_within_the_cap() {
        // 35 MB of pixels, above the cap; deflate brings them to about 0.3 MB.
        let image = amplifying_image(2440, 1800);
        let mut upload = Capped::new(MAX_BYTES);
        encode_png(&mut upload, None, &image, PNG_RETRY).unwrap();

        let mut fast = Capped::new(MAX_STORED_BYTES);
        assert!(encode_png(&mut fast, None, &image, PNG_FAST).is_err());
        assert!(fast.over, "the image must defeat fast compression");
        assert!(
            fast.bytes.len() <= MAX_STORED_BYTES,
            "encoding stops at the cap instead of collecting the whole result"
        );

        let stored = normalize(&upload.bytes, Kind::Png).unwrap();
        assert!(stored.bytes.len() <= 2 * upload.bytes.len());
        let decoded = image::load_from_memory_with_format(&stored.bytes, ImageFormat::Png).unwrap();
        assert!(decoded == image, "the second encoding is lossless too");
    }

    #[test]
    fn a_result_over_the_cap_is_rejected_in_every_format() {
        let noise = image::RgbImage::from_fn(64, 64, |x, y| {
            let v = (x.wrapping_mul(2_654_435_761) ^ y.wrapping_mul(40_503))
                .wrapping_mul(2_246_822_519);
            image::Rgb([v as u8, (v >> 8) as u8, (v >> 16) as u8])
        });
        for (kind, format) in [
            (Kind::Png, ImageFormat::Png),
            (Kind::Jpeg, ImageFormat::Jpeg),
            (Kind::WebP, ImageFormat::WebP),
        ] {
            let mut upload = Vec::new();
            DynamicImage::ImageRgb8(noise.clone())
                .write_to(&mut Cursor::new(&mut upload), format)
                .unwrap();
            let size = normalize(&upload, kind).unwrap().bytes.len();
            assert_eq!(
                normalize_within(&upload, kind, size).map(|n| n.bytes.len()),
                Ok(size),
                "{kind:?}: a result of exactly the cap is stored"
            );
            assert_eq!(
                normalize_within(&upload, kind, size / 2).err(),
                Some("stored_too_large"),
                "{kind:?}: noise does not shrink to half in any attempt"
            );
        }
    }

    #[test]
    fn png_pixels_and_colour_profile_survive_in_every_layout() {
        let rgba16 = image::ImageBuffer::from_fn(5, 3, |x, y| {
            image::Rgba([
                x as u16 * 9_001,
                y as u16 * 20_011,
                0x1234,
                0xfffe - x as u16,
            ])
        });
        let source = DynamicImage::ImageRgba16(rgba16);
        let layouts = [
            DynamicImage::ImageLuma8(source.to_luma8()),
            DynamicImage::ImageLumaA8(source.to_luma_alpha8()),
            DynamicImage::ImageRgb8(source.to_rgb8()),
            DynamicImage::ImageRgba8(source.to_rgba8()),
            DynamicImage::ImageLuma16(source.to_luma16()),
            DynamicImage::ImageLumaA16(source.to_luma_alpha16()),
            DynamicImage::ImageRgb16(source.to_rgb16()),
            source,
        ];
        let icc = vec![7u8; 300];
        for image in layouts {
            let mut upload = Vec::new();
            let mut encoder = image::codecs::png::PngEncoder::new(&mut upload);
            encoder.set_icc_profile(icc.clone()).unwrap();
            image.write_with_encoder(encoder).unwrap();
            let stored = normalize(&upload, Kind::Png).unwrap();
            let mut decoder = PngDecoder::new(Cursor::new(&stored.bytes)).unwrap();
            assert_eq!(decoder.icc_profile().unwrap(), Some(icc.clone()));
            let decoded = DynamicImage::from_decoder(decoder).unwrap();
            assert!(decoded == image, "{:?}", image.color());
        }
    }

    #[test]
    fn filenames_are_normalized_and_extensions_must_match() {
        let png = |raw| normalize_filename(raw, Kind::Png);
        assert_eq!(png(Some("C:\\Users\\me\\shot.PNG")).unwrap(), "shot.png");
        assert_eq!(png(Some("../../etc/passwd")).unwrap(), "passwd.png");
        assert_eq!(
            png(Some("Bildschirmfoto 10.00.00")).unwrap(),
            "Bildschirmfoto 10.00.00.png"
        );
        assert_eq!(
            png(Some("Übersicht<script>.png")).unwrap(),
            "Übersicht_script_.png"
        );
        assert_eq!(png(Some("evil\u{202e}gnp.exe")), Err("type_mismatch"));
        assert_eq!(png(Some("x.svg")), Err("type_mismatch"));
        assert_eq!(png(Some("Ü\"\r\nshot.png")).unwrap(), "Ü___shot.png");
        assert_eq!(png(Some(".png")).unwrap(), "screenshot.png");
        assert_eq!(png(None).unwrap(), "screenshot.png");
        let long = "a".repeat(500);
        assert_eq!(png(Some(&long)).unwrap().len(), 104);
        assert_eq!(
            normalize_filename(Some("a.JPEG"), Kind::Jpeg).unwrap(),
            "a.jpg"
        );
        assert_eq!(percent_encode("Ü b.png"), "%C3%9C%20b.png");
    }
}
