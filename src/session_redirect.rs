use {super::*, axum::response::Redirect};

pub(crate) struct SessionRedirect(pub(crate) Session);

impl IntoResponse for SessionRedirect {
  fn into_response(self) -> Response {
    ([(header::SET_COOKIE, self.0.header())], Redirect::to("/")).into_response()
  }
}

impl Describe for SessionRedirect {
  fn describe(endpoint: &mut reference::Endpoint, _registry: &mut deco::Registry) {
    endpoint.response = Some(reference::Response::Redirect);
  }
}
