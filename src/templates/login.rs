use super::*;

#[derive(Boilerplate)]
pub(crate) struct LoginHtml {
  pub(crate) options: serde_json::Value,
}

impl Page for LoginHtml {
  fn json(&self) -> Option<&serde_json::Value> {
    Some(&self.options)
  }

  fn script(&self) -> Option<&'static str> {
    Some("/static/login.js")
  }

  fn title(&self) -> String {
    "Log in · Filepack".into()
  }
}
