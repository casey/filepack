use super::*;

/// Document media item.
#[derive(Debug, Deserialize, PartialEq, Json)]
#[serde(deny_unknown_fields)]
pub(crate) struct Document {
  /// Path to the document.
  #[json(example = "foo.pdf")]
  pub(crate) path: RelativePath,
}
