use super::*;

pub trait Page: Display + Sized {
  fn class(&self) -> Option<&'static str> {
    None
  }

  fn copyright(&self) -> bool {
    false
  }

  fn json(&self) -> Option<&serde_json::Value> {
    None
  }

  fn next(&self) -> Option<String> {
    None
  }

  fn open_graph_description(&self) -> Option<String> {
    None
  }

  fn open_graph_image(&self) -> Option<OpenGraphImage> {
    None
  }

  fn open_graph_title(&self) -> Option<String> {
    None
  }

  fn page(self, context: PageContext) -> PageHtml<Self> {
    PageHtml {
      content: self,
      context,
    }
  }

  fn prev(&self) -> Option<String> {
    None
  }

  fn script(&self) -> Option<&'static str> {
    None
  }

  fn shortcuts(&self) -> Vec<Shortcut> {
    Vec::new()
  }

  fn stylesheet(&self) -> Option<&'static str> {
    None
  }

  fn title(&self) -> String;

  fn up(&self) -> Option<String> {
    None
  }
}
