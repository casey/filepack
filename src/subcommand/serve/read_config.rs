use super::*;

pub(crate) enum ReadConfig {
  Private { domain: Domain, key: PublicKey },
  Public,
}
