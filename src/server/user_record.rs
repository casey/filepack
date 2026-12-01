use super::*;

/// User account record.
#[derive(Debug, Decode, Encode, PartialEq)]
pub(crate) struct UserRecord {
  /// Label of the invite redeemed to create the account.
  #[n(1)]
  pub(crate) invite: Line,
  /// Username.
  #[n(2)]
  pub(crate) username: Username,
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn encoding() {
    assert_encoding(UserRecord {
      invite: "foo".parse().unwrap(),
      username: "bar".parse().unwrap(),
    });
  }
}
