use super::*;

#[derive(Boilerplate)]
pub(crate) struct LoginHtml {
  pub(crate) options: String,
}

impl Page for LoginHtml {
  fn json(&self) -> Option<String> {
    Some(self.options.clone())
  }

  fn script(&self) -> Option<&'static str> {
    Some("/static/login.js")
  }

  fn title(&self) -> String {
    "Log in · Filepack".into()
  }
}
