use super::*;

/// Secret identifying a session.
#[derive(Clone, Copy, Debug, Decode, DeserializeFromStr, Encode, PartialEq)]
#[deco(transparent)]
pub(crate) struct Session([u8; Self::LEN]);

impl Session {
  pub(crate) const COOKIE: &'static str = "__Host-session";
  const LEN: usize = 16;
  const MAX_AGE: u64 = 400 * 24 * 60 * 60;

  pub(crate) fn expire() -> String {
    format!(
      "{}=; HttpOnly; Max-Age=0; Path=/; SameSite=Lax; Secure",
      Self::COOKIE,
    )
  }

  pub(crate) fn generate() -> Self {
    Self(rand::random())
  }

  pub(crate) fn hash(self) -> Hash {
    Hash::bytes(&self.0)
  }

  pub(crate) fn set(self) -> String {
    format!(
      "{}={self}; HttpOnly; Max-Age={}; Path=/; SameSite=Lax; Secure",
      Self::COOKIE,
      Self::MAX_AGE,
    )
  }
}

impl Display for Session {
  fn fmt(&self, f: &mut Formatter) -> fmt::Result {
    self.format(f)
  }
}

impl FromStr for Session {
  type Err = HexError;

  fn from_str(s: &str) -> Result<Self, Self::Err> {
    Self::parse(s)
  }
}

impl Hex for Session {
  const EXAMPLE: &'static str = "session100000000000000000000000000000000";

  const EXAMPLE_DESCRIPTION: &'static str = "All-zero session.";

  const TAG: Tag = Tag::Session;
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn example() {
    assert_eq!(Session([0; Session::LEN]).to_string(), Session::EXAMPLE);
  }

  #[test]
  fn expire() {
    assert_eq!(
      Session::expire(),
      "__Host-session=; HttpOnly; Max-Age=0; Path=/; SameSite=Lax; Secure",
    );
  }

  #[test]
  fn set() {
    assert_eq!(
      Session::EXAMPLE.parse::<Session>().unwrap().set(),
      "__Host-session=session100000000000000000000000000000000; HttpOnly; Max-Age=34560000; \
       Path=/; SameSite=Lax; Secure",
    );
  }
}
