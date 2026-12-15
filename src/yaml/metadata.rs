use super::*;

/// Metadata describing a package's content, read from `filepack.yaml`.
#[skip_serializing_none]
#[derive(Debug, Default, Deserialize, PartialEq, Json)]
#[serde(deny_unknown_fields)]
pub(crate) struct Metadata {
  /// Path to cover art. Must be square.
  #[json(example = "cover.png")]
  pub(crate) artwork: Option<RelativePath>,
  /// Primary person or group who created the content.
  #[json(example = "John Horace Tobin")]
  pub(crate) creator: Option<Line>,
  /// Single-line description of the content.
  #[json(example = "A compilation of supernatural occurrences, entities, and facts.")]
  pub(crate) description: Option<Line>,
  /// Official homepage of the content.
  #[json(example = "https://tobin-society.org/spirit-guide")]
  pub(crate) homepage: Option<CheckedUrl>,
  /// Two-letter ISO 639-1 code of the content's primary language.
  #[json(example = "en")]
  pub(crate) language: Option<Language>,
  /// Lint configuration.
  pub(crate) lints: Option<Lints>,
  /// Metadata describing the media content of the package.
  pub(crate) media: Option<Media>,
  /// Metadata describing the package itself, as opposed to its content.
  pub(crate) package: Option<PackageMetadata>,
  /// Primary publisher of the content.
  #[json(example = "Miskatonic University Press")]
  pub(crate) publisher: Option<Line>,
  /// Path to a readme describing the content.
  #[json(example = "README.md")]
  pub(crate) readme: Option<RelativePath>,
  /// Rights statement for the content.
  pub(crate) rights: Option<Rights>,
  /// Time the content was created.
  #[json(example = "1929")]
  pub(crate) time: Option<Time>,
  /// Title of the content.
  #[json(example = "Tobin's Spirit Guide")]
  pub(crate) title: Option<Line>,
}

impl Metadata {
  pub(crate) fn deserialize(path: &Utf8Path, yaml: &str) -> Result<Self> {
    serde_yaml::from_str::<Self>(yaml).context(error::DeserializeMetadata { path })
  }

  pub(crate) fn has_derivable_assets(&self) -> bool {
    if self.artwork.is_some() {
      return true;
    }

    let Some(media) = &self.media else {
      return false;
    };

    match media {
      Media::Image { items } => !items.is_empty(),
      Media::Video { items } => items.iter().any(|item| item.placeholder.is_some()),
      Media::Audio { .. } | Media::Document { .. } | Media::Text { .. } | Media::Web => false,
    }
  }

  pub(crate) fn load(self, root: &Utf8Path, quiet: bool) -> Result<crate::Metadata> {
    let Self {
      artwork,
      creator,
      description,
      homepage,
      language,
      lints: _,
      media,
      package,
      publisher,
      readme,
      rights,
      time,
      title,
    } = self;

    let mut files = u64::from(artwork.is_some());

    if let Some(media) = &media {
      match media {
        Media::Audio { items } => files += items.len().into_u64(),
        Media::Document { items } => files += items.len().into_u64(),
        Media::Image { items } => files += items.len().into_u64(),
        Media::Text { items } => files += items.len().into_u64(),
        Media::Video { items } => {
          for item in items {
            files += 1 + u64::from(item.placeholder.is_some());
          }
        }
        Media::Web => {}
      }
    }

    let bar = ProgressBar::count(quiet, files, "files");

    let artwork = if let Some(path) = artwork {
      let image = crate::Image::load(root, path)?.content;
      bar.inc(1);
      Some(image)
    } else {
      None
    };

    let media = if let Some(media) = media {
      Some(media.load(root, &bar, creator.as_ref(), title.as_ref())?)
    } else {
      None
    };

    Ok(crate::Metadata {
      artwork,
      creator,
      description,
      homepage,
      language,
      media,
      package: package.map(PackageMetadata::load).transpose()?,
      publisher,
      readme: readme.map(crate::Text::new).transpose()?,
      rights: rights.map(Rights::load).transpose()?,
      thumbnails: None,
      time,
      title,
    })
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn deserialize_media_audio() {
    let metadata = Metadata::deserialize(
      crate::Metadata::YAML_FILENAME.as_ref(),
      &unindent(
        "
          media:
            type: audio
            items:
              - path: foo.flac
              - path: bar.flac
        ",
      ),
    )
    .unwrap();

    assert_eq!(
      metadata.media,
      Some(Media::Audio {
        items: vec![
          Audio {
            path: "foo.flac".parse().unwrap(),
          },
          Audio {
            path: "bar.flac".parse().unwrap(),
          },
        ],
      }),
    );
  }

  #[test]
  fn deserialize_media_document() {
    let metadata = Metadata::deserialize(
      crate::Metadata::YAML_FILENAME.as_ref(),
      &unindent(
        "
          media:
            type: document
            items:
              - path: foo.pdf
        ",
      ),
    )
    .unwrap();

    assert_eq!(
      metadata.media,
      Some(Media::Document {
        items: vec![Document {
          path: "foo.pdf".parse().unwrap(),
        }],
      }),
    );
  }

  #[test]
  fn deserialize_media_text() {
    let metadata = Metadata::deserialize(
      crate::Metadata::YAML_FILENAME.as_ref(),
      &unindent(
        "
          media:
            type: text
            items:
              - path: foo.md
                title: bar
        ",
      ),
    )
    .unwrap();

    assert_eq!(
      metadata.media,
      Some(Media::Text {
        items: vec![Text {
          path: "foo.md".parse().unwrap(),
          title: "bar".parse().unwrap(),
        }],
      }),
    );
  }

  #[test]
  fn deserialize_media_video() {
    let metadata = Metadata::deserialize(
      crate::Metadata::YAML_FILENAME.as_ref(),
      &unindent(
        "
          media:
            type: video
            items:
              - path: foo.mp4
              - path: bar.mp4
                placeholder: baz.png
        ",
      ),
    )
    .unwrap();

    assert_eq!(
      metadata.media,
      Some(Media::Video {
        items: vec![
          Video {
            placeholder: None,
            path: "foo.mp4".parse().unwrap(),
          },
          Video {
            placeholder: Some("baz.png".parse().unwrap()),
            path: "bar.mp4".parse().unwrap(),
          },
        ],
      }),
    );
  }

  #[test]
  fn deserialize_media_web() {
    let metadata = Metadata::deserialize(
      crate::Metadata::YAML_FILENAME.as_ref(),
      &unindent(
        "
          media:
            type: web
        ",
      ),
    )
    .unwrap();

    assert_eq!(metadata.media, Some(Media::Web));
  }

  #[test]
  fn deserialize_rejects_invalid_values() {
    #[track_caller]
    fn case(yaml: &str, expected: &str) {
      let error = Metadata::deserialize(crate::Metadata::YAML_FILENAME.as_ref(), &unindent(yaml))
        .unwrap_err();

      let chain = error
        .iter_chain()
        .map(ToString::to_string)
        .collect::<Vec<String>>()
        .join(": ");

      assert_matches_regex!(chain, format!(".*{}.*", expected));
    }

    case(
      "
        title: Foo
        time: 2024/06/15
      ",
      "time: invalid time `2024/06/15`",
    );
    case(
      "
        title: Foo
        homepage: not-a-valid-url
      ",
      "homepage: URL is missing a scheme",
    );
    case(
      "
        title: Foo
        homepage: ftp://example.com
      ",
      "homepage: URL scheme `ftp` not allowed, must be `http` or `https`",
    );
    case(
      "
        title: Foo
        language: ac
      ",
      "unknown language code `ac`",
    );
    case(
      "
        title: Foo
        package:
          time: not-a-time
      ",
      r"package\.time: invalid time `not-a-time`",
    );
    case(
      "
        rights:
          license: foo
      ",
      "rights\\.license: unknown SPDX license identifier `foo`",
    );
    case(
      "
        title: Foo
        package:
          homepage: :::invalid
      ",
      "package.homepage: invalid URL scheme ``",
    );
    case(
      "
        title: Foo
        description: \"foo\\tbar\"
      ",
      r"description: line may not contain control character `\\t`",
    );
    case(
      "
        title: \"foo\\nbar\"
      ",
      r"title: line may not contain control character `\\n`",
    );
    case(
      "
        title: Foo
        package:
          creator: \"foo\\nbar\"
      ",
      r"package\.creator: line may not contain control character `\\n`",
    );
    case(
      "
        title: Foo
        package:
          description: \"foo\\tbar\"
      ",
      r"package\.description: line may not contain control character `\\t`",
    );
    case(
      "
        media:
          type: video
          items:
            - path: foo.mp4
              bar: baz
      ",
      "unknown field `bar`, expected `path` or `placeholder`",
    );
    case(
      "
        media:
          type: audio
          items:
            - path: foo.flac
              bar: baz
      ",
      "unknown field `bar`, expected `path`",
    );
    case(
      "
        media:
          type: text
          items:
            - path: foo.md
      ",
      "missing field `title`",
    );
  }

  #[test]
  fn deserialize_rejects_unknown_fields() {
    #[track_caller]
    fn case(yaml: &str, expected: &str) {
      let chain = Metadata::deserialize(crate::Metadata::YAML_FILENAME.as_ref(), yaml)
        .unwrap_err()
        .iter_chain()
        .map(ToString::to_string)
        .collect::<Vec<String>>()
        .join(": ");

      assert_matches_regex!(chain, expected);
    }

    case(
      "title: foo\nbar: 1",
      ".*unknown field `bar`, expected one of .*",
    );
    case(
      "package:\n  bar: 1",
      ".*unknown field `bar`, expected one of .*",
    );
    case(
      "thumbnails:\n  foo.png: thumbnails/foo.jpg",
      ".*unknown field `thumbnails`, expected one of .*",
    );
  }

  #[test]
  fn filepack_metadata_is_valid() {
    Metadata::deserialize(
      crate::Metadata::YAML_FILENAME.as_ref(),
      &filesystem::read_to_string(crate::Metadata::YAML_FILENAME).unwrap(),
    )
    .unwrap();
  }

  #[test]
  fn has_derivable_assets() {
    #[track_caller]
    fn case(yaml: &str, expected: bool) {
      assert_eq!(
        Metadata::deserialize(crate::Metadata::YAML_FILENAME.as_ref(), yaml)
          .unwrap()
          .has_derivable_assets(),
        expected,
      );
    }

    case("title: foo", false);
    case("artwork: foo.png", true);
    case("media: {type: audio, items: [{path: foo.flac}]}", false);
    case("media: {type: document, items: [{path: foo.pdf}]}", false);
    case("media: {type: image, items: []}", false);
    case("media: {type: image, items: [{path: foo.png}]}", true);
    case("media: {type: video, items: [{path: foo.mp4}]}", false);
    case(
      "media: {type: video, items: [{path: foo.mp4, placeholder: bar.png}]}",
      true,
    );
  }

  fn image(width: u32, height: u32, image_format: ::image::ImageFormat) -> Vec<u8> {
    let mut buffer = io::Cursor::new(Vec::new());
    gradient(width, height)
      .write_to(&mut buffer, image_format)
      .unwrap();
    buffer.into_inner()
  }

  #[test]
  fn invalid_artwork() {
    #[track_caller]
    fn case(filename: &str, bytes: Vec<u8>, expected: &str) {
      let (_tempdir, root) = tempdir();

      std::fs::write(root.join(filename), bytes).unwrap();

      let metadata = Metadata {
        artwork: Some(filename.parse().unwrap()),
        ..default()
      };

      assert_matches_regex!(
        metadata
          .load(&root, true)
          .and_then(|metadata| metadata.validate(&root))
          .unwrap_err()
          .to_string(),
        expected
      );
    }

    case(
      "cover.jpg",
      b"bar".to_vec(),
      "failed to decode JPEG image `.*cover\\.jpg`",
    );
    case(
      "cover.png",
      b"bar".to_vec(),
      "failed to decode PNG image `.*cover\\.png`",
    );
    case(
      "cover.jpg",
      image(1, 1, ::image::ImageFormat::Png),
      "failed to decode JPEG image `.*cover\\.jpg`",
    );
    case(
      "cover.png",
      image(1, 1, ::image::ImageFormat::Jpeg),
      "failed to decode PNG image `.*cover\\.png`",
    );
    case(
      "cover.jpg",
      image(2, 1, ::image::ImageFormat::Jpeg),
      "^artwork `.*cover\\.jpg` is 2×1 but must be square$",
    );
    case(
      "cover.png",
      image(2, 1, ::image::ImageFormat::Png),
      "^artwork `.*cover\\.png` is 2×1 but must be square$",
    );
  }

  #[test]
  fn invalid_image() {
    #[track_caller]
    fn case(filename: &str, bytes: Vec<u8>, expected: &str) {
      let (_tempdir, root) = tempdir();

      std::fs::write(root.join(filename), bytes).unwrap();

      let metadata = Metadata {
        media: Some(Media::Image {
          items: vec![Image {
            path: filename.parse().unwrap(),
          }],
        }),
        ..default()
      };

      assert_matches_regex!(
        metadata.load(&root, true).unwrap_err().to_string(),
        expected
      );
    }

    case(
      "foo.jpg",
      b"bar".to_vec(),
      "failed to decode JPEG image `.*foo\\.jpg`",
    );
    case(
      "foo.png",
      b"bar".to_vec(),
      "failed to decode PNG image `.*foo\\.png`",
    );
  }

  #[test]
  fn load() {
    let (_tempdir, root) = tempdir();

    std::fs::write(
      root.join("cover.png"),
      image(1, 1, ::image::ImageFormat::Png),
    )
    .unwrap();

    std::fs::write(
      root.join("foo.flac"),
      FlacBuilder::new()
        .tag("ALBUM", "qux")
        .tag("ARTIST", "baz")
        .tag("DISCNUMBER", "1")
        .tag("DISCTOTAL", "1")
        .tag("TITLE", "bar")
        .tag("TRACKNUMBER", "1")
        .tag("TRACKTOTAL", "1")
        .samples(1)
        .build(),
    )
    .unwrap();

    let metadata = Metadata {
      artwork: Some("cover.png".parse().unwrap()),
      creator: Some("baz".parse().unwrap()),
      media: Some(Media::Audio {
        items: vec![Audio {
          path: "foo.flac".parse().unwrap(),
        }],
      }),
      package: Some(PackageMetadata {
        colophon: Some("COLOPHON.md".parse().unwrap()),
        creator: None,
        description: None,
        homepage: None,
        sources: Some(
          vec!["http://example.com/foo".parse().unwrap()]
            .try_into()
            .unwrap(),
        ),
        time: None,
        title: Some("baz".parse().unwrap()),
      }),
      rights: Some(Rights {
        basis: Some("foo".parse().unwrap()),
        license: Some("CC0-1.0".parse().unwrap()),
        links: Some(
          vec!["http://example.com".parse().unwrap()]
            .try_into()
            .unwrap(),
        ),
        notices: Some(vec!["bar".parse().unwrap()].try_into().unwrap()),
        status: crate::rights::Status::Licensed,
        texts: Some(vec!["LICENSE.txt".parse().unwrap()].try_into().unwrap()),
      }),
      title: Some("qux".parse().unwrap()),
      ..default()
    }
    .load(&root, true)
    .unwrap();

    assert_eq!(
      metadata,
      crate::Metadata {
        artwork: Some(crate::Image {
          alpha: false,
          bit_depth: 8,
          chroma_subsampling: None,
          color_type: Decoded::Known(ColorType::Rgb),
          dimensions: Dimensions {
            height: 1,
            width: 1,
          },
          format: Decoded::Known(ImageFormat::Png),
          orientation: Orientation::new(),
          path: "cover.png".parse().unwrap(),
        }),
        creator: Some("baz".parse().unwrap()),
        media: Some(crate::Media::Audio {
          items: vec![Item {
            content: crate::Audio {
              channels: 2,
              codec: Decoded::Known(AudioCodec::Flac),
              format: Decoded::Known(AudioFormat::Flac),
              path: "foo.flac".parse().unwrap(),
              sample_bits: Some(16),
              sample_rate: 44100,
              samples: 1,
              size: 1024,
            },
            title: Some("bar".parse().unwrap()),
          }],
        }),
        package: Some(crate::PackageMetadata {
          colophon: Some(crate::Text::new("COLOPHON.md".parse().unwrap()).unwrap()),
          creator: None,
          description: None,
          homepage: None,
          sources: Some(
            vec!["http://example.com/foo".parse().unwrap()]
              .try_into()
              .unwrap(),
          ),
          time: None,
          title: Some("baz".parse().unwrap()),
        }),
        rights: Some(crate::Rights {
          basis: Some("foo".parse().unwrap()),
          license: Some("CC0-1.0".parse().unwrap()),
          links: Some(
            vec!["http://example.com".parse().unwrap()]
              .try_into()
              .unwrap(),
          ),
          notices: Some(vec!["bar".parse().unwrap()].try_into().unwrap()),
          status: crate::rights::Status::Licensed,
          texts: Some(
            vec![crate::Text::new("LICENSE.txt".parse().unwrap()).unwrap()]
              .try_into()
              .unwrap(),
          ),
        }),
        title: Some("qux".parse().unwrap()),
        ..default()
      },
    );
  }

  #[test]
  fn load_rejects_invalid_extensions() {
    #[track_caller]
    fn case(metadata: Metadata, expected: &str) {
      let (_tempdir, root) = tempdir();

      assert_eq!(
        metadata
          .load(&root, true)
          .unwrap_err()
          .iter_chain()
          .map(ToString::to_string)
          .collect::<Vec<String>>()
          .join(": "),
        expected,
      );
    }

    case(
      Metadata {
        artwork: Some("cover.svg".parse().unwrap()),
        ..default()
      },
      "invalid path `cover.svg`: path must end in `.jpg` or `.png`",
    );

    case(
      Metadata {
        creator: Some("foo".parse().unwrap()),
        media: Some(Media::Audio {
          items: vec![Audio {
            path: "foo.wav".parse().unwrap(),
          }],
        }),
        title: Some("bar".parse().unwrap()),
        ..default()
      },
      "invalid path `foo.wav`: path must end in `.flac`, `.m4a`, or `.mp3`",
    );

    case(
      Metadata {
        media: Some(Media::Document {
          items: vec![Document {
            path: "foo.txt".parse().unwrap(),
          }],
        }),
        ..default()
      },
      "invalid path `foo.txt`: path must end in `.pdf`",
    );

    case(
      Metadata {
        media: Some(Media::Image {
          items: vec![Image {
            path: "foo.svg".parse().unwrap(),
          }],
        }),
        ..default()
      },
      "invalid path `foo.svg`: path must end in `.jpg` or `.png`",
    );

    case(
      Metadata {
        media: Some(Media::Video {
          items: vec![Video {
            placeholder: None,
            path: "foo.avi".parse().unwrap(),
          }],
        }),
        ..default()
      },
      "invalid path `foo.avi`: path must end in `.mp4` or `.webm`",
    );

    case(
      Metadata {
        package: Some(PackageMetadata {
          colophon: Some("foo".parse().unwrap()),
          creator: None,
          description: None,
          homepage: None,
          sources: None,
          time: None,
          title: None,
        }),
        ..default()
      },
      "invalid path `foo`: path must end in `.md` or `.txt`",
    );

    case(
      Metadata {
        readme: Some("foo".parse().unwrap()),
        ..default()
      },
      "invalid path `foo`: path must end in `.md` or `.txt`",
    );

    case(
      Metadata {
        rights: Some(Rights {
          basis: None,
          license: None,
          links: None,
          notices: None,
          status: crate::rights::Status::Licensed,
          texts: Some(vec!["foo".parse().unwrap()].try_into().unwrap()),
        }),
        ..default()
      },
      "invalid path `foo`: path must end in `.md` or `.txt`",
    );
  }

  #[test]
  fn valid_artwork() {
    #[track_caller]
    fn case(artwork: &str, bytes: Vec<u8>) {
      let (_tempdir, root) = tempdir();

      std::fs::write(root.join(artwork), bytes).unwrap();

      let metadata = Metadata {
        artwork: Some(artwork.parse().unwrap()),
        package: Some(PackageMetadata {
          colophon: Some("COLOPHON.md".parse().unwrap()),
          creator: None,
          description: None,
          homepage: None,
          sources: None,
          time: None,
          title: None,
        }),
        readme: Some("README.md".parse().unwrap()),
        ..default()
      };

      let paths = [artwork, "README.md", "COLOPHON.md"]
        .into_iter()
        .map(|path| path.parse::<RelativePath>().unwrap())
        .collect();

      let metadata = metadata.load(&root, true).unwrap();
      metadata.check_files(&paths).unwrap();
      metadata.validate(&root).unwrap();
    }

    case("cover.jpg", image(10, 10, ::image::ImageFormat::Jpeg));
    case("cover.png", image(20, 20, ::image::ImageFormat::Png));
  }

  #[test]
  fn valid_images() {
    let (_tempdir, root) = tempdir();

    std::fs::write(
      root.join("foo.jpg"),
      image(2, 1, ::image::ImageFormat::Jpeg),
    )
    .unwrap();
    std::fs::write(root.join("bar.png"), image(1, 2, ::image::ImageFormat::Png)).unwrap();

    let metadata = Metadata {
      media: Some(Media::Image {
        items: vec![
          Image {
            path: "foo.jpg".parse().unwrap(),
          },
          Image {
            path: "bar.png".parse().unwrap(),
          },
        ],
      }),
      ..default()
    };

    let paths = ["foo.jpg", "bar.png"]
      .into_iter()
      .map(|path| path.parse::<RelativePath>().unwrap())
      .collect();

    let metadata = metadata.load(&root, true).unwrap();
    metadata.check_files(&paths).unwrap();
    metadata.validate(&root).unwrap();
  }

  #[test]
  fn valid_video_placeholder() {
    let (_tempdir, root) = tempdir();

    std::fs::write(
      root.join("foo.mp4"),
      Mp4Builder::new().video_track(2, 1).build(),
    )
    .unwrap();
    std::fs::write(root.join("bar.png"), image(2, 1, ::image::ImageFormat::Png)).unwrap();

    let metadata = Metadata {
      media: Some(Media::Video {
        items: vec![Video {
          placeholder: Some("bar.png".parse().unwrap()),
          path: "foo.mp4".parse().unwrap(),
        }],
      }),
      ..default()
    };

    let paths = ["foo.mp4", "bar.png"]
      .into_iter()
      .map(|path| path.parse::<RelativePath>().unwrap())
      .collect();

    let metadata = metadata.load(&root, true).unwrap();

    let Some(crate::Media::Video { items }) = &metadata.media else {
      panic!();
    };

    assert_eq!(
      items[0].content.placeholder.as_ref().unwrap().path,
      "bar.png".parse::<RelativePath>().unwrap(),
    );

    metadata.check_files(&paths).unwrap();
    metadata.validate(&root).unwrap();
  }
}
