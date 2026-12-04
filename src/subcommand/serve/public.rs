use {super::*, axum::extract::FromRequestParts};

pub(crate) struct Public;

impl<S: Send + Sync> FromRequestParts<S> for Public {
  type Rejection = !;

  async fn from_request_parts(_parts: &mut Parts, _state: &S) -> Result<Self, !> {
    Ok(Self)
  }
}

impl Describe for Public {
  fn describe(endpoint: &mut crate::reference::Endpoint, _registry: &mut deco::Registry) {
    endpoint.public = true;
  }
}
