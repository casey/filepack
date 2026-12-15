use {
  super::{hex, xmp},
  std::fmt::Write,
};

pub struct PdfBuilder {
  encrypted: bool,
  info: Option<Vec<u8>>,
  pages: usize,
  xmp: Option<String>,
  xmp_filter: Option<String>,
}

impl PdfBuilder {
  pub fn build(self) -> Vec<u8> {
    let kids = (0..self.pages)
      .map(|page| format!("{} 0 R", page + 3))
      .collect::<Vec<String>>()
      .join(" ");

    let mut objects = vec![
      String::new(),
      format!(
        "<< /Type /Pages /Kids [{kids}] /Count {} /MediaBox [0 0 612 792] >>",
        self.pages,
      ),
    ];

    for _ in 0..self.pages {
      objects.push("<< /Type /Page /Parent 2 0 R >>".into());
    }

    let mut catalog = String::from("<< /Type /Catalog /Pages 2 0 R");

    let mut trailer = String::new();

    if let Some(title) = self.info {
      objects.push(format!("<< /Title <{}> >>", hex::encode(&title)));
      write!(trailer, " /Info {} 0 R", objects.len()).unwrap();
    }

    if let Some(xmp) = self.xmp {
      let filter = self
        .xmp_filter
        .map_or_default(|filter| format!(" /Filter /{filter}"));
      objects.push(format!(
        "<< /Type /Metadata /Subtype /XML{filter} /Length {} >>\nstream\n{xmp}\nendstream",
        xmp.len(),
      ));
      write!(catalog, " /Metadata {} 0 R", objects.len()).unwrap();
    }

    if self.encrypted {
      objects.push(format!(
        "<< /Filter /Standard /V 1 /R 2 /P -4 /O <{}> /U (password) >>",
        hex::encode(&[0; 32]),
      ));
      write!(trailer, " /Encrypt {} 0 R /ID [<00> <00>]", objects.len()).unwrap();
    }

    catalog.push_str(" >>");

    objects[0] = catalog;

    let mut pdf = String::from("%PDF-1.7\n");

    let mut offsets = Vec::new();

    for (index, object) in objects.iter().enumerate() {
      offsets.push(pdf.len());
      writeln!(pdf, "{} 0 obj\n{object}\nendobj", index + 1).unwrap();
    }

    let xref = pdf.len();

    let size = objects.len() + 1;

    writeln!(pdf, "xref\n0 {size}\n0000000000 65535 f ").unwrap();

    for offset in offsets {
      writeln!(pdf, "{offset:010} 00000 n ").unwrap();
    }

    writeln!(
      pdf,
      "trailer\n<< /Size {size} /Root 1 0 R{trailer} >>\nstartxref\n{xref}\n%%EOF",
    )
    .unwrap();

    pdf.into_bytes()
  }

  #[cfg(test)]
  #[must_use]
  pub(crate) fn encrypted(mut self) -> Self {
    self.encrypted = true;
    self
  }

  #[cfg(test)]
  #[must_use]
  pub(crate) fn info(mut self, title: &[u8]) -> Self {
    self.info = Some(title.into());
    self
  }

  pub fn new() -> Self {
    Self {
      encrypted: false,
      info: None,
      pages: 1,
      xmp: None,
      xmp_filter: None,
    }
  }

  #[must_use]
  pub fn pages(mut self, pages: usize) -> Self {
    self.pages = pages;
    self
  }

  #[must_use]
  pub fn title(mut self, title: &str) -> Self {
    self.info = Some(
      [0xfe, 0xff]
        .into_iter()
        .chain(title.encode_utf16().flat_map(u16::to_be_bytes))
        .collect(),
    );
    self.xmp = Some(xmp::packet(&[("x-default", title)]));
    self
  }

  #[cfg(test)]
  #[must_use]
  pub(crate) fn xmp(mut self, xmp: &str) -> Self {
    self.xmp = Some(xmp.into());
    self
  }

  #[cfg(test)]
  #[must_use]
  pub(crate) fn xmp_filter(mut self, filter: &str) -> Self {
    self.xmp_filter = Some(filter.into());
    self
  }
}
