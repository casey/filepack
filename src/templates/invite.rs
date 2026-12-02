use super::*;

#[derive(Boilerplate)]
pub(crate) struct InviteHtml {
  pub(crate) invite: Invite,
  pub(crate) options: String,
}

impl Page for InviteHtml {
  fn json(&self) -> Option<String> {
    Some(self.options.clone())
  }

  fn script(&self) -> Option<&'static str> {
    Some("/static/invite.js")
  }

  fn title(&self) -> String {
    "Invite · Filepack".into()
  }
}
