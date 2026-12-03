use super::*;

pub(crate) use self::{
  assertion::Assertion, challenge::Challenge, credential_id::CredentialId,
  credential_key::CredentialKey,
};

#[cfg(test)]
pub(crate) use self::authenticator::Authenticator;

mod assertion;
#[cfg(test)]
mod authenticator;
mod challenge;
mod credential_id;
mod credential_key;

/// Passkey credential ID and public key.
#[derive(Debug, DeserializeFromStr, Json, PartialEq)]
#[json(string)]
pub(crate) struct Passkey {
  pub(crate) id: CredentialId,
  pub(crate) key: CredentialKey,
}

impl Passkey {
  const ES256: i64 = -7;
  pub(crate) const ES256_SPKI_PREFIX: [u8; 26] = [
    0x30, 0x59, 0x30, 0x13, 0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01, 0x06, 0x08, 0x2a,
    0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07, 0x03, 0x42, 0x00,
  ];
  const RS256: i64 = -257;
  pub(crate) const RS256_SPKI_PREFIX: [u8; 24] = [
    0x30, 0x82, 0x01, 0x22, 0x30, 0x0d, 0x06, 0x09, 0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01,
    0x01, 0x05, 0x00, 0x03, 0x82, 0x01, 0x0f, 0x00,
  ];

  pub(crate) fn options(invite: Invite, url: &Url) -> serde_json::Value {
    json!({
      "authenticatorSelection": {
        "residentKey": "required",
        "userVerification": "required",
      },
      "challenge": Base64::encode([0; 16]),
      "pubKeyCredParams": [
        {"alg": Self::ES256, "type": "public-key"},
        {"alg": Self::RS256, "type": "public-key"},
      ],
      "rp": {"id": url.host_str(), "name": "Filepack"},
      "user": {"id": Base64::encode(invite.hash().as_bytes())},
    })
  }
}

impl FromStr for Passkey {
  type Err = PasskeyError;

  fn from_str(s: &str) -> Result<Self, Self::Err> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Credential {
      raw_id: Base64,
      response: Response,
    }

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Response {
      public_key: Base64,
      public_key_algorithm: i64,
    }

    let Credential {
      raw_id: Base64(id),
      response:
        Response {
          public_key: Base64(key),
          public_key_algorithm: algorithm,
        },
    } = serde_json::from_str(s).context(passkey_error::Parse)?;

    ensure!(id.len() <= CredentialId::MAX_LEN, passkey_error::IdLength);

    let key = match algorithm {
      Self::ES256 => key
        .strip_prefix(&Self::ES256_SPKI_PREFIX)
        .and_then(|key| key.try_into().ok())
        .map(|key| CredentialKey::Es256 { key }),
      Self::RS256 => key
        .strip_prefix(&Self::RS256_SPKI_PREFIX)
        .and_then(|key| key.try_into().ok())
        .map(|key| CredentialKey::Rs256 { key }),
      _ => return passkey_error::Algorithm { algorithm }.fail(),
    }
    .context(passkey_error::Key)?;

    Ok(Self {
      id: CredentialId(id),
      key,
    })
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn from_str() {
    for authenticator in [Authenticator::new(b"foo"), Authenticator::rs256(b"foo")] {
      assert_eq!(
        authenticator.registration().parse::<Passkey>().unwrap(),
        authenticator.passkey(),
      );
    }
  }

  #[test]
  fn from_str_errors() {
    #[track_caller]
    fn case(id: &[u8], key: &[u8], algorithm: i64, expected: &str) {
      assert_eq!(
        json!({
          "rawId": Base64::encode(id),
          "response": {
            "publicKey": Base64::encode(key),
            "publicKeyAlgorithm": algorithm,
          },
        })
        .to_string()
        .parse::<Passkey>()
        .unwrap_err()
        .to_string(),
        expected,
      );
    }

    assert_eq!(
      "foo".parse::<Passkey>().unwrap_err().to_string(),
      "invalid passkey credential: expected ident at line 1 column 2",
    );

    case(
      &[0; 1024],
      &[],
      -7,
      "passkey credential ID longer than 1023 bytes",
    );

    case(b"foo", &[], -8, "passkey algorithm -8 not supported");

    case(b"foo", b"bar", -7, "invalid passkey public key");

    case(b"foo", b"bar", -257, "invalid passkey public key");
  }

  #[test]
  fn options() {
    assert_eq!(
      Passkey::options(
        Invite::EXAMPLE.parse().unwrap(),
        &"https://foo".parse().unwrap(),
      ),
      json!({
        "authenticatorSelection": {
          "residentKey": "required",
          "userVerification": "required",
        },
        "challenge": "AAAAAAAAAAAAAAAAAAAAAA",
        "pubKeyCredParams": [
          {"alg": -7, "type": "public-key"},
          {"alg": -257, "type": "public-key"},
        ],
        "rp": {"id": "foo", "name": "Filepack"},
        "user": {"id": "5XLf-CMEcAuFalVaw6RVjQ3zZGo3J4FlACcKk8ZqrB4"},
      }),
    );
  }
}
