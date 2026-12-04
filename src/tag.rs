use super::*;

/// Tag identifying the type of a tagged hex string.
#[derive(
  Clone,
  Copy,
  Debug,
  Deserialize,
  EnumIter,
  Eq,
  IntoStaticStr,
  Json,
  Ord,
  PartialEq,
  PartialOrd,
  Serialize,
)]
#[serde(rename_all = "kebab-case")]
#[strum(serialize_all = "kebab-case")]
pub enum Tag {
  /// BLAKE3 hash of a file or directory.
  Hash,
  /// Invite that can be redeemed for a session.
  Invite,
  /// Fingerprint identifying a package by its content.
  Package,
  /// Private key.
  Private,
  /// Public key.
  Public,
  /// Hash of a revision.
  Revision,
  /// Session cookie value.
  Session,
  /// Signature over a package.
  Signature,
  /// Signed bearer token for server authentication.
  Token,
}

impl Tag {
  pub(crate) fn name(self) -> &'static str {
    match self {
      Self::Hash => "hash",
      Self::Invite => "invite",
      Self::Package => "package fingerprint",
      Self::Private => "private key",
      Self::Public => "public key",
      Self::Revision => "revision hash",
      Self::Session => "session",
      Self::Signature => "signature",
      Self::Token => "token",
    }
  }

  pub(crate) fn prefix(self) -> String {
    format!("{}1", self.tag())
  }

  pub fn tag(self) -> &'static str {
    self.into()
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn check() {
    for (i, tag) in Tag::iter().enumerate() {
      let tag = tag.tag();

      // lowercase
      assert!(tag.chars().all(|c| c.is_ascii_lowercase()));

      // cannot be confused with hex
      assert!(tag.chars().any(|c| !c.is_ascii_hexdigit()));

      // cannot be confused with reverse hex
      assert!(tag.chars().any(|c| !matches!(c, 'k'..='z')));

      for (j, other) in Tag::iter().enumerate() {
        if i != j {
          let other = other.tag();
          // not a prefix or suffix of another tag
          assert!(!other.starts_with(tag) && !other.ends_with(tag));
          // first two characters are not shared by another tag
          assert_ne!(tag[..2], other[..2]);
        }
      }
    }
  }
}
