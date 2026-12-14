use super::*;

#[derive(Boilerplate)]
pub(crate) struct LoginHtml;

impl Page for LoginHtml {
  fn copyright(&self) -> bool {
    true
  }

  fn script(&self) -> Option<&'static str> {
    Some("/static/login.js")
  }

  fn title(&self) -> String {
    "Log in · Filepack".into()
  }
}
