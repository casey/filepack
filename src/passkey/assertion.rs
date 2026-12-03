use {
  super::*,
  ring::{
    digest::{SHA256, digest},
    signature::{ECDSA_P256_SHA256_ASN1, RSA_PKCS1_2048_8192_SHA256, UnparsedPublicKey},
  },
};

/// WebAuthn authentication response.
#[derive(Debug, DeserializeFromStr, Json)]
#[json(string)]
pub(crate) struct Assertion {
  pub(crate) authenticator_data: Vec<u8>,
  pub(crate) challenge: Challenge,
  pub(crate) client_data: Vec<u8>,
  pub(crate) id: CredentialId,
  pub(crate) origin: String,
  pub(crate) signature: Vec<u8>,
  pub(crate) ty: String,
}

impl Assertion {
  pub(crate) const VERIFIED: u8 = 0b101;

  pub(crate) fn options(challenge: &Challenge, url: &Url) -> serde_json::Value {
    json!({
      "challenge": challenge.to_string(),
      "rpId": url.host_str(),
      "userVerification": "required",
    })
  }

  pub(crate) fn verify(&self, key: &CredentialKey, url: &Url) -> Result<(), PasskeyError> {
    ensure!(
      self.ty == "webauthn.get",
      passkey_error::Type {
        ty: self.ty.clone(),
      },
    );

    let origin = url.origin().ascii_serialization();

    ensure!(
      self.origin == origin,
      passkey_error::Origin {
        actual: self.origin.clone(),
        expected: origin,
      },
    );

    let relying_party = digest(
      &SHA256,
      url
        .host_str()
        .context(passkey_error::RelyingParty)?
        .as_bytes(),
    );

    ensure!(
      self.authenticator_data.get(..32) == Some(relying_party.as_ref()),
      passkey_error::RelyingParty,
    );

    ensure!(
      self
        .authenticator_data
        .get(32)
        .is_some_and(|flags| flags & Self::VERIFIED == Self::VERIFIED),
      passkey_error::Unverified,
    );

    let mut message = self.authenticator_data.clone();
    message.extend_from_slice(digest(&SHA256, &self.client_data).as_ref());

    match key {
      CredentialKey::Es256 { key } => {
        UnparsedPublicKey::new(&ECDSA_P256_SHA256_ASN1, key).verify(&message, &self.signature)
      }
      CredentialKey::Rs256 { key } => {
        UnparsedPublicKey::new(&RSA_PKCS1_2048_8192_SHA256, key).verify(&message, &self.signature)
      }
    }
    .ok()
    .context(passkey_error::SignatureInvalid)
  }
}

impl FromStr for Assertion {
  type Err = PasskeyError;

  fn from_str(s: &str) -> Result<Self, Self::Err> {
    #[derive(Deserialize)]
    struct ClientData {
      challenge: Challenge,
      origin: String,
      #[serde(rename = "type")]
      ty: String,
    }

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Credential {
      raw_id: Base64,
      response: Response,
    }

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Response {
      authenticator_data: Base64,
      #[serde(rename = "clientDataJSON")]
      client_data: Base64,
      signature: Base64,
    }

    let Credential {
      raw_id: Base64(id),
      response:
        Response {
          authenticator_data: Base64(authenticator_data),
          client_data: Base64(client_data),
          signature: Base64(signature),
        },
    } = serde_json::from_str(s).context(passkey_error::Parse)?;

    let ClientData {
      challenge,
      origin,
      ty,
    } = serde_json::from_slice(&client_data).context(passkey_error::Parse)?;

    Ok(Self {
      authenticator_data,
      challenge,
      client_data,
      id: CredentialId(id),
      origin,
      signature,
      ty,
    })
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn from_str_errors() {
    assert_eq!(
      "foo".parse::<Assertion>().unwrap_err().to_string(),
      "invalid passkey credential: expected ident at line 1 column 2",
    );

    assert_eq!(
      json!({
        "rawId": "",
        "response": {"authenticatorData": "", "clientDataJSON": "", "signature": ""},
      })
      .to_string()
      .parse::<Assertion>()
      .unwrap_err()
      .to_string(),
      "invalid passkey credential: EOF while parsing a value at line 1 column 0",
    );
  }

  #[test]
  fn options() {
    let challenge = Challenge::generate();

    assert_eq!(
      Assertion::options(&challenge, &"https://foo".parse().unwrap()),
      json!({
        "challenge": challenge.to_string(),
        "rpId": "foo",
        "userVerification": "required",
      }),
    );
  }

  #[test]
  fn verify() {
    #[track_caller]
    fn case(flags: u8, origin: &str, relying_party: &str, ty: &str, expected: &str) {
      let authenticator = Authenticator::new(b"foo");

      assert_eq!(
        authenticator
          .assertion(&Challenge::generate(), flags, origin, relying_party, ty)
          .parse::<Assertion>()
          .unwrap()
          .verify(
            &authenticator.passkey().key,
            &"https://foo".parse().unwrap()
          )
          .map_err(|err| err.to_string()),
        if expected.is_empty() {
          Ok(())
        } else {
          Err(expected.into())
        },
      );
    }

    case(
      Assertion::VERIFIED,
      "https://foo",
      "foo",
      "webauthn.get",
      "",
    );

    case(
      Assertion::VERIFIED,
      "https://foo",
      "foo",
      "webauthn.create",
      "unexpected passkey credential type `webauthn.create`",
    );

    case(
      Assertion::VERIFIED,
      "https://bar",
      "foo",
      "webauthn.get",
      "passkey origin `https://bar` does not match `https://foo`",
    );

    case(
      Assertion::VERIFIED,
      "https://foo",
      "bar",
      "webauthn.get",
      "passkey relying party does not match server",
    );

    case(
      0b001,
      "https://foo",
      "foo",
      "webauthn.get",
      "passkey did not verify user",
    );
  }

  #[test]
  fn verify_rs256() {
    let authenticator = Authenticator::rs256(b"foo");

    let url = "https://foo".parse::<Url>().unwrap();

    authenticator
      .login(&Challenge::generate(), &url)
      .parse::<Assertion>()
      .unwrap()
      .verify(&authenticator.passkey().key, &url)
      .unwrap();
  }

  #[test]
  fn verify_signature() {
    let url = "https://foo".parse::<Url>().unwrap();

    assert_eq!(
      Authenticator::new(b"foo")
        .login(&Challenge::generate(), &url)
        .parse::<Assertion>()
        .unwrap()
        .verify(&Authenticator::new(b"foo").passkey().key, &url)
        .unwrap_err()
        .to_string(),
      "invalid passkey signature",
    );
  }
}
