use super::*;

/// P-256 public key.
#[derive(Clone, Copy, Debug, Decode, Encode, PartialEq)]
#[deco(transparent)]
pub(crate) struct CredentialKey(pub(crate) [u8; Self::LEN]);

impl CredentialKey {
  pub(crate) const LEN: usize = 65;
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn encoding() {
    assert_encoding(CredentialKey([0; CredentialKey::LEN]));
  }
}
