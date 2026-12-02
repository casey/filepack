use {
  super::*,
  ::base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD},
};

#[derive(Debug, DeserializeFromStr, PartialEq)]
pub(crate) struct Base64(pub(crate) Vec<u8>);

impl Base64 {
  pub(crate) fn encode(bytes: impl AsRef<[u8]>) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
  }
}

impl FromStr for Base64 {
  type Err = ::base64::DecodeError;

  fn from_str(s: &str) -> Result<Self, Self::Err> {
    URL_SAFE_NO_PAD.decode(s).map(Self)
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn round_trip() {
    assert_eq!(Base64::encode([0xfb, 0xff]), "-_8");
    assert_eq!("-_8".parse::<Base64>().unwrap(), Base64(vec![0xfb, 0xff]));
  }
}
