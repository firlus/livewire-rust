//! Gives components the request's session.
//!
//! Handlers get the session as an argument, but a component's methods run inside Livewire's
//! update handler and can't ask for one. A middleware in the `web` group makes the session
//! available to everything that runs in the request, where [`session`] finds it.

use laravel::http::{Next, Request, Response, middleware};
use laravel::session::Session;

tokio::task_local! {
    static SESSION: Session;
    static QUERY: String;
    /// Where the request being handled was sent.
    static PLACE: Place;
    /// Where this application's Livewire endpoints are.
    static PATHS: crate::config::Paths;
    /// The headers of the request being handled.
    static REQUEST: RequestInfo;
    /// What component code needs to know about the application.
    static APP: std::sync::Arc<AppInfo>;
}

/// Where a request was sent.
#[derive(Debug, Clone)]
pub(crate) struct Place {
    /// Scheme and host.
    pub(crate) origin: String,
    pub(crate) path: String,
    /// The URI pattern and domain pattern of the route that matched.
    pub(crate) route: Option<(String, Option<String>)>,
}

/// Facts about the application that code without access to the container needs.
#[derive(Debug, Default)]
pub(crate) struct AppInfo {
    /// The application's URL, without a trailing slash.
    pub(crate) url: String,
    /// The paths of full-page components, by component type.
    pub(crate) pages: std::collections::HashMap<std::any::TypeId, String>,
    /// The disk temporary uploads wait on.
    pub(crate) upload_disk: Option<String>,
    /// Whether that disk is a bucket browsers upload to directly (S3, Laravel Cloud).
    pub(crate) upload_remote: bool,
    /// The extensions a temporary upload may be previewed as.
    pub(crate) preview_extensions: Vec<String>,
    /// Where previews are served from.
    pub(crate) preview_path: String,
}

pub(crate) async fn with_app<F: Future>(app: std::sync::Arc<AppInfo>, future: F) -> F::Output {
    APP.scope(app, future).await
}

pub(crate) fn with_app_sync<T>(app: std::sync::Arc<AppInfo>, work: impl FnOnce() -> T) -> T {
    APP.sync_scope(app, work)
}

pub(crate) fn app() -> Option<std::sync::Arc<AppInfo>> {
    APP.try_with(std::sync::Arc::clone).ok()
}

/// The headers and cookies of the request a component is handled in.
#[derive(Debug, Clone, Default)]
pub struct RequestInfo {
    headers: laravel::http::HeaderMap,
}

impl RequestInfo {
    /// For tests: a request with these headers and cookies.
    pub(crate) fn fake(headers: &[(String, String)], cookies: &[(String, String)]) -> Self {
        let mut map = laravel::http::HeaderMap::new();
        for (name, value) in headers {
            if let (Ok(name), Ok(value)) = (
                laravel::http::header::HeaderName::from_bytes(name.as_bytes()),
                laravel::http::header::HeaderValue::from_str(value),
            ) {
                map.insert(name, value);
            }
        }
        // A cookie set twice has its later value.
        let cookies: Vec<&(String, String)> =
            cookies.iter().enumerate().filter(|(at, (name, _))| !cookies[at + 1..].iter().any(|(later, _)| later == name)).map(|(_, cookie)| cookie).collect();
        if !cookies.is_empty() {
            let cookie = cookies.iter().map(|(name, value)| format!("{name}={value}")).collect::<Vec<_>>().join("; ");
            if let Ok(cookie) = laravel::http::header::HeaderValue::from_str(&cookie) {
                map.insert(laravel::http::header::COOKIE, cookie);
            }
        }

        Self { headers: map }
    }

    /// Takes the headers of `other` that this request does not set itself.
    pub(crate) fn inherit(&mut self, other: &Self) {
        for (name, value) in &other.headers {
            if !self.headers.contains_key(name) {
                self.headers.insert(name.clone(), value.clone());
            }
        }
    }

    /// A header's value.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.get(name).and_then(|value| value.to_str().ok())
    }

    /// A cookie's value. In the `web` group it is already decrypted.
    pub fn cookie(&self, name: &str) -> Option<String> {
        self.headers.get_all(laravel::http::header::COOKIE).iter().find_map(|header| {
            header.to_str().ok()?.split(';').find_map(|pair| {
                let (key, value) = pair.trim().split_once('=')?;
                (key == name).then(|| value.to_owned())
            })
        })
    }
}

pub(crate) async fn with_request<F: Future>(request: RequestInfo, future: F) -> F::Output {
    REQUEST.scope(request, future).await
}

/// The request being handled, or `None` outside one.
pub fn request() -> Option<RequestInfo> {
    REQUEST.try_with(Clone::clone).ok()
}

#[middleware]
pub(crate) async fn share_session(
    livewire: laravel::container::Inject<crate::Livewire>,
    request: Request,
    next: Next,
) -> Response {
    let query = request.uri().query().unwrap_or_default().to_owned();
    let route = request.current_route().map(|route| (route.uri().to_owned(), route.domain().map(str::to_owned)));
    let place = Place { origin: request.origin(), path: request.path().to_owned(), route };

    let paths = livewire.paths.clone();
    let info = RequestInfo { headers: request.headers().clone() };

    QUERY
        .scope(query, PLACE.scope(place, PATHS.scope(paths, async {
            match request.session().cloned() {
                Ok(session) => SESSION.scope(session, REQUEST.scope(info, next.run(request))).await,
                Err(_) => REQUEST.scope(info, next.run(request)).await,
            }
        })))
        .await
}

/// The session of the request being handled, or `None` outside a request of the `web` group,
/// such as in a test that drives a component directly.
pub fn session() -> Option<Session> {
    SESSION.try_with(Session::clone).ok()
}

/// The query string of the request being handled, or an empty one outside a request of the
/// `web` group.
pub(crate) fn query() -> String {
    QUERY.try_with(String::clone).unwrap_or_default()
}

/// The origin and path of the request being handled, or `None` outside a request of the `web`
/// group.
pub(crate) fn place() -> Option<Place> {
    PLACE.try_with(Clone::clone).ok()
}

/// Where the application's Livewire endpoints are; the defaults outside a request.
pub(crate) fn paths() -> crate::config::Paths {
    PATHS.try_with(Clone::clone).unwrap_or_default()
}
