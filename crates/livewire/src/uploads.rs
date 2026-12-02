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
use sha2::Sha256;

use crate::{Livewire, session};

/// Where uploads wait, on the default disk.
pub const DIRECTORY: &str = "livewire-tmp";

/// The URL the browser posts files to.
pub const UPLOAD_URI: &str = "/livewire/upload-file";

/// The URL previews of temporary uploads are served from.
pub const PREVIEW_URI: &str = "/livewire/preview-file";

/// How long a signed upload or preview URL stays valid, in seconds.
const URL_LIFETIME: u64 = 5 * 60;

/// File name extensions a temporary upload may be previewed as.
const PREVIEWABLE: [&str; 9] = ["png", "gif", "bmp", "svg", "wav", "mp4", "mov", "avi", "wmv"];
const PREVIEWABLE_MORE: [&str; 8] = ["mp3", "m4a", "jpg", "jpeg", "mpga", "webp", "wma", "webm"];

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

/// A signed, expiring URL for `path`.
pub(crate) fn signed_url(key: &[u8], path: &str) -> String {
    let expires = now() + URL_LIFETIME;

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
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |elapsed| elapsed.as_secs())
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
            .and_then(|encoded| decode_name(encoded))
            .unwrap_or_else(|| self.filename.clone())
    }

    /// The file's extension, in lower case.
    pub fn extension(&self) -> Option<String> {
        self.filename.rsplit_once('.').map(|(_, extension)| extension.to_ascii_lowercase())
    }

    /// Whether the browser can show a preview of the file.
    pub fn is_previewable(&self) -> bool {
        self.extension().is_some_and(|extension| {
            PREVIEWABLE.contains(&extension.as_str()) || PREVIEWABLE_MORE.contains(&extension.as_str())
        })
    }

    /// A short-lived URL the browser can load a preview from.
    ///
    /// # Errors
    ///
    /// Fails for a file type that is not previewable, or outside a Livewire request.
    pub fn temporary_url(&self) -> Result<String> {
        if !self.is_previewable() {
            return Err(abort_with(500, format!("The file `{}` is not of a type that can be previewed.", self.filename)));
        }
        let key = KEY.try_with(Arc::clone).map_err(|_| abort_with(500, "A preview URL needs a Livewire request."))?;

        Ok(signed_url(&key, &format!("{PREVIEW_URI}/{}", self.filename)))
    }

    pub async fn exists(&self) -> Result<bool> {
        storage::exists(&self.path()).await
    }

    /// The file's size in bytes.
    pub async fn size(&self) -> Result<u64> {
        storage::size(&self.path()).await
    }

    pub async fn bytes(&self) -> Result<Vec<u8>> {
        Ok(storage::get(&self.path()).await?.to_vec())
    }

    /// Moves the file into `directory` on the default disk under a random name with its
    /// extension, and returns the new path.
    pub async fn store(&self, directory: &str) -> Result<String> {
        let name = match self.extension() {
            Some(extension) => format!("{}.{extension}", laravel::str::random(40)),
            None => laravel::str::random(40),
        };

        self.store_as(directory, &name).await
    }

    /// Moves the file into `directory` on the default disk under `name`, and returns the new
    /// path.
    pub async fn store_as(&self, directory: &str, name: &str) -> Result<String> {
        let destination = format!("{}/{name}", directory.trim_matches('/'));
        storage::copy(&self.path(), &destination).await?;

        Ok(destination)
    }

    /// Removes the file from the temporary directory.
    pub async fn delete(&self) -> Result<()> {
        storage::delete(&self.path()).await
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
/// later, and the original extension when it is a plain one.
pub(crate) fn temporary_name(client_name: &str) -> String {
    let extension = client_name
        .rsplit_once('.')
        .map(|(_, extension)| extension.to_ascii_lowercase())
        .filter(|extension| !extension.is_empty() && extension.len() <= 10 && extension.chars().all(|c| c.is_ascii_alphanumeric()))
        .unwrap_or_else(|| "bin".to_owned());

    format!("{}-meta{}-.{extension}", laravel::str::random(30), encode_name(client_name))
}

/// The original name as text that is safe inside a file name.
fn encode_name(name: &str) -> String {
    hex::encode(name.as_bytes())
}

fn decode_name(encoded: &str) -> Option<String> {
    String::from_utf8(hex::decode(encoded).ok()?).ok()
}

/// Stores uploaded bytes as a temporary upload. Tests use it in place of a browser upload.
pub(crate) async fn store_temporary(client_name: &str, contents: Vec<u8>) -> Result<String> {
    let filename = temporary_name(client_name);
    storage::put(&format!("{DIRECTORY}/{filename}"), contents).await?;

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
pub async fn upload(livewire: laravel::container::Inject<Livewire>, Valid(form): Valid<UploadForm>) -> Result<Json<Value>> {
    if !signed_request(&livewire.key, UPLOAD_URI) {
        return Err(laravel::abort(401));
    }

    let mut paths = Vec::with_capacity(form.files.len());
    for file in &form.files {
        let filename = temporary_name(file.client_name());
        file.store_as(DIRECTORY, filename.clone()).await?;
        paths.push(sign_filename(&livewire.key, &filename));
    }

    Ok(Json(json!({ "paths": paths })))
}

/// `GET /livewire/preview-file/{filename}`: serves a temporary upload to a signed request.
pub async fn preview(
    livewire: laravel::container::Inject<Livewire>,
    laravel::routing::Params(filename): laravel::routing::Params<String>,
) -> Result<laravel::http::Response> {
    use laravel::http::IntoResponse as _;

    let safe = !filename.contains(['/', '\\']) && filename != ".." && filename != ".";
    if !safe || !signed_request(&livewire.key, &format!("{PREVIEW_URI}/{filename}")) {
        return Err(laravel::abort(401));
    }

    Ok(storage::response(&format!("{DIRECTORY}/{filename}"))?.into_response())
}
