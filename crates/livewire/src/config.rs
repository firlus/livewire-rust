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
        }
    }
}
