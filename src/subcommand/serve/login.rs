use super::*;

#[derive(Clone)]
pub(crate) struct Login {
  pub(crate) session: Session,
  pub(crate) username: Username,
}
