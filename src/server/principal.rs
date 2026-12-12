use super::*;

#[derive(Clone, Copy, Debug)]
pub(crate) enum Principal {
  Admin,
  #[cfg_attr(not(test), expect(dead_code))]
  User(User),
}

impl Principal {
  pub(crate) fn authorized(self, owner: Option<User>) -> bool {
    match self {
      Self::Admin => true,
      Self::User(user) => owner == Some(user),
    }
  }

  pub(crate) fn user(self) -> Option<User> {
    match self {
      Self::Admin => None,
      Self::User(user) => Some(user),
    }
  }
}
