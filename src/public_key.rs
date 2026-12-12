use super::*;

const DESCRIPTION: &str = "Ed25519 public key.

Must use the canonical encoding and be of order ℓ, meaning that it must not be \
a small-order point and must be torsion-free.";

#[derive(Clone, Copy, Debug, DeserializeFromStr, Eq, PartialEq, SerializeDisplay)]
pub struct PublicKey(ed25519_dalek::VerifyingKey);

impl PublicKey {
  pub(crate) const LEN: usize = ed25519_dalek::PUBLIC_KEY_LENGTH;

  pub(crate) fn from_bytes(bytes: PublicKeyBytes) -> Result<Self, PublicKeyError> {
    let key =
      ed25519_dalek::VerifyingKey::from_bytes(&bytes).context(public_key_error::Invalid {
        key: InvalidPublicKey(bytes),
      })?;

    ensure! {
      key.to_edwards().compress().to_bytes() == bytes,
      public_key_error::NonCanonical { key: InvalidPublicKey(bytes) },
    }

    ensure! {
      !key.is_weak(),
      public_key_error::Weak { key: InvalidPublicKey(bytes) },
    }

    ensure! {
      key.to_edwards().is_torsion_free(),
      public_key_error::MixedOrder { key: InvalidPublicKey(bytes) },
    }

    Ok(Self(key))
  }

  #[cfg(test)]
  pub(crate) fn inner(&self) -> ed25519_dalek::VerifyingKey {
    self.0
  }

  pub(crate) fn load(path: &Utf8Path) -> Result<Self> {
    let public_key = filesystem::read_to_string_opt(path)?
      .ok_or_else(|| error::PublicKeyNotFound { path }.build())?;

    let public_key = public_key
      .trim()
      .parse::<Self>()
      .context(error::PublicKeyLoad { path })?;

    Ok(public_key)
  }

  pub(crate) fn pattern() -> &'static str {
    re::pattern(&re::PUBLIC_KEY)
  }

  pub(crate) fn to_bytes(self) -> PublicKeyBytes {
    self.0.to_bytes()
  }

  pub(crate) fn verify(
    self,
    message: &[u8],
    signature: Ed25519Signature,
  ) -> Result<(), ed25519_dalek::SignatureError> {
    self.0.verify_strict(message, &signature.inner())
  }
}

impl From<&PrivateKey> for PublicKey {
  fn from(private_key: &PrivateKey) -> Self {
    Self(private_key.inner_secret().verifying_key())
  }
}

impl FromStr for PublicKey {
  type Err = HexError;

  fn from_str(key: &str) -> Result<Self, Self::Err> {
    Self::parse(key)
  }
}

impl Decode<'_> for PublicKey {
  fn decode(decoder: &mut Decoder) -> DecodeResult<Self> {
    Ok(Self::from_bytes(decoder.byte_array()?).context(malformed_error::PublicKey)?)
  }
}

impl Display for PublicKey {
  fn fmt(&self, f: &mut Formatter) -> fmt::Result {
    self.format(f)
  }
}

impl Encode for PublicKey {
  fn deco_schema(registry: &mut deco::Registry) -> String {
    deco::Schema::Wrapper {
      description: DESCRIPTION.into(),
      inner: PublicKeyBytes::deco_schema(registry),
    }
    .register("PublicKey", registry)
  }

  fn encode(&self, encoder: &mut Encoder) {
    encoder.bytes(self.0.as_bytes());
  }
}

impl Hex for PublicKey {
  const EXAMPLE: &'static str =
    "public13b6a27bcceb6a42d62a3a8d02a6f0d73653215771de243a63ac048a18b59da29";
  const EXAMPLE_DESCRIPTION: &'static str = "Public key derived from the all-zero private key.";
  const TAG: Tag = Tag::Public;
}

impl Ord for PublicKey {
  fn cmp(&self, other: &Self) -> Ordering {
    self.0.as_bytes().cmp(other.0.as_bytes())
  }
}

impl PartialOrd for PublicKey {
  fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
    Some(self.cmp(other))
  }
}

impl json::Json for PublicKey {
  fn json_schema(registry: &mut json::Registry) -> String {
    json::Schema::Hex {
      description: DESCRIPTION.into(),
      tag: Tag::Public,
    }
    .register("PublicKey", registry)
  }
}

impl PathExtractor for PublicKey {
  fn parameters() -> Vec<reference::Parameter> {
    vec![reference::Parameter::PublicKey]
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn example() {
    assert_eq!(
      PrivateKey::zero().public_key().to_string(),
      PublicKey::EXAMPLE,
    );
  }

  #[test]
  fn mixed_order_public_keys_are_forbidden() {
    const MIXED_ORDER_PUBLIC_KEY: &str =
      "public198519eadf35b995233b51b5cd23e9cc5a28b639b5a4af0ec903cb960d81b7819";

    assert_matches!(
      MIXED_ORDER_PUBLIC_KEY.parse::<PublicKey>().unwrap_err(),
      HexError::Decode {
        source: DecodeError::Malformed(MalformedError::PublicKey {
          source: PublicKeyError::MixedOrder { key },
        }),
        tag: Tag::Public,
      } if key.to_string() == MIXED_ORDER_PUBLIC_KEY,
    );
  }

  #[test]
  fn non_canonical_public_keys_are_forbidden() {
    const NON_CANONICAL_PUBLIC_KEY: &str =
      "public1f0ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f";

    assert_matches!(
      NON_CANONICAL_PUBLIC_KEY.parse::<PublicKey>().unwrap_err(),
      HexError::Decode {
        source: DecodeError::Malformed(MalformedError::PublicKey {
          source: PublicKeyError::NonCanonical { key },
        }),
        tag: Tag::Public,
      } if key.to_string() == NON_CANONICAL_PUBLIC_KEY,
    );

    format!("public11a{}", "0".repeat(62))
      .parse::<PublicKey>()
      .unwrap();
  }

  #[test]
  fn parse() {
    let key = PrivateKey::generate().public_key();
    assert_eq!(key.to_string().parse::<PublicKey>().unwrap(), key);
  }

  #[test]
  fn pattern() {
    let pattern = PublicKey::pattern().parse::<Regex>().unwrap();
    assert!(pattern.is_match(PublicKey::EXAMPLE));
    assert!(!pattern.is_match(&PublicKey::EXAMPLE[1..]));
    assert!(!pattern.is_match(&PublicKey::EXAMPLE.to_uppercase()));
  }

  #[test]
  fn weak_public_keys_are_forbidden() {
    assert_matches!(
      test::WEAK_PUBLIC_KEY.parse::<PublicKey>().unwrap_err(),
      HexError::Decode {
        source: DecodeError::Malformed(MalformedError::PublicKey {
          source: PublicKeyError::Weak { key },
        }),
        tag: Tag::Public,
      } if key.to_string() == test::WEAK_PUBLIC_KEY,
    );
  }

  #[test]
  fn whitespace_is_not_trimmed_when_parsing_from_string() {
    format!(" {}", PublicKey::EXAMPLE)
      .parse::<PublicKey>()
      .unwrap_err();
  }

  #[test]
  fn whitespace_is_trimmed_when_loading_from_disk() {
    let (_dir, path) = tempdir();

    let path = path.join("key");

    filesystem::write(&path, format!(" \t{}\n", PublicKey::EXAMPLE)).unwrap();

    assert_eq!(
      PublicKey::load(&path).unwrap().to_string(),
      PublicKey::EXAMPLE,
    );
  }
}
