use super::*;

/// Secret that can be redeemed for a session.
#[derive(Clone, Copy, Debug, Decode, DeserializeFromStr, Encode, PartialEq)]
#[deco(transparent)]
pub(crate) struct Invite([u8; Self::LEN]);

impl Invite {
  const LEN: usize = 16;
  pub(crate) const TTL: Duration = Duration::from_hours(7 * 24);

  pub(crate) fn generate() -> Self {
    Self(rand::random())
  }

  pub(crate) fn hash(self) -> Hash {
    Hash::bytes(&self.0)
  }
}

impl Display for Invite {
  fn fmt(&self, f: &mut Formatter) -> fmt::Result {
    self.format(f)
  }
}

impl FromStr for Invite {
  type Err = HexError;

  fn from_str(s: &str) -> Result<Self, Self::Err> {
    Self::parse(s)
  }
}

impl Hex for Invite {
  const EXAMPLE: &'static str = "invite100000000000000000000000000000000";

  const EXAMPLE_DESCRIPTION: &'static str = "All-zero invite.";

  const TAG: Tag = Tag::Invite;
}

impl PathExtractor for Invite {
  fn parameters() -> Vec<reference::Parameter> {
    vec![reference::Parameter::Invite]
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn example() {
    assert_eq!(Invite([0; Invite::LEN]).to_string(), Invite::EXAMPLE);
  }
}
