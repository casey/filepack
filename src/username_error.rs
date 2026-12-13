use super::*;

#[derive(Debug, Snafu)]
#[snafu(context(suffix(false)), visibility(pub(crate)))]
pub enum UsernameError {
  #[snafu(display("invalid username `{username}`"))]
  Invalid { username: String },
}
