use {
  super::*,
  ring::{
    digest::{SHA256, digest},
    rand::SystemRandom,
    signature::{
      ECDSA_P256_SHA256_ASN1_SIGNING, EcdsaKeyPair, KeyPair, RSA_PKCS1_SHA256, RsaKeyPair,
    },
  },
};

pub(crate) struct Authenticator {
  id: Vec<u8>,
  key: Key,
  rng: SystemRandom,
}

enum Key {
  Es256(EcdsaKeyPair),
  Rs256(RsaKeyPair),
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
    let client_data = json!({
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

    json!({
      "rawId": Base64::encode(&self.id),
      "response": {
        "authenticatorData": Base64::encode(&authenticator_data),
        "clientDataJSON": Base64::encode(&client_data),
        "signature": Base64::encode(self.sign(&message)),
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
      key: Key::Es256(
        EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, pkcs8.as_ref(), &rng).unwrap(),
      ),
      rng,
    }
  }

  pub(crate) fn passkey(&self) -> Passkey {
    Passkey {
      id: CredentialId(self.id.clone()),
      key: match &self.key {
        Key::Es256(key_pair) => CredentialKey::Es256 {
          key: key_pair.public_key().as_ref().try_into().unwrap(),
        },
        Key::Rs256(key_pair) => CredentialKey::Rs256 {
          key: key_pair.public_key().as_ref().try_into().unwrap(),
        },
      },
    }
  }

  pub(crate) fn registration(&self) -> String {
    let (algorithm, key) = match self.passkey().key {
      CredentialKey::Es256 { key } => (-7, [&Passkey::ES256_SPKI_PREFIX[..], &key].concat()),
      CredentialKey::Rs256 { key } => (-257, [&Passkey::RS256_SPKI_PREFIX[..], &key].concat()),
    };

    json!({
      "rawId": Base64::encode(&self.id),
      "response": {
        "publicKey": Base64::encode(key),
        "publicKeyAlgorithm": algorithm,
      },
    })
    .to_string()
  }

  pub(crate) fn rs256(id: &[u8]) -> Self {
    Self {
      id: id.into(),
      key: Key::Rs256(RsaKeyPair::from_pkcs8(include_bytes!("authenticator.p8")).unwrap()),
      rng: SystemRandom::new(),
    }
  }

  fn sign(&self, message: &[u8]) -> Vec<u8> {
    match &self.key {
      Key::Es256(key_pair) => key_pair.sign(&self.rng, message).unwrap().as_ref().to_vec(),
      Key::Rs256(key_pair) => {
        let mut signature = vec![0; key_pair.public().modulus_len()];

        key_pair
          .sign(&RSA_PKCS1_SHA256, &self.rng, message, &mut signature)
          .unwrap();

        signature
      }
    }
  }
}
