use {
  self::{
    account_key_form::AccountKeyForm, admin::Admin, authenticated::Authenticated,
    deco_request::DecoRequest, deco_response::DecoResponse, error_chain::ErrorChain,
    form_request::FormRequest, host_port::HostPort, json_response::JsonResponse,
    logged_out::LoggedOut, login_form::LoginForm, logout_redirect::LogoutRedirect,
    packages_query::PackagesQuery, page_error::PageError, public::Public,
    public_routes::PublicRoutes, read_config::ReadConfig, redirect_config::RedirectConfig,
    redirect_destination::RedirectDestination, register_form::RegisterForm, scheme::Scheme,
    secure::Secure, session_redirect::SessionRedirect, spawn_config::SpawnConfig,
    static_asset::StaticAsset, write_config::WriteConfig,
  },
  super::*,
  axum::{
    Router, body,
    extract::{MatchedPath, Path, Query, Request},
    http::{HeaderValue, Method, Uri, request::Parts},
    middleware::{self, Next},
    response::{IntoResponse, Redirect, Response},
    routing::get,
  },
  axum_extra::headers::HeaderMapExt,
  axum_server::Handle,
  futures_util::stream,
  hyper_util::rt::TokioTimer,
  rustls_acme::{
    AcmeConfig, EventOk, acme::LETS_ENCRYPT_PRODUCTION_DIRECTORY, axum::AxumAcceptor,
    caches::DirCache,
  },
  server::{Login, MediaItemResource, Mount, Principal, Resolved, Resource},
  templates::{
    AccountHtml, CopyrightHtml, DirectoryHtml, ErrorHtml, FilesHtml, HistoryHtml, HomeHtml,
    ItemHtml, KeyHtml, LoginHtml, MediaHtml, PackageHtml, PackageTextHtml, PackagesHtml,
    ProfileHtml, RegisterHtml,
  },
  tokio::{net::TcpListener, runtime, task::block_in_place},
  tower_http::set_header::SetResponseHeaderLayer,
};

pub(crate) use self::server_config::ServerConfig;

mod account_key_form;
mod admin;
mod authenticated;
mod deco_request;
mod deco_response;
mod error_chain;
mod form_request;
mod host_port;
mod json_response;
mod logged_out;
mod login_form;
mod logout_redirect;
mod packages_query;
mod page_error;
mod public;
mod public_routes;
mod read_config;
mod redirect_config;
mod redirect_destination;
mod register_form;
pub(crate) mod route;
mod scheme;
mod secure;
mod server_config;
mod session_redirect;
mod spawn_config;
mod static_asset;
#[cfg(test)]
mod tests;
mod write_config;

const CROSS_ORIGIN_RESOURCE_POLICY: HeaderName =
  HeaderName::from_static("cross-origin-resource-policy");
const SEC_FETCH_MODE: HeaderName = HeaderName::from_static("sec-fetch-mode");
const SEC_FETCH_SITE: HeaderName = HeaderName::from_static("sec-fetch-site");

static THREAD_COUNTER: AtomicU64 = AtomicU64::new(0);

type HostPortExtension = Extension<HostPort>;
type PageResult<T> = Result<PageHtml<T>, PageError>;
type PublicRoutesExtension = Extension<Arc<PublicRoutes>>;
type ReadConfigExtension = Extension<Arc<ReadConfig>>;
type RedirectConfigExtension = Extension<Arc<RedirectConfig>>;
type SchemeExtension = Extension<Scheme>;
type ServerConfigExtension = Extension<Arc<ServerConfig>>;
type ServerExtension = Extension<Arc<Server>>;

#[derive(Debug, Parser, PartialEq)]
pub(crate) struct Serve {
  #[arg(
    help = "Store ACME TLS certificates in <PATH>",
    long,
    value_hint = ValueHint::DirPath,
    value_name = "PATH",
  )]
  acme_cache: Option<Utf8PathBuf>,
  #[arg(
    help = "Provide ACME contact <CONTACT>, email addresses must include `mailto:` prefix",
    long,
    value_name = "CONTACT"
  )]
  acme_contact: Vec<String>,
  #[arg(
    default_value = LETS_ENCRYPT_PRODUCTION_DIRECTORY,
    env = "FILEPACK_ACME_DIRECTORY",
    help = "Request ACME TLS certificates from <DIRECTORY>",
    long,
    value_name = "DIRECTORY",
  )]
  acme_directory: Url,
  #[arg(
    default_value = "127.0.0.1",
    help = "Listen on <ADDRESS> for incoming requests",
    long
  )]
  address: IpAddr,
  #[arg(
    help = "Admin public key or key name",
    long,
    requires = "domain",
    value_name = "KEY"
  )]
  admin_key: Option<KeyIdentifier>,
  #[arg(
    help = "Display copyright notice at <PATH>",
    long,
    value_hint = ValueHint::FilePath,
    value_name = "PATH",
  )]
  copyright: Option<Utf8PathBuf>,
  #[arg(
    help = "Use <DOMAIN> as canonical domain: request ACME TLS certificates for it, accept \
            authentication tokens scoped to it, and redirect to it",
    long,
    value_name = "DOMAIN"
  )]
  domain: Option<Domain>,
  #[arg(help = "Serve HTTP traffic", long)]
  http: bool,
  #[arg(
    help = "Listen on <PORT> for incoming HTTP requests [default: 80]",
    long,
    value_name = "PORT"
  )]
  http_port: Option<u16>,
  #[arg(help = "Serve HTTPS traffic", long, requires = "domain")]
  https: bool,
  #[arg(
    help = "Listen on <PORT> for incoming HTTPS requests [default: 443]",
    long,
    requires = "domain",
    value_name = "PORT"
  )]
  https_port: Option<u16>,
  #[arg(
    help = "Mount web package <PACKAGE>. <PACKAGE> may be a fingerprint, revision hash, or number. \
            Mounted packages are served under `/mount` by fingerprint, revision hash, and number, \
            as well as directly under `/<NAME>/` if `<NAME>` is supplied. Mounted packages are \
            unsandboxed and served with the server origin. Make sure you understand the \
            consequences of this and only mount packages you trust",
    long = "mount",
    value_name = "PACKAGE[:NAME]"
  )]
  mounts: Vec<Mount>,
  #[arg(
    help = "Require authorization for all requests",
    long,
    requires = "admin_key"
  )]
  private: bool,
  #[arg(
    help = "Write listening port to <ADDRESS>",
    long,
    value_name = "ADDRESS"
  )]
  ready_address: Option<SocketAddr>,
  #[arg(help = "Redirect HTTP to HTTPS", long, requires = "domain")]
  redirect_http_to_https: bool,
  #[arg(
    help = "Redirect requests for <DOMAIN> to the canonical domain, and request ACME TLS \
            certificates for it",
    long = "redirect",
    requires = "domain",
    value_name = "DOMAIN"
  )]
  redirects: Vec<Domain>,
  #[arg(
    conflicts_with = "admin_key",
    help = "Allow unauthenticated writes",
    long
  )]
  unrestricted_writes: bool,
}

pub(crate) type Input = ();

pub(crate) type Output = ();

impl Serve {
  fn acceptor(&self, acme_cache: Utf8PathBuf) -> Result<AxumAcceptor> {
    install_default_crypto_provider()?;

    let config = AcmeConfig::new(self.domains().iter().map(Domain::as_str))
      .contact(&self.acme_contact)
      .cache_option(Some(DirCache::new(acme_cache)))
      .directory(&self.acme_directory);

    let mut state = config.state();

    let mut server_config = rustls::ServerConfig::builder()
      .with_no_client_auth()
      .with_cert_resolver(state.resolver());

    server_config.alpn_protocols = vec!["h2".into(), "http/1.1".into()];

    let acceptor = state.axum_acceptor(Arc::new(server_config));

    tokio::spawn(async move {
      while let Some(result) = state.next().await {
        match result {
          Ok(event) => {
            let event = match event {
              EventOk::AccountCacheStore => "cached new account credentials",
              EventOk::CertCacheStore => "cached new certificate",
              EventOk::DeployedCachedCert => "deployed cached certificate",
              EventOk::DeployedNewCert => "deployed new certificate",
            };
            tracing::info!("ACME event: {event}");
          }
          Err(err) => tracing::error!("ACME error: {err}"),
        }
      }
    });

    Ok(acceptor)
  }

  async fn api_fallback() -> ServerError {
    ServerError::ApiEndpointNotFound
  }

  async fn api_version_layer(request: Request, next: Next) -> Response {
    let version = if let Some(value) = request.headers().get(API_VERSION_HEADER) {
      let Some(version) = value
        .to_str()
        .ok()
        .and_then(|value| parse_number::<u64>(value).ok())
      else {
        return ServerError::ApiVersionMalformed {
          value: value.as_bytes().escape_ascii().to_string(),
        }
        .into_response();
      };
      version
    } else {
      0
    };

    if version != API_VERSION {
      return ServerError::ApiVersionUnsupported { version }.into_response();
    }

    next.run(request).await
  }

  async fn authorize(
    domain: &Domain,
    key: PublicKey,
    public_routes: &PublicRoutes,
    parts: &mut Parts,
  ) -> ServerResult {
    if parts
      .extensions
      .get::<MatchedPath>()
      .is_some_and(|path| public_routes.is_public(path))
      || parts
        .uri
        .path()
        .strip_prefix('/')
        .is_some_and(|segment| segment.parse::<Invite>().is_ok())
    {
      return Ok(());
    }

    if matches!(parts.method, Method::GET | Method::HEAD)
      && parts.extensions.get::<Login>().is_some()
    {
      return Ok(());
    }

    Authenticated::principal(parts, domain, key).await?;

    Ok(())
  }

  fn canonical(&self) -> &Domain {
    self.domain.as_ref().unwrap()
  }

  async fn cross_origin_layer(
    host_port: HostPortExtension,
    scheme: SchemeExtension,
    request: Request,
    next: Next,
  ) -> Response {
    if matches!(
      *request.method(),
      Method::GET | Method::HEAD | Method::OPTIONS
    ) {
      return next.run(request).await;
    }

    let headers = request.headers();

    if let Some(site) = headers.get(SEC_FETCH_SITE) {
      return if site == "same-origin" || site == "none" {
        next.run(request).await
      } else {
        ServerError::CrossOriginRequest.into_response()
      };
    }

    let Ok(origin) = headers.typed_try_get::<headers::Origin>() else {
      return ServerError::CrossOriginRequest.into_response();
    };

    let Some(origin) = origin else {
      return next.run(request).await;
    };

    if origin.scheme() != scheme.name() {
      return ServerError::CrossOriginRequest.into_response();
    }

    let Ok(host) = origin.hostname().parse::<Host>() else {
      return ServerError::CrossOriginRequest.into_response();
    };

    let origin = HostPort {
      host,
      port: origin.port(),
    };

    if origin != *host_port {
      return ServerError::CrossOriginRequest.into_response();
    }

    next.run(request).await
  }

  fn domains(&self) -> Vec<Domain> {
    self.domain.iter().chain(&self.redirects).cloned().collect()
  }

  async fn fallback(
    server: ServerExtension,
    server_config: ServerConfigExtension,
    uri: Uri,
  ) -> Result<Redirect, PageError> {
    if let Some(segment) = uri.path().strip_prefix('/')
      && !segment.contains('/')
    {
      if segment.starts_with(|c: char| c.is_ascii_digit()) {
        let number = parse_number::<u64>(segment).context(server_error::NumberParse)?;
        Ok(Redirect::permanent(&format!("/package/{number}")))
      } else if segment.starts_with(&Tag::Hash.prefix()) {
        let hash = segment.parse::<Hash>().context(server_error::HashParse)?;
        if block_in_place(|| server.has_directory(hash))? {
          Ok(Redirect::temporary(&format!("/directory/{hash}")))
        } else {
          Ok(Redirect::temporary(&format!("/file/{hash}")))
        }
      } else if segment.starts_with(&Tag::Invite.prefix()) {
        let invite = segment
          .parse::<Invite>()
          .context(server_error::InviteParse)?;
        Ok(Redirect::permanent(&format!("/register/{invite}")))
      } else if segment.starts_with(&Tag::Package.prefix()) {
        let fingerprint = segment
          .parse::<Fingerprint>()
          .context(server_error::FingerprintParse)?;
        Ok(Redirect::permanent(&format!("/package/{fingerprint}")))
      } else if segment.starts_with(&Tag::Public.prefix()) {
        let key = segment
          .parse::<PublicKey>()
          .context(server_error::PublicKeyParse)?;
        Ok(Redirect::permanent(&format!("/key/{key}")))
      } else if segment.starts_with(&Tag::Revision.prefix()) {
        let revision = segment
          .parse::<RevisionHash>()
          .context(server_error::RevisionParse)?;
        Ok(Redirect::permanent(&format!("/package/{revision}")))
      } else if segment.starts_with(&Tag::Signature.prefix()) {
        let signature = segment
          .parse::<Attestation>()
          .context(server_error::SignatureParse)?;
        if block_in_place(|| server.has_signature(&signature))? {
          Ok(Redirect::temporary(&format!(
            "/package/{}",
            signature.revision(),
          )))
        } else {
          Err(ServerError::SignatureNotFound.into())
        }
      } else if server_config.mount(segment).is_some() {
        Ok(Redirect::temporary(&format!("/{segment}/")))
      } else {
        Err(ServerError::PageNotFound.into())
      }
    } else {
      Err(ServerError::PageNotFound.into())
    }
  }

  async fn host_layer(
    server_config: ServerConfigExtension,
    header: Option<TypedHeader<headers::Host>>,
    mut request: Request,
    next: Next,
  ) -> Response {
    let Some((hostname, port)) = request
      .uri()
      .host()
      .map(|host| (host, request.uri().port_u16()))
      .or(
        header
          .as_ref()
          .map(|header| (header.hostname(), header.port())),
      )
    else {
      return ServerError::HostMissing.into_response();
    };

    let Ok(host) = hostname.parse::<Host>() else {
      return ServerError::HostNotAllowed {
        host: hostname.into(),
      }
      .into_response();
    };

    if let Host::Domain(domain) = &host
      && domain.as_str() != "localhost"
      && !server_config.domains.contains(domain)
    {
      return ServerError::HostNotAllowed {
        host: hostname.into(),
      }
      .into_response();
    }

    request.extensions_mut().insert(HostPort { host, port });

    next.run(request).await
  }

  fn http_port(&self) -> Option<u16> {
    if self.redirect_http_to_https
      || self.http
      || self.http_port.is_some()
      || (self.https_port.is_none() && !self.https)
    {
      Some(self.http_port.unwrap_or(80))
    } else {
      None
    }
  }

  fn https_port(&self) -> Option<u16> {
    if self.redirect_http_to_https || self.https || self.https_port.is_some() {
      Some(self.https_port.unwrap_or(443))
    } else {
      None
    }
  }

  async fn if_none_match_layer(request: Request, next: Next) -> Response {
    let if_none_match = matches!(*request.method(), Method::GET | Method::HEAD)
      .then(|| request.headers().typed_get::<headers::IfNoneMatch>())
      .flatten();

    let mut response = next.run(request).await;

    if matches!(
      response.status(),
      StatusCode::OK | StatusCode::PARTIAL_CONTENT
    ) && let Some(if_none_match) = if_none_match
      && let Some(etag) = response.headers().typed_get::<headers::ETag>()
      && !if_none_match.precondition_passes(&etag)
    {
      *response.status_mut() = StatusCode::NOT_MODIFIED;
      *response.body_mut() = Body::from_stream(stream::empty::<Result<body::Bytes, !>>());

      for name in [
        header::CONTENT_LENGTH,
        header::CONTENT_RANGE,
        header::CONTENT_TYPE,
      ] {
        response.headers_mut().remove(name);
      }
    }

    response
  }

  async fn log_layer(request: Request, next: Next) -> Response {
    let method = request.method().clone();

    let uri = request.uri().clone();

    let response = next.run(request).await;

    let status = response.status();

    if status.is_server_error() {
      tracing::error!(
        "{method} {uri}: {}",
        ErrorChain {
          error: response.extensions().get::<Arc<ServerError>>(),
          status,
        }
      );
    }

    response
  }

  async fn named_mount(
    server: ServerExtension,
    server_config: ServerConfigExtension,
    Path(name): Path<String>,
    range: Option<TypedHeader<headers::Range>>,
  ) -> Result<Resource, PageError> {
    Self::named_mount_with_path(
      server,
      server_config,
      Path((name, "index.html".parse().unwrap())),
      range,
    )
    .await
  }

  async fn named_mount_with_path(
    server: ServerExtension,
    server_config: ServerConfigExtension,
    Path((name, path)): Path<(String, RelativePath)>,
    range: Option<TypedHeader<headers::Range>>,
  ) -> Result<Resource, PageError> {
    let Some(mount) = server_config.mount(&name) else {
      return Err(ServerError::PageNotFound.into());
    };

    Ok(
      block_in_place(|| server.mount_file(false, &server_config.mounts, mount.package, &path))?
        .range(range),
    )
  }

  async fn read_layer(
    public_routes: PublicRoutesExtension,
    read_config: ReadConfigExtension,
    request: Request,
    next: Next,
  ) -> ServerResult<Response> {
    let (domain, key) = match read_config.as_ref() {
      ReadConfig::Private { domain, key } => (domain, *key),
      ReadConfig::Public => return Ok(next.run(request).await),
    };

    let (mut parts, body) = request.into_parts();

    match Self::authorize(domain, key, &public_routes, &mut parts).await {
      Err(ServerError::AuthorizationMissing)
        if parts
          .headers
          .get(SEC_FETCH_MODE)
          .is_some_and(|mode| mode == "navigate") =>
      {
        return Ok(Redirect::to("/login").into_response());
      }
      result => result?,
    }

    let mut response = next.run(Request::from_parts(parts, body)).await;

    if let Some(value) = response.headers_mut().get_mut(header::CACHE_CONTROL) {
      *value = value
        .to_str()
        .unwrap()
        .replace("public", "private")
        .parse()
        .unwrap();
    }

    Ok(response)
  }

  fn redirect_config(&self) -> Result<RedirectConfig> {
    if self.redirects.is_empty() {
      return Ok(RedirectConfig::Disabled);
    }

    let canonical = self.canonical();

    for redirect in &self.redirects {
      ensure!(
        redirect != canonical,
        error::RedirectDomainCanonical {
          domain: redirect.clone()
        },
      );
    }

    Ok(RedirectConfig::Enabled {
      destination: RedirectDestination(self.redirect_url()),
      domains: self.redirects.iter().cloned().collect(),
    })
  }

  async fn redirect_http_to_https(
    Extension(destination): Extension<RedirectDestination>,
    uri: Uri,
  ) -> Redirect {
    destination.redirect(&uri)
  }

  async fn redirect_layer(
    redirect_config: RedirectConfigExtension,
    host_port: HostPortExtension,
    request: Request,
    next: Next,
  ) -> Response {
    let (destination, domains) = match redirect_config.as_ref() {
      RedirectConfig::Disabled => return next.run(request).await,
      RedirectConfig::Enabled {
        destination,
        domains,
      } => (destination, domains),
    };

    if let Host::Domain(domain) = &host_port.host
      && domains.contains(domain)
    {
      destination.redirect(request.uri()).into_response()
    } else {
      next.run(request).await
    }
  }

  fn redirect_url(&self) -> Url {
    let domain = self.canonical();

    if let Some(port) = self.https_port() {
      if port == 443 {
        format!("https://{domain}/")
      } else {
        format!("https://{domain}:{port}/")
      }
    } else {
      let port = self.http_port().unwrap();
      if port == 80 {
        format!("http://{domain}/")
      } else {
        format!("http://{domain}:{port}/")
      }
    }
    .parse()
    .unwrap()
  }

  pub(crate) fn router(
    server: Arc<Server>,
    read_config: Arc<ReadConfig>,
    redirect_config: Arc<RedirectConfig>,
    server_config: Arc<ServerConfig>,
    write_config: Arc<WriteConfig>,
  ) -> Router {
    let mut api = Router::new();
    let mut public_routes = HashSet::new();
    let mut web = Router::new();

    for route in Route::all(&mut BTreeMap::new()) {
      if route.endpoint.public {
        public_routes.insert(route.path);
      }

      if let Some(path) = route.api_path {
        api = api.route(path, route.router);
      } else {
        web = web.route(route.path, route.router);
      }
    }

    web
      .nest(
        "/api",
        api
          .fallback(Self::api_fallback)
          .layer(middleware::from_fn(Self::api_version_layer))
          .layer(SetResponseHeaderLayer::overriding(
            API_VERSION_HEADER,
            HeaderValue::from(API_VERSION),
          )),
      )
      .fallback_service(
        Router::new()
          .route("/{name}/", get(Self::named_mount))
          .route("/{name}/{*path}", get(Self::named_mount_with_path))
          .fallback(Self::fallback),
      )
      .layer(middleware::from_fn(Self::if_none_match_layer))
      .layer(middleware::from_fn(Self::read_layer))
      .layer(middleware::from_fn(Self::session_layer))
      .layer(middleware::from_fn(Self::redirect_layer))
      .layer(middleware::from_fn(Self::cross_origin_layer))
      .layer(middleware::from_fn(Self::host_layer))
      .layer(middleware::from_fn(Self::log_layer))
      .layer(Extension(Arc::new(PublicRoutes::new(public_routes))))
      .layer(Extension(read_config))
      .layer(Extension(redirect_config))
      .layer(Extension(server))
      .layer(Extension(server_config))
      .layer(Extension(write_config))
      .layer(SetResponseHeaderLayer::appending(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static("frame-ancestors 'self'"),
      ))
      .layer(SetResponseHeaderLayer::overriding(
        CROSS_ORIGIN_RESOURCE_POLICY,
        HeaderValue::from_static("same-origin"),
      ))
      .layer(SetResponseHeaderLayer::overriding(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
      ))
  }

  pub(crate) fn run(self, options: Options) -> Result {
    let runtime = runtime::Builder::new_multi_thread()
      .name("server")
      .thread_name_fn(|| {
        format!(
          "server-thread-{}",
          THREAD_COUNTER.fetch_add(1, atomic::Ordering::Relaxed)
        )
      })
      .enable_all()
      .build()
      .context(error::ServerRuntime)?;

    runtime.block_on(self.serve(options))?;

    Ok(())
  }

  async fn serve(self, options: Options) -> Result {
    let handle = Handle::new();

    {
      let handle = handle.clone();
      let mut shutting_down = false;
      ctrlc::set_handler(move || {
        if shutting_down {
          process::exit(1);
        }

        handle.graceful_shutdown(Some(Duration::from_secs(5)));

        shutting_down = true;
      })
      .unwrap();
    }

    let server = Arc::new(Server::with_data_dir(
      &options.data_dir()?,
      options.unstable,
    )?);

    let admin = if let Some(identifier) = &self.admin_key {
      Some(Keychain::load(&options)?.identifier_public_key(identifier)?)
    } else {
      None
    };

    let read_config = if self.private {
      ReadConfig::Private {
        domain: self.canonical().clone(),
        key: admin.unwrap(),
      }
    } else {
      ReadConfig::Public
    };

    let write_config = if let Some(key) = admin {
      WriteConfig::Admin {
        domain: self.canonical().clone(),
        key,
      }
    } else if self.unrestricted_writes {
      WriteConfig::Unrestricted
    } else {
      WriteConfig::Forbidden
    };

    let mut names = HashSet::new();

    for name in self.mounts.iter().filter_map(|mount| mount.name.as_deref()) {
      ensure!(names.insert(name), error::MountNameDuplicate { name });
    }

    let redirect_config = self.redirect_config()?;

    let router = Self::router(
      server,
      Arc::new(read_config),
      Arc::new(redirect_config),
      self.server_config()?,
      Arc::new(write_config),
    );

    match (self.http_port(), self.https_port()) {
      (Some(http_port), None) => {
        self
          .spawn(SpawnConfig::Http, handle, &options, http_port, true, router)
          .await?;
      }
      (None, Some(https_port)) => {
        self
          .spawn(
            SpawnConfig::Https,
            handle,
            &options,
            https_port,
            true,
            router,
          )
          .await?;
      }
      (Some(http_port), Some(https_port)) => {
        let http_spawn_config = if self.redirect_http_to_https {
          SpawnConfig::Redirect(self.redirect_url())
        } else {
          SpawnConfig::Http
        };

        tokio::try_join!(
          self.spawn(
            http_spawn_config,
            handle.clone(),
            &options,
            http_port,
            true,
            router.clone(),
          ),
          self.spawn(
            SpawnConfig::Https,
            handle,
            &options,
            https_port,
            false,
            router,
          ),
        )?;
      }
      (None, None) => unreachable!(),
    }

    Ok(())
  }

  fn server(
    handle: Handle<SocketAddr>,
    listener: std::net::TcpListener,
  ) -> Result<axum_server::Server<SocketAddr>> {
    let mut server = axum_server::from_tcp(listener).context(error::Serve)?;
    let builder = server.http_builder();
    builder.http1().timer(TokioTimer::new());
    builder
      .http2()
      .adaptive_window(true)
      .keep_alive_interval(Duration::from_mins(1))
      .keep_alive_timeout(Duration::from_secs(20))
      .max_frame_size(u32::try_from(64 * KIB).unwrap())
      .timer(TokioTimer::new());
    Ok(server.handle(handle))
  }

  fn server_config(&self) -> Result<Arc<ServerConfig>> {
    Ok(Arc::new(ServerConfig {
      copyright: self
        .copyright
        .as_ref()
        .map(filesystem::read_to_string)
        .transpose()?,
      domains: self.domains().into_iter().collect(),
      mounts: self.mounts.clone(),
      url: self.domain.as_ref().map(|_| self.redirect_url()),
    }))
  }

  async fn session_layer(
    server: ServerExtension,
    mut request: Request,
    next: Next,
  ) -> ServerResult<Response> {
    if let Some(session) = request
      .headers()
      .typed_get::<headers::Cookie>()
      .and_then(|cookie| cookie.get(Session::COOKIE)?.parse::<Session>().ok())
      && let Some(login) = block_in_place(|| server.session(session))?
    {
      request.extensions_mut().insert(login);
    }

    Ok(next.run(request).await)
  }

  async fn spawn(
    &self,
    config: SpawnConfig,
    handle: Handle<SocketAddr>,
    options: &Options,
    port: u16,
    ready: bool,
    router: Router,
  ) -> Result {
    let address = SocketAddr::new(self.address, port);

    let listener = TcpListener::bind(address)
      .await
      .context(error::BindListener { address })?
      .into_std()
      .context(error::ListenerIntoStandard)?;

    if ready && let Some(address) = self.ready_address {
      let port = listener.local_addr().context(error::LocalAddress)?.port();

      let mut stream = TcpStream::connect(address).context(error::ReadyAddress { address })?;

      stream
        .write_all(port.to_string().as_bytes())
        .context(error::ReadyAddress { address })?;
    }

    match config {
      SpawnConfig::Http => {
        Self::server(handle, listener)?
          .serve(router.layer(Extension(Scheme::Http)).into_make_service())
          .await
          .context(error::Serve)?;
      }
      SpawnConfig::Https => {
        let data_dir = options.data_dir()?;

        let acme_cache = self
          .acme_cache
          .clone()
          .unwrap_or_else(|| data_dir.join("acme-cache"));

        let router =
          router
            .layer(Extension(Scheme::Https))
            .layer(SetResponseHeaderLayer::overriding(
              header::STRICT_TRANSPORT_SECURITY,
              HeaderValue::from_static("max-age=31536000"),
            ));

        Self::server(handle, listener)?
          .acceptor(self.acceptor(acme_cache)?)
          .serve(router.into_make_service())
          .await
          .context(error::Serve)?;
      }
      SpawnConfig::Redirect(destination) => {
        let router = Router::new()
          .fallback(Self::redirect_http_to_https)
          .layer(Extension(RedirectDestination(destination)))
          .layer(SetResponseHeaderLayer::overriding(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
          ));

        Self::server(handle, listener)?
          .serve(router.into_make_service())
          .await
          .context(error::Serve)?;
      }
    }

    Ok(())
  }
}

impl Default for Serve {
  fn default() -> Self {
    Self {
      acme_cache: None,
      acme_contact: Vec::new(),
      acme_directory: LETS_ENCRYPT_PRODUCTION_DIRECTORY.parse().unwrap(),
      address: Ipv4Addr::LOCALHOST.into(),
      admin_key: None,
      copyright: None,
      domain: None,
      http: false,
      http_port: None,
      https: false,
      https_port: None,
      mounts: Vec::new(),
      private: false,
      ready_address: None,
      redirect_http_to_https: false,
      redirects: Vec::new(),
      unrestricted_writes: false,
    }
  }
}
