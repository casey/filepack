use super::*;

pub(crate) struct ServerConfig {
  pub(crate) copyright: Option<String>,
  pub(crate) domains: HashSet<Domain>,
  pub(crate) mounts: Vec<Mount>,
  pub(crate) url: Option<Url>,
}

impl ServerConfig {
  pub(crate) fn is_secure(&self) -> bool {
    self
      .url
      .as_ref()
      .is_some_and(|url| url.scheme() == "https" || url.host_str() == Some("localhost"))
  }

  pub(crate) fn mount(&self, name: &str) -> Option<&Mount> {
    self
      .mounts
      .iter()
      .find(|mount| mount.name.as_deref() == Some(name))
  }

  pub(crate) fn secure_url(&self) -> ServerResult<&Url> {
    self
      .url
      .as_ref()
      .filter(|_| self.is_secure())
      .context(server_error::Insecure)
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn is_secure() {
    #[track_caller]
    fn case(url: Option<&str>, expected: bool) {
      assert_eq!(
        ServerConfig {
          copyright: None,
          domains: HashSet::new(),
          mounts: Vec::new(),
          url: url.map(|url| url.parse().unwrap()),
        }
        .is_secure(),
        expected,
      );
    }

    case(None, false);
    case(Some("http://foo"), false);
    case(Some("http://localhost"), true);
    case(Some("https://foo"), true);
  }
}
