use {
  super::*,
  axum::{extract::FromRequestParts, http::request::Parts},
};

pub(crate) struct LoggedOut;

impl<S: Send + Sync> FromRequestParts<S> for LoggedOut {
  type Rejection = PageError;

  async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, PageError> {
    ensure!(
      parts.extensions.get::<Session>().is_none(),
      server_error::LoggedIn,
    );

    Ok(Self)
  }
}

impl Describe for LoggedOut {
  fn describe(_endpoint: &mut reference::Endpoint, _registry: &mut deco::Registry) {}
}
