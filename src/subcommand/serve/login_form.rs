use super::*;

/// Form to log in.
#[derive(Deserialize, Json)]
pub(crate) struct LoginForm {
  /// WebAuthn authentication response.
  pub(crate) credential: passkey::Assertion,
}
