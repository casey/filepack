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
  pub(crate) async fn principal(
    parts: &mut Parts,
    domain: &Domain,
    admin: PublicKey,
  ) -> ServerResult<Principal> {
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

    let signer = Claims::verify(
      domain,
      &parts.method,
      now().context(server_error::Time)?,
      uri.path_and_query().map_or("/", PathAndQuery::as_str),
      bearer.token(),
    )
    .context(server_error::AuthorizationInvalid)?;

    if signer == admin {
      return Ok(Principal::Admin);
    }

    let server = parts.extensions.get::<Arc<Server>>().cloned().unwrap();

    let user =
      block_in_place(|| server.user(signer))?.ok_or(ServerError::AuthorizationInvalid {
        source: TokenError::Signer { signer },
      })?;

    Ok(Principal::User(user))
  }
}

impl<S: Send + Sync> FromRequestParts<S> for Authenticated {
  type Rejection = ServerError;

  async fn from_request_parts(parts: &mut Parts, _state: &S) -> ServerResult<Self> {
    let write_config = parts.extensions.get::<Arc<WriteConfig>>().cloned().unwrap();

    let principal = match write_config.as_ref() {
      WriteConfig::Admin { domain, key } => Self::principal(parts, domain, *key).await?,
      WriteConfig::Forbidden => return Err(ServerError::WriteForbidden),
      WriteConfig::Unrestricted => Principal::Admin,
    };

    Ok(Self(principal))
  }
}

impl Describe for Authenticated {
  fn describe(endpoint: &mut crate::reference::Endpoint, _registry: &mut deco::Registry) {
    endpoint.authenticated = true;
  }
}
