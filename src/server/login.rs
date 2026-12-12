use {
  super::*,
  axum::{extract::FromRequestParts, http::request::Parts, response::Redirect},
};

#[derive(Clone)]
pub(crate) struct Login {
  pub(crate) session: Session,
  pub(crate) user: User,
  pub(crate) username: Username,
}

impl<S: Send + Sync> FromRequestParts<S> for Login {
  type Rejection = Redirect;

  async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Redirect> {
    parts
      .extensions
      .get::<Self>()
      .cloned()
      .ok_or_else(|| Redirect::to("/login"))
  }
}

impl Describe for Login {
  fn describe(_endpoint: &mut crate::reference::Endpoint, _registry: &mut deco::Registry) {}
}
