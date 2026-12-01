use super::*;

#[derive(Parser)]
pub(crate) struct Invite {
  #[arg(help = AUTH_HELP, long, value_name = "KEY")]
  auth: Option<KeyName>,
  #[arg(help = "Label invite with <LABEL>", value_name = "LABEL")]
  label: Line,
  #[arg(help = "Create invite on server at <URL>", long, value_name = "URL")]
  server: ServerUrl,
}

pub(crate) type Input = ();

pub(crate) type Output = ();

impl Invite {
  pub(crate) fn run(self, options: Options) -> Result {
    let client = Client::new(&options, self.server, self.auth.as_ref())?;

    let invite = client.create_invite(self.label)?;

    println!("{}", client.invite_url(invite));

    Ok(())
  }
}
