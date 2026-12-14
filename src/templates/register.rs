use super::*;

#[derive(Boilerplate)]
pub(crate) struct RegisterHtml {
  pub(crate) invite: Invite,
  pub(crate) options: serde_json::Value,
}

impl Page for RegisterHtml {
  fn copyright(&self) -> bool {
    true
  }

  fn json(&self) -> Option<&serde_json::Value> {
    Some(&self.options)
  }

  fn script(&self) -> Option<&'static str> {
    Some("/static/register.js")
  }

  fn title(&self) -> String {
    "Invite · Filepack".into()
  }
}
