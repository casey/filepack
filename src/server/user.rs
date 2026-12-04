use super::*;

/// User ID.
#[derive(Clone, Copy, Debug, Decode, Encode, Eq, Ord, PartialEq, PartialOrd)]
#[deco(transparent)]
pub(crate) struct User(pub(crate) u64);

impl redb::Key for User {
  fn compare(a: &[u8], b: &[u8]) -> Ordering {
    u64::compare(a, b)
  }
}

impl redb::Value for User {
  type AsBytes<'a>
    = <u64 as redb::Value>::AsBytes<'a>
  where
    Self: 'a;

  type SelfType<'a>
    = Self
  where
    Self: 'a;

  fn as_bytes<'a, 'b: 'a>(value: &'a Self::SelfType<'b>) -> Self::AsBytes<'a>
  where
    Self: 'b,
  {
    u64::as_bytes(&value.0)
  }

  fn fixed_width() -> Option<usize> {
    u64::fixed_width()
  }

  fn from_bytes<'a>(data: &'a [u8]) -> Self
  where
    Self: 'a,
  {
    Self(u64::from_bytes(data))
  }

  fn type_name() -> redb::TypeName {
    TypeName::User.into()
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn encoding() {
    assert_encoding(User(1));
  }

  #[test]
  fn redb() {
    assert_redb_impls(&[User(1), User(2), User(u64::MAX)]);
  }
}
