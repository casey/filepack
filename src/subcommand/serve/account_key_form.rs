use super::*;

/// Form to set an account's public key.
#[derive(Deserialize, Json)]
pub(crate) struct AccountKeyForm {
  /// New public key.
  pub(crate) key: PublicKey,
}
