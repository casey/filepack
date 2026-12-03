use super::*;

#[derive(Debug, Snafu)]
#[snafu(context(suffix(false)), visibility(pub(crate)))]
pub(crate) enum PasskeyError {
  #[snafu(display("passkey algorithm {algorithm} not supported"))]
  Algorithm { algorithm: i64 },
  #[snafu(display("invalid passkey challenge"))]
  ChallengeInvalid,
  #[snafu(display(
    "passkey credential ID longer than {} bytes",
    passkey::CredentialId::MAX_LEN,
  ))]
  IdLength,
  #[snafu(display("invalid passkey public key"))]
  Key,
  #[snafu(display("passkey origin `{actual}` does not match `{expected}`"))]
  Origin { actual: String, expected: String },
  #[snafu(display("invalid passkey credential: {source}"))]
  Parse { source: serde_json::Error },
  #[snafu(display("passkey relying party does not match server"))]
  RelyingParty,
  #[snafu(display("invalid passkey signature"))]
  SignatureInvalid,
  #[snafu(display("unexpected passkey credential type `{ty}`"))]
  Type { ty: String },
  #[snafu(display("passkey did not verify user"))]
  Unverified,
}
