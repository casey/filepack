use super::*;

#[derive(Boilerplate)]
pub struct PageHtml<T: Page> {
  pub(crate) content: T,
  pub(crate) context: PageContext,
}

impl<T: Page> PageHtml<T> {
  fn description(&self) -> String {
    self
      .content
      .open_graph_description()
      .unwrap_or_else(|| "Filepack package server".into())
  }

  fn open_graph_image(&self) -> OpenGraphImage {
    self
      .content
      .open_graph_image()
      .unwrap_or_else(OpenGraphImage::fallback)
  }

  fn open_graph_title(&self) -> String {
    self
      .content
      .open_graph_title()
      .unwrap_or_else(|| self.content.title())
  }

  fn shortcuts(&self) -> Vec<Shortcut> {
    let mut shortcuts = Vec::new();

    if self.content.prev().is_some() {
      shortcuts.push(Shortcut {
        description: "go to previous",
        keys: &['←', 'p'],
      });
    }

    if self.content.next().is_some() {
      shortcuts.push(Shortcut {
        description: "go to next",
        keys: &['→', 'n'],
      });
    }

    if self.content.up().is_some() {
      shortcuts.push(Shortcut {
        description: "go up",
        keys: &['u'],
      });
    }

    shortcuts.extend(self.content.shortcuts());

    shortcuts.push(Shortcut {
      description: "toggle shortcuts",
      keys: &['?'],
    });

    shortcuts
  }
}

impl<T: Page> Describe for PageHtml<T> {
  fn describe(endpoint: &mut reference::Endpoint, _registry: &mut deco::Registry) {
    endpoint.response = Some(reference::Response::Html);
  }
}

#[cfg(test)]
mod tests {
  use {super::*, pretty_assertions::assert_eq};

  struct ClassPage;

  impl Display for ClassPage {
    fn fmt(&self, f: &mut Formatter) -> fmt::Result {
      write!(f, "bar")
    }
  }

  impl Page for ClassPage {
    fn class(&self) -> Option<&'static str> {
      Some("foo")
    }

    fn title(&self) -> String {
      "class".into()
    }
  }

  #[test]
  fn class() {
    assert_eq!(
      ClassPage.page(PageContext::new()).to_string(),
      unindent(
        "
          <!doctype html>
          <html class='foo' lang=en>
            <head>
              <meta charset=utf-8>
              <meta name=viewport content='width=device-width,initial-scale=1.0'>
              <title>class</title>
              <meta name=description content='Filepack package server'>
              <meta name=google content=notranslate>
              <meta name=theme-color content=#dfa66c>
              <meta property=og:site_name content=Filepack>
              <meta property=og:title content='class'>
              <meta property=og:type content=website>
              <link href=/static/page.css rel=stylesheet>
              <script src=/static/page.js type=module></script>
            </head>
            <body>
              <header>
                <nav>
                  <div>
                    <a href=/>Filepack</a>
                    <a href=/packages>Packages</a>
                    <a href=https://filepack.com/book>Book</a>
                  </div>
                  <div>
                    <a href=https://github.com/casey/filepack>GitHub</a>
                    <button aria-label='Keyboard shortcuts' popovertarget=shortcuts title='Keyboard shortcuts'><svg aria-hidden=true><use href=/static/icons.svg#help></use></svg></button>
                  </div>
                </nav>
              </header>
              <main>
                bar
              </main>
              <div id=shortcuts popover>
                <dl>
                  <div><dt><kbd>?</kbd></dt><dd>toggle shortcuts</dd></div>
                </dl>
              </div>
            </body>
          </html>
        "
      ),
    );
  }

  #[test]
  fn copyright() {
    struct CopyrightPage;

    impl Display for CopyrightPage {
      fn fmt(&self, f: &mut Formatter) -> fmt::Result {
        write!(f, "bar")
      }
    }

    impl Page for CopyrightPage {
      fn copyright(&self) -> bool {
        true
      }

      fn title(&self) -> String {
        "copyright".into()
      }
    }

    assert_eq!(
      CopyrightPage
        .page(PageContext {
          base: None,
          copyright: true,
          username: None,
          users: false,
        })
        .to_string(),
      unindent(
        "
          <!doctype html>
          <html lang=en>
            <head>
              <meta charset=utf-8>
              <meta name=viewport content='width=device-width,initial-scale=1.0'>
              <title>copyright</title>
              <meta name=description content='Filepack package server'>
              <meta name=google content=notranslate>
              <meta name=theme-color content=#dfa66c>
              <meta property=og:site_name content=Filepack>
              <meta property=og:title content='copyright'>
              <meta property=og:type content=website>
              <link href=/static/page.css rel=stylesheet>
              <script src=/static/page.js type=module></script>
            </head>
            <body>
              <header>
                <nav>
                  <div>
                    <a href=/>Filepack</a>
                    <a href=/packages>Packages</a>
                    <a href=https://filepack.com/book>Book</a>
                  </div>
                  <div>
                    <a href=https://github.com/casey/filepack>GitHub</a>
                    <button aria-label='Keyboard shortcuts' popovertarget=shortcuts title='Keyboard shortcuts'><svg aria-hidden=true><use href=/static/icons.svg#help></use></svg></button>
                  </div>
                </nav>
              </header>
              <main>
                bar
              </main>
              <footer>
                <a href=/copyright>Copyright</a>
              </footer>
              <div id=shortcuts popover>
                <dl>
                  <div><dt><kbd>?</kbd></dt><dd>toggle shortcuts</dd></div>
                </dl>
              </div>
            </body>
          </html>
        "
      ),
    );
  }

  #[test]
  fn json() {
    struct JsonPage(serde_json::Value);

    impl Display for JsonPage {
      fn fmt(&self, f: &mut Formatter) -> fmt::Result {
        write!(f, "bar")
      }
    }

    impl Page for JsonPage {
      fn json(&self) -> Option<&serde_json::Value> {
        Some(&self.0)
      }

      fn title(&self) -> String {
        "json".into()
      }
    }

    assert_eq!(
      JsonPage(json! ({"foo":"<"})).page(PageContext::new()).to_string(),
      unindent(
        "
          <!doctype html>
          <html lang=en>
            <head>
              <meta charset=utf-8>
              <meta name=viewport content='width=device-width,initial-scale=1.0'>
              <title>json</title>
              <meta name=description content='Filepack package server'>
              <meta name=google content=notranslate>
              <meta name=theme-color content=#dfa66c>
              <meta property=og:site_name content=Filepack>
              <meta property=og:title content='json'>
              <meta property=og:type content=website>
              <link href=/static/page.css rel=stylesheet>
              <script src=/static/page.js type=module></script>
              <script type=application/json>{\"foo\":\"\\u003c\"}</script>
            </head>
            <body>
              <header>
                <nav>
                  <div>
                    <a href=/>Filepack</a>
                    <a href=/packages>Packages</a>
                    <a href=https://filepack.com/book>Book</a>
                  </div>
                  <div>
                    <a href=https://github.com/casey/filepack>GitHub</a>
                    <button aria-label='Keyboard shortcuts' popovertarget=shortcuts title='Keyboard shortcuts'><svg aria-hidden=true><use href=/static/icons.svg#help></use></svg></button>
                  </div>
                </nav>
              </header>
              <main>
                bar
              </main>
              <div id=shortcuts popover>
                <dl>
                  <div><dt><kbd>?</kbd></dt><dd>toggle shortcuts</dd></div>
                </dl>
              </div>
            </body>
          </html>
        "
      ),
    );
  }

  #[test]
  fn logged_in() {
    assert_eq!(
      ClassPage
        .page(PageContext {
          base: None,
          copyright: false,
          username: Some("baz".parse().unwrap()),
          users: true,
        })
        .to_string(),
      unindent(
        "
          <!doctype html>
          <html class='foo' lang=en>
            <head>
              <meta charset=utf-8>
              <meta name=viewport content='width=device-width,initial-scale=1.0'>
              <title>class</title>
              <meta name=description content='Filepack package server'>
              <meta name=google content=notranslate>
              <meta name=theme-color content=#dfa66c>
              <meta property=og:site_name content=Filepack>
              <meta property=og:title content='class'>
              <meta property=og:type content=website>
              <link href=/static/page.css rel=stylesheet>
              <script src=/static/page.js type=module></script>
            </head>
            <body>
              <header>
                <nav>
                  <div>
                    <a href=/>Filepack</a>
                    <a href=/packages>Packages</a>
                    <a href=https://filepack.com/book>Book</a>
                  </div>
                  <div>
                    <a href=https://github.com/casey/filepack>GitHub</a>
                    <button aria-label='Keyboard shortcuts' popovertarget=shortcuts title='Keyboard shortcuts'><svg aria-hidden=true><use href=/static/icons.svg#help></use></svg></button>
                    <button aria-label='Logged in' popovertarget=account title='Logged in'><svg aria-hidden=true><use href=/static/icons.svg#account-circle-fill></use></svg></button>
                  </div>
                </nav>
              </header>
              <main>
                bar
              </main>
              <div id=shortcuts popover>
                <dl>
                  <div><dt><kbd>?</kbd></dt><dd>toggle shortcuts</dd></div>
                </dl>
              </div>
              <form action=/logout id=account method=post popover>
                <span>@baz</span>
                <a href=/@baz><svg aria-hidden=true><use href=/static/icons.svg#person-fill></use></svg> Profile</a>
                <a href=/account><svg aria-hidden=true><use href=/static/icons.svg#settings-fill></use></svg> Account</a>
                <button><svg aria-hidden=true><use href=/static/icons.svg#logout></use></svg> Log out</button>
              </form>
            </body>
          </html>
        "
      ),
    );
  }

  #[test]
  fn logged_out() {
    assert_eq!(
      ClassPage
        .page(PageContext {
          base: None,
          copyright: false,
          username: None,
          users: true,
        })
        .to_string(),
      unindent(
        "
          <!doctype html>
          <html class='foo' lang=en>
            <head>
              <meta charset=utf-8>
              <meta name=viewport content='width=device-width,initial-scale=1.0'>
              <title>class</title>
              <meta name=description content='Filepack package server'>
              <meta name=google content=notranslate>
              <meta name=theme-color content=#dfa66c>
              <meta property=og:site_name content=Filepack>
              <meta property=og:title content='class'>
              <meta property=og:type content=website>
              <link href=/static/page.css rel=stylesheet>
              <script src=/static/page.js type=module></script>
            </head>
            <body>
              <header>
                <nav>
                  <div>
                    <a href=/>Filepack</a>
                    <a href=/packages>Packages</a>
                    <a href=https://filepack.com/book>Book</a>
                  </div>
                  <div>
                    <a href=https://github.com/casey/filepack>GitHub</a>
                    <button aria-label='Keyboard shortcuts' popovertarget=shortcuts title='Keyboard shortcuts'><svg aria-hidden=true><use href=/static/icons.svg#help></use></svg></button>
                    <a aria-label='Log in' class=button href=/login title='Log in'><svg aria-hidden=true><use href=/static/icons.svg#account-circle></use></svg></a>
                  </div>
                </nav>
              </header>
              <main>
                bar
              </main>
              <div id=shortcuts popover>
                <dl>
                  <div><dt><kbd>?</kbd></dt><dd>toggle shortcuts</dd></div>
                </dl>
              </div>
            </body>
          </html>
        "
      ),
    );
  }

  #[test]
  fn navigation() {
    struct NavigationPage;

    impl Display for NavigationPage {
      fn fmt(&self, f: &mut Formatter) -> fmt::Result {
        write!(f, "bar")
      }
    }

    impl Page for NavigationPage {
      fn next(&self) -> Option<String> {
        Some("/foo".into())
      }

      fn prev(&self) -> Option<String> {
        Some("/bar".into())
      }

      fn shortcuts(&self) -> Vec<Shortcut> {
        vec![Shortcut {
          description: "foo",
          keys: &['f'],
        }]
      }

      fn title(&self) -> String {
        "navigation".into()
      }

      fn up(&self) -> Option<String> {
        Some("/baz".into())
      }
    }

    assert_eq!(
      NavigationPage.page(PageContext::new()).to_string(),
      unindent(
        "
          <!doctype html>
          <html lang=en>
            <head>
              <meta charset=utf-8>
              <meta name=viewport content='width=device-width,initial-scale=1.0'>
              <title>navigation</title>
              <meta name=description content='Filepack package server'>
              <meta name=google content=notranslate>
              <meta name=theme-color content=#dfa66c>
              <meta property=og:site_name content=Filepack>
              <meta property=og:title content='navigation'>
              <meta property=og:type content=website>
              <link href=/static/page.css rel=stylesheet>
              <link href=/foo rel=next>
              <link href=/bar rel=prev>
              <link href=/baz rel=up>
              <script src=/static/page.js type=module></script>
            </head>
            <body>
              <header>
                <nav>
                  <div>
                    <a href=/>Filepack</a>
                    <a href=/packages>Packages</a>
                    <a href=https://filepack.com/book>Book</a>
                  </div>
                  <div>
                    <a href=https://github.com/casey/filepack>GitHub</a>
                    <button aria-label='Keyboard shortcuts' popovertarget=shortcuts title='Keyboard shortcuts'><svg aria-hidden=true><use href=/static/icons.svg#help></use></svg></button>
                  </div>
                </nav>
              </header>
              <main>
                bar
              </main>
              <div id=shortcuts popover>
                <dl>
                  <div><dt><kbd>←</kbd> or <kbd>p</kbd></dt><dd>go to previous</dd></div>
                  <div><dt><kbd>→</kbd> or <kbd>n</kbd></dt><dd>go to next</dd></div>
                  <div><dt><kbd>u</kbd></dt><dd>go up</dd></div>
                  <div><dt><kbd>f</kbd></dt><dd>foo</dd></div>
                  <div><dt><kbd>?</kbd></dt><dd>toggle shortcuts</dd></div>
                </dl>
              </div>
            </body>
          </html>
        "
      ),
    );
  }

  #[test]
  fn open_graph_image() {
    struct ImagePage;

    impl Display for ImagePage {
      fn fmt(&self, f: &mut Formatter) -> fmt::Result {
        write!(f, "foo")
      }
    }

    impl Page for ImagePage {
      fn open_graph_description(&self) -> Option<String> {
        Some("qux".into())
      }

      fn open_graph_image(&self) -> Option<OpenGraphImage> {
        Some(OpenGraphImage {
          alt: "quux".into(),
          dimensions: Dimensions {
            height: 1,
            width: 2,
          },
          path: "bar".into(),
        })
      }

      fn open_graph_title(&self) -> Option<String> {
        Some("baz".into())
      }

      fn title(&self) -> String {
        "image".into()
      }
    }

    assert_eq!(
      ImagePage
        .page(PageContext {
          base: Some("https://example.com".parse().unwrap()),
          copyright: false,
          username: None,
          users: false,
        })
        .to_string(),
      unindent(
        "
          <!doctype html>
          <html lang=en>
            <head>
              <meta charset=utf-8>
              <meta name=viewport content='width=device-width,initial-scale=1.0'>
              <title>image</title>
              <meta name=description content='qux'>
              <meta name=google content=notranslate>
              <meta name=theme-color content=#dfa66c>
              <meta property=og:description content='qux'>
              <meta property=og:image content='https://example.com/bar'>
              <meta property=og:image:alt content='quux'>
              <meta property=og:image:height content=1>
              <meta property=og:image:width content=2>
              <meta name=twitter:card content=summary>
              <meta property=og:site_name content=Filepack>
              <meta property=og:title content='baz'>
              <meta property=og:type content=website>
              <link href=/static/page.css rel=stylesheet>
              <script src=/static/page.js type=module></script>
            </head>
            <body>
              <header>
                <nav>
                  <div>
                    <a href=/>Filepack</a>
                    <a href=/packages>Packages</a>
                    <a href=https://filepack.com/book>Book</a>
                  </div>
                  <div>
                    <a href=https://github.com/casey/filepack>GitHub</a>
                    <button aria-label='Keyboard shortcuts' popovertarget=shortcuts title='Keyboard shortcuts'><svg aria-hidden=true><use href=/static/icons.svg#help></use></svg></button>
                  </div>
                </nav>
              </header>
              <main>
                foo
              </main>
              <div id=shortcuts popover>
                <dl>
                  <div><dt><kbd>?</kbd></dt><dd>toggle shortcuts</dd></div>
                </dl>
              </div>
            </body>
          </html>
        "
      ),
    );

    assert_eq!(
      ImagePage.page(PageContext::new()).to_string(),
      unindent(
        "
          <!doctype html>
          <html lang=en>
            <head>
              <meta charset=utf-8>
              <meta name=viewport content='width=device-width,initial-scale=1.0'>
              <title>image</title>
              <meta name=description content='qux'>
              <meta name=google content=notranslate>
              <meta name=theme-color content=#dfa66c>
              <meta property=og:description content='qux'>
              <meta property=og:site_name content=Filepack>
              <meta property=og:title content='baz'>
              <meta property=og:type content=website>
              <link href=/static/page.css rel=stylesheet>
              <script src=/static/page.js type=module></script>
            </head>
            <body>
              <header>
                <nav>
                  <div>
                    <a href=/>Filepack</a>
                    <a href=/packages>Packages</a>
                    <a href=https://filepack.com/book>Book</a>
                  </div>
                  <div>
                    <a href=https://github.com/casey/filepack>GitHub</a>
                    <button aria-label='Keyboard shortcuts' popovertarget=shortcuts title='Keyboard shortcuts'><svg aria-hidden=true><use href=/static/icons.svg#help></use></svg></button>
                  </div>
                </nav>
              </header>
              <main>
                foo
              </main>
              <div id=shortcuts popover>
                <dl>
                  <div><dt><kbd>?</kbd></dt><dd>toggle shortcuts</dd></div>
                </dl>
              </div>
            </body>
          </html>
        "
      ),
    );
  }

  #[test]
  fn open_graph_image_fallback() {
    assert_eq!(
      ClassPage.page(PageContext::new()).open_graph_image(),
      OpenGraphImage::fallback(),
    );
  }

  #[test]
  fn script() {
    struct ScriptPage;

    impl Display for ScriptPage {
      fn fmt(&self, f: &mut Formatter) -> fmt::Result {
        write!(f, "bar")
      }
    }

    impl Page for ScriptPage {
      fn script(&self) -> Option<&'static str> {
        Some("/foo.js")
      }

      fn title(&self) -> String {
        "script".into()
      }
    }

    assert_eq!(
      ScriptPage.page(PageContext::new()).to_string(),
      unindent(
        "
          <!doctype html>
          <html lang=en>
            <head>
              <meta charset=utf-8>
              <meta name=viewport content='width=device-width,initial-scale=1.0'>
              <title>script</title>
              <meta name=description content='Filepack package server'>
              <meta name=google content=notranslate>
              <meta name=theme-color content=#dfa66c>
              <meta property=og:site_name content=Filepack>
              <meta property=og:title content='script'>
              <meta property=og:type content=website>
              <link href=/static/page.css rel=stylesheet>
              <script src=/static/page.js type=module></script>
              <script src=/foo.js type=module></script>
            </head>
            <body>
              <header>
                <nav>
                  <div>
                    <a href=/>Filepack</a>
                    <a href=/packages>Packages</a>
                    <a href=https://filepack.com/book>Book</a>
                  </div>
                  <div>
                    <a href=https://github.com/casey/filepack>GitHub</a>
                    <button aria-label='Keyboard shortcuts' popovertarget=shortcuts title='Keyboard shortcuts'><svg aria-hidden=true><use href=/static/icons.svg#help></use></svg></button>
                  </div>
                </nav>
              </header>
              <main>
                bar
              </main>
              <div id=shortcuts popover>
                <dl>
                  <div><dt><kbd>?</kbd></dt><dd>toggle shortcuts</dd></div>
                </dl>
              </div>
            </body>
          </html>
        "
      ),
    );
  }
}
