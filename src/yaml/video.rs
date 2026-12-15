use super::*;

/// Video media item.
#[skip_serializing_none]
#[derive(Debug, Deserialize, PartialEq, Json)]
#[serde(deny_unknown_fields)]
pub(crate) struct Video {
  /// Path to the video.
  #[json(example = "foo.mp4")]
  pub(crate) path: RelativePath,
  /// Path to a placeholder image. Should have the same resolution as the video.
  #[json(example = "foo.png")]
  pub(crate) placeholder: Option<RelativePath>,
}
