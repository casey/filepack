use super::*;

#[derive(Debug, Snafu)]
#[snafu(context(suffix(false)), visibility(pub(crate)))]
pub enum DocumentError {
  #[snafu(display("failed to decode PDF"))]
  DecodePdf,
  #[snafu(display("PDF is encrypted"))]
  Encrypted,
  #[snafu(display("failed to decode XMP metadata stream"))]
  MetadataStream,
  #[snafu(display("title is set in XMP metadata but not in document information dictionary"))]
  TitleInfoMissing,
  #[snafu(display("invalid title"))]
  TitleInvalid { source: LineError },
  #[snafu(display(
    "document information dictionary title `{info}` does not match XMP title `{xmp}`"
  ))]
  TitleMismatch { info: Line, xmp: Line },
  #[snafu(display("title contains undefined PDFDocEncoding byte 0x{byte:02x}"))]
  TitlePdfDocEncoding { byte: u8 },
  #[snafu(display("invalid UTF-16 title"))]
  TitleUtf16 { source: DecodeUtf16Error },
  #[snafu(display("UTF-16 title has odd length"))]
  TitleUtf16Length,
  #[snafu(display("invalid UTF-8 title"))]
  TitleUtf8 { source: Utf8Error },
  #[snafu(display("title is set in document information dictionary but not in XMP metadata"))]
  TitleXmpMissing,
  #[snafu(display("invalid XMP metadata"))]
  Xmp { source: XmpError },
}
