//! `filepack` is a tool for hashing directories.
//!
//! `filepack create` creates a manifest which commits to the content of the
//! current directory and its children.
//!
//! `filepack verify` verifies a manifest against the content of the current
//! directory and its children.
//!
//! This can be used to detect accidental corruption or modification. If
//! `filepack verify` succeeds, the contents of the directory have not changed.
//!
//! A manifest can also be used to guard against intentional corruption, as
//! long as the manifest itself is kept secure.
//!
//! The `filepack` library crate is not intended for general consumption, and
//! exists only to facilitate code-sharing between the `filepack` binary and
//! integration tests. As such, it should not be used by outside consumers, and
//! provides no semantic versioning guarantees.

use {
  self::{
    application::Application,
    archive::Archive,
    archive_builder::ArchiveBuilder,
    archive_error::ArchiveError,
    arguments::Arguments,
    array_decoder::ArrayDecoder,
    array_encoder::ArrayEncoder,
    assertion::Assertion,
    attestation_error::AttestationError,
    attribute::Attribute,
    audio::Audio,
    audio_codec::AudioCodec,
    audio_error::AudioError,
    audio_format::AudioFormat,
    audio_metadata::AudioMetadata,
    audio_position_error::AudioPositionError,
    authenticated::Authenticated,
    base64::Base64,
    bit_reader::BitReader,
    bytes_error::BytesError,
    cause::Cause,
    challenge::Challenge,
    checked_url::CheckedUrl,
    chroma_subsampling::ChromaSubsampling,
    claims::Claims,
    client::Client,
    color_info::ColorInfo,
    color_type::ColorType,
    component::Component,
    component_buf::ComponentBuf,
    component_error::ComponentError,
    compression::Compression,
    content::Content,
    context::Context,
    credential_id::CredentialId,
    credential_key::CredentialKey,
    database_metadata::DatabaseMetadata,
    date::Date,
    deco_request::DecoRequest,
    deco_response::DecoResponse,
    decode_error::DecodeError,
    decode_owned::DecodeOwned,
    descendants::Descendants,
    describe::Describe,
    dimensions::Dimensions,
    directory_tree::DirectoryTree,
    directory_tree_entry::DirectoryTreeEntry,
    display_bitrate::DisplayBitrate,
    display_bits_per_pixel::DisplayBitsPerPixel,
    display_duration::DisplayDuration,
    display_frame_rate::DisplayFrameRate,
    display_json::DisplayJson,
    display_millis::DisplayMillis,
    display_path::DisplayPath,
    display_private_key::DisplayPrivateKey,
    display_sample_rate::DisplaySampleRate,
    domain::Domain,
    ed25519_signature::Ed25519Signature,
    embedded_image::EmbeddedImage,
    entry_info::{EntryInfo, EntryType},
    envelope::Envelope,
    error::Error,
    exif_decoder::ExifDecoder,
    exif_error::ExifError,
    file::File,
    filesystem_error::FilesystemError,
    flac_decoder::FlacDecoder,
    float_ext::FloatExt,
    form_request::FormRequest,
    format::Format,
    functions::{
      check_case, check_metadata, current_dir, decode_path, default, file_href, format_size, now,
      parse_number, transfer_tempfile, verify_subpackage,
    },
    hashing_writer::HashingWriter,
    head::Head,
    hex::Hex,
    hex_error::HexError,
    host::Host,
    host_error::HostError,
    image::Image,
    image_format::ImageFormat,
    image_metadata::ImageMetadata,
    info::Info,
    info_builder::InfoBuilder,
    invalid_public_key::InvalidPublicKey,
    invite::Invite,
    iso8601_duration::Iso8601Duration,
    item::Item,
    items::Items,
    json::Json,
    json_formatter::JsonFormatter,
    json_response::JsonResponse,
    key_identifier::KeyIdentifier,
    key_identifier_error::KeyIdentifierError,
    key_name::KeyName,
    key_type::KeyType,
    keychain::Keychain,
    language_error::LanguageError,
    license::License,
    license_error::LicenseError,
    line::Line,
    line_error::LineError,
    link::Link,
    lint_error::LintError,
    lint_selector::LintSelector,
    linter::Linter,
    logged_out::LoggedOut,
    m4a_decoder::M4aDecoder,
    m4a_error::M4aError,
    magic::Magic,
    malformed_error::MalformedError,
    map_decoder::MapDecoder,
    map_encoder::MapEncoder,
    media::Media,
    media_item::MediaItem,
    media_item_resource::MediaItemResource,
    message::Message,
    mode::Mode,
    mount::Mount,
    mount_error::MountError,
    mp3_decoder::Mp3Decoder,
    mp3_error::Mp3Error,
    mp4_decoder::Mp4Decoder,
    mp4_error::Mp4Error,
    number::Number,
    number_error::NumberError,
    open_graph_image::OpenGraphImage,
    options::Options,
    or::Or,
    order::Order,
    ordinal::Ordinal,
    orientation::Orientation,
    owo_colorize_ext::OwoColorizeExt,
    package_identifier_error::PackageIdentifierError,
    package_metadata::PackageMetadata,
    package_summary::PackageSummary,
    package_text::PackageText,
    packager::Packager,
    page_error::PageError,
    passkey::Passkey,
    passkey_error::PasskeyError,
    path_error::PathError,
    path_extractor::PathExtractor,
    percent_encode::PercentEncode,
    private_key_error::PrivateKeyError,
    progress_bar::ProgressBar,
    public::Public,
    public_key_error::PublicKeyError,
    relative_path::RelativePath,
    reqwest_response_ext::ReqwestResponseExt,
    resolved::Resolved,
    resource::Resource,
    resource_type::ResourceType,
    revision_hash::RevisionHash,
    rights::Rights,
    rotation::Rotation,
    secure::Secure,
    server::Server,
    server_error::ServerError,
    server_url::ServerUrl,
    server_url_error::ServerUrlError,
    session::Session,
    session_redirect::SessionRedirect,
    shell::Shell,
    shortcut::Shortcut,
    signature::Signature,
    signature_error::SignatureError,
    sort::Sort,
    sort_key::SortKey,
    static_asset::StaticAsset,
    stem::Stem,
    style::Style,
    subcommand::Subcommand,
    subcommand::serve::route::Route,
    templates::{ErrorHtml, PageHtml},
    text::Text,
    text_format::TextFormat,
    ticked::Ticked,
    time::Time,
    time_error::TimeError,
    token_error::TokenError,
    totals_error::TotalsError,
    track::Track,
    track_codec::TrackCodec,
    track_info::TrackInfo,
    type_name::TypeName,
    unknown_error::UnknownError,
    url_error::UrlError,
    user::User,
    username::Username,
    username_error::UsernameError,
    utf8_path_ext::Utf8PathExt,
    validate::Validate,
    video::Video,
    video_error::VideoError,
    video_format::VideoFormat,
    video_metadata::VideoMetadata,
    walk::Walk,
    webm_decoder::WebmDecoder,
    xmp_error::XmpError,
  },
  axum::{
    Extension,
    body::Body,
    http::{self, HeaderName, Method, StatusCode, header},
    response::{IntoResponse, Response},
  },
  axum_extra::{TypedHeader, headers},
  blake3::Hasher,
  boilerplate::{Boilerplate, Trusted},
  camino::{Utf8Component, Utf8Path, Utf8PathBuf},
  clap::{ArgGroup, ColorChoice, CommandFactory, Parser, ValueEnum, ValueHint},
  clap_complete::{ArgValueCandidates, CompleteEnv, CompletionCandidate},
  claxon::FlacReader,
  filepack_derive::{Decode, DecodeFromStr, Encode, EncodeDisplay, Json, Magic, route},
  futures_util::StreamExt,
  humansize::{BINARY, BaseUnit, DECIMAL, FormatSizeOptions, SizeFormatter},
  icu_normalizer::ComposingNormalizerBorrowed,
  id3::TagLike,
  lexiclean::Lexiclean,
  mime::Mime,
  num_traits::One,
  owo_colors::Styled,
  regex::Regex,
  serde::{Deserialize, Serialize, Serializer},
  serde_json::json,
  serde_with::{
    DeserializeFromStr, MapPreventDuplicates, SerializeDisplay, SetPreventDuplicates, serde_as,
    skip_serializing_none,
  },
  snafu::{ErrorCompat, IntoError, OptionExt as _, ResultExt, Snafu, ensure},
  std::{
    backtrace::{Backtrace, BacktraceStatus},
    borrow::Borrow,
    borrow::Cow,
    cmp::Ordering,
    collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque},
    env,
    fmt::{self, Debug, Display, Formatter},
    fs::{self, Permissions},
    io::{self, BufReader, IsTerminal, Read, Seek, SeekFrom, Write},
    iter, mem,
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, TcpStream},
    num::{NonZeroUsize, ParseIntError},
    ops::{Bound, Deref},
    path::{Path, PathBuf},
    process::{self, ExitCode},
    ptr, slice,
    str::{self, FromStr, Utf8Error},
    string::FromUtf8Error,
    sync::{
      Arc, LazyLock, Mutex,
      atomic::{self, AtomicU64},
    },
    time::{Duration, Instant, SystemTime, SystemTimeError, UNIX_EPOCH},
    vec,
  },
  strum::{
    Display, EnumDiscriminants, EnumIter, EnumString, FromRepr, IntoDiscriminant, IntoEnumIterator,
    IntoStaticStr, VariantArray,
  },
  tempfile::{NamedTempFile, TempPath},
  tokio::io::{AsyncReadExt, AsyncWriteExt},
  tokio_util::io::ReaderStream,
  unicase::UniCase,
  unindent::unindent,
  url::Url,
  usized::IntoU64,
  walkdir::WalkDir,
  zune_jpeg::{JpegDecoder, SampleRatios, zune_core::colorspace::ColorSpace},
};

#[cfg(test)]
use {
  authenticator::Authenticator,
  jpeg_builder::JpegBuilder,
  std::assert_matches,
  tempfile::TempDir,
  test::{
    assert_argument_conflict, assert_deco, assert_deco_eq, assert_encoding,
    assert_invalid_argument_value, assert_missing_argument, assert_redb_impls, exif, tempdir,
    with_unknown_field,
  },
  webm_builder::WebmBuilder,
};

pub use self::{
  bytes::Bytes,
  count::Count,
  decode::Decode,
  decode_options::DecodeOptions,
  decoded::Decoded,
  decoder::Decoder,
  directory::Directory,
  directory_ext::DirectoryExt,
  encode::Encode,
  encoder::Encoder,
  entry::Entry,
  fingerprint::Fingerprint,
  flac_builder::FlacBuilder,
  functions::{gradient, gradient_alpha, install_default_crypto_provider},
  hash::Hash,
  iterator_ext::IteratorExt,
  language::Language,
  lint_error::Lint,
  lint_group::LintGroup,
  loader::Loader,
  magic_type::MagicType,
  manifest::Manifest,
  media::MediaType,
  metadata::Metadata,
  mp3_builder::Mp3Builder,
  mp4_builder::Mp4Builder,
  non_empty_ordered_set::NonEmptyOrderedSet,
  option_ext::OptionExt,
  package_identifier::PackageIdentifier,
  page::Page,
  page_context::PageContext,
  png_builder::PngBuilder,
  private_key::PrivateKey,
  public_key::PublicKey,
  reference::Reference,
  revision::Revision,
  server_state::ServerState,
  sorted_set::SortedSet,
  state::State,
  tag::Tag,
  totals::Totals,
  unstable_feature::UnstableFeature,
};

#[macro_use]
mod macros;
#[cfg(test)]
#[macro_use]
mod test;

pub mod api;
mod application;
mod archive;
mod archive_builder;
mod archive_error;
mod arguments;
mod array_decoder;
mod array_encoder;
mod assertion;
mod attestation_error;
mod attribute;
mod audio;
mod audio_codec;
mod audio_error;
mod audio_format;
mod audio_metadata;
mod audio_position_error;
mod authenticated;
mod base64;
mod bit_reader;
mod bytes;
mod bytes_error;
mod cause;
mod challenge;
mod checked_url;
mod chroma_subsampling;
mod claims;
mod client;
mod color_info;
mod color_type;
mod component;
mod component_buf;
mod component_error;
mod compression;
mod content;
mod context;
mod count;
mod credential_id;
mod credential_key;
mod database_metadata;
mod date;
pub mod deco;
mod deco_request;
mod deco_response;
mod decode;
mod decode_error;
mod decode_options;
mod decode_owned;
mod decoded;
mod decoder;
mod descendants;
mod describe;
mod dimensions;
mod directory;
mod directory_ext;
mod directory_tree;
mod directory_tree_entry;
mod display_bitrate;
mod display_bits_per_pixel;
mod display_duration;
mod display_frame_rate;
mod display_json;
mod display_millis;
mod display_path;
mod display_private_key;
mod display_sample_rate;
mod domain;
mod ed25519_signature;
mod embedded_image;
mod encode;
mod encoder;
mod entry;
mod entry_info;
mod envelope;
mod error;
mod exif_decoder;
mod exif_error;
mod file;
mod filesystem;
mod filesystem_error;
mod fingerprint;
mod flac_builder;
mod flac_decoder;
mod float_ext;
mod form_request;
mod format;
mod functions;
mod hash;
mod hashing_writer;
mod head;
pub mod hex;
mod hex_error;
mod host;
mod host_error;
mod image;
mod image_format;
mod image_metadata;
mod info;
mod info_builder;
mod invalid_public_key;
mod invite;
mod iso8601_duration;
mod item;
mod items;
mod iterator_ext;
pub mod json;
mod json_formatter;
mod json_response;
mod key_identifier;
mod key_identifier_error;
mod key_name;
mod key_type;
mod keychain;
mod language;
mod language_error;
mod license;
mod license_error;
mod line;
mod line_error;
mod link;
mod lint_error;
mod lint_group;
mod lint_selector;
mod linter;
mod loader;
mod logged_out;
mod m4a_decoder;
mod m4a_error;
mod magic;
mod magic_type;
mod malformed_error;
mod manifest;
mod map_decoder;
mod map_encoder;
mod media;
mod media_item;
mod media_item_resource;
mod message;
mod metadata;
mod mode;
mod mount;
mod mount_error;
mod mp3_builder;
mod mp3_decoder;
mod mp3_error;
mod mp4;
mod mp4_builder;
mod mp4_decoder;
mod mp4_error;
mod non_empty_ordered_set;
mod number;
mod number_error;
mod open_graph_image;
mod option_ext;
mod options;
mod or;
mod order;
mod ordinal;
mod orientation;
mod owo_colorize_ext;
mod package_identifier;
mod package_identifier_error;
mod package_metadata;
mod package_summary;
mod package_text;
mod packager;
mod page;
mod page_context;
mod page_error;
mod passkey;
mod passkey_error;
mod path_error;
mod path_extractor;
mod percent_encode;
mod png_builder;
mod private_key;
mod private_key_error;
mod progress_bar;
mod public;
mod public_key;
mod public_key_error;
mod re;
pub mod reference;
mod relative_path;
mod reqwest_response_ext;
mod resolved;
mod resource;
mod resource_type;
mod revision;
mod revision_hash;
mod rights;
mod rotation;
mod secure;
mod server;
mod server_error;
mod server_state;
mod server_url;
mod server_url_error;
mod session;
mod session_redirect;
mod shell;
mod shortcut;
mod signature;
mod signature_error;
mod sort;
mod sort_key;
mod sorted_set;
mod state;
mod static_asset;
mod stem;
mod style;
mod subcommand;
mod tag;
pub mod templates;
mod text;
mod text_format;
mod ticked;
mod time;
mod time_error;
mod token_error;
mod totals;
mod totals_error;
mod track;
mod track_codec;
mod track_info;
mod type_name;
mod unknown_error;
mod unstable_feature;
mod url_error;
mod user;
mod username;
mod username_error;
mod utf8_path_ext;
mod validate;
mod video;
mod video_error;
mod video_format;
mod video_metadata;
mod walk;
mod webm_decoder;
mod xmp;
mod xmp_error;
pub mod yaml;

#[cfg(test)]
mod authenticator;
#[cfg(test)]
mod derive;
#[cfg(test)]
mod jpeg_builder;
#[cfg(test)]
mod webm_builder;

const API_VERSION: u64 = 0;
const API_VERSION_HEADER: HeaderName = HeaderName::from_static("filepack-api-version");
const UNTITLED_PACKAGE: &str = "Untitled package";

const KIB: usize = 1 << 10;
const MIB: usize = KIB << 10;

type Result<T = (), E = Error> = std::result::Result<T, E>;

type DecodeResult<T = ()> = Result<T, DecodeError>;
type FilesystemResult<T = ()> = Result<T, FilesystemError>;
type PageResult<T> = Result<PageHtml<T>, PageError>;
type ServerResult<T = ()> = Result<T, ServerError>;

type Attestation = Signature<RevisionHash>;
type Token = Signature<Claims>;

type PublicKeyBytes = [u8; PublicKey::LEN];

fn initialize_tracing() -> Result<(), Box<dyn std::error::Error>> {
  use {
    tracing::level_filters::LevelFilter,
    tracing_subscriber::{EnvFilter, layer::SubscriberExt, util::SubscriberInitExt},
  };

  #[cfg(not(target_os = "linux"))]
  use tracing_subscriber::layer::Identity;

  #[cfg(target_os = "linux")]
  fn journal_layer() -> Result<Option<tracing_journald::Layer>, Box<dyn std::error::Error>> {
    Ok(Some(tracing_journald::layer()?))
  }

  #[cfg(not(target_os = "linux"))]
  #[expect(clippy::unnecessary_wraps)]
  fn journal_layer() -> Result<Option<Identity>, Box<dyn std::error::Error>> {
    Ok(None)
  }

  #[cfg(unix)]
  fn stderr_is_journal() -> io::Result<bool> {
    use std::os::{fd::AsFd, unix::fs::MetadataExt};

    let Ok(journal_stream) = env::var("JOURNAL_STREAM") else {
      return Ok(false);
    };

    let metadata = fs::File::from(io::stderr().as_fd().try_clone_to_owned()?).metadata()?;

    Ok(journal_stream == format!("{}:{}", metadata.dev(), metadata.ino()))
  }

  #[cfg(not(unix))]
  #[expect(clippy::unnecessary_wraps)]
  fn stderr_is_journal() -> io::Result<bool> {
    Ok(false)
  }

  let filter = EnvFilter::builder()
    .with_default_directive(LevelFilter::ERROR.into())
    .with_env_var("FILEPACK_LOG")
    .from_env()?;

  let journal = if stderr_is_journal()? {
    journal_layer()?
  } else {
    None
  };

  let stderr = journal.is_none().then(|| {
    tracing_subscriber::fmt::layer()
      .with_ansi(Style::stderr().color())
      .with_writer(io::stderr)
  });

  tracing_subscriber::registry()
    .with(filter)
    .with(journal)
    .with(stderr)
    .try_init()?;

  Ok(())
}

pub fn run() -> ExitCode {
  CompleteEnv::with_factory(Arguments::command)
    .var("FILEPACK_COMPLETE")
    .complete();

  if let Err(err) = initialize_tracing() {
    eprintln!("failed to initialize tracing: {err}");
    return ExitCode::FAILURE;
  }

  if let Err(err) = Arguments::parse().run() {
    let style = Style::stderr();
    eprintln!(
      "{}: {}",
      "error".style(style.error()),
      err.style(style.message()),
    );

    let causes = err.causes();
    for (i, cause) in causes.iter().enumerate() {
      eprintln!(
        "       {}─ {cause}",
        if i == causes.len() - 1 { '└' } else { '├' }
      );
    }

    if let Some(backtrace) = err.backtrace()
      && backtrace.status() == BacktraceStatus::Captured
    {
      eprintln!();
      eprintln!("backtrace:");
      eprintln!("{backtrace}");
    }

    return ExitCode::FAILURE;
  }

  ExitCode::SUCCESS
}
