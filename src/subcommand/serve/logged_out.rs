use {super::*, axum::extract::FromRequestParts};

pub(crate) struct LoggedOut;

impl<S: Send + Sync> FromRequestParts<S> for LoggedOut {
  type Rejection = PageError;

  async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, PageError> {
    ensure!(
      parts.extensions.get::<Login>().is_none(),
      server_error::LoggedIn,
    );

    Ok(Self)
  }
}

impl Describe for LoggedOut {
  fn describe(_endpoint: &mut crate::reference::Endpoint, _registry: &mut deco::Registry) {}
}
