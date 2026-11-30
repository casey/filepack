use super::*;

#[derive(Clone)]
pub(crate) struct RedirectDestination(pub(crate) Url);

impl RedirectDestination {
  pub(crate) fn redirect(&self, uri: &Uri) -> Redirect {
    let mut destination = self.0.clone();
    destination.set_path(uri.path());
    destination.set_query(uri.query());
    Redirect::permanent(destination.as_str())
  }
}
