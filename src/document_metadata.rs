use super::*;

#[derive(Debug, PartialEq)]
pub(crate) struct DocumentMetadata {
  pub(crate) pages: u64,
  pub(crate) title: Option<Line>,
}
