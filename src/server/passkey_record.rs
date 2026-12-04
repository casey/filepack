use super::*;

/// Passkey record.
#[derive(Debug, Decode, Encode, PartialEq)]
pub(crate) struct PasskeyRecord {
  /// Public key.
  #[n(1)]
  pub(crate) key: passkey::CredentialKey,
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
      key: passkey::CredentialKey::Es256 { key: [0; 65] },
      user: User(1),
    });
  }
}
