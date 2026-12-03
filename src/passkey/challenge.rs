use super::*;

#[derive(Clone, Copy, Debug, DeserializeFromStr, PartialEq)]
pub(crate) struct Challenge([u8; Self::LEN]);

impl Challenge {
  const LEN: usize = 16;
  pub(crate) const TTL: Duration = Duration::from_mins(5);

  pub(crate) fn generate() -> Self {
    Self(rand::random())
  }
}

impl Display for Challenge {
  fn fmt(&self, f: &mut Formatter) -> fmt::Result {
    write!(f, "{}", Base64::encode(self.0))
  }
}

impl FromStr for Challenge {
  type Err = PasskeyError;

  fn from_str(s: &str) -> Result<Self, Self::Err> {
    s.parse::<Base64>()
      .ok()
      .and_then(|Base64(bytes)| bytes.try_into().ok())
      .map(Self)
      .context(passkey_error::ChallengeInvalid)
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn from_str_errors() {
    #[track_caller]
    fn case(s: &str) {
      assert_eq!(
        s.parse::<Challenge>().unwrap_err().to_string(),
        "invalid passkey challenge",
      );
    }

    case("+");
    case("AA");
  }

  #[test]
  fn round_trip() {
    assert_eq!(
      Challenge([0; Challenge::LEN]).to_string(),
      "AAAAAAAAAAAAAAAAAAAAAA",
    );

    assert_eq!(
      "AAAAAAAAAAAAAAAAAAAAAA".parse::<Challenge>().unwrap(),
      Challenge([0; Challenge::LEN]),
    );
  }
}
