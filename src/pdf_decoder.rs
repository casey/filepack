use {
  super::*,
  hayro_syntax::{
    LoadPdfError, Pdf,
    object::{Dict, Stream},
  },
};

pub(crate) struct PdfDecoder;

impl PdfDecoder {
  fn metadata(data: Vec<u8>) -> Result<DocumentMetadata, DocumentError> {
    // Use a random password to ensure encrypted PDFs fail to open.
    let password = hex::encode(&rand::random::<[u8; 32]>());

    let pdf = Pdf::new_with_password(data, &password).map_err(|err| match err {
      LoadPdfError::Decryption(_) => DocumentError::Encrypted,
      LoadPdfError::Invalid => DocumentError::DecodePdf,
    })?;

    let info = pdf
      .metadata()
      .title
      .as_deref()
      .map(|title| Self::title(&Self::text(title)?))
      .transpose()?;

    let xref = pdf.xref();

    let xmp = xref
      .get::<Dict>(xref.root_id())
      .and_then(|catalog| catalog.get::<Stream>("Metadata"))
      .map(|stream| {
        let packet = stream
          .decoded()
          .ok()
          .context(document_error::MetadataStream)?;

        xmp::title(&packet)
          .context(document_error::Xmp)?
          .map(|title| Self::title(&title))
          .transpose()
      })
      .transpose()?
      .flatten();

    let title = match (info, xmp) {
      (Some(info), Some(xmp)) => {
        ensure!(info == xmp, document_error::TitleMismatch { info, xmp });
        Some(info)
      }
      (Some(_), None) => return Err(DocumentError::TitleXmpMissing),
      (None, Some(_)) => return Err(DocumentError::TitleInfoMissing),
      (None, None) => None,
    };

    Ok(DocumentMetadata {
      pages: pdf.pages().len().into_u64(),
      title,
    })
  }

  fn pdf_doc_encoding(byte: u8) -> Result<char, DocumentError> {
    const HIGH: [char; 31] = [
      '\u{2022}', '\u{2020}', '\u{2021}', '\u{2026}', '\u{2014}', '\u{2013}', '\u{0192}',
      '\u{2044}', '\u{2039}', '\u{203a}', '\u{2212}', '\u{2030}', '\u{201e}', '\u{201c}',
      '\u{201d}', '\u{2018}', '\u{2019}', '\u{201a}', '\u{2122}', '\u{fb01}', '\u{fb02}',
      '\u{0141}', '\u{0152}', '\u{0160}', '\u{0178}', '\u{017d}', '\u{0131}', '\u{0142}',
      '\u{0153}', '\u{0161}', '\u{017e}',
    ];

    const LOW: [char; 8] = [
      '\u{02d8}', '\u{02c7}', '\u{02c6}', '\u{02d9}', '\u{02dd}', '\u{02db}', '\u{02da}',
      '\u{02dc}',
    ];

    match byte {
      0x18..=0x1f => Ok(LOW[usize::from(byte - 0x18)]),
      0x80..=0x9e => Ok(HIGH[usize::from(byte - 0x80)]),
      0xa0 => Ok('\u{20ac}'),
      0x7f | 0x9f | 0xad => Err(DocumentError::TitlePdfDocEncoding { byte }),
      _ => Ok(char::from(byte)),
    }
  }

  pub(crate) fn read(path: &Utf8Path) -> Result<DocumentMetadata> {
    Self::metadata(filesystem::read(path)?).context(error::Document { path })
  }

  fn text(bytes: &[u8]) -> Result<String, DocumentError> {
    if let Some(bytes) = bytes.strip_prefix(&[0xfe, 0xff]) {
      let (chunks, remainder) = bytes.as_chunks::<2>();

      ensure!(remainder.is_empty(), document_error::TitleUtf16Length);

      char::decode_utf16(chunks.iter().map(|chunk| u16::from_be_bytes(*chunk)))
        .collect::<Result<String, DecodeUtf16Error>>()
        .context(document_error::TitleUtf16)
    } else if let Some(bytes) = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]) {
      Ok(
        str::from_utf8(bytes)
          .context(document_error::TitleUtf8)?
          .into(),
      )
    } else {
      bytes
        .iter()
        .map(|&byte| Self::pdf_doc_encoding(byte))
        .collect()
    }
  }

  fn title(title: &str) -> Result<Line, DocumentError> {
    title.parse().context(document_error::TitleInvalid)
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn decode_error() {
    assert_matches!(
      PdfDecoder::metadata(b"foo".to_vec()),
      Err(DocumentError::DecodePdf),
    );

    assert_matches!(
      metadata(PdfBuilder::new().encrypted()),
      Err(DocumentError::Encrypted),
    );
  }

  #[track_caller]
  fn metadata(builder: PdfBuilder) -> Result<DocumentMetadata, DocumentError> {
    PdfDecoder::metadata(builder.build())
  }

  #[test]
  fn pages() {
    assert_eq!(
      metadata(PdfBuilder::new().pages(3)).unwrap(),
      DocumentMetadata {
        pages: 3,
        title: None,
      },
    );
  }

  #[track_caller]
  fn title(builder: PdfBuilder) -> Option<Line> {
    metadata(builder).unwrap().title
  }

  #[test]
  fn title_encoding() {
    #[track_caller]
    fn case(bytes: &[u8], expected: &str) {
      assert_eq!(
        title(
          PdfBuilder::new()
            .info(bytes)
            .xmp(&xmp::packet(&[("x-default", expected)]))
        ),
        Some(expected.parse().unwrap()),
      );
    }

    case(b"foo", "foo");
    case(
      b"\x18\x80\x9e\xa0\xe4",
      "\u{02d8}\u{2022}\u{017e}\u{20ac}\u{e4}",
    );
    case(
      b"\xfe\xff\x00b\x00\xe4\x00r\xd8\x3d\xde\x00",
      "b\u{e4}r\u{1f600}",
    );
    case(b"\xef\xbb\xbfb\xc3\xa4r", "b\u{e4}r");
  }

  #[test]
  fn title_encoding_invalid() {
    assert_matches!(
      metadata(PdfBuilder::new().info(b"\x7f")),
      Err(DocumentError::TitlePdfDocEncoding { byte: 0x7f }),
    );

    assert_matches!(
      metadata(PdfBuilder::new().info(b"\xfe\xff\x00")),
      Err(DocumentError::TitleUtf16Length),
    );

    assert_matches!(
      metadata(PdfBuilder::new().info(b"\xfe\xff\xd8\x3d")),
      Err(DocumentError::TitleUtf16 { .. }),
    );

    assert_matches!(
      metadata(PdfBuilder::new().info(b"\xef\xbb\xbf\xff")),
      Err(DocumentError::TitleUtf8 { .. }),
    );
  }

  #[test]
  fn title_invalid() {
    assert_matches!(
      metadata(PdfBuilder::new().info(b"")),
      Err(DocumentError::TitleInvalid {
        source: LineError::Empty,
      }),
    );
  }

  #[test]
  fn title_sources() {
    let foo = xmp::packet(&[("x-default", "foo")]);

    assert_eq!(
      title(PdfBuilder::new().title("foo")),
      Some("foo".parse().unwrap()),
    );

    assert_matches!(
      metadata(PdfBuilder::new().info(b"foo")),
      Err(DocumentError::TitleXmpMissing),
    );

    assert_matches!(
      metadata(PdfBuilder::new().xmp(&foo)),
      Err(DocumentError::TitleInfoMissing),
    );

    assert_eq!(
      metadata(PdfBuilder::new().info(b"bar").xmp(&foo))
        .unwrap_err()
        .to_string(),
      "document information dictionary title `bar` does not match XMP title `foo`",
    );

    assert_matches!(
      metadata(PdfBuilder::new().xmp("foo")),
      Err(DocumentError::Xmp {
        source: XmpError::Parse { .. },
      }),
    );

    assert_matches!(
      metadata(PdfBuilder::new().xmp("foo").xmp_filter("ASCIIHexDecode")),
      Err(DocumentError::MetadataStream),
    );
  }
}
