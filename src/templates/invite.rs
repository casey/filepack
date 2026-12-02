use super::*;

#[derive(Boilerplate)]
pub(crate) struct InviteHtml {
  pub(crate) invite: Invite,
  pub(crate) options: serde_json::Value,
}

impl Page for InviteHtml {
  fn json(&self) -> Option<&serde_json::Value> {
    Some(&self.options)
  }

  fn script(&self) -> Option<&'static str> {
    Some("/static/invite.js")
  }

  fn title(&self) -> String {
    "Invite · Filepack".into()
  }
}
