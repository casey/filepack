use {super::*, axum::extract::FromRequestParts};

pub(crate) struct Admin;

impl<S: Send + Sync> FromRequestParts<S> for Admin {
  type Rejection = ServerError;

  async fn from_request_parts(parts: &mut Parts, state: &S) -> ServerResult<Self> {
    let authenticated = Authenticated::from_request_parts(parts, state).await?;

    ensure!(
      matches!(*authenticated, Principal::Admin),
      server_error::AdminRequired,
    );

    Ok(Self)
  }
}

impl Describe for Admin {
  fn describe(endpoint: &mut crate::reference::Endpoint, registry: &mut deco::Registry) {
    Authenticated::describe(endpoint, registry);
    endpoint.admin = true;
  }
}
