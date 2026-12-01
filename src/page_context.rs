use {
  super::*,
  axum::{extract::FromRequestParts, http::request::Parts},
  subcommand::serve::ServerConfig,
};

#[derive(Default)]
pub struct PageContext {
  pub(crate) base: Option<Url>,
  pub(crate) logged_in: bool,
}

impl PageContext {
  pub fn new() -> Self {
    Self::default()
  }
}

impl<S: Send + Sync> FromRequestParts<S> for PageContext {
  type Rejection = !;

  async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, !> {
    Ok(Self {
      base: parts
        .extensions
        .get::<Arc<ServerConfig>>()
        .unwrap()
        .url
        .clone(),
      logged_in: parts.extensions.get::<Session>().is_some(),
    })
  }
}

impl Describe for PageContext {
  fn describe(_endpoint: &mut reference::Endpoint, _registry: &mut deco::Registry) {}
}
