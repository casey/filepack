use super::*;

/// Account username.
#[derive(
  Clone,
  Debug,
  DecodeFromStr,
  DeserializeFromStr,
  EncodeDisplay,
  Eq,
  Json,
  Ord,
  PartialEq,
  PartialOrd,
  SerializeDisplay,
)]
#[json(string)]
pub struct Username(String);

impl Username {
  pub(crate) const MAX_LEN: usize = 40;

  pub(crate) fn as_str(&self) -> &str {
    &self.0
  }

  pub(crate) fn pattern() -> &'static str {
    re::pattern(&re::USERNAME)
  }
}

impl Display for Username {
  fn fmt(&self, f: &mut Formatter) -> fmt::Result {
    write!(f, "{}", self.0)
  }
}

impl FromStr for Username {
  type Err = UsernameError;

  fn from_str(s: &str) -> Result<Self, Self::Err> {
    ensure! {
      s.len() <= Self::MAX_LEN && re::USERNAME.is_match(s),
      username_error::Invalid { username: s },
    }

    Ok(Self(s.into()))
  }
}

impl PathExtractor for Username {
  fn parameters() -> Vec<reference::Parameter> {
    vec![reference::Parameter::Username]
  }
}

impl redb::Key for Username {
  fn compare(a: &[u8], b: &[u8]) -> Ordering {
    a.cmp(b)
  }
}

impl redb::Value for Username {
  type AsBytes<'a>
    = &'a str
  where
    Self: 'a;

  type SelfType<'a>
    = Username
  where
    Self: 'a;

  fn as_bytes<'a, 'b: 'a>(value: &'a Self::SelfType<'b>) -> Self::AsBytes<'a>
  where
    Self: 'b,
  {
    value.as_str()
  }

  fn fixed_width() -> Option<usize> {
    None
  }

  fn from_bytes<'a>(data: &'a [u8]) -> Self::SelfType<'a>
  where
    Self: 'a,
  {
    str::from_utf8(data).unwrap().parse().unwrap()
  }

  fn type_name() -> redb::TypeName {
    TypeName::Username.into()
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn encoding() {
    assert_deco_eq("foo".parse::<Username>().unwrap(), "foo");
  }

  #[test]
  fn from_str() {
    #[track_caller]
    fn case(s: &str, valid: bool) {
      assert_eq!(s.parse::<Username>().is_ok(), valid);
    }

    case("a", true);
    case("foo", true);
    case("foo-bar", true);
    case("foo0", true);
    case("foo-0", true);
    case(&"a".repeat(40), true);
    case("", false);
    case("0foo", false);
    case("-foo", false);
    case("foo-", false);
    case("foo--bar", false);
    case("Foo", false);
    case("foo bar", false);
    case(&"a".repeat(41), false);
  }

  #[test]
  fn from_str_error() {
    assert_eq!(
      "Foo".parse::<Username>().unwrap_err().to_string(),
      "invalid username `Foo`",
    );
  }

  #[test]
  fn redb() {
    assert_redb_impls::<Username>(&[
      "foo".parse().unwrap(),
      "bar".parse().unwrap(),
      "foo-bar".parse().unwrap(),
    ]);
  }
}
