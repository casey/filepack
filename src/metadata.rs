use super::*;

/// Metadata describing a package's content.
#[expect(private_interfaces)]
#[skip_serializing_none]
#[derive(Clone, Debug, Default, Encode, Decode, Json, Magic, PartialEq, Serialize)]
#[deco(magic = MagicType::Metadata)]
pub struct Metadata {
  /// Cover art image. Must be square.
  #[n(1)]
  pub artwork: Option<Image>,
  /// Primary person or group who created the content.
  #[n(2)]
  pub creator: Option<Line>,
  /// Single-line description of the content.
  #[n(3)]
  pub description: Option<Line>,
  /// Official homepage of the content.
  #[n(4)]
  pub homepage: Option<CheckedUrl>,
  /// Two-letter ISO 639-1 code of the content's primary language.
  #[n(5)]
  pub language: Option<Language>,
  /// Metadata describing the media content of the package.
  #[n(6)]
  pub media: Option<Media>,
  /// Metadata describing the package itself, as opposed to its content.
  #[n(7)]
  pub package: Option<PackageMetadata>,
  /// Primary publisher of the content.
  #[n(8)]
  pub publisher: Option<Line>,
  /// Readme describing the content.
  #[n(9)]
  pub readme: Option<Text>,
  /// Rights statement for the content.
  #[n(10)]
  pub rights: Option<Rights>,
  /// Thumbnails generated for images in the package, keyed by the path of the original image.
  #[n(11)]
  pub thumbnails: Option<BTreeMap<RelativePath, Image>>,
  /// Time the content was created.
  #[n(12)]
  pub time: Option<Time>,
  /// Title of the content.
  #[n(13)]
  pub title: Option<Line>,
}

impl Metadata {
  pub(crate) const DECO_FILENAME: &'static str = "metadata.filemeta";
  pub(crate) const YAML_FILENAME: &'static str = "filepack.yaml";

  pub(crate) fn check_extras(
    &self,
    files: &HashSet<RelativePath>,
    empty: &[RelativePath],
  ) -> Result {
    let present = files
      .iter()
      .cloned()
      .chain(empty.iter().cloned())
      .collect::<HashSet<RelativePath>>();

    let referenced = self
      .files()
      .into_iter()
      .chain(iter::once(Self::YAML_FILENAME.parse().unwrap()))
      .chain(iter::once(Self::DECO_FILENAME.parse().unwrap()))
      .collect::<HashSet<RelativePath>>();

    let mut extra = present
      .difference(&referenced)
      .cloned()
      .collect::<Vec<RelativePath>>();

    if let Some(Media::Web) = self.media {
      extra.retain(|path| !path.starts_with("static"));
    }

    extra.sort();

    ensure! {
      extra.is_empty(),
      error::ExtraFiles { paths: extra },
    }

    Ok(())
  }

  pub(crate) fn check_files(&self, paths: &HashSet<RelativePath>) -> Result {
    if let Some(media) = &self.media
      && let Some(items) = media.items()
    {
      let mut seen = HashSet::new();
      for item in items {
        let path = item.path();
        ensure! {
          seen.insert(path),
          error::DuplicateItem { path },
        }
      }
    }

    for path in self.files() {
      ensure! {
        paths.contains(&path),
        error::MissingMetadataFile { path },
      }
    }

    Ok(())
  }

  pub(crate) fn check_texts(&self, root: &Utf8Path) -> Result {
    for text in self.texts() {
      text.check(root)?;
    }

    Ok(())
  }

  pub(crate) fn files(&self) -> Vec<RelativePath> {
    let mut files = Vec::new();

    if let Some(artwork) = &self.artwork {
      files.push(artwork.path.clone());
    }

    if let Some(package) = &self.package
      && let Some(colophon) = &package.colophon
    {
      files.push(colophon.path.clone());
    }

    if let Some(readme) = &self.readme {
      files.push(readme.path.clone());
    }

    if let Some(rights) = &self.rights
      && let Some(texts) = &rights.texts
    {
      files.extend(texts.iter().map(|text| text.path.clone()));
    }

    if let Some(media) = &self.media {
      match media {
        Media::Audio { items } => {
          files.extend(items.iter().map(|audio| audio.path().into()));
        }
        Media::Document { items } => {
          files.extend(items.iter().map(|document| document.path().into()));
        }
        Media::Image { items } => {
          files.extend(items.iter().map(|image| image.path().into()));
        }
        Media::Text { items } => {
          files.extend(items.iter().map(|text| text.path().into()));
        }
        Media::Video { items } => {
          for video in items {
            files.push(video.path().into());
            if let Some(placeholder) = &video.content.placeholder {
              files.push(placeholder.path.clone());
            }
          }
        }
        Media::Web => files.push("static/index.html".parse().unwrap()),
      }
    }

    if let Some(thumbnails) = &self.thumbnails {
      files.extend(thumbnails.values().map(|image| image.path.clone()));
    }

    files
  }

  pub(crate) fn generate(&mut self, root: &Utf8Path, overwrite: bool, quiet: bool) -> Result {
    assert!(self.thumbnails.is_none());

    let mut images = Vec::new();

    if let Some(artwork) = &self.artwork {
      images.push(artwork);
    }

    if let Some(Media::Image { items }) = &self.media {
      images.extend(items.iter().map(|item| &item.content));
    }

    if let Some(Media::Video { items }) = &self.media {
      for item in items {
        if let Some(placeholder) = &item.content.placeholder {
          images.push(placeholder);
        }
      }
    }

    if images.is_empty() {
      return Ok(());
    }

    let mut existing = HashMap::new();

    {
      let path = &root.join(Image::THUMBNAIL_DIR);
      if !overwrite && filesystem::exists(path)? {
        for entry in path
          .read_dir_utf8()
          .context(filesystem_error::Io { path })?
        {
          let entry = entry
            .context(filesystem_error::Io { path })?
            .path()
            .strip_prefix(root)
            .unwrap()
            .to_owned();
          existing.insert(entry.file_stem().unwrap().to_owned(), entry);
        }
      }
    }

    let mut destinations = HashMap::new();

    for image in &images {
      if let Some(path) = existing.get(image.path.stem()) {
        return Err(
          error::ThumbnailAlreadyExists {
            image: &image.path,
            path,
          }
          .build(),
        );
      }

      if let Some(first) = destinations.insert(image.thumbnail_stem(), image.path.clone()) {
        return Err(
          error::ThumbnailCollision {
            first,
            second: &image.path,
          }
          .build(),
        );
      }
    }

    let bar = ProgressBar::count(quiet, images.len().into_u64(), "thumbnails");

    let mut thumbnails = BTreeMap::new();

    for image in images {
      let thumbnail = image.create_thumbnail(root)?;

      bar.inc(1);

      let Some(thumbnail) = thumbnail else {
        continue;
      };

      let thumbnail = Image::load(root, thumbnail)?.content;

      thumbnails.insert(image.path.clone(), thumbnail);
    }

    if !thumbnails.is_empty() {
      self.thumbnails = Some(thumbnails);
    }

    Ok(())
  }

  pub(crate) fn info(&self, builder: InfoBuilder, identifier: PackageIdentifier) -> InfoBuilder {
    builder
      .optional("title", self.title.as_ref())
      .optional("creator", self.creator.as_ref())
      .optional("publisher", self.publisher.as_ref())
      .optional("time", self.time.as_ref())
      .optional("description", self.description.as_ref())
      .when(self.readme.is_some(), |builder| {
        builder.link(
          "readme",
          Link::new("view").href(PackageText::Readme.path(identifier)),
        )
      })
      .when_some(self.homepage.as_ref(), |builder, homepage| {
        builder.link("homepage", Link::new(homepage).href(homepage))
      })
      .optional("language", self.language.map(Language::name))
      .when_some(self.rights.as_ref(), |builder, rights| {
        builder.info("rights", rights.info(identifier))
      })
      .when_some(
        self
          .package
          .as_ref()
          .filter(|package| **package != PackageMetadata::default()),
        |builder, package| builder.info("package", package.info(identifier)),
      )
      .when_some(self.media.as_ref(), |builder, media| {
        media.info(builder, identifier)
      })
  }

  pub(crate) fn load(root: &Utf8Path) -> Result<Option<Self>> {
    let path = root.join(Self::DECO_FILENAME);

    let Some(deco) = filesystem::read_opt(&path)? else {
      return Ok(None);
    };

    let metadata = Self::decode_from_slice(&deco).context(error::DecodeMetadataDeco { path })?;

    Ok(Some(metadata))
  }

  pub(crate) fn texts(&self) -> Vec<&Text> {
    let mut texts = Vec::new();

    if let Some(package) = &self.package
      && let Some(colophon) = &package.colophon
    {
      texts.push(colophon);
    }

    if let Some(readme) = &self.readme {
      texts.push(readme);
    }

    if let Some(rights) = &self.rights
      && let Some(rights_texts) = &rights.texts
    {
      texts.extend(rights_texts.iter());
    }

    if let Some(Media::Text { items }) = &self.media {
      texts.extend(items.iter().map(|item| &item.content));
    }

    texts
  }

  pub(crate) fn thumbnail(&self, path: &RelativePath) -> Option<&Image> {
    self.thumbnails.as_ref()?.get(path)
  }

  pub(crate) fn validate(&self, root: &Utf8Path) -> Result {
    if let Some(artwork) = &self.artwork {
      ensure! {
        artwork.dimensions.width == artwork.dimensions.height,
        error::ArtworkAspectRatio {
          dimensions: artwork.dimensions,
          path: root.join(&artwork.path),
        }
      }
    }

    Ok(())
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn colophon_package(colophon: &str) -> PackageMetadata {
    PackageMetadata {
      colophon: Some(Text::new(colophon.parse().unwrap()).unwrap()),
      creator: None,
      description: None,
      homepage: None,
      sources: None,
      time: None,
      title: None,
    }
  }

  #[test]
  fn duplicate_items() {
    assert_eq!(
      Metadata {
        media: Some(Media::Image {
          items: vec![Item::test("foo.png"), Item::test("foo.png")],
        }),
        ..default()
      }
      .check_files(&["foo.png".parse().unwrap()].into())
      .unwrap_err()
      .to_string(),
      "duplicate item in metadata: `foo.png`",
    );
  }

  #[test]
  fn encoding() {
    assert_encoding(Metadata {
      artwork: Some(Image {
        alpha: true,
        bit_depth: 8,
        chroma_subsampling: Some(ChromaSubsampling::Yuv420),
        color_type: Decoded::Known(ColorType::Rgb),
        dimensions: Dimensions {
          height: 1,
          width: 1,
        },
        format: Decoded::Known(ImageFormat::Png),
        orientation: Orientation::new(),
        path: "cover.png".parse().unwrap(),
      }),
      creator: Some("foo".parse().unwrap()),
      description: Some("bar".parse().unwrap()),
      homepage: Some("http://example.com".parse().unwrap()),
      language: Some("en".parse().unwrap()),
      media: Some(Media::Audio {
        items: vec![Item {
          content: Audio {
            channels: 8,
            codec: Decoded::Known(AudioCodec::Flac),
            format: Decoded::Known(AudioFormat::Flac),
            path: "track.flac".parse().unwrap(),
            sample_bits: Some(7),
            sample_rate: 1,
            samples: 2,
            size: 9,
          },
          title: Some("foo".parse().unwrap()),
        }],
      }),
      package: Some(PackageMetadata {
        colophon: Some(Text::new("COLOPHON.md".parse().unwrap()).unwrap()),
        creator: Some("baz".parse().unwrap()),
        description: Some("qux".parse().unwrap()),
        homepage: Some("http://example.com/foo".parse().unwrap()),
        sources: None,
        time: Some("2024-01-01".parse().unwrap()),
        title: Some("foo-bar".parse().unwrap()),
      }),
      publisher: Some("qux".parse().unwrap()),
      readme: Some(Text::new("README.md".parse().unwrap()).unwrap()),
      rights: Some(Rights {
        basis: Some("foo".parse().unwrap()),
        license: None,
        links: Some(
          vec!["http://example.com/bar".parse().unwrap()]
            .try_into()
            .unwrap(),
        ),
        notices: Some(vec!["baz".parse().unwrap()].try_into().unwrap()),
        status: rights::Status::Unknown,
        texts: None,
      }),
      thumbnails: Some(
        [(
          "bar.png".parse().unwrap(),
          Image::test("thumbnails/bar.jpg"),
        )]
        .into(),
      ),
      time: Some("2024".parse().unwrap()),
      title: Some("foo".parse().unwrap()),
    });
  }

  #[test]
  fn files_include_audio_tracks() {
    let metadata = Metadata {
      media: Some(Media::Audio {
        items: vec![Item::test("foo.flac"), Item::test("bar.flac")],
      }),
      ..default()
    };

    assert_eq!(
      metadata.files(),
      vec![
        "foo.flac".parse::<RelativePath>().unwrap(),
        "bar.flac".parse().unwrap(),
      ],
    );
  }

  #[test]
  fn files_include_documents() {
    let metadata = Metadata {
      media: Some(Media::Document {
        items: vec![Item::test("foo.pdf"), Item::test("bar.pdf")],
      }),
      ..default()
    };

    assert_eq!(
      metadata.files(),
      vec![
        "foo.pdf".parse::<RelativePath>().unwrap(),
        "bar.pdf".parse().unwrap(),
      ],
    );
  }

  #[test]
  fn files_include_images() {
    let metadata = Metadata {
      media: Some(Media::Image {
        items: vec![Item::test("foo.png"), Item::test("bar.jpg")],
      }),
      ..default()
    };

    assert_eq!(
      metadata.files(),
      vec![
        "foo.png".parse::<RelativePath>().unwrap(),
        "bar.jpg".parse().unwrap(),
      ],
    );
  }

  #[test]
  fn files_include_texts() {
    let metadata = Metadata {
      media: Some(Media::Text {
        items: vec![Item::test("foo.md"), Item::test("bar.txt")],
      }),
      ..default()
    };

    assert_eq!(
      metadata.files(),
      vec![
        "foo.md".parse::<RelativePath>().unwrap(),
        "bar.txt".parse().unwrap(),
      ],
    );
  }

  #[test]
  fn files_include_thumbnails() {
    let metadata = Metadata {
      media: Some(Media::Image {
        items: vec![Item::test("foo.png")],
      }),
      thumbnails: Some(
        [(
          "foo.png".parse().unwrap(),
          Image::test("thumbnails/foo.jpg"),
        )]
        .into(),
      ),
      ..default()
    };

    assert_eq!(
      metadata.files(),
      vec![
        "foo.png".parse::<RelativePath>().unwrap(),
        "thumbnails/foo.jpg".parse().unwrap(),
      ],
    );
  }

  #[test]
  fn files_include_videos() {
    let mut bar = Item::<Video>::test("bar.mp4");
    bar.content.placeholder = Some(Image::test("baz.png"));

    let metadata = Metadata {
      media: Some(Media::Video {
        items: vec![Item::test("foo.mp4"), bar],
      }),
      ..default()
    };

    assert_eq!(
      metadata.files(),
      vec![
        "foo.mp4".parse::<RelativePath>().unwrap(),
        "bar.mp4".parse().unwrap(),
        "baz.png".parse().unwrap(),
      ],
    );
  }

  #[test]
  fn generate_includes_artwork() {
    let (_tempdir, root) = tempdir();

    std::fs::write(
      root.join("foo.png"),
      image(1280, 640, ::image::ImageFormat::Png),
    )
    .unwrap();
    std::fs::write(
      root.join("bar.png"),
      image(1280, 640, ::image::ImageFormat::Png),
    )
    .unwrap();

    let mut metadata = Metadata {
      artwork: Some(Image::test("foo.png")),
      media: Some(Media::Image {
        items: vec![Item::test("bar.png")],
      }),
      ..default()
    };

    metadata.generate(&root, false, true).unwrap();

    assert_eq!(
      metadata
        .thumbnails
        .unwrap()
        .into_iter()
        .map(|(path, thumbnail)| (path, thumbnail.path))
        .collect::<Vec<(RelativePath, RelativePath)>>(),
      vec![
        (
          "bar.png".parse().unwrap(),
          "thumbnails/bar.jpg".parse().unwrap(),
        ),
        (
          "foo.png".parse().unwrap(),
          "thumbnails/foo.jpg".parse().unwrap(),
        ),
      ],
    );
  }

  #[test]
  fn generate_includes_video_placeholders() {
    let (_tempdir, root) = tempdir();

    std::fs::write(
      root.join("bar.png"),
      image(1280, 640, ::image::ImageFormat::Png),
    )
    .unwrap();

    let mut metadata = Metadata {
      media: Some(Media::Video {
        items: vec![
          Item {
            content: Video {
              placeholder: Some(Image::test("bar.png")),
              ..Video::test("foo.mp4")
            },
            title: None,
          },
          Item::test("baz.mp4"),
        ],
      }),
      ..default()
    };

    metadata.generate(&root, false, true).unwrap();

    assert_eq!(
      metadata
        .thumbnails
        .unwrap()
        .into_iter()
        .map(|(path, thumbnail)| (path, thumbnail.path))
        .collect::<Vec<(RelativePath, RelativePath)>>(),
      vec![(
        "bar.png".parse().unwrap(),
        "thumbnails/bar.jpg".parse().unwrap(),
      )],
    );
  }

  #[test]
  fn generate_omits_thumbnails_when_all_skipped() {
    let (_tempdir, root) = tempdir();

    std::fs::write(root.join("foo.png"), image(1, 1, ::image::ImageFormat::Png)).unwrap();

    let mut metadata = Metadata {
      artwork: Some(Image::test("foo.png")),
      ..default()
    };

    metadata.generate(&root, false, true).unwrap();

    assert_eq!(metadata.thumbnails, None);
  }

  #[test]
  fn generate_populates_thumbnails() {
    let (_tempdir, root) = tempdir();

    std::fs::write(
      root.join("foo.png"),
      image(1280, 640, ::image::ImageFormat::Png),
    )
    .unwrap();

    let mut metadata = Metadata {
      artwork: Some(Image::test("foo.png")),
      ..default()
    };

    metadata.generate(&root, false, true).unwrap();

    assert_eq!(
      metadata
        .thumbnails
        .unwrap()
        .into_values()
        .collect::<Vec<Image>>(),
      vec![Image {
        alpha: false,
        bit_depth: 8,
        chroma_subsampling: Some(ChromaSubsampling::Yuv444),
        color_type: Decoded::Known(ColorType::Rgb),
        dimensions: Dimensions {
          height: 512,
          width: 1024,
        },
        format: Decoded::Known(ImageFormat::Jpeg),
        orientation: Orientation::new(),
        path: "thumbnails/foo.jpg".parse().unwrap(),
      }],
    );
  }

  #[test]
  fn generate_rejects_existing_thumbnails() {
    let (_tempdir, root) = tempdir();

    std::fs::create_dir(root.join("thumbnails")).unwrap();
    std::fs::write(root.join("thumbnails/foo.jpg"), "bar").unwrap();

    let mut metadata = Metadata {
      media: Some(Media::Image {
        items: vec![Item::test("foo.png")],
      }),
      ..default()
    };

    assert_eq!(
      metadata
        .generate(&root, false, true)
        .unwrap_err()
        .to_string(),
      "thumbnail for `foo.png` conflicts with `thumbnails/foo.jpg`, use `--force` to overwrite it"
        .replace('/', std::path::MAIN_SEPARATOR_STR),
    );
  }

  #[test]
  fn generate_rejects_thumbnail_collisions() {
    let (_tempdir, root) = tempdir();

    let mut metadata = Metadata {
      media: Some(Media::Image {
        items: vec![Item::test("foo.jpg"), Item::test("foo.png")],
      }),
      ..default()
    };

    assert_eq!(
      metadata
        .generate(&root, false, true)
        .unwrap_err()
        .to_string(),
      "thumbnail for `foo.png` conflicts with thumbnail for `foo.jpg`",
    );
  }

  #[test]
  fn generate_skips_larger_thumbnails() {
    let (_tempdir, root) = tempdir();

    std::fs::write(
      root.join("foo.png"),
      image(1280, 640, ::image::ImageFormat::Png),
    )
    .unwrap();
    std::fs::write(root.join("bar.png"), image(1, 1, ::image::ImageFormat::Png)).unwrap();

    let mut metadata = Metadata {
      media: Some(Media::Image {
        items: vec![Item::test("foo.png"), Item::test("bar.png")],
      }),
      ..default()
    };

    metadata.generate(&root, false, true).unwrap();

    assert_eq!(
      metadata
        .thumbnails
        .unwrap()
        .into_iter()
        .map(|(path, thumbnail)| (path, thumbnail.path))
        .collect::<Vec<(RelativePath, RelativePath)>>(),
      vec![(
        "foo.png".parse().unwrap(),
        "thumbnails/foo.jpg".parse().unwrap(),
      )],
    );

    assert!(!root.join("thumbnails/bar.jpg").exists());
  }

  fn image(width: u32, height: u32, image_format: ::image::ImageFormat) -> Vec<u8> {
    let mut buffer = io::Cursor::new(Vec::new());
    gradient(width, height)
      .write_to(&mut buffer, image_format)
      .unwrap();
    buffer.into_inner()
  }

  #[test]
  fn info_omits_empty_package() {
    let metadata = Metadata {
      package: Some(default()),
      ..default()
    };

    assert_eq!(
      metadata
        .info(InfoBuilder::new(), PackageIdentifier::Number(1))
        .build(),
      Info::Map(Vec::new()),
    );
  }

  #[test]
  fn missing_files() {
    #[track_caller]
    fn case(metadata: Metadata, filename: &str) {
      assert_eq!(
        metadata
          .check_files(&HashSet::new())
          .unwrap_err()
          .to_string(),
        format!("file referenced in metadata missing: `{filename}`"),
      );
    }

    case(
      Metadata {
        artwork: Some(Image::test("cover.png")),
        ..default()
      },
      "cover.png",
    );

    case(
      Metadata {
        readme: Some(Text::new("README.md".parse().unwrap()).unwrap()),
        ..default()
      },
      "README.md",
    );

    case(
      Metadata {
        package: Some(colophon_package("COLOPHON.md")),
        ..default()
      },
      "COLOPHON.md",
    );

    case(
      Metadata {
        rights: Some(Rights {
          basis: None,
          license: None,
          links: None,
          notices: None,
          status: rights::Status::Licensed,
          texts: Some(
            vec![Text::new("LICENSE.txt".parse().unwrap()).unwrap()]
              .try_into()
              .unwrap(),
          ),
        }),
        ..default()
      },
      "LICENSE.txt",
    );
  }
}
