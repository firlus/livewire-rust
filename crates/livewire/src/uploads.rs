//! File uploads. PHP: `WithFileUploads`, `TemporaryUploadedFile`.
//!
//! A file input bound with `wire:model` uploads in three steps, driven by Livewire's client:
//! the component is asked for a signed upload URL, the browser posts the file there, and the
//! component is told the name it was stored under. The property then holds a
//! [`TemporaryUpload`], a handle to the file in a temporary directory, until a method stores
//! it somewhere permanent.

use std::sync::Arc;

use hmac::{Hmac, Mac};
use laravel::http::{Json, UploadedFile};
use laravel::validation::Valid;
use laravel::{Result, abort_with, storage};
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};

use crate::{Livewire, session};

/// Where uploads wait, on the default disk.
pub const DIRECTORY: &str = "livewire-tmp";

/// How long a signed upload or preview URL stays valid, in seconds.
const URL_LIFETIME: u64 = 5 * 60;

tokio::task_local! {
    /// The application key, while a component is being handled.
    static KEY: Arc<[u8]>;
}

/// Runs `future` with the key that signs upload references.
pub(crate) async fn with_key<F: Future>(key: &[u8], future: F) -> F::Output {
    KEY.scope(key.into(), future).await
}

/// Runs `work` with the key that signs upload references.
pub(crate) fn with_key_sync<T>(key: &[u8], work: impl FnOnce() -> T) -> T {
    KEY.sync_scope(key.into(), work)
}

fn signature(key: &[u8], message: &str) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(key).expect("HMAC accepts keys of any length");
    mac.update(message.as_bytes());
    hex::encode(mac.finalize().into_bytes())
}

fn verified(key: &[u8], message: &str, given: &str) -> bool {
    let mut mac = Hmac::<Sha256>::new_from_slice(key).expect("HMAC accepts keys of any length");
    mac.update(message.as_bytes());
    hex::decode(given).is_ok_and(|given| mac.verify_slice(&given).is_ok())
}

/// A file name with the token that proves this server issued it: `token:filename`.
pub(crate) fn sign_filename(key: &[u8], filename: &str) -> String {
    format!("{}:{filename}", signature(key, &format!("upload:{filename}")))
}

/// The file name of a signed reference, or `None` when the token is not ours or the name could
/// leave the temporary directory.
pub(crate) fn verify_filename(key: &[u8], signed: &str) -> Option<String> {
    let (token, filename) = signed.split_once(':')?;
    let safe = !filename.is_empty() && !filename.contains(['/', '\\']) && filename != "." && filename != "..";

    (safe && verified(key, &format!("upload:{filename}"), token)).then(|| filename.to_owned())
}

/// The disk temporary uploads wait on.
pub(crate) fn disk() -> Result<storage::Disk> {
    match session::app().and_then(|app| app.upload_disk.clone()) {
        Some(name) => storage::disk(&name),
        None => storage::default_disk(),
    }
}

/// A signed URL for `path` that expires in a few minutes.
pub(crate) fn signed_url(key: &[u8], path: &str) -> String {
    signed_until(key, path, now() + URL_LIFETIME)
}

/// A signed URL for `path` that stays the same for up to an hour and is valid for a day, so a
/// page that renders it again does not make the browser load the file again.
fn stable_url(key: &[u8], path: &str) -> String {
    signed_until(key, path, (now() / 3600 + 25) * 3600 - 1)
}

fn signed_until(key: &[u8], path: &str, expires: u64) -> String {

    format!("{path}?expires={expires}&signature={}", signature(key, &format!("{path}|{expires}")))
}

/// Whether the current request's query string carries a valid, unexpired signature for `path`.
fn signed_request(key: &[u8], path: &str) -> bool {
    let query = crate::parse_query(&session::query());
    let (Some(expires), Some(given)) =
        (query.get("expires").and_then(Value::as_str), query.get("signature").and_then(Value::as_str))
    else {
        return false;
    };

    expires.parse::<u64>().is_ok_and(|expires| expires >= now()) && verified(key, &format!("{path}|{expires}"), given)
}

fn now() -> u64 {
    // The application's clock, which tests can move.
    u64::try_from(laravel::now().timestamp().as_second()).unwrap_or(0)
}

/// What the server found out about a file when it stored it. The facts are part of the file's
/// name, which is signed, so they can be trusted later without reading the file again.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Facts {
    /// The size in bytes.
    pub size: u64,
    /// The file type its contents show, as an extension such as `png`; `None` when unknown.
    pub kind: Option<String>,
    /// Width and height in pixels, for the image formats this crate can measure.
    pub dimensions: Option<(u32, u32)>,
}

impl Facts {
    /// Inspects a file's contents.
    pub fn of(contents: &[u8]) -> Self {
        let kind = match infer::get(contents) {
            Some(kind) => Some(kind.extension().to_owned()),
            // Nothing binary was recognised: text counts as text.
            None if !contents.is_empty() && std::str::from_utf8(contents).is_ok() => Some("txt".to_owned()),
            None => None,
        };

        Self { size: contents.len() as u64, dimensions: dimensions(contents), kind }
    }

    fn encode(&self) -> String {
        let (width, height) = self.dimensions.unwrap_or((0, 0));

        format!("{}_{}_{width}_{height}", self.size, self.kind.as_deref().unwrap_or("0"))
    }

    fn decode(encoded: &str) -> Option<Self> {
        let mut parts = encoded.split('_');
        let size = parts.next()?.parse().ok()?;
        let kind = parts.next().filter(|kind| *kind != "0").map(str::to_owned);
        let (width, height): (u32, u32) = (parts.next()?.parse().ok()?, parts.next()?.parse().ok()?);

        Some(Self { size, kind, dimensions: (width > 0 && height > 0).then_some((width, height)) })
    }
}

/// The pixel size of a PNG, GIF, BMP or JPEG image.
fn dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    let be16 = |at: usize| Some(u32::from(u16::from_be_bytes([*bytes.get(at)?, *bytes.get(at + 1)?])));
    let le16 = |at: usize| Some(u32::from(u16::from_le_bytes([*bytes.get(at)?, *bytes.get(at + 1)?])));
    let be32 = |at: usize| Some(u32::from_be_bytes(bytes.get(at..at + 4)?.try_into().ok()?));
    let le32 = |at: usize| Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?));

    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Some((be32(16)?, be32(20)?));
    }
    if bytes.starts_with(b"GIF8") {
        return Some((le16(6)?, le16(8)?));
    }
    if bytes.starts_with(b"BM") {
        return Some((le32(18)?, le32(22)?));
    }
    if bytes.starts_with(&[0xff, 0xd8]) {
        // Walk the segments to the frame header, which holds the size.
        let mut at = 2;
        while at + 9 < bytes.len() {
            if bytes[at] != 0xff {
                return None;
            }
            let marker = bytes[at + 1];
            if matches!(marker, 0xc0..=0xcf) && !matches!(marker, 0xc4 | 0xc8 | 0xcc) {
                return Some((be16(at + 7)?, be16(at + 5)?));
            }
            at += 2 + be16(at + 2)? as usize;
        }
    }

    None
}

/// What is known about the file a property value refers to, with the extension of its name, if
/// the value is an upload reference this server issued.
pub(crate) fn facts_of_reference(value: &Value) -> Option<(Option<String>, Facts)> {
    let key = KEY.try_with(Arc::clone).ok()?;
    let filename = verify_filename(&key, value.as_str()?.strip_prefix("livewire-file:")?)?;
    let upload = TemporaryUpload { filename };

    Some((upload.client_extension(), upload.facts()))
}

/// A file a user uploaded, waiting in the temporary directory.
///
/// As a component property it travels to the browser as a signed reference, so the browser can
/// name only files this server stored. Use `Option<TemporaryUpload>` for a single file input and
/// `Vec<TemporaryUpload>` for one with `multiple`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemporaryUpload {
    filename: String,
}

impl TemporaryUpload {
    /// The file's name in the temporary directory.
    pub fn filename(&self) -> &str {
        &self.filename
    }

    /// The file's path on the default disk.
    pub fn path(&self) -> String {
        format!("{DIRECTORY}/{}", self.filename)
    }

    /// The name the file had on the user's computer. The user chose it; never use it as a path.
    pub fn client_name(&self) -> String {
        let encoded = self.filename.split_once("-meta").and_then(|(_, rest)| rest.rsplit_once('-')).map(|(encoded, _)| encoded);

        encoded
            .and_then(decode_name)
            .unwrap_or_else(|| self.filename.clone())
    }

    /// What the server found out about the file when it stored it.
    pub fn facts(&self) -> Facts {
        let stem = self.filename.rsplit_once('.').map_or(self.filename.as_str(), |(stem, _)| stem);

        stem.rsplit_once('-').and_then(|(_, facts)| Facts::decode(facts)).unwrap_or_default()
    }

    /// The extension of the name the file had on the user's computer, in lower case.
    pub fn client_extension(&self) -> Option<String> {
        self.client_name().rsplit_once('.').map(|(_, extension)| extension.to_ascii_lowercase())
    }

    /// The file's extension, in lower case: the one of its name on the user's computer. The
    /// file itself is stored as `.bin` whatever it is called, so nothing a user uploads is ever
    /// served or run as what its name claims.
    pub fn extension(&self) -> Option<String> {
        self.client_extension()
    }

    /// A random name for the file that stays the same however often it is asked for, with the
    /// file's extension. [`store`](Self::store) uses it. PHP: `hashName()`.
    pub fn hash_name(&self) -> String {
        let random: String = self.filename.chars().take_while(char::is_ascii_alphanumeric).collect();
        let name = hex::encode(sha2::Sha256::digest(random.as_bytes()));

        match self.extension() {
            Some(extension) => format!("{}.{extension}", &name[..40]),
            None => name[..40].to_owned(),
        }
    }

    /// Whether the browser can show a preview of the file.
    pub fn is_previewable(&self) -> bool {
        // Outside a Livewire request, the default list.
        let allowed = session::app()
            .map_or_else(|| crate::LivewireConfig::default().upload_preview_extensions, |app| app.preview_extensions.clone());

        self.extension().is_some_and(|extension| allowed.contains(&extension))
    }

    /// A short-lived URL the browser can load a preview from.
    ///
    /// # Errors
    ///
    /// Fails for a file type that is not previewable, or outside a Livewire request.
    pub fn temporary_url(&self) -> Result<String> {
        if !self.is_previewable() {
            let extension = self.extension().unwrap_or_default();
            return Err(laravel::Error::new(500, crate::guard::FileNotPreviewable { extension }));
        }
        let key = KEY.try_with(Arc::clone).map_err(|_| abort_with(500, "A preview URL needs a Livewire request."))?;
        let preview = session::app().map(|app| app.preview_path.clone()).unwrap_or_default();

        Ok(stable_url(&key, &format!("{preview}/{}", self.filename)))
    }

    pub async fn exists(&self) -> Result<bool> {
        disk()?.exists(&self.path()).await
    }

    /// The file's size in bytes.
    pub async fn size(&self) -> Result<u64> {
        disk()?.size(&self.path()).await
    }

    pub async fn bytes(&self) -> Result<Vec<u8>> {
        Ok(disk()?.get(&self.path()).await?.to_vec())
    }

    /// Copies the file into `directory` on the default disk under its
    /// [`hash_name`](Self::hash_name), and returns the new path.
    pub async fn store(&self, directory: &str) -> Result<String> {
        self.store_as(directory, &self.hash_name()).await
    }

    /// Copies the file into `directory` on the default disk under `name`, and returns the new
    /// path.
    pub async fn store_as(&self, directory: &str, name: &str) -> Result<String> {
        self.copy_to(&storage::default_disk()?, directory, name).await
    }

    /// As [`store`](Self::store), on the disk called `disk`. PHP: `$file->store($dir, $disk)`.
    pub async fn store_on(&self, disk: &str, directory: &str) -> Result<String> {
        self.store_as_on(disk, directory, &self.hash_name()).await
    }

    /// As [`store_as`](Self::store_as), on the disk called `disk`.
    pub async fn store_as_on(&self, disk: &str, directory: &str, name: &str) -> Result<String> {
        self.copy_to(&storage::disk(disk)?, directory, name).await
    }

    async fn copy_to(&self, destination: &storage::Disk, directory: &str, name: &str) -> Result<String> {
        // `/` and the empty directory are the root of the disk.
        let directory = directory.trim_matches('/');
        let path = if directory.is_empty() { name.to_owned() } else { format!("{directory}/{name}") };
        disk()?.copy_to_disk_as(destination, &self.path(), &path).await?;

        Ok(path)
    }

    /// Removes the file from the temporary directory.
    pub async fn delete(&self) -> Result<()> {
        disk()?.delete(&self.path()).await
    }
}

impl Serialize for TemporaryUpload {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        let key = KEY.try_with(Arc::clone).map_err(|_| serde::ser::Error::custom("an upload can only be serialised in a Livewire request"))?;

        serializer.serialize_str(&format!("livewire-file:{}", sign_filename(&key, &self.filename)))
    }
}

impl<'de> Deserialize<'de> for TemporaryUpload {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        let reference = String::deserialize(deserializer)?;
        let key = KEY.try_with(Arc::clone).map_err(|_| D::Error::custom("an upload can only be read in a Livewire request"))?;

        reference
            .strip_prefix("livewire-file:")
            .and_then(|signed| verify_filename(&key, signed))
            .map(|filename| Self { filename })
            .ok_or_else(|| D::Error::custom("invalid upload reference"))
    }
}

/// The name a file is stored under: random, with the original name embedded so it can be shown
/// later, and always the extension `.bin`.
pub(crate) fn temporary_name(client_name: &str, facts: &Facts) -> String {
    // File systems limit names to 255 bytes, and the embedded name takes two per byte.
    let client_name = if client_name.len() > 80 {
        let extension = client_name.rsplit_once('.').map_or("", |(_, extension)| extension);
        let mut end = 60;
        while !client_name.is_char_boundary(end) {
            end -= 1;
        }
        if extension.len() <= 10 { format!("{}.{extension}", &client_name[..end]) } else { client_name[..end].to_owned() }
    } else {
        client_name.to_owned()
    };
    let client_name = client_name.as_str();
    format!("{}-meta{}-{}.bin", laravel::str::random(30), encode_name(client_name), facts.encode())
}

/// The name of a stored file with other facts in it.
pub(crate) fn with_facts(filename: &str, facts: &Facts) -> String {
    let stem = filename.rsplit_once('.').map_or(filename, |(stem, _)| stem);
    let start = stem.rsplit_once('-').map_or(stem, |(start, _)| start);

    format!("{start}-{}.bin", facts.encode())
}

/// The original name as text that is safe inside a file name.
fn encode_name(name: &str) -> String {
    hex::encode(name.as_bytes())
}

fn decode_name(encoded: &str) -> Option<String> {
    String::from_utf8(hex::decode(encoded).ok()?).ok()
}

/// Removes temporary uploads that have waited for more than a day.
pub(crate) async fn clean_up() -> Result<()> {
    use futures_util::TryStreamExt as _;

    // A bucket cleans up after itself, with a lifecycle rule.
    if session::app().is_some_and(|app| app.upload_remote) {
        return Ok(());
    }

    let disk = disk()?;
    let files: Vec<String> = disk.files(DIRECTORY).try_collect().await.unwrap_or_default();
    let day_ago = std::time::UNIX_EPOCH + std::time::Duration::from_secs(now().saturating_sub(24 * 60 * 60));
    for file in files {
        if let Ok(Some(modified)) = disk.last_modified(&file).await
            && modified < day_ago
        {
            disk.delete(&file).await?;
        }
    }

    Ok(())
}

/// Stores uploaded bytes as a temporary upload. Tests use it in place of a browser upload.
pub(crate) async fn store_temporary(client_name: &str, contents: Vec<u8>) -> Result<String> {
    let filename = temporary_name(client_name, &Facts::of(&contents));
    disk()?.put(&format!("{DIRECTORY}/{filename}"), contents).await?;

    Ok(filename)
}

/// The files of an upload request.
#[laravel::input]
#[validate(anyone)]
pub struct UploadForm {
    #[validate(required)]
    files: Vec<UploadedFile>,
}

/// `POST /livewire/upload-file`: stores the files of a signed upload request and answers with
/// their signed names.
pub async fn upload(
    livewire: laravel::container::Inject<Livewire>,
    Valid(form): Valid<UploadForm>,
) -> Result<laravel::http::Response> {
    Box::pin(livewire.scoped(store_upload(&livewire, form))).await
}

async fn store_upload(livewire: &Livewire, form: UploadForm) -> Result<laravel::http::Response> {
    use laravel::http::IntoResponse as _;

    if !signed_request(&livewire.key, &livewire.paths.upload) {
        return Err(laravel::abort(401));
    }
    let sizes: Vec<u64> = form.files.iter().map(UploadedFile::size).collect();
    if let Some(refusal) = too_large(&sizes, livewire.config.upload_max_kilobytes) {
        return Ok((laravel::http::StatusCode::UNPROCESSABLE_ENTITY, Json(refusal)).into_response());
    }

    if livewire.config.upload_cleanup {
        clean_up().await?;
    }

    let mut paths = Vec::with_capacity(form.files.len());
    for file in &form.files {
        let contents = file.bytes().await.map_err(|error| abort_with(500, format!("An upload can't be read: {error}")))?;
        let filename = temporary_name(file.client_name(), &Facts::of(&contents));
        disk()?.put(&format!("{DIRECTORY}/{filename}"), contents).await?;
        paths.push(sign_filename(&livewire.key, &filename));
    }

    Ok(Json(json!({ "paths": paths })).into_response())
}

/// The answer to an upload with a file over the limit: Laravel's validation error shape, which
/// the client hands to `_uploadErrored`, plus the names of the rules that failed.
pub(crate) fn too_large(sizes: &[u64], max_kilobytes: Option<u64>) -> Option<Value> {
    let max = max_kilobytes?;
    let mut errors = serde_json::Map::new();
    let mut rules = serde_json::Map::new();
    for (index, size) in sizes.iter().enumerate() {
        if size.div_ceil(1024) > max {
            let field = format!("files.{index}");
            errors.insert(field.clone(), json!([format!("The {field} field must not be greater than {max} kilobytes.")]));
            rules.insert(field, json!(["max"]));
        }
    }

    (!errors.is_empty()).then(|| json!({ "message": "The given data was invalid.", "errors": errors, "rules": rules }))
}

/// `GET /livewire/preview-file/{filename}`: serves a temporary upload to a signed request, as
/// the type its name on the user's computer says, and answers 304 to a browser that has it.
pub async fn preview(
    livewire: laravel::container::Inject<Livewire>,
    laravel::routing::Params(filename): laravel::routing::Params<String>,
    request: laravel::http::Request,
) -> Result<laravel::http::Response> {
    let since = request.header("if-modified-since").and_then(|since| httpdate::parse_http_date(since).ok());

    Box::pin(livewire.scoped(serve_preview(&livewire, filename, since))).await
}

async fn serve_preview(
    livewire: &Livewire,
    filename: String,
    since: Option<std::time::SystemTime>,
) -> Result<laravel::http::Response> {
    use laravel::http::IntoResponse as _;

    let safe = !filename.contains(['/', '\\']) && filename != ".." && filename != ".";
    if !safe || !signed_request(&livewire.key, &format!("{}/{filename}", livewire.paths.preview)) {
        return Err(laravel::abort(401));
    }
    let upload = TemporaryUpload { filename };
    if !upload.is_previewable() {
        return Err(laravel::abort(404));
    }

    let disk = disk()?;
    let modified = disk.last_modified(&upload.path()).await?.unwrap_or(std::time::UNIX_EPOCH);
    let unchanged = since
        // HTTP dates have no fractions of a second.
        .is_some_and(|since| modified.duration_since(since).map_or(true, |newer| newer.as_secs() == 0));
    let headers = [
        ("content-type", content_type(&upload.extension().unwrap_or_default()).to_owned()),
        ("last-modified", httpdate::fmt_http_date(modified)),
        ("x-content-type-options", "nosniff".to_owned()),
    ];
    if unchanged {
        return Ok((laravel::http::StatusCode::NOT_MODIFIED, headers).into_response());
    }

    Ok((headers, disk.get(&upload.path()).await?.to_vec()).into_response())
}

/// The media type of a previewable extension.
fn content_type(extension: &str) -> &'static str {
    match extension {
        "png" => "image/png",
        "gif" => "image/gif",
        "bmp" => "image/bmp",
        "svg" => "image/svg+xml",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "wav" => "audio/wav",
        "mp3" | "mpga" => "audio/mpeg",
        "m4a" => "audio/mp4",
        "wma" => "audio/x-ms-wma",
        "mp4" => "video/mp4",
        "mov" => "video/quicktime",
        "avi" => "video/x-msvideo",
        "wmv" => "video/x-ms-wmv",
        "webm" => "video/webm",
        _ => "application/octet-stream",
    }
}
