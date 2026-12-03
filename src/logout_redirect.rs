use {super::*, axum::response::Redirect};

pub(crate) struct LogoutRedirect;

impl IntoResponse for LogoutRedirect {
  fn into_response(self) -> Response {
    (
      [(header::SET_COOKIE, Session::expire())],
      Redirect::to("/login"),
    )
      .into_response()
  }
}

impl Describe for LogoutRedirect {
  fn describe(endpoint: &mut reference::Endpoint, _registry: &mut deco::Registry) {
    endpoint.response = Some(reference::Response::Redirect);
  }
}
