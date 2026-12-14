use super::*;

#[derive(Parser)]
pub(crate) struct Users {
  #[arg(help = AUTH_HELP, long, value_name = "KEY")]
  auth: Option<KeyName>,
  #[arg(help = "List users of server at <URL>", long, value_name = "URL")]
  server: ServerUrl,
}

pub(crate) type Input = ();

pub(crate) type Output = BTreeMap<Username, api::users::User>;

impl Users {
  pub(crate) fn run(self, options: Options) -> Result {
    let users = Client::new(&options, self.server, self.auth.as_ref())?.users()?;

    DisplayJson::<Output>::print(&users)?;

    Ok(())
  }
}
