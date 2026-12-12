use {super::*, reqwest::blocking::Response};

struct Context {
  client: Client,
  progress_bar: ProgressBar,
}

#[derive(Parser)]
#[command(group = ArgGroup::new("target").required(true))]
pub(crate) struct Download {
  #[arg(help = AUTH_HELP, long, value_name = "KEY")]
  auth: Option<KeyName>,
  #[arg(
    group = "target",
    help = "Download file with <HASH>",
    long,
    value_name = "HASH"
  )]
  file: Option<Hash>,
  #[arg(
    group = "target",
    help = "Download package with <FINGERPRINT>",
    long,
    value_name = "FINGERPRINT"
  )]
  fingerprint: Option<Fingerprint>,
  #[arg(
    conflicts_with_all = ["file", "fingerprint"],
    help = "Require signature by <KEY>",
    long = "key",
    value_name = "KEY",
  )]
  keys: Vec<KeyIdentifier>,
  #[arg(
    help = "Download to <PATH>",
    value_hint = ValueHint::AnyPath,
    value_name = "PATH",
  )]
  output: Utf8PathBuf,
  #[arg(
    group = "target",
    help = "Download package with <REVISION>",
    long,
    value_name = "REVISION"
  )]
  revision: Option<RevisionHash>,
  #[arg(help = "Download from server at <URL>", long, value_name = "URL")]
  server: ServerUrl,
}

pub(crate) type Input = ();

pub(crate) type Output = ();

impl Download {
  fn download_file(options: &Options, client: &Client, hash: Hash, path: &Utf8Path) -> Result {
    let response = client.file(hash)?;

    let bar = ProgressBar::bytes(options, response.content_length().unwrap_or_default());

    Self::write_response(client, response, hash, path, &bar, None)?;

    Ok(())
  }

  fn download_package(
    &self,
    options: &Options,
    client: Client,
    fingerprint: Fingerprint,
    parents: Option<&NonEmptyOrderedSet<RevisionHash>>,
    signatures: BTreeSet<Attestation>,
  ) -> Result {
    let mut stack = vec![(Hash::from(fingerprint), self.output.clone(), None)];

    let mut directories = BTreeMap::new();

    let mut files = Vec::new();

    let mut metadata = None;

    let mut totals = None::<Totals>;

    let mut progress_bar = ProgressBar::items(options, 0, 0, "entries");

    while let Some((hash, path, expected)) = stack.pop() {
      let deco = client.file_bytes(hash)?;

      let directory =
        Directory::decode_from_slice(&deco).context(error::DecodeResponseDirectory {
          url: client.file_url(hash),
        })?;

      let actual = directory
        .totals()
        .context(error::DirectoryTotals { hash })?;

      if let Some((size, totals)) = expected {
        let actual_size = deco.len().into_u64();
        ensure! {
          actual_size == size,
          error::DownloadSizeMismatch {
            actual: actual_size,
            expected: size,
          },
        }

        actual
          .expect(totals)
          .context(error::DirectoryTotals { hash })?;

        progress_bar.inc(deco.len().into_u64());
      } else {
        totals.replace_none(actual);

        progress_bar.set_totals(actual.bytes(), actual.entries());

        if let Some(entry) = directory.entries.get(Metadata::DECO_FILENAME)
          && entry.ty() == EntryType::File
        {
          metadata = Some(entry.hash);
        }
      }

      progress_bar.item_done();

      directories.insert(hash, deco);

      for component in directory.entries.keys() {
        if component.is_reserved() {
          let path = path.join(component);
          let path = RelativePath::try_from(path.strip_prefix(&self.output).unwrap()).unwrap();
          return Err(error::ReservedFilename { path }.build());
        }
      }

      filesystem::create_dir_all(&path)?;

      for (component, entry) in directory.entries {
        let path = path.join(component);
        match entry.info {
          EntryInfo::File => files.push((entry.hash, path, entry.size)),
          EntryInfo::Directory { totals } => {
            stack.push((entry.hash, path, Some((entry.size, totals))));
          }
        }
      }
    }

    let totals = totals.unwrap();

    let mut context = Context {
      client,
      progress_bar,
    };

    for (hash, path, size) in &files {
      Self::download_package_file(&mut context, *hash, path, *size)?;
    }

    let mut builder = ArchiveBuilder::new();
    builder.files = directories;

    if let Some(expected) = metadata {
      let deco = filesystem::read(&self.output.join(Metadata::DECO_FILENAME))?;

      let actual = Hash::bytes(&deco);

      ensure! {
        actual == expected,
        error::DownloadHashMismatch { actual, expected },
      }

      builder.files.insert(expected, deco);
    }

    let package = Entry::directory(
      fingerprint.into(),
      builder.files[&fingerprint.into()].len().into_u64(),
      totals,
    );

    let archive = builder
      .build_package(
        package,
        parents,
        &signatures.into_iter().map(Decoded::Known).collect(),
        BTreeMap::new(),
      )
      .unwrap();

    let manifest = archive.unpack().unwrap();

    check_metadata(&self.output, &manifest.package)?;

    filesystem::write_atomic(
      &self.output.join(Manifest::FILENAME),
      archive.encode_to_vec(),
    )?;

    Ok(())
  }

  fn download_package_file(
    context: &mut Context,
    hash: Hash,
    path: &Utf8Path,
    size: u64,
  ) -> Result {
    ensure! {
      !filesystem::exists(path)?,
      error::FileAlreadyExists { path },
    }

    let response = context.client.file(hash)?;

    Self::write_response(
      &context.client,
      response,
      hash,
      path,
      &context.progress_bar,
      Some(size),
    )?;

    context.progress_bar.item_done();

    Ok(())
  }

  fn download_revision(&self, options: &Options, client: Client, hash: RevisionHash) -> Result {
    let keys = Keychain::resolve(options, &self.keys)?;

    let revision = client.file_bytes(hash.into())?;

    let revision = Revision::decode_strict(&revision).context(error::DecodeResponse {
      url: client.file_url(hash.into()),
    })?;

    let mut signatures = BTreeSet::new();

    let mut unknown = 0;

    let response = client.revision_opt(hash)?;

    if let Some(response) = &response {
      for &signature in &*response.signatures {
        let deco = client.file_bytes(signature)?;

        let signature =
          Decoded::<Attestation>::decode_from_slice(&deco).context(error::DecodeResponse {
            url: client.file_url(signature),
          })?;

        match signature {
          Decoded::Known(signature) => {
            signature.verify(hash)?;
            signatures.insert(signature);
          }
          Decoded::Unknown(_) => unknown += 1,
        }
      }
    }

    if unknown > 0 && !options.quiet {
      eprintln!("ignored {}", Count::new(unknown, "unrecognized signature"));
    }

    for (key, identifier) in keys {
      ensure! {
        signatures.iter().any(|signature| signature.public_key() == key),
        error::SignatureMissing { identifier: identifier.clone() },
      }
    }

    self.download_package(
      options,
      client,
      revision.package,
      revision.parents.as_ref(),
      signatures,
    )?;

    if let Some(response) = response
      && let [number] = *response.numbers
    {
      State {
        servers: BTreeMap::from([(
          self.server.to_string(),
          ServerState {
            number,
            revision: hash,
          },
        )]),
      }
      .save(&self.output)?;
    }

    Ok(())
  }

  pub(crate) fn run(self, options: Options) -> Result {
    ensure! {
      !filesystem::exists(&self.output)?,
      error::FileAlreadyExists { path: &self.output },
    }

    let client = Client::new(&options, self.server.clone(), self.auth.as_ref())?;

    if let Some(hash) = self.file {
      Self::download_file(&options, &client, hash, &self.output)
    } else if let Some(revision) = self.revision {
      self.download_revision(&options, client, revision)
    } else {
      self.download_package(
        &options,
        client,
        self.fingerprint.unwrap(),
        None,
        BTreeSet::new(),
      )
    }
  }

  fn write_response(
    client: &Client,
    mut response: Response,
    hash: Hash,
    path: &Utf8Path,
    bar: &ProgressBar,
    expected_size: Option<u64>,
  ) -> Result {
    let output_directory = path.containing_dir();

    let tempfile = transfer_tempfile(hash, output_directory)?;

    let mut writer = HashingWriter::new(tempfile);

    let size = response
      .copy_to(&mut bar.wrap_write(&mut writer))
      .with_context(|_| error::ResponseBody {
        url: client.file_url(hash),
      })?;

    let (actual, tempfile) = writer.finalize();

    ensure! {
      actual == hash,
      error::DownloadHashMismatch { actual, expected: hash },
    }

    if let Some(expected) = expected_size {
      ensure! {
        size == expected,
        error::DownloadSizeMismatch { actual: size, expected },
      }
    }

    tempfile
      .persist_noclobber(path)
      .map_err(|error| error.error)
      .context(filesystem_error::Io { path })?;

    Ok(())
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn key_conflicts_with_file() {
    assert_argument_conflict::<Download>(
      &[
        "--server",
        "http://127.0.0.1:1",
        "--file",
        Hash::EXAMPLE,
        "--key",
        "foo",
        "bar",
      ],
      "--file <HASH>",
      "--key <KEY>",
    );
  }

  #[test]
  fn key_conflicts_with_fingerprint() {
    assert_argument_conflict::<Download>(
      &[
        "--server",
        "http://127.0.0.1:1",
        "--fingerprint",
        Fingerprint::EXAMPLE,
        "--key",
        "foo",
        "bar",
      ],
      "--fingerprint <FINGERPRINT>",
      "--key <KEY>",
    );
  }

  #[test]
  fn revision_conflicts_with_fingerprint() {
    assert_argument_conflict::<Download>(
      &[
        "--server",
        "http://127.0.0.1:1",
        "--fingerprint",
        Fingerprint::EXAMPLE,
        "--revision",
        RevisionHash::EXAMPLE,
        "foo",
      ],
      "--fingerprint <FINGERPRINT>",
      "--revision <REVISION>",
    );
  }

  #[test]
  fn server_url_must_be_http_or_https() {
    assert_invalid_argument_value::<Download>(
      &["--server", "ftp://example.com"],
      "--server <URL>",
      "ftp://example.com",
      "URL scheme `ftp` not allowed, must be `http` or `https`",
    );
  }
}
