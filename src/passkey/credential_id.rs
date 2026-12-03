use super::*;

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) struct CredentialId(pub(crate) Vec<u8>);

impl CredentialId {
  pub(crate) const MAX_LEN: usize = 1023;
}

impl redb::Key for CredentialId {
  fn compare(a: &[u8], b: &[u8]) -> Ordering {
    a.cmp(b)
  }
}

impl redb::Value for CredentialId {
  type AsBytes<'a>
    = &'a [u8]
  where
    Self: 'a;

  type SelfType<'a>
    = CredentialId
  where
    Self: 'a;

  fn as_bytes<'a, 'b: 'a>(value: &'a Self::SelfType<'b>) -> Self::AsBytes<'a>
  where
    Self: 'b,
  {
    &value.0
  }

  fn fixed_width() -> Option<usize> {
    None
  }

  fn from_bytes<'a>(data: &'a [u8]) -> Self::SelfType<'a>
  where
    Self: 'a,
  {
    Self(data.to_vec())
  }

  fn type_name() -> redb::TypeName {
    TypeName::CredentialId.into()
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn redb() {
    assert_redb_impls(&[
      CredentialId(Vec::new()),
      CredentialId(vec![0]),
      CredentialId(vec![0, 0]),
      CredentialId(vec![1]),
    ]);
  }
}
