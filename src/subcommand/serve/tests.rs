use {
  super::*,
  axum::{
    Form, body,
    extract::{
      FromRequest,
      rejection::{FormRejection, InvalidFormContentType},
    },
    http::{Method, Request, header::HeaderName},
  },
  server::User,
  tokio::runtime::Runtime,
  tower::ServiceExt,
};

static RUNTIME: LazyLock<Runtime> = LazyLock::new(|| Runtime::new().unwrap());

#[derive(Clone, Default)]
struct DirectoryBuilder<'a> {
  entries: BTreeMap<&'a str, DirectoryBuilderEntry<'a>>,
}

impl<'a> DirectoryBuilder<'a> {
  fn build(&self) -> Directory {
    let mut directory = Directory::new();

    for (name, entry) in &self.entries {
      match entry {
        DirectoryBuilderEntry::Directory(child) => {
          directory.insert_directory(name, &child.build());
        }
        DirectoryBuilderEntry::File(content) => {
          directory.insert_file(name, content);
        }
      }
    }

    directory
  }

  fn insert(&mut self, path: &[&'a str], content: &[u8]) {
    let (first, rest) = path.split_first().unwrap();

    if rest.is_empty() {
      assert!(
        self
          .entries
          .insert(first, DirectoryBuilderEntry::File(content.to_vec()))
          .is_none()
      );
    } else {
      let entry = self
        .entries
        .entry(first)
        .or_insert_with(|| DirectoryBuilderEntry::Directory(DirectoryBuilder::default()));

      match entry {
        DirectoryBuilderEntry::Directory(child) => child.insert(rest, content),
        DirectoryBuilderEntry::File(_) => panic!("file name `{first}` conflicts with directory"),
      }
    }
  }

  fn upload(&self, server: &TestServer) -> Hash {
    for entry in self.entries.values() {
      match entry {
        DirectoryBuilderEntry::Directory(child) => {
          child.upload(server);
        }
        DirectoryBuilderEntry::File(content) => {
          server.write_file(content);
        }
      }
    }

    let (deco, hash) = self.build().deco();

    server.write_file(&deco);
    server.post(format!("/api/directory/{hash}")).send();

    hash
  }
}

#[derive(Clone)]
enum DirectoryBuilderEntry<'a> {
  Directory(DirectoryBuilder<'a>),
  File(Vec<u8>),
}

#[derive(Clone, Default)]
struct PackageBuilder<'a> {
  root: DirectoryBuilder<'a>,
}

impl<'a> PackageBuilder<'a> {
  fn directory(&self) -> Directory {
    self.root.build()
  }

  fn file(mut self, path: &'a str, content: &[u8]) -> Self {
    let path = path.split('/').collect::<Vec<&str>>();
    self.root.insert(&path, content);
    self
  }

  fn fingerprint(&self) -> Fingerprint {
    Fingerprint(self.directory().deco().1)
  }

  fn metadata(self, metadata: &Metadata) -> Self {
    self.file(Metadata::DECO_FILENAME, &metadata.encode_to_vec())
  }

  fn new() -> Self {
    Self::default()
  }

  fn upload(self, server: &TestServer) -> Fingerprint {
    let fingerprint = Fingerprint(self.root.upload(server));

    server.post(format!("/api/package/{fingerprint}")).send();

    let revision = server.write_revision(fingerprint, None);

    server
      .post(format!("/api/revision/{revision}"))
      .body(
        api::revision::post::Request {
          mode: api::revision::post::Mode::New,
        }
        .encode_to_vec(),
      )
      .ignore_body()
      .send();

    fingerprint
  }
}

struct TestRequestBuilder {
  absent_headers: BTreeSet<String>,
  body: Option<Vec<u8>>,
  headers: Vec<(HeaderName, String)>,
  host: Option<&'static str>,
  method: Method,
  path: String,
  range: Option<&'static str>,
  response_body: Option<Body>,
  response_headers: BTreeMap<String, String>,
  router: Router,
  status: StatusCode,
  token: Option<String>,
}

impl TestRequestBuilder {
  fn assert_body(mut self, body: impl AsRef<[u8]>) -> Self {
    self.response_body = Some(Body::from(body.as_ref().to_vec()));
    self
  }

  fn assert_error(self, status: StatusCode, error: ServerError) -> Self {
    self.assert_response((
      status,
      ErrorHtml {
        error: error.into(),
        status,
      }
      .page(PageContext::new()),
    ))
  }

  fn assert_header(mut self, name: HeaderName, value: impl Into<String>) -> Self {
    assert!(
      self
        .response_headers
        .insert(name.to_string(), value.into())
        .is_none()
    );
    self
  }

  fn assert_header_absent(mut self, name: HeaderName) -> Self {
    assert!(self.absent_headers.insert(name.to_string()));
    self
  }

  fn assert_page(self, page: impl Page) -> Self {
    self.assert_response(page.page(PageContext::new()))
  }

  fn assert_response(mut self, response: impl IntoResponse) -> Self {
    let (parts, body) = response.into_response().into_parts();
    self.status = parts.status;
    for (name, value) in parts.headers {
      self = self.assert_header(name.unwrap(), value.to_str().unwrap());
    }
    self.response_body = Some(body);
    self
  }

  fn assert_static(self, path: &str) -> Self {
    self.assert_response(StaticAsset::get(path).unwrap())
  }

  fn body(mut self, body: impl AsRef<[u8]>) -> Self {
    self.body = Some(body.as_ref().to_vec());
    self
  }

  fn form(self, fields: &[(&str, &str)]) -> Self {
    self
      .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
      .body(
        url::form_urlencoded::Serializer::new(String::new())
          .extend_pairs(fields)
          .finish(),
      )
  }

  fn header(mut self, name: HeaderName, value: impl Into<String>) -> Self {
    self.headers.push((name, value.into()));
    self
  }

  fn host(mut self, host: Option<&'static str>) -> Self {
    self.host = host;
    self
  }

  fn ignore_body(mut self) -> Self {
    self.response_body = None;
    self
  }

  fn new(method: Method, path: impl Into<String>, router: Router) -> Self {
    Self {
      absent_headers: BTreeSet::new(),
      body: None,
      headers: Vec::new(),
      host: Some("localhost"),
      method,
      path: path.into(),
      range: None,
      response_body: Some(Body::empty()),
      response_headers: BTreeMap::from([
        (
          CROSS_ORIGIN_RESOURCE_POLICY.to_string(),
          "same-origin".into(),
        ),
        (header::X_CONTENT_TYPE_OPTIONS.to_string(), "nosniff".into()),
      ]),
      router,
      status: StatusCode::OK,
      token: None,
    }
  }

  fn range(mut self, range: &'static str) -> Self {
    self.range = Some(range);
    self
  }

  fn send(self) {
    RUNTIME.block_on(async move {
      let mut request = Request::builder().method(self.method).uri(self.path);

      if let Some(host) = self.host {
        request = request.header(header::HOST, host);
      }

      if let Some(token) = self.token {
        request = request.header(header::AUTHORIZATION, format!("Bearer {token}"));
      }

      if let Some(range) = self.range {
        request = request.header(header::RANGE, range);
      }

      for (name, value) in self.headers {
        request = request.header(name, value);
      }

      let Ok(response) = self
        .router
        .oneshot(
          request
            .body(if let Some(body) = self.body {
              Body::from(body)
            } else {
              Body::empty()
            })
            .unwrap(),
        )
        .await;

      assert_eq!(response.status(), self.status);

      let headers = response.headers();

      for (name, value) in self.response_headers {
        assert_eq!(
          headers
            .get_all(&name)
            .iter()
            .map(|value| value.to_str().unwrap())
            .collect::<Vec<&str>>()
            .join(", "),
          value,
        );
      }

      for name in self.absent_headers {
        assert!(
          !headers.contains_key(name.as_str()),
          "unexpected header {name}"
        );
      }

      let body = body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();

      if let Some(expected) = self.response_body {
        let expected = body::to_bytes(expected, usize::MAX).await.unwrap();
        assert_eq!(body, expected);
      }
    });
  }

  fn status(mut self, status: StatusCode) -> Self {
    self.status = status;
    self
  }

  fn token(mut self, token: String) -> Self {
    self.token = Some(token);
    self
  }
}

struct TestServer {
  data_dir: Utf8PathBuf,
  router: Router,
  server: Arc<Server>,
  #[expect(unused)]
  tempdir: TempDir,
}

impl TestServer {
  #[track_caller]
  fn assert_file(&self, hash: Hash) {
    let contents = fs::read(self.data_dir.join("files").join(hash.to_string())).unwrap();
    assert_eq!(Hash::bytes(&contents), hash);
  }

  #[track_caller]
  fn assert_incoming_empty(&self) {
    assert_eq!(
      fs::read_dir(self.data_dir.join("incoming"))
        .unwrap()
        .count(),
      0,
    );
  }

  fn builder() -> TestServerBuilder {
    TestServerBuilder {
      copyright: None,
      domains: HashSet::new(),
      mounts: Vec::new(),
      read_config: ReadConfig::Public,
      scheme: Scheme::Http,
      unstable: false,
      url: None,
      write_config: WriteConfig::Unrestricted,
    }
  }

  fn delete(&self, path: impl Into<String>) -> TestRequestBuilder {
    TestRequestBuilder::new(Method::DELETE, path, self.router.clone())
  }

  fn get(&self, path: impl Into<String>) -> TestRequestBuilder {
    TestRequestBuilder::new(Method::GET, path, self.router.clone())
  }

  fn head(&self, path: impl Into<String>) -> TestRequestBuilder {
    TestRequestBuilder::new(Method::HEAD, path, self.router.clone())
  }

  fn new() -> Self {
    Self::builder().build()
  }

  fn post(&self, path: impl Into<String>) -> TestRequestBuilder {
    TestRequestBuilder::new(Method::POST, path, self.router.clone())
  }

  fn publish(&self, fingerprint: Fingerprint, number: u64) -> RevisionHash {
    self.post(format!("/api/package/{fingerprint}")).send();

    let revision = self.write_revision(fingerprint, None);

    self
      .post(format!("/api/revision/{revision}"))
      .body(
        api::revision::post::Request {
          mode: api::revision::post::Mode::New,
        }
        .encode_to_vec(),
      )
      .assert_body(api::revision::post::Response { number }.encode_to_vec())
      .send();

    revision
  }

  fn put(&self, path: impl Into<String>) -> TestRequestBuilder {
    TestRequestBuilder::new(Method::PUT, path, self.router.clone())
  }

  fn register(&self, authenticator: &passkey::Authenticator, username: &str) -> Session {
    let invite = self
      .server
      .create_invite(&username.parse().unwrap())
      .unwrap();

    self
      .server
      .redeem_invite(invite, &authenticator.passkey(), &username.parse().unwrap())
      .unwrap()
  }

  fn sign(&self, revision: RevisionHash) -> Hash {
    let signature = PrivateKey::zero().sign(revision).encode_to_vec();

    self.write_file(&signature);

    Hash::bytes(&signature)
  }

  fn write_file(&self, content: &[u8]) {
    fs::write(
      self
        .data_dir
        .join("files")
        .join(Hash::bytes(content).to_string()),
      content,
    )
    .unwrap();
  }

  fn write_revision(
    &self,
    package: Fingerprint,
    parents: impl IntoIterator<Item = RevisionHash>,
  ) -> RevisionHash {
    let parents = parents.into_iter().collect::<Vec<RevisionHash>>();

    let parents = if parents.is_empty() {
      None
    } else {
      Some(parents.try_into().unwrap())
    };

    let revision = Revision { package, parents };

    self.write_file(&revision.encode_to_vec());

    revision.hash()
  }
}

struct TestServerBuilder {
  copyright: Option<String>,
  domains: HashSet<Domain>,
  mounts: Vec<Mount>,
  read_config: ReadConfig,
  scheme: Scheme,
  unstable: bool,
  url: Option<Url>,
  write_config: WriteConfig,
}

impl TestServerBuilder {
  fn build(self) -> TestServer {
    let (tempdir, data_dir) = tempdir();

    let server = Arc::new(Server::with_data_dir(&data_dir, self.unstable).unwrap());

    let router = Serve::router(
      server.clone(),
      Arc::new(self.read_config),
      Arc::new(RedirectConfig::Disabled),
      Arc::new(ServerConfig {
        copyright: self.copyright,
        domains: self.domains,
        mounts: self.mounts,
        url: self.url,
      }),
      Arc::new(self.write_config),
    )
    .layer(Extension(self.scheme));

    TestServer {
      data_dir,
      router,
      server,
      tempdir,
    }
  }

  fn copyright(mut self, copyright: &str) -> Self {
    self.copyright = Some(copyright.into());
    self
  }

  fn domain(mut self, domain: &str) -> Self {
    self.domains.insert(domain.parse().unwrap());
    self
  }

  fn mount(mut self, package: PackageIdentifier, name: Option<&str>) -> Self {
    self.mounts.push(Mount {
      name: name.map(str::to_owned),
      package,
    });
    self
  }

  fn read_config(mut self, read_config: ReadConfig) -> Self {
    self.read_config = read_config;
    self
  }

  fn scheme(mut self, scheme: Scheme) -> Self {
    self.scheme = scheme;
    self
  }

  fn unstable(mut self) -> Self {
    self.unstable = true;
    self
  }

  fn url(mut self, url: Url) -> Self {
    self.url = Some(url);
    self
  }

  fn write_config(mut self, write_config: WriteConfig) -> Self {
    self.write_config = write_config;
    self
  }
}

#[test]
fn account_key_sets_key() {
  let server = TestServer::builder()
    .read_config(ReadConfig::Private {
      domain: "filepack.example".parse().unwrap(),
      key: PrivateKey::generate().public_key(),
    })
    .build();

  let session = server.register(&passkey::Authenticator::new(b"foo"), "bar");

  let cookie = format!("{}={session}", Session::COOKIE);

  server
    .post("/account/key")
    .header(header::COOKIE, &cookie)
    .form(&[("key", PublicKey::EXAMPLE)])
    .status(StatusCode::SEE_OTHER)
    .assert_header(header::LOCATION, "/account")
    .send();

  server
    .get("/account")
    .header(header::COOKIE, &cookie)
    .assert_response(
      AccountHtml {
        key: Some(PublicKey::EXAMPLE.parse().unwrap()),
        username: "bar".parse().unwrap(),
      }
      .page(PageContext {
        base: None,
        copyright: false,
        username: Some("bar".parse().unwrap()),
        users: true,
      }),
    )
    .send();
}

#[test]
fn account_key_taken() {
  let server = TestServer::new();

  let a = format!(
    "{}={}",
    Session::COOKIE,
    server.register(&passkey::Authenticator::new(b"foo"), "bar"),
  );

  let b = format!(
    "{}={}",
    Session::COOKIE,
    server.register(&passkey::Authenticator::new(b"baz"), "qux"),
  );

  server
    .post("/account/key")
    .header(header::COOKIE, &a)
    .form(&[("key", PublicKey::EXAMPLE)])
    .status(StatusCode::SEE_OTHER)
    .assert_header(header::LOCATION, "/account")
    .send();

  server
    .post("/account/key")
    .header(header::COOKIE, &b)
    .form(&[("key", PublicKey::EXAMPLE)])
    .assert_error(
      StatusCode::CONFLICT,
      ServerError::PublicKeyTaken {
        key: PublicKey::EXAMPLE.parse().unwrap(),
      },
    )
    .send();

  server
    .post("/account/key")
    .header(header::COOKIE, &a)
    .form(&[(
      "key",
      PrivateKey::generate().public_key().to_string().as_str(),
    )])
    .status(StatusCode::SEE_OTHER)
    .assert_header(header::LOCATION, "/account")
    .send();

  server
    .post("/account/key")
    .header(header::COOKIE, &b)
    .form(&[("key", PublicKey::EXAMPLE)])
    .status(StatusCode::SEE_OTHER)
    .assert_header(header::LOCATION, "/account")
    .send();
}

#[test]
fn account_redirects_to_login() {
  TestServer::new()
    .get("/account")
    .status(StatusCode::SEE_OTHER)
    .assert_header(header::LOCATION, "/login")
    .send();
}

#[test]
fn admin_key_conflicts_with_unrestricted_writes() {
  assert_argument_conflict::<Serve>(
    &[
      "--admin-key",
      PublicKey::EXAMPLE,
      "--domain",
      "foo",
      "--unrestricted-writes",
    ],
    "--admin-key <KEY>",
    "--unrestricted-writes",
  );
}

#[test]
fn admin_key_requires_domain() {
  assert_missing_argument::<Serve>(&["--admin-key", PublicKey::EXAMPLE], &["--domain <DOMAIN>"]);
}

#[test]
fn admin_routes_reject_user_token() {
  let key = PrivateKey::generate();

  let server = TestServer::builder()
    .write_config(WriteConfig::Admin {
      domain: "filepack.example".parse().unwrap(),
      key: PrivateKey::generate().public_key(),
    })
    .build();

  server.register(&passkey::Authenticator::new(b"foo"), "bar");

  server.server.set_key(User(1), key.public_key()).unwrap();

  for (method, path) in [
    (Method::POST, "/api/gc"),
    (Method::POST, "/api/invite"),
    (Method::GET, "/api/users"),
  ] {
    TestRequestBuilder::new(method.clone(), path, server.router.clone())
      .token(Claims::sign(&key, "filepack.example", &method, path).unwrap())
      .status(StatusCode::FORBIDDEN)
      .assert_body("admin key required")
      .send();
  }
}

#[test]
fn api_fallback() {
  TestServer::new()
    .get("/api/foo")
    .status(StatusCode::NOT_FOUND)
    .assert_body("API endpoint not found")
    .send();
}

#[test]
fn api_file() {
  let server = TestServer::new();

  let hash = Hash::bytes(b"bar");

  server
    .get(format!("/api/file/{hash}"))
    .status(StatusCode::NOT_FOUND)
    .assert_body(format!("file with hash {hash} not found"))
    .send();

  server.write_file(b"bar");

  server
    .get(format!("/api/file/{hash}"))
    .assert_body("bar")
    .send();
}

#[test]
fn api_number_invalid() {
  let server = TestServer::new();

  for number in ["+0", "00"] {
    server
      .get(format!("/api/number/{number}"))
      .status(StatusCode::BAD_REQUEST)
      .assert_body(format!(
        "Invalid URL: Cannot parse `number` with value `{number}`: invalid number `{number}`",
      ))
      .send();
  }
}

#[test]
fn api_number_not_found() {
  TestServer::new()
    .get("/api/number/1")
    .status(StatusCode::NOT_FOUND)
    .assert_body("package number 1 not found")
    .send();
}

#[test]
fn api_number_returns_head() {
  let server = TestServer::new();

  let package = PackageBuilder::new().file("foo", b"foo").upload(&server);

  let revision = server.write_revision(package, None);

  server
    .get("/api/number/1")
    .assert_body(api::number::Response { package, revision }.encode_to_vec())
    .send();
}

#[test]
fn api_numbers_returns_numbers() {
  let server = TestServer::new();

  server
    .get("/api/numbers")
    .assert_body(api::numbers::Response::default().encode_to_vec())
    .send();

  PackageBuilder::new().file("foo", b"foo").upload(&server);
  PackageBuilder::new().file("bar", b"bar").upload(&server);

  server.delete("/api/number/1").send();

  server
    .get("/api/numbers")
    .assert_body(
      api::numbers::Response {
        numbers: BTreeSet::from([2]).into(),
      }
      .encode_to_vec(),
    )
    .send();
}

#[test]
fn api_package() {
  let server = TestServer::new();

  let package = PackageBuilder::new();

  let fingerprint = package.fingerprint();

  server
    .head(format!("/api/package/{fingerprint}"))
    .status(StatusCode::NOT_FOUND)
    .send();

  package.upload(&server);

  server.head(format!("/api/package/{fingerprint}")).send();
}

#[test]
fn api_packages_returns_package_fingerprints() {
  let server = TestServer::new();

  server
    .get("/api/packages")
    .assert_body(api::packages::Response::default().encode_to_vec())
    .send();

  let foo = PackageBuilder::new().file("foo", b"foo").upload(&server);
  let bar = PackageBuilder::new().file("bar", b"bar").upload(&server);

  server
    .get("/api/packages")
    .assert_body(
      api::packages::Response {
        packages: BTreeSet::from([foo, bar]).into(),
      }
      .encode_to_vec(),
    )
    .send();
}

#[test]
fn api_revision() {
  let server = TestServer::new();

  let fingerprint = PackageBuilder::new().file("foo", b"foo").upload(&server);

  let revision = server.write_revision(fingerprint, None);

  server
    .get(format!("/api/revision/{revision}"))
    .assert_body(
      api::revision::get::Response {
        numbers: BTreeSet::from([1]).into(),
        signatures: SortedSet::default(),
      }
      .encode_to_vec(),
    )
    .send();

  server.delete("/api/number/1").send();

  server
    .get(format!("/api/revision/{revision}"))
    .assert_body(
      api::revision::get::Response {
        numbers: SortedSet::default(),
        signatures: SortedSet::default(),
      }
      .encode_to_vec(),
    )
    .send();
}

#[test]
fn api_revision_not_found() {
  let server = TestServer::new();

  let package = PackageBuilder::new().file("foo", b"foo");

  let revision = server.write_revision(Fingerprint(package.root.upload(&server)), None);

  server
    .get(format!("/api/revision/{revision}"))
    .status(StatusCode::NOT_FOUND)
    .assert_body(format!("revision {revision} not found"))
    .send();
}

#[test]
fn api_users_returns_users() {
  let server = TestServer::new();

  let invite = server
    .server
    .create_invite(&"foo".parse().unwrap())
    .unwrap();

  server
    .server
    .redeem_invite(
      invite,
      &passkey::Authenticator::new(b"bar").passkey(),
      &"baz".parse().unwrap(),
    )
    .unwrap();

  server
    .get("/api/users")
    .assert_body(
      api::users::Response {
        users: BTreeMap::from([(
          "baz".parse().unwrap(),
          api::users::User {
            id: 1,
            invite: "foo".parse().unwrap(),
          },
        )]),
      }
      .encode_to_vec(),
    )
    .send();
}

#[test]
fn api_version_accepted() {
  TestServer::new()
    .get("/api/numbers")
    .header(API_VERSION_HEADER, "0")
    .assert_body(api::numbers::Response::default().encode_to_vec())
    .send();
}

#[test]
fn api_version_malformed() {
  TestServer::new()
    .get("/api/numbers")
    .header(API_VERSION_HEADER, "foo")
    .status(StatusCode::BAD_REQUEST)
    .assert_body("malformed API version header `foo`")
    .send();
}

#[test]
fn api_version_response_header() {
  TestServer::new()
    .get("/api/numbers")
    .assert_header(API_VERSION_HEADER, "0")
    .assert_body(api::numbers::Response::default().encode_to_vec())
    .send();
}

#[test]
fn api_version_unsupported() {
  let server = TestServer::new();

  server
    .get("/api/numbers")
    .header(API_VERSION_HEADER, "1")
    .status(StatusCode::BAD_REQUEST)
    .assert_body("unsupported API version 1, this server supports API version 0")
    .send();

  server
    .get("/api/foo")
    .header(API_VERSION_HEADER, "1")
    .status(StatusCode::BAD_REQUEST)
    .assert_body("unsupported API version 1, this server supports API version 0")
    .send();
}

#[test]
fn api_version_web_route() {
  TestServer::new()
    .get("/")
    .header(API_VERSION_HEADER, "1")
    .assert_header_absent(API_VERSION_HEADER)
    .ignore_body()
    .send();
}

#[test]
fn artwork_missing() {
  let server = TestServer::new();

  let artwork = b"foo";
  server.write_file(artwork);

  let metadata = Metadata {
    artwork: Some(Image::test("cover.png")),
    ..Metadata::default()
  };
  let metadata_deco = metadata.encode_to_vec();
  server.write_file(&metadata_deco);

  let (deco, hash) = Directory::new().insert_file("cover.png,", artwork).deco();
  let fingerprint = Fingerprint(hash);
  server.write_file(&deco);

  server.post(format!("/api/directory/{hash}")).send();
  server.publish(fingerprint, 1);

  let mut corrupt = Directory::new();
  corrupt.insert_file(Metadata::DECO_FILENAME, &metadata_deco);

  let corrupt = corrupt.encode_to_vec();
  fs::write(
    server.data_dir.join("files").join(hash.to_string()),
    &corrupt,
  )
  .unwrap();

  server
    .get(format!("/artwork/{fingerprint}"))
    .status(StatusCode::INTERNAL_SERVER_ERROR)
    .assert_body(format!(
      "file `cover.png` missing from package {fingerprint}",
    ))
    .send();
}

#[test]
fn artwork_not_found_without_artwork() {
  let server = TestServer::new();

  let fingerprint = PackageBuilder::new()
    .metadata(&Metadata::default())
    .upload(&server);

  server
    .get(format!("/artwork/{fingerprint}"))
    .status(StatusCode::NOT_FOUND)
    .assert_body(format!("package {fingerprint} artwork not found"))
    .send();
}

#[test]
fn artwork_package_not_found() {
  let server = TestServer::new();

  let fingerprint = Fingerprint(Hash::bytes(b"foo"));

  server
    .get(format!("/artwork/{fingerprint}"))
    .status(StatusCode::NOT_FOUND)
    .assert_body(format!("package {fingerprint} not found"))
    .send();
}

#[test]
fn artwork_response() {
  #[track_caller]
  fn case(filename: &str, content_disposition: &str, content_type: &str) {
    let server = TestServer::new();

    let artwork = b"foo";
    let artwork_hash = Hash::bytes(artwork);
    server.write_file(artwork);

    let metadata = Metadata {
      artwork: Some(Image::test(filename)),
      ..Metadata::default()
    };
    let metadata_deco = metadata.encode_to_vec();
    server.write_file(&metadata_deco);

    let (deco, hash) = Directory::new()
      .insert_file(filename, artwork)
      .insert_file(Metadata::DECO_FILENAME, &metadata_deco)
      .deco();

    let fingerprint = Fingerprint(hash);
    server.write_file(&deco);

    server.post(format!("/api/directory/{hash}")).send();
    server.publish(fingerprint, 1);

    server
      .get(format!("/artwork/{fingerprint}"))
      .assert_header(header::ACCEPT_RANGES, "bytes")
      .assert_header(header::CACHE_CONTROL, "public, max-age=31536000, immutable")
      .assert_header(header::CONTENT_DISPOSITION, content_disposition)
      .assert_header(header::CONTENT_LENGTH, "3")
      .assert_header(
        header::CONTENT_SECURITY_POLICY,
        "sandbox, frame-ancestors 'self'",
      )
      .assert_header(header::CONTENT_TYPE, content_type)
      .assert_header(header::ETAG, format!("\"{artwork_hash}\""))
      .assert_body(artwork)
      .send();

    server
      .get(format!("/artwork/{fingerprint}"))
      .range("bytes=1-2")
      .status(StatusCode::PARTIAL_CONTENT)
      .assert_header(header::ACCEPT_RANGES, "bytes")
      .assert_header(header::CONTENT_RANGE, "bytes 1-2/3")
      .assert_header(header::CONTENT_LENGTH, "2")
      .assert_body("oo")
      .send();
  }

  case(
    "cover.png",
    "inline; filename*=UTF-8''artwork.png",
    "image/png",
  );
  case(
    "cover.jpg",
    "inline; filename*=UTF-8''artwork.jpg",
    "image/jpeg",
  );
}

#[test]
fn artwork_thumbnail_response() {
  let server = TestServer::new();

  let artwork: &[u8] = b"foo";
  let thumbnail: &[u8] = b"barbar";

  let with_thumbnail = PackageBuilder::new()
    .metadata(&Metadata {
      artwork: Some(Image::test("cover.png")),
      thumbnails: Some(
        [(
          "cover.png".parse().unwrap(),
          Image::test("thumbnails/cover.jpg"),
        )]
        .into(),
      ),
      ..default()
    })
    .file("cover.png", artwork)
    .file("thumbnails/cover.jpg", thumbnail)
    .upload(&server);

  server
    .get(format!("/artwork/{with_thumbnail}/thumbnail"))
    .assert_header(header::CACHE_CONTROL, "public, max-age=31536000, immutable")
    .assert_header(
      header::CONTENT_DISPOSITION,
      "inline; filename*=UTF-8''thumbnail.jpg",
    )
    .assert_header(header::CONTENT_LENGTH, "6")
    .assert_header(header::CONTENT_TYPE, "image/jpeg")
    .assert_header(header::ETAG, format!("\"{}\"", Hash::bytes(thumbnail)))
    .assert_body(thumbnail)
    .send();

  let without_thumbnail = PackageBuilder::new()
    .metadata(&Metadata {
      artwork: Some(Image::test("cover.png")),
      ..default()
    })
    .file("cover.png", artwork)
    .upload(&server);

  server
    .get(format!("/artwork/{without_thumbnail}/thumbnail"))
    .assert_header(
      header::CONTENT_DISPOSITION,
      "inline; filename*=UTF-8''thumbnail.png",
    )
    .assert_header(header::CONTENT_LENGTH, "3")
    .assert_header(header::CONTENT_TYPE, "image/png")
    .assert_header(header::ETAG, format!("\"{}\"", Hash::bytes(artwork)))
    .assert_body(artwork)
    .send();
}

#[test]
fn challenge_requires_https() {
  TestServer::new()
    .post("/challenge")
    .status(StatusCode::BAD_REQUEST)
    .assert_body("HTTPS required")
    .send();
}

#[test]
fn closed_server_forbids_writes() {
  TestServer::builder()
    .write_config(WriteConfig::Forbidden)
    .build()
    .put(format!("/api/file/{}", Hash::bytes(b"bar")))
    .body("bar")
    .status(StatusCode::FORBIDDEN)
    .assert_body(
      "writes forbidden, server must be started with `--admin-key` or `--unrestricted-writes`",
    )
    .send();
}

#[test]
fn colophon_not_found() {
  let server = TestServer::new();

  let fingerprint = PackageBuilder::new()
    .metadata(&Metadata::default())
    .upload(&server);

  server
    .get(format!("/colophon/{fingerprint}"))
    .status(StatusCode::NOT_FOUND)
    .assert_body(format!("package {fingerprint} colophon not found"))
    .send();
}

#[test]
fn colophon_response() {
  let server = TestServer::new();

  let fingerprint = PackageBuilder::new()
    .file("foo.md", b"bar")
    .metadata(&Metadata {
      package: Some(PackageMetadata {
        colophon: Some(Text::new("foo.md".parse().unwrap()).unwrap()),
        ..default()
      }),
      ..default()
    })
    .upload(&server);

  server
    .get(format!("/colophon/{fingerprint}"))
    .assert_header(
      header::CONTENT_DISPOSITION,
      "inline; filename*=UTF-8''COLOPHON.md",
    )
    .assert_header(header::CONTENT_TYPE, "text/plain;charset=utf-8")
    .assert_body("bar")
    .send();
}

#[test]
fn copyright_home() {
  TestServer::builder()
    .copyright("foo")
    .build()
    .get("/")
    .assert_response(
      HomeHtml {
        packages: Vec::new(),
      }
      .page(PageContext {
        base: None,
        copyright: true,
        username: None,
        users: false,
      }),
    )
    .send();
}

#[test]
fn copyright_not_found() {
  TestServer::new()
    .get("/copyright")
    .assert_error(StatusCode::NOT_FOUND, ServerError::PageNotFound)
    .send();
}

#[test]
fn copyright_private() {
  let url = "https://foo".parse::<Url>().unwrap();

  let server = TestServer::builder()
    .copyright("bar")
    .read_config(ReadConfig::Private {
      domain: "filepack.example".parse().unwrap(),
      key: PrivateKey::generate().public_key(),
    })
    .url(url.clone())
    .build();

  let context = || PageContext {
    base: Some(url.clone()),
    copyright: true,
    username: None,
    users: false,
  };

  server
    .get("/copyright")
    .assert_response(CopyrightHtml { text: "bar".into() }.page(context()))
    .send();

  server
    .get("/login")
    .assert_response(LoginHtml.page(context()))
    .send();

  let invite = server
    .server
    .create_invite(&"baz".parse().unwrap())
    .unwrap();

  server
    .get(format!("/register/{invite}"))
    .assert_response(
      RegisterHtml {
        invite,
        options: Passkey::options(invite, &url),
      }
      .page(context()),
    )
    .send();
}

#[test]
fn corrupt_directory() {
  let server = TestServer::new();

  let (deco, hash) = Directory::new().deco();
  server.write_file(&deco);

  server.post(format!("/api/directory/{hash}")).send();

  fs::write(server.data_dir.join("files").join(hash.to_string()), "foo").unwrap();

  server
    .get(format!("/directory/{hash}"))
    .assert_error(
      StatusCode::INTERNAL_SERVER_ERROR,
      ServerError::DirectoryCorrupt {
        hash,
        source: DecodeError::Malformed(MalformedError::Truncated),
      },
    )
    .send();
}

#[test]
fn corrupt_package_metadata() {
  let server = TestServer::new();

  let metadata = Metadata::default();

  let fingerprint = PackageBuilder::new().metadata(&metadata).upload(&server);

  fs::write(
    server
      .data_dir
      .join("files")
      .join(Hash::bytes(&metadata.encode_to_vec()).to_string()),
    "foo",
  )
  .unwrap();

  server
    .get("/package/1")
    .assert_error(
      StatusCode::INTERNAL_SERVER_ERROR,
      ServerError::PackageMetadataCorrupt {
        fingerprint,
        source: DecodeError::Malformed(MalformedError::Truncated),
      },
    )
    .send();
}

#[test]
fn corrupt_revision() {
  let server = TestServer::new();

  let fingerprint = PackageBuilder::new().file("foo", b"foo").upload(&server);

  let revision = fingerprint.revision().hash();

  fs::write(
    server
      .data_dir
      .join("files")
      .join(Hash::from(revision).to_string()),
    "foo",
  )
  .unwrap();

  server
    .get("/package/1")
    .assert_error(
      StatusCode::INTERNAL_SERVER_ERROR,
      ServerError::RevisionCorrupt {
        revision,
        source: DecodeError::Malformed(MalformedError::Truncated),
      },
    )
    .send();
}

#[test]
fn create_invite_rejects_duplicate_label() {
  let server = TestServer::builder()
    .url("https://foo".parse().unwrap())
    .build();

  let request = api::invite::Request {
    label: "bar".parse().unwrap(),
  }
  .encode_to_vec();

  server
    .post("/api/invite")
    .body(&request)
    .ignore_body()
    .send();

  server
    .post("/api/invite")
    .body(&request)
    .status(StatusCode::CONFLICT)
    .assert_body("invite with label `bar` already exists")
    .send();
}

#[test]
fn create_invite_rejects_missing_auth_header() {
  let server = TestServer::builder()
    .write_config(WriteConfig::Admin {
      domain: "filepack.example".parse().unwrap(),
      key: PrivateKey::generate().public_key(),
    })
    .build();

  server
    .post("/api/invite")
    .status(StatusCode::UNAUTHORIZED)
    .assert_body("missing authorization header")
    .send();
}

#[test]
fn create_invite_requires_https() {
  TestServer::new()
    .post("/api/invite")
    .body(
      api::invite::Request {
        label: "foo".parse().unwrap(),
      }
      .encode_to_vec(),
    )
    .status(StatusCode::BAD_REQUEST)
    .assert_body("HTTPS required")
    .send();
}

#[test]
fn cross_origin_request_allowed() {
  #[track_caller]
  fn case(method: Method, name: HeaderName, value: &str) {
    TestRequestBuilder::new(method, "/api/foo", TestServer::new().router)
      .header(name, value)
      .status(StatusCode::NOT_FOUND)
      .assert_body("API endpoint not found")
      .send();
  }

  case(Method::POST, SEC_FETCH_SITE, "same-origin");
  case(Method::POST, SEC_FETCH_SITE, "none");
  case(Method::POST, header::ORIGIN, "http://localhost");
  case(Method::GET, SEC_FETCH_SITE, "cross-site");

  TestServer::new()
    .post("/api/foo")
    .host(Some("[0:0::1]:8000"))
    .header(header::ORIGIN, "http://[::1]:8000")
    .status(StatusCode::NOT_FOUND)
    .assert_body("API endpoint not found")
    .send();

  TestServer::builder()
    .scheme(Scheme::Https)
    .build()
    .post("/api/foo")
    .header(header::ORIGIN, "https://localhost")
    .status(StatusCode::NOT_FOUND)
    .assert_body("API endpoint not found")
    .send();
}

#[test]
fn cross_origin_request_rejected() {
  #[track_caller]
  fn case(name: HeaderName, value: &str) {
    TestServer::new()
      .post("/api/foo")
      .header(name, value)
      .status(StatusCode::FORBIDDEN)
      .assert_body("cross-origin request forbidden")
      .send();
  }

  case(SEC_FETCH_SITE, "cross-site");
  case(SEC_FETCH_SITE, "same-site");
  case(header::ORIGIN, "http://foo");
  case(header::ORIGIN, "http://localhost:8000");
  case(header::ORIGIN, "null");
  case(header::ORIGIN, "foo");

  TestServer::builder()
    .scheme(Scheme::Https)
    .build()
    .post("/api/foo")
    .header(header::ORIGIN, "http://localhost")
    .status(StatusCode::FORBIDDEN)
    .assert_body("cross-origin request forbidden")
    .send();
}

#[test]
fn default_serve_matches_parsed() {
  assert_eq!(
    Serve::default(),
    Serve::try_parse_from(["filepack"]).unwrap(),
  );
}

#[test]
fn delete_number_forbidden() {
  let server = TestServer::new();

  PackageBuilder::new().file("foo", b"foo").upload(&server);

  let error = server
    .server
    .delete_number(1, Principal::User(User(1)))
    .unwrap_err();

  assert_matches!(error, ServerError::PackageNumberNotOwned { number: 1 });

  assert_eq!(error.status_code(), StatusCode::FORBIDDEN);
}

#[test]
fn delete_number_keeps_shared_head() {
  let server = TestServer::new();

  let foo = PackageBuilder::new().file("foo", b"foo").upload(&server);
  let revision = server.write_revision(foo, None);

  PackageBuilder::new().file("bar", b"bar").upload(&server);

  server
    .post(format!("/api/revision/{revision}"))
    .body(
      api::revision::post::Request {
        mode: api::revision::post::Mode::Replace { number: 2 },
      }
      .encode_to_vec(),
    )
    .assert_body(api::revision::post::Response { number: 2 }.encode_to_vec())
    .send();

  server.delete("/api/number/1").send();

  server
    .get(format!("/api/revision/{revision}"))
    .assert_body(
      api::revision::get::Response {
        numbers: BTreeSet::from([2]).into(),
        signatures: SortedSet::default(),
      }
      .encode_to_vec(),
    )
    .send();
}

#[test]
fn delete_package_not_found() {
  TestServer::new()
    .delete("/api/number/1")
    .status(StatusCode::NOT_FOUND)
    .assert_body("package number 1 not found")
    .send();
}

#[test]
fn delete_package_rejects_missing_auth_header() {
  let admin = PrivateKey::generate();
  let server = TestServer::builder()
    .write_config(WriteConfig::Admin {
      domain: "filepack.example".parse().unwrap(),
      key: admin.public_key(),
    })
    .build();

  server
    .delete("/api/number/1")
    .status(StatusCode::UNAUTHORIZED)
    .assert_body("missing authorization header")
    .send();
}

#[test]
fn delete_package_removes_number() {
  let server = TestServer::new();

  PackageBuilder::new().file("foo", b"foo").upload(&server);

  server.delete("/api/number/1").send();

  server
    .get("/package/1")
    .assert_error(
      StatusCode::NOT_FOUND,
      ServerError::PackageNumberNotFound { number: 1 },
    )
    .send();
}

#[test]
fn delete_package_removes_package() {
  let server = TestServer::new();

  let fingerprint = PackageBuilder::new().file("foo", b"foo").upload(&server);

  server.delete("/api/number/1").send();

  server
    .get("/api/numbers")
    .assert_body(api::numbers::Response::default().encode_to_vec())
    .send();

  server
    .get("/api/packages")
    .assert_body(
      api::packages::Response {
        packages: BTreeSet::from([fingerprint]).into(),
      }
      .encode_to_vec(),
    )
    .send();

  server.post("/api/gc").ignore_body().send();

  server
    .get("/api/packages")
    .assert_body(api::packages::Response::default().encode_to_vec())
    .send();
}

#[test]
fn domain_required_for_canonical_domain_options() {
  #[track_caller]
  fn case(args: &[&str]) {
    assert_missing_argument::<Serve>(args, &["--domain <DOMAIN>"]);
  }

  case(&["--https"]);
  case(&["--https-port", "443"]);
  case(&["--redirect", "bar"]);
  case(&["--redirect-http-to-https"]);
}

#[test]
fn domains_include_redirects() {
  assert_eq!(
    Serve {
      domain: Some("foo".parse().unwrap()),
      redirects: vec!["bar".parse().unwrap()],
      ..Serve::default()
    }
    .domains(),
    vec!["foo".parse().unwrap(), "bar".parse().unwrap()],
  );
}

#[test]
fn download_range() {
  let server = TestServer::new();

  let hash = Hash::bytes(b"foobarbaz");
  server.write_file(b"foobarbaz");

  server
    .get(format!("/file/{hash}"))
    .range("bytes=0-2")
    .status(StatusCode::PARTIAL_CONTENT)
    .assert_header(header::ACCEPT_RANGES, "bytes")
    .assert_header(header::CONTENT_DISPOSITION, "attachment")
    .assert_header(header::CONTENT_RANGE, "bytes 0-2/9")
    .assert_header(header::CONTENT_LENGTH, "3")
    .assert_body("foo")
    .send();
}

#[test]
fn download_response() {
  let server = TestServer::new();

  let hash = Hash::bytes(b"bar");
  server.write_file(b"bar");

  server
    .get(format!("/file/{hash}"))
    .assert_header(header::ACCEPT_RANGES, "bytes")
    .assert_header(header::CACHE_CONTROL, "public, max-age=31536000, immutable")
    .assert_header(header::CONTENT_DISPOSITION, "attachment")
    .assert_header(header::CONTENT_LENGTH, "3")
    .assert_header(
      header::CONTENT_SECURITY_POLICY,
      "sandbox, frame-ancestors 'self'",
    )
    .assert_header(header::CONTENT_TYPE, "application/octet-stream")
    .assert_header(header::ETAG, format!("\"{hash}\""))
    .assert_body("bar")
    .send();
}

#[test]
fn fallback() {
  TestServer::new()
    .get("/nonexistent")
    .assert_error(StatusCode::NOT_FOUND, ServerError::PageNotFound)
    .send();
}

#[test]
fn fallback_shadows_named_mount() {
  TestServer::builder()
    .mount(PackageIdentifier::Number(1), Some(Fingerprint::EXAMPLE))
    .build()
    .get(format!("/{}", Fingerprint::EXAMPLE))
    .status(StatusCode::PERMANENT_REDIRECT)
    .assert_header(
      header::LOCATION,
      format!("/package/{}", Fingerprint::EXAMPLE),
    )
    .send();
}

#[test]
fn favicon() {
  TestServer::new()
    .get("/favicon.ico")
    .assert_static("favicon.svg")
    .send();
}

#[test]
fn file_with_path_inline() {
  let server = TestServer::new();

  server.write_file(b"foo");

  server
    .get(format!("/file/{}/bar.png", Hash::bytes(b"foo")))
    .assert_header(header::CACHE_CONTROL, "public, max-age=31536000, immutable")
    .assert_header(header::CONTENT_TYPE, "image/png")
    .assert_header_absent(header::CONTENT_DISPOSITION)
    .assert_body("foo")
    .send();
}

#[test]
fn file_with_path_markdown() {
  let server = TestServer::new();

  server.write_file(b"foo");

  server
    .get(format!("/file/{}/bar.md", Hash::bytes(b"foo")))
    .assert_header(
      header::CONTENT_SECURITY_POLICY,
      "sandbox, frame-ancestors 'self'",
    )
    .assert_header(header::CONTENT_TYPE, "text/plain;charset=utf-8")
    .assert_header_absent(header::CONTENT_DISPOSITION)
    .assert_body("foo")
    .send();
}

#[test]
fn file_with_path_nested() {
  let server = TestServer::new();

  server.write_file(b"foo");

  server
    .get(format!("/file/{}/bar/baz.png", Hash::bytes(b"foo")))
    .assert_header(header::CONTENT_TYPE, "image/png")
    .assert_body("foo")
    .send();
}

#[test]
fn file_with_path_redirect() {
  let hash = Hash::bytes(b"foo");

  TestServer::new()
    .get(format!("/file/{hash}/bar.rtf"))
    .status(StatusCode::TEMPORARY_REDIRECT)
    .assert_header(header::LOCATION, format!("/file/{hash}"))
    .send();
}

#[test]
fn files_empty() {
  TestServer::new()
    .get("/files")
    .assert_page(FilesHtml { files: Vec::new() })
    .send();
}

#[test]
fn files_non_empty() {
  let server = TestServer::new();

  server.write_file(b"foo");
  server.write_file(b"bar");
  server.write_file(b"baz");

  fs::write(server.data_dir.join("files").join("not-a-hash"), "").unwrap();

  let mut files = vec![
    Hash::bytes(b"foo"),
    Hash::bytes(b"bar"),
    Hash::bytes(b"baz"),
  ];
  files.sort();

  server.get("/files").assert_page(FilesHtml { files }).send();
}

#[test]
fn fingerprint_redirects_to_package() {
  TestServer::new()
    .get(format!("/{}", Fingerprint::EXAMPLE))
    .status(StatusCode::PERMANENT_REDIRECT)
    .assert_header(
      header::LOCATION,
      format!("/package/{}", Fingerprint::EXAMPLE),
    )
    .send();

  TestServer::new()
    .get(format!("/{}", RevisionHash::EXAMPLE))
    .status(StatusCode::PERMANENT_REDIRECT)
    .assert_header(
      header::LOCATION,
      format!("/package/{}", RevisionHash::EXAMPLE),
    )
    .send();
}

#[test]
fn gc_empty_server_removes_nothing() {
  TestServer::new()
    .post("/api/gc")
    .assert_body(api::gc::Response::default().encode_to_vec())
    .send();
}

#[test]
fn gc_ignores_missing_mounts() {
  TestServer::builder()
    .mount(
      PackageIdentifier::Fingerprint(Fingerprint::EXAMPLE.parse().unwrap()),
      None,
    )
    .mount(
      PackageIdentifier::RevisionHash(RevisionHash::EXAMPLE.parse().unwrap()),
      None,
    )
    .build()
    .post("/api/gc")
    .assert_body(api::gc::Response::default().encode_to_vec())
    .send();
}

#[test]
fn gc_ignores_non_hash_filenames() {
  let server = TestServer::new();

  fs::write(server.data_dir.join("files").join("not-a-hash"), "").unwrap();

  server
    .post("/api/gc")
    .assert_body(api::gc::Response::default().encode_to_vec())
    .send();

  assert!(
    server
      .data_dir
      .join("files")
      .join("not-a-hash")
      .try_exists()
      .unwrap()
  );
}

#[test]
fn gc_rejects_missing_auth_header() {
  let admin = PrivateKey::generate();
  let server = TestServer::builder()
    .write_config(WriteConfig::Admin {
      domain: "filepack.example".parse().unwrap(),
      key: admin.public_key(),
    })
    .build();

  server
    .post("/api/gc")
    .status(StatusCode::UNAUTHORIZED)
    .assert_body("missing authorization header")
    .send();
}

#[test]
fn gc_removes_signatures_of_removed_revisions() {
  let server = TestServer::new();

  let package = PackageBuilder::new().file("foo", b"foo");

  let (root_deco, root_hash) = package.directory().deco();

  let fingerprint = package.upload(&server);

  let revision = fingerprint.revision();

  let revision_hash = revision.hash();

  let signature = PrivateKey::zero().sign(revision_hash).encode_to_vec();

  let signature_hash = Hash::bytes(&signature);

  server.write_file(&signature);

  server
    .post(format!("/api/signature/{signature_hash}"))
    .send();

  server.delete("/api/number/1").send();

  server
    .post("/api/gc")
    .assert_body(
      api::gc::Response {
        bytes: root_deco.len().into_u64()
          + 3
          + revision.encode_to_vec().len().into_u64()
          + signature.len().into_u64(),
        directories: BTreeSet::from([root_hash]).into(),
        files: BTreeSet::from([
          root_hash,
          Hash::bytes(b"foo"),
          revision_hash.into(),
          signature_hash,
        ])
        .into(),
        packages: BTreeSet::from([fingerprint]).into(),
        revisions: BTreeSet::from([revision_hash]).into(),
        signatures: BTreeSet::from([signature_hash]).into(),
      }
      .encode_to_vec(),
    )
    .send();
}

#[test]
fn gc_removes_unreachable_and_retains_reachable_data() {
  let server = TestServer::new();

  let retained = PackageBuilder::new()
    .file("bar/qux", b"qux")
    .file("baz/qux", b"qux")
    .file("foo", b"foo");

  let retained_hash = retained.directory().deco().1;

  let retained_subdirectory_hash = Directory::new().insert_file("qux", b"qux").deco().1;

  retained.upload(&server);

  let mut subdirectory = Directory::new();
  subdirectory.insert_file("baz", b"baz");

  let (subdirectory_deco, subdirectory_hash) = subdirectory.deco();

  let package = PackageBuilder::new()
    .file("bar/baz", b"baz")
    .file("foo", b"foo");

  let (root_deco, root_hash) = package.directory().deco();

  let fingerprint = package.upload(&server);

  let revision = fingerprint.revision();

  let revision_hash = revision.hash();

  server.delete("/api/number/2").send();

  server
    .post("/api/gc")
    .assert_body(
      api::gc::Response {
        bytes: root_deco.len().into_u64()
          + subdirectory_deco.len().into_u64()
          + 3
          + revision.encode_to_vec().len().into_u64(),
        directories: BTreeSet::from([root_hash, subdirectory_hash]).into(),
        files: BTreeSet::from([
          root_hash,
          subdirectory_hash,
          Hash::bytes(b"baz"),
          revision_hash.into(),
        ])
        .into(),
        packages: BTreeSet::from([fingerprint]).into(),
        revisions: BTreeSet::from([revision_hash]).into(),
        signatures: SortedSet::default(),
      }
      .encode_to_vec(),
    )
    .send();

  server.assert_file(retained_hash);
  server.assert_file(retained_subdirectory_hash);
  server.assert_file(Hash::bytes(b"foo"));
  server.assert_file(Hash::bytes(b"qux"));

  assert_eq!(
    fs::read_dir(server.data_dir.join("files")).unwrap().count(),
    5,
  );
}

#[test]
fn gc_retains_directory_referenced_as_file() {
  let server = TestServer::new();
  let (directory, hash) = Directory::new().insert_file("foo", b"bar").deco();

  PackageBuilder::new()
    .file("foo/foo", b"bar")
    .file("bar", &directory)
    .upload(&server);

  server
    .post("/api/gc")
    .assert_body(api::gc::Response::default().encode_to_vec())
    .send();

  server.assert_file(hash);
  server.assert_file(Hash::bytes(b"bar"));
}

#[test]
fn gc_retains_merge_parents() {
  let server = TestServer::new();

  let foo = PackageBuilder::new().file("foo", b"foo").upload(&server);
  let a = server.write_revision(foo, None);

  let bar = PackageBuilder::new().file("bar", b"bar").upload(&server);
  let b = server.write_revision(bar, None);

  let baz = PackageBuilder::new().file("baz", b"baz");
  let baz = Fingerprint(baz.root.upload(&server));
  server.post(format!("/api/package/{baz}")).send();

  let merge = server.write_revision(baz, [a, b]);

  server
    .post(format!("/api/revision/{merge}"))
    .body(
      api::revision::post::Request {
        mode: api::revision::post::Mode::Update { number: 1 },
      }
      .encode_to_vec(),
    )
    .assert_body(api::revision::post::Response { number: 1 }.encode_to_vec())
    .send();

  server.delete("/api/number/2").send();

  server
    .post("/api/gc")
    .assert_body(api::gc::Response::default().encode_to_vec())
    .send();
}

#[test]
fn gc_retains_package_mounted_by_fingerprint() {
  let package = PackageBuilder::new().file("foo", b"bar");

  let fingerprint = package.fingerprint();

  let server = TestServer::builder()
    .mount(PackageIdentifier::Fingerprint(fingerprint), None)
    .build();

  package.upload(&server);

  server.delete("/api/number/1").send();

  let revision = fingerprint.revision();

  server
    .post("/api/gc")
    .assert_body(
      api::gc::Response {
        bytes: revision.encode_to_vec().len().into_u64(),
        files: BTreeSet::from([revision.hash().into()]).into(),
        revisions: BTreeSet::from([revision.hash()]).into(),
        ..api::gc::Response::default()
      }
      .encode_to_vec(),
    )
    .send();
}

#[test]
fn gc_retains_package_mounted_by_revision() {
  let package = PackageBuilder::new().file("foo", b"bar");

  let revision = package.fingerprint().revision().hash();

  let server = TestServer::builder()
    .mount(PackageIdentifier::RevisionHash(revision), None)
    .build();

  package.upload(&server);

  server.delete("/api/number/1").send();

  server
    .post("/api/gc")
    .assert_body(api::gc::Response::default().encode_to_vec())
    .send();
}

#[test]
fn gc_retains_signatures_of_reachable_revisions() {
  let server = TestServer::new();

  let fingerprint = PackageBuilder::new().file("foo", b"foo").upload(&server);

  let signature = server.sign(fingerprint.revision().hash());

  server.post(format!("/api/signature/{signature}")).send();

  server
    .post("/api/gc")
    .assert_body(api::gc::Response::default().encode_to_vec())
    .send();

  server.assert_file(signature);
}

#[test]
fn gc_shares_ancestors() {
  let server = TestServer::new();

  let foo = PackageBuilder::new().file("foo", b"foo").upload(&server);
  let foo_hash = Hash::from(foo);
  let root = server.write_revision(foo, None);

  let bar = PackageBuilder::new().file("bar", b"bar");
  let (bar_deco, bar_hash) = bar.directory().deco();
  let bar = Fingerprint(bar.root.upload(&server));
  server.post(format!("/api/package/{bar}")).send();

  let revision = Revision {
    package: bar,
    parents: Some(NonEmptyOrderedSet::singleton(root)),
  };

  let head = server.write_revision(bar, Some(root));

  server
    .post(format!("/api/revision/{head}"))
    .body(
      api::revision::post::Request {
        mode: api::revision::post::Mode::Update { number: 1 },
      }
      .encode_to_vec(),
    )
    .assert_body(api::revision::post::Response { number: 1 }.encode_to_vec())
    .send();

  server
    .post(format!("/api/revision/{root}"))
    .body(
      api::revision::post::Request {
        mode: api::revision::post::Mode::New,
      }
      .encode_to_vec(),
    )
    .assert_body(api::revision::post::Response { number: 2 }.encode_to_vec())
    .send();

  server
    .post("/api/gc")
    .assert_body(api::gc::Response::default().encode_to_vec())
    .send();

  server.delete("/api/number/1").send();

  server
    .post("/api/gc")
    .assert_body(
      api::gc::Response {
        bytes: bar_deco.len().into_u64() + 3 + revision.encode_to_vec().len().into_u64(),
        directories: BTreeSet::from([bar_hash]).into(),
        files: BTreeSet::from([bar_hash, Hash::bytes(b"bar"), head.into()]).into(),
        packages: BTreeSet::from([bar]).into(),
        revisions: BTreeSet::from([head]).into(),
        signatures: SortedSet::default(),
      }
      .encode_to_vec(),
    )
    .send();

  server.assert_file(foo_hash);
  server.assert_file(root.into());
}

#[test]
fn get_directory_not_found() {
  let server = TestServer::new();

  let (deco, hash) = Directory::new().deco();
  server.write_file(&deco);

  server
    .get(format!("/directory/{hash}"))
    .assert_error(
      StatusCode::NOT_FOUND,
      ServerError::DirectoryNotFound { hash },
    )
    .send();
}

#[test]
fn get_directory_succeeds() {
  let server = TestServer::new();

  let directory = Directory::new();
  let (deco, hash) = directory.deco();
  server.write_file(&deco);

  server.post(format!("/api/directory/{hash}")).send();

  server
    .get(format!("/directory/{hash}"))
    .assert_page(DirectoryHtml { directory, hash })
    .send();
}

#[test]
fn get_key() {
  let server = TestServer::new();

  let foo = PackageBuilder::new().file("foo", b"foo").upload(&server);
  let root = server.write_revision(foo, None);

  let bar = PackageBuilder::new().file("bar", b"bar");
  let bar = Fingerprint(bar.root.upload(&server));
  server.post(format!("/api/package/{bar}")).send();

  let head = server.write_revision(bar, Some(root));

  server
    .post(format!("/api/revision/{head}"))
    .body(
      api::revision::post::Request {
        mode: api::revision::post::Mode::Update { number: 1 },
      }
      .encode_to_vec(),
    )
    .assert_body(api::revision::post::Response { number: 1 }.encode_to_vec())
    .send();

  let signature = server.sign(root);

  server.post(format!("/api/signature/{signature}")).send();

  let private_key = PrivateKey::generate();

  let signature = private_key.sign(head).encode_to_vec();

  server.write_file(&signature);

  server
    .post(format!("/api/signature/{}", Hash::bytes(&signature)))
    .send();

  let key = PrivateKey::zero().public_key();

  server
    .get(format!("/key/{key}"))
    .assert_page(KeyHtml {
      key,
      numbers: BTreeSet::new(),
      revisions: BTreeSet::from([root]),
    })
    .send();

  let key = private_key.public_key();

  server
    .get(format!("/key/{key}"))
    .assert_page(KeyHtml {
      key,
      numbers: BTreeSet::from([1]),
      revisions: BTreeSet::from([head]),
    })
    .send();
}

#[test]
fn get_key_not_found() {
  let key = PublicKey::EXAMPLE.parse::<PublicKey>().unwrap();

  TestServer::new()
    .get(format!("/key/{key}"))
    .assert_error(
      StatusCode::NOT_FOUND,
      ServerError::PublicKeyNotFound { key },
    )
    .send();
}

#[test]
fn get_package_by_number() {
  let server = TestServer::new();

  let fingerprint = PackageBuilder::new().upload(&server);

  server
    .get("/package/1")
    .assert_page(PackageHtml {
      fingerprint,
      identifier: PackageIdentifier::Number(1),
      number: Some(1),
      revision: Some(server.write_revision(fingerprint, None)),
      revisions: Some(1),
      ..default()
    })
    .send();
}

#[test]
fn get_package_by_number_not_found() {
  TestServer::new()
    .get("/package/99")
    .assert_error(
      StatusCode::NOT_FOUND,
      ServerError::PackageNumberNotFound { number: 99 },
    )
    .send();
}

#[test]
fn get_package_by_revision() {
  let server = TestServer::new();

  let foo = PackageBuilder::new().file("foo", b"foo");
  let foo_directory = foo.directory();
  let foo = foo.upload(&server);
  let root = server.write_revision(foo, None);

  let bar = PackageBuilder::new().file("bar", b"bar");
  let bar_directory = bar.directory();
  let bar = Fingerprint(bar.root.upload(&server));
  server.post(format!("/api/package/{bar}")).send();

  let head = server.write_revision(bar, Some(root));

  server
    .post(format!("/api/revision/{head}"))
    .body(
      api::revision::post::Request {
        mode: api::revision::post::Mode::Update { number: 1 },
      }
      .encode_to_vec(),
    )
    .assert_body(api::revision::post::Response { number: 1 }.encode_to_vec())
    .send();

  server
    .get(format!("/package/{root}"))
    .assert_page(PackageHtml {
      directory: foo_directory,
      fingerprint: foo,
      identifier: PackageIdentifier::RevisionHash(root),
      revision: Some(root),
      revisions: Some(1),
      totals: Totals {
        directories: 0,
        directory_size: 0,
        file_size: 3,
        files: 1,
      },
      ..default()
    })
    .send();

  server
    .get("/package/1")
    .assert_page(PackageHtml {
      directory: bar_directory,
      fingerprint: bar,
      identifier: PackageIdentifier::Number(1),
      number: Some(1),
      parents: vec![root],
      revision: Some(head),
      revisions: Some(2),
      totals: Totals {
        directories: 0,
        directory_size: 0,
        file_size: 3,
        files: 1,
      },
      ..default()
    })
    .send();
}

#[test]
fn get_package_by_revision_not_found() {
  let revision = RevisionHash::from(Hash::bytes(b"foo"));

  TestServer::new()
    .get(format!("/package/{revision}"))
    .assert_error(
      StatusCode::NOT_FOUND,
      ServerError::RevisionNotFound { revision },
    )
    .send();
}

#[test]
fn get_package_history() {
  let server = TestServer::new();

  let foo = PackageBuilder::new().file("foo", b"foo").upload(&server);
  let root = server.write_revision(foo, None);

  let bar = PackageBuilder::new().file("bar", b"bar");
  let bar = Fingerprint(bar.root.upload(&server));
  server.post(format!("/api/package/{bar}")).send();

  let head = server.write_revision(bar, Some(root));

  server
    .post(format!("/api/revision/{head}"))
    .body(
      api::revision::post::Request {
        mode: api::revision::post::Mode::Update { number: 1 },
      }
      .encode_to_vec(),
    )
    .assert_body(api::revision::post::Response { number: 1 }.encode_to_vec())
    .send();

  let signature = server.sign(head);

  server.post(format!("/api/signature/{signature}")).send();

  server
    .get("/package/1/history")
    .assert_page(HistoryHtml {
      fingerprint: bar,
      identifier: RevisionIdentifier::Number(1),
      metadata: None,
      revisions: vec![
        (head, BTreeSet::from([PrivateKey::zero().public_key()])),
        (root, BTreeSet::new()),
      ],
    })
    .send();

  server
    .get(format!("/package/{root}/history"))
    .assert_page(HistoryHtml {
      fingerprint: foo,
      identifier: RevisionIdentifier::RevisionHash(root),
      metadata: None,
      revisions: vec![(root, BTreeSet::new())],
    })
    .send();

  server
    .get(format!("/package/{foo}/history"))
    .status(StatusCode::BAD_REQUEST)
    .assert_body(format!(
      "Invalid URL: Cannot parse `package` with value `{foo}`: unrecognized revision identifier `{foo}`",
    ))
    .send();
}

#[test]
fn get_package_history_not_found() {
  let server = TestServer::new();

  server
    .get("/package/1/history")
    .assert_error(
      StatusCode::NOT_FOUND,
      ServerError::PackageNumberNotFound { number: 1 },
    )
    .send();

  let revision = RevisionHash::ZERO;

  server
    .get(format!("/package/{revision}/history"))
    .assert_error(
      StatusCode::NOT_FOUND,
      ServerError::RevisionNotFound { revision },
    )
    .send();
}

#[test]
fn get_package_navigation() {
  let server = TestServer::new();

  let foo = PackageBuilder::new().file("foo", b"foo");
  let foo_directory = foo.directory();
  let foo = foo.upload(&server);

  PackageBuilder::new().file("bar", b"bar").upload(&server);

  let baz = PackageBuilder::new().file("baz", b"baz");
  let baz_directory = baz.directory();
  let baz = baz.upload(&server);

  server.delete("/api/number/2").send();

  let totals = Totals {
    directories: 0,
    directory_size: 0,
    file_size: 3,
    files: 1,
  };

  server
    .get("/package/1")
    .assert_page(PackageHtml {
      directory: foo_directory,
      fingerprint: foo,
      identifier: PackageIdentifier::Number(1),
      next: Some(3),
      number: Some(1),
      revision: Some(server.write_revision(foo, None)),
      revisions: Some(1),
      totals,
      ..default()
    })
    .send();

  server
    .get(format!("/package/{baz}"))
    .assert_page(PackageHtml {
      directory: baz_directory,
      fingerprint: baz,
      identifier: PackageIdentifier::Fingerprint(baz),
      totals,
      ..default()
    })
    .send();
}

#[test]
fn get_package_not_found() {
  let server = TestServer::new();

  let fingerprint = Fingerprint(Hash::bytes(b"foo"));

  server
    .get(format!("/package/{fingerprint}"))
    .assert_error(
      StatusCode::NOT_FOUND,
      ServerError::PackageFingerprintNotFound { fingerprint },
    )
    .send();
}

#[test]
fn get_package_signatures() {
  let server = TestServer::new();

  let fingerprint = PackageBuilder::new().upload(&server);

  let revision = fingerprint.revision().hash();

  let signature = server.sign(revision);

  server.post(format!("/api/signature/{signature}")).send();

  server
    .get("/package/1")
    .assert_page(PackageHtml {
      fingerprint,
      identifier: PackageIdentifier::Number(1),
      number: Some(1),
      revision: Some(revision),
      revisions: Some(1),
      signers: BTreeSet::from([PrivateKey::zero().public_key()]),
      ..default()
    })
    .send();

  server
    .get(format!("/package/{fingerprint}"))
    .assert_page(PackageHtml {
      fingerprint,
      identifier: PackageIdentifier::Fingerprint(fingerprint),
      ..default()
    })
    .send();
}

#[test]
fn get_package_with_metadata() {
  let server = TestServer::new();

  let readme = b"foo";
  server.write_file(readme);

  let colophon = b"bar";
  server.write_file(colophon);

  let license = b"baz";
  server.write_file(license);

  let metadata = Metadata {
    artwork: None,
    creator: None,
    description: None,
    homepage: None,
    language: None,
    media: None,
    package: Some(PackageMetadata {
      colophon: Some(Text::new("COLOPHON.md".parse().unwrap()).unwrap()),
      creator: None,
      description: None,
      homepage: None,
      sources: None,
      time: None,
      title: None,
    }),
    publisher: None,
    readme: Some(Text::new("README.md".parse().unwrap()).unwrap()),
    rights: Some(Rights {
      basis: None,
      license: None,
      links: None,
      notices: None,
      status: rights::Status::Licensed,
      texts: Some(
        vec![Text::new("LICENSE.txt".parse().unwrap()).unwrap()]
          .try_into()
          .unwrap(),
      ),
    }),
    thumbnails: None,
    time: None,
    title: Some("foo".parse().unwrap()),
  };
  let metadata_deco = metadata.encode_to_vec();
  server.write_file(&metadata_deco);

  let mut directory = Directory::new();
  directory
    .insert_file("COLOPHON.md", colophon)
    .insert_file("LICENSE.txt", license)
    .insert_file("README.md", readme)
    .insert_file(Metadata::DECO_FILENAME, &metadata_deco);
  let (deco, hash) = directory.deco();
  let fingerprint = Fingerprint(hash);
  server.write_file(&deco);

  server.post(format!("/api/directory/{hash}")).send();
  server.publish(fingerprint, 1);

  server
    .get(format!("/package/{fingerprint}"))
    .assert_page(PackageHtml {
      directory,
      fingerprint,
      identifier: PackageIdentifier::Fingerprint(fingerprint),
      metadata: Some(metadata),
      totals: Totals {
        directories: 0,
        directory_size: 0,
        file_size: metadata_deco.len().into_u64() + 9,
        files: 4,
      },
      ..default()
    })
    .send();
}

#[test]
fn get_package_without_metadata() {
  let server = TestServer::new();

  let directory = Directory::new();
  let (deco, hash) = directory.deco();
  let fingerprint = Fingerprint(hash);
  server.write_file(&deco);

  server.post(format!("/api/directory/{hash}")).send();
  server.publish(fingerprint, 1);

  server
    .get(format!("/package/{fingerprint}"))
    .assert_page(PackageHtml {
      directory,
      fingerprint,
      identifier: PackageIdentifier::Fingerprint(fingerprint),
      ..default()
    })
    .send();
}

#[test]
fn hash_redirects_to_directory() {
  let server = TestServer::new();

  let hash = Hash::from(PackageBuilder::new().upload(&server));

  server
    .get(format!("/{hash}"))
    .status(StatusCode::TEMPORARY_REDIRECT)
    .assert_header(header::LOCATION, format!("/directory/{hash}"))
    .send();
}

#[test]
fn hash_redirects_to_file() {
  TestServer::new()
    .get(format!("/{}", Hash::EXAMPLE))
    .status(StatusCode::TEMPORARY_REDIRECT)
    .assert_header(header::LOCATION, format!("/file/{}", Hash::EXAMPLE))
    .send();
}

#[test]
fn home() {
  let server = TestServer::new();

  let metadata = Metadata {
    artwork: Some(Image::test("foo.png")),
    media: Some(Media::Audio { items: Vec::new() }),
    ..default()
  };

  let totals = Totals {
    directories: 0,
    directory_size: 0,
    file_size: metadata.encode_to_vec().len().into_u64() + 3,
    files: 2,
  };

  let fingerprint = PackageBuilder::new()
    .metadata(&metadata)
    .file("foo.png", b"bar")
    .upload(&server);

  server
    .get("/")
    .assert_page(HomeHtml {
      packages: vec![PackageSummary {
        fingerprint,
        metadata: Some(metadata),
        number: 1,
        totals,
      }],
    })
    .send();
}

#[test]
fn home_empty() {
  TestServer::new()
    .get("/")
    .assert_page(HomeHtml {
      packages: Vec::new(),
    })
    .send();
}

#[test]
fn host_allowed() {
  #[track_caller]
  fn case(host: &'static str) {
    TestServer::builder()
      .domain("foo")
      .build()
      .get("/api/foo")
      .host(Some(host))
      .status(StatusCode::NOT_FOUND)
      .assert_body("API endpoint not found")
      .send();
  }

  case("localhost");
  case("LOCALHOST");
  case("foo");
  case("1.2.3.4:8000");
  case("[1::2]");
}

#[test]
fn host_missing() {
  TestServer::new()
    .get("/api/foo")
    .host(None)
    .status(StatusCode::BAD_REQUEST)
    .assert_body("missing host header")
    .send();
}

#[test]
fn host_not_allowed() {
  #[track_caller]
  fn case(path: &str, host: Option<&'static str>) {
    TestServer::new()
      .get(path)
      .host(host)
      .status(StatusCode::MISDIRECTED_REQUEST)
      .assert_body("host `foo` not allowed, use `--domain foo` to allow it")
      .send();
  }

  case("/api/foo", Some("foo:8000"));
  case("http://foo/api/foo", None);
  case("http://foo/api/foo", Some("localhost"));
}

#[test]
fn if_none_match() {
  let server = TestServer::new();

  server.write_file(b"foo");

  let hash = Hash::bytes(b"foo");

  server
    .get(format!("/file/{hash}"))
    .header(header::IF_NONE_MATCH, format!("\"{hash}\""))
    .status(StatusCode::NOT_MODIFIED)
    .assert_header(header::CACHE_CONTROL, "public, max-age=31536000, immutable")
    .assert_header(header::ETAG, format!("\"{hash}\""))
    .assert_header_absent(header::CONTENT_LENGTH)
    .assert_header_absent(header::CONTENT_TYPE)
    .assert_body("")
    .send();

  server
    .get(format!("/file/{hash}"))
    .header(header::IF_NONE_MATCH, format!("\"{hash}\""))
    .range("bytes=0-0")
    .status(StatusCode::NOT_MODIFIED)
    .assert_header_absent(header::CONTENT_RANGE)
    .assert_body("")
    .send();

  server
    .get(format!("/file/{hash}"))
    .header(header::IF_NONE_MATCH, "\"bar\"")
    .assert_header(header::ETAG, format!("\"{hash}\""))
    .assert_body("foo")
    .send();
}

#[test]
fn install_script() {
  TestServer::new()
    .get("/install.sh")
    .assert_static("install.sh")
    .send();
}

#[test]
fn invite_not_found() {
  TestServer::builder()
    .url("https://foo".parse().unwrap())
    .build()
    .get(format!("/register/{}", Invite::EXAMPLE))
    .assert_error(StatusCode::NOT_FOUND, ServerError::InviteNotFound)
    .send();
}

#[test]
fn invite_redirects_to_register() {
  TestServer::new()
    .get(format!("/{}", Invite::EXAMPLE))
    .status(StatusCode::PERMANENT_REDIRECT)
    .assert_header(header::LOCATION, format!("/register/{}", Invite::EXAMPLE))
    .send();
}

#[test]
fn invite_rejects_logged_in_user() {
  let server = TestServer::builder()
    .url("https://foo".parse().unwrap())
    .build();

  let session = server.register(&passkey::Authenticator::new(b"bar"), "baz");

  let cookie = format!("{}={session}", Session::COOKIE);

  let invite = server
    .server
    .create_invite(&"qux".parse().unwrap())
    .unwrap();

  server
    .get(format!("/register/{invite}"))
    .header(header::COOKIE, &cookie)
    .assert_error(StatusCode::FORBIDDEN, ServerError::LoggedIn)
    .send();

  server
    .post(format!("/register/{invite}"))
    .header(header::COOKIE, &cookie)
    .assert_error(StatusCode::FORBIDDEN, ServerError::LoggedIn)
    .send();

  assert!(server.server.has_invite(invite).unwrap());
}

#[test]
fn license_not_found() {
  let server = TestServer::new();

  let fingerprint = PackageBuilder::new()
    .metadata(&Metadata::default())
    .upload(&server);

  server
    .get(format!("/license/{fingerprint}/1"))
    .status(StatusCode::NOT_FOUND)
    .assert_body(format!("package {fingerprint} license text 1 not found"))
    .send();
}

#[test]
fn license_response() {
  let server = TestServer::new();

  let fingerprint = PackageBuilder::new()
    .file("foo.txt", b"bar")
    .metadata(&Metadata {
      rights: Some(Rights {
        basis: None,
        license: None,
        links: None,
        notices: None,
        status: rights::Status::Licensed,
        texts: Some(
          vec![Text::new("foo.txt".parse().unwrap()).unwrap()]
            .try_into()
            .unwrap(),
        ),
      }),
      ..default()
    })
    .upload(&server);

  server
    .get(format!("/license/{fingerprint}/1"))
    .assert_header(
      header::CONTENT_DISPOSITION,
      "inline; filename*=UTF-8''LICENSE.txt",
    )
    .assert_header(header::CONTENT_TYPE, "text/plain;charset=utf-8")
    .assert_body("bar")
    .send();
}

#[test]
fn logged_out() {
  let server = TestServer::new();

  server.register(&passkey::Authenticator::new(b"foo"), "bar");

  server
    .get("/files")
    .assert_response(FilesHtml { files: Vec::new() }.page(PageContext {
      base: None,
      copyright: false,
      username: None,
      users: true,
    }))
    .send();
}

#[test]
fn login() {
  let url = "https://foo".parse::<Url>().unwrap();

  let server = TestServer::builder()
    .read_config(ReadConfig::Private {
      domain: "filepack.example".parse().unwrap(),
      key: PrivateKey::generate().public_key(),
    })
    .url(url.clone())
    .build();

  let authenticator = passkey::Authenticator::new(b"bar");

  server.register(&authenticator, "baz");

  server
    .get("/login")
    .assert_response(LoginHtml.page(PageContext {
      base: Some(url.clone()),
      copyright: false,
      username: None,
      users: true,
    }))
    .send();

  server
    .post("/challenge")
    .assert_header(header::CONTENT_TYPE, "application/json")
    .ignore_body()
    .send();

  let assertion = authenticator.login(&server.server.challenge(), &url);

  server
    .post("/login")
    .form(&[("credential", assertion.as_str())])
    .status(StatusCode::SEE_OTHER)
    .assert_header(header::LOCATION, "/")
    .send();

  server
    .post("/login")
    .form(&[("credential", assertion.as_str())])
    .assert_error(StatusCode::BAD_REQUEST, ServerError::ChallengeExpired)
    .send();
}

#[test]
fn login_rejects_invalid_signature() {
  let url = "https://foo".parse::<Url>().unwrap();

  let server = TestServer::builder().url(url.clone()).build();

  server.register(&passkey::Authenticator::new(b"bar"), "baz");

  let assertion =
    passkey::Authenticator::new(b"bar").login(&server.server.create_challenge(), &url);

  server
    .post("/login")
    .form(&[("credential", assertion.as_str())])
    .assert_error(
      StatusCode::BAD_REQUEST,
      ServerError::PasskeyInvalid {
        source: PasskeyError::SignatureInvalid,
      },
    )
    .send();
}

#[test]
fn login_rejects_unknown_passkey() {
  let url = "https://foo".parse::<Url>().unwrap();

  let assertion = passkey::Authenticator::new(b"bar").login(&passkey::Challenge::generate(), &url);

  TestServer::builder()
    .url(url)
    .build()
    .post("/login")
    .form(&[("credential", assertion.as_str())])
    .assert_error(StatusCode::NOT_FOUND, ServerError::PasskeyNotFound)
    .send();
}

#[test]
fn login_requires_https() {
  let server = TestServer::new();

  server
    .get("/login")
    .assert_error(StatusCode::BAD_REQUEST, ServerError::Insecure)
    .send();

  server
    .post("/login")
    .assert_error(StatusCode::BAD_REQUEST, ServerError::Insecure)
    .send();
}

#[test]
fn logout() {
  let server = TestServer::builder()
    .read_config(ReadConfig::Private {
      domain: "filepack.example".parse().unwrap(),
      key: PrivateKey::generate().public_key(),
    })
    .build();

  let session = server.register(&passkey::Authenticator::new(b"foo"), "bar");

  for _ in 0..2 {
    server
      .post("/logout")
      .header(header::COOKIE, format!("{}={session}", Session::COOKIE))
      .status(StatusCode::SEE_OTHER)
      .assert_header(header::LOCATION, "/login")
      .assert_header(header::SET_COOKIE, Session::expire())
      .send();

    assert!(server.server.session(session).unwrap().is_none());
  }
}

#[test]
fn logout_redirects_to_home_on_public_server() {
  TestServer::new()
    .post("/logout")
    .status(StatusCode::SEE_OTHER)
    .assert_header(header::LOCATION, "/")
    .send();
}

#[test]
fn malformed_fingerprint_returns_error() {
  TestServer::new()
    .get("/package1INVALID")
    .assert_error(
      StatusCode::BAD_REQUEST,
      ServerError::FingerprintParse {
        source: HexError::Digit {
          digit: 'I',
          tag: Tag::Package,
        },
      },
    )
    .send();
}

#[test]
fn malformed_hash_returns_error() {
  TestServer::new()
    .get("/hash1INVALID")
    .assert_error(
      StatusCode::BAD_REQUEST,
      ServerError::HashParse {
        source: HexError::Digit {
          digit: 'I',
          tag: Tag::Hash,
        },
      },
    )
    .send();
}

#[test]
fn malformed_invite_returns_error() {
  TestServer::new()
    .get("/invite1INVALID")
    .assert_error(
      StatusCode::BAD_REQUEST,
      ServerError::InviteParse {
        source: HexError::Digit {
          digit: 'I',
          tag: Tag::Invite,
        },
      },
    )
    .send();
}

#[test]
fn malformed_number_returns_error() {
  TestServer::new()
    .get("/01")
    .assert_error(
      StatusCode::BAD_REQUEST,
      ServerError::NumberParse {
        source: NumberError::Invalid {
          number: "01".into(),
        },
      },
    )
    .send();
}

#[test]
fn malformed_package_identifier_returns_error() {
  TestServer::new()
    .get("/package/foo")
    .status(StatusCode::BAD_REQUEST)
    .assert_body(
      "Invalid URL: Cannot parse `package` with value `foo`: unrecognized package identifier `foo`",
    )
    .send();
}

#[test]
fn malformed_public_key_returns_error() {
  TestServer::new()
    .get("/public1INVALID")
    .assert_error(
      StatusCode::BAD_REQUEST,
      ServerError::PublicKeyParse {
        source: HexError::Digit {
          digit: 'I',
          tag: Tag::Public,
        },
      },
    )
    .send();
}

#[test]
fn malformed_signature_returns_error() {
  TestServer::new()
    .get("/signature1INVALID")
    .assert_error(
      StatusCode::BAD_REQUEST,
      ServerError::SignatureParse {
        source: HexError::Digit {
          digit: 'I',
          tag: Tag::Signature,
        },
      },
    )
    .send();
}

#[test]
fn media_audio_item_file_missing() {
  let server = TestServer::new();

  let metadata = Metadata {
    media: Some(Media::Audio {
      items: tracks(&["foo.flac"]),
    }),
    ..default()
  };

  let fingerprint = PackageBuilder::new()
    .metadata(&metadata)
    .file("foo.flac", b"foo")
    .upload(&server);

  let metadata_deco = metadata.encode_to_vec();

  let (deco, _hash) = Directory::new()
    .insert_file(Metadata::DECO_FILENAME, &metadata_deco)
    .deco();

  let hash = Hash::from(fingerprint);
  fs::write(server.data_dir.join("files").join(hash.to_string()), &deco).unwrap();

  server
    .get(format!("/media/audio/{fingerprint}/item/1"))
    .status(StatusCode::INTERNAL_SERVER_ERROR)
    .assert_body(format!(
      "file `foo.flac` missing from package {fingerprint}"
    ))
    .send();
}

#[test]
fn media_audio_item_out_of_range() {
  let server = TestServer::new();

  let fingerprint = PackageBuilder::new()
    .metadata(&Metadata {
      media: Some(Media::Audio {
        items: tracks(&["foo.flac", "bar.flac"]),
      }),
      ..default()
    })
    .file("foo.flac", b"foo")
    .file("bar.flac", b"bar")
    .upload(&server);

  server
    .get(format!("/media/audio/{fingerprint}/item/3"))
    .status(StatusCode::NOT_FOUND)
    .assert_body(format!(
      "track 3 does not exist, package {fingerprint} has 2 tracks"
    ))
    .send();

  server
    .get(format!("/media/audio/{fingerprint}/item/0"))
    .status(StatusCode::BAD_REQUEST)
    .assert_body(
      "Invalid URL: Cannot parse `item` with value `0`: number would be zero for non-zero type",
    )
    .send();
}

#[test]
fn media_audio_item_package_not_found() {
  let server = TestServer::new();

  let fingerprint = Fingerprint(Hash::bytes(b"foo"));

  server
    .get(format!("/media/audio/{fingerprint}/item/1"))
    .status(StatusCode::NOT_FOUND)
    .assert_body(format!("package {fingerprint} not found"))
    .send();
}

#[test]
fn media_audio_item_package_without_media() {
  let server = TestServer::new();

  let fingerprint = PackageBuilder::new()
    .metadata(&Metadata {
      title: Some("foo".parse().unwrap()),
      ..default()
    })
    .upload(&server);

  server
    .get(format!("/media/audio/{fingerprint}/item/1"))
    .status(StatusCode::NOT_FOUND)
    .assert_body(format!(
      "package {fingerprint} does not have media metadata"
    ))
    .send();
}

#[test]
fn media_audio_item_package_without_metadata() {
  let server = TestServer::new();

  let (deco, hash) = Directory::new().deco();
  let fingerprint = Fingerprint(hash);
  server.write_file(&deco);

  server.post(format!("/api/directory/{hash}")).send();
  server.publish(fingerprint, 1);

  server
    .get(format!("/media/audio/{fingerprint}/item/1"))
    .status(StatusCode::NOT_FOUND)
    .assert_body(format!("package {fingerprint} does not have metadata"))
    .send();
}

#[test]
fn media_audio_item_ranges() {
  #[track_caller]
  fn case(
    server: &TestServer,
    fingerprint: Fingerprint,
    range: &'static str,
    status: StatusCode,
    content_range: &str,
    body: &[u8],
  ) {
    let request = server
      .get(format!("/media/audio/{fingerprint}/item/1"))
      .range(range)
      .status(status)
      .assert_header(header::ACCEPT_RANGES, "bytes")
      .assert_header(header::CONTENT_RANGE, content_range)
      .assert_header(header::CONTENT_LENGTH, body.len().to_string())
      .assert_body(body);

    if status == StatusCode::RANGE_NOT_SATISFIABLE {
      request.assert_header_absent(header::CACHE_CONTROL).send();
    } else {
      request
        .assert_header(header::CACHE_CONTROL, "public, max-age=31536000, immutable")
        .send();
    }
  }

  let server = TestServer::new();

  let audio: &[u8] = b"foobarbaz";

  let fingerprint = PackageBuilder::new()
    .metadata(&Metadata {
      media: Some(Media::Audio {
        items: tracks(&["foo.flac"]),
      }),
      ..default()
    })
    .file("foo.flac", audio)
    .upload(&server);

  case(
    &server,
    fingerprint,
    "bytes=2-5",
    StatusCode::PARTIAL_CONTENT,
    "bytes 2-5/9",
    b"obar",
  );

  case(
    &server,
    fingerprint,
    "bytes=3-",
    StatusCode::PARTIAL_CONTENT,
    "bytes 3-8/9",
    b"barbaz",
  );

  case(
    &server,
    fingerprint,
    "bytes=-3",
    StatusCode::PARTIAL_CONTENT,
    "bytes 6-8/9",
    b"baz",
  );

  case(
    &server,
    fingerprint,
    "bytes=100-200",
    StatusCode::RANGE_NOT_SATISFIABLE,
    "bytes */9",
    b"",
  );
}

#[test]
fn media_audio_item_response() {
  let server = TestServer::new();

  let foo: &[u8] = b"foo";
  let bar: &[u8] = b"barbar";
  let baz: &[u8] = b"baz";

  let fingerprint = PackageBuilder::new()
    .metadata(&Metadata {
      media: Some(Media::Audio {
        items: tracks(&["foo.flac", "bar.mp3", "baz.m4a"]),
      }),
      ..default()
    })
    .file("foo.flac", foo)
    .file("bar.mp3", bar)
    .file("baz.m4a", baz)
    .upload(&server);

  server
    .get(format!("/media/audio/{fingerprint}/item/1"))
    .assert_header(header::ACCEPT_RANGES, "bytes")
    .assert_header(header::CACHE_CONTROL, "public, max-age=31536000, immutable")
    .assert_header(header::CONTENT_LENGTH, "3")
    .assert_header(header::CONTENT_TYPE, "audio/flac")
    .assert_header(header::ETAG, format!("\"{}\"", Hash::bytes(foo)))
    .assert_body(foo)
    .send();

  server
    .get(format!("/media/audio/{fingerprint}/item/2"))
    .assert_header(header::CONTENT_LENGTH, "6")
    .assert_header(header::CONTENT_TYPE, "audio/mpeg")
    .assert_header(header::ETAG, format!("\"{}\"", Hash::bytes(bar)))
    .assert_body(bar)
    .send();

  server
    .get(format!("/media/audio/{fingerprint}/item/3"))
    .assert_header(header::CONTENT_LENGTH, "3")
    .assert_header(header::CONTENT_TYPE, "audio/mp4")
    .assert_header(header::ETAG, format!("\"{}\"", Hash::bytes(baz)))
    .assert_body(baz)
    .send();
}

#[test]
fn media_document_item_response() {
  let server = TestServer::new();

  let fingerprint = PackageBuilder::new()
    .metadata(&Metadata {
      media: Some(Media::Document {
        items: vec![Item::test("foo.pdf")],
      }),
      ..default()
    })
    .file("foo.pdf", b"bar")
    .upload(&server);

  server
    .get(format!("/media/document/{fingerprint}/item/1"))
    .assert_header(
      header::CONTENT_DISPOSITION,
      "attachment; filename*=UTF-8''foo.pdf",
    )
    .assert_header(
      header::CONTENT_SECURITY_POLICY,
      "sandbox, frame-ancestors 'self'",
    )
    .assert_header(header::CONTENT_TYPE, "application/octet-stream")
    .assert_header(header::ETAG, format!("\"{}\"", Hash::bytes(b"bar")))
    .assert_body("bar")
    .send();
}

#[test]
fn media_image_item_out_of_range() {
  let server = TestServer::new();

  let foo: &[u8] = b"foo";

  let fingerprint = PackageBuilder::new()
    .metadata(&Metadata {
      media: Some(Media::Image {
        items: vec![Item::test("foo.png")],
      }),
      ..default()
    })
    .file("foo.png", foo)
    .upload(&server);

  server
    .get(format!("/media/image/{fingerprint}/item/2"))
    .status(StatusCode::NOT_FOUND)
    .assert_body(format!(
      "image 2 does not exist, package {fingerprint} has 1 image"
    ))
    .send();
}

#[test]
fn media_image_item_response() {
  let server = TestServer::new();

  let foo: &[u8] = b"foo";
  let bar: &[u8] = b"barbar";

  let fingerprint = PackageBuilder::new()
    .metadata(&Metadata {
      media: Some(Media::Image {
        items: vec![Item::test("foo.png"), Item::test("bar.jpg")],
      }),
      ..default()
    })
    .file("foo.png", foo)
    .file("bar.jpg", bar)
    .upload(&server);

  server
    .get(format!("/media/image/{fingerprint}/item/1"))
    .assert_header(header::ACCEPT_RANGES, "bytes")
    .assert_header(header::CACHE_CONTROL, "public, max-age=31536000, immutable")
    .assert_header(header::CONTENT_LENGTH, "3")
    .assert_header(
      header::CONTENT_SECURITY_POLICY,
      "sandbox, frame-ancestors 'self'",
    )
    .assert_header(header::CONTENT_TYPE, "image/png")
    .assert_header(header::ETAG, format!("\"{}\"", Hash::bytes(foo)))
    .assert_body(foo)
    .send();

  server
    .get(format!("/media/image/{fingerprint}/item/2"))
    .assert_header(header::CONTENT_LENGTH, "6")
    .assert_header(header::CONTENT_TYPE, "image/jpeg")
    .assert_header(header::ETAG, format!("\"{}\"", Hash::bytes(bar)))
    .assert_body(bar)
    .send();
}

#[test]
fn media_image_item_thumbnail_response() {
  let server = TestServer::new();

  let foo: &[u8] = b"foo";
  let bar: &[u8] = b"barbar";
  let thumbnail: &[u8] = b"bazbazbaz";

  let fingerprint = PackageBuilder::new()
    .metadata(&Metadata {
      media: Some(Media::Image {
        items: vec![Item::test("foo.png"), Item::test("bar.jpg")],
      }),
      thumbnails: Some(
        [(
          "foo.png".parse().unwrap(),
          Image::test("thumbnails/foo.jpg"),
        )]
        .into(),
      ),
      ..default()
    })
    .file("foo.png", foo)
    .file("bar.jpg", bar)
    .file("thumbnails/foo.jpg", thumbnail)
    .upload(&server);

  server
    .get(format!("/media/image/{fingerprint}/item/1/thumbnail"))
    .assert_header(header::CACHE_CONTROL, "public, max-age=31536000, immutable")
    .assert_header(
      header::CONTENT_DISPOSITION,
      "inline; filename*=UTF-8''thumbnail.jpg",
    )
    .assert_header(header::CONTENT_LENGTH, "9")
    .assert_header(header::CONTENT_TYPE, "image/jpeg")
    .assert_header(header::ETAG, format!("\"{}\"", Hash::bytes(thumbnail)))
    .assert_body(thumbnail)
    .send();

  server
    .get(format!("/media/image/{fingerprint}/item/2/thumbnail"))
    .assert_header(
      header::CONTENT_DISPOSITION,
      "inline; filename*=UTF-8''thumbnail.jpg",
    )
    .assert_header(header::CONTENT_LENGTH, "6")
    .assert_header(header::CONTENT_TYPE, "image/jpeg")
    .assert_header(header::ETAG, format!("\"{}\"", Hash::bytes(bar)))
    .assert_body(bar)
    .send();

  server
    .get(format!("/media/image/{fingerprint}/item/3/thumbnail"))
    .status(StatusCode::NOT_FOUND)
    .assert_body(format!(
      "image 3 does not exist, package {fingerprint} has 2 images"
    ))
    .send();
}

#[test]
fn media_item_filename() {
  let server = TestServer::new();

  let mut unknown = Item::<Image>::test("bob.png");
  unknown.content.format = Decoded::Unknown(vec![99]);

  let fingerprint = PackageBuilder::new()
    .metadata(&Metadata {
      media: Some(Media::Image {
        items: vec![Item::test("foo/bar baz.png"), unknown],
      }),
      ..default()
    })
    .file("foo/bar baz.png", b"qux")
    .file("bob.png", b"bob")
    .upload(&server);

  server
    .get(format!("/media/image/{fingerprint}/item/1"))
    .assert_header(
      header::CONTENT_DISPOSITION,
      "inline; filename*=UTF-8''bar%20baz.png",
    )
    .assert_body("qux")
    .send();

  server
    .get(format!("/media/image/{fingerprint}/item/2"))
    .assert_header(header::CONTENT_DISPOSITION, "attachment")
    .assert_body("bob")
    .send();
}

#[test]
fn media_text_item_response() {
  let server = TestServer::new();

  let fingerprint = PackageBuilder::new()
    .metadata(&Metadata {
      media: Some(Media::Text {
        items: vec![Item::test("foo.md")],
      }),
      ..default()
    })
    .file("foo.md", b"bar")
    .upload(&server);

  server
    .get(format!("/media/text/{fingerprint}/item/1"))
    .assert_header(
      header::CONTENT_DISPOSITION,
      "inline; filename*=UTF-8''foo.md",
    )
    .assert_header(header::CONTENT_TYPE, "text/plain;charset=utf-8")
    .assert_header(header::ETAG, format!("\"{}\"", Hash::bytes(b"bar")))
    .assert_body("bar")
    .send();
}

#[test]
fn media_type_mismatch() {
  #[track_caller]
  fn case(server: &TestServer, path: String, body: String) {
    server
      .get(path)
      .status(StatusCode::NOT_FOUND)
      .assert_body(body)
      .send();
  }

  let server = TestServer::new();

  let foo: &[u8] = b"foo";

  let audio = PackageBuilder::new()
    .metadata(&Metadata {
      media: Some(Media::Audio {
        items: tracks(&["foo.flac"]),
      }),
      ..default()
    })
    .file("foo.flac", foo)
    .upload(&server);

  let image = PackageBuilder::new()
    .metadata(&Metadata {
      media: Some(Media::Image {
        items: vec![Item::test("foo.png")],
      }),
      ..default()
    })
    .file("foo.png", foo)
    .upload(&server);

  case(
    &server,
    format!("/media/image/{audio}/item/1"),
    format!("expected media type image but package {audio} is audio"),
  );

  case(
    &server,
    format!("/media/image/{audio}/item/1/thumbnail"),
    format!("expected media type image but package {audio} is audio"),
  );

  case(
    &server,
    format!("/media/audio/{image}/item/1"),
    format!("expected media type audio but package {image} is image"),
  );
}

#[test]
fn media_video_item_out_of_range() {
  let server = TestServer::new();

  let fingerprint = PackageBuilder::new()
    .metadata(&Metadata {
      media: Some(Media::Video {
        items: vec![Item::test("foo.mp4")],
      }),
      ..default()
    })
    .file("foo.mp4", b"foo")
    .upload(&server);

  server
    .get(format!("/media/video/{fingerprint}/item/2"))
    .status(StatusCode::NOT_FOUND)
    .assert_body(format!(
      "video 2 does not exist, package {fingerprint} has 1 video"
    ))
    .send();
}

#[test]
fn media_video_item_placeholder_response() {
  let server = TestServer::new();

  let mut video = Item::<Video>::test("foo.mp4");
  video.content.placeholder = Some(Image::test("bar.png"));

  let fingerprint = PackageBuilder::new()
    .metadata(&Metadata {
      media: Some(Media::Video {
        items: vec![video, Item::test("baz.mp4")],
      }),
      ..default()
    })
    .file("foo.mp4", b"foo")
    .file("bar.png", b"bar")
    .file("baz.mp4", b"baz")
    .upload(&server);

  server
    .get(format!("/media/video/{fingerprint}/item/1/placeholder"))
    .assert_header(header::ACCEPT_RANGES, "bytes")
    .assert_header(header::CACHE_CONTROL, "public, max-age=31536000, immutable")
    .assert_header(
      header::CONTENT_DISPOSITION,
      "inline; filename*=UTF-8''placeholder.png",
    )
    .assert_header(header::CONTENT_LENGTH, "3")
    .assert_header(header::CONTENT_TYPE, "image/png")
    .assert_header(header::ETAG, format!("\"{}\"", Hash::bytes(b"bar")))
    .assert_body(b"bar")
    .send();

  server
    .get(format!("/media/video/{fingerprint}/item/2/placeholder"))
    .status(StatusCode::NOT_FOUND)
    .assert_body(format!(
      "video 2 in package {fingerprint} does not have a placeholder image"
    ))
    .send();

  server
    .get(format!("/media/video/{fingerprint}/item/3/placeholder"))
    .status(StatusCode::NOT_FOUND)
    .assert_body(format!(
      "video 3 does not exist, package {fingerprint} has 2 videos"
    ))
    .send();
}

#[test]
fn media_video_item_placeholder_thumbnail_response() {
  let server = TestServer::new();

  let mut foo = Item::<Video>::test("foo.mp4");
  foo.content.placeholder = Some(Image::test("bar.png"));

  let mut baz = Item::<Video>::test("baz.mp4");
  baz.content.placeholder = Some(Image::test("qux.png"));

  let thumbnail: &[u8] = b"thumbnail";

  let fingerprint = PackageBuilder::new()
    .metadata(&Metadata {
      media: Some(Media::Video {
        items: vec![foo, baz, Item::test("quux.mp4")],
      }),
      thumbnails: Some(
        [(
          "bar.png".parse().unwrap(),
          Image::test("thumbnails/bar.jpg"),
        )]
        .into(),
      ),
      ..default()
    })
    .file("foo.mp4", b"foo")
    .file("bar.png", b"bar")
    .file("thumbnails/bar.jpg", thumbnail)
    .file("baz.mp4", b"baz")
    .file("qux.png", b"qux")
    .file("quux.mp4", b"quux")
    .upload(&server);

  server
    .get(format!(
      "/media/video/{fingerprint}/item/1/placeholder/thumbnail"
    ))
    .assert_header(header::CACHE_CONTROL, "public, max-age=31536000, immutable")
    .assert_header(
      header::CONTENT_DISPOSITION,
      "inline; filename*=UTF-8''thumbnail.jpg",
    )
    .assert_header(header::CONTENT_LENGTH, "9")
    .assert_header(header::CONTENT_TYPE, "image/jpeg")
    .assert_header(header::ETAG, format!("\"{}\"", Hash::bytes(thumbnail)))
    .assert_body(thumbnail)
    .send();

  server
    .get(format!(
      "/media/video/{fingerprint}/item/2/placeholder/thumbnail"
    ))
    .assert_header(
      header::CONTENT_DISPOSITION,
      "inline; filename*=UTF-8''thumbnail.png",
    )
    .assert_header(header::CONTENT_LENGTH, "3")
    .assert_header(header::CONTENT_TYPE, "image/png")
    .assert_header(header::ETAG, format!("\"{}\"", Hash::bytes(b"qux")))
    .assert_body(b"qux")
    .send();

  server
    .get(format!(
      "/media/video/{fingerprint}/item/3/placeholder/thumbnail"
    ))
    .status(StatusCode::NOT_FOUND)
    .assert_body(format!(
      "video 3 in package {fingerprint} does not have a placeholder image"
    ))
    .send();

  server
    .get(format!(
      "/media/video/{fingerprint}/item/4/placeholder/thumbnail"
    ))
    .status(StatusCode::NOT_FOUND)
    .assert_body(format!(
      "video 4 does not exist, package {fingerprint} has 3 videos"
    ))
    .send();
}

#[test]
fn media_video_item_response() {
  let server = TestServer::new();

  let fingerprint = PackageBuilder::new()
    .metadata(&Metadata {
      media: Some(Media::Video {
        items: vec![Item::test("foo.mp4"), Item::test("bar.mp4")],
      }),
      ..default()
    })
    .file("foo.mp4", b"foo")
    .file("bar.mp4", b"bar")
    .upload(&server);

  server
    .get(format!("/media/video/{fingerprint}/item/1"))
    .assert_header(header::ACCEPT_RANGES, "bytes")
    .assert_header(header::CACHE_CONTROL, "public, max-age=31536000, immutable")
    .assert_header(header::CONTENT_LENGTH, "3")
    .assert_header(header::CONTENT_TYPE, "video/mp4")
    .assert_header(header::ETAG, format!("\"{}\"", Hash::bytes(b"foo")))
    .assert_body(b"foo")
    .send();

  server
    .get(format!("/media/video/{fingerprint}/item/2"))
    .assert_header(header::CONTENT_LENGTH, "3")
    .assert_header(header::CONTENT_TYPE, "video/mp4")
    .assert_header(header::ETAG, format!("\"{}\"", Hash::bytes(b"bar")))
    .assert_body(b"bar")
    .send();
}

#[test]
fn media_webm_item_response() {
  let server = TestServer::new();

  let fingerprint = PackageBuilder::new()
    .metadata(&Metadata {
      media: Some(Media::Video {
        items: vec![Item::test("foo.webm")],
      }),
      ..default()
    })
    .file("foo.webm", b"foo")
    .upload(&server);

  server
    .get(format!("/media/video/{fingerprint}/item/1"))
    .assert_header(header::CONTENT_TYPE, "video/webm")
    .assert_body(b"foo")
    .send();
}

#[test]
fn missing_rejects_unsorted_hashes() {
  let mut hashes = BTreeSet::from([Hash::bytes(b"foo"), Hash::bytes(b"bar")])
    .into_iter()
    .collect::<Vec<_>>();

  hashes.reverse();

  let mut encoder = Encoder::new();
  let mut map = encoder.map::<u64>();
  map.item(1, hashes);
  map.finish();

  TestServer::new()
    .post("/api/missing")
    .body(encoder.finish())
    .status(StatusCode::BAD_REQUEST)
    .assert_body("failed to decode request body")
    .send();
}

#[test]
fn missing_returns_missing_hashes() {
  let server = TestServer::new();

  let present = Hash::bytes(b"bar");
  let absent = Hash::bytes(b"baz");

  server.write_file(b"bar");

  server
    .post("/api/missing")
    .body(
      api::missing::Request {
        hashes: BTreeSet::from([present, absent]).into(),
      }
      .encode_to_vec(),
    )
    .assert_body(
      api::missing::Response {
        hashes: BTreeSet::from([absent]).into(),
      }
      .encode_to_vec(),
    )
    .send();
}

#[test]
fn mount_before_upload() {
  TestServer::builder()
    .mount(PackageIdentifier::Number(1), None)
    .build()
    .get("/mount/1/")
    .status(StatusCode::NOT_FOUND)
    .assert_body("package number 1 not found")
    .send();
}

#[test]
fn mount_file() {
  let metadata = Metadata {
    media: Some(Media::Web),
    ..default()
  };

  let package = PackageBuilder::new()
    .metadata(&metadata)
    .file("static/foo.css", b"bar")
    .file("static/index.html", b"foo");

  let fingerprint = package.fingerprint();

  let revision = fingerprint.revision().hash();

  let identifiers = [
    (
      PackageIdentifier::Fingerprint(fingerprint),
      "public, max-age=31536000, immutable",
    ),
    (PackageIdentifier::Number(1), "no-cache"),
    (
      PackageIdentifier::RevisionHash(revision),
      "public, max-age=31536000, immutable",
    ),
  ];

  for (mount, _cache_control) in identifiers {
    let server = TestServer::builder().mount(mount, None).unstable().build();

    package.clone().upload(&server);

    for (identifier, cache_control) in identifiers {
      server
        .get(format!("/mount/{identifier}/foo.css"))
        .assert_header(header::CACHE_CONTROL, cache_control)
        .assert_header(header::CONTENT_TYPE, "text/css;charset=utf-8")
        .assert_header(header::CONTENT_SECURITY_POLICY, "frame-ancestors 'self'")
        .assert_header_absent(header::CONTENT_DISPOSITION)
        .assert_body("bar")
        .send();
    }
  }
}

#[test]
fn mount_file_adds_charset_to_text_types() {
  let metadata = Metadata {
    media: Some(Media::Web),
    ..default()
  };

  let server = TestServer::builder()
    .mount(PackageIdentifier::Number(1), None)
    .unstable()
    .build();

  PackageBuilder::new()
    .metadata(&metadata)
    .file("static/foo.json", b"foo")
    .file("static/foo.txt", b"foo")
    .file("static/foo.xml", b"foo")
    .file("static/index.html", b"foo")
    .upload(&server);

  for (path, content_type) in [
    ("foo.json", "application/json"),
    ("foo.txt", "text/plain;charset=utf-8"),
    ("foo.xml", "text/xml"),
  ] {
    server
      .get(format!("/mount/1/{path}"))
      .assert_header(header::CONTENT_TYPE, content_type)
      .assert_body("foo")
      .send();
  }
}

#[test]
fn mount_file_invalid_path() {
  let metadata = Metadata {
    media: Some(Media::Web),
    ..default()
  };

  let package = PackageBuilder::new()
    .metadata(&metadata)
    .file("static/index.html", b"foo");

  let server = TestServer::builder()
    .mount(PackageIdentifier::Fingerprint(package.fingerprint()), None)
    .unstable()
    .build();

  let fingerprint = package.upload(&server);

  server
    .get(format!("/mount/{fingerprint}/%2e%2e/foo"))
    .status(StatusCode::BAD_REQUEST)
    .assert_body(
      "Invalid URL: Cannot parse `path` with value `../foo`: path contains invalid component `..`",
    )
    .send();
}

#[test]
fn mount_file_nested() {
  let metadata = Metadata {
    media: Some(Media::Web),
    ..default()
  };

  let package = PackageBuilder::new()
    .metadata(&metadata)
    .file("static/index.html", b"foo")
    .file("static/foo/bar.txt", b"baz");

  let server = TestServer::builder()
    .mount(PackageIdentifier::Fingerprint(package.fingerprint()), None)
    .unstable()
    .build();

  let fingerprint = package.upload(&server);

  server
    .get(format!("/mount/{fingerprint}/foo/bar.txt"))
    .assert_header(header::CONTENT_TYPE, "text/plain;charset=utf-8")
    .assert_body("baz")
    .send();
}

#[test]
fn mount_file_not_found() {
  let metadata = Metadata {
    media: Some(Media::Web),
    ..default()
  };

  let package = PackageBuilder::new()
    .metadata(&metadata)
    .file("static/index.html", b"foo");

  let server = TestServer::builder()
    .mount(PackageIdentifier::Fingerprint(package.fingerprint()), None)
    .unstable()
    .build();

  let fingerprint = package.upload(&server);

  server
    .get(format!("/mount/{fingerprint}/foo"))
    .status(StatusCode::NOT_FOUND)
    .assert_body(format!(
      "file `static/foo` not found in package {fingerprint}"
    ))
    .send();
}

#[test]
fn mount_file_not_mounted() {
  let server = TestServer::builder().unstable().build();

  let fingerprint = PackageBuilder::new()
    .metadata(&Metadata {
      media: Some(Media::Web),
      ..default()
    })
    .file("static/index.html", b"foo")
    .upload(&server);

  server
    .get(format!("/mount/{fingerprint}/index.html"))
    .status(StatusCode::NOT_FOUND)
    .assert_body(format!("package {fingerprint} not mounted"))
    .send();
}

#[test]
fn mount_number_follows_head() {
  let metadata = Metadata {
    media: Some(Media::Web),
    ..default()
  };

  let server = TestServer::builder()
    .mount(PackageIdentifier::Number(1), None)
    .unstable()
    .build();

  let foo = PackageBuilder::new()
    .metadata(&metadata)
    .file("static/index.html", b"foo")
    .upload(&server);

  server.get("/mount/1/").assert_body("foo").send();

  let bar = PackageBuilder::new()
    .metadata(&metadata)
    .file("static/index.html", b"bar")
    .upload(&server);

  let revision = server.write_revision(bar, None);

  server
    .post(format!("/api/revision/{revision}"))
    .body(
      api::revision::post::Request {
        mode: api::revision::post::Mode::Replace { number: 1 },
      }
      .encode_to_vec(),
    )
    .assert_body(api::revision::post::Response { number: 1 }.encode_to_vec())
    .send();

  server.get("/mount/1/").assert_body("bar").send();

  server
    .get(format!("/mount/{foo}/"))
    .status(StatusCode::NOT_FOUND)
    .assert_body(format!("package {foo} not mounted"))
    .send();
}

#[test]
fn mount_redirect() {
  TestServer::new()
    .get(format!("/mount/{}", Fingerprint::EXAMPLE))
    .status(StatusCode::PERMANENT_REDIRECT)
    .assert_header(
      header::LOCATION,
      format!("/mount/{}/", Fingerprint::EXAMPLE),
    )
    .send();
}

#[test]
fn mount_requires_media_type() {
  let server = TestServer::builder()
    .mount(PackageIdentifier::Number(1), None)
    .unstable()
    .build();

  let fingerprint = PackageBuilder::new()
    .file("static/index.html", b"foo")
    .upload(&server);

  server
    .get("/mount/1/")
    .status(StatusCode::INTERNAL_SERVER_ERROR)
    .assert_body(format!(
      "mounted package {fingerprint} has no media type, only web packages may be mounted"
    ))
    .send();
}

#[test]
fn mount_requires_web_package() {
  let metadata = Metadata {
    media: Some(Media::Audio { items: Vec::new() }),
    ..default()
  };

  let metadata_deco_len = metadata.encode_to_vec().len().into_u64();

  let package = PackageBuilder::new()
    .metadata(&metadata)
    .file("static/index.html", b"foo");

  let directory = package.directory();

  let mut static_directory = Directory::new();
  static_directory.insert_file("index.html", b"foo");
  let static_deco_len = static_directory.deco().0.len().into_u64();

  let server = TestServer::builder()
    .mount(PackageIdentifier::Number(1), None)
    .unstable()
    .build();

  let fingerprint = package.upload(&server);

  server
    .get("/mount/1/")
    .status(StatusCode::INTERNAL_SERVER_ERROR)
    .assert_body(format!(
      "mounted package {fingerprint} has unexpected media type audio, only web packages may be \
       mounted"
    ))
    .send();

  server
    .get(format!("/package/{fingerprint}"))
    .assert_page(PackageHtml {
      directory,
      fingerprint,
      identifier: PackageIdentifier::Fingerprint(fingerprint),
      metadata: Some(metadata),
      mounted: true,
      totals: Totals {
        directories: 1,
        directory_size: static_deco_len,
        file_size: metadata_deco_len + 3,
        files: 2,
      },
      ..default()
    })
    .send();
}

#[test]
fn mount_serves_index_html() {
  let metadata = Metadata {
    media: Some(Media::Web),
    ..default()
  };

  let package = PackageBuilder::new()
    .metadata(&metadata)
    .file("static/index.html", b"foo");

  let server = TestServer::builder()
    .mount(PackageIdentifier::Fingerprint(package.fingerprint()), None)
    .unstable()
    .build();

  let fingerprint = package.upload(&server);

  server
    .get(format!("/mount/{fingerprint}/"))
    .assert_header(header::CACHE_CONTROL, "public, max-age=31536000, immutable")
    .assert_header(header::CONTENT_TYPE, "text/html;charset=utf-8")
    .assert_header(header::CONTENT_SECURITY_POLICY, "frame-ancestors 'self'")
    .assert_header_absent(header::CONTENT_DISPOSITION)
    .assert_body("foo")
    .send();
}

#[test]
fn named_mount() {
  let package = PackageBuilder::new()
    .metadata(&Metadata {
      media: Some(Media::Web),
      ..default()
    })
    .file("static/bar.css", b"bar")
    .file("static/index.html", b"foo");

  let server = TestServer::builder()
    .mount(
      PackageIdentifier::Fingerprint(package.fingerprint()),
      Some("foo"),
    )
    .unstable()
    .build();

  package.upload(&server);

  server
    .get("/foo/")
    .assert_header(header::CACHE_CONTROL, "no-cache")
    .assert_header(header::CONTENT_TYPE, "text/html;charset=utf-8")
    .assert_body("foo")
    .send();

  server
    .get("/foo/bar.css")
    .assert_header(header::CONTENT_TYPE, "text/css;charset=utf-8")
    .assert_body("bar")
    .send();

  server
    .get("/foo")
    .status(StatusCode::TEMPORARY_REDIRECT)
    .assert_header(header::LOCATION, "/foo/")
    .send();

  server
    .get("/foo/%2e%2e/bar")
    .status(StatusCode::BAD_REQUEST)
    .assert_body(
      "Invalid URL: Cannot parse `path` with value `../bar`: path contains invalid component `..`",
    )
    .send();

  server.get("/mount/1/").assert_body("foo").send();

  server
    .get("/other/")
    .assert_error(StatusCode::NOT_FOUND, ServerError::PageNotFound)
    .send();
}

#[test]
fn named_mount_with_tag_prefix_redirects() {
  let server = TestServer::builder()
    .mount(PackageIdentifier::Number(1), Some("package-foo"))
    .mount(PackageIdentifier::Number(1), Some("revision-foo"))
    .build();

  for name in ["package-foo", "revision-foo"] {
    server
      .get(format!("/{name}"))
      .status(StatusCode::TEMPORARY_REDIRECT)
      .assert_header(header::LOCATION, format!("/{name}/"))
      .send();
  }
}

#[test]
fn number_redirects_to_package() {
  TestServer::new()
    .get("/1")
    .status(StatusCode::PERMANENT_REDIRECT)
    .assert_header(header::LOCATION, "/package/1")
    .send();
}

#[test]
fn package_colophon() {
  let server = TestServer::new();

  let metadata = Metadata {
    package: Some(PackageMetadata {
      colophon: Some(Text::test("foo.md")),
      ..default()
    }),
    ..default()
  };

  let fingerprint = PackageBuilder::new()
    .metadata(&metadata)
    .file("foo.md", b"bar")
    .upload(&server);

  server
    .get(format!("/package/{fingerprint}/colophon"))
    .assert_page(PackageTextHtml {
      fingerprint,
      identifier: PackageIdentifier::Fingerprint(fingerprint),
      metadata,
      text: "bar".into(),
      ty: PackageText::Colophon,
    })
    .send();
}

#[test]
fn package_item_audio() {
  let server = TestServer::new();

  let metadata = Metadata {
    media: Some(Media::Audio {
      items: tracks(&["foo.flac"]),
    }),
    ..default()
  };

  let fingerprint = PackageBuilder::new()
    .metadata(&metadata)
    .file("foo.flac", b"foo")
    .upload(&server);

  server
    .get(format!("/package/{fingerprint}/item/1"))
    .assert_page(ItemHtml {
      fingerprint,
      identifier: PackageIdentifier::Fingerprint(fingerprint),
      metadata,
      ..default()
    })
    .send();
}

#[test]
fn package_item_audio_out_of_range() {
  let server = TestServer::new();

  let fingerprint = PackageBuilder::new()
    .metadata(&Metadata {
      media: Some(Media::Audio {
        items: tracks(&["foo.flac"]),
      }),
      ..default()
    })
    .file("foo.flac", b"foo")
    .upload(&server);

  server
    .get(format!("/package/{fingerprint}/item/2"))
    .assert_error(
      StatusCode::NOT_FOUND,
      ServerError::MediaItemDoesNotExist {
        count: 1,
        fingerprint,
        index: Ordinal(1),
        noun: "track",
      },
    )
    .send();
}

#[test]
fn package_item_by_number() {
  let server = TestServer::new();

  let metadata = Metadata {
    media: Some(Media::Audio {
      items: tracks(&["foo.flac"]),
    }),
    ..default()
  };

  let fingerprint = PackageBuilder::new()
    .metadata(&metadata)
    .file("foo.flac", b"foo")
    .upload(&server);

  server
    .get("/package/1/item/1")
    .assert_page(ItemHtml {
      fingerprint,
      identifier: PackageIdentifier::Number(1),
      metadata,
      ..default()
    })
    .send();
}

#[test]
fn package_item_image() {
  let server = TestServer::new();

  let metadata = Metadata {
    media: Some(Media::Image {
      items: vec![Item {
        content: Image {
          alpha: false,
          bit_depth: 8,
          chroma_subsampling: None,
          color_type: Decoded::Known(ColorType::Rgb),
          dimensions: Dimensions {
            height: 1,
            width: 2,
          },
          format: Decoded::Known(ImageFormat::Png),
          orientation: Orientation::new(),
          path: "foo.png".parse().unwrap(),
        },
        title: None,
      }],
    }),
    ..default()
  };

  let fingerprint = PackageBuilder::new()
    .metadata(&metadata)
    .file("foo.png", b"foo")
    .upload(&server);

  server
    .get(format!("/package/{fingerprint}/item/1"))
    .assert_page(ItemHtml {
      fingerprint,
      identifier: PackageIdentifier::Fingerprint(fingerprint),
      metadata,
      ..default()
    })
    .send();
}

#[test]
fn package_item_image_out_of_range() {
  let server = TestServer::new();

  let fingerprint = PackageBuilder::new()
    .metadata(&Metadata {
      media: Some(Media::Image {
        items: vec![Item {
          content: Image {
            alpha: false,
            bit_depth: 8,
            chroma_subsampling: None,
            color_type: Decoded::Known(ColorType::Rgb),
            dimensions: Dimensions {
              height: 1,
              width: 1,
            },
            format: Decoded::Known(ImageFormat::Png),
            orientation: Orientation::new(),
            path: "foo.png".parse().unwrap(),
          },
          title: None,
        }],
      }),
      ..default()
    })
    .file("foo.png", b"foo")
    .upload(&server);

  server
    .get(format!("/package/{fingerprint}/item/2"))
    .assert_error(
      StatusCode::NOT_FOUND,
      ServerError::MediaItemDoesNotExist {
        count: 1,
        fingerprint,
        index: Ordinal(1),
        noun: "image",
      },
    )
    .send();
}

#[test]
fn package_item_package_not_found() {
  let server = TestServer::new();

  let fingerprint = Fingerprint(Hash::bytes(b"foo"));

  server
    .get(format!("/package/{fingerprint}/item/1"))
    .assert_error(
      StatusCode::NOT_FOUND,
      ServerError::PackageFingerprintNotFound { fingerprint },
    )
    .send();
}

#[test]
fn package_item_text() {
  let server = TestServer::new();

  let metadata = Metadata {
    media: Some(Media::Text {
      items: vec![Item {
        content: Text::test("foo.md"),
        title: Some("bar".parse().unwrap()),
      }],
    }),
    ..default()
  };

  let fingerprint = PackageBuilder::new()
    .metadata(&metadata)
    .file("foo.md", b"baz")
    .upload(&server);

  server
    .get(format!("/package/{fingerprint}/item/1"))
    .assert_page(ItemHtml {
      fingerprint,
      identifier: PackageIdentifier::Fingerprint(fingerprint),
      metadata,
      text: Some("baz".into()),
      ..default()
    })
    .send();
}

#[test]
fn package_item_text_corrupt() {
  let server = TestServer::new();

  let fingerprint = PackageBuilder::new()
    .metadata(&Metadata {
      media: Some(Media::Text {
        items: vec![Item::test("foo.md")],
      }),
      ..default()
    })
    .file("foo.md", b"bar")
    .upload(&server);

  fs::write(
    server
      .data_dir
      .join("files")
      .join(Hash::bytes(b"bar").to_string()),
    [0x80],
  )
  .unwrap();

  server
    .get(format!("/package/{fingerprint}/item/1"))
    .assert_error(
      StatusCode::INTERNAL_SERVER_ERROR,
      ServerError::PackageTextCorrupt {
        fingerprint,
        path: "foo.md".parse().unwrap(),
        source: String::from_utf8(vec![0x80]).unwrap_err(),
      },
    )
    .send();
}

#[test]
fn package_item_video() {
  let server = TestServer::new();

  let metadata = Metadata {
    media: Some(Media::Video {
      items: vec![Item {
        content: Video {
          duration: 0,
          format: Decoded::Known(VideoFormat::Mp4),
          path: "foo.mp4".parse().unwrap(),
          placeholder: None,
          tracks: vec![
            Track {
              codec: Decoded::Known(TrackCodec::H264),
              info: Decoded::Known(TrackInfo::Video {
                bit_depth: 8,
                chroma_subsampling: Some(ChromaSubsampling::Yuv420),
                dimensions: Dimensions {
                  height: 1,
                  width: 2,
                },
                frames: 0,
                orientation: Orientation::new(),
              }),
              size: 0,
            },
            Track {
              codec: Decoded::Known(TrackCodec::Aac),
              info: Decoded::Known(TrackInfo::Audio {
                channels: 2,
                sample_rate: 44100,
              }),
              size: 0,
            },
          ],
        },
        title: None,
      }],
    }),
    ..default()
  };

  let fingerprint = PackageBuilder::new()
    .metadata(&metadata)
    .file("foo.mp4", b"foo")
    .upload(&server);

  server
    .get(format!("/package/{fingerprint}/item/1"))
    .assert_page(ItemHtml {
      fingerprint,
      identifier: PackageIdentifier::Fingerprint(fingerprint),
      metadata,
      ..default()
    })
    .send();
}

#[test]
fn package_item_video_out_of_range() {
  let server = TestServer::new();

  let fingerprint = PackageBuilder::new()
    .metadata(&Metadata {
      media: Some(Media::Video {
        items: vec![Item::test("foo.mp4")],
      }),
      ..default()
    })
    .file("foo.mp4", b"foo")
    .upload(&server);

  server
    .get(format!("/package/{fingerprint}/item/2"))
    .assert_error(
      StatusCode::NOT_FOUND,
      ServerError::MediaItemDoesNotExist {
        count: 1,
        fingerprint,
        index: Ordinal(1),
        noun: "video",
      },
    )
    .send();
}

#[test]
fn package_item_web() {
  let server = TestServer::builder().unstable().build();

  let fingerprint = PackageBuilder::new()
    .metadata(&Metadata {
      media: Some(Media::Web),
      ..default()
    })
    .file("static/index.html", b"foo")
    .upload(&server);

  server
    .get(format!("/package/{fingerprint}/item/1"))
    .assert_error(
      StatusCode::NOT_FOUND,
      ServerError::MediaTypeDoesNotHaveItems { ty: MediaType::Web },
    )
    .send();
}

#[test]
fn package_item_without_media() {
  let server = TestServer::new();

  let fingerprint = PackageBuilder::new()
    .metadata(&Metadata {
      title: Some("foo".parse().unwrap()),
      ..default()
    })
    .upload(&server);

  server
    .get(format!("/package/{fingerprint}/item/1"))
    .assert_error(
      StatusCode::NOT_FOUND,
      ServerError::PackageMediaMetadataNotFound { fingerprint },
    )
    .send();
}

#[test]
fn package_item_without_metadata() {
  let server = TestServer::new();

  let (deco, hash) = Directory::new().deco();
  let fingerprint = Fingerprint(hash);
  server.write_file(&deco);

  server.post(format!("/api/directory/{hash}")).send();
  server.publish(fingerprint, 1);

  server
    .get(format!("/package/{fingerprint}/item/1"))
    .assert_error(
      StatusCode::NOT_FOUND,
      ServerError::PackageMetadataNotFound { fingerprint },
    )
    .send();
}

#[test]
fn package_license() {
  let server = TestServer::new();

  let metadata = Metadata {
    rights: Some(Rights {
      basis: None,
      license: None,
      links: None,
      notices: None,
      status: rights::Status::Licensed,
      texts: Some(
        vec![Text::test("foo.txt"), Text::test("bar.txt")]
          .try_into()
          .unwrap(),
      ),
    }),
    ..default()
  };

  let fingerprint = PackageBuilder::new()
    .metadata(&metadata)
    .file("bar.txt", b"baz")
    .file("foo.txt", b"qux")
    .upload(&server);

  server
    .get(format!("/package/{fingerprint}/license/2"))
    .assert_page(PackageTextHtml {
      fingerprint,
      identifier: PackageIdentifier::Fingerprint(fingerprint),
      metadata,
      text: "baz".into(),
      ty: PackageText::License(1),
    })
    .send();
}

#[test]
fn package_media() {
  let server = TestServer::new();

  let metadata = Metadata {
    media: Some(Media::Audio {
      items: tracks(&["foo.flac"]),
    }),
    ..default()
  };

  let fingerprint = PackageBuilder::new()
    .metadata(&metadata)
    .file("foo.flac", b"foo")
    .upload(&server);

  server
    .get(format!("/package/{fingerprint}/media"))
    .assert_page(MediaHtml {
      fingerprint,
      identifier: PackageIdentifier::Fingerprint(fingerprint),
      metadata,
      ..default()
    })
    .send();
}

#[test]
fn package_media_by_number() {
  let server = TestServer::new();

  let metadata = Metadata {
    media: Some(Media::Audio {
      items: tracks(&["foo.flac"]),
    }),
    ..default()
  };

  let fingerprint = PackageBuilder::new()
    .metadata(&metadata)
    .file("foo.flac", b"foo")
    .upload(&server);

  server
    .get("/package/1/media")
    .assert_page(MediaHtml {
      fingerprint,
      identifier: PackageIdentifier::Number(1),
      metadata,
      number: Some(1),
      revision: Some(server.write_revision(fingerprint, None)),
    })
    .send();
}

#[test]
fn package_media_without_media() {
  let server = TestServer::new();

  let fingerprint = PackageBuilder::new()
    .metadata(&Metadata {
      title: Some("foo".parse().unwrap()),
      ..default()
    })
    .upload(&server);

  server
    .get(format!("/package/{fingerprint}/media"))
    .assert_error(
      StatusCode::NOT_FOUND,
      ServerError::PackageMediaMetadataNotFound { fingerprint },
    )
    .send();
}

#[test]
fn package_page_og_image() {
  let url = "https://example.com".parse::<Url>().unwrap();

  let server = TestServer::builder().url(url.clone()).build();

  let artwork = b"foo";
  server.write_file(artwork);

  let metadata = Metadata {
    artwork: Some(Image::test("bar.png")),
    ..Metadata::default()
  };
  let metadata_deco = metadata.encode_to_vec();
  server.write_file(&metadata_deco);

  let mut directory = Directory::new();
  directory
    .insert_file("bar.png", artwork)
    .insert_file(Metadata::DECO_FILENAME, &metadata_deco);
  let (deco, hash) = directory.deco();
  let fingerprint = Fingerprint(hash);
  server.write_file(&deco);

  server.post(format!("/api/directory/{hash}")).send();
  server.publish(fingerprint, 1);

  server
    .get(format!("/package/{fingerprint}"))
    .assert_response(
      PackageHtml {
        directory,
        fingerprint,
        identifier: PackageIdentifier::Fingerprint(fingerprint),
        metadata: Some(metadata),
        totals: Totals {
          directories: 0,
          directory_size: 0,
          file_size: metadata_deco.len().into_u64() + 3,
          files: 2,
        },
        ..default()
      }
      .page(PageContext {
        base: Some(url),
        copyright: false,
        username: None,
        users: false,
      }),
    )
    .send();
}

#[test]
fn package_page_owner() {
  let server = TestServer::new();

  server.register(&passkey::Authenticator::new(b"foo"), "bar");

  let fingerprint = Fingerprint(PackageBuilder::new().root.upload(&server));

  server.post(format!("/api/package/{fingerprint}")).send();

  let revision = server.write_revision(fingerprint, None);

  server
    .server
    .verify_revision(
      revision,
      api::revision::post::Request {
        mode: api::revision::post::Mode::New,
      },
      Principal::User(User(1)),
    )
    .unwrap();

  let context = || PageContext {
    base: None,
    copyright: false,
    username: None,
    users: true,
  };

  server
    .get("/package/1")
    .assert_response(
      PackageHtml {
        fingerprint,
        identifier: PackageIdentifier::Number(1),
        number: Some(1),
        owner: Some("bar".parse().unwrap()),
        revision: Some(revision),
        revisions: Some(1),
        ..default()
      }
      .page(context()),
    )
    .send();

  server
    .get(format!("/package/{fingerprint}"))
    .assert_response(
      PackageHtml {
        fingerprint,
        identifier: PackageIdentifier::Fingerprint(fingerprint),
        ..default()
      }
      .page(context()),
    )
    .send();
}

#[test]
fn package_page_renders_audio_media() {
  let server = TestServer::new();

  let metadata = Metadata {
    media: Some(Media::Audio {
      items: vec![
        Item {
          content: Audio {
            channels: 2,
            codec: Decoded::Known(AudioCodec::Flac),
            format: Decoded::Known(AudioFormat::Flac),
            path: "foo.flac".parse().unwrap(),
            sample_bits: Some(16),
            sample_rate: 44100,
            samples: 9_922_500,
            size: 0,
          },
          title: Some("foo".parse().unwrap()),
        },
        Item {
          content: Audio {
            channels: 2,
            codec: Decoded::Known(AudioCodec::Flac),
            format: Decoded::Known(AudioFormat::Flac),
            path: "bar.flac".parse().unwrap(),
            sample_bits: Some(16),
            sample_rate: 44100,
            samples: 44100,
            size: 0,
          },
          title: Some("bar".parse().unwrap()),
        },
      ],
    }),
    ..default()
  };

  let totals = Totals {
    directories: 0,
    directory_size: 0,
    file_size: metadata.encode_to_vec().len().into_u64() + 6,
    files: 3,
  };

  let fingerprint = PackageBuilder::new()
    .metadata(&metadata)
    .file("foo.flac", b"foo")
    .file("bar.flac", b"bar")
    .upload(&server);

  server
    .get(format!("/package/{fingerprint}"))
    .assert_page(PackageHtml {
      fingerprint,
      identifier: PackageIdentifier::Fingerprint(fingerprint),
      metadata: Some(metadata),
      totals,
      ..default()
    })
    .send();
}

#[test]
fn package_page_renders_image_media() {
  let server = TestServer::new();

  let metadata = Metadata {
    media: Some(Media::Image {
      items: vec![Item {
        content: Image {
          alpha: false,
          bit_depth: 8,
          chroma_subsampling: None,
          color_type: Decoded::Known(ColorType::Rgb),
          dimensions: Dimensions {
            height: 1,
            width: 2,
          },
          format: Decoded::Known(ImageFormat::Png),
          orientation: Orientation::new(),
          path: "foo.png".parse().unwrap(),
        },
        title: None,
      }],
    }),
    ..default()
  };

  let totals = Totals {
    directories: 0,
    directory_size: 0,
    file_size: metadata.encode_to_vec().len().into_u64() + 3,
    files: 2,
  };

  let fingerprint = PackageBuilder::new()
    .metadata(&metadata)
    .file("foo.png", b"foo")
    .upload(&server);

  server
    .get(format!("/package/{fingerprint}"))
    .assert_page(PackageHtml {
      fingerprint,
      identifier: PackageIdentifier::Fingerprint(fingerprint),
      metadata: Some(metadata),
      totals,
      ..default()
    })
    .send();
}

#[test]
fn package_page_renders_video_media() {
  let server = TestServer::new();

  let metadata = Metadata {
    media: Some(Media::Video {
      items: vec![Item {
        content: Video {
          duration: 0,
          format: Decoded::Known(VideoFormat::Mp4),
          path: "foo.mp4".parse().unwrap(),
          placeholder: None,
          tracks: vec![
            Track {
              codec: Decoded::Known(TrackCodec::H264),
              info: Decoded::Known(TrackInfo::Video {
                bit_depth: 8,
                chroma_subsampling: Some(ChromaSubsampling::Yuv420),
                dimensions: Dimensions {
                  height: 1,
                  width: 2,
                },
                frames: 0,
                orientation: Orientation::new(),
              }),
              size: 0,
            },
            Track {
              codec: Decoded::Known(TrackCodec::Aac),
              info: Decoded::Known(TrackInfo::Audio {
                channels: 2,
                sample_rate: 44100,
              }),
              size: 0,
            },
          ],
        },
        title: None,
      }],
    }),
    ..default()
  };

  let totals = Totals {
    directories: 0,
    directory_size: 0,
    file_size: metadata.encode_to_vec().len().into_u64() + 3,
    files: 2,
  };

  let fingerprint = PackageBuilder::new()
    .metadata(&metadata)
    .file("foo.mp4", b"foo")
    .upload(&server);

  server
    .get(format!("/package/{fingerprint}"))
    .assert_page(PackageHtml {
      fingerprint,
      identifier: PackageIdentifier::Fingerprint(fingerprint),
      metadata: Some(metadata),
      totals,
      ..default()
    })
    .send();
}

#[test]
fn package_page_web() {
  let metadata = Metadata {
    media: Some(Media::Web),
    ..default()
  };

  let metadata_deco_len = metadata.encode_to_vec().len().into_u64();

  let package = PackageBuilder::new()
    .metadata(&metadata)
    .file("static/index.html", b"foo");

  let directory = package.directory();

  let mut static_directory = Directory::new();
  static_directory.insert_file("index.html", b"foo");
  let static_deco_len = static_directory.deco().0.len().into_u64();

  let server = TestServer::builder()
    .mount(PackageIdentifier::Fingerprint(package.fingerprint()), None)
    .unstable()
    .build();

  let fingerprint = package.upload(&server);

  server
    .get(format!("/package/{fingerprint}"))
    .assert_page(PackageHtml {
      directory,
      fingerprint,
      identifier: PackageIdentifier::Fingerprint(fingerprint),
      metadata: Some(metadata),
      mounted: true,
      totals: Totals {
        directories: 1,
        directory_size: static_deco_len,
        file_size: metadata_deco_len + 3,
        files: 2,
      },
      ..default()
    })
    .send();
}

#[test]
fn package_readme() {
  let server = TestServer::new();

  let metadata = Metadata {
    readme: Some(Text::test("foo.md")),
    ..default()
  };

  let fingerprint = PackageBuilder::new()
    .metadata(&metadata)
    .file("foo.md", b"bar")
    .upload(&server);

  server
    .get("/package/1/readme")
    .assert_page(PackageTextHtml {
      fingerprint,
      identifier: PackageIdentifier::Number(1),
      metadata,
      text: "bar".into(),
      ty: PackageText::Readme,
    })
    .send();
}

#[test]
fn packages_empty() {
  TestServer::new()
    .get("/packages")
    .assert_page(PackagesHtml::default())
    .send();
}

#[test]
fn packages_include_creators_and_titles() {
  let server = TestServer::new();

  let metadata = Metadata {
    creator: Some("foo".parse().unwrap()),
    title: Some("bar".parse().unwrap()),
    ..default()
  };

  let totals = Totals {
    directories: 0,
    directory_size: 0,
    file_size: metadata.encode_to_vec().len().into_u64(),
    files: 1,
  };

  let fingerprint = PackageBuilder::new().metadata(&metadata).upload(&server);

  server
    .get("/packages")
    .assert_page(PackagesHtml {
      packages: vec![PackageSummary {
        fingerprint,
        metadata: Some(metadata),
        number: 1,
        totals,
      }],
      ..default()
    })
    .send();
}

#[test]
fn packages_non_empty() {
  let server = TestServer::new();

  let mut packages = Vec::new();

  for (number, content) in (1..).zip([b"foo".as_slice(), b"bar", b"baz"]) {
    server.write_file(content);
    let (deco, hash) = Directory::new().insert_file("file", content).deco();
    let fingerprint = Fingerprint(hash);
    server.write_file(&deco);
    server.post(format!("/api/directory/{hash}")).send();
    server.publish(fingerprint, number);
    packages.push(PackageSummary {
      fingerprint,
      metadata: None,
      number,
      totals: Totals {
        directories: 0,
        directory_size: 0,
        file_size: 3,
        files: 1,
      },
    });
  }

  packages.sort_by_key(|package| package.fingerprint);

  server
    .get("/packages")
    .assert_page(PackagesHtml {
      packages,
      ..default()
    })
    .send();
}

#[test]
fn packages_sorted() {
  #[track_caller]
  fn case(
    server: &TestServer,
    path: &str,
    sort: Sort,
    order: Order,
    packages: Vec<PackageSummary>,
  ) {
    server
      .get(path)
      .assert_page(PackagesHtml {
        order,
        packages,
        sort,
      })
      .send();
  }

  let server = TestServer::new();

  let mut packages = Vec::new();

  for (title, creator, year, file) in [
    (Some("Baz"), Some("foo"), Some("2024"), None),
    (Some("bar"), None, None, Some(vec![0; 100])),
    (None, None, None, Some(vec![0; 200])),
  ] {
    let metadata = Metadata {
      creator: creator.map(|creator| creator.parse().unwrap()),
      time: year.map(|year| year.parse().unwrap()),
      title: title.map(|title| title.parse().unwrap()),
      ..default()
    };

    let totals = Totals {
      directories: 0,
      directory_size: 0,
      file_size: metadata.encode_to_vec().len().into_u64()
        + file.as_ref().map_or(0, |file| file.len().into_u64()),
      files: 1 + u64::from(file.is_some()),
    };

    let mut builder = PackageBuilder::new().metadata(&metadata);

    if let Some(file) = &file {
      builder = builder.file("foo", file);
    }

    packages.push(PackageSummary {
      fingerprint: builder.upload(&server),
      metadata: Some(metadata),
      number: packages.len().into_u64() + 1,
      totals,
    });
  }

  let (a, b, c) = (
    packages[0].clone(),
    packages[1].clone(),
    packages[2].clone(),
  );

  let (first, second) = if b.fingerprint < c.fingerprint {
    (b.clone(), c.clone())
  } else {
    (c.clone(), b.clone())
  };

  case(
    &server,
    "/packages",
    Sort::Title,
    Order::Ascending,
    vec![b.clone(), a.clone(), c.clone()],
  );

  case(
    &server,
    "/packages?sort=title&order=descending",
    Sort::Title,
    Order::Descending,
    vec![a.clone(), b.clone(), c.clone()],
  );

  case(
    &server,
    "/packages?sort=creator",
    Sort::Creator,
    Order::Ascending,
    vec![a.clone(), first.clone(), second.clone()],
  );

  case(
    &server,
    "/packages?sort=year&order=descending",
    Sort::Year,
    Order::Descending,
    vec![a.clone(), first.clone(), second.clone()],
  );

  case(
    &server,
    "/packages?sort=size&order=descending",
    Sort::Size,
    Order::Descending,
    vec![c, b, a.clone()],
  );

  case(
    &server,
    "/packages?sort=files",
    Sort::Files,
    Order::Ascending,
    vec![a, first, second],
  );
}

#[test]
fn ports() {
  #[track_caller]
  fn case(serve: Serve, http_port: Option<u16>, https_port: Option<u16>) {
    assert_eq!(serve.http_port(), http_port);
    assert_eq!(serve.https_port(), https_port);
  }

  case(Serve::default(), Some(80), None);
  case(
    Serve {
      https: true,
      ..Serve::default()
    },
    None,
    Some(443),
  );
  case(
    Serve {
      https_port: Some(433),
      ..Serve::default()
    },
    None,
    Some(433),
  );
  case(
    Serve {
      http: true,
      https: true,
      ..Serve::default()
    },
    Some(80),
    Some(443),
  );
  case(
    Serve {
      http_port: Some(8080),
      https_port: Some(8443),
      ..Serve::default()
    },
    Some(8080),
    Some(8443),
  );
  case(
    Serve {
      redirect_http_to_https: true,
      ..Serve::default()
    },
    Some(80),
    Some(443),
  );
}

#[test]
fn private_accepts_admin_token() {
  let admin = PrivateKey::generate();
  let hash = Hash::bytes(b"bar");
  let token = Claims::sign(
    &admin,
    "filepack.example",
    &Method::GET,
    &format!("/api/file/{hash}"),
  )
  .unwrap();

  let server = TestServer::builder()
    .read_config(ReadConfig::Private {
      domain: "filepack.example".parse().unwrap(),
      key: admin.public_key(),
    })
    .build();

  server.write_file(b"bar");

  server
    .get(format!("/api/file/{hash}"))
    .token(token)
    .assert_header(
      header::CACHE_CONTROL,
      "private, max-age=31536000, immutable",
    )
    .assert_body("bar")
    .send();
}

#[test]
fn private_accepts_session_for_safe_methods() {
  let server = TestServer::builder()
    .read_config(ReadConfig::Private {
      domain: "filepack.example".parse().unwrap(),
      key: PrivateKey::generate().public_key(),
    })
    .build();

  let session = server.register(&passkey::Authenticator::new(b"foo"), "bar");

  let cookie = format!("{}={session}", Session::COOKIE);

  server
    .get("/files")
    .header(header::COOKIE, &cookie)
    .assert_response(FilesHtml { files: Vec::new() }.page(PageContext {
      base: None,
      copyright: false,
      username: Some("bar".parse().unwrap()),
      users: true,
    }))
    .send();

  server
    .post("/api/missing")
    .header(header::COOKIE, &cookie)
    .status(StatusCode::UNAUTHORIZED)
    .assert_body("missing authorization header")
    .send();

  for session in [Session::EXAMPLE, "foo"] {
    server
      .get("/files")
      .header(header::COOKIE, format!("{}={session}", Session::COOKIE))
      .status(StatusCode::UNAUTHORIZED)
      .assert_body("missing authorization header")
      .send();
  }
}

#[test]
fn private_accepts_user_token() {
  let key = PrivateKey::generate();

  let server = TestServer::builder()
    .read_config(ReadConfig::Private {
      domain: "filepack.example".parse().unwrap(),
      key: PrivateKey::generate().public_key(),
    })
    .build();

  server.register(&passkey::Authenticator::new(b"foo"), "baz");

  server.server.set_key(User(1), key.public_key()).unwrap();

  server.write_file(b"bar");

  let path = format!("/api/file/{}", Hash::bytes(b"bar"));

  server
    .get(&path)
    .token(Claims::sign(&key, "filepack.example", &Method::GET, &path).unwrap())
    .assert_header(
      header::CACHE_CONTROL,
      "private, max-age=31536000, immutable",
    )
    .assert_body("bar")
    .send();
}

#[test]
fn private_allows_public_routes() {
  let server = TestServer::builder()
    .read_config(ReadConfig::Private {
      domain: "filepack.example".parse().unwrap(),
      key: PrivateKey::generate().public_key(),
    })
    .build();

  server
    .get("/favicon.ico")
    .assert_static("favicon.svg")
    .send();

  server
    .get("/static/page.css")
    .assert_static("page.css")
    .send();

  server
    .get(format!("/{}", Invite::EXAMPLE))
    .status(StatusCode::PERMANENT_REDIRECT)
    .assert_header(header::LOCATION, format!("/register/{}", Invite::EXAMPLE))
    .send();

  server
    .get("/register/foo/bar")
    .status(StatusCode::UNAUTHORIZED)
    .assert_body("missing authorization header")
    .send();
}

#[test]
fn private_redirects_navigation_to_login() {
  TestServer::builder()
    .read_config(ReadConfig::Private {
      domain: "filepack.example".parse().unwrap(),
      key: PrivateKey::generate().public_key(),
    })
    .build()
    .get("/")
    .header(SEC_FETCH_MODE, "navigate")
    .status(StatusCode::SEE_OTHER)
    .assert_header(header::LOCATION, "/login")
    .send();
}

#[test]
fn private_rejects_missing_header() {
  let server = TestServer::builder()
    .read_config(ReadConfig::Private {
      domain: "filepack.example".parse().unwrap(),
      key: PrivateKey::generate().public_key(),
    })
    .build();

  for path in ["/", "/api/packages", "/foo/"] {
    server
      .get(path)
      .status(StatusCode::UNAUTHORIZED)
      .assert_body("missing authorization header")
      .send();
  }
}

#[test]
fn private_requires_admin_key() {
  assert_missing_argument::<Serve>(&["--private", "--domain", "foo"], &["--admin-key <KEY>"]);
}

#[test]
fn profile_page() {
  let server = TestServer::new();

  server.register(&passkey::Authenticator::new(b"foo"), "bar");

  PackageBuilder::new().file("foo", b"foo").upload(&server);

  let fingerprint = Fingerprint(
    PackageBuilder::new()
      .file("bar", b"bar")
      .root
      .upload(&server),
  );

  server.post(format!("/api/package/{fingerprint}")).send();

  server
    .server
    .verify_revision(
      server.write_revision(fingerprint, None),
      api::revision::post::Request {
        mode: api::revision::post::Mode::New,
      },
      Principal::User(User(1)),
    )
    .unwrap();

  server
    .get("/@bar")
    .assert_response(
      ProfileHtml {
        order: Order::default(),
        packages: vec![PackageSummary {
          fingerprint,
          metadata: None,
          number: 2,
          totals: Totals {
            directories: 0,
            directory_size: 0,
            file_size: 3,
            files: 1,
          },
        }],
        sort: Sort::default(),
        username: "bar".parse().unwrap(),
      }
      .page(PageContext {
        base: None,
        copyright: false,
        username: None,
        users: true,
      }),
    )
    .send();

  server
    .get("/@baz")
    .assert_error(StatusCode::NOT_FOUND, ServerError::UserNotFound)
    .send();
}

#[test]
fn public_key_redirects_to_key() {
  TestServer::new()
    .get(format!("/{}", PublicKey::EXAMPLE))
    .status(StatusCode::PERMANENT_REDIRECT)
    .assert_header(header::LOCATION, format!("/key/{}", PublicKey::EXAMPLE))
    .send();
}

#[test]
fn readme_not_found() {
  let server = TestServer::new();

  let fingerprint = PackageBuilder::new()
    .metadata(&Metadata::default())
    .upload(&server);

  server
    .get(format!("/readme/{fingerprint}"))
    .status(StatusCode::NOT_FOUND)
    .assert_body(format!("package {fingerprint} readme not found"))
    .send();
}

#[test]
fn readme_response() {
  #[track_caller]
  fn case(format: Decoded<TextFormat>, content_disposition: &str, content_type: &str) {
    let server = TestServer::new();

    let fingerprint = PackageBuilder::new()
      .file("foo.md", b"bar")
      .metadata(&Metadata {
        readme: Some(Text {
          format,
          path: "foo.md".parse().unwrap(),
        }),
        ..default()
      })
      .upload(&server);

    server
      .get(format!("/readme/{fingerprint}"))
      .assert_header(header::CACHE_CONTROL, "public, max-age=31536000, immutable")
      .assert_header(header::CONTENT_DISPOSITION, content_disposition)
      .assert_header(header::CONTENT_TYPE, content_type)
      .assert_header(header::ETAG, format!("\"{}\"", Hash::bytes(b"bar")))
      .assert_body("bar")
      .send();
  }

  case(
    Decoded::Known(TextFormat::Markdown),
    "inline; filename*=UTF-8''README.md",
    "text/plain;charset=utf-8",
  );

  case(
    Decoded::Unknown(vec![99]),
    "attachment; filename*=UTF-8''README",
    "application/octet-stream",
  );
}

#[test]
fn redeem_invite() {
  let server = TestServer::builder()
    .read_config(ReadConfig::Private {
      domain: "filepack.example".parse().unwrap(),
      key: PrivateKey::generate().public_key(),
    })
    .url("https://foo".parse().unwrap())
    .build();

  let invite = server
    .server
    .create_invite(&"foo".parse().unwrap())
    .unwrap();

  let registration = passkey::Authenticator::new(b"foo").registration();

  server
    .post(format!("/register/{invite}"))
    .form(&[("credential", registration.as_str()), ("username", "bar")])
    .status(StatusCode::SEE_OTHER)
    .assert_header(header::LOCATION, "/")
    .send();

  server
    .post(format!("/register/{invite}"))
    .form(&[("credential", registration.as_str()), ("username", "baz")])
    .assert_error(StatusCode::NOT_FOUND, ServerError::InviteNotFound)
    .send();
}

#[test]
fn redeem_invite_rejects_invalid_username() {
  let server = TestServer::builder()
    .url("https://foo".parse().unwrap())
    .build();

  let invite = server
    .server
    .create_invite(&"foo".parse().unwrap())
    .unwrap();

  let error = ServerError::Form {
    source: RUNTIME
      .block_on(Form::<RegisterForm>::from_request(
        Request::builder()
          .method(Method::POST)
          .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
          .body(Body::from("username=Bar"))
          .unwrap(),
        &(),
      ))
      .err()
      .unwrap(),
  };

  assert_eq!(
    error.to_string(),
    "Failed to deserialize form body: username: invalid username `Bar`",
  );

  server
    .post(format!("/register/{invite}"))
    .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
    .body("username=Bar")
    .assert_error(StatusCode::BAD_REQUEST, error)
    .send();
}

#[test]
fn redeem_invite_rejects_registered_passkey() {
  let server = TestServer::builder()
    .url("https://foo".parse().unwrap())
    .build();

  let authenticator = passkey::Authenticator::new(b"foo");

  server.register(&authenticator, "bar");

  let invite = server
    .server
    .create_invite(&"baz".parse().unwrap())
    .unwrap();

  server
    .post(format!("/register/{invite}"))
    .form(&[
      ("credential", authenticator.registration().as_str()),
      ("username", "qux"),
    ])
    .assert_error(StatusCode::CONFLICT, ServerError::PasskeyConflict)
    .send();
}

#[test]
fn redeem_invite_rejects_taken_username() {
  let server = TestServer::builder()
    .url("https://foo".parse().unwrap())
    .build();

  server.register(&passkey::Authenticator::new(b"foo"), "baz");

  let invite = server
    .server
    .create_invite(&"bar".parse().unwrap())
    .unwrap();

  let registration = passkey::Authenticator::new(b"qux").registration();

  server
    .post(format!("/register/{invite}"))
    .form(&[("credential", registration.as_str()), ("username", "baz")])
    .assert_error(
      StatusCode::CONFLICT,
      ServerError::UsernameTaken {
        username: "baz".parse().unwrap(),
      },
    )
    .send();

  server
    .post(format!("/register/{invite}"))
    .form(&[("credential", registration.as_str()), ("username", "qux")])
    .status(StatusCode::SEE_OTHER)
    .assert_header(header::LOCATION, "/")
    .send();
}

#[test]
fn redeem_invite_rejects_wrong_content_type() {
  TestServer::builder()
    .url("https://foo".parse().unwrap())
    .build()
    .post(format!("/register/{}", Invite::EXAMPLE))
    .body("username=foo")
    .assert_error(
      StatusCode::UNSUPPORTED_MEDIA_TYPE,
      ServerError::Form {
        source: FormRejection::InvalidFormContentType(InvalidFormContentType::default()),
      },
    )
    .send();
}

#[test]
fn redeem_invite_requires_https() {
  TestServer::new()
    .post(format!("/register/{}", Invite::EXAMPLE))
    .assert_error(StatusCode::BAD_REQUEST, ServerError::Insecure)
    .send();
}

#[test]
fn redirect_omits_default_ports() {
  assert_eq!(
    Serve {
      domain: Some("foo".parse().unwrap()),
      ..Serve::default()
    }
    .redirect_url()
    .as_str(),
    "http://foo/",
  );

  assert_eq!(
    Serve {
      domain: Some("foo".parse().unwrap()),
      https: true,
      ..Serve::default()
    }
    .redirect_url()
    .as_str(),
    "https://foo/",
  );
}

#[test]
fn register_page() {
  let url = "https://bar".parse::<Url>().unwrap();

  let server = TestServer::builder().url(url.clone()).build();

  let invite = server
    .server
    .create_invite(&"foo".parse().unwrap())
    .unwrap();

  server
    .get(format!("/register/{invite}"))
    .assert_response(
      RegisterHtml {
        invite,
        options: Passkey::options(invite, &url),
      }
      .page(PageContext {
        base: Some(url),
        copyright: false,
        username: None,
        users: false,
      }),
    )
    .send();
}

#[test]
fn register_page_requires_https() {
  let server = TestServer::new();

  let invite = server
    .server
    .create_invite(&"foo".parse().unwrap())
    .unwrap();

  server
    .get(format!("/register/{invite}"))
    .assert_error(StatusCode::BAD_REQUEST, ServerError::Insecure)
    .send();
}

#[test]
fn restricted_write_accepts_admin_token() {
  let admin = PrivateKey::generate();
  let hash = Hash::bytes(b"bar");
  let token = Claims::sign(
    &admin,
    "filepack.example",
    &Method::PUT,
    &format!("/api/file/{hash}"),
  )
  .unwrap();

  let server = TestServer::builder()
    .write_config(WriteConfig::Admin {
      domain: "filepack.example".parse().unwrap(),
      key: admin.public_key(),
    })
    .build();

  server
    .put(format!("/api/file/{hash}"))
    .body("bar")
    .token(token)
    .send();

  server.assert_file(hash);
}

#[test]
fn restricted_write_accepts_user_token() {
  let a = PrivateKey::generate();
  let b = PrivateKey::generate();

  let server = TestServer::builder()
    .write_config(WriteConfig::Admin {
      domain: "filepack.example".parse().unwrap(),
      key: PrivateKey::generate().public_key(),
    })
    .build();

  server.register(&passkey::Authenticator::new(b"foo"), "foo");
  server.register(&passkey::Authenticator::new(b"bar"), "bar");

  server.server.set_key(User(1), a.public_key()).unwrap();
  server.server.set_key(User(2), b.public_key()).unwrap();

  let package = PackageBuilder::new().file("foo", b"foo");

  let fingerprint = package.fingerprint();

  server.write_file(b"foo");
  server.write_file(&package.directory().deco().0);
  server.server.verify_directory(fingerprint.0).unwrap();
  server.server.verify_package(fingerprint).unwrap();

  let path = format!("/api/revision/{}", server.write_revision(fingerprint, None));

  server
    .post(&path)
    .token(Claims::sign(&a, "filepack.example", &Method::POST, &path).unwrap())
    .body(
      api::revision::post::Request {
        mode: api::revision::post::Mode::New,
      }
      .encode_to_vec(),
    )
    .assert_body(api::revision::post::Response { number: 1 }.encode_to_vec())
    .send();

  let path = "/api/number/1";

  server
    .delete(path)
    .token(Claims::sign(&b, "filepack.example", &Method::DELETE, path).unwrap())
    .status(StatusCode::FORBIDDEN)
    .assert_body("package number 1 not owned by authenticated user")
    .send();

  server
    .delete(path)
    .token(Claims::sign(&a, "filepack.example", &Method::DELETE, path).unwrap())
    .send();
}

#[test]
fn restricted_write_rejects_missing_header() {
  let admin = PrivateKey::generate();
  let server = TestServer::builder()
    .write_config(WriteConfig::Admin {
      domain: "filepack.example".parse().unwrap(),
      key: admin.public_key(),
    })
    .build();

  let hash = Hash::bytes(b"bar");

  server
    .put(format!("/api/file/{hash}"))
    .body("bar")
    .status(StatusCode::UNAUTHORIZED)
    .assert_body("missing authorization header")
    .send();
}

#[test]
fn restricted_write_rejects_others() {
  let admin = PrivateKey::generate();
  let other = PrivateKey::generate();
  let server = TestServer::builder()
    .write_config(WriteConfig::Admin {
      domain: "filepack.example".parse().unwrap(),
      key: admin.public_key(),
    })
    .build();

  let hash = Hash::bytes(b"bar");
  let token = Claims::sign(
    &other,
    "filepack.example",
    &Method::PUT,
    &format!("/api/file/{hash}"),
  )
  .unwrap();

  server
    .put(format!("/api/file/{hash}"))
    .body("bar")
    .token(token)
    .status(StatusCode::UNAUTHORIZED)
    .assert_body("invalid authorization token")
    .send();
}

#[test]
fn restricted_write_rejects_wrong_domain() {
  let admin = PrivateKey::generate();
  let server = TestServer::builder()
    .write_config(WriteConfig::Admin {
      domain: "filepack.example".parse().unwrap(),
      key: admin.public_key(),
    })
    .build();

  let hash = Hash::bytes(b"bar");
  let token = Claims::sign(
    &admin,
    "bar.example",
    &Method::PUT,
    &format!("/api/file/{hash}"),
  )
  .unwrap();

  server
    .put(format!("/api/file/{hash}"))
    .body("bar")
    .token(token)
    .status(StatusCode::UNAUTHORIZED)
    .assert_body("invalid authorization token")
    .send();
}

#[test]
fn restricted_write_rejects_wrong_method() {
  let admin = PrivateKey::generate();
  let server = TestServer::builder()
    .write_config(WriteConfig::Admin {
      domain: "filepack.example".parse().unwrap(),
      key: admin.public_key(),
    })
    .build();

  let hash = Hash::bytes(b"bar");
  let token = Claims::sign(
    &admin,
    "filepack.example",
    &Method::POST,
    &format!("/api/file/{hash}"),
  )
  .unwrap();

  server
    .put(format!("/api/file/{hash}"))
    .body("bar")
    .token(token)
    .status(StatusCode::UNAUTHORIZED)
    .assert_body("invalid authorization token")
    .send();
}

#[test]
fn restricted_write_rejects_wrong_path() {
  let admin = PrivateKey::generate();
  let server = TestServer::builder()
    .write_config(WriteConfig::Admin {
      domain: "filepack.example".parse().unwrap(),
      key: admin.public_key(),
    })
    .build();

  let hash = Hash::bytes(b"bar");
  let token = Claims::sign(
    &admin,
    "filepack.example",
    &Method::PUT,
    &format!("/api/file/{}", Hash::bytes(b"foo")),
  )
  .unwrap();

  server
    .put(format!("/api/file/{hash}"))
    .body("bar")
    .token(token)
    .status(StatusCode::UNAUTHORIZED)
    .assert_body("invalid authorization token")
    .send();
}

#[test]
fn server_config() {
  #[track_caller]
  fn case(serve: Serve, url: Option<&str>) {
    assert_eq!(
      serve.server_config().unwrap().url,
      url.map(|url| url.parse().unwrap()),
    );
  }

  case(Serve::default(), None);
  case(
    Serve {
      domain: Some("foo".parse().unwrap()),
      ..Serve::default()
    },
    Some("http://foo/"),
  );
  case(
    Serve {
      domain: Some("foo".parse().unwrap()),
      https: true,
      ..Serve::default()
    },
    Some("https://foo/"),
  );

  let fingerprint = Fingerprint(Hash::bytes(b"foo"));

  let mount = Mount {
    name: Some("foo".into()),
    package: PackageIdentifier::Fingerprint(fingerprint),
  };

  assert_eq!(
    Serve {
      mounts: vec![mount.clone()],
      ..Serve::default()
    }
    .server_config()
    .unwrap()
    .mounts,
    vec![mount],
  );
}

#[test]
fn server_errors_are_logged() {
  #[derive(Clone, Default)]
  struct Log(Arc<Mutex<Vec<u8>>>);

  impl Log {
    fn take(&self) -> String {
      String::from_utf8(mem::take(&mut self.0.lock().unwrap())).unwrap()
    }
  }

  impl Write for Log {
    fn flush(&mut self) -> io::Result<()> {
      Ok(())
    }

    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
      self.0.lock().unwrap().extend_from_slice(buf);
      Ok(buf.len())
    }
  }

  let log = Log::default();

  let _guard = tracing::subscriber::set_default(
    tracing_subscriber::fmt()
      .with_ansi(false)
      .with_level(false)
      .with_target(false)
      .without_time()
      .with_writer({
        let log = log.clone();
        move || log.clone()
      })
      .finish(),
  );

  let server = TestServer::builder()
    .mount(PackageIdentifier::Number(1), None)
    .unstable()
    .build();

  let fingerprint = PackageBuilder::new()
    .file("static/index.html", b"foo")
    .upload(&server);

  server
    .get("/mount/1/")
    .ignore_body()
    .status(StatusCode::INTERNAL_SERVER_ERROR)
    .send();

  assert_eq!(
    log.take(),
    format!(
      "GET /mount/1/: 500 Internal Server Error: mounted package {fingerprint} has no media type, \
       only web packages may be mounted\n",
    ),
  );

  let (deco, hash) = Directory::new().deco();
  server.write_file(&deco);

  server.post(format!("/api/directory/{hash}")).send();

  fs::write(server.data_dir.join("files").join(hash.to_string()), "foo").unwrap();

  server
    .get(format!("/directory/{hash}"))
    .ignore_body()
    .status(StatusCode::INTERNAL_SERVER_ERROR)
    .send();

  assert_eq!(
    log.take(),
    format!(
      "GET /directory/{hash}: 500 Internal Server Error: stored directory {hash} failed to decode: \
       truncated\n",
    ),
  );
}

#[test]
fn signature_not_found() {
  let server = TestServer::new();

  server
    .get(format!("/{}", Attestation::EXAMPLE))
    .assert_error(StatusCode::NOT_FOUND, ServerError::SignatureNotFound)
    .send();

  let revision = PackageBuilder::new().upload(&server).revision().hash();

  let signature = server.sign(revision);

  server.post(format!("/api/signature/{signature}")).send();

  let signature = Signature::new(
    PrivateKey::zero().public_key(),
    revision,
    ed25519_dalek::Signature::from_bytes(&[0; ed25519_dalek::SIGNATURE_LENGTH]).into(),
  );

  server
    .get(format!("/{signature}"))
    .assert_error(StatusCode::NOT_FOUND, ServerError::SignatureNotFound)
    .send();
}

#[test]
fn signature_redirects_to_package() {
  let server = TestServer::new();

  let revision = PackageBuilder::new().upload(&server).revision().hash();

  let signature = server.sign(revision);

  server.post(format!("/api/signature/{signature}")).send();

  server
    .get(format!("/{}", PrivateKey::zero().sign(revision)))
    .status(StatusCode::TEMPORARY_REDIRECT)
    .assert_header(header::LOCATION, format!("/package/{revision}"))
    .send();
}

#[test]
fn static_files() {
  TestServer::new()
    .get("/static/page.css")
    .assert_static("page.css")
    .send();
}

fn tracks(filenames: &[&str]) -> Vec<Item<Audio>> {
  filenames
    .iter()
    .map(|filename| Item::test(filename))
    .collect()
}

#[test]
fn unsupported_tagged_hex_falls_through() {
  TestServer::new()
    .get(format!("/{}", DisplayPrivateKey::EXAMPLE))
    .assert_error(StatusCode::NOT_FOUND, ServerError::PageNotFound)
    .send();
}

#[test]
fn upload_creates_file() {
  let server = TestServer::new();

  let hash = Hash::bytes(b"bar");

  server.put(format!("/api/file/{hash}")).body("bar").send();

  server.assert_file(hash);

  server.assert_incoming_empty();
}

#[test]
fn upload_short_circuits_when_file_exists() {
  let server = TestServer::new();

  let hash = Hash::bytes(b"bar");

  server.write_file(b"bar");

  server.put(format!("/api/file/{hash}")).body("bar").send();

  server.assert_file(hash);

  server.assert_incoming_empty();
}

#[test]
fn upload_with_wrong_hash_fails() {
  let server = TestServer::new();

  let actual = Hash::bytes(b"bar");
  let expected = Hash::bytes(b"baz");

  server
    .put(format!("/api/file/{expected}"))
    .body("bar")
    .status(StatusCode::BAD_REQUEST)
    .assert_body(format!(
      "expected upload with hash {expected} but got {actual}"
    ))
    .send();

  server.assert_incoming_empty();
}

#[test]
fn verify_directory_decode_error() {
  let server = TestServer::new();

  let junk = b"junk";
  let hash = Hash::bytes(junk);
  server.write_file(junk);

  server
    .post(format!("/api/directory/{hash}"))
    .status(StatusCode::BAD_REQUEST)
    .assert_body(format!("failed to decode directory {hash}"))
    .send();
}

#[test]
fn verify_directory_entry_size_mismatch() {
  let server = TestServer::new();

  let contents = b"bar";
  server.write_file(contents);

  let (deco, hash) = Directory::new()
    .insert_entry("foo", Entry::file(Hash::bytes(contents), 4))
    .deco();
  server.write_file(&deco);

  server
    .post(format!("/api/directory/{hash}"))
    .status(StatusCode::BAD_REQUEST)
    .assert_body(format!(
      "directory {hash} entry `foo` size mismatch, expected 4 but found 3"
    ))
    .send();
}

#[test]
fn verify_directory_file_not_found() {
  let server = TestServer::new();

  let hash = Hash::bytes(b"foo");

  server
    .post(format!("/api/directory/{hash}"))
    .status(StatusCode::NOT_FOUND)
    .assert_body(format!("file with hash {hash} not found"))
    .send();
}

#[test]
fn verify_directory_idempotent() {
  let server = TestServer::new();

  let directory = Directory::new();
  let (deco, hash) = directory.deco();
  server.write_file(&deco);

  server.post(format!("/api/directory/{hash}")).send();
  server.post(format!("/api/directory/{hash}")).send();

  server
    .get(format!("/directory/{hash}"))
    .assert_page(DirectoryHtml { directory, hash })
    .send();
}

#[test]
fn verify_directory_metadata_decode_error() {
  let server = TestServer::new();

  let junk = b"foo";
  server.write_file(junk);

  let (deco, hash) = Directory::new()
    .insert_file(Metadata::DECO_FILENAME, junk)
    .deco();
  let fingerprint = Fingerprint(hash);
  server.write_file(&deco);

  server
    .post(format!("/api/directory/{hash}"))
    .status(StatusCode::BAD_REQUEST)
    .assert_body(format!(
      "failed to decode metadata for package {fingerprint}"
    ))
    .send();
}

#[test]
fn verify_directory_metadata_references_missing_file() {
  let server = TestServer::new();

  let metadata = Metadata {
    artwork: Some(Image::test("cover.png")),
    ..default()
  }
  .encode_to_vec();
  server.write_file(&metadata);

  let (deco, hash) = Directory::new()
    .insert_file(Metadata::DECO_FILENAME, &metadata)
    .deco();
  let fingerprint = Fingerprint(hash);
  server.write_file(&deco);

  server
    .post(format!("/api/directory/{hash}"))
    .status(StatusCode::BAD_REQUEST)
    .assert_body(format!(
      "package {fingerprint} metadata references missing file `cover.png`"
    ))
    .send();
}

#[test]
fn verify_directory_metadata_references_present_file() {
  let server = TestServer::new();

  let artwork = b"artwork";
  server.write_file(artwork);

  let metadata = Metadata {
    artwork: Some(Image::test("cover.png")),
    ..default()
  }
  .encode_to_vec();
  server.write_file(&metadata);

  let (deco, hash) = Directory::new()
    .insert_file("cover.png", artwork)
    .insert_file(Metadata::DECO_FILENAME, &metadata)
    .deco();
  server.write_file(&deco);

  server.post(format!("/api/directory/{hash}")).send();
}

#[test]
fn verify_directory_metadata_text_invalid_utf8() {
  let server = TestServer::new();

  server.write_file(&[0x80]);

  let metadata = Metadata {
    media: Some(Media::Text {
      items: vec![Item::test("foo.md")],
    }),
    ..default()
  }
  .encode_to_vec();
  server.write_file(&metadata);

  let (deco, hash) = Directory::new()
    .insert_file(Metadata::DECO_FILENAME, &metadata)
    .insert_file("foo.md", &[0x80])
    .deco();
  let fingerprint = Fingerprint(hash);
  server.write_file(&deco);

  server
    .post(format!("/api/directory/{hash}"))
    .status(StatusCode::BAD_REQUEST)
    .assert_body(format!(
      "package {fingerprint} text file `foo.md` is not valid UTF-8"
    ))
    .send();
}

#[test]
fn verify_directory_missing_file() {
  let server = TestServer::new();

  let missing = b"foo";

  let (deco, hash) = Directory::new().insert_file("foo", missing).deco();
  server.write_file(&deco);

  server
    .post(format!("/api/directory/{hash}"))
    .status(StatusCode::BAD_REQUEST)
    .assert_body(format!(
      "directory {hash} references missing file entry `foo` with hash {}",
      Hash::bytes(missing),
    ))
    .send();
}

#[test]
fn verify_directory_missing_subdirectory() {
  let server = TestServer::new();

  let child = Directory::new();
  let (_, child_hash) = child.deco();

  let (parent_deco, parent_hash) = Directory::new().insert_directory("child", &child).deco();
  server.write_file(&parent_deco);

  server
    .post(format!("/api/directory/{parent_hash}"))
    .status(StatusCode::BAD_REQUEST)
    .assert_body(format!(
      "directory {parent_hash} references missing directory entry `child` with hash {child_hash}"
    ))
    .send();
}

#[test]
fn verify_directory_rejects_missing_auth_header() {
  let admin = PrivateKey::generate();
  let server = TestServer::builder()
    .write_config(WriteConfig::Admin {
      domain: "filepack.example".parse().unwrap(),
      key: admin.public_key(),
    })
    .build();

  let hash = Hash::bytes(b"foo");

  server
    .post(format!("/api/directory/{hash}"))
    .status(StatusCode::UNAUTHORIZED)
    .assert_body("missing authorization header")
    .send();
}

#[test]
fn verify_directory_rejects_reserved_filename() {
  let server = TestServer::new();

  let (deco, hash) = Directory::new()
    .insert_file("manifest.filepack", b"foo")
    .deco();
  server.write_file(&deco);

  server
    .post(format!("/api/directory/{hash}"))
    .status(StatusCode::BAD_REQUEST)
    .assert_body(format!(
      "directory {hash} contains reserved filename `manifest.filepack`"
    ))
    .send();
}

#[test]
fn verify_directory_rejects_web_packages_unless_unstable() {
  let server = TestServer::new();

  let metadata = Metadata {
    media: Some(Media::Web),
    ..default()
  }
  .encode_to_vec();
  server.write_file(&metadata);

  let (deco, hash) = Directory::new()
    .insert_file(Metadata::DECO_FILENAME, &metadata)
    .deco();
  let fingerprint = Fingerprint(hash);
  server.write_file(&deco);

  server
    .post(format!("/api/directory/{hash}"))
    .status(StatusCode::BAD_REQUEST)
    .assert_body(format!(
      "package {fingerprint} uses unstable feature `web-packages`"
    ))
    .send();
}

#[test]
fn verify_directory_subdirectory_totals_mismatch() {
  let server = TestServer::new();

  let child = Directory::new();
  let (child_deco, child_hash) = child.deco();
  server.write_file(&child_deco);

  server.post(format!("/api/directory/{child_hash}")).send();

  let (parent_deco, parent_hash) = Directory::new()
    .insert_entry(
      "child",
      Entry::directory(
        child_hash,
        child_deco.len().into_u64(),
        Totals {
          directories: 0,
          directory_size: 0,
          file_size: 0,
          files: 1,
        },
      ),
    )
    .deco();
  server.write_file(&parent_deco);

  server
    .post(format!("/api/directory/{parent_hash}"))
    .status(StatusCode::BAD_REQUEST)
    .assert_body(format!(
      "directory {parent_hash} entry `child` totals error: totals mismatch, found 0 bytes in 0 \
      files and 0 bytes in 0 directories but expected 0 bytes in 1 file and 0 bytes in 0 \
      directories"
    ))
    .send();
}

#[test]
fn verify_directory_succeeds() {
  let server = TestServer::new();

  let file = b"foo";
  server.write_file(file);

  let mut child = Directory::new();
  let (child_deco, child_hash) = child.insert_file("foo", file).deco();

  server.write_file(&child_deco);

  server.post(format!("/api/directory/{child_hash}")).send();

  server
    .get(format!("/directory/{child_hash}"))
    .assert_page(DirectoryHtml {
      directory: child.clone(),
      hash: child_hash,
    })
    .send();

  let mut parent = Directory::new();
  parent.insert_directory("child", &child);

  let (parent_deco, parent_hash) = parent.deco();
  server.write_file(&parent_deco);

  server.post(format!("/api/directory/{parent_hash}")).send();

  server
    .get(format!("/directory/{parent_hash}"))
    .assert_page(DirectoryHtml {
      directory: parent,
      hash: parent_hash,
    })
    .send();
}

#[test]
fn verify_directory_totals_overflow() {
  let server = TestServer::new();

  let file = Hash::bytes(b"foo");

  let mut directory = Directory::new();
  directory
    .insert_entry("bar", Entry::file(file, u64::MAX))
    .insert_entry("baz", Entry::file(file, 1));

  let (deco, hash) = directory.deco();
  server.write_file(&deco);

  server
    .post(format!("/api/directory/{hash}"))
    .status(StatusCode::BAD_REQUEST)
    .assert_body(format!("directory {hash} totals error"))
    .send();
}

#[test]
fn verify_directory_unverified_subdirectory() {
  let server = TestServer::new();

  let child = Directory::new();
  let (child_deco, child_hash) = child.deco();
  server.write_file(&child_deco);

  let (parent_deco, parent_hash) = Directory::new().insert_directory("child", &child).deco();
  server.write_file(&parent_deco);

  server
    .post(format!("/api/directory/{parent_hash}"))
    .status(StatusCode::BAD_REQUEST)
    .assert_body(format!(
      "directory {parent_hash} references unverified subdirectory {child_hash}"
    ))
    .send();
}

#[test]
fn verify_package_assigns_numbers() {
  let server = TestServer::new();

  let foo = PackageBuilder::new().file("foo", b"foo").upload(&server);

  server.publish(foo, 2);

  let bar = PackageBuilder::new().file("bar", b"bar").upload(&server);

  server.publish(bar, 4);

  let revision = server.publish(foo, 5);

  server
    .post(format!("/api/revision/{revision}"))
    .body(
      api::revision::post::Request {
        mode: api::revision::post::Mode::Replace { number: 1 },
      }
      .encode_to_vec(),
    )
    .assert_body(api::revision::post::Response { number: 1 }.encode_to_vec())
    .send();
}

#[test]
fn verify_package_replace() {
  let server = TestServer::new();

  let foo = PackageBuilder::new().file("foo", b"foo");
  let (foo_deco, foo_hash) = foo.directory().deco();
  let foo = foo.upload(&server);

  let bar = PackageBuilder::new().file("bar", b"bar");
  let directory = bar.directory();
  let bar = Fingerprint(bar.root.upload(&server));

  server.post(format!("/api/package/{bar}")).send();

  let revision = server.write_revision(bar, None);

  server
    .post(format!("/api/revision/{revision}"))
    .body(
      api::revision::post::Request {
        mode: api::revision::post::Mode::Replace { number: 1 },
      }
      .encode_to_vec(),
    )
    .assert_body(api::revision::post::Response { number: 1 }.encode_to_vec())
    .send();

  server
    .get("/package/1")
    .assert_page(PackageHtml {
      directory,
      fingerprint: bar,
      identifier: PackageIdentifier::Number(1),
      number: Some(1),
      revision: Some(revision),
      revisions: Some(1),
      totals: Totals {
        directories: 0,
        directory_size: 0,
        file_size: 3,
        files: 1,
      },
      ..default()
    })
    .send();

  server
    .get("/api/packages")
    .assert_body(
      api::packages::Response {
        packages: BTreeSet::from([foo, bar]).into(),
      }
      .encode_to_vec(),
    )
    .send();

  let revision = foo.revision();

  let revision_hash = revision.hash();

  server
    .post("/api/gc")
    .assert_body(
      api::gc::Response {
        bytes: foo_deco.len().into_u64() + 3 + revision.encode_to_vec().len().into_u64(),
        directories: BTreeSet::from([foo_hash]).into(),
        files: BTreeSet::from([foo_hash, Hash::bytes(b"foo"), revision_hash.into()]).into(),
        packages: BTreeSet::from([foo]).into(),
        revisions: BTreeSet::from([revision_hash]).into(),
        signatures: SortedSet::default(),
      }
      .encode_to_vec(),
    )
    .send();

  server
    .get(format!("/package/{foo}"))
    .assert_error(
      StatusCode::NOT_FOUND,
      ServerError::PackageFingerprintNotFound { fingerprint: foo },
    )
    .send();

  server
    .get("/api/packages")
    .assert_body(
      api::packages::Response {
        packages: BTreeSet::from([bar]).into(),
      }
      .encode_to_vec(),
    )
    .send();
}

#[test]
fn verify_package_replace_not_found() {
  let server = TestServer::new();

  let package = PackageBuilder::new().file("foo", b"foo");
  let fingerprint = Fingerprint(package.root.upload(&server));

  server.post(format!("/api/package/{fingerprint}")).send();

  let revision = server.write_revision(fingerprint, None);

  server
    .post(format!("/api/revision/{revision}"))
    .body(
      api::revision::post::Request {
        mode: api::revision::post::Mode::Replace { number: 99 },
      }
      .encode_to_vec(),
    )
    .status(StatusCode::NOT_FOUND)
    .assert_body("package number 99 not found")
    .send();
}

#[test]
fn verify_package_replace_shares_head() {
  let server = TestServer::new();

  let foo = PackageBuilder::new().upload(&server);
  let revision = server.write_revision(foo, None);

  PackageBuilder::new().file("bar", b"bar").upload(&server);

  server
    .post(format!("/api/revision/{revision}"))
    .body(
      api::revision::post::Request {
        mode: api::revision::post::Mode::Replace { number: 2 },
      }
      .encode_to_vec(),
    )
    .assert_body(api::revision::post::Response { number: 2 }.encode_to_vec())
    .send();

  for number in 1..=2 {
    server
      .get(format!("/api/number/{number}"))
      .assert_body(
        api::number::Response {
          package: foo,
          revision,
        }
        .encode_to_vec(),
      )
      .send();
  }
}

#[test]
fn verify_package_replace_with_history() {
  let server = TestServer::new();

  let foo = PackageBuilder::new().file("foo", b"foo").upload(&server);
  let root = server.write_revision(foo, None);

  let bar = PackageBuilder::new().file("bar", b"bar");
  let bar = Fingerprint(bar.root.upload(&server));
  server.post(format!("/api/package/{bar}")).send();

  let head = server.write_revision(bar, Some(root));

  server
    .post(format!("/api/revision/{head}"))
    .body(
      api::revision::post::Request {
        mode: api::revision::post::Mode::Update { number: 1 },
      }
      .encode_to_vec(),
    )
    .assert_body(api::revision::post::Response { number: 1 }.encode_to_vec())
    .send();

  PackageBuilder::new().file("baz", b"baz").upload(&server);

  server
    .post(format!("/api/revision/{head}"))
    .body(
      api::revision::post::Request {
        mode: api::revision::post::Mode::Replace { number: 2 },
      }
      .encode_to_vec(),
    )
    .assert_body(api::revision::post::Response { number: 2 }.encode_to_vec())
    .send();

  server
    .get("/api/number/2")
    .assert_body(
      api::number::Response {
        package: bar,
        revision: head,
      }
      .encode_to_vec(),
    )
    .send();
}

#[test]
fn verify_package_reuses_revision() {
  let server = TestServer::new();

  let fingerprint = PackageBuilder::new().file("foo", b"foo").upload(&server);

  let revision = fingerprint.revision().hash();

  server.delete("/api/number/1").send();

  server.publish(fingerprint, 2);

  server.assert_file(revision.into());

  server.assert_incoming_empty();

  assert_eq!(
    fs::read_dir(server.data_dir.join("files")).unwrap().count(),
    3,
  );
}

#[test]
fn verify_package_unverified() {
  let server = TestServer::new();

  let (deco, hash) = Directory::new().deco();
  let fingerprint = Fingerprint(hash);
  server.write_file(&deco);

  server
    .post(format!("/api/package/{fingerprint}"))
    .status(StatusCode::BAD_REQUEST)
    .assert_body(format!(
      "package {fingerprint} root directory is unverified"
    ))
    .send();
}

#[test]
fn verify_revision_decode_error() {
  let server = TestServer::new();

  let junk = b"foo";
  server.write_file(junk);

  let revision = RevisionHash::from(Hash::bytes(junk));

  server
    .post(format!("/api/revision/{revision}"))
    .body(
      api::revision::post::Request {
        mode: api::revision::post::Mode::New,
      }
      .encode_to_vec(),
    )
    .status(StatusCode::BAD_REQUEST)
    .assert_body(format!("failed to decode revision {revision}"))
    .send();
}

#[test]
fn verify_revision_not_found() {
  let server = TestServer::new();

  let revision = RevisionHash::from(Hash::bytes(b"foo"));

  server
    .post(format!("/api/revision/{revision}"))
    .body(
      api::revision::post::Request {
        mode: api::revision::post::Mode::New,
      }
      .encode_to_vec(),
    )
    .status(StatusCode::NOT_FOUND)
    .assert_body(format!("file with hash {} not found", Hash::from(revision)))
    .send();
}

#[test]
fn verify_revision_package_unverified() {
  let server = TestServer::new();

  let fingerprint = PackageBuilder::new().fingerprint();

  let revision = server.write_revision(fingerprint, None);

  server
    .post(format!("/api/revision/{revision}"))
    .body(
      api::revision::post::Request {
        mode: api::revision::post::Mode::New,
      }
      .encode_to_vec(),
    )
    .status(StatusCode::BAD_REQUEST)
    .assert_body(format!("package {fingerprint} is unverified"))
    .send();
}

#[test]
fn verify_revision_parent_not_found() {
  let server = TestServer::new();

  let package = PackageBuilder::new().file("foo", b"foo");
  let fingerprint = Fingerprint(package.root.upload(&server));
  server.post(format!("/api/package/{fingerprint}")).send();

  let parent = RevisionHash::from(Hash::bytes(b"bar"));

  let revision = server.write_revision(fingerprint, Some(parent));

  server
    .post(format!("/api/revision/{revision}"))
    .body(
      api::revision::post::Request {
        mode: api::revision::post::Mode::New,
      }
      .encode_to_vec(),
    )
    .status(StatusCode::BAD_REQUEST)
    .assert_body(format!(
      "revision {revision} references unknown parent revision {parent}"
    ))
    .send();
}

#[test]
fn verify_revision_parent_unexpected() {
  let server = TestServer::new();

  let foo = PackageBuilder::new().file("foo", b"foo").upload(&server);
  let parent = server.write_revision(foo, None);

  let bar = PackageBuilder::new().file("bar", b"bar");
  let bar = Fingerprint(bar.root.upload(&server));
  server.post(format!("/api/package/{bar}")).send();

  let revision = server.write_revision(bar, Some(parent));

  server
    .post(format!("/api/revision/{revision}"))
    .body(
      api::revision::post::Request {
        mode: api::revision::post::Mode::New,
      }
      .encode_to_vec(),
    )
    .status(StatusCode::BAD_REQUEST)
    .assert_body(format!("revision {revision} has parent revision {parent}"))
    .send();
}

#[test]
fn verify_revision_replace_forbidden() {
  let server = TestServer::new();

  let foo = PackageBuilder::new().file("foo", b"foo");
  let foo = Fingerprint(foo.root.upload(&server));
  server.post(format!("/api/package/{foo}")).send();
  let foo = server.write_revision(foo, None);

  let bar = PackageBuilder::new().file("bar", b"bar");
  let bar = Fingerprint(bar.root.upload(&server));
  server.post(format!("/api/package/{bar}")).send();
  let bar = server.write_revision(bar, None);

  let verify = |revision, mode, user| {
    server.server.verify_revision(
      revision,
      api::revision::post::Request { mode },
      Principal::User(User(user)),
    )
  };

  assert_eq!(verify(foo, api::revision::post::Mode::New, 1).unwrap(), 1);

  assert_eq!(
    verify(bar, api::revision::post::Mode::Replace { number: 1 }, 1).unwrap(),
    1,
  );

  assert_matches!(
    verify(foo, api::revision::post::Mode::Replace { number: 1 }, 2),
    Err(ServerError::PackageNumberNotOwned { number: 1 }),
  );
}

#[test]
fn verify_revision_update() {
  let server = TestServer::new();

  let foo = PackageBuilder::new().file("foo", b"foo").upload(&server);
  let head = server.write_revision(foo, None);

  let bar = PackageBuilder::new().file("bar", b"bar");
  let bar = Fingerprint(bar.root.upload(&server));
  server.post(format!("/api/package/{bar}")).send();

  let revision = server.write_revision(bar, Some(head));

  for _ in 0..2 {
    server
      .post(format!("/api/revision/{revision}"))
      .body(
        api::revision::post::Request {
          mode: api::revision::post::Mode::Update { number: 1 },
        }
        .encode_to_vec(),
      )
      .assert_body(api::revision::post::Response { number: 1 }.encode_to_vec())
      .send();
  }

  server
    .get("/api/number/1")
    .assert_body(
      api::number::Response {
        package: bar,
        revision,
      }
      .encode_to_vec(),
    )
    .send();

  server
    .get(format!("/api/revision/{head}"))
    .assert_body(
      api::revision::get::Response {
        numbers: SortedSet::default(),
        signatures: SortedSet::default(),
      }
      .encode_to_vec(),
    )
    .send();

  server
    .post("/api/gc")
    .assert_body(api::gc::Response::default().encode_to_vec())
    .send();

  server.get(format!("/package/{foo}")).ignore_body().send();
}

#[test]
fn verify_revision_update_conflict() {
  let server = TestServer::new();

  let foo = PackageBuilder::new().file("foo", b"foo").upload(&server);
  let head = server.write_revision(foo, None);

  let bar = PackageBuilder::new().file("bar", b"bar").upload(&server);
  let parent = server.write_revision(bar, None);

  let baz = PackageBuilder::new().file("baz", b"baz");
  let baz = Fingerprint(baz.root.upload(&server));
  server.post(format!("/api/package/{baz}")).send();

  let revision = server.write_revision(baz, Some(parent));

  server
    .post(format!("/api/revision/{revision}"))
    .body(
      api::revision::post::Request {
        mode: api::revision::post::Mode::Update { number: 1 },
      }
      .encode_to_vec(),
    )
    .status(StatusCode::CONFLICT)
    .assert_body(format!(
      "package number 1 is at revision {head} but revision's parent is {parent}"
    ))
    .send();
}

#[test]
fn verify_revision_update_forbidden() {
  let server = TestServer::new();

  let foo = PackageBuilder::new().file("foo", b"foo");
  let foo = Fingerprint(foo.root.upload(&server));
  server.post(format!("/api/package/{foo}")).send();
  let head = server.write_revision(foo, None);

  let bar = PackageBuilder::new().file("bar", b"bar");
  let bar = Fingerprint(bar.root.upload(&server));
  server.post(format!("/api/package/{bar}")).send();
  let revision = server.write_revision(bar, Some(head));

  let verify = |revision, mode, user| {
    server.server.verify_revision(
      revision,
      api::revision::post::Request { mode },
      Principal::User(User(user)),
    )
  };

  assert_eq!(verify(head, api::revision::post::Mode::New, 1).unwrap(), 1);

  assert_eq!(
    verify(revision, api::revision::post::Mode::Update { number: 1 }, 1).unwrap(),
    1,
  );

  assert_matches!(
    verify(revision, api::revision::post::Mode::Update { number: 1 }, 2),
    Err(ServerError::PackageNumberNotOwned { number: 1 }),
  );
}

#[test]
fn verify_revision_update_merge() {
  let server = TestServer::new();

  let foo = PackageBuilder::new().file("foo", b"foo").upload(&server);
  let a = server.write_revision(foo, None);

  let bar = PackageBuilder::new().file("bar", b"bar").upload(&server);
  let b = server.write_revision(bar, None);

  let baz = PackageBuilder::new().file("baz", b"baz");
  let baz = Fingerprint(baz.root.upload(&server));
  server.post(format!("/api/package/{baz}")).send();

  let merge = server.write_revision(baz, [a, b]);

  server
    .post(format!("/api/revision/{merge}"))
    .body(
      api::revision::post::Request {
        mode: api::revision::post::Mode::Update { number: 1 },
      }
      .encode_to_vec(),
    )
    .assert_body(api::revision::post::Response { number: 1 }.encode_to_vec())
    .send();

  server
    .get("/package/1/history")
    .assert_page(HistoryHtml {
      fingerprint: baz,
      identifier: RevisionIdentifier::Number(1),
      metadata: None,
      revisions: vec![(merge, BTreeSet::new()), (a, BTreeSet::new())],
    })
    .send();
}

#[test]
fn verify_revision_update_merge_conflict() {
  let server = TestServer::new();

  let foo = PackageBuilder::new().file("foo", b"foo").upload(&server);
  let a = server.write_revision(foo, None);

  let bar = PackageBuilder::new().file("bar", b"bar").upload(&server);
  let b = server.write_revision(bar, None);

  let baz = PackageBuilder::new().file("baz", b"baz");
  let baz = Fingerprint(baz.root.upload(&server));
  server.post(format!("/api/package/{baz}")).send();

  let merge = server.write_revision(baz, [b, a]);

  server
    .post(format!("/api/revision/{merge}"))
    .body(
      api::revision::post::Request {
        mode: api::revision::post::Mode::Update { number: 1 },
      }
      .encode_to_vec(),
    )
    .status(StatusCode::CONFLICT)
    .assert_body(format!(
      "package number 1 is at revision {a} but revision's parent is {b}"
    ))
    .send();
}

#[test]
fn verify_revision_update_not_found() {
  let server = TestServer::new();

  let fingerprint = PackageBuilder::new().file("foo", b"foo").upload(&server);

  let revision = server.write_revision(fingerprint, None);

  server
    .post(format!("/api/revision/{revision}"))
    .body(
      api::revision::post::Request {
        mode: api::revision::post::Mode::Update { number: 99 },
      }
      .encode_to_vec(),
    )
    .status(StatusCode::NOT_FOUND)
    .assert_body("package number 99 not found")
    .send();
}

#[test]
fn verify_revision_update_parent_missing() {
  let server = TestServer::new();

  let foo = PackageBuilder::new().file("foo", b"foo").upload(&server);
  let head = server.write_revision(foo, None);

  let bar = PackageBuilder::new().file("bar", b"bar");
  let bar = Fingerprint(bar.root.upload(&server));
  server.post(format!("/api/package/{bar}")).send();

  let revision = server.write_revision(bar, None);

  server
    .post(format!("/api/revision/{revision}"))
    .body(
      api::revision::post::Request {
        mode: api::revision::post::Mode::Update { number: 1 },
      }
      .encode_to_vec(),
    )
    .status(StatusCode::BAD_REQUEST)
    .assert_body(format!(
      "revision {revision} has no parent but package number 1 is at revision {head}"
    ))
    .send();
}

#[test]
fn verify_signature_decode_error() {
  let server = TestServer::new();

  let junk = b"foo";
  server.write_file(junk);

  let hash = Hash::bytes(junk);

  server
    .post(format!("/api/signature/{hash}"))
    .status(StatusCode::BAD_REQUEST)
    .assert_body(format!("failed to decode signature {hash}"))
    .send();
}

#[test]
fn verify_signature_invalid() {
  let server = TestServer::new();

  let fingerprint = PackageBuilder::new().file("foo", b"foo").upload(&server);

  let signature = Signature::new(
    PrivateKey::zero().public_key(),
    fingerprint.revision().hash(),
    ed25519_dalek::Signature::from_bytes(&[0; ed25519_dalek::SIGNATURE_LENGTH]).into(),
  )
  .encode_to_vec();

  server.write_file(&signature);

  let hash = Hash::bytes(&signature);

  server
    .post(format!("/api/signature/{hash}"))
    .status(StatusCode::BAD_REQUEST)
    .assert_body(format!("signature {hash} is invalid"))
    .send();
}

#[test]
fn verify_signature_keeps_first_signature_for_key() {
  let server = TestServer::new();

  let revision = PackageBuilder::new()
    .file("foo", b"foo")
    .upload(&server)
    .revision()
    .hash();

  let first = server.sign(revision);

  let key = PrivateKey::zero();

  let mut expanded = ed25519_dalek::hazmat::ExpandedSecretKey::from(&key.inner_secret().to_bytes());

  expanded.hash_prefix[0] ^= 1;

  let second = Signature::new(
    key.public_key(),
    revision,
    ed25519_dalek::hazmat::raw_sign::<ed25519_dalek::Sha512>(
      &expanded,
      revision.digest().as_bytes(),
      &key.public_key().inner(),
    )
    .into(),
  )
  .encode_to_vec();

  server.write_file(&second);

  let second = Hash::bytes(&second);

  assert_ne!(first, second);

  for signature in [first, second] {
    server.post(format!("/api/signature/{signature}")).send();
  }

  server
    .get(format!("/api/revision/{revision}"))
    .assert_body(
      api::revision::get::Response {
        numbers: BTreeSet::from([1]).into(),
        signatures: BTreeSet::from([first]).into(),
      }
      .encode_to_vec(),
    )
    .send();
}

#[test]
fn verify_signature_not_found() {
  let hash = Hash::bytes(b"foo");

  TestServer::new()
    .post(format!("/api/signature/{hash}"))
    .status(StatusCode::NOT_FOUND)
    .assert_body(format!("file with hash {hash} not found"))
    .send();
}

#[test]
fn verify_signature_rejects_missing_auth_header() {
  let admin = PrivateKey::generate();
  let server = TestServer::builder()
    .write_config(WriteConfig::Admin {
      domain: "filepack.example".parse().unwrap(),
      key: admin.public_key(),
    })
    .build();

  let hash = Hash::bytes(b"foo");

  server
    .post(format!("/api/signature/{hash}"))
    .status(StatusCode::UNAUTHORIZED)
    .assert_body("missing authorization header")
    .send();
}

#[test]
fn verify_signature_revision_unverified() {
  let server = TestServer::new();

  let revision = RevisionHash::from(Hash::bytes(b"foo"));

  let hash = server.sign(revision);

  server
    .post(format!("/api/signature/{hash}"))
    .status(StatusCode::BAD_REQUEST)
    .assert_body(format!(
      "signature {hash} references unverified revision {revision}"
    ))
    .send();
}

#[test]
fn verify_signature_succeeds() {
  let server = TestServer::new();

  let foo = PackageBuilder::new()
    .file("foo", b"foo")
    .upload(&server)
    .revision()
    .hash();

  let bar = PackageBuilder::new()
    .file("bar", b"bar")
    .upload(&server)
    .revision()
    .hash();

  for (number, revision) in (1..).zip([foo, bar]) {
    let signature = server.sign(revision);

    for _ in 0..2 {
      server.post(format!("/api/signature/{signature}")).send();
    }

    server
      .get(format!("/api/revision/{revision}"))
      .assert_body(
        api::revision::get::Response {
          numbers: BTreeSet::from([number]).into(),
          signatures: BTreeSet::from([signature]).into(),
        }
        .encode_to_vec(),
      )
      .send();
  }
}
