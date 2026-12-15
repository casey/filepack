use super::*;

#[derive(Boilerplate)]
#[cfg_attr(test, derive(Default))]
pub struct PackageHtml {
  pub directory: Directory,
  pub fingerprint: Fingerprint,
  pub identifier: PackageIdentifier,
  pub metadata: Option<Metadata>,
  pub mounted: bool,
  pub next: Option<u64>,
  pub number: Option<u64>,
  pub owner: Option<Username>,
  pub parents: Vec<RevisionHash>,
  pub prev: Option<u64>,
  pub revision: Option<RevisionHash>,
  pub revisions: Option<u64>,
  pub signers: BTreeSet<PublicKey>,
  pub totals: Totals,
}

impl PackageHtml {
  fn info(&self) -> Info {
    InfoBuilder::new()
      .when_some(self.owner.as_ref(), |builder, owner| {
        builder.link("owner", Link::new(owner).href(format!("/@{owner}")))
      })
      .when_some(self.number, |builder, number| {
        builder.link(
          "number",
          Link::new(number).href(format!("/package/{number}")),
        )
      })
      .when_some(self.revision, |builder, revision| {
        builder.link(
          "revision",
          Link::new(revision)
            .href(format!("/package/{revision}"))
            .code(),
        )
      })
      .link(
        "fingerprint",
        Link::new(self.fingerprint)
          .href(format!("/package/{}", self.fingerprint))
          .code(),
      )
      .when_some(self.parents.first(), |builder, parent| {
        builder.link(
          "parent",
          Link::new(parent).href(format!("/package/{parent}")).code(),
        )
      })
      .when(self.parents.len() > 1, |builder| {
        builder.list(
          "merge parents",
          self.parents[1..]
            .iter()
            .map(|parent| Info::Link(Link::new(parent).href(format!("/package/{parent}")).code())),
        )
      })
      .when_some(self.revisions, |builder, revisions| {
        builder.link(
          "history",
          Link::new(Count::new(revisions, "revision"))
            .href(format!("/package/{}/history", self.identifier)),
        )
      })
      .when(!self.signers.is_empty(), |builder| {
        builder.list(
          "signatures",
          self
            .signers
            .iter()
            .map(|signer| Info::Link(Link::new(signer).href(format!("/key/{signer}")).code())),
        )
      })
      .value("size", format_size(self.totals.file_size))
      .link(
        "files",
        Link::new(Count::new(self.totals.files, "file"))
          .href(format!("/directory/{}", Hash::from(self.fingerprint))),
      )
      .when(self.mounted, |builder| {
        builder.link(
          "mount",
          Link::new("view").href(format!("/mount/{}/", self.identifier)),
        )
      })
      .when_some(self.metadata.as_ref(), |builder, metadata| {
        metadata.info(builder, self.identifier)
      })
      .build()
  }

  fn title(&self) -> Option<&str> {
    self.metadata.as_ref()?.title.as_deref()
  }

  fn videos(
    &self,
  ) -> impl Iterator<Item = (&Item<Video>, Duration, Option<&Image>, Option<Dimensions>)> {
    let metadata = self.metadata.as_ref().unwrap();

    let Media::Video { items } = metadata.media.as_ref().unwrap() else {
      unreachable!();
    };

    items.iter().map(|video| {
      let duration = Duration::from_millis(video.content.duration);

      let image = video
        .content
        .placeholder
        .as_ref()
        .map(|placeholder| metadata.thumbnail(&placeholder.path).unwrap_or(placeholder));

      let dimensions = image
        .map(Image::oriented_dimensions)
        .or_else(|| video.content.oriented_dimensions());

      (video, duration, image, dimensions)
    })
  }
}

impl Page for PackageHtml {
  fn next(&self) -> Option<String> {
    self.next.map(|number| format!("/package/{number}"))
  }

  fn open_graph_description(&self) -> Option<String> {
    let metadata = self.metadata.as_ref();

    if let Some(description) = metadata.and_then(|metadata| metadata.description.as_ref()) {
      return Some(description.to_string());
    }

    let ty = match metadata
      .and_then(|metadata| metadata.media.as_ref())
      .map(Media::ty)
    {
      Some(MediaType::Audio) => "Audio package",
      Some(MediaType::Document) => "Document package",
      Some(MediaType::Image) => "Image package",
      Some(MediaType::Text) => "Text package",
      Some(MediaType::Video) => "Video package",
      Some(MediaType::Web) => "Web package",
      None => "Package",
    };

    Some(format!(
      "{ty} with {} totaling {}",
      Count::new(self.totals.files, "file"),
      format_size(self.totals.file_size),
    ))
  }

  fn open_graph_image(&self) -> Option<OpenGraphImage> {
    OpenGraphImage::artwork(self.metadata.as_ref()?, self.fingerprint)
  }

  fn open_graph_title(&self) -> Option<String> {
    Some(self.title().unwrap_or(UNTITLED_PACKAGE).into())
  }

  fn prev(&self) -> Option<String> {
    self.prev.map(|number| format!("/package/{number}"))
  }

  fn stylesheet(&self) -> Option<&'static str> {
    Some("/static/package.css")
  }

  fn title(&self) -> String {
    format!("{} · Filepack", self.title().unwrap_or(UNTITLED_PACKAGE))
  }

  fn up(&self) -> Option<String> {
    Some("/".into())
  }
}

#[cfg(test)]
mod tests {
  use {super::*, pretty_assertions::assert_eq};

  #[test]
  fn audio() {
    let metadata = Metadata {
      media: Some(Media::Audio {
        items: vec![
          Item {
            content: Audio {
              channels: 2,
              codec: Decoded::Known(AudioCodec::Flac),
              format: Decoded::Known(AudioFormat::Flac),
              path: "foo.flac".parse().unwrap(),
              sample_bits: Some(16),
              sample_rate: 44100,
              samples: 9_922_500,
              size: 0,
            },
            title: Some("foo".parse().unwrap()),
          },
          Item {
            content: Audio {
              channels: 2,
              codec: Decoded::Known(AudioCodec::Flac),
              format: Decoded::Known(AudioFormat::Flac),
              path: "bar.flac".parse().unwrap(),
              sample_bits: Some(24),
              sample_rate: 96000,
              samples: 96000,
              size: 0,
            },
            title: None,
          },
        ],
      }),
      rights: Some(Rights {
        basis: None,
        license: Some("LicenseRef-foo".parse().unwrap()),
        links: None,
        notices: None,
        status: rights::Status::Licensed,
        texts: Some(
          vec![Text::new("foo/LICENSE.txt".parse().unwrap()).unwrap()]
            .try_into()
            .unwrap(),
        ),
      }),
      ..default()
    };

    assert_eq!(
      PackageHtml {
        fingerprint: Fingerprint::EXAMPLE.parse().unwrap(),
        identifier: PackageIdentifier::Fingerprint(Fingerprint::EXAMPLE.parse().unwrap()),
        metadata: Some(metadata),
        number: Some(1),
        totals: Totals {
          directories: 0,
          directory_size: 0,
          file_size: 6,
          files: 2,
        },
        ..default()
      }
      .to_string(),
      unindent(&format!(
        "
          <dl>
            <div>
              <dt>number</dt>
              <dd>
                <a href='/package/1'>1</a>

              </dd>
            </div>
            <div>
              <dt>fingerprint</dt>
              <dd>
                <a href='/package/{fingerprint}'><code>{fingerprint}</code></a>

              </dd>
            </div>
            <div>
              <dt>size</dt>
              <dd>
                6 B

              </dd>
            </div>
            <div>
              <dt>files</dt>
              <dd>
                <a href='/directory/{directory}'>2 files</a>

              </dd>
            </div>
            <div>
              <dt>rights</dt>
              <dd>
                <dl>
            <div>
              <dt>status</dt>
              <dd>
                licensed

              </dd>
            </div>
            <div>
              <dt>license</dt>
              <dd>
                LicenseRef-foo

              </dd>
            </div>
            <div>
              <dt>texts</dt>
              <dd>
                <ol role=list>
            <li>
              <a href='/package/{fingerprint}/license/1'>foo/LICENSE.txt</a>

            </li>
          </ol>

              </dd>
            </div>
          </dl>

              </dd>
            </div>
            <div>
              <dt>media</dt>
              <dd>
                <a href='/package/{fingerprint}/media'>audio</a>

              </dd>
            </div>
            <div>
              <dt>tracks</dt>
              <dd>
                2

              </dd>
            </div>
            <div>
              <dt>duration</dt>
              <dd>
                3:46

              </dd>
            </div>
            <div>
              <dt>format</dt>
              <dd>
                <ol role=list>
            <li>
              FLAC

            </li>
          </ol>

              </dd>
            </div>
          </dl>

          <ol>
            <li>
              <a href=/package/{fingerprint}/item/1>foo</a>
              <time datetime=PT3M45S>3:45</time>
            </li>
            <li>
              <a href=/package/{fingerprint}/item/2>Track 2</a>
              <time datetime=PT0M1S>0:01</time>
            </li>
          </ol>
        ",
        directory = Hash::from(Fingerprint::EXAMPLE.parse::<Fingerprint>().unwrap()),
        fingerprint = Fingerprint::EXAMPLE,
      )),
    );
  }

  #[test]
  fn document() {
    assert_eq!(
      PackageHtml {
        fingerprint: Fingerprint::EXAMPLE.parse().unwrap(),
        identifier: PackageIdentifier::Fingerprint(Fingerprint::EXAMPLE.parse().unwrap()),
        metadata: Some(Metadata {
          media: Some(Media::Document {
            items: vec![Item::test("foo.pdf"), Item::test("bar.pdf")],
          }),
          ..default()
        }),
        ..default()
      }
      .to_string(),
      unindent(&format!(
        "
          <dl>
            <div>
              <dt>fingerprint</dt>
              <dd>
                <a href='/package/{fingerprint}'><code>{fingerprint}</code></a>

              </dd>
            </div>
            <div>
              <dt>size</dt>
              <dd>
                0 B

              </dd>
            </div>
            <div>
              <dt>files</dt>
              <dd>
                <a href='/directory/{directory}'>0 files</a>

              </dd>
            </div>
            <div>
              <dt>media</dt>
              <dd>
                <a href='/package/{fingerprint}/media'>document</a>

              </dd>
            </div>
            <div>
              <dt>documents</dt>
              <dd>
                2

              </dd>
            </div>
            <div>
              <dt>pages</dt>
              <dd>
                2

              </dd>
            </div>
            <div>
              <dt>format</dt>
              <dd>
                <ol role=list>
            <li>
              PDF

            </li>
          </ol>

              </dd>
            </div>
          </dl>

          <table>
            <thead>
              <tr>
                <th>open</th>
                <th>download</th>
              </tr>
            </thead>
            <tbody>
            </tbody>
          </table>

        ",
        directory = Hash::from(Fingerprint::EXAMPLE.parse::<Fingerprint>().unwrap()),
        fingerprint = Fingerprint::EXAMPLE,
      )),
    );
  }

  #[test]
  fn duration_saturates() {
    let audio = Item {
      content: Audio {
        channels: 2,
        codec: Decoded::Known(AudioCodec::Flac),
        format: Decoded::Known(AudioFormat::Flac),
        path: "foo.flac".parse().unwrap(),
        sample_bits: Some(16),
        sample_rate: 1,
        samples: u64::MAX,
        size: 0,
      },
      title: Some("foo".parse().unwrap()),
    };

    let metadata = Metadata {
      media: Some(Media::Audio {
        items: vec![audio.clone(), audio],
      }),
      ..default()
    };

    assert_eq!(
      PackageHtml {
        fingerprint: Fingerprint::EXAMPLE.parse().unwrap(),
        identifier: PackageIdentifier::Fingerprint(Fingerprint::EXAMPLE.parse().unwrap()),
        metadata: Some(metadata),
        number: Some(1),
        totals: Totals {
          directories: 0,
          directory_size: 0,
          file_size: 6,
          files: 2,
        },
        ..default()
      }
      .to_string(),
      unindent(&format!(
        "
          <dl>
            <div>
              <dt>number</dt>
              <dd>
                <a href='/package/1'>1</a>

              </dd>
            </div>
            <div>
              <dt>fingerprint</dt>
              <dd>
                <a href='/package/{fingerprint}'><code>{fingerprint}</code></a>

              </dd>
            </div>
            <div>
              <dt>size</dt>
              <dd>
                6 B

              </dd>
            </div>
            <div>
              <dt>files</dt>
              <dd>
                <a href='/directory/{directory}'>2 files</a>

              </dd>
            </div>
            <div>
              <dt>media</dt>
              <dd>
                <a href='/package/{fingerprint}/media'>audio</a>

              </dd>
            </div>
            <div>
              <dt>tracks</dt>
              <dd>
                2

              </dd>
            </div>
            <div>
              <dt>duration</dt>
              <dd>
                5124095576030431:00:15

              </dd>
            </div>
            <div>
              <dt>format</dt>
              <dd>
                <ol role=list>
            <li>
              FLAC

            </li>
          </ol>

              </dd>
            </div>
          </dl>

          <ol>
            <li>
              <a href=/package/{fingerprint}/item/1>foo</a>
              <time datetime=PT5124095576030431H0M15S>5124095576030431:00:15</time>
            </li>
            <li>
              <a href=/package/{fingerprint}/item/2>foo</a>
              <time datetime=PT5124095576030431H0M15S>5124095576030431:00:15</time>
            </li>
          </ol>
        ",
        directory = Hash::from(Fingerprint::EXAMPLE.parse::<Fingerprint>().unwrap()),
        fingerprint = Fingerprint::EXAMPLE,
      )),
    );
  }

  #[test]
  fn image() {
    let metadata = Metadata {
      media: Some(Media::Image {
        items: vec![
          Item {
            content: Image {
              alpha: false,
              bit_depth: 8,
              chroma_subsampling: None,
              color_type: Decoded::Known(ColorType::Rgb),
              dimensions: Dimensions {
                height: 1,
                width: 2,
              },
              format: Decoded::Known(ImageFormat::Png),
              orientation: Orientation::new(),
              path: "foo.png".parse().unwrap(),
            },
            title: None,
          },
          Item {
            content: Image {
              alpha: false,
              bit_depth: 8,
              chroma_subsampling: None,
              color_type: Decoded::Known(ColorType::Rgb),
              dimensions: Dimensions::default(),
              format: Decoded::Known(ImageFormat::Jpeg),
              orientation: Orientation::new(),
              path: "bar.jpg".parse().unwrap(),
            },
            title: Some("quux".parse().unwrap()),
          },
          Item {
            content: Image {
              alpha: false,
              bit_depth: 8,
              chroma_subsampling: None,
              color_type: Decoded::Known(ColorType::Rgb),
              dimensions: Dimensions {
                height: 1,
                width: 2,
              },
              format: Decoded::Known(ImageFormat::Png),
              orientation: Orientation::new(),
              path: "baz.png".parse().unwrap(),
            },
            title: None,
          },
        ],
      }),
      publisher: Some("qux".parse().unwrap()),
      rights: Some(Rights {
        basis: None,
        license: None,
        links: None,
        notices: None,
        status: rights::Status::PublicDomain,
        texts: None,
      }),
      ..default()
    };

    assert_eq!(
      PackageHtml {
        fingerprint: Fingerprint::EXAMPLE.parse().unwrap(),
        identifier: PackageIdentifier::Fingerprint(Fingerprint::EXAMPLE.parse().unwrap()),
        metadata: Some(metadata),
        number: Some(1),
        totals: Totals {
          directories: 0,
          directory_size: 0,
          file_size: 9,
          files: 3,
        },
        ..default()
      }
      .to_string(),
      unindent(&format!(
        r#"
          <dl>
            <div>
              <dt>number</dt>
              <dd>
                <a href='/package/1'>1</a>

              </dd>
            </div>
            <div>
              <dt>fingerprint</dt>
              <dd>
                <a href='/package/{fingerprint}'><code>{fingerprint}</code></a>

              </dd>
            </div>
            <div>
              <dt>size</dt>
              <dd>
                9 B

              </dd>
            </div>
            <div>
              <dt>files</dt>
              <dd>
                <a href='/directory/{directory}'>3 files</a>

              </dd>
            </div>
            <div>
              <dt>publisher</dt>
              <dd>
                qux

              </dd>
            </div>
            <div>
              <dt>rights</dt>
              <dd>
                <dl>
            <div>
              <dt>status</dt>
              <dd>
                public domain

              </dd>
            </div>
          </dl>

              </dd>
            </div>
            <div>
              <dt>media</dt>
              <dd>
                <a href='/package/{fingerprint}/media'>image</a>

              </dd>
            </div>
            <div>
              <dt>images</dt>
              <dd>
                3

              </dd>
            </div>
            <div>
              <dt>format</dt>
              <dd>
                <ol role=list>
            <li>
              PNG

            </li>
            <li>
              JPEG

            </li>
          </ol>

              </dd>
            </div>
          </dl>

          <ul class=thumbnails role=list>
            <li style="--aspect-ratio: 2 / 1">
              <a href=/package/{fingerprint}/item/1>
                <figure>
                  <img loading=lazy src=/media/image/{fingerprint}/item/1/thumbnail>
                </figure>
              </a>
            </li>
            <li style="--aspect-ratio: 1 / 1">
              <a href=/package/{fingerprint}/item/2>
                <figure>
                  <img loading=lazy src=/media/image/{fingerprint}/item/2/thumbnail>
                  <figcaption>quux</figcaption>
                </figure>
              </a>
            </li>
            <li style="--aspect-ratio: 2 / 1">
              <a href=/package/{fingerprint}/item/3>
                <figure>
                  <img loading=lazy src=/media/image/{fingerprint}/item/3/thumbnail>
                </figure>
              </a>
            </li>
          </ul>
        "#,
        directory = Hash::from(Fingerprint::EXAMPLE.parse::<Fingerprint>().unwrap()),
        fingerprint = Fingerprint::EXAMPLE,
      )),
    );
  }

  #[test]
  fn links_by_number() {
    let metadata = Metadata {
      media: Some(Media::Audio {
        items: vec![Item {
          content: Audio {
            channels: 2,
            codec: Decoded::Known(AudioCodec::Flac),
            format: Decoded::Known(AudioFormat::Flac),
            path: "foo.flac".parse().unwrap(),
            sample_bits: Some(16),
            sample_rate: 44100,
            samples: 9_922_500,
            size: 0,
          },
          title: Some("foo".parse().unwrap()),
        }],
      }),
      ..default()
    };

    assert_eq!(
      PackageHtml {
        fingerprint: Fingerprint::EXAMPLE.parse().unwrap(),
        identifier: PackageIdentifier::Number(1),
        metadata: Some(metadata),
        mounted: true,
        number: Some(1),
        owner: Some("bar".parse().unwrap()),
        parents: vec![
          RevisionHash::EXAMPLE.parse().unwrap(),
          RevisionHash::from(Hash::bytes(b"foo")),
        ],
        revision: Some(RevisionHash::EXAMPLE.parse().unwrap()),
        revisions: Some(2),
        signers: BTreeSet::from([PublicKey::EXAMPLE.parse().unwrap()]),
        totals: Totals {
          directories: 0,
          directory_size: 0,
          file_size: 3,
          files: 1,
        },
        ..default()
      }
      .to_string(),
      unindent(&format!(
        "
          <dl>
            <div>
              <dt>owner</dt>
              <dd>
                <a href='/@bar'>bar</a>

              </dd>
            </div>
            <div>
              <dt>number</dt>
              <dd>
                <a href='/package/1'>1</a>

              </dd>
            </div>
            <div>
              <dt>revision</dt>
              <dd>
                <a href='/package/{revision}'><code>{revision}</code></a>

              </dd>
            </div>
            <div>
              <dt>fingerprint</dt>
              <dd>
                <a href='/package/{fingerprint}'><code>{fingerprint}</code></a>

              </dd>
            </div>
            <div>
              <dt>parent</dt>
              <dd>
                <a href='/package/{revision}'><code>{revision}</code></a>

              </dd>
            </div>
            <div>
              <dt>merge parents</dt>
              <dd>
                <ol role=list>
            <li>
              <a href='/package/{merge}'><code>{merge}</code></a>

            </li>
          </ol>

              </dd>
            </div>
            <div>
              <dt>history</dt>
              <dd>
                <a href='/package/1/history'>2 revisions</a>

              </dd>
            </div>
            <div>
              <dt>signatures</dt>
              <dd>
                <ol role=list>
            <li>
              <a href='/key/{key}'><code>{key}</code></a>

            </li>
          </ol>

              </dd>
            </div>
            <div>
              <dt>size</dt>
              <dd>
                3 B

              </dd>
            </div>
            <div>
              <dt>files</dt>
              <dd>
                <a href='/directory/{directory}'>1 file</a>

              </dd>
            </div>
            <div>
              <dt>mount</dt>
              <dd>
                <a href='/mount/1/'>view</a>

              </dd>
            </div>
            <div>
              <dt>media</dt>
              <dd>
                <a href='/package/1/media'>audio</a>

              </dd>
            </div>
            <div>
              <dt>tracks</dt>
              <dd>
                1

              </dd>
            </div>
            <div>
              <dt>duration</dt>
              <dd>
                3:45

              </dd>
            </div>
            <div>
              <dt>format</dt>
              <dd>
                <ol role=list>
            <li>
              FLAC

            </li>
          </ol>

              </dd>
            </div>
          </dl>

          <ol>
            <li>
              <a href=/package/1/item/1>foo</a>
              <time datetime=PT3M45S>3:45</time>
            </li>
          </ol>
        ",
        directory = Hash::from(Fingerprint::EXAMPLE.parse::<Fingerprint>().unwrap()),
        fingerprint = Fingerprint::EXAMPLE,
        key = PublicKey::EXAMPLE,
        merge = RevisionHash::from(Hash::bytes(b"foo")),
        revision = RevisionHash::EXAMPLE,
      )),
    );
  }

  #[test]
  fn navigation() {
    let mut html = PackageHtml {
      fingerprint: Fingerprint::EXAMPLE.parse().unwrap(),
      identifier: PackageIdentifier::Number(2),
      next: Some(3),
      number: Some(2),
      prev: Some(1),
      ..default()
    };

    assert_eq!(html.next(), Some("/package/3".into()));
    assert_eq!(html.prev(), Some("/package/1".into()));
    assert_eq!(html.up(), Some("/".into()));

    html.next = None;
    html.prev = None;

    assert_eq!(html.next(), None);
    assert_eq!(html.prev(), None);
  }

  #[test]
  fn open_graph_metadata() {
    let html = PackageHtml {
      fingerprint: Fingerprint::EXAMPLE.parse().unwrap(),
      identifier: PackageIdentifier::Fingerprint(Fingerprint::EXAMPLE.parse().unwrap()),
      metadata: Some(Metadata {
        artwork: Some(Image {
          alpha: false,
          bit_depth: 8,
          chroma_subsampling: None,
          color_type: Decoded::Known(ColorType::Rgb),
          dimensions: Dimensions {
            height: 1,
            width: 2,
          },
          format: Decoded::Known(ImageFormat::Png),
          orientation: Orientation {
            mirrored: false,
            rotation: Rotation::R90,
          },
          path: "foo.png".parse().unwrap(),
        }),
        description: Some("bar".parse().unwrap()),
        title: Some("baz".parse().unwrap()),
        ..default()
      }),
      number: Some(1),
      ..default()
    };

    assert_eq!(
      html.open_graph_image(),
      Some(OpenGraphImage {
        alt: "Artwork for baz".into(),
        dimensions: Dimensions {
          height: 2,
          width: 1,
        },
        path: format!("artwork/{}", Fingerprint::EXAMPLE),
      }),
    );

    assert_eq!(html.open_graph_description(), Some("bar".into()));

    assert_eq!(html.open_graph_title(), Some("baz".into()));

    let mut html = html;

    html.metadata.as_mut().unwrap().thumbnails = Some(
      [(
        "foo.png".parse().unwrap(),
        Image {
          alpha: false,
          bit_depth: 8,
          chroma_subsampling: None,
          color_type: Decoded::Known(ColorType::Rgb),
          dimensions: Dimensions {
            height: 3,
            width: 4,
          },
          format: Decoded::Known(ImageFormat::Jpeg),
          orientation: Orientation::default(),
          path: "thumbnails/foo.jpg".parse().unwrap(),
        },
      )]
      .into(),
    );

    assert_eq!(
      html.open_graph_image(),
      Some(OpenGraphImage {
        alt: "Artwork for baz".into(),
        dimensions: Dimensions {
          height: 3,
          width: 4,
        },
        path: format!("artwork/{}/thumbnail", Fingerprint::EXAMPLE),
      }),
    );

    let html = PackageHtml {
      fingerprint: Fingerprint::EXAMPLE.parse().unwrap(),
      identifier: PackageIdentifier::Fingerprint(Fingerprint::EXAMPLE.parse().unwrap()),
      number: Some(1),
      ..default()
    };

    assert_eq!(html.open_graph_image(), None);
    assert_eq!(
      html.open_graph_description(),
      Some("Package with 0 files totaling 0 B".into()),
    );

    let html = PackageHtml {
      metadata: Some(Metadata {
        media: Some(Media::Web),
        ..default()
      }),
      totals: Totals {
        directories: 0,
        directory_size: 0,
        file_size: 2048,
        files: 1,
      },
      ..html
    };

    assert_eq!(
      html.open_graph_description(),
      Some("Web package with 1 file totaling 2 KiB".into()),
    );
    assert_eq!(html.open_graph_title(), Some("Untitled package".into()));
    assert_eq!(Page::title(&html), "Untitled package · Filepack");
  }

  #[test]
  fn package() {
    let metadata = Metadata {
      language: Some("en".parse().unwrap()),
      package: Some(PackageMetadata {
        colophon: Some(Text::new("COLOPHON.md".parse().unwrap()).unwrap()),
        creator: Some("foo".parse().unwrap()),
        description: Some("bar".parse().unwrap()),
        homepage: Some("http://example.com".parse().unwrap()),
        sources: Some(
          vec!["http://example.com/bar".parse().unwrap()]
            .try_into()
            .unwrap(),
        ),
        time: Some("2024-01-01".parse().unwrap()),
        title: Some("baz".parse().unwrap()),
      }),
      readme: Some(Text::new("README.md".parse().unwrap()).unwrap()),
      rights: Some(Rights {
        basis: Some("qux".parse().unwrap()),
        license: Some("CC0-1.0".parse().unwrap()),
        links: Some(
          vec!["http://example.com/foo".parse().unwrap()]
            .try_into()
            .unwrap(),
        ),
        notices: Some(vec!["bob".parse().unwrap()].try_into().unwrap()),
        status: rights::Status::Licensed,
        texts: None,
      }),
      ..default()
    };

    let mut directory = Directory::new();
    directory.insert_entry("foo", Entry::file(Hash::bytes(b"foo"), 3));

    assert_eq!(
      PackageHtml {
        directory,
        fingerprint: Fingerprint::EXAMPLE.parse().unwrap(),
        identifier: PackageIdentifier::Fingerprint(Fingerprint::EXAMPLE.parse().unwrap()),
        metadata: Some(metadata),
        number: Some(1),
        totals: Totals {
          directories: 0,
          directory_size: 0,
          file_size: 3,
          files: 1,
        },
        ..default()
      }
      .to_string(),
      unindent(&format!(
        "
          <dl>
            <div>
              <dt>number</dt>
              <dd>
                <a href='/package/1'>1</a>

              </dd>
            </div>
            <div>
              <dt>fingerprint</dt>
              <dd>
                <a href='/package/{fingerprint}'><code>{fingerprint}</code></a>

              </dd>
            </div>
            <div>
              <dt>size</dt>
              <dd>
                3 B

              </dd>
            </div>
            <div>
              <dt>files</dt>
              <dd>
                <a href='/directory/{directory}'>1 file</a>

              </dd>
            </div>
            <div>
              <dt>readme</dt>
              <dd>
                <a href='/package/{fingerprint}/readme'>view</a>

              </dd>
            </div>
            <div>
              <dt>language</dt>
              <dd>
                English

              </dd>
            </div>
            <div>
              <dt>rights</dt>
              <dd>
                <dl>
            <div>
              <dt>status</dt>
              <dd>
                licensed

              </dd>
            </div>
            <div>
              <dt>license</dt>
              <dd>
                <a href='https://spdx.org/licenses/CC0-1.0.html' title='Creative Commons Zero v1.0 Universal'>CC0-1.0</a>

              </dd>
            </div>
            <div>
              <dt>notices</dt>
              <dd>
                <ol role=list>
            <li>
              bob

            </li>
          </ol>

              </dd>
            </div>
            <div>
              <dt>basis</dt>
              <dd>
                qux

              </dd>
            </div>
            <div>
              <dt>links</dt>
              <dd>
                <ol role=list>
            <li>
              <a href='http://example.com/foo'>http://example.com/foo</a>

            </li>
          </ol>

              </dd>
            </div>
          </dl>

              </dd>
            </div>
            <div>
              <dt>package</dt>
              <dd>
                <dl>
            <div>
              <dt>title</dt>
              <dd>
                baz

              </dd>
            </div>
            <div>
              <dt>creator</dt>
              <dd>
                foo

              </dd>
            </div>
            <div>
              <dt>time</dt>
              <dd>
                2024-01-01

              </dd>
            </div>
            <div>
              <dt>description</dt>
              <dd>
                bar

              </dd>
            </div>
            <div>
              <dt>colophon</dt>
              <dd>
                <a href='/package/{fingerprint}/colophon'>view</a>

              </dd>
            </div>
            <div>
              <dt>homepage</dt>
              <dd>
                <a href='http://example.com'>http://example.com</a>

              </dd>
            </div>
            <div>
              <dt>sources</dt>
              <dd>
                <ol role=list>
            <li>
              <a href='http://example.com/bar'>http://example.com/bar</a>

            </li>
          </ol>

              </dd>
            </div>
          </dl>

              </dd>
            </div>
          </dl>

          <table>
            <thead>
              <tr>
                <th>open</th>
                <th>download</th>
              </tr>
            </thead>
            <tbody>
              <tr>
                <td><a>foo</a></td>
                <td class=right><a href=/file/{foo} download=\"foo\">3 B</a></td>
              </tr>
            </tbody>
          </table>

        ",
        directory = Hash::from(Fingerprint::EXAMPLE.parse::<Fingerprint>().unwrap()),
        fingerprint = Fingerprint::EXAMPLE,
        foo = Hash::bytes(b"foo"),
      )),
    );
  }

  #[test]
  fn text() {
    assert_eq!(
      PackageHtml {
        fingerprint: Fingerprint::EXAMPLE.parse().unwrap(),
        identifier: PackageIdentifier::Fingerprint(Fingerprint::EXAMPLE.parse().unwrap()),
        metadata: Some(Metadata {
          media: Some(Media::Text {
            items: vec![
              Item {
                content: Text::test("foo.md"),
                title: Some("bar".parse().unwrap()),
              },
              Item::test("baz.txt"),
            ],
          }),
          ..default()
        }),
        ..default()
      }
      .to_string(),
      unindent(&format!(
        "
          <dl>
            <div>
              <dt>fingerprint</dt>
              <dd>
                <a href='/package/{fingerprint}'><code>{fingerprint}</code></a>

              </dd>
            </div>
            <div>
              <dt>size</dt>
              <dd>
                0 B

              </dd>
            </div>
            <div>
              <dt>files</dt>
              <dd>
                <a href='/directory/{directory}'>0 files</a>

              </dd>
            </div>
            <div>
              <dt>media</dt>
              <dd>
                <a href='/package/{fingerprint}/media'>text</a>

              </dd>
            </div>
            <div>
              <dt>texts</dt>
              <dd>
                2

              </dd>
            </div>
            <div>
              <dt>format</dt>
              <dd>
                <ol role=list>
            <li>
              Markdown

            </li>
            <li>
              plain text

            </li>
          </ol>

              </dd>
            </div>
          </dl>

          <ol>
            <li>
              <a href=/package/{fingerprint}/item/1>bar</a>
            </li>
            <li>
              <a href=/package/{fingerprint}/item/2>Text 2</a>
            </li>
          </ol>
        ",
        directory = Hash::from(Fingerprint::EXAMPLE.parse::<Fingerprint>().unwrap()),
        fingerprint = Fingerprint::EXAMPLE,
      )),
    );
  }

  #[test]
  fn video() {
    let metadata = Metadata {
      media: Some(Media::Video {
        items: vec![
          Item {
            content: Video {
              duration: 225_000,
              format: Decoded::Known(VideoFormat::Mp4),
              path: "foo.mp4".parse().unwrap(),
              placeholder: None,
              tracks: vec![
                Track {
                  codec: Decoded::Known(TrackCodec::H264),
                  info: Decoded::Known(TrackInfo::Video {
                    bit_depth: 8,
                    chroma_subsampling: Some(ChromaSubsampling::Yuv420),
                    dimensions: Dimensions {
                      height: 1,
                      width: 2,
                    },
                    frames: 0,
                    orientation: Orientation::new(),
                  }),
                  size: 0,
                },
                Track {
                  codec: Decoded::Known(TrackCodec::Aac),
                  info: Decoded::Known(TrackInfo::Audio {
                    channels: 2,
                    sample_rate: 44100,
                  }),
                  size: 0,
                },
              ],
            },
            title: None,
          },
          Item {
            content: Video {
              placeholder: Some(Image {
                dimensions: Dimensions {
                  height: 2,
                  width: 4,
                },
                ..Image::test("bar.png")
              }),
              ..Video::test("bar.mp4")
            },
            title: Some("bar".parse().unwrap()),
          },
          Item {
            content: Video {
              placeholder: Some(Image {
                dimensions: Dimensions {
                  height: 2,
                  width: 1,
                },
                ..Image::test("baz.png")
              }),
              ..Video::test("baz.mp4")
            },
            title: None,
          },
          Item::test("qux.mp4"),
        ],
      }),
      thumbnails: Some(
        [(
          "bar.png".parse().unwrap(),
          Image {
            dimensions: Dimensions {
              height: 1,
              width: 2,
            },
            ..Image::test("thumbnails/bar.jpg")
          },
        )]
        .into(),
      ),
      ..default()
    };

    assert_eq!(
      PackageHtml {
        fingerprint: Fingerprint::EXAMPLE.parse().unwrap(),
        identifier: PackageIdentifier::Fingerprint(Fingerprint::EXAMPLE.parse().unwrap()),
        metadata: Some(metadata),
        number: Some(1),
        totals: Totals {
          directories: 0,
          directory_size: 0,
          file_size: 3,
          files: 1,
        },
        ..default()
      }
      .to_string(),
      unindent(&format!(
        "
          <dl>
            <div>
              <dt>number</dt>
              <dd>
                <a href='/package/1'>1</a>

              </dd>
            </div>
            <div>
              <dt>fingerprint</dt>
              <dd>
                <a href='/package/{fingerprint}'><code>{fingerprint}</code></a>

              </dd>
            </div>
            <div>
              <dt>size</dt>
              <dd>
                3 B

              </dd>
            </div>
            <div>
              <dt>files</dt>
              <dd>
                <a href='/directory/{directory}'>1 file</a>

              </dd>
            </div>
            <div>
              <dt>media</dt>
              <dd>
                <a href='/package/{fingerprint}/media'>video</a>

              </dd>
            </div>
            <div>
              <dt>videos</dt>
              <dd>
                4

              </dd>
            </div>
            <div>
              <dt>duration</dt>
              <dd>
                3:48

              </dd>
            </div>
            <div>
              <dt>format</dt>
              <dd>
                <ol role=list>
            <li>
              MP4

            </li>
          </ol>

              </dd>
            </div>
          </dl>

          <ol class=thumbnails role=list>
            <li style=\"--aspect-ratio: 2 / 1\">
              <a href=/package/{fingerprint}/item/1>
                <div class=caption>
                  <time datetime=PT3M45S>3:45</time>
                </div>
              </a>
            </li>
            <li style=\"--aspect-ratio: 2 / 1\">
              <a href=/package/{fingerprint}/item/2>
                <img loading=lazy src=/media/video/{fingerprint}/item/2/placeholder/thumbnail>
                <div class=caption>
                  <span class=title>bar</span>
                  <time datetime=PT0M1S>0:01</time>
                </div>
              </a>
            </li>
            <li style=\"--aspect-ratio: 1 / 2\">
              <a href=/package/{fingerprint}/item/3>
                <img loading=lazy src=/media/video/{fingerprint}/item/3/placeholder/thumbnail>
                <div class=caption>
                  <time datetime=PT0M1S>0:01</time>
                </div>
              </a>
            </li>
            <li>
              <a href=/package/{fingerprint}/item/4>
                <div class=caption>
                  <time datetime=PT0M1S>0:01</time>
                </div>
              </a>
            </li>
          </ol>
        ",
        directory = Hash::from(Fingerprint::EXAMPLE.parse::<Fingerprint>().unwrap()),
        fingerprint = Fingerprint::EXAMPLE,
      )),
    );
  }
}
