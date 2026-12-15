use super::*;

/// Document file format.
#[derive(Clone, Copy, Debug, Decode, Display, Encode, Json, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[strum(serialize_all = "UPPERCASE")]
pub(crate) enum DocumentFormat {
  /// [Portable Document Format](https://en.wikipedia.org/wiki/PDF).
  #[n(0)]
  Pdf,
}

impl Format for DocumentFormat {
  const EXTENSIONS: &[&str] = &["pdf"];

  fn extension(self) -> &'static str {
    match self {
      Self::Pdf => "pdf",
    }
  }

  fn from_extension(extension: &str) -> Option<Self> {
    match extension {
      "pdf" => Some(Self::Pdf),
      _ => None,
    }
  }

  fn resource_type(self) -> ResourceType {
    match self {
      Self::Pdf => ResourceType::Binary,
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn extension() {
    assert_eq!(DocumentFormat::Pdf.extension(), "pdf");
    assert_eq!(
      DocumentFormat::from_extension("pdf"),
      Some(DocumentFormat::Pdf),
    );
    assert_eq!(DocumentFormat::from_extension("txt"), None);
  }
}
