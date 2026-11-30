use super::*;

pub(crate) struct PublicRoutes(HashSet<&'static str>);

impl PublicRoutes {
  pub(crate) fn is_public(&self, path: &MatchedPath) -> bool {
    self.0.contains(path.as_str())
  }

  pub(crate) fn new(paths: HashSet<&'static str>) -> Self {
    Self(paths)
  }
}
