use {
  super::*,
  axum::{http::Method, routing::MethodRouter},
  axum_extra::either::Either,
};

pub(crate) struct Route {
  pub(crate) api_path: Option<&'static str>,
  pub(crate) endpoint: crate::reference::Endpoint,
  pub(crate) method: Method,
  pub(crate) parameters: Vec<crate::reference::PathParameter>,
  pub(crate) path: &'static str,
  pub(crate) router: MethodRouter,
}

impl Route {
  pub(crate) fn all(registry: &mut deco::Registry) -> Vec<Self> {
    vec![
      account_route(registry),
      account_key_route(registry),
      api_create_invite_route(registry),
      api_delete_number_route(registry),
      api_file_route(registry),
      api_gc_route(registry),
      api_missing_route(registry),
      api_number_route(registry),
      api_numbers_route(registry),
      api_package_route(registry),
      api_packages_route(registry),
      api_revision_route(registry),
      api_upload_file_route(registry),
      api_users_route(registry),
      api_verify_directory_route(registry),
      api_verify_package_route(registry),
      api_verify_revision_route(registry),
      api_verify_signature_route(registry),
      artwork_route(registry),
      artwork_thumbnail_route(registry),
      challenge_route(registry),
      colophon_route(registry),
      copyright_route(registry),
      directory_route(registry),
      favicon_route(registry),
      file_route(registry),
      file_with_path_route(registry),
      files_route(registry),
      home_route(registry),
      install_script_route(registry),
      key_route(registry),
      license_route(registry),
      login_route(registry),
      login_form_route(registry),
      logout_route(registry),
      media_audio_item_route(registry),
      media_document_item_route(registry),
      media_image_item_route(registry),
      media_image_item_thumbnail_route(registry),
      media_text_item_route(registry),
      media_video_item_route(registry),
      media_video_item_placeholder_route(registry),
      media_video_item_placeholder_thumbnail_route(registry),
      mount_route(registry),
      mount_file_route(registry),
      mount_redirect_route(registry),
      package_route(registry),
      package_colophon_route(registry),
      package_history_route(registry),
      package_item_route(registry),
      package_license_route(registry),
      package_media_route(registry),
      package_readme_route(registry),
      packages_route(registry),
      profile_route(registry),
      readme_route(registry),
      register_route(registry),
      register_form_route(registry),
      static_asset_route(registry),
    ]
  }
}

/// Account page.
#[route(GET, "/account")]
pub(crate) async fn account(
  login: Login,
  context: PageContext,
  server: ServerExtension,
) -> PageResult<AccountHtml> {
  block_in_place(|| Ok(server.account(login.user)?.page(context)))
}

/// Form to set an account's public key.
#[route(POST, "/account/key")]
pub(crate) async fn account_key(
  _: Public,
  login: Login,
  server: ServerExtension,
  form: FormRequest<AccountKeyForm>,
) -> Result<Redirect, PageError> {
  block_in_place(|| {
    server.set_key(login.user, form.key)?;
    Ok(Redirect::to("/account"))
  })
}

/// Create invite.
#[route(POST, "/api/invite")]
pub(crate) async fn api_create_invite(
  _: Admin,
  _: Secure<ServerError>,
  server: ServerExtension,
  DecoRequest(request): DecoRequest<api::invite::Request, { MIB }>,
) -> ServerResult<DecoResponse<api::invite::Response>> {
  block_in_place(|| {
    Ok(DecoResponse(api::invite::Response {
      invite: server.create_invite(&request.label)?,
    }))
  })
}

/// Delete package with `number`.
///
/// `number`: Number of the package.
#[route(DELETE, "/api/number/{number}")]
pub(crate) async fn api_delete_number(
  authenticated: Authenticated,
  server: ServerExtension,
  Path(Number(number)): Path<Number>,
) -> ServerResult {
  block_in_place(|| server.delete_number(number, *authenticated))
}

/// Serve file with `hash`.
///
/// `hash`: Hash of the file.
#[route(GET, "/api/file/{hash}")]
pub(crate) async fn api_file(
  server: ServerExtension,
  hash: Path<Hash>,
  range: Option<TypedHeader<headers::Range>>,
) -> ServerResult<Resource> {
  block_in_place(|| Ok(server.open_file(*hash)?.range(range)))
}

/// Delete files, directories, packages, revisions, and signatures not reachable
/// by package number or mount.
#[route(POST, "/api/gc")]
pub(crate) async fn api_gc(
  _: Admin,
  server: ServerExtension,
  server_config: ServerConfigExtension,
) -> ServerResult<DecoResponse<api::gc::Response>> {
  block_in_place(|| Ok(DecoResponse(server.gc(&server_config.mounts)?)))
}

/// Report which files the server lacks.
#[route(POST, "/api/missing")]
pub(crate) async fn api_missing(
  server: ServerExtension,
  DecoRequest(request): DecoRequest<api::missing::Request, { MIB }>,
) -> ServerResult<DecoResponse<api::missing::Response>> {
  block_in_place(|| {
    Ok(DecoResponse(api::missing::Response {
      hashes: server.missing(&request.hashes)?.into(),
    }))
  })
}

/// Return information about package with `number`.
///
/// `number`: Number of the package.
#[route(GET, "/api/number/{number}")]
pub(crate) async fn api_number(
  server: ServerExtension,
  Path(Number(number)): Path<Number>,
) -> ServerResult<DecoResponse<api::number::Response>> {
  block_in_place(|| Ok(DecoResponse(server.head(number)?)))
}

/// List package numbers.
#[route(GET, "/api/numbers")]
pub(crate) async fn api_numbers(
  server: ServerExtension,
) -> ServerResult<DecoResponse<api::numbers::Response>> {
  block_in_place(|| {
    Ok(DecoResponse(api::numbers::Response {
      numbers: server.numbers()?.into(),
    }))
  })
}

/// Check whether package with `fingerprint` is present.
///
/// `fingerprint`: Fingerprint of the package.
#[route(HEAD, "/api/package/{fingerprint}")]
pub(crate) async fn api_package(
  server: ServerExtension,
  Path(fingerprint): Path<Fingerprint>,
) -> ServerResult {
  block_in_place(|| {
    ensure!(
      server.has_package(fingerprint)?,
      server_error::PackageFingerprintNotFound { fingerprint },
    );
    Ok(())
  })
}

/// List package fingerprints.
#[route(GET, "/api/packages")]
pub(crate) async fn api_packages(
  server: ServerExtension,
) -> ServerResult<DecoResponse<api::packages::Response>> {
  block_in_place(|| {
    Ok(DecoResponse(api::packages::Response {
      packages: server.fingerprints()?.into(),
    }))
  })
}

/// Return information about `revision`.
///
/// `revision`: Hash of the uploaded revision.
#[route(GET, "/api/revision/{revision}")]
pub(crate) async fn api_revision(
  server: ServerExtension,
  revision: Path<RevisionHash>,
) -> ServerResult<DecoResponse<api::revision::get::Response>> {
  block_in_place(|| Ok(DecoResponse(server.revision(*revision)?)))
}

/// Upload file with `hash`.
///
/// `hash`: Hash of the file.
#[route(PUT, "/api/file/{hash}")]
pub(crate) async fn api_upload_file(
  _: Authenticated,
  server: ServerExtension,
  hash: Path<Hash>,
  body: Body,
) -> ServerResult {
  server.write_file(*hash, body).await
}

/// List users.
#[route(GET, "/api/users")]
pub(crate) async fn api_users(
  _: Admin,
  server: ServerExtension,
) -> ServerResult<DecoResponse<api::users::Response>> {
  block_in_place(|| {
    Ok(DecoResponse(api::users::Response {
      users: server.users()?,
    }))
  })
}

/// Verify uploaded directory with `hash`.
///
/// `hash`: Hash of the directory.
#[route(POST, "/api/directory/{hash}")]
pub(crate) async fn api_verify_directory(
  _: Authenticated,
  server: ServerExtension,
  hash: Path<Hash>,
) -> ServerResult {
  block_in_place(|| server.verify_directory(*hash))
}

/// Verify uploaded package with `fingerprint`.
///
/// `fingerprint`: Fingerprint of the package.
#[route(POST, "/api/package/{fingerprint}")]
pub(crate) async fn api_verify_package(
  _: Authenticated,
  server: ServerExtension,
  fingerprint: Path<Fingerprint>,
) -> ServerResult {
  block_in_place(|| server.verify_package(*fingerprint))
}

/// Verify uploaded `revision` and assign it a package number.
///
/// `revision`: Hash of the uploaded revision.
#[route(POST, "/api/revision/{revision}")]
pub(crate) async fn api_verify_revision(
  authenticated: Authenticated,
  server: ServerExtension,
  revision: Path<RevisionHash>,
  DecoRequest(request): DecoRequest<api::revision::post::Request, { MIB }>,
) -> ServerResult<DecoResponse<api::revision::post::Response>> {
  block_in_place(|| {
    Ok(DecoResponse(api::revision::post::Response {
      number: server.verify_revision(*revision, request, *authenticated)?,
    }))
  })
}

/// Verify uploaded signature with `hash`.
///
/// `hash`: Hash of the signature.
#[route(POST, "/api/signature/{hash}")]
pub(crate) async fn api_verify_signature(
  _: Authenticated,
  server: ServerExtension,
  hash: Path<Hash>,
) -> ServerResult {
  block_in_place(|| server.verify_signature(*hash))
}

/// Serve cover art of package with `fingerprint`.
///
/// `fingerprint`: Fingerprint of the package.
#[route(GET, "/artwork/{fingerprint}")]
pub(crate) async fn artwork(
  server: ServerExtension,
  fingerprint: Path<Fingerprint>,
  range: Option<TypedHeader<headers::Range>>,
) -> ServerResult<Resource> {
  block_in_place(|| Ok(server.artwork(*fingerprint, false)?.range(range)))
}

/// Serve thumbnail of cover art of package with `fingerprint`.
///
/// `fingerprint`: Fingerprint of the package.
#[route(GET, "/artwork/{fingerprint}/thumbnail")]
pub(crate) async fn artwork_thumbnail(
  server: ServerExtension,
  fingerprint: Path<Fingerprint>,
  range: Option<TypedHeader<headers::Range>>,
) -> ServerResult<Resource> {
  block_in_place(|| Ok(server.artwork(*fingerprint, true)?.range(range)))
}

/// Create login challenge.
#[route(POST, "/challenge")]
pub(crate) async fn challenge(
  _: Public,
  url: Secure<ServerError>,
  server: ServerExtension,
) -> JsonResponse {
  JsonResponse(passkey::Assertion::options(
    &server.create_challenge(),
    &url,
  ))
}

/// Serve colophon of package with `fingerprint`.
///
/// `fingerprint`: Fingerprint of the package.
#[route(GET, "/colophon/{fingerprint}")]
pub(crate) async fn colophon(
  server: ServerExtension,
  fingerprint: Path<Fingerprint>,
  range: Option<TypedHeader<headers::Range>>,
) -> ServerResult<Resource> {
  block_in_place(|| {
    Ok(
      server
        .package_text(*fingerprint, PackageText::Colophon)?
        .range(range),
    )
  })
}

/// Display copyright notice.
#[route(GET, "/copyright")]
pub(crate) async fn copyright(
  _: Public,
  context: PageContext,
  server_config: ServerConfigExtension,
) -> PageResult<CopyrightHtml> {
  Ok(
    CopyrightHtml {
      text: server_config
        .copyright
        .clone()
        .context(server_error::PageNotFound)?,
    }
    .page(context),
  )
}

/// Display entries of directory with `hash`.
///
/// `hash`: Hash of the directory.
#[route(GET, "/directory/{hash}")]
pub(crate) async fn directory(
  context: PageContext,
  server: ServerExtension,
  Path(hash): Path<Hash>,
) -> PageResult<DirectoryHtml> {
  block_in_place(|| {
    Ok(
      DirectoryHtml {
        directory: server.directory(hash)?,
        hash,
      }
      .page(context),
    )
  })
}

/// Serve favicon.
#[route(GET, "/favicon.ico")]
pub(crate) async fn favicon(_: Public) -> ServerResult<StaticAsset> {
  StaticAsset::get("favicon.svg")
}

/// Serve file with `hash`.
///
/// `hash`: Hash of the file.
#[route(GET, "/file/{hash}")]
pub(crate) async fn file(
  server: ServerExtension,
  hash: Path<Hash>,
  range: Option<TypedHeader<headers::Range>>,
) -> ServerResult<Resource> {
  api_file(server, hash, range).await
}

/// Serve file with `hash`, with content type inferred from `path`, redirecting
/// to `/file/{hash}` if the extension of `path` is not recognized.
///
/// `hash`: Hash of the file.
/// `path`: Path whose extension determines the content type.
#[route(GET, "/file/{hash}/{*path}")]
pub(crate) async fn file_with_path(
  server: ServerExtension,
  Path((hash, path)): Path<(Hash, RelativePath)>,
  range: Option<TypedHeader<headers::Range>>,
) -> ServerResult<Either<Resource, Redirect>> {
  block_in_place(|| {
    let Some(resource_type) = ResourceType::from_filename(path.filename()) else {
      return Ok(Either::E2(Redirect::temporary(&format!("/file/{hash}"))));
    };

    Ok(Either::E1(
      server.open_file(hash)?.ty(resource_type).range(range),
    ))
  })
}

/// Display all files on the server.
#[route(GET, "/files")]
pub(crate) async fn files(context: PageContext, server: ServerExtension) -> PageResult<FilesHtml> {
  block_in_place(|| {
    Ok(
      FilesHtml {
        files: server.files()?,
      }
      .page(context),
    )
  })
}

/// Display the homepage.
#[route(GET, "/")]
pub(crate) async fn home(context: PageContext, server: ServerExtension) -> PageResult<HomeHtml> {
  block_in_place(|| {
    Ok(
      HomeHtml {
        packages: server.packages(None, Sort::Title, Order::Ascending)?,
      }
      .page(context),
    )
  })
}

/// Serve installation script.
#[route(GET, "/install.sh")]
pub(crate) async fn install_script() -> ServerResult<StaticAsset> {
  StaticAsset::get("install.sh")
}

/// Display signatures made by `key`.
///
/// `key`: Public key of the signer.
#[route(GET, "/key/{key}")]
pub(crate) async fn key(
  context: PageContext,
  server: ServerExtension,
  key: Path<PublicKey>,
) -> PageResult<KeyHtml> {
  block_in_place(|| Ok(server.key_html(*key)?.page(context)))
}

/// Serve license text `index` of package with `fingerprint`.
///
/// `fingerprint`: Fingerprint of the package.
/// `index`: One-based index of the license text.
#[route(GET, "/license/{fingerprint}/{index}")]
pub(crate) async fn license(
  server: ServerExtension,
  Path((fingerprint, Ordinal(index))): Path<(Fingerprint, Ordinal)>,
  range: Option<TypedHeader<headers::Range>>,
) -> ServerResult<Resource> {
  block_in_place(|| {
    Ok(
      server
        .package_text(fingerprint, PackageText::License(index))?
        .range(range),
    )
  })
}

/// Display login page.
#[route(GET, "/login")]
pub(crate) async fn login(_: Public, _: Secure, context: PageContext) -> PageHtml<LoginHtml> {
  LoginHtml.page(context)
}

/// Log in with a passkey.
#[route(POST, "/login")]
pub(crate) async fn login_form(
  _: Public,
  url: Secure,
  server: ServerExtension,
  form: FormRequest<LoginForm>,
) -> Result<SessionRedirect, PageError> {
  block_in_place(|| Ok(SessionRedirect(server.login(&form.credential, &url)?)))
}

/// Log out.
#[route(POST, "/logout")]
pub(crate) async fn logout(
  _: Public,
  read_config: ReadConfigExtension,
  server: ServerExtension,
  login: Option<Extension<Login>>,
) -> Result<LogoutRedirect, PageError> {
  block_in_place(|| {
    if let Some(Extension(login)) = login {
      server.logout(login.session)?;
    }

    Ok(LogoutRedirect {
      private: matches!(read_config.as_ref(), ReadConfig::Private { .. }),
    })
  })
}

/// Serve audio `item` of package with `fingerprint`.
///
/// `fingerprint`: Fingerprint of the package.
/// `item`: One-based index of the media item.
#[route(GET, "/media/audio/{fingerprint}/item/{item}")]
pub(crate) async fn media_audio_item(
  server: ServerExtension,
  Path((fingerprint, Ordinal(item))): Path<(Fingerprint, Ordinal)>,
  range: Option<TypedHeader<headers::Range>>,
) -> ServerResult<Resource> {
  block_in_place(|| {
    Ok(
      server
        .media_item(
          fingerprint,
          item,
          MediaType::Audio,
          MediaItemResource::Original,
        )?
        .range(range),
    )
  })
}

/// Serve document `item` of package with `fingerprint`.
///
/// `fingerprint`: Fingerprint of the package.
/// `item`: One-based index of the media item.
#[route(GET, "/media/document/{fingerprint}/item/{item}")]
pub(crate) async fn media_document_item(
  server: ServerExtension,
  Path((fingerprint, Ordinal(item))): Path<(Fingerprint, Ordinal)>,
  range: Option<TypedHeader<headers::Range>>,
) -> ServerResult<Resource> {
  block_in_place(|| {
    Ok(
      server
        .media_item(
          fingerprint,
          item,
          MediaType::Document,
          MediaItemResource::Original,
        )?
        .range(range),
    )
  })
}

/// Serve image `item` of package with `fingerprint`.
///
/// `fingerprint`: Fingerprint of the package.
/// `item`: One-based index of the media item.
#[route(GET, "/media/image/{fingerprint}/item/{item}")]
pub(crate) async fn media_image_item(
  server: ServerExtension,
  Path((fingerprint, Ordinal(item))): Path<(Fingerprint, Ordinal)>,
  range: Option<TypedHeader<headers::Range>>,
) -> ServerResult<Resource> {
  block_in_place(|| {
    Ok(
      server
        .media_item(
          fingerprint,
          item,
          MediaType::Image,
          MediaItemResource::Original,
        )?
        .range(range),
    )
  })
}

/// Serve thumbnail of image `item` of package with `fingerprint`.
///
/// `fingerprint`: Fingerprint of the package.
/// `item`: One-based index of the media item.
#[route(GET, "/media/image/{fingerprint}/item/{item}/thumbnail")]
pub(crate) async fn media_image_item_thumbnail(
  server: ServerExtension,
  Path((fingerprint, Ordinal(item))): Path<(Fingerprint, Ordinal)>,
  range: Option<TypedHeader<headers::Range>>,
) -> ServerResult<Resource> {
  block_in_place(|| {
    Ok(
      server
        .media_item(
          fingerprint,
          item,
          MediaType::Image,
          MediaItemResource::Thumbnail,
        )?
        .range(range),
    )
  })
}

/// Serve text `item` of package with `fingerprint`.
///
/// `fingerprint`: Fingerprint of the package.
/// `item`: One-based index of the media item.
#[route(GET, "/media/text/{fingerprint}/item/{item}")]
pub(crate) async fn media_text_item(
  server: ServerExtension,
  Path((fingerprint, Ordinal(item))): Path<(Fingerprint, Ordinal)>,
  range: Option<TypedHeader<headers::Range>>,
) -> ServerResult<Resource> {
  block_in_place(|| {
    Ok(
      server
        .media_item(
          fingerprint,
          item,
          MediaType::Text,
          MediaItemResource::Original,
        )?
        .range(range),
    )
  })
}

/// Serve video `item` of package with `fingerprint`.
///
/// `fingerprint`: Fingerprint of the package.
/// `item`: One-based index of the media item.
#[route(GET, "/media/video/{fingerprint}/item/{item}")]
pub(crate) async fn media_video_item(
  server: ServerExtension,
  Path((fingerprint, Ordinal(item))): Path<(Fingerprint, Ordinal)>,
  range: Option<TypedHeader<headers::Range>>,
) -> ServerResult<Resource> {
  block_in_place(|| {
    Ok(
      server
        .media_item(
          fingerprint,
          item,
          MediaType::Video,
          MediaItemResource::Original,
        )?
        .range(range),
    )
  })
}

/// Serve placeholder image of video `item` of package with `fingerprint`.
///
/// `fingerprint`: Fingerprint of the package.
/// `item`: One-based index of the media item.
#[route(GET, "/media/video/{fingerprint}/item/{item}/placeholder")]
pub(crate) async fn media_video_item_placeholder(
  server: ServerExtension,
  Path((fingerprint, Ordinal(item))): Path<(Fingerprint, Ordinal)>,
  range: Option<TypedHeader<headers::Range>>,
) -> ServerResult<Resource> {
  block_in_place(|| {
    Ok(
      server
        .media_item(
          fingerprint,
          item,
          MediaType::Video,
          MediaItemResource::Placeholder,
        )?
        .range(range),
    )
  })
}

/// Serve thumbnail of placeholder image of video `item` of package with `fingerprint`.
///
/// `fingerprint`: Fingerprint of the package.
/// `item`: One-based index of the media item.
#[route(GET, "/media/video/{fingerprint}/item/{item}/placeholder/thumbnail")]
pub(crate) async fn media_video_item_placeholder_thumbnail(
  server: ServerExtension,
  Path((fingerprint, Ordinal(item))): Path<(Fingerprint, Ordinal)>,
  range: Option<TypedHeader<headers::Range>>,
) -> ServerResult<Resource> {
  block_in_place(|| {
    Ok(
      server
        .media_item(
          fingerprint,
          item,
          MediaType::Video,
          MediaItemResource::PlaceholderThumbnail,
        )?
        .range(range),
    )
  })
}

/// Serve `index.html` from `static` directory of mounted `package`.
///
/// `package`: Fingerprint, revision hash, or number of the mounted package.
#[route(GET, "/mount/{package}/")]
pub(crate) async fn mount(
  server: ServerExtension,
  server_config: ServerConfigExtension,
  package: Path<PackageIdentifier>,
  range: Option<TypedHeader<headers::Range>>,
) -> ServerResult<Resource> {
  mount_file(
    server,
    server_config,
    Path((*package, "index.html".parse().unwrap())),
    range,
  )
  .await
}

/// Serve `path` from `static` directory of mounted `package`.
///
/// `package`: Fingerprint, revision hash, or number of the mounted package.
/// `path`: Path of the file within the `static` directory.
#[route(GET, "/mount/{package}/{*path}")]
pub(crate) async fn mount_file(
  server: ServerExtension,
  server_config: ServerConfigExtension,
  Path((package, path)): Path<(PackageIdentifier, RelativePath)>,
  range: Option<TypedHeader<headers::Range>>,
) -> ServerResult<Resource> {
  block_in_place(|| {
    Ok(
      server
        .mount_file(
          !matches!(package, PackageIdentifier::Number(_)),
          &server_config.mounts,
          package,
          &path,
        )?
        .range(range),
    )
  })
}

/// Redirect to root of mounted `package`, with trailing slash.
///
/// `package`: Fingerprint, revision hash, or number of the mounted package.
#[route(GET, "/mount/{package}")]
pub(crate) async fn mount_redirect(Path(package): Path<PackageIdentifier>) -> Redirect {
  Redirect::permanent(&format!("/mount/{package}/"))
}

/// Display `package`.
///
/// `package`: Fingerprint, revision hash, or number of the package.
#[route(GET, "/package/{package}")]
pub(crate) async fn package(
  context: PageContext,
  server: ServerExtension,
  server_config: ServerConfigExtension,
  identifier: Path<PackageIdentifier>,
) -> PageResult<PackageHtml> {
  block_in_place(|| {
    Ok(
      server
        .package_html(*identifier, &server_config.mounts)?
        .page(context),
    )
  })
}

/// Display colophon of `package`.
///
/// `package`: Fingerprint, revision hash, or number of the package.
#[route(GET, "/package/{package}/colophon")]
pub(crate) async fn package_colophon(
  context: PageContext,
  server: ServerExtension,
  Path(identifier): Path<PackageIdentifier>,
) -> PageResult<PackageTextHtml> {
  block_in_place(|| {
    Ok(
      server
        .package_text_html(identifier, PackageText::Colophon)?
        .page(context),
    )
  })
}

/// Display revision history of `package`.
///
/// `package`: Revision hash or package number.
#[route(GET, "/package/{package}/history")]
pub(crate) async fn package_history(
  context: PageContext,
  server: ServerExtension,
  identifier: Path<RevisionIdentifier>,
) -> PageResult<HistoryHtml> {
  block_in_place(|| Ok(server.history_html(*identifier)?.page(context)))
}

/// Display media `item` of `package`.
///
/// `package`: Fingerprint, revision hash, or number of the package.
/// `item`: One-based index of the media item.
#[route(GET, "/package/{package}/item/{item}")]
pub(crate) async fn package_item(
  context: PageContext,
  server: ServerExtension,
  Path((identifier, Ordinal(index))): Path<(PackageIdentifier, Ordinal)>,
) -> PageResult<ItemHtml> {
  block_in_place(|| {
    let Resolved { fingerprint, .. } = server.resolve(identifier)?;

    let metadata = server.package_metadata(fingerprint)?;

    let media = metadata
      .media
      .as_ref()
      .context(server_error::PackageMediaMetadataNotFound { fingerprint })?;

    let ty = media.discriminant();

    let items = media
      .items()
      .context(server_error::MediaTypeDoesNotHaveItems { ty })?;

    ensure! {
      items.len() > index,
      server_error::MediaItemDoesNotExist {
        count: items.len(),
        fingerprint,
        index,
        noun: items.noun(),
      },
    }

    let text = if let Items::Text(items) = items {
      Some(server.text(fingerprint, &items[index].content.path)?)
    } else {
      None
    };

    Ok(
      ItemHtml {
        fingerprint,
        identifier,
        index,
        metadata,
        text,
      }
      .page(context),
    )
  })
}

/// Display license text `index` of `package`.
///
/// `package`: Fingerprint, revision hash, or number of the package.
/// `index`: One-based index of the license text.
#[route(GET, "/package/{package}/license/{index}")]
pub(crate) async fn package_license(
  context: PageContext,
  server: ServerExtension,
  Path((identifier, Ordinal(index))): Path<(PackageIdentifier, Ordinal)>,
) -> PageResult<PackageTextHtml> {
  block_in_place(|| {
    Ok(
      server
        .package_text_html(identifier, PackageText::License(index))?
        .page(context),
    )
  })
}

/// Display media of `package`.
///
/// `package`: Fingerprint, revision hash, or number of the package.
#[route(GET, "/package/{package}/media")]
pub(crate) async fn package_media(
  context: PageContext,
  server: ServerExtension,
  Path(identifier): Path<PackageIdentifier>,
) -> PageResult<MediaHtml> {
  block_in_place(|| {
    let Resolved {
      fingerprint,
      number,
      revision,
    } = server.resolve(identifier)?;

    let metadata = server.package_metadata(fingerprint)?;

    ensure! {
      metadata.media.is_some(),
      server_error::PackageMediaMetadataNotFound { fingerprint },
    }

    Ok(
      MediaHtml {
        fingerprint,
        identifier,
        metadata,
        number,
        revision,
      }
      .page(context),
    )
  })
}

/// Display readme of `package`.
///
/// `package`: Fingerprint, revision hash, or number of the package.
#[route(GET, "/package/{package}/readme")]
pub(crate) async fn package_readme(
  context: PageContext,
  server: ServerExtension,
  Path(identifier): Path<PackageIdentifier>,
) -> PageResult<PackageTextHtml> {
  block_in_place(|| {
    Ok(
      server
        .package_text_html(identifier, PackageText::Readme)?
        .page(context),
    )
  })
}

/// Display all packages.
#[route(GET, "/packages")]
pub(crate) async fn packages(
  context: PageContext,
  server: ServerExtension,
  query: Query<PackagesQuery>,
) -> PageResult<PackagesHtml> {
  let order = query.order.unwrap_or_default();
  let sort = query.sort.unwrap_or_default();

  block_in_place(|| {
    Ok(
      PackagesHtml {
        order,
        packages: server.packages(None, sort, order)?,
        sort,
      }
      .page(context),
    )
  })
}

/// Display user profile.
///
/// `username`: Username.
#[route(GET, "/@{username}")]
pub(crate) async fn profile(
  context: PageContext,
  server: ServerExtension,
  Path(username): Path<Username>,
  query: Query<PackagesQuery>,
) -> PageResult<ProfileHtml> {
  let order = query.order.unwrap_or_default();
  let sort = query.sort.unwrap_or_default();

  block_in_place(|| {
    Ok(
      ProfileHtml {
        order,
        packages: server.packages(Some(&username), sort, order)?,
        sort,
        username,
      }
      .page(context),
    )
  })
}

/// Serve readme of package with `fingerprint`.
///
/// `fingerprint`: Fingerprint of the package.
#[route(GET, "/readme/{fingerprint}")]
pub(crate) async fn readme(
  server: ServerExtension,
  fingerprint: Path<Fingerprint>,
  range: Option<TypedHeader<headers::Range>>,
) -> ServerResult<Resource> {
  block_in_place(|| {
    Ok(
      server
        .package_text(*fingerprint, PackageText::Readme)?
        .range(range),
    )
  })
}

/// Display registration form.
///
/// `invite`: Invite to redeem.
#[route(GET, "/register/{invite}")]
pub(crate) async fn register(
  _: LoggedOut,
  _: Public,
  url: Secure,
  context: PageContext,
  server: ServerExtension,
  Path(invite): Path<Invite>,
) -> PageResult<RegisterHtml> {
  block_in_place(|| {
    ensure!(server.has_invite(invite)?, server_error::InviteNotFound);

    Ok(
      RegisterHtml {
        invite,
        options: Passkey::options(invite, &url),
      }
      .page(context),
    )
  })
}

/// Process registration form.
///
/// `invite`: Invite to redeem.
#[route(POST, "/register/{invite}")]
pub(crate) async fn register_form(
  _: LoggedOut,
  _: Public,
  _: Secure,
  server: ServerExtension,
  invite: Path<Invite>,
  form: FormRequest<RegisterForm>,
) -> Result<SessionRedirect, PageError> {
  block_in_place(|| {
    Ok(SessionRedirect(server.redeem_invite(
      *invite,
      &form.credential,
      &form.username,
    )?))
  })
}

/// Serve static asset at `path`.
///
/// `path`: Path of the static asset.
#[route(GET, "/static/{*path}")]
pub(crate) async fn static_asset(_: Public, path: Path<String>) -> ServerResult<StaticAsset> {
  StaticAsset::get(&path)
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn endpoint() {
    let mut schemas = BTreeMap::new();

    assert!(api_gc_route(&mut schemas).endpoint.admin);
    assert!(!api_upload_file_route(&mut schemas).endpoint.admin);

    assert!(api_gc_route(&mut schemas).endpoint.authenticated);
    assert!(!api_file_route(&mut schemas).endpoint.authenticated);

    assert_eq!(
      register_form_route(&mut schemas).endpoint.request,
      Some(crate::reference::Request::Form {
        fields: vec![
          json::Field {
            description: "WebAuthn registration response.".into(),
            example: None,
            name: "credential".into(),
            optional: false,
            schema: "Passkey".into(),
          },
          json::Field {
            description:
              "Username for the new account. At most 40 characters matching\n`[a-z][a-z0-9-]*` \
               with no double or trailing hyphens."
                .into(),
            example: Some("vincent-ocasla".into()),
            name: "username".into(),
            optional: false,
            schema: "Username".into(),
          },
        ],
      }),
    );

    assert!(static_asset_route(&mut schemas).endpoint.public);
    assert!(!api_file_route(&mut schemas).endpoint.public);

    assert!(api_create_invite_route(&mut schemas).endpoint.secure);
    assert!(login_route(&mut schemas).endpoint.secure);
    assert!(!api_file_route(&mut schemas).endpoint.secure);

    assert_eq!(
      api_numbers_route(&mut schemas).endpoint.description,
      "List package numbers.",
    );

    assert!(api_file_route(&mut schemas).endpoint.range);
    assert!(!api_gc_route(&mut schemas).endpoint.range);

    assert_eq!(
      api_file_route(&mut schemas).endpoint.parameters,
      [crate::reference::Parameter::Hash]
    );

    assert_eq!(
      package_history_route(&mut schemas).endpoint.parameters,
      [crate::reference::Parameter::RevisionIdentifier],
    );

    assert_eq!(
      media_audio_item_route(&mut schemas).endpoint.parameters,
      [
        crate::reference::Parameter::Fingerprint,
        crate::reference::Parameter::Ordinal
      ],
    );

    assert_eq!(api_gc_route(&mut schemas).endpoint.query, []);

    assert_eq!(
      packages_route(&mut schemas).endpoint.query,
      [
        crate::reference::QueryParameter {
          default: "ascending".into(),
          description: "Package sort order.".into(),
          name: "order".into(),
          values: vec![
            json::Value {
              description: "Smallest first.".into(),
              value: "ascending".into(),
            },
            json::Value {
              description: "Largest first.".into(),
              value: "descending".into(),
            },
          ],
        },
        crate::reference::QueryParameter {
          default: "title".into(),
          description: "Package sort key.".into(),
          name: "sort".into(),
          values: vec![
            json::Value {
              description: "Title.".into(),
              value: "title".into(),
            },
            json::Value {
              description: "Creator.".into(),
              value: "creator".into(),
            },
            json::Value {
              description: "Year.".into(),
              value: "year".into(),
            },
            json::Value {
              description: "Media type.".into(),
              value: "media".into(),
            },
            json::Value {
              description: "Number of files.".into(),
              value: "files".into(),
            },
            json::Value {
              description: "Total size.".into(),
              value: "size".into(),
            },
          ],
        },
      ],
    );

    assert_eq!(
      file_with_path_route(&mut schemas).parameters,
      [
        crate::reference::PathParameter {
          description: "Hash of the file.".into(),
          name: "hash".into(),
        },
        crate::reference::PathParameter {
          description: "Path whose extension determines the content type.".into(),
          name: "path".into(),
        },
      ],
    );

    assert_eq!(api_gc_route(&mut schemas).endpoint.request, None);

    assert_eq!(
      api_upload_file_route(&mut schemas).endpoint.request,
      Some(crate::reference::Request::Bytes),
    );

    assert_eq!(
      api_missing_route(&mut schemas).endpoint.request,
      Some(crate::reference::Request::Deco {
        fields: vec![deco::Field {
          description: "Hashes to check for.".into(),
          n: 1,
          name: "hashes".into(),
          optional: false,
          schema: "SortedSet<Hash>".into(),
        }],
        limit: 1_048_576,
      }),
    );

    assert!(!schemas.contains_key("Request"));
    assert!(schemas.contains_key("SortedSet<Hash>"));

    assert_eq!(
      api_numbers_route(&mut schemas).endpoint.response,
      Some(crate::reference::Response::Deco {
        fields: vec![deco::Field {
          description: "Package numbers present on the server.".into(),
          n: 1,
          name: "numbers".into(),
          optional: false,
          schema: "SortedSet<UnsignedInteger>".into(),
        }],
      }),
    );

    assert_eq!(
      api_delete_number_route(&mut schemas).endpoint.response,
      None,
    );

    assert_eq!(
      api_file_route(&mut schemas).endpoint.response,
      Some(crate::reference::Response::File),
    );

    assert_eq!(
      home_route(&mut schemas).endpoint.response,
      Some(crate::reference::Response::Html),
    );

    assert_eq!(
      challenge_route(&mut schemas).endpoint.response,
      Some(crate::reference::Response::Json),
    );

    assert_eq!(
      favicon_route(&mut schemas).endpoint.response,
      Some(crate::reference::Response::Static),
    );

    assert_eq!(
      mount_redirect_route(&mut schemas).endpoint.response,
      Some(crate::reference::Response::Redirect),
    );

    assert_eq!(
      file_with_path_route(&mut schemas).endpoint.response,
      Some(crate::reference::Response::File),
    );

    assert!(!schemas.contains_key("Response"));
    assert!(schemas.contains_key("SortedSet<UnsignedInteger>"));
  }
}
