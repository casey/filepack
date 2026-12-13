use super::*;

#[derive(Boilerplate)]
#[cfg_attr(test, derive(Default))]
pub(crate) struct PackagesHtml {
  pub(crate) order: Order,
  pub(crate) packages: Vec<PackageSummary>,
  pub(crate) sort: Sort,
}

impl Page for PackagesHtml {
  fn stylesheet(&self) -> Option<&'static str> {
    Some("/static/package-table.css")
  }

  fn title(&self) -> String {
    "Packages · Filepack".into()
  }
}

#[cfg(test)]
mod tests {
  use {super::*, pretty_assertions::assert_eq};

  #[test]
  fn packages() {
    assert_eq!(
      PackagesHtml::default().to_string(),
      unindent(
        "
          <header>
            <h1>Packages</h1>
          </header>
          <table>
            <thead>
              <tr>
                <th><a href=/packages?order=descending>title</a></th>
                <th><a href=/packages?sort=creator>creator</a></th>
                <th><a href=/packages?sort=year>year</a></th>
                <th><a href=/packages?sort=media>media</a></th>
                <th class=right><a href=/packages?sort=files>files</a></th>
                <th class=right><a href=/packages?sort=size>size</a></th>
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
