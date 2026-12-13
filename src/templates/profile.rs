use super::*;

#[derive(Boilerplate)]
pub(crate) struct ProfileHtml {
  pub(crate) order: Order,
  pub(crate) packages: Vec<PackageSummary>,
  pub(crate) sort: Sort,
  pub(crate) username: Username,
}

impl Page for ProfileHtml {
  fn stylesheet(&self) -> Option<&'static str> {
    Some("/static/package-table.css")
  }

  fn title(&self) -> String {
    format!("{} · Filepack", self.username)
  }
}

#[cfg(test)]
mod tests {
  use {super::*, pretty_assertions::assert_eq};

  #[test]
  fn profile() {
    assert_eq!(
      ProfileHtml {
        order: Order::default(),
        packages: Vec::new(),
        sort: Sort::default(),
        username: "foo".parse().unwrap(),
      }
      .to_string(),
      unindent(
        "
          <header>
            <h1>foo</h1>
          </header>
          <table>
            <thead>
              <tr>
                <th><a href=/@foo?order=descending>title</a></th>
                <th><a href=/@foo?sort=creator>creator</a></th>
                <th><a href=/@foo?sort=year>year</a></th>
                <th><a href=/@foo?sort=media>media</a></th>
                <th class=right><a href=/@foo?sort=files>files</a></th>
                <th class=right><a href=/@foo?sort=size>size</a></th>
              </tr>
            </thead>
            <tbody>
            </tbody>
          </table>

        ",
      ),
    );
  }
}
