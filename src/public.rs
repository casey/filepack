use {
  super::*,
  axum::{extract::FromRequestParts, http::request::Parts},
  std::convert::Infallible,
};

pub(crate) struct Public;

impl<S: Send + Sync> FromRequestParts<S> for Public {
  type Rejection = Infallible;

  async fn from_request_parts(_parts: &mut Parts, _state: &S) -> Result<Self, Infallible> {
    Ok(Self)
  }
}

impl Describe for Public {
  fn describe(endpoint: &mut reference::Endpoint, _registry: &mut deco::Registry) {
    endpoint.public = true;
  }
}
