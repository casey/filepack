use super::*;

/// Package media content.
#[derive(Debug, Deserialize, PartialEq, Json)]
#[serde(deny_unknown_fields, rename_all = "snake_case", tag = "type")]
pub(crate) enum Media {
  /// Collection of audio items.
  Audio {
    /// Metadata describing the audio items.
    items: Vec<Audio>,
  },
  /// Collection of document items.
  Document {
    /// Metadata describing the document items.
    items: Vec<Document>,
  },
  /// Collection of image items.
  Image {
    /// Metadata describing the image items.
    items: Vec<Image>,
  },
  /// Collection of text items.
  Text {
    /// Metadata describing the text items.
    items: Vec<Text>,
  },
  /// Collection of video items.
  Video {
    /// Metadata describing the video items.
    items: Vec<Video>,
  },
  /// A web site, with `static/index.html` as its entry point.
  Web,
}

impl Media {
  pub(crate) fn items_missing(&self) -> bool {
    match self {
      Self::Audio { items } => items.is_empty(),
      Self::Document { items } => items.is_empty(),
      Self::Image { items } => items.is_empty(),
      Self::Text { items } => items.is_empty(),
      Self::Video { items } => items.is_empty(),
      Self::Web => false,
    }
  }

  pub(crate) fn load(
    self,
    root: &Utf8Path,
    bar: &ProgressBar,
    creator: Option<&Line>,
    title: Option<&Line>,
  ) -> Result<crate::Media> {
    Ok(match self {
      Self::Audio { items } => {
        let items = items
          .into_iter()
          .map(|Audio { path }| {
            let creator = creator.context(error::MetadataFieldMissing { field: "creator" })?;
            let title = title.context(error::MetadataFieldMissing { field: "title" })?;
            let (metadata, format) = AudioMetadata::load(root, &path)?;
            metadata.check_tags(&path, creator, title)?;
            bar.inc(1);
            Ok((path, metadata, format))
          })
          .collect::<Result<Vec<(RelativePath, AudioMetadata, AudioFormat)>>>()?;

        AudioMetadata::check_positions(&items).context(error::AudioPosition)?;

        crate::Media::Audio {
          items: items
            .into_iter()
            .map(|(path, metadata, format)| metadata.into_item(path, format))
            .collect(),
        }
      }
      Self::Document { items } => crate::Media::Document {
        items: items
          .into_iter()
          .map(|Document { path }| {
            let item = crate::Document::load(root, path)?;
            bar.inc(1);
            Ok(item)
          })
          .collect::<Result<Vec<Item<crate::Document>>>>()?,
      },
      Self::Image { items } => crate::Media::Image {
        items: items
          .into_iter()
          .map(|Image { path }| {
            let item = crate::Image::load(root, path)?;
            bar.inc(1);
            Ok(item)
          })
          .collect::<Result<Vec<Item<crate::Image>>>>()?,
      },
      Self::Text { items } => crate::Media::Text {
        items: items
          .into_iter()
          .map(|Text { path, title }| {
            let mut item = crate::Text::load(root, path)?;
            bar.inc(1);
            item.title.replace_none(title);
            Ok(item)
          })
          .collect::<Result<Vec<Item<crate::Text>>>>()?,
      },
      Self::Video { items } => crate::Media::Video {
        items: items
          .into_iter()
          .map(|Video { placeholder, path }| {
            let mut item = crate::Video::load(root, path)?;
            bar.inc(1);
            if let Some(placeholder) = placeholder {
              item.content.placeholder = Some(crate::Image::load(root, placeholder)?.content);
              bar.inc(1);
            }
            Ok(item)
          })
          .collect::<Result<Vec<Item<crate::Video>>>>()?,
      },
      Self::Web => crate::Media::Web,
    })
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn items_missing() {
    #[track_caller]
    fn case(media: Media, expected: bool) {
      assert_eq!(media.items_missing(), expected);
    }

    case(Media::Audio { items: Vec::new() }, true);
    case(Media::Document { items: Vec::new() }, true);
    case(Media::Image { items: Vec::new() }, true);
    case(Media::Text { items: Vec::new() }, true);
    case(Media::Video { items: Vec::new() }, true);
    case(
      Media::Image {
        items: vec![Image {
          path: "foo.png".parse().unwrap(),
        }],
      },
      false,
    );
    case(Media::Web, false);
  }
}
