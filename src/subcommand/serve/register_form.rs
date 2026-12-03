use super::*;

/// Form to register an account.
#[derive(Deserialize, Json)]
pub(crate) struct RegisterForm {
  /// WebAuthn registration response.
  pub(crate) credential: Passkey,
  /// Username for the new account. At most 40 characters matching
  /// `[a-z][a-z0-9-]*` with no double or trailing hyphens.
  #[json(example = "vincent-ocasla")]
  pub(crate) username: Username,
}
