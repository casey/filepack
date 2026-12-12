use super::*;

macro_rules! re {
  { $name:ident, $pattern:literal } => {
    pub(crate) static $name: LazyLock<Regex> =
      LazyLock::new(|| concat!("^(?:", $pattern, ")$").parse().unwrap());
  }
}

re! { KEY_NAME, r"[0-9a-z]+(-[0-9a-z]+)*" }
re! { MOUNT_NAME, r"[a-z][0-9a-z]*(-[0-9a-z]+)*" }
re! { NUMBER, r"0|[1-9][0-9]*" }
re! { PUBLIC_KEY, "public1[0-9a-f]{64}" }
re! { PUBLIC_KEY_PREFIX, r"public1.*" }
re! { SCHEME, "[A-Za-z][A-Za-z0-9+.-]*://.*" }
re! { USERNAME, "[a-z][0-9a-z]*(-[0-9a-z]+)*" }

pub(crate) fn pattern(regex: &'static LazyLock<Regex>) -> &'static str {
  regex
    .as_str()
    .strip_prefix("^(?:")
    .unwrap()
    .strip_suffix(")$")
    .unwrap()
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn foo() {
    re! { FOO, "foo" };
    assert_eq!(pattern(&FOO), "foo");
  }
}
