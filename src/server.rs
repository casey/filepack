use {
  self::{
    database_metadata::DatabaseMetadata, deco_value::DecoValue, invite_record::InviteRecord,
    mount_error::MountError, number_record::NumberRecord, passkey_record::PasskeyRecord,
    sort_key::SortKey, user_record::UserRecord,
  },
  super::*,
  redb::{
    Database, MultimapTableDefinition, ReadOnlyTable, ReadableDatabase, ReadableTable,
    ReadableTableMetadata, TableDefinition,
  },
  templates::{AccountHtml, HistoryHtml, KeyHtml, PackageHtml, PackageTextHtml},
};

pub(crate) use self::{
  login::Login, media_item_resource::MediaItemResource, mount::Mount, principal::Principal,
  resolved::Resolved, resource::Resource, user::User,
};

macro_rules! multimap_table {
  { $name:ident, $table:literal, $key:ty, $value:ty } => {
    const $name: MultimapTableDefinition<$key, $value> = MultimapTableDefinition::new($table);
  }
}

macro_rules! table {
  { $name:ident, $table:literal, $key:ty, $value:ty } => {
    const $name: TableDefinition<$key, $value> = TableDefinition::new($table);
  }
}

mod database_metadata;
mod deco_value;
mod invite_record;
mod login;
mod media_item_resource;
mod mount;
mod mount_error;
mod number_record;
mod passkey_record;
mod principal;
mod resolved;
mod resource;
mod sort_key;
mod user;
mod user_record;

table! { DIRECTORIES, "directories", Hash, () }
table! { INVITES, "invites", Hash, DecoValue<InviteRecord> }
table! { KEYS, "keys", PublicKeyBytes, User }
table! { METADATA, "metadata", DatabaseMetadata, u64 }
table! { NUMBERS, "numbers", u64, DecoValue<NumberRecord> }
table! { PACKAGES, "packages", Fingerprint, () }
table! { PASSKEYS, "passkeys", passkey::CredentialId, DecoValue<PasskeyRecord> }
table! { REVISIONS, "revisions", RevisionHash, () }
table! { SESSIONS, "sessions", Hash, User }
table! { SIGNATURES, "signatures", (RevisionHash, PublicKeyBytes), Hash }
table! { USERNAMES, "usernames", Username, User }
table! { USERS, "users", User, DecoValue<UserRecord> }

multimap_table! { HEADS, "heads", RevisionHash, u64 }

const SCHEMA_VERSION: u64 = 18;

pub(crate) struct Server {
  challenges: Mutex<VecDeque<(passkey::Challenge, Instant)>>,
  database: Database,
  files: Utf8PathBuf,
  incoming: Utf8PathBuf,
  unstable: bool,
  users: AtomicU64,
}

impl Server {
  pub(crate) fn account(&self, user: User) -> ServerResult<AccountHtml> {
    let record = self
      .database
      .begin_read()?
      .open_table(USERS)?
      .get(user)?
      .context(server_error::UserNotFound)?
      .value();

    Ok(AccountHtml {
      key: record.key,
      username: record.username,
    })
  }

  pub(crate) fn artwork(
    &self,
    fingerprint: Fingerprint,
    thumbnail: bool,
  ) -> ServerResult<Resource> {
    let metadata = self.package_metadata(fingerprint)?;

    let artwork = metadata
      .artwork
      .as_ref()
      .context(server_error::ArtworkNotFound { fingerprint })?;

    let image = if thumbnail && let Some(thumbnail) = metadata.thumbnail(&artwork.path) {
      thumbnail
    } else {
      artwork
    };

    let hash = self.verified_package_file(fingerprint, &image.path)?;

    let stem = if thumbnail {
      Stem::Thumbnail
    } else {
      Stem::Artwork
    };

    Ok(
      self
        .open_file(hash)?
        .filename(stem.filename(&image.format))
        .ty(image.resource_type()),
    )
  }

  #[cfg(test)]
  pub(crate) fn challenge(&self) -> passkey::Challenge {
    self.challenges.lock().unwrap().back().unwrap().0
  }

  pub(crate) fn create_challenge(&self) -> passkey::Challenge {
    let now = Instant::now();

    let challenge = passkey::Challenge::generate();

    let mut challenges = self.challenges.lock().unwrap();

    while challenges.front().is_some_and(|(_, expiry)| *expiry <= now) {
      challenges.pop_front();
    }

    challenges.push_back((challenge, now + passkey::Challenge::TTL));

    challenge
  }

  pub(crate) fn create_invite(&self, label: &Line) -> ServerResult<Invite> {
    let now = now().context(server_error::Time)?;

    let tx = self.database.begin_write()?;

    let invite = Invite::generate();

    {
      let mut invites = tx.open_table(INVITES)?;

      invites.retain(|_invite, record| record.expiry > now)?;

      for entry in invites.iter()? {
        ensure!(
          entry?.1.value().label != *label,
          server_error::InviteLabelConflict {
            label: label.clone(),
          },
        );
      }

      invites.insert(
        &invite.hash(),
        InviteRecord {
          expiry: now + Invite::TTL.as_secs(),
          label: label.clone(),
        },
      )?;
    }

    tx.commit()?;

    Ok(invite)
  }

  pub(crate) fn delete_number(&self, number: u64, principal: Principal) -> ServerResult {
    let tx = self.database.begin_write()?;

    {
      let mut numbers = tx.open_table(NUMBERS)?;

      let record = numbers
        .get(&number)?
        .context(server_error::PackageNumberNotFound { number })?
        .value();

      ensure!(
        principal.authorized(record.owner),
        server_error::PackageNumberNotOwned { number },
      );

      numbers.remove(&number)?;

      tx.open_multimap_table(HEADS)?
        .remove(&record.head, &number)?;
    }

    tx.commit()?;

    Ok(())
  }

  pub(crate) fn directory(&self, hash: Hash) -> ServerResult<Directory> {
    let tx = self.database.begin_read()?;

    let directories = tx.open_table(DIRECTORIES)?;

    self.directory_ext(&directories, hash)
  }

  pub(crate) fn directory_ext(
    &self,
    directories: &ReadOnlyTable<Hash, ()>,
    hash: Hash,
  ) -> ServerResult<Directory> {
    ensure!(
      directories.get(&hash)?.is_some(),
      server_error::DirectoryNotFound { hash },
    );

    self.read_directory(hash)
  }

  fn file_path(&self, hash: Hash) -> Utf8PathBuf {
    self.files.join(hash.to_string())
  }

  pub(crate) fn files(&self) -> ServerResult<Vec<Hash>> {
    let context = filesystem_error::Io { path: &self.files };

    let mut files = Vec::new();

    for entry in fs::read_dir(&self.files).context(context)? {
      let entry = entry.context(context)?;

      let Ok(name) = entry.file_name().into_string() else {
        continue;
      };

      if let Ok(hash) = name.parse() {
        files.push(hash);
      }
    }

    files.sort();

    Ok(files)
  }

  pub(crate) fn fingerprints(&self) -> ServerResult<BTreeSet<Fingerprint>> {
    let tx = self.database.begin_read()?;

    tx.open_table(PACKAGES)?
      .iter()?
      .map(|entry| Ok(entry?.0.value()))
      .collect()
  }

  pub(crate) fn gc(&self, mounts: &[Mount]) -> ServerResult<api::gc::Response> {
    let mut response = self.gc_database(mounts)?;

    let (bytes, files) = self.gc_files()?;

    assert_eq!(mem::replace(&mut response.bytes, bytes), 0);
    assert!(mem::replace(&mut response.files, files.into()).is_empty());

    Ok(response)
  }

  fn gc_database(&self, mounts: &[Mount]) -> ServerResult<api::gc::Response> {
    let tx = self.database.begin_write()?;

    let mut marked = HashSet::new();

    let mut directories_removed = BTreeSet::new();

    let mut packages_removed = BTreeSet::new();

    let mut revisions_removed = BTreeSet::new();

    let mut signatures_removed = BTreeSet::new();

    {
      let mut directories = tx.open_table(DIRECTORIES)?;

      let mut packages = tx.open_table(PACKAGES)?;

      let mut revisions = tx.open_table(REVISIONS)?;

      let mut signatures = tx.open_table(SIGNATURES)?;

      let mut directory_stack = Vec::new();

      let mut visited_directories = HashSet::new();

      let mut revision_stack = tx
        .open_table(NUMBERS)?
        .iter()?
        .map(|entry| Ok(entry?.1.value().head))
        .collect::<ServerResult<Vec<RevisionHash>>>()?;

      for mount in mounts {
        match mount.package {
          PackageIdentifier::Fingerprint(fingerprint) => {
            if packages.get(&fingerprint)?.is_some() {
              directory_stack.push(fingerprint.into());
            }
          }
          PackageIdentifier::Number(_) => {}
          PackageIdentifier::RevisionHash(revision) => {
            if revisions.get(&revision)?.is_some() {
              revision_stack.push(revision);
            }
          }
        }
      }

      while let Some(current) = revision_stack.pop() {
        if !marked.insert(current.into()) {
          continue;
        }

        let revision = self.read_revision(current)?;

        directory_stack.push(revision.package.into());

        revision_stack.extend(revision.parents());
      }

      for entry in revisions
        .extract_from_if::<RevisionHash, _>(.., |revision, ()| !marked.contains(&revision.into()))?
      {
        revisions_removed.insert(entry?.0.value());
      }

      for entry in signatures.extract_from_if::<(RevisionHash, PublicKeyBytes), _>(
        ..,
        |(revision, _public_key), _hash| !marked.contains(&revision.into()),
      )? {
        signatures_removed.insert(entry?.1.value());
      }

      while let Some(hash) = directory_stack.pop() {
        if !visited_directories.insert(hash) {
          continue;
        }

        marked.insert(hash);

        let directory = self.read_directory(hash)?;

        for entry in directory.entries.values() {
          match entry.ty() {
            EntryType::Directory => directory_stack.push(entry.hash),
            EntryType::File => {
              marked.insert(entry.hash);
            }
          }
        }
      }

      for entry in directories.extract_from_if::<Hash, _>(.., |hash, ()| !marked.contains(&hash))? {
        directories_removed.insert(entry?.0.value());
      }

      for entry in packages.extract_from_if::<Fingerprint, _>(.., |fingerprint, ()| {
        !marked.contains(&fingerprint.into())
      })? {
        packages_removed.insert(entry?.0.value());
      }
    }

    tx.commit()?;

    Ok(api::gc::Response {
      bytes: 0,
      directories: directories_removed.into(),
      files: SortedSet::new(),
      packages: packages_removed.into(),
      revisions: revisions_removed.into(),
      signatures: signatures_removed.into(),
    })
  }

  fn gc_files(&self) -> ServerResult<(u64, BTreeSet<Hash>)> {
    let tx = self.database.begin_write()?;

    let mut marked = HashSet::new();

    for entry in tx.open_table(DIRECTORIES)?.iter()? {
      let hash = entry?.0.value();

      marked.insert(hash);

      for entry in self.read_directory(hash)?.entries.values() {
        marked.insert(entry.hash);
      }
    }

    for entry in tx.open_table(REVISIONS)?.iter()? {
      marked.insert(entry?.0.value().into());
    }

    for entry in tx.open_table(SIGNATURES)?.iter()? {
      marked.insert(entry?.1.value());
    }

    let mut bytes = 0;

    let mut files = BTreeSet::new();

    for hash in self.files()? {
      if marked.contains(&hash) {
        continue;
      }

      let path = self.file_path(hash);

      bytes += path
        .metadata()
        .context(filesystem_error::Io { path: &path })?
        .len();

      fs::remove_file(&path).context(filesystem_error::Io { path })?;

      files.insert(hash);
    }

    tx.abort()?;

    Ok((bytes, files))
  }

  pub(crate) fn has_directory(&self, hash: Hash) -> ServerResult<bool> {
    Ok(
      self
        .database
        .begin_read()?
        .open_table(DIRECTORIES)?
        .get(&hash)?
        .is_some(),
    )
  }

  pub(crate) fn has_invite(&self, invite: Invite) -> ServerResult<bool> {
    let now = now().context(server_error::Time)?;
    let tx = self.database.begin_read()?;
    Ok(
      tx.open_table(INVITES)?
        .get(&invite.hash())?
        .is_some_and(|record| record.value().expiry > now),
    )
  }

  pub(crate) fn has_package(&self, fingerprint: Fingerprint) -> ServerResult<bool> {
    Ok(
      self
        .database
        .begin_read()?
        .open_table(PACKAGES)?
        .get(&fingerprint)?
        .is_some(),
    )
  }

  pub(crate) fn has_signature(&self, signature: &Attestation) -> ServerResult<bool> {
    Ok(
      self
        .database
        .begin_read()?
        .open_table(SIGNATURES)?
        .get(&(signature.revision(), signature.public_key().to_bytes()))?
        .is_some_and(|hash| hash.value() == Hash::bytes(&signature.encode_to_vec())),
    )
  }

  pub(crate) fn has_users(&self) -> bool {
    self.users.load(atomic::Ordering::Relaxed) > 0
  }

  pub(crate) fn head(&self, number: u64) -> ServerResult<api::number::Response> {
    let revision = self
      .database
      .begin_read()?
      .open_table(NUMBERS)?
      .get(&number)?
      .context(server_error::PackageNumberNotFound { number })?
      .value()
      .head;

    Ok(api::number::Response {
      package: self.read_revision(revision)?.package,
      revision,
    })
  }

  fn history(&self, revision: RevisionHash) -> ServerResult<Vec<RevisionHash>> {
    let mut revisions = Vec::new();

    let mut revision = Some(revision);

    while let Some(current) = revision {
      revisions.push(current);

      revision = self.read_revision(current)?.parents().first().copied();
    }

    Ok(revisions)
  }

  pub(crate) fn history_html(&self, identifier: RevisionIdentifier) -> ServerResult<HistoryHtml> {
    let (fingerprint, revision) = match identifier {
      RevisionIdentifier::Number(number) => {
        let head = self.head(number)?;
        (head.package, head.revision)
      }
      RevisionIdentifier::RevisionHash(revision) => {
        let fingerprint = self.revision_fingerprint(revision)?;
        (fingerprint, revision)
      }
    };

    let tx = self.database.begin_read()?;

    let signatures = tx.open_table(SIGNATURES)?;

    let revisions = self
      .history(revision)?
      .into_iter()
      .map(|revision| {
        Ok((
          revision,
          Self::signatures(&signatures, revision)?
            .into_keys()
            .collect(),
        ))
      })
      .collect::<ServerResult<Vec<(RevisionHash, BTreeSet<PublicKey>)>>>()?;

    Ok(HistoryHtml {
      fingerprint,
      identifier,
      metadata: self.package_metadata_opt(fingerprint)?,
      revisions,
    })
  }

  pub(crate) fn key_html(&self, key: PublicKey) -> ServerResult<KeyHtml> {
    let tx = self.database.begin_read()?;

    let heads = tx.open_multimap_table(HEADS)?;

    let bytes = key.to_bytes();

    let mut numbers = BTreeSet::new();

    let mut revisions = BTreeSet::new();

    for entry in tx.open_table(SIGNATURES)?.iter()? {
      let (revision, signer) = entry?.0.value();

      if signer != bytes {
        continue;
      }

      for number in heads.get(&revision)? {
        numbers.insert(number?.value());
      }

      revisions.insert(revision);
    }

    ensure!(
      !revisions.is_empty(),
      server_error::PublicKeyNotFound { key }
    );

    Ok(KeyHtml {
      key,
      numbers,
      revisions,
    })
  }

  pub(crate) fn login(&self, assertion: &passkey::Assertion, url: &Url) -> ServerResult<Session> {
    let PasskeyRecord { key, user } = self
      .database
      .begin_read()?
      .open_table(PASSKEYS)?
      .get(&assertion.id)?
      .context(server_error::PasskeyNotFound)?
      .value();

    assertion
      .verify(&key, url)
      .context(server_error::PasskeyInvalid)?;

    {
      let now = Instant::now();

      let mut challenges = self.challenges.lock().unwrap();

      let index = challenges
        .iter()
        .position(|(challenge, expiry)| *challenge == assertion.challenge && *expiry > now)
        .context(server_error::ChallengeExpired)?;

      challenges.remove(index);
    }

    let session = Session::generate();

    let tx = self.database.begin_write()?;

    tx.open_table(SESSIONS)?.insert(&session.hash(), user)?;

    tx.commit()?;

    Ok(session)
  }

  pub(crate) fn logout(&self, session: Session) -> ServerResult {
    let tx = self.database.begin_write()?;

    tx.open_table(SESSIONS)?.remove(&session.hash())?;

    tx.commit()?;

    Ok(())
  }

  pub(crate) fn media_item(
    &self,
    fingerprint: Fingerprint,
    index: usize,
    ty: MediaType,
    resource: MediaItemResource,
  ) -> ServerResult<Resource> {
    match resource {
      MediaItemResource::Original => {}
      MediaItemResource::Placeholder | MediaItemResource::PlaceholderThumbnail => {
        assert_eq!(ty, MediaType::Video);
      }
      MediaItemResource::Thumbnail => assert_eq!(ty, MediaType::Image),
    }

    let metadata = self.package_metadata(fingerprint)?;

    let media = metadata
      .media
      .as_ref()
      .context(server_error::PackageMediaMetadataNotFound { fingerprint })?;

    ensure! {
      media.ty() == ty,
      server_error::MediaType {
        actual: media.ty(),
        expected: ty,
        fingerprint,
      },
    }

    let items = media
      .items()
      .context(server_error::MediaTypeDoesNotHaveItems { ty })?;

    let item = items
      .get(index)
      .context(server_error::MediaItemDoesNotExist {
        count: items.len(),
        fingerprint,
        index,
        noun: items.noun(),
      })?;

    let (path, ty, filename) = match resource {
      MediaItemResource::Original => (item.path(), item.resource_type(), item.filename()),
      MediaItemResource::Placeholder | MediaItemResource::PlaceholderThumbnail => {
        let placeholder = item
          .placeholder()
          .context(server_error::PlaceholderNotFound { fingerprint, index })?;
        let (image, stem) = if resource == MediaItemResource::PlaceholderThumbnail {
          (
            metadata.thumbnail(&placeholder.path).unwrap_or(placeholder),
            Stem::Thumbnail,
          )
        } else {
          (placeholder, Stem::Placeholder)
        };
        (
          &image.path,
          image.resource_type(),
          Some(stem.filename(&image.format)),
        )
      }
      MediaItemResource::Thumbnail => {
        let image = match (metadata.thumbnail(item.path()), items) {
          (Some(thumbnail), _) => thumbnail,
          (None, Items::Image(images)) => &images[index].content,
          (None, Items::Audio(_) | Items::Document(_) | Items::Text(_) | Items::Video(_)) => {
            unreachable!()
          }
        };
        (
          &image.path,
          image.resource_type(),
          Some(Stem::Thumbnail.filename(&image.format)),
        )
      }
    };

    let hash = self.verified_package_file(fingerprint, path)?;

    let resource = self.open_file(hash)?.ty(ty);

    if let Some(filename) = filename {
      Ok(resource.filename(filename))
    } else {
      Ok(resource)
    }
  }

  fn metadata(&self, fingerprint: Fingerprint) -> ServerResult<Option<Metadata>> {
    self
      .metadata_deco(fingerprint)?
      .map(|metadata| Metadata::decode_from_slice(&metadata))
      .transpose()
      .context(server_error::PackageMetadataCorrupt { fingerprint })
  }

  fn metadata_deco(&self, fingerprint: Fingerprint) -> ServerResult<Option<Vec<u8>>> {
    let directory = self.read_directory(fingerprint.into())?;

    let Some(entry) = directory.entries.get(Metadata::DECO_FILENAME) else {
      return Ok(None);
    };

    Ok(Some(self.read_file(entry.hash)?))
  }

  pub(crate) fn missing(&self, hashes: &[Hash]) -> ServerResult<BTreeSet<Hash>> {
    let mut missing = BTreeSet::new();

    for &hash in hashes {
      let path = self.file_path(hash);

      if !path
        .try_exists()
        .context(filesystem_error::Io { path: &path })?
      {
        missing.insert(hash);
      }
    }

    Ok(missing)
  }

  pub(crate) fn mount_file(
    &self,
    cache: bool,
    mounts: &[Mount],
    package: PackageIdentifier,
    path: &RelativePath,
  ) -> ServerResult<Resource> {
    let Resolved { fingerprint, .. } = self.resolve(package)?;

    ensure! {
      self.mounted(mounts, fingerprint)?,
      server_error::PackageNotMounted { fingerprint },
    }

    let Some(media) = self
      .package_metadata_opt(fingerprint)?
      .and_then(|metadata| metadata.media)
    else {
      return Err(ServerError::MountedPackageNoMediaType { fingerprint });
    };

    ensure! {
      media.ty() == MediaType::Web,
      server_error::MountedPackageMediaType { fingerprint, media_type: media.ty() },
    }

    let path = format!("static/{path}").parse::<RelativePath>().unwrap();

    let hash = self.package_file(fingerprint, &path)?;

    let content_type = mime_guess::from_path(&path).first_or_octet_stream();

    let content_type = if content_type.type_() == mime::TEXT && content_type.subtype() != mime::XML
    {
      format!("{content_type};charset=utf-8")
        .parse::<Mime>()
        .unwrap()
    } else {
      content_type
    };

    Ok(
      self
        .open_file(hash)?
        .cache(cache)
        .unsandboxed_content_type(content_type),
    )
  }

  pub(crate) fn mounted(&self, mounts: &[Mount], fingerprint: Fingerprint) -> ServerResult<bool> {
    let tx = self.database.begin_read()?;

    let numbers = tx.open_table(NUMBERS)?;

    let revisions = tx.open_table(REVISIONS)?;

    for mount in mounts {
      let mounted = match mount.package {
        PackageIdentifier::Fingerprint(mount) => mount == fingerprint,
        PackageIdentifier::Number(mount) => {
          if let Some(record) = numbers.get(&mount)? {
            self.read_revision(record.value().head)?.package == fingerprint
          } else {
            false
          }
        }
        PackageIdentifier::RevisionHash(mount) => {
          revisions.get(&mount)?.is_some() && self.read_revision(mount)?.package == fingerprint
        }
      };

      if mounted {
        return Ok(true);
      }
    }

    Ok(false)
  }

  pub(crate) fn numbers(&self) -> ServerResult<BTreeSet<u64>> {
    let tx = self.database.begin_read()?;
    tx.open_table(NUMBERS)?
      .iter()?
      .map(|entry| Ok(entry?.0.value()))
      .collect()
  }

  pub(crate) fn open_file(&self, hash: Hash) -> ServerResult<Resource> {
    let path = self.file_path(hash);

    let file = fs::File::open(&path).map_err(|err| {
      if err.kind() == io::ErrorKind::NotFound {
        server_error::FileNotFound { hash }.into_error(err)
      } else {
        filesystem_error::Io { path: &path }.into_error(err).into()
      }
    })?;

    let content_length = file
      .metadata()
      .context(filesystem_error::Io { path })?
      .len();

    Ok(Resource {
      cache: true,
      content_length,
      file,
      filename: None,
      hash,
      range: None,
      ty: ResourceType::Binary,
      unsandboxed_content_type: None,
    })
  }

  pub(crate) fn package_file(
    &self,
    fingerprint: Fingerprint,
    path: &RelativePath,
  ) -> ServerResult<Hash> {
    let tx = self.database.begin_read()?;

    let packages = tx.open_table(PACKAGES)?;

    ensure!(
      packages.get(&fingerprint)?.is_some(),
      server_error::PackageFingerprintNotFound { fingerprint },
    );

    self
      .resolve_path(fingerprint, path)?
      .context(server_error::PackageFileNotFound { fingerprint, path })
  }

  pub(crate) fn package_html(
    &self,
    package: PackageIdentifier,
    mounts: &[Mount],
  ) -> ServerResult<PackageHtml> {
    let Resolved {
      fingerprint,
      number,
      revision,
    } = self.resolve(package)?;

    let history = revision
      .map(|revision| self.history(revision))
      .transpose()?;

    let parents = revision
      .map(|revision| self.read_revision(revision))
      .transpose()?
      .map_or_default(|revision| revision.parents().to_vec());

    let revisions = history.as_ref().map(|history| history.len().into_u64());

    let tx = self.database.begin_read()?;

    let signers = revision
      .map(|revision| Self::signatures(&tx.open_table(SIGNATURES)?, revision))
      .transpose()?
      .map_or_default(|signatures| signatures.into_keys().collect::<BTreeSet<PublicKey>>());

    let numbers = tx.open_table(NUMBERS)?;

    let owner = number
      .map(|number| numbers.get(&number))
      .transpose()?
      .flatten()
      .and_then(|record| record.value().owner)
      .map(|owner| -> ServerResult<Username> {
        Ok(tx.open_table(USERS)?.get(owner)?.unwrap().value().username)
      })
      .transpose()?;

    let (next, prev) = number
      .map(|number| -> ServerResult<(Option<u64>, Option<u64>)> {
        Ok((
          numbers
            .range((Bound::Excluded(number), Bound::Unbounded))?
            .next()
            .transpose()?
            .map(|(number, _record)| number.value()),
          numbers
            .range(..number)?
            .next_back()
            .transpose()?
            .map(|(number, _record)| number.value()),
        ))
      })
      .transpose()?
      .unwrap_or_default();

    let packages = tx.open_table(PACKAGES)?;

    let metadata = self.package_metadata_opt_ext(&packages, fingerprint)?;

    let directories = tx.open_table(DIRECTORIES)?;

    let directory = self.directory_ext(&directories, fingerprint.into())?;

    let totals = directory.totals().unwrap();

    Ok(PackageHtml {
      directory,
      fingerprint,
      identifier: package,
      metadata,
      mounted: self.mounted(mounts, fingerprint)?,
      next,
      number,
      owner,
      parents,
      prev,
      revision,
      revisions,
      signers,
      totals,
    })
  }

  pub(crate) fn package_metadata(&self, fingerprint: Fingerprint) -> ServerResult<Metadata> {
    self
      .package_metadata_opt(fingerprint)?
      .context(server_error::PackageMetadataNotFound { fingerprint })
  }

  pub(crate) fn package_metadata_opt(
    &self,
    fingerprint: Fingerprint,
  ) -> ServerResult<Option<Metadata>> {
    let tx = self.database.begin_read()?;

    let packages = tx.open_table(PACKAGES)?;

    self.package_metadata_opt_ext(&packages, fingerprint)
  }

  pub(crate) fn package_metadata_opt_ext(
    &self,
    packages: &ReadOnlyTable<Fingerprint, ()>,
    fingerprint: Fingerprint,
  ) -> ServerResult<Option<Metadata>> {
    ensure!(
      packages.get(&fingerprint)?.is_some(),
      server_error::PackageFingerprintNotFound { fingerprint },
    );

    self.metadata(fingerprint)
  }

  pub(crate) fn package_text(
    &self,
    fingerprint: Fingerprint,
    ty: PackageText,
  ) -> ServerResult<Resource> {
    let metadata = self.package_metadata(fingerprint)?;

    let text = ty.text(&metadata, fingerprint)?;

    let hash = self.verified_package_file(fingerprint, &text.path)?;

    Ok(
      self
        .open_file(hash)?
        .filename(ty.stem().filename(&text.format))
        .ty(text.resource_type()),
    )
  }

  pub(crate) fn package_text_html(
    &self,
    identifier: PackageIdentifier,
    ty: PackageText,
  ) -> ServerResult<PackageTextHtml> {
    let Resolved { fingerprint, .. } = self.resolve(identifier)?;

    let metadata = self.package_metadata(fingerprint)?;

    let text = self.text(fingerprint, &ty.text(&metadata, fingerprint)?.path)?;

    Ok(PackageTextHtml {
      fingerprint,
      identifier,
      metadata,
      text,
      ty,
    })
  }

  pub(crate) fn packages(
    &self,
    owner: Option<&Username>,
    sort: Sort,
    order: Order,
  ) -> ServerResult<Vec<PackageSummary>> {
    let tx = self.database.begin_read()?;

    let owner = owner
      .map(|username| -> ServerResult<User> {
        Ok(
          tx.open_table(USERNAMES)?
            .get(username)?
            .context(server_error::UserNotFound)?
            .value(),
        )
      })
      .transpose()?;

    let directories = tx.open_table(DIRECTORIES)?;

    let mut packages = tx
      .open_table(NUMBERS)?
      .iter()?
      .map(|entry| {
        let (number, record) = entry?;
        let number = number.value();
        let record = record.value();

        if owner.is_some() && record.owner != owner {
          return Ok(None);
        }

        let fingerprint = self.read_revision(record.head)?.package;

        let totals = self
          .directory_ext(&directories, fingerprint.into())?
          .totals()
          .unwrap();

        Ok(Some(PackageSummary {
          fingerprint,
          metadata: self.metadata(fingerprint)?,
          number,
          totals,
        }))
      })
      .filter_map(Result::transpose)
      .collect::<ServerResult<Vec<PackageSummary>>>()?;

    packages.sort_by(|a, b| SortKey::compare(a, b, sort, order));

    Ok(packages)
  }

  fn read_directory(&self, hash: Hash) -> ServerResult<Directory> {
    Directory::decode_from_slice(&self.read_file(hash)?)
      .context(server_error::DirectoryCorrupt { hash })
  }

  fn read_file(&self, hash: Hash) -> ServerResult<Vec<u8>> {
    let path = self.file_path(hash);

    fs::read(&path).map_err(|err| {
      if err.kind() == io::ErrorKind::NotFound {
        server_error::FileNotFound { hash }.into_error(err)
      } else {
        filesystem_error::Io { path }.into_error(err).into()
      }
    })
  }

  fn read_revision(&self, revision: RevisionHash) -> ServerResult<Revision> {
    Revision::decode_from_slice(&self.read_file(revision.into())?)
      .context(server_error::RevisionCorrupt { revision })
  }

  pub(crate) fn redeem_invite(
    &self,
    invite: Invite,
    passkey: &Passkey,
    username: &Username,
  ) -> ServerResult<Session> {
    let now = now().context(server_error::Time)?;

    let tx = self.database.begin_write()?;

    let session = Session::generate();

    {
      let record = tx
        .open_table(INVITES)?
        .remove(&invite.hash())?
        .context(server_error::InviteNotFound)?
        .value();

      ensure!(record.expiry > now, server_error::InviteNotFound);

      let mut usernames = tx.open_table(USERNAMES)?;

      ensure!(
        usernames.get(username)?.is_none(),
        server_error::UsernameTaken {
          username: username.clone(),
        },
      );

      let mut passkeys = tx.open_table(PASSKEYS)?;

      ensure!(
        passkeys.get(&passkey.id)?.is_none(),
        server_error::PasskeyConflict,
      );

      let mut metadata = tx.open_table(METADATA)?;

      let user = User(metadata.get(DatabaseMetadata::User)?.unwrap().value());

      metadata.insert(DatabaseMetadata::User, &(user.0 + 1))?;

      passkeys.insert(
        &passkey.id,
        PasskeyRecord {
          key: passkey.key,
          user,
        },
      )?;

      usernames.insert(username, user)?;

      tx.open_table(USERS)?.insert(
        user,
        UserRecord {
          handle: invite.hash(),
          invite: record.label,
          key: None,
          username: username.clone(),
        },
      )?;

      tx.open_table(SESSIONS)?.insert(&session.hash(), user)?;
    }

    tx.commit()?;

    self.users.fetch_add(1, atomic::Ordering::Relaxed);

    Ok(session)
  }

  pub(crate) fn resolve(&self, identifier: PackageIdentifier) -> ServerResult<Resolved> {
    match identifier {
      PackageIdentifier::Fingerprint(fingerprint) => {
        ensure!(
          self.has_package(fingerprint)?,
          server_error::PackageFingerprintNotFound { fingerprint },
        );

        Ok(Resolved {
          fingerprint,
          number: None,
          revision: None,
        })
      }
      PackageIdentifier::Number(number) => {
        let head = self.head(number)?;

        Ok(Resolved {
          fingerprint: head.package,
          number: Some(number),
          revision: Some(head.revision),
        })
      }
      PackageIdentifier::RevisionHash(revision) => Ok(Resolved {
        fingerprint: self.revision_fingerprint(revision)?,
        number: None,
        revision: Some(revision),
      }),
    }
  }

  fn resolve_path(&self, root: Fingerprint, path: &RelativePath) -> ServerResult<Option<Hash>> {
    let mut components = path.components().peekable();

    let mut directory = self.read_directory(root.into())?;
    while let Some(component) = components.next() {
      let Some(entry) = directory.entries.get(component) else {
        return Ok(None);
      };

      if components.peek().is_none() {
        return Ok((entry.ty() == EntryType::File).then_some(entry.hash));
      }

      if entry.ty() != EntryType::Directory {
        return Ok(None);
      }

      directory = self.read_directory(entry.hash)?;
    }

    Ok(None)
  }

  pub(crate) fn revision(
    &self,
    revision: RevisionHash,
  ) -> ServerResult<api::revision::get::Response> {
    let tx = self.database.begin_read()?;

    ensure!(
      tx.open_table(REVISIONS)?.get(&revision)?.is_some(),
      server_error::RevisionNotFound { revision },
    );

    let numbers = tx
      .open_multimap_table(HEADS)?
      .get(&revision)?
      .map(|number| Ok(number?.value()))
      .collect::<ServerResult<BTreeSet<u64>>>()?;

    let signatures = Self::signatures(&tx.open_table(SIGNATURES)?, revision)?
      .into_values()
      .collect::<BTreeSet<Hash>>();

    Ok(api::revision::get::Response {
      numbers: numbers.into(),
      signatures: signatures.into(),
    })
  }

  fn revision_fingerprint(&self, revision: RevisionHash) -> ServerResult<Fingerprint> {
    let tx = self.database.begin_read()?;

    ensure!(
      tx.open_table(REVISIONS)?.get(&revision)?.is_some(),
      server_error::RevisionNotFound { revision },
    );

    Ok(self.read_revision(revision)?.package)
  }

  pub(crate) fn session(&self, session: Session) -> ServerResult<Option<Login>> {
    let tx = self.database.begin_read()?;

    let Some(user) = tx.open_table(SESSIONS)?.get(&session.hash())? else {
      return Ok(None);
    };

    let user = user.value();

    let record = tx.open_table(USERS)?.get(user)?.unwrap().value();

    Ok(Some(Login {
      session,
      user,
      username: record.username,
    }))
  }

  pub(crate) fn set_key(&self, user: User, key: PublicKey) -> ServerResult {
    let tx = self.database.begin_write()?;

    {
      let mut users = tx.open_table(USERS)?;

      let mut record = users
        .get(user)?
        .context(server_error::UserNotFound)?
        .value();

      let mut keys = tx.open_table(KEYS)?;

      if let Some(key) = record.key {
        keys.remove(&key.to_bytes())?;
      }

      ensure!(
        keys.get(&key.to_bytes())?.is_none(),
        server_error::PublicKeyTaken { key },
      );

      keys.insert(&key.to_bytes(), user)?;

      record.key = Some(key);

      users.insert(user, record)?;
    }

    tx.commit()?;

    Ok(())
  }

  fn signatures(
    signatures: &ReadOnlyTable<(RevisionHash, PublicKeyBytes), Hash>,
    revision: RevisionHash,
  ) -> ServerResult<BTreeMap<PublicKey, Hash>> {
    signatures
      .range((revision, [u8::MIN; PublicKey::LEN])..=(revision, [u8::MAX; PublicKey::LEN]))?
      .map(|entry| {
        let (key, hash) = entry?;
        let (_revision, key) = key.value();
        Ok((PublicKey::from_bytes(key).unwrap(), hash.value()))
      })
      .collect()
  }

  pub(crate) fn text(&self, fingerprint: Fingerprint, path: &RelativePath) -> ServerResult<String> {
    let hash = self.verified_package_file(fingerprint, path)?;
    let bytes = self.read_file(hash)?;
    String::from_utf8(bytes).context(server_error::PackageTextCorrupt { fingerprint, path })
  }

  pub(crate) fn user(&self, key: PublicKey) -> ServerResult<Option<User>> {
    Ok(
      self
        .database
        .begin_read()?
        .open_table(KEYS)?
        .get(&key.to_bytes())?
        .map(|user| user.value()),
    )
  }

  pub(crate) fn users(&self) -> ServerResult<BTreeMap<Username, api::users::User>> {
    self
      .database
      .begin_read()?
      .open_table(USERS)?
      .iter()?
      .map(|entry| {
        let (user, record) = entry?;
        let record = record.value();
        Ok((
          record.username,
          api::users::User {
            id: user.value().0,
            invite: record.invite,
          },
        ))
      })
      .collect()
  }

  fn verified_package_file(
    &self,
    fingerprint: Fingerprint,
    path: &RelativePath,
  ) -> ServerResult<Hash> {
    self
      .resolve_path(fingerprint, path)?
      .context(server_error::PackageFileMissing { fingerprint, path })
  }

  pub(crate) fn verify_directory(&self, hash: Hash) -> ServerResult {
    let tx = self.database.begin_write()?;

    let directory = Directory::decode_from_slice(&self.read_file(hash)?)
      .context(server_error::DirectoryDecode { hash })?;

    directory
      .totals()
      .context(server_error::DirectoryTotals { hash })?;

    {
      let mut directories = tx.open_table(DIRECTORIES)?;

      for (name, entry) in &directory.entries {
        ensure! {
          !name.is_reserved(),
          server_error::DirectoryReservedFilename {
            directory: hash,
            name,
          },
        }

        let path = self.file_path(entry.hash);

        let metadata = path.metadata().map_err(|error| {
          if error.kind() == io::ErrorKind::NotFound {
            ServerError::DirectoryEntryMissing {
              directory: hash,
              hash: entry.hash,
              name: name.clone(),
              ty: entry.ty(),
            }
          } else {
            filesystem_error::Io { path: &path }
              .into_error(error)
              .into()
          }
        })?;

        ensure! {
          metadata.len() == entry.size,
          server_error::DirectoryEntrySizeMismatch {
            actual: metadata.len(),
            directory: hash,
            entry: name,
            expected: entry.size,
          },
        }

        if let EntryInfo::Directory { totals } = entry.info {
          ensure!(
            directories.get(&entry.hash)?.is_some(),
            server_error::DirectoryUnverified {
              directory: hash,
              subdirectory: entry.hash,
            },
          );

          self
            .read_directory(entry.hash)?
            .totals()
            .unwrap()
            .expect(totals)
            .context(server_error::DirectoryEntryTotals {
              directory: hash,
              entry: name,
            })?;
        }
      }

      let fingerprint = Fingerprint(hash);

      if let Some(metadata) = self.metadata_deco(fingerprint)? {
        let metadata = Metadata::decode_from_slice(&metadata)
          .context(server_error::PackageMetadataDecode { fingerprint })?;

        if let Some(Media::Web) = metadata.media {
          ensure!(
            self.unstable,
            server_error::UnstableFeature {
              feature: UnstableFeature::WebPackages,
              fingerprint,
            },
          );
        }

        for path in metadata.files() {
          ensure!(
            self.resolve_path(fingerprint, &path)?.is_some(),
            server_error::PackageMetadataFileMissing { fingerprint, path },
          );
        }

        for text in metadata.texts() {
          let path = &text.path;

          let hash = self.resolve_path(fingerprint, path)?.unwrap();

          str::from_utf8(&self.read_file(hash)?)
            .context(server_error::PackageMetadataTextUtf8 { fingerprint, path })?;
        }
      }

      directories.insert(&hash, &())?;
    }

    tx.commit()?;

    Ok(())
  }

  pub(crate) fn verify_package(&self, fingerprint: Fingerprint) -> ServerResult {
    let tx = self.database.begin_write()?;

    ensure!(
      tx.open_table(DIRECTORIES)?
        .get(&fingerprint.into())?
        .is_some(),
      server_error::PackageRootUnverified { fingerprint },
    );

    tx.open_table(PACKAGES)?.insert(&fingerprint, &())?;

    tx.commit()?;

    Ok(())
  }

  pub(crate) fn verify_revision(
    &self,
    revision_hash: RevisionHash,
    request: api::revision::post::Request,
    principal: Principal,
  ) -> ServerResult<u64> {
    let tx = self.database.begin_write()?;

    let revision = Revision::decode_from_slice(&self.read_file(revision_hash.into())?).context(
      server_error::RevisionDecode {
        revision: revision_hash,
      },
    )?;

    let fingerprint = revision.package;

    let parents = revision.parents();

    ensure!(
      tx.open_table(PACKAGES)?.get(&fingerprint)?.is_some(),
      server_error::PackageUnverified { fingerprint },
    );

    let number = {
      let mut heads = tx.open_multimap_table(HEADS)?;
      let mut numbers = tx.open_table(NUMBERS)?;
      let mut revisions = tx.open_table(REVISIONS)?;

      for &parent in parents {
        ensure!(
          revisions.get(&parent)?.is_some(),
          server_error::RevisionParentNotFound {
            parent,
            revision: revision_hash,
          },
        );
      }

      match request.mode {
        api::revision::post::Mode::New => {
          if let Some(&parent) = parents.first() {
            return Err(ServerError::RevisionParentUnexpected {
              parent,
              revision: revision_hash,
            });
          }

          let mut metadata = tx.open_table(METADATA)?;
          let number = metadata.get(DatabaseMetadata::Number)?.unwrap().value();
          metadata.insert(DatabaseMetadata::Number, &(number + 1))?;
          revisions.insert(&revision_hash, &())?;
          heads.insert(&revision_hash, &number)?;
          numbers.insert(
            &number,
            NumberRecord {
              head: revision_hash,
              owner: principal.user(),
            },
          )?;
          number
        }
        api::revision::post::Mode::Replace { number } => {
          let NumberRecord { head, owner } = numbers
            .get(&number)?
            .context(server_error::PackageNumberNotFound { number })?
            .value();

          ensure!(
            principal.authorized(owner),
            server_error::PackageNumberNotOwned { number },
          );

          if head != revision_hash {
            revisions.insert(&revision_hash, &())?;
            heads.remove(&head, &number)?;
            heads.insert(&revision_hash, &number)?;
            numbers.insert(
              &number,
              NumberRecord {
                head: revision_hash,
                owner,
              },
            )?;
          }

          number
        }
        api::revision::post::Mode::Update { number } => {
          let NumberRecord { head, owner } = numbers
            .get(&number)?
            .context(server_error::PackageNumberNotFound { number })?
            .value();

          ensure!(
            principal.authorized(owner),
            server_error::PackageNumberNotOwned { number },
          );

          if head != revision_hash {
            let Some(&parent) = parents.first() else {
              return Err(ServerError::RevisionParentMissing {
                head,
                number,
                revision: revision_hash,
              });
            };

            ensure!(
              parent == head,
              server_error::RevisionConflict {
                head,
                number,
                parent,
              },
            );

            revisions.insert(&revision_hash, &())?;
            heads.remove(&head, &number)?;
            heads.insert(&revision_hash, &number)?;
            numbers.insert(
              &number,
              NumberRecord {
                head: revision_hash,
                owner,
              },
            )?;
          }

          number
        }
      }
    };

    tx.commit()?;

    Ok(number)
  }

  pub(crate) fn verify_signature(&self, hash: Hash) -> ServerResult {
    let tx = self.database.begin_write()?;

    let signature = Attestation::decode_from_slice(&self.read_file(hash)?)
      .context(server_error::SignatureDecode { hash })?;

    let revision = signature.revision();

    ensure!(
      tx.open_table(REVISIONS)?.get(&revision)?.is_some(),
      server_error::SignatureRevisionUnverified { hash, revision },
    );

    signature
      .verify(revision)
      .context(server_error::SignatureInvalid { hash })?;

    {
      let mut signatures = tx.open_table(SIGNATURES)?;

      let key = (revision, signature.public_key().to_bytes());

      if signatures.get(&key)?.is_none() {
        signatures.insert(&key, &hash)?;
      }
    }

    tx.commit()?;

    Ok(())
  }

  pub(crate) fn with_data_dir(data_dir: &Utf8Path, unstable: bool) -> Result<Self> {
    let path = data_dir.join("database.redb");
    let database = Database::create(&path).context(error::DatabaseOpen { path })?;

    let tx = database.begin_write()?;

    if tx.list_tables()?.count() == 0 && tx.list_multimap_tables()?.count() == 0 {
      {
        let mut metadata = tx.open_table(METADATA)?;
        metadata.insert(DatabaseMetadata::Number, &1)?;
        metadata.insert(DatabaseMetadata::Schema, &SCHEMA_VERSION)?;
        metadata.insert(DatabaseMetadata::User, &1)?;

        tx.open_table(DIRECTORIES)?;
        tx.open_multimap_table(HEADS)?;
        tx.open_table(INVITES)?;
        tx.open_table(KEYS)?;
        tx.open_table(NUMBERS)?;
        tx.open_table(PACKAGES)?;
        tx.open_table(PASSKEYS)?;
        tx.open_table(REVISIONS)?;
        tx.open_table(SESSIONS)?;
        tx.open_table(SIGNATURES)?;
        tx.open_table(USERNAMES)?;
        tx.open_table(USERS)?;
      }

      tx.commit()?;
    } else {
      let actual = tx
        .open_table(METADATA)?
        .get(DatabaseMetadata::Schema)?
        .context(error::DatabaseSchemaVersionMissing)?
        .value();

      ensure!(
        actual == SCHEMA_VERSION,
        error::DatabaseSchemaVersionMismatch {
          actual,
          expected: SCHEMA_VERSION,
        },
      );

      drop(tx);
    }

    let users = database.begin_read()?.open_table(USERS)?.len()?;

    let files = data_dir.join("files");
    filesystem::create_dir_all(&files)?;

    let incoming = data_dir.join("incoming");
    filesystem::create_dir_all(&incoming)?;

    Ok(Self {
      challenges: Mutex::new(VecDeque::new()),
      database,
      files,
      incoming,
      unstable,
      users: AtomicU64::new(users),
    })
  }

  pub(crate) async fn write_file(&self, hash: Hash, body: Body) -> ServerResult {
    let (file, temp_path) = transfer_tempfile(hash, &self.incoming)?.into_parts();

    let temp_path_utf8 = Utf8Path::from_path(&temp_path).unwrap().to_owned();

    let mut writer = tokio::io::BufWriter::new(tokio::fs::File::from_std(file));

    let mut hasher = Hasher::new();

    let mut stream = body.into_data_stream();

    while let Some(chunk) = stream.next().await {
      let chunk = chunk.context(server_error::UploadBodyRead { hash })?;

      hasher.update(&chunk);

      writer
        .write_all(&chunk)
        .await
        .context(filesystem_error::Io {
          path: &temp_path_utf8,
        })?;
    }

    writer.flush().await.context(filesystem_error::Io {
      path: &temp_path_utf8,
    })?;

    let actual = Hash::from(hasher.finalize());

    ensure!(
      actual == hash,
      server_error::UploadHashMismatch {
        actual,
        expected: hash,
      },
    );

    let path = self.file_path(hash);

    if tokio::fs::try_exists(&path)
      .await
      .context(filesystem_error::Io { path: &path })?
    {
      return Ok(());
    }

    writer
      .get_ref()
      .sync_all()
      .await
      .context(filesystem_error::Io {
        path: &temp_path_utf8,
      })?;

    tokio::task::block_in_place(|| filesystem::persist(temp_path, &path))?;

    Ok(())
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn account_rejects_missing_user() {
    let (_tempdir, data_dir) = tempdir();

    let server = Server::with_data_dir(&data_dir, false).unwrap();

    assert_matches!(
      server.account(User(1)).err(),
      Some(ServerError::UserNotFound),
    );
  }

  #[test]
  fn create_challenge_prunes_expired_challenges() {
    let (_tempdir, data_dir) = tempdir();

    let server = Server::with_data_dir(&data_dir, false).unwrap();

    server
      .challenges
      .lock()
      .unwrap()
      .push_back((passkey::Challenge::generate(), Instant::now()));

    let challenge = server.create_challenge();

    assert_eq!(
      server
        .challenges
        .lock()
        .unwrap()
        .iter()
        .map(|(challenge, _expiry)| *challenge)
        .collect::<Vec<passkey::Challenge>>(),
      [challenge],
    );
  }

  #[test]
  fn create_invite_prunes_expired_invites() {
    let (_tempdir, data_dir) = tempdir();

    let server = Server::with_data_dir(&data_dir, false).unwrap();

    expired_invite(&server);

    let invite = server.create_invite(&"foo".parse().unwrap()).unwrap();

    assert_eq!(
      server
        .database
        .begin_read()
        .unwrap()
        .open_table(INVITES)
        .unwrap()
        .iter()
        .unwrap()
        .map(|entry| entry.unwrap().0.value())
        .collect::<Vec<Hash>>(),
      [invite.hash()],
    );
  }

  #[test]
  fn create_invite_sets_expiry() {
    let (_tempdir, data_dir) = tempdir();

    let server = Server::with_data_dir(&data_dir, false).unwrap();

    let start = now().unwrap();

    let invite = server.create_invite(&"foo".parse().unwrap()).unwrap();

    let end = now().unwrap();

    let expiry = server
      .database
      .begin_read()
      .unwrap()
      .open_table(INVITES)
      .unwrap()
      .get(&invite.hash())
      .unwrap()
      .unwrap()
      .value()
      .expiry;

    assert!((start..=end).contains(&(expiry - Invite::TTL.as_secs())));
  }

  #[test]
  fn database_schema_version_mismatch() {
    let (_tempdir, data_dir) = tempdir();

    {
      let database = Database::create(data_dir.join("database.redb")).unwrap();
      let tx = database.begin_write().unwrap();
      tx.open_table(METADATA)
        .unwrap()
        .insert(DatabaseMetadata::Schema, &SCHEMA_VERSION + 1)
        .unwrap();
      tx.commit().unwrap();
    }

    assert_matches!(
      Server::with_data_dir(&data_dir, false).map(drop),
      Err(Error::DatabaseSchemaVersionMismatch {
        actual,
        backtrace: _,
        expected: SCHEMA_VERSION,
      }) if actual == SCHEMA_VERSION + 1,
    );
  }

  #[test]
  fn database_schema_version_missing() {
    let (_tempdir, data_dir) = tempdir();

    {
      let database = Database::create(data_dir.join("database.redb")).unwrap();
      let tx = database.begin_write().unwrap();
      tx.open_table(DIRECTORIES).unwrap();
      tx.commit().unwrap();
    }

    assert_matches!(
      Server::with_data_dir(&data_dir, false).map(drop),
      Err(Error::DatabaseSchemaVersionMissing { backtrace: _ }),
    );
  }

  fn expired_invite(server: &Server) -> Invite {
    let invite = Invite::generate();

    let tx = server.database.begin_write().unwrap();

    tx.open_table(INVITES)
      .unwrap()
      .insert(
        &invite.hash(),
        InviteRecord {
          expiry: 0,
          label: "foo".parse().unwrap(),
        },
      )
      .unwrap();

    tx.commit().unwrap();

    invite
  }

  #[test]
  fn has_invite_rejects_expired_invite() {
    let (_tempdir, data_dir) = tempdir();

    let server = Server::with_data_dir(&data_dir, false).unwrap();

    assert!(!server.has_invite(expired_invite(&server)).unwrap());
  }

  #[test]
  fn has_users() {
    let (_tempdir, data_dir) = tempdir();

    let server = Server::with_data_dir(&data_dir, false).unwrap();

    assert!(!server.has_users());

    let invite = server.create_invite(&"foo".parse().unwrap()).unwrap();

    server
      .redeem_invite(
        invite,
        &passkey::Authenticator::new(b"bar").passkey(),
        &"baz".parse().unwrap(),
      )
      .unwrap();

    assert!(server.has_users());

    drop(server);

    assert!(Server::with_data_dir(&data_dir, false).unwrap().has_users());
  }

  #[test]
  fn login_creates_session() {
    let (_tempdir, data_dir) = tempdir();

    let server = Server::with_data_dir(&data_dir, false).unwrap();

    let url = "https://foo".parse::<Url>().unwrap();

    let [_, authenticator] = ["bar", "baz"].map(|name| {
      let authenticator = passkey::Authenticator::new(name.as_bytes());

      let invite = server.create_invite(&name.parse().unwrap()).unwrap();

      server
        .redeem_invite(invite, &authenticator.passkey(), &name.parse().unwrap())
        .unwrap();

      authenticator
    });

    let session = server
      .login(
        &authenticator
          .login(&server.create_challenge(), &url)
          .parse()
          .unwrap(),
        &url,
      )
      .unwrap();

    assert_eq!(
      server
        .database
        .begin_read()
        .unwrap()
        .open_table(SESSIONS)
        .unwrap()
        .get(&session.hash())
        .unwrap()
        .unwrap()
        .value(),
      User(2),
    );
  }

  #[test]
  fn login_rejects_expired_challenge() {
    let (_tempdir, data_dir) = tempdir();

    let server = Server::with_data_dir(&data_dir, false).unwrap();

    let url = "https://foo".parse::<Url>().unwrap();

    let authenticator = passkey::Authenticator::new(b"bar");

    let invite = server.create_invite(&"baz".parse().unwrap()).unwrap();

    server
      .redeem_invite(invite, &authenticator.passkey(), &"qux".parse().unwrap())
      .unwrap();

    let challenge = passkey::Challenge::generate();

    server
      .challenges
      .lock()
      .unwrap()
      .push_back((challenge, Instant::now()));

    assert_matches!(
      server.login(
        &authenticator.login(&challenge, &url).parse().unwrap(),
        &url
      ),
      Err(ServerError::ChallengeExpired),
    );
  }

  #[test]
  fn redeem_invite_assigns_sequential_users() {
    let (_tempdir, data_dir) = tempdir();

    let server = Server::with_data_dir(&data_dir, false).unwrap();

    let [(invite_a, passkey_a), (invite_b, passkey_b)] =
      [("foo", "bar"), ("baz", "qux")].map(|(label, username)| {
        let invite = server.create_invite(&label.parse().unwrap()).unwrap();

        let passkey = passkey::Authenticator::new(label.as_bytes()).passkey();

        server
          .redeem_invite(invite, &passkey, &username.parse().unwrap())
          .unwrap();

        (invite, passkey)
      });

    let tx = server.database.begin_read().unwrap();

    assert_eq!(
      tx.open_table(PASSKEYS)
        .unwrap()
        .iter()
        .unwrap()
        .map(|entry| {
          let (id, value) = entry.unwrap();
          (id.value(), value.value())
        })
        .collect::<Vec<(passkey::CredentialId, PasskeyRecord)>>(),
      [
        (
          passkey_b.id,
          PasskeyRecord {
            key: passkey_b.key,
            user: User(2),
          },
        ),
        (
          passkey_a.id,
          PasskeyRecord {
            key: passkey_a.key,
            user: User(1),
          },
        ),
      ],
    );

    assert_eq!(
      tx.open_table(USERNAMES)
        .unwrap()
        .iter()
        .unwrap()
        .map(|entry| {
          let (username, user) = entry.unwrap();
          (username.value(), user.value())
        })
        .collect::<Vec<(Username, User)>>(),
      [
        ("bar".parse().unwrap(), User(1)),
        ("qux".parse().unwrap(), User(2)),
      ],
    );

    assert_eq!(
      tx.open_table(USERS)
        .unwrap()
        .iter()
        .unwrap()
        .map(|entry| {
          let (user, value) = entry.unwrap();
          (user.value(), value.value())
        })
        .collect::<Vec<(User, UserRecord)>>(),
      [
        (
          User(1),
          UserRecord {
            handle: invite_a.hash(),
            invite: "foo".parse().unwrap(),
            key: None,
            username: "bar".parse().unwrap(),
          },
        ),
        (
          User(2),
          UserRecord {
            handle: invite_b.hash(),
            invite: "baz".parse().unwrap(),
            key: None,
            username: "qux".parse().unwrap(),
          },
        ),
      ],
    );
  }

  #[test]
  fn redeem_invite_rejects_expired_invite() {
    let (_tempdir, data_dir) = tempdir();

    let server = Server::with_data_dir(&data_dir, false).unwrap();

    assert_matches!(
      server.redeem_invite(
        expired_invite(&server),
        &passkey::Authenticator::new(b"bar").passkey(),
        &"baz".parse().unwrap(),
      ),
      Err(ServerError::InviteNotFound),
    );
  }

  #[test]
  fn set_key_rejects_missing_user() {
    let (_tempdir, data_dir) = tempdir();

    let server = Server::with_data_dir(&data_dir, false).unwrap();

    assert_matches!(
      server.set_key(User(1), PublicKey::EXAMPLE.parse().unwrap()),
      Err(ServerError::UserNotFound),
    );
  }
}
