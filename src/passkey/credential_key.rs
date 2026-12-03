use super::*;

/// Credential public key.
#[derive(Clone, Copy, Debug, Decode, Encode, PartialEq)]
pub(crate) enum CredentialKey {
  /// ECDSA P-256 with SHA-256.
  #[n(0)]
  Es256 {
    /// Uncompressed SEC1 point.
    #[n(1)]
    key: [u8; 65],
  },
  /// RSASSA-PKCS1-v1_5 with SHA-256.
  #[n(1)]
  Rs256 {
    /// DER-encoded 2048-bit `RSAPublicKey`.
    #[n(1)]
    key: [u8; 270],
  },
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn encoding() {
    assert_encoding(CredentialKey::Es256 { key: [0; 65] });
    assert_encoding(CredentialKey::Rs256 { key: [0; 270] });
  }
}
