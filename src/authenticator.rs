use {
  super::*,
  ring::{
    digest::{SHA256, digest},
    rand::SystemRandom,
    signature::{ECDSA_P256_SHA256_ASN1_SIGNING, EcdsaKeyPair, KeyPair},
  },
};

pub(crate) struct Authenticator {
  id: Vec<u8>,
  key_pair: EcdsaKeyPair,
  rng: SystemRandom,
}

impl Authenticator {
  pub(crate) fn assertion(
    &self,
    challenge: &Challenge,
    flags: u8,
    origin: &str,
    relying_party: &str,
    ty: &str,
  ) -> String {
    let client_data = serde_json::json!({
      "challenge": challenge.to_string(),
      "origin": origin,
      "type": ty,
    })
    .to_string();

    let mut authenticator_data = digest(&SHA256, relying_party.as_bytes()).as_ref().to_vec();
    authenticator_data.push(flags);
    authenticator_data.extend_from_slice(&[0; 4]);

    let mut message = authenticator_data.clone();
    message.extend_from_slice(digest(&SHA256, client_data.as_bytes()).as_ref());

    serde_json::json!({
      "rawId": Base64::encode(&self.id),
      "response": {
        "authenticatorData": Base64::encode(&authenticator_data),
        "clientDataJSON": Base64::encode(&client_data),
        "signature": Base64::encode(self.key_pair.sign(&self.rng, &message).unwrap()),
      },
    })
    .to_string()
  }

  pub(crate) fn login(&self, challenge: &Challenge, url: &Url) -> String {
    self.assertion(
      challenge,
      Assertion::VERIFIED,
      &url.origin().ascii_serialization(),
      url.host_str().unwrap(),
      "webauthn.get",
    )
  }

  pub(crate) fn new(id: &[u8]) -> Self {
    let rng = SystemRandom::new();

    let pkcs8 = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &rng).unwrap();

    Self {
      id: id.into(),
      key_pair: EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, pkcs8.as_ref(), &rng)
        .unwrap(),
      rng,
    }
  }

  pub(crate) fn passkey(&self) -> Passkey {
    Passkey {
      id: CredentialId(self.id.clone()),
      key: CredentialKey(self.key_pair.public_key().as_ref().try_into().unwrap()),
    }
  }

  pub(crate) fn registration(&self) -> String {
    let mut key = Passkey::SPKI_PREFIX.to_vec();
    key.extend_from_slice(self.key_pair.public_key().as_ref());

    serde_json::json!({
      "rawId": Base64::encode(&self.id),
      "response": {
        "publicKey": Base64::encode(key),
        "publicKeyAlgorithm": -7,
      },
    })
    .to_string()
  }
}
