use super::*;

pub(crate) struct SessionRedirect(pub(crate) Session);

impl IntoResponse for SessionRedirect {
  fn into_response(self) -> Response {
    ([(header::SET_COOKIE, self.0.set())], Redirect::to("/")).into_response()
  }
}

impl Describe for SessionRedirect {
  fn describe(endpoint: &mut crate::reference::Endpoint, _registry: &mut deco::Registry) {
    endpoint.response = Some(crate::reference::Response::Redirect);
  }
}
