use super::*;

#[derive(Clone, Copy, Debug, DeserializeFromStr, PartialEq)]
pub(crate) enum RevisionIdentifier {
  Number(u64),
  RevisionHash(RevisionHash),
}

impl Display for RevisionIdentifier {
  fn fmt(&self, f: &mut Formatter) -> fmt::Result {
    match self {
      Self::Number(number) => write!(f, "{number}"),
      Self::RevisionHash(revision) => write!(f, "{revision}"),
    }
  }
}

impl FromStr for RevisionIdentifier {
  type Err = RevisionIdentifierError;

  fn from_str(s: &str) -> Result<Self, Self::Err> {
    if s.starts_with(|c: char| c.is_ascii_digit()) {
      Ok(Self::Number(parse_number(s)?))
    } else if s.starts_with(Tag::Revision.tag()) {
      Ok(Self::RevisionHash(s.parse()?))
    } else {
      Err(RevisionIdentifierError::Unrecognized {
        identifier: s.into(),
      })
    }
  }
}

impl PathExtractor for RevisionIdentifier {
  fn parameters() -> Vec<reference::Parameter> {
    vec![reference::Parameter::RevisionIdentifier]
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn from_str() {
    for identifier in [
      RevisionIdentifier::Number(10),
      RevisionIdentifier::RevisionHash(RevisionHash::EXAMPLE.parse().unwrap()),
    ] {
      assert_eq!(
        identifier
          .to_string()
          .parse::<RevisionIdentifier>()
          .unwrap(),
        identifier
      );
    }
  }

  #[test]
  fn from_str_errors() {
    #[track_caller]
    fn case(s: &str, expected: &str) {
      assert_eq!(
        s.parse::<RevisionIdentifier>().unwrap_err().to_string(),
        expected,
      );
    }

    case("01", "invalid number `01`");
    case("1a", "invalid number `1a`");
    case("foo", "unrecognized revision identifier `foo`");
    case(
      "revision1ZZ",
      "revision hash contains invalid hex digit `Z`",
    );
  }
}
