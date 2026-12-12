use {
  super::*,
  axum::{
    RequestPartsExt,
    extract::{FromRequestParts, OriginalUri},
    http::uri::PathAndQuery,
  },
  axum_extra::{
    TypedHeader,
    headers::{Authorization, authorization::Bearer},
  },
};

pub(crate) struct Authenticated(Principal);

impl Deref for Authenticated {
  type Target = Principal;

  fn deref(&self) -> &Principal {
    &self.0
  }
}

impl Authenticated {
  pub(crate) async fn verify(parts: &mut Parts, domain: &Domain, key: PublicKey) -> ServerResult {
    let TypedHeader(Authorization(bearer)) = parts
      .extract::<TypedHeader<Authorization<Bearer>>>()
      .await
      .map_err(|err| {
        if err.is_missing() {
          ServerError::AuthorizationMissing
        } else {
          ServerError::AuthorizationMalformed
        }
      })?;

    let Ok(uri) = parts.extract::<OriginalUri>().await;

    Claims::verify(
      key,
      domain,
      &parts.method,
      now().context(server_error::Time)?,
      uri.path_and_query().map_or("/", PathAndQuery::as_str),
      bearer.token(),
    )
    .context(server_error::AuthorizationInvalid)?;

    Ok(())
  }
}

impl<S: Send + Sync> FromRequestParts<S> for Authenticated {
  type Rejection = ServerError;

  async fn from_request_parts(parts: &mut Parts, _state: &S) -> ServerResult<Self> {
    let write_config = parts.extensions.get::<Arc<WriteConfig>>().cloned().unwrap();

    match write_config.as_ref() {
      WriteConfig::Admin { domain, key } => Self::verify(parts, domain, *key).await?,
      WriteConfig::Forbidden => return Err(ServerError::WriteForbidden),
      WriteConfig::Unrestricted => {}
    }

    Ok(Self(Principal::Admin))
  }
}

impl Describe for Authenticated {
  fn describe(endpoint: &mut crate::reference::Endpoint, _registry: &mut deco::Registry) {
    endpoint.authenticated = true;
  }
}
