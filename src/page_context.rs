use {
  super::*,
  axum::{extract::FromRequestParts, http::request::Parts},
  server::Login,
  subcommand::serve::ServerConfig,
};

#[derive(Default)]
pub struct PageContext {
  pub(crate) base: Option<Url>,
  pub(crate) copyright: bool,
  pub(crate) username: Option<Username>,
  pub(crate) users: bool,
}

impl PageContext {
  pub fn new() -> Self {
    Self::default()
  }
}

impl<S: Send + Sync> FromRequestParts<S> for PageContext {
  type Rejection = !;

  async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, !> {
    let server_config = parts.extensions.get::<Arc<ServerConfig>>().unwrap();

    Ok(Self {
      base: server_config.url.clone(),
      copyright: server_config.copyright.is_some(),
      username: parts
        .extensions
        .get::<Login>()
        .map(|login| login.username.clone()),
      users: parts.extensions.get::<Arc<Server>>().unwrap().has_users(),
    })
  }
}

impl Describe for PageContext {
  fn describe(_endpoint: &mut reference::Endpoint, _registry: &mut deco::Registry) {}
}
