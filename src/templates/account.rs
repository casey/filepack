use super::*;

#[derive(Boilerplate)]
pub(crate) struct AccountHtml {
  pub(crate) key: Option<PublicKey>,
  pub(crate) username: Username,
}

impl Page for AccountHtml {
  fn title(&self) -> String {
    "Account · Filepack".into()
  }
}
