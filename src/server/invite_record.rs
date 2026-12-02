use super::*;

/// Invite record.
#[derive(Debug, Decode, Encode, PartialEq)]
pub(crate) struct InviteRecord {
  /// Unix timestamp of expiry in seconds.
  #[n(1)]
  pub(crate) expiry: u64,
  /// Label.
  #[n(2)]
  pub(crate) label: Line,
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn encoding() {
    assert_encoding(InviteRecord {
      expiry: 0,
      label: "foo".parse().unwrap(),
    });
  }
}
