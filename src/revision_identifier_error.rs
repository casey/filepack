use super::*;

#[derive(Debug, Snafu)]
#[snafu(context(suffix(false)), visibility(pub(crate)))]
pub(crate) enum RevisionIdentifierError {
  #[snafu(transparent)]
  Number { source: NumberError },
  #[snafu(transparent)]
  RevisionHash { source: HexError },
  #[snafu(display("unrecognized revision identifier `{identifier}`"))]
  Unrecognized { identifier: String },
}
