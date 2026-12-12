use super::*;

/// Package number record.
#[derive(Debug, Decode, Encode, PartialEq)]
pub(crate) struct NumberRecord {
  /// Current head revision.
  #[n(1)]
  pub(crate) head: RevisionHash,
  /// Package number owner.
  #[n(2)]
  pub(crate) owner: Option<User>,
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn encoding() {
    assert_encoding(NumberRecord {
      head: Hash::bytes(b"foo").into(),
      owner: Some(User(1)),
    });
  }
}
