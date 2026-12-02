//! Livewire's settings.

/// Limits and routes. The provider registers the defaults; an application changes them in
/// `with_config`:
///
/// ```ignore
/// .with_config(|config, _| {
///     config.section_mut::<LivewireConfig>().max_calls = Some(10);
/// })
/// ```
///
/// A limit of `None` is no limit. Upstream's names are in each field's description, because
/// error messages use them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LivewireConfig {
    /// The largest update request body, in bytes. Upstream: `payload.max_size`.
    pub max_payload_size: Option<usize>,
    /// How many components one request may update. Upstream: `payload.max_components`.
    pub max_components: Option<usize>,
    /// How many methods one component may be asked to run in a request. Upstream: `payload.max_calls`.
    pub max_calls: Option<usize>,
    /// How many segments a property path such as `data.items.0.title` may have. Upstream:
    /// `payload.max_nesting_depth`.
    pub max_nesting_depth: Option<usize>,
    /// How many requests with an invalid checksum one address may send before all of its
    /// requests are refused, and for how many seconds failures are remembered.
    pub max_checksum_failures: u32,
    pub checksum_failure_decay_seconds: u64,
    /// Whether a component still renders in a request that redirects. Upstream:
    /// `render_on_redirect`.
    pub render_on_redirect: bool,
    /// The largest file the upload endpoint accepts, in kilobytes; `None` for no limit of
    /// Livewire's own. Upstream: the `max:12288` of `livewire.temporary_file_upload.rules`.
    pub upload_max_kilobytes: Option<u64>,
    /// The disk temporary uploads wait on; `None` is the default disk.
    /// Upstream: `livewire.temporary_file_upload.disk`.
    pub upload_disk: Option<String>,
    /// The file name extensions a temporary upload may be previewed as.
    /// Upstream: `livewire.temporary_file_upload.preview_mimes`.
    pub upload_preview_extensions: Vec<String>,
    /// Whether each upload also removes temporary files older than a day.
    /// Upstream: `livewire.temporary_file_upload.cleanup`.
    pub upload_cleanup: bool,
    /// The path every Livewire endpoint lives under. `None` is `/livewire`, or a prefix derived
    /// from the application key when `hash_endpoint_prefix` is set.
    pub endpoint_prefix: Option<String>,
    /// Derives the endpoint prefix from the application key (`/livewire-1a2b3c4d`), as upstream
    /// does, so scanners can't probe one well-known path on every site.
    pub hash_endpoint_prefix: bool,
    /// A path of your own for the update endpoint. The default one then does not exist.
    /// Upstream: `Livewire::setUpdateRoute()`.
    pub update_uri: Option<String>,
}

impl Default for LivewireConfig {
    fn default() -> Self {
        Self {
            max_payload_size: Some(1024 * 1024),
            max_components: Some(200),
            max_calls: Some(50),
            max_nesting_depth: Some(10),
            max_checksum_failures: 10,
            checksum_failure_decay_seconds: 600,
            render_on_redirect: false,
            upload_max_kilobytes: Some(12 * 1024),
            upload_cleanup: true,
            upload_disk: None,
            upload_preview_extensions: [
                "png", "gif", "bmp", "svg", "wav", "mp4", "mov", "avi", "wmv", "mp3", "m4a", "jpg", "jpeg", "mpga", "webp", "wma", "webm",
            ]
            .map(str::to_owned)
            .into(),
            endpoint_prefix: None,
            hash_endpoint_prefix: false,
            update_uri: None,
        }
    }
}

/// Where Livewire's endpoints are, for one application.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paths {
    /// What the others start with, unless the update endpoint has a path of its own.
    pub prefix: String,
    /// Where the client posts updates.
    pub update: String,
    /// Where the browser posts files.
    pub upload: String,
    /// Where previews of temporary uploads are served from, followed by `/{filename}`.
    pub preview: String,
    /// The client script.
    pub script: String,
    /// The minified client script.
    pub script_min: String,
    /// The minified client script for pages with a strict Content Security Policy.
    pub script_csp_min: String,
    /// The source map of the CSP build.
    pub script_csp_map: String,
    /// The client script's source map.
    pub script_map: String,
}

impl Paths {
    pub(crate) fn new(config: &LivewireConfig, key: &str) -> Self {
        // A path without the slashes and spaces around it.
        let clean = |path: &str| path.trim_matches(|character: char| character == '/' || character.is_whitespace()).to_owned();
        let prefix = match &config.endpoint_prefix {
            // An empty prefix would put the endpoints at `//update`, which is another host.
            Some(prefix) if !clean(prefix).is_empty() => format!("/{}", clean(prefix)),
            _ if config.hash_endpoint_prefix => {
                use sha2::{Digest, Sha256};

                let hash = hex::encode(Sha256::digest(format!("{key}livewire-endpoint")));
                format!("/livewire-{}", &hash[..8])
            }
            _ => "/livewire".to_owned(),
        };
        let update = match &config.update_uri {
            Some(update) if !clean(update).is_empty() => format!("/{}", clean(update)),
            _ => format!("{prefix}/update"),
        };

        Self {
            update,
            upload: format!("{prefix}/upload-file"),
            preview: format!("{prefix}/preview-file"),
            script: format!("{prefix}/livewire.js"),
            script_min: format!("{prefix}/livewire.min.js"),
            script_csp_min: format!("{prefix}/livewire.csp.min.js"),
            script_csp_map: format!("{prefix}/livewire.csp.min.js.map"),
            script_map: format!("{prefix}/livewire.min.js.map"),
            prefix,
        }
    }
}

impl Default for Paths {
    fn default() -> Self {
        Self::new(&LivewireConfig::default(), "")
    }
}
