use super::*;

#[derive(Boilerplate)]
pub(crate) struct InviteHtml {
  pub(crate) invite: Invite,
}

impl Page for InviteHtml {
  fn title(&self) -> String {
    "Invite · Filepack".into()
  }
}
