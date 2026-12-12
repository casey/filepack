use {super::*, std::marker::PhantomData};

#[derive(Debug)]
pub(crate) struct DecoValue<T>(PhantomData<T>);

impl<T: Debug + DecodeOwned + Encode> redb::Value for DecoValue<T> {
  type AsBytes<'a>
    = Vec<u8>
  where
    Self: 'a;

  type SelfType<'a>
    = T
  where
    Self: 'a;

  fn as_bytes<'a, 'b: 'a>(value: &'a Self::SelfType<'b>) -> Self::AsBytes<'a>
  where
    Self: 'b,
  {
    value.encode_to_vec()
  }

  fn fixed_width() -> Option<usize> {
    None
  }

  fn from_bytes<'a>(data: &'a [u8]) -> Self::SelfType<'a>
  where
    Self: 'a,
  {
    T::decode_from_slice(data).unwrap()
  }

  fn type_name() -> redb::TypeName {
    redb::TypeName::new(&format!(
      "filepack::{}",
      T::deco_schema(&mut deco::Registry::new()),
    ))
  }
}

#[cfg(test)]
mod tests {
  use {super::*, redb::Value};

  #[test]
  fn round_trip() {
    let value = UserRecord {
      handle: Hash::bytes(b"baz"),
      invite: "foo".parse().unwrap(),
      key: None,
      username: "bar".parse().unwrap(),
    };

    assert_eq!(
      DecoValue::<UserRecord>::from_bytes(&DecoValue::<UserRecord>::as_bytes(&value)),
      value,
    );
  }

  #[test]
  fn type_name() {
    assert_eq!(
      DecoValue::<UserRecord>::type_name().name(),
      "filepack::UserRecord",
    );
  }
}
