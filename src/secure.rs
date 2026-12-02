use {
  super::*,
  axum::{extract::FromRequestParts, http::request::Parts},
  std::marker::PhantomData,
  subcommand::serve::ServerConfig,
};

pub(crate) struct Secure<E = PageError>(Url, PhantomData<E>);

impl<E> Deref for Secure<E> {
  type Target = Url;

  fn deref(&self) -> &Url {
    &self.0
  }
}

impl<S: Send + Sync, E: From<ServerError> + IntoResponse> FromRequestParts<S> for Secure<E> {
  type Rejection = E;

  async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, E> {
    Ok(Self(
      parts
        .extensions
        .get::<Arc<ServerConfig>>()
        .unwrap()
        .secure_url()?
        .clone(),
      PhantomData,
    ))
  }
}

impl<E> Describe for Secure<E> {
  fn describe(endpoint: &mut reference::Endpoint, _registry: &mut deco::Registry) {
    endpoint.secure = true;
  }
}
