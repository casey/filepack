use super::*;

#[derive(Clone, Copy, IntoStaticStr)]
#[cfg_attr(test, derive(EnumIter))]
#[strum(serialize_all = "kebab-case")]
pub(crate) enum Icon {
  AccountCircle,
  AccountCircleFill,
  Download,
  Help,
  Logout,
  PersonFill,
  SettingsFill,
}

impl Icon {
  fn name(self) -> &'static str {
    self.into()
  }
}

impl Display for Icon {
  fn fmt(&self, f: &mut Formatter) -> fmt::Result {
    write!(
      f,
      "<svg aria-hidden=true><use href=/static/icons.svg#{}></use></svg>",
      self.name(),
    )
  }
}

#[cfg(test)]
mod tests {
  use {
    super::*,
    roxmltree::{Document, Node},
  };

  #[test]
  fn display() {
    assert_eq!(
      Icon::AccountCircleFill.to_string(),
      "<svg aria-hidden=true><use href=/static/icons.svg#account-circle-fill></use></svg>",
    );
  }

  #[test]
  fn symbols() {
    let document = Document::parse(include_str!("../static/icons.svg")).unwrap();

    assert_eq!(
      document
        .root_element()
        .children()
        .filter(Node::is_element)
        .map(|symbol| symbol.attribute("id").unwrap())
        .collect::<Vec<&str>>(),
      Icon::iter().map(Icon::name).collect::<Vec<&str>>(),
    );
  }
}
