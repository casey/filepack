use super::*;

/// Properties of a document file.
#[derive(Clone, Debug, Decode, Encode, Json, PartialEq, Serialize)]
pub(crate) struct Document {
  /// Document file format.
  #[n(1)]
  #[serde(skip_serializing_if = "Decoded::is_unknown")]
  pub(crate) format: Decoded<DocumentFormat>,
  /// Page count.
  #[n(2)]
  pub(crate) pages: u64,
  /// Path to the document.
  #[n(3)]
  pub(crate) path: RelativePath,
}

impl Document {
  pub(crate) fn sum_pages(documents: &[Item<Document>]) -> u64 {
    documents.iter().fold(0, |sum, document| {
      sum.saturating_add(document.content.pages)
    })
  }
}

impl Content for Document {
  const LABEL: &'static str = "Document";

  type Format = DocumentFormat;

  fn format(&self) -> &Decoded<Self::Format> {
    &self.format
  }

  fn info(&self, builder: InfoBuilder) -> InfoBuilder {
    builder
      .value("format", &self.format)
      .value("pages", self.pages)
  }

  fn load(root: &Utf8Path, path: RelativePath) -> Result<Item<Self>> {
    let format = DocumentFormat::from_path(&path).context(error::Path { path: &path })?;

    let DocumentMetadata { pages, title } = match format {
      DocumentFormat::Pdf => PdfDecoder::read(&root.join(&path))?,
    };

    Ok(Item {
      content: Self {
        format: Decoded::Known(format),
        pages,
        path,
      },
      title,
    })
  }

  fn path(&self) -> &RelativePath {
    &self.path
  }

  #[cfg(test)]
  fn test(path: &str) -> Self {
    let path = path.parse::<RelativePath>().unwrap();
    let format = DocumentFormat::from_path(&path).unwrap();
    Self {
      format: Decoded::Known(format),
      pages: 1,
      path,
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn encoding() {
    assert_encoding(Document::test("foo.pdf"));
  }

  #[test]
  fn info() {
    assert_eq!(
      Content::info(&Document::test("foo.pdf"), InfoBuilder::new()).build(),
      InfoBuilder::new()
        .value("format", "PDF")
        .value("pages", "1")
        .build(),
    );
  }

  #[test]
  fn load() {
    let (_tempdir, root) = tempdir();

    std::fs::write(
      root.join("foo.pdf"),
      PdfBuilder::new().pages(2).title("bar").build(),
    )
    .unwrap();

    assert_eq!(
      Document::load(&root, "foo.pdf".parse().unwrap()).unwrap(),
      Item {
        content: Document {
          format: Decoded::Known(DocumentFormat::Pdf),
          pages: 2,
          path: "foo.pdf".parse().unwrap(),
        },
        title: Some("bar".parse().unwrap()),
      },
    );
  }
}
