//! The errors a request can be refused with, and the count of checksum failures per address.

use std::collections::HashMap;
use std::fmt;
use std::net::IpAddr;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

macro_rules! refusal {
    ($(#[$meta:meta])* $name:ident { $($field:ident: $ty:ty),* } => $($format:tt)*) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub struct $name { $(pub $field: $ty),* }

        impl fmt::Display for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                let Self { $($field),* } = self;
                write!(formatter, $($format)*)
            }
        }

        impl std::error::Error for $name {}
    };
}

refusal! {
    /// The request body is larger than `max_payload_size`.
    PayloadTooLarge { size: usize, max: usize }
    => "The Livewire payload is too large ({}KB); the limit `payload.max_size` is {}KB.", size.div_ceil(1024), max.div_ceil(1024)
}

refusal! {
    /// The request updates more components than `max_components`.
    TooManyComponents { count: usize, max: usize }
    => "The request updates {count} components; the limit `payload.max_components` is {max}."
}

refusal! {
    /// A component was asked to run more methods than `max_calls`.
    TooManyCalls { count: usize, max: usize }
    => "The request calls {count} methods on one component; the limit `payload.max_calls` is {max}."
}

refusal! {
    /// A property path has more segments than `max_nesting_depth`.
    PathTooDeep { depth: usize, max: usize }
    => "A property path is {depth} levels deep; the limit `payload.max_nesting_depth` is {max}."
}

refusal! {
    /// The snapshot is missing, malformed, or its checksum is not ours.
    CorruptComponentPayload {}
    => "The Livewire snapshot is missing, malformed, or has been tampered with."
}

refusal! {
    /// The browser tried to set a property the component locked.
    CannotUpdateLockedProperty { property: String }
    => "Cannot update locked property: [{property}]"
}

refusal! {
    /// An address sent too many requests with an invalid checksum.
    TooManyInvalidRequests {}
    => "Too many invalid Livewire requests. Please try again later."
}

refusal! {
    /// The browser asked for a method the component does not expose.
    MethodNotFound { component: String, method: String }
    => "Livewire component `{component}` has no callable method `{method}`."
}

refusal! {
    /// A child changed a property its parent keeps up to date.
    CannotMutateReactiveProp { component: String, property: String }
    => "Cannot mutate reactive prop `{property}` in component `{component}`."
}

refusal! {
    /// A child whose property a parent binds to has `wire:model` on its own root element.
    ModelableRootHasWireModel { component: String }
    => "The root element of `{component}` has `wire:model`, so a parent can't bind to it. Wrap it in another element."
}

refusal! {
    /// A redirect to a component whose route needs parameters.
    MissingRouteParameters { component: String, path: String }
    => "The route `{path}` of component `{component}` needs parameters."
}

refusal! {
    /// A preview URL was asked for a file of a type that is not previewable.
    FileNotPreviewable { extension: String }
    => "File with extension \"{extension}\" is not previewable. See `LivewireConfig::upload_preview_extensions`."
}

refusal! {
    /// Several files were uploaded at once to a disk the browser uploads to directly.
    S3DoesntSupportMultipleFileUploads {}
    => "S3 temporary file upload driver only supports single file uploads. Remove the [multiple] HTML attribute from your input tag."
}

impl MethodNotFound {
    /// The same error as the one inside `error`, to wrap again.
    pub(crate) fn of(error: &laravel::Error) -> Self {
        error.downcast_ref::<Self>().cloned().unwrap_or(Self { component: String::new(), method: String::new() })
    }
}

/// Counts checksum failures per address, in memory. Each server process counts on its own.
#[derive(Debug, Default)]
pub(crate) struct ChecksumFailures {
    failures: Mutex<HashMap<IpAddr, Vec<Instant>>>,
}

impl ChecksumFailures {
    /// How many failures the address has within the window.
    pub(crate) fn count(&self, address: IpAddr, window: Duration) -> usize {
        let mut failures = self.failures.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(times) = failures.get_mut(&address) else { return 0 };
        times.retain(|time| time.elapsed() < window);
        let count = times.len();
        if count == 0 {
            failures.remove(&address);
        }
        count
    }

    pub(crate) fn record(&self, address: IpAddr) {
        self.failures.lock().unwrap_or_else(PoisonError::into_inner).entry(address).or_default().push(Instant::now());
    }
}
