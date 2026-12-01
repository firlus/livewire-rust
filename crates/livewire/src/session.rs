//! Gives components the request's session.
//!
//! Handlers get the session as an argument, but a component's methods run inside Livewire's
//! update handler and can't ask for one. A middleware in the `web` group makes the session
//! available to everything that runs in the request, where [`session`] finds it.

use laravel::http::{Next, Request, Response, middleware};
use laravel::session::Session;

tokio::task_local! {
    static SESSION: Session;
}

#[middleware]
pub(crate) async fn share_session(request: Request, next: Next) -> Response {
    match request.session().cloned() {
        Ok(session) => SESSION.scope(session, next.run(request)).await,
        Err(_) => next.run(request).await,
    }
}

/// The session of the request being handled, or `None` outside a request of the `web` group,
/// such as in a test that drives a component directly.
pub fn session() -> Option<Session> {
    SESSION.try_with(Session::clone).ok()
}
