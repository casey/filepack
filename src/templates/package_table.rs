use super::*;

struct Package<'a> {
  creator: Option<&'a str>,
  file_size: u64,
  files: u64,
  fingerprint: Fingerprint,
  media: Option<MediaType>,
  number: u64,
  title: Option<&'a str>,
  year: Option<i64>,
}

#[derive(Boilerplate)]
pub(crate) struct PackageTableHtml<'a> {
  pub(crate) order: Order,
  pub(crate) packages: &'a [PackageSummary],
  pub(crate) path: String,
  pub(crate) sort: Sort,
}

impl PackageTableHtml<'_> {
  fn header(&self, sort: Sort) -> Trusted<String> {
    let order = if sort == self.sort {
      self.order.toggle()
    } else {
      Order::default()
    };

    let class = match sort {
      Sort::Files | Sort::Size => " class=right",
      Sort::Creator | Sort::Media | Sort::Title | Sort::Year => "",
    };

    let href = self.href(sort, order);

    Trusted(format!("<th{class}><a href={href}>{sort}</a></th>"))
  }

  fn href(&self, sort: Sort, order: Order) -> String {
    let mut params = Vec::new();

    if sort != Sort::default() {
      params.push(format!("sort={sort}"));
    }

    if order != Order::default() {
      params.push(format!("order={order}"));
    }

    if params.is_empty() {
      self.path.clone()
    } else {
      format!("{}?{}", self.path, params.join("&"))
    }
  }

  fn packages(&self) -> impl Iterator<Item = Package<'_>> {
    self.packages.iter().map(|summary| Package {
      creator: summary
        .metadata
        .as_ref()
        .and_then(|metadata| metadata.creator.as_deref()),
      file_size: summary.totals.file_size,
      files: summary.totals.files,
      fingerprint: summary.fingerprint,
      media: summary
        .metadata
        .as_ref()
        .and_then(|metadata| metadata.media.as_ref())
        .map(Media::ty),
      number: summary.number,
      title: summary
        .metadata
        .as_ref()
        .and_then(|metadata| metadata.title.as_deref()),
      year: summary
        .metadata
        .as_ref()
        .and_then(|metadata| metadata.time.as_ref())
        .map(Time::year),
    })
  }
}

#[cfg(test)]
mod tests {
  use {super::*, pretty_assertions::assert_eq};

  #[test]
  fn list() {
    let fingerprint = Fingerprint::EXAMPLE.parse::<Fingerprint>().unwrap();

    let metadata = Metadata {
      creator: Some("foo".parse().unwrap()),
      media: Some(Media::Audio { items: Vec::new() }),
      time: Some("2024".parse().unwrap()),
      title: Some("bar".parse().unwrap()),
      ..default()
    };

    let totals = Totals {
      directories: 0,
      directory_size: 0,
      file_size: 1536,
      files: 2,
    };

    assert_eq!(
      PackageTableHtml {
        order: Order::default(),
        packages: &[
          PackageSummary {
            fingerprint,
            metadata: Some(metadata),
            number: 1,
            totals,
          },
          PackageSummary {
            fingerprint,
            metadata: None,
            number: 2,
            totals: Totals::default(),
          },
        ],
        path: "/packages".into(),
        sort: Sort::default(),
      }
      .to_string(),
      unindent(&format!(
        "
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
              <tr>
                <td><a href=/package/1>bar</a></td>
                <td>foo</td>
                <td>2024</td>
                <td>audio</td>
                <td class=right><a href=/directory/{hash}>2</a></td>
                <td class=right>1.5 KiB</td>
              </tr>
              <tr>
                <td><a href=/package/2><code>{fingerprint}</code></a></td>
                <td></td>
                <td></td>
                <td></td>
                <td class=right><a href=/directory/{hash}>0</a></td>
                <td class=right>0 B</td>
              </tr>
            </tbody>
          </table>
        ",
        fingerprint = Fingerprint::EXAMPLE,
        hash = Hash::from(fingerprint),
      )),
    );
  }

  #[test]
  fn sorted() {
    assert_eq!(
      PackageTableHtml {
        order: Order::Descending,
        packages: &[],
        path: "/packages".into(),
        sort: Sort::Size,
      }
      .to_string(),
      unindent(
        "
          <table>
            <thead>
              <tr>
                <th><a href=/packages>title</a></th>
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
