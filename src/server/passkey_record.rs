use super::*;

/// Passkey record.
#[derive(Debug, Decode, Encode, PartialEq)]
pub(crate) struct PasskeyRecord {
  /// P-256 public key.
  #[n(1)]
  pub(crate) key: CredentialKey,
  /// User the passkey belongs to.
  #[n(2)]
  pub(crate) user: User,
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn encoding() {
    assert_encoding(PasskeyRecord {
      key: CredentialKey::Es256 { key: [0; 65] },
      user: User(0),
    });
  }
}
