use super::*;

/// User account record.
#[derive(Debug, Decode, Encode, PartialEq)]
pub(crate) struct UserRecord {
  /// WebAuthn user handle.
  #[n(1)]
  pub(crate) handle: Hash,
  /// Label of the invite redeemed to create the account.
  #[n(2)]
  pub(crate) invite: Line,
  /// Username.
  #[n(3)]
  pub(crate) username: Username,
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn encoding() {
    assert_encoding(UserRecord {
      handle: Hash::bytes(b"baz"),
      invite: "foo".parse().unwrap(),
      username: "bar".parse().unwrap(),
    });
  }
}
