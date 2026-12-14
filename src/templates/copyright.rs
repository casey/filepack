use super::*;

#[derive(Boilerplate)]
pub(crate) struct CopyrightHtml {
  pub(crate) text: String,
}

impl Page for CopyrightHtml {
  fn stylesheet(&self) -> Option<&'static str> {
    Some("/static/copyright.css")
  }

  fn title(&self) -> String {
    "Copyright · Filepack".into()
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn copyright() {
    assert_eq!(
      CopyrightHtml {
        text: "foo <bar>".into(),
      }
      .to_string(),
      "<h1>Copyright</h1>\n<pre>\nfoo &lt;bar&gt;</pre>\n",
    );
  }
}
