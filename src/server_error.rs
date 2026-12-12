use {super::*, axum::extract::rejection::FormRejection};

#[derive(Debug, Snafu)]
#[snafu(context(suffix(false)), visibility(pub(crate)))]
pub(crate) enum ServerError {
  #[snafu(display("admin key required"))]
  AdminRequired,
  #[snafu(display("API endpoint not found"))]
  ApiEndpointNotFound,
  #[snafu(display("malformed API version header `{value}`"))]
  ApiVersionMalformed { value: String },
  #[snafu(display(
    "unsupported API version {version}, this server supports API version {API_VERSION}",
  ))]
  ApiVersionUnsupported { version: u64 },
  #[snafu(display("package {fingerprint} artwork not found"))]
  ArtworkNotFound { fingerprint: Fingerprint },
  #[snafu(display("invalid authorization token"))]
  AuthorizationInvalid { source: TokenError },
  #[snafu(display("malformed authorization header"))]
  AuthorizationMalformed,
  #[snafu(display("missing authorization header"))]
  AuthorizationMissing,
  #[snafu(display("passkey challenge expired"))]
  ChallengeExpired,
  #[snafu(display("package {fingerprint} colophon not found"))]
  ColophonNotFound { fingerprint: Fingerprint },
  #[snafu(display("cross-origin request forbidden"))]
  CrossOriginRequest,
  #[snafu(context(false), display("failed to open database"))]
  Database { source: redb::DatabaseError },
  #[snafu(context(false), display("failed to commit database transaction"))]
  DatabaseCommit { source: redb::CommitError },
  #[snafu(context(false), display("database storage error"))]
  DatabaseStorage { source: redb::StorageError },
  #[snafu(context(false), display("failed to open database table"))]
  DatabaseTable { source: redb::TableError },
  #[snafu(context(false), display("failed to begin database transaction"))]
  DatabaseTransaction { source: redb::TransactionError },
  #[snafu(display("failed to read request body"))]
  DecoBody { source: axum::Error },
  #[snafu(display("failed to decode request body"))]
  DecoDecode { source: DecodeError },
  #[snafu(display("stored directory {hash} failed to decode"))]
  DirectoryCorrupt { hash: Hash, source: DecodeError },
  #[snafu(display("failed to decode directory {hash}"))]
  DirectoryDecode { hash: Hash, source: DecodeError },
  #[snafu(display(
    "directory {directory} references missing {ty} entry `{name}` with hash {hash}",
  ))]
  DirectoryEntryMissing {
    directory: Hash,
    hash: Hash,
    name: ComponentBuf,
    ty: EntryType,
  },
  #[snafu(display(
    "directory {directory} entry `{entry}` size mismatch, expected {expected} but found {actual}",
  ))]
  DirectoryEntrySizeMismatch {
    actual: u64,
    directory: Hash,
    entry: ComponentBuf,
    expected: u64,
  },
  #[snafu(display("directory {directory} entry `{entry}` totals error: {source}"))]
  DirectoryEntryTotals {
    directory: Hash,
    entry: ComponentBuf,
    source: TotalsError,
  },
  #[snafu(display("directory {hash} not found"))]
  DirectoryNotFound { hash: Hash },
  #[snafu(display("directory {directory} contains reserved filename `{name}`"))]
  DirectoryReservedFilename { directory: Hash, name: ComponentBuf },
  #[snafu(display("directory {hash} totals error"))]
  DirectoryTotals { hash: Hash, source: TotalsError },
  #[snafu(display("directory {directory} references unverified subdirectory {subdirectory}"))]
  DirectoryUnverified { directory: Hash, subdirectory: Hash },
  #[snafu(display("I/O error on file {hash}"))]
  FileIo { hash: Hash, source: io::Error },
  #[snafu(display("file with hash {hash} not found"))]
  FileNotFound { hash: Hash, source: io::Error },
  #[snafu(context(false), display("filesystem I/O error"))]
  Filesystem { source: FilesystemError },
  #[snafu(display("{source}"))]
  FingerprintParse { source: HexError },
  #[snafu(display("{source}"))]
  Form { source: FormRejection },
  #[snafu(display("{source}"))]
  HashParse { source: HexError },
  #[snafu(display("missing host header"))]
  HostMissing,
  #[snafu(display("host `{host}` not allowed, use `--domain {host}` to allow it"))]
  HostNotAllowed { host: String },
  #[snafu(display("HTTPS required"))]
  Insecure,
  #[snafu(display("response invalid"))]
  InvalidResponse { source: http::Error },
  #[snafu(display("invite with label `{label}` already exists"))]
  InviteLabelConflict { label: Line },
  #[snafu(display("invite not found"))]
  InviteNotFound,
  #[snafu(display("{source}"))]
  InviteParse { source: HexError },
  #[snafu(display("package {fingerprint} license text {index} not found"))]
  LicenseTextNotFound {
    fingerprint: Fingerprint,
    index: Ordinal,
  },
  #[snafu(display("already logged in"))]
  LoggedIn,
  #[snafu(display(
    "{noun} {index} does not exist, package {fingerprint} has {}",
    Count::new(*count, noun),
  ))]
  MediaItemDoesNotExist {
    count: usize,
    fingerprint: Fingerprint,
    index: Ordinal,
    noun: &'static str,
  },
  #[snafu(display("expected media type {expected} but package {fingerprint} is {actual}"))]
  MediaType {
    fingerprint: Fingerprint,
    actual: crate::MediaType,
    expected: crate::MediaType,
  },
  #[snafu(display("media type {ty} does not have items"))]
  MediaTypeDoesNotHaveItems { ty: crate::MediaType },
  #[snafu(display(
    "mounted package {fingerprint} has unexpected media type {media_type}, only web packages may \
     be mounted",
  ))]
  MountedPackageMediaType {
    fingerprint: Fingerprint,
    media_type: crate::MediaType,
  },
  #[snafu(display(
    "mounted package {fingerprint} has no media type, only web packages may be mounted",
  ))]
  MountedPackageNoMediaType { fingerprint: Fingerprint },
  #[snafu(display("{source}"))]
  NumberParse { source: NumberError },
  #[snafu(display("file `{path}` missing from package {fingerprint}"))]
  PackageFileMissing {
    fingerprint: Fingerprint,
    path: RelativePath,
  },
  #[snafu(display("file `{path}` not found in package {fingerprint}"))]
  PackageFileNotFound {
    fingerprint: Fingerprint,
    path: RelativePath,
  },
  #[snafu(display("package {fingerprint} not found"))]
  PackageFingerprintNotFound { fingerprint: Fingerprint },
  #[snafu(display("package {fingerprint} does not have media metadata"))]
  PackageMediaMetadataNotFound { fingerprint: Fingerprint },
  #[snafu(display("stored metadata for package {fingerprint} failed to decode"))]
  PackageMetadataCorrupt {
    fingerprint: Fingerprint,
    source: DecodeError,
  },
  #[snafu(display("failed to decode metadata for package {fingerprint}"))]
  PackageMetadataDecode {
    fingerprint: Fingerprint,
    source: DecodeError,
  },
  #[snafu(display("package {fingerprint} metadata references missing file `{path}`"))]
  PackageMetadataFileMissing {
    fingerprint: Fingerprint,
    path: RelativePath,
  },
  #[snafu(display("package {fingerprint} does not have metadata"))]
  PackageMetadataNotFound { fingerprint: Fingerprint },
  #[snafu(display("package {fingerprint} text file `{path}` is not valid UTF-8"))]
  PackageMetadataTextUtf8 {
    fingerprint: Fingerprint,
    path: RelativePath,
    source: Utf8Error,
  },
  #[snafu(display("package {fingerprint} not mounted"))]
  PackageNotMounted { fingerprint: Fingerprint },
  #[snafu(display("package number {number} not found"))]
  PackageNumberNotFound { number: u64 },
  #[snafu(display("package number {number} not owned by authenticated user"))]
  PackageNumberNotOwned { number: u64 },
  #[snafu(display("package {fingerprint} root directory is unverified"))]
  PackageRootUnverified { fingerprint: Fingerprint },
  #[snafu(display("stored text file `{path}` in package {fingerprint} is not valid UTF-8"))]
  PackageTextCorrupt {
    fingerprint: Fingerprint,
    path: RelativePath,
    source: FromUtf8Error,
  },
  #[snafu(display("package {fingerprint} is unverified"))]
  PackageUnverified { fingerprint: Fingerprint },
  #[snafu(display("page not found"))]
  PageNotFound,
  #[snafu(display("passkey already registered"))]
  PasskeyConflict,
  #[snafu(display("{source}"))]
  PasskeyInvalid { source: PasskeyError },
  #[snafu(display("passkey not found"))]
  PasskeyNotFound,
  #[snafu(display("video {index} in package {fingerprint} does not have a placeholder image"))]
  PlaceholderNotFound {
    fingerprint: Fingerprint,
    index: Ordinal,
  },
  #[snafu(display("public key {key} not found"))]
  PublicKeyNotFound { key: PublicKey },
  #[snafu(display("{source}"))]
  PublicKeyParse { source: HexError },
  #[snafu(display("public key {key} has already been registered by another user"))]
  PublicKeyTaken { key: PublicKey },
  #[snafu(display("package {fingerprint} readme not found"))]
  ReadmeNotFound { fingerprint: Fingerprint },
  #[snafu(display(
    "package number {number} is at revision {head} but revision's parent is {parent}",
  ))]
  RevisionConflict {
    head: RevisionHash,
    number: u64,
    parent: RevisionHash,
  },
  #[snafu(display("stored revision {revision} failed to decode"))]
  RevisionCorrupt {
    revision: RevisionHash,
    source: DecodeError,
  },
  #[snafu(display("failed to decode revision {revision}"))]
  RevisionDecode {
    revision: RevisionHash,
    source: DecodeError,
  },
  #[snafu(display("revision {revision} not found"))]
  RevisionNotFound { revision: RevisionHash },
  #[snafu(display(
    "revision {revision} has no parent but package number {number} is at revision {head}",
  ))]
  RevisionParentMissing {
    head: RevisionHash,
    number: u64,
    revision: RevisionHash,
  },
  #[snafu(display("revision {revision} references unknown parent revision {parent}"))]
  RevisionParentNotFound {
    parent: RevisionHash,
    revision: RevisionHash,
  },
  #[snafu(display("revision {revision} has parent revision {parent}"))]
  RevisionParentUnexpected {
    parent: RevisionHash,
    revision: RevisionHash,
  },
  #[snafu(display("failed to parse revision"))]
  RevisionParse { source: HexError },
  #[snafu(display("failed to decode signature {hash}"))]
  SignatureDecode { hash: Hash, source: DecodeError },
  #[snafu(display("signature {hash} is invalid"))]
  SignatureInvalid {
    hash: Hash,
    source: AttestationError,
  },
  #[snafu(display("signature not found"))]
  SignatureNotFound,
  #[snafu(display("{source}"))]
  SignatureParse { source: HexError },
  #[snafu(display("signature {hash} references unverified revision {revision}"))]
  SignatureRevisionUnverified { hash: Hash, revision: RevisionHash },
  #[snafu(display("failed to get current time"))]
  Time { source: SystemTimeError },
  #[snafu(display("package {fingerprint} uses unstable feature `{feature}`"))]
  UnstableFeature {
    feature: crate::UnstableFeature,
    fingerprint: Fingerprint,
  },
  #[snafu(display("error reading body of upload with hash {hash}"))]
  UploadBodyRead { hash: Hash, source: axum::Error },
  #[snafu(display("expected upload with hash {expected} but got {actual}"))]
  UploadHashMismatch { actual: Hash, expected: Hash },
  #[snafu(display("user not found"))]
  UserNotFound,
  #[snafu(display("username `{username}` is taken"))]
  UsernameTaken { username: Username },
  #[snafu(display(
    "writes forbidden, server must be started with `--admin-key` or `--unrestricted-writes`",
  ))]
  WriteForbidden,
}

impl ServerError {
  pub(crate) fn status_code(&self) -> StatusCode {
    match self {
      Self::AuthorizationInvalid { .. }
      | Self::AuthorizationMalformed
      | Self::AuthorizationMissing => StatusCode::UNAUTHORIZED,
      Self::Database { .. }
      | Self::DatabaseCommit { .. }
      | Self::DatabaseStorage { .. }
      | Self::DatabaseTable { .. }
      | Self::DatabaseTransaction { .. }
      | Self::FileIo { .. }
      | Self::Filesystem { .. }
      | Self::InvalidResponse { .. }
      | Self::MountedPackageMediaType { .. }
      | Self::MountedPackageNoMediaType { .. }
      | Self::PackageFileMissing { .. }
      | Self::DirectoryCorrupt { .. }
      | Self::PackageMetadataCorrupt { .. }
      | Self::PackageTextCorrupt { .. }
      | Self::RevisionCorrupt { .. }
      | Self::Time { .. } => StatusCode::INTERNAL_SERVER_ERROR,
      Self::ApiVersionMalformed { .. }
      | Self::ApiVersionUnsupported { .. }
      | Self::ChallengeExpired
      | Self::DecoBody { .. }
      | Self::DecoDecode { .. }
      | Self::DirectoryDecode { .. }
      | Self::DirectoryEntryMissing { .. }
      | Self::DirectoryEntrySizeMismatch { .. }
      | Self::DirectoryEntryTotals { .. }
      | Self::DirectoryReservedFilename { .. }
      | Self::DirectoryTotals { .. }
      | Self::DirectoryUnverified { .. }
      | Self::FingerprintParse { .. }
      | Self::HashParse { .. }
      | Self::HostMissing
      | Self::Insecure
      | Self::InviteParse { .. }
      | Self::NumberParse { .. }
      | Self::RevisionParse { .. }
      | Self::PackageMetadataDecode { .. }
      | Self::PackageMetadataFileMissing { .. }
      | Self::PackageMetadataTextUtf8 { .. }
      | Self::PackageRootUnverified { .. }
      | Self::PackageUnverified { .. }
      | Self::PasskeyInvalid { .. }
      | Self::PublicKeyParse { .. }
      | Self::RevisionDecode { .. }
      | Self::RevisionParentMissing { .. }
      | Self::RevisionParentNotFound { .. }
      | Self::RevisionParentUnexpected { .. }
      | Self::SignatureDecode { .. }
      | Self::SignatureInvalid { .. }
      | Self::SignatureParse { .. }
      | Self::SignatureRevisionUnverified { .. }
      | Self::UnstableFeature { .. }
      | Self::UploadBodyRead { .. }
      | Self::UploadHashMismatch { .. } => StatusCode::BAD_REQUEST,
      Self::ApiEndpointNotFound
      | Self::ArtworkNotFound { .. }
      | Self::ColophonNotFound { .. }
      | Self::DirectoryNotFound { .. }
      | Self::FileNotFound { .. }
      | Self::InviteNotFound
      | Self::LicenseTextNotFound { .. }
      | Self::MediaItemDoesNotExist { .. }
      | Self::MediaType { .. }
      | Self::MediaTypeDoesNotHaveItems { .. }
      | Self::PackageFileNotFound { .. }
      | Self::PackageFingerprintNotFound { .. }
      | Self::PackageMediaMetadataNotFound { .. }
      | Self::PackageMetadataNotFound { .. }
      | Self::PackageNotMounted { .. }
      | Self::PackageNumberNotFound { .. }
      | Self::PageNotFound
      | Self::PasskeyNotFound
      | Self::PlaceholderNotFound { .. }
      | Self::PublicKeyNotFound { .. }
      | Self::ReadmeNotFound { .. }
      | Self::RevisionNotFound { .. }
      | Self::SignatureNotFound
      | Self::UserNotFound => StatusCode::NOT_FOUND,
      Self::HostNotAllowed { .. } => StatusCode::MISDIRECTED_REQUEST,
      Self::InviteLabelConflict { .. }
      | Self::PasskeyConflict
      | Self::PublicKeyTaken { .. }
      | Self::RevisionConflict { .. }
      | Self::UsernameTaken { .. } => StatusCode::CONFLICT,
      Self::AdminRequired
      | Self::CrossOriginRequest
      | Self::LoggedIn
      | Self::PackageNumberNotOwned { .. }
      | Self::WriteForbidden => StatusCode::FORBIDDEN,
      Self::Form { source } => match source {
        FormRejection::InvalidFormContentType(_) => StatusCode::UNSUPPORTED_MEDIA_TYPE,
        _ => StatusCode::BAD_REQUEST,
      },
    }
  }
}

impl IntoResponse for ServerError {
  fn into_response(self) -> Response {
    let body = self.to_string();
    (self.status_code(), Extension(Arc::new(self)), body).into_response()
  }
}
