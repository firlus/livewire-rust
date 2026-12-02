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
    /// The request's origin (scheme and host) and its path.
    static PLACE: (String, String);
}

#[middleware]
pub(crate) async fn share_session(request: Request, next: Next) -> Response {
    let query = request.uri().query().unwrap_or_default().to_owned();
    let place = (request.origin(), request.path().to_owned());

    QUERY
        .scope(query, PLACE.scope(place, async {
            match request.session().cloned() {
                Ok(session) => SESSION.scope(session, next.run(request)).await,
                Err(_) => next.run(request).await,
            }
        }))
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
pub(crate) fn place() -> Option<(String, String)> {
    PLACE.try_with(Clone::clone).ok()
}
