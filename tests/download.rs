use super::*;

#[test]
fn download_checks_metadata() {
  let test = Test::new()
    .touch("README.md")
    .write(
      "filepack.yaml",
      "
        title: Foo
        readme: README.md
      ",
    )
    .arg("create")
    .success();

  let metadata = fs::read(test.path().join("metadata.filemeta")).unwrap();

  let mut child = Directory::new();
  child.insert_file("metadata.filemeta", &metadata);

  let directory = Directory::new()
    .insert_directory("bar", &child)
    .encode_to_vec();

  let fingerprint = Fingerprint::from(Hash::bytes(&directory));

  let server = Test::new()
    .serve()
    .write_server_file(child.encode_to_vec())
    .write_server_file(directory)
    .write_server_file(metadata)
    .spawn();

  Test::new()
    .args([
      "download",
      "--server",
      &server.address(),
      "--fingerprint",
      &fingerprint.to_string(),
      "out",
    ])
    .stderr("error: file referenced in metadata missing: `README.md`\n")
    .failure();

  server.terminate().success();
}

#[test]
fn download_does_not_record_state_for_old_revision() {
  let server = Test::new().serve().spawn();

  let test = Test::new()
    .write("foo", "bar")
    .arg("create")
    .success()
    .args(["--quiet", "upload", "--server", &server.address(), "--new"])
    .success();

  let revision = fingerprint(&test.path().join("manifest.filepack"))
    .revision()
    .hash()
    .to_string();

  test
    .write("foo", "baz")
    .arg("update")
    .success()
    .args(["--quiet", "upload", "--server", &server.address()])
    .success();

  Test::new()
    .args([
      "download",
      "--server",
      &server.address(),
      "--revision",
      &revision,
      "out",
    ])
    .assert_absent("out/.filepack")
    .success();

  server.terminate().success();
}

#[test]
fn download_does_not_record_state_for_shared_head() {
  let server = Test::new().serve().spawn();

  let test = Test::new()
    .arg("create")
    .success()
    .args(["--quiet", "upload", "--server", &server.address(), "--new"])
    .success();

  let revision = fingerprint(&test.path().join("manifest.filepack"))
    .revision()
    .hash()
    .to_string();

  Test::new()
    .touch("foo")
    .arg("create")
    .success()
    .args(["--quiet", "upload", "--server", &server.address(), "--new"])
    .success();

  test
    .args([
      "--quiet",
      "upload",
      "--server",
      &server.address(),
      "--replace",
      "--number",
      "2",
    ])
    .success();

  Test::new()
    .args([
      "download",
      "--server",
      &server.address(),
      "--revision",
      &revision,
      "out",
    ])
    .assert_absent("out/.filepack")
    .success();

  server.terminate().success();
}

#[test]
fn download_fails_if_output_already_exists() {
  let hash = Hash::bytes(b"bar");

  Test::new()
    .write("foo", "original")
    .args([
      "download",
      "--server",
      "http://127.0.0.1:1",
      "--file",
      &hash.to_string(),
      "foo",
    ])
    .assert_file("foo", "original")
    .stderr("error: `foo` already exists\n")
    .failure();
}

#[test]
fn download_fails_on_hash_mismatch() {
  let expected = Hash::bytes(b"baz");
  let actual = Hash::bytes(b"bar");

  let server = Test::new()
    .serve()
    .write(&format!("files/{expected}"), "bar")
    .spawn();

  Test::new()
    .args([
      "download",
      "--server",
      &server.address(),
      "--file",
      &expected.to_string(),
      "foo",
    ])
    .stderr(&format!(
      "error: downloaded file hash mismatch: expected {expected} but got {actual}\n",
    ))
    .failure();

  server.terminate().success();
}

#[test]
fn download_fails_with_404_when_file_missing() {
  let server = Test::new().serve().spawn();

  let hash = Hash::bytes(b"bar");

  Test::new()
    .args([
      "download",
      "--server",
      &server.address(),
      "--file",
      &hash.to_string(),
      "foo",
    ])
    .stderr(&format!(
      "error: response from {}/api/file/{hash} failed with status 404 Not Found: file with hash {hash} not found\n",
      server.address(),
    ))
    .failure();

  server.terminate().success();
}

#[test]
fn download_ignores_unrecognized_signatures() {
  let (revision, _public_key, mut signature) = signed_revision();

  assert!(signature.insert(4, b"foo".to_vec()).is_none());

  let signature = signature.encode_to_vec();

  let server = StubServer::new()
    .file(Directory::new().deco().0)
    .file(revision.encode_to_vec())
    .file(signature.clone())
    .revision(&revision, &[Hash::bytes(&signature)])
    .spawn();

  let test = Test::new()
    .args([
      "download",
      "--server",
      &server.address(),
      "--revision",
      &revision.hash().to_string(),
      "out",
    ])
    .stderr("ignored 1 unrecognized signature\n")
    .success();

  assert!(
    manifest(&test.path().join("out/manifest.filepack"))
      .signatures
      .is_empty(),
  );
}

#[test]
fn download_package_fails_if_output_directory_already_exists() {
  Test::new()
    .create_dir("out")
    .args([
      "download",
      "--server",
      "http://example.com",
      "--fingerprint",
      &Fingerprint::from(Hash::bytes(&[])).to_string(),
      "out",
    ])
    .stderr("error: `out` already exists\n")
    .failure();
}

#[test]
fn download_package_fails_if_output_file_already_exists() {
  Test::new()
    .write("out", "")
    .args([
      "download",
      "--server",
      "http://example.com",
      "--fingerprint",
      &Fingerprint::from(Hash::bytes(&[])).to_string(),
      "out",
    ])
    .stderr("error: `out` already exists\n")
    .failure();
}

#[test]
fn download_package_fails_on_directory_size_mismatch() {
  let (directory, hash) = Directory::new().deco();
  let size = directory.len().into_u64();
  let (root, root_hash) = Directory::new()
    .insert_entry("foo", Entry::directory(hash, size + 1, Totals::default()))
    .deco();

  let server = Test::new()
    .serve()
    .write_server_file(root)
    .write_server_file(directory)
    .spawn();

  Test::new()
    .args([
      "download",
      "--server",
      &server.address(),
      "--fingerprint",
      &Fingerprint::from(root_hash).to_string(),
      "out",
    ])
    .stderr(&format!(
      "error: downloaded file has size {} in manifest but size {size} on disk\n",
      size + 1,
    ))
    .failure();

  server.terminate().success();
}

#[test]
fn download_package_fails_on_directory_totals_mismatch() {
  let mut subdirectory = Directory::new();
  subdirectory.insert_file("foo", b"bar");

  let (subdirectory_deco, subdirectory_hash) = subdirectory.deco();

  let root = Directory::new()
    .insert_entry(
      "sub",
      Entry::directory(
        subdirectory_hash,
        u64::try_from(subdirectory_deco.len()).unwrap(),
        Totals {
          directories: 0,
          directory_size: 0,
          file_size: 100,
          files: 1,
        },
      ),
    )
    .encode_to_vec();

  let fingerprint = Fingerprint::from(Hash::bytes(&root));

  let server = Test::new()
    .serve()
    .write_server_file(root)
    .write_server_file(subdirectory_deco)
    .spawn();

  Test::new()
    .args([
      "download",
      "--server",
      &server.address(),
      "--fingerprint",
      &fingerprint.to_string(),
      "out",
    ])
    .stderr(&format!(
      "
        error: directory `{subdirectory_hash}` totals error
               └─ totals mismatch, found 3 bytes in 1 file and 0 bytes in 0 \
        directories but expected 100 bytes in 1 file and 0 bytes in 0 directories
      ",
    ))
    .failure();

  server.terminate().success();
}

#[test]
fn download_package_fails_on_directory_totals_overflow() {
  let (root, hash) = Directory::new()
    .insert_entry("bar", Entry::file(Hash::bytes(b"bar"), u64::MAX))
    .insert_file("foo", b"f")
    .deco();

  let server = Test::new().serve().write_server_file(root).spawn();

  Test::new()
    .args([
      "download",
      "--server",
      &server.address(),
      "--fingerprint",
      &Fingerprint::from(hash).to_string(),
      "out",
    ])
    .stderr(&format!(
      "
        error: directory `{hash}` totals error
               └─ totals overflowed
      ",
    ))
    .failure();

  server.terminate().success();
}

#[test]
fn download_package_fails_on_hash_mismatch() {
  let expected = Hash::bytes(b"baz");
  let actual = Hash::bytes(b"bar");

  let server = Test::new()
    .serve()
    .write(&format!("files/{expected}"), "bar")
    .spawn();

  Test::new()
    .args([
      "download",
      "--server",
      &server.address(),
      "--fingerprint",
      &Fingerprint::from(expected).to_string(),
      "out",
    ])
    .stderr(&format!(
      "error: downloaded file hash mismatch: expected {expected} but got {actual}\n",
    ))
    .failure();

  server.terminate().success();
}

#[test]
fn download_package_fails_on_size_mismatch() {
  let (root, hash) = Directory::new()
    .insert_entry("foo", Entry::file(Hash::bytes(b"bar"), 4))
    .deco();

  let server = Test::new()
    .serve()
    .write_server_file(root)
    .write_server_file("bar")
    .spawn();

  Test::new()
    .args([
      "download",
      "--server",
      &server.address(),
      "--fingerprint",
      &Fingerprint::from(hash).to_string(),
      "out",
    ])
    .stderr("error: downloaded file has size 4 in manifest but size 3 on disk\n")
    .failure();

  server.terminate().success();
}

#[test]
fn download_package_rejects_reserved_filename() {
  let (root, hash) = Directory::new()
    .insert_file("manifest.filepack", b"foo")
    .deco();

  let server = Test::new().serve().write_server_file(root).spawn();

  Test::new()
    .args([
      "download",
      "--server",
      &server.address(),
      "--fingerprint",
      &Fingerprint::from(hash).to_string(),
      "out",
    ])
    .stderr(
      "error: package contains reserved filename `manifest.filepack` at `manifest.filepack`\n",
    )
    .assert_absent("out")
    .failure();

  server.terminate().success();
}

#[test]
fn download_records_state() {
  let server = Test::new().serve().spawn();

  Test::new()
    .touch("foo")
    .arg("create")
    .success()
    .args(["--quiet", "upload", "--server", &server.address(), "--new"])
    .success();

  let test = Test::new()
    .arg("create")
    .success()
    .args(["--quiet", "upload", "--server", &server.address(), "--new"])
    .success();

  let revision = fingerprint(&test.path().join("manifest.filepack"))
    .revision()
    .hash();

  let test = Test::new()
    .args([
      "download",
      "--server",
      &server.address(),
      "--revision",
      &revision.to_string(),
      "out",
    ])
    .success();

  assert_eq!(
    State::load(&test.path().join("out")).unwrap(),
    State {
      servers: BTreeMap::from([(
        format!("{}/", server.address()),
        ServerState {
          number: 2,
          revision,
        },
      )]),
    },
  );

  server.terminate().success();
}

#[test]
fn download_rejects_invalid_signature() {
  let (revision, public_key, mut signature) = signed_revision();

  signature.get_mut(&3).unwrap()[32] ^= 1;

  let signature = signature.encode_to_vec();

  let server = StubServer::new()
    .file(revision.encode_to_vec())
    .file(signature.clone())
    .revision(&revision, &[Hash::bytes(&signature)])
    .spawn();

  Test::new()
    .args([
      "download",
      "--server",
      &server.address(),
      "--revision",
      &revision.hash().to_string(),
      "out",
    ])
    .stderr(&format!(
      "
        error: invalid signature for key `{public_key}`
               ├─ signature error
               └─ Verification equation was not satisfied
      "
    ))
    .assert_absent("out")
    .failure();
}

#[test]
fn download_rejects_signature_for_different_revision() {
  let (signed, _public_key, signature) = signed_revision();

  let signature = signature.encode_to_vec();

  let revision = Fingerprint::from(Hash::bytes(b"foo")).revision();

  let server = StubServer::new()
    .file(revision.encode_to_vec())
    .file(signature.clone())
    .revision(&revision, &[Hash::bytes(&signature)])
    .spawn();

  Test::new()
    .args([
      "download",
      "--server",
      &server.address(),
      "--revision",
      &revision.hash().to_string(),
      "out",
    ])
    .stderr(&format!(
      "error: signature revision `{}` does not match package revision `{}`\n",
      signed.hash(),
      revision.hash(),
    ))
    .assert_absent("out")
    .failure();
}

#[test]
fn download_requires_signature_from_key() {
  let server = Test::new().serve().spawn();

  let test = Test::new()
    .keygen("master")
    .keygen("bar")
    .create_dir("foo")
    .args(["create", "--sign", "foo"])
    .success()
    .args([
      "--quiet",
      "upload",
      "--server",
      &server.address(),
      "--new",
      "foo",
    ])
    .success();

  let revision = fingerprint(&test.path().join("foo/manifest.filepack"))
    .revision()
    .hash()
    .to_string();

  test
    .args([
      "download",
      "--server",
      &server.address(),
      "--revision",
      &revision,
      "--key",
      "bar",
      "out",
    ])
    .stderr("error: no signature found for key `bar`\n")
    .assert_absent("out")
    .failure();

  server.terminate().success();
}

#[test]
fn download_retrieves_file() {
  let server = Test::new().serve().assert_server_file("bar").spawn();

  Test::new()
    .write("foo", "bar")
    .args(["upload", "--server", &server.address(), "--file", "foo"])
    .success();

  let hash = Hash::bytes(b"bar");

  Test::new()
    .args([
      "download",
      "--server",
      &server.address(),
      "--file",
      &hash.to_string(),
      "foo",
    ])
    .assert_file("foo", "bar")
    .success();

  server.terminate().success();
}

#[test]
fn download_retrieves_package() {
  let server = Test::new().serve().spawn();

  let test = Test::new()
    .write("foo", "aaa")
    .write("bar", "bbb")
    .create_dir("empty")
    .write("sub/baz", "ccc")
    .write("sub/qux", "ddd")
    .arg("create")
    .success();

  let path = test.path().join("manifest.filepack");
  let expected = manifest(&path);
  let fingerprint = fingerprint(&path);

  test
    .args([
      "upload",
      "--server",
      &server.address(),
      "--new",
      "manifest.filepack",
    ])
    .stderr(
      "
        uploading 4 of 4 files
        created package number 1
      ",
    )
    .success();

  let downloaded = Test::new()
    .args([
      "download",
      "--server",
      &server.address(),
      "--fingerprint",
      &fingerprint.to_string(),
      "out",
    ])
    .assert_file("out/foo", "aaa")
    .assert_file("out/bar", "bbb")
    .assert_file("out/sub/baz", "ccc")
    .assert_file("out/sub/qux", "ddd")
    .assert_dir("out/empty")
    .success();

  assert_eq!(
    manifest(&downloaded.path().join("out/manifest.filepack")),
    expected,
  );

  downloaded
    .args(["verify", "out"])
    .stderr("successfully verified 4 files totaling 12 bytes\n")
    .success();

  server.terminate().success();
}

#[test]
fn download_retrieves_package_with_metadata() {
  let server = Test::new().serve().spawn();

  let mut artwork = Cursor::new(Vec::new());
  DynamicImage::new_rgb8(10, 10)
    .write_to(&mut artwork, ImageFormat::Png)
    .unwrap();

  let test = Test::new()
    .write("foo", "bar")
    .write("cover.png", artwork.into_inner())
    .write("README.md", "baz")
    .write(
      "filepack.yaml",
      "
        title: Foo
        artwork: cover.png
        readme: README.md
      ",
    )
    .arg("create")
    .success();

  let path = test.path().join("manifest.filepack");
  let expected = fs::read(&path).unwrap();
  let fingerprint = fingerprint(&path);

  test
    .args([
      "upload",
      "--server",
      &server.address(),
      "--new",
      "manifest.filepack",
    ])
    .stderr(
      "
        uploading 5 of 5 files
        created package number 1
      ",
    )
    .success();

  let downloaded = Test::new()
    .args([
      "download",
      "--server",
      &server.address(),
      "--fingerprint",
      &fingerprint.to_string(),
      "out",
    ])
    .assert_file("out/foo", "bar")
    .assert_file("out/README.md", "baz")
    .success()
    .args(["verify", "out"])
    .stderr("successfully verified 5 files totaling 286 bytes\n")
    .success();

  assert_eq!(
    fs::read(downloaded.path().join("out/manifest.filepack")).unwrap(),
    expected,
  );

  server.terminate().success();
}

#[test]
fn download_retrieves_package_without_revision() {
  let server = Test::new().serve().spawn();

  let test = Test::new()
    .write("foo", "bar")
    .arg("create")
    .success()
    .args([
      "--quiet",
      "upload",
      "--server",
      &server.address(),
      "--no-revision",
    ])
    .success();

  let fingerprint = fingerprint(&test.path().join("manifest.filepack")).to_string();

  Test::new()
    .args([
      "download",
      "--server",
      &server.address(),
      "--fingerprint",
      &fingerprint,
      "out",
    ])
    .assert_file("out/foo", "bar")
    .success()
    .args(["verify", "out", "--fingerprint", &fingerprint])
    .stderr("successfully verified 1 file totaling 3 bytes\n")
    .success();

  server.terminate().success();
}

#[test]
fn download_retrieves_revision() {
  let server = Test::new().serve().spawn();

  let test = Test::new()
    .write("foo", "bar")
    .arg("create")
    .success()
    .args(["--quiet", "upload", "--server", &server.address(), "--new"])
    .success()
    .write("foo", "baz")
    .arg("update")
    .success()
    .args(["--quiet", "upload", "--server", &server.address()])
    .success();

  let path = test.path().join("manifest.filepack");

  let revision = Revision {
    package: fingerprint(&path),
    parents: manifest(&path).parents,
  }
  .hash()
  .to_string();

  let downloaded = Test::new()
    .args([
      "download",
      "--server",
      &server.address(),
      "--revision",
      &revision,
      "out",
    ])
    .assert_file("out/foo", "baz")
    .success();

  assert_eq!(
    fs::read(downloaded.path().join("out/manifest.filepack")).unwrap(),
    fs::read(&path).unwrap(),
  );

  downloaded
    .args(["verify", "out", "--revision", &revision])
    .stderr("successfully verified 1 file totaling 3 bytes\n")
    .success();

  server.terminate().success();
}

#[test]
fn download_retrieves_signatures() {
  let server = Test::new().serve().spawn();

  let test = Test::new()
    .keygen("master")
    .write("foo/bar", "baz")
    .args(["create", "--sign", "foo"])
    .success()
    .args([
      "--quiet",
      "upload",
      "--server",
      &server.address(),
      "--new",
      "foo",
    ])
    .success();

  let path = test.path().join("foo/manifest.filepack");

  let downloaded = Test::new()
    .args([
      "download",
      "--server",
      &server.address(),
      "--revision",
      &fingerprint(&path).revision().hash().to_string(),
      "out",
    ])
    .success();

  assert_eq!(
    fs::read(downloaded.path().join("out/manifest.filepack")).unwrap(),
    fs::read(&path).unwrap(),
  );

  downloaded
    .args([
      "verify",
      "out",
      "--key",
      &test.read("keychain/master.public"),
    ])
    .stderr("successfully verified 1 file totaling 3 bytes with 1 signature\n")
    .success();

  server.terminate().success();
}

#[test]
fn download_retrieves_unregistered_package() {
  let (directory, hash) = Directory::new().insert_file("foo", b"bar").deco();

  let revision = Fingerprint::from(hash).revision();

  let server = Test::new()
    .serve()
    .write_server_file("bar")
    .write_server_file(directory)
    .write_server_file(revision.encode_to_vec())
    .spawn();

  Test::new()
    .args([
      "download",
      "--server",
      &server.address(),
      "--revision",
      &revision.hash().to_string(),
      "out",
    ])
    .assert_absent("out/.filepack")
    .assert_file("out/foo", "bar")
    .success()
    .args(["verify", "out"])
    .stderr("successfully verified 1 file totaling 3 bytes\n")
    .success();

  server.terminate().success();
}

#[test]
fn download_revision_fails_on_hash_mismatch() {
  let revision = Fingerprint::from(Hash::bytes(b"baz")).revision().hash();

  let expected = Hash::from(revision);

  let server = Test::new()
    .serve()
    .write(&format!("files/{expected}"), "bar")
    .spawn();

  Test::new()
    .args([
      "download",
      "--server",
      &server.address(),
      "--revision",
      &revision.to_string(),
      "out",
    ])
    .stderr(&format!(
      "error: downloaded file hash mismatch: expected {expected} but got {}\n",
      Hash::bytes(b"bar"),
    ))
    .failure();

  server.terminate().success();
}

#[test]
fn download_revision_fails_when_not_found() {
  let server = Test::new().serve().spawn();

  let revision = Fingerprint::from(Hash::bytes(b"foo")).revision().hash();

  let hash = Hash::from(revision);

  Test::new()
    .args([
      "download",
      "--server",
      &server.address(),
      "--revision",
      &revision.to_string(),
      "out",
    ])
    .stderr(&format!(
      "error: response from {}/api/file/{hash} failed with status 404 Not Found: file with hash \
      {hash} not found\n",
      server.address(),
    ))
    .failure();

  server.terminate().success();
}

#[test]
fn download_verifies_signature_from_key() {
  let server = Test::new().serve().spawn();

  let test = Test::new()
    .keygen("master")
    .create_dir("foo")
    .args(["create", "--sign", "foo"])
    .success()
    .args([
      "--quiet",
      "upload",
      "--server",
      &server.address(),
      "--new",
      "foo",
    ])
    .success();

  let revision = fingerprint(&test.path().join("foo/manifest.filepack"))
    .revision()
    .hash()
    .to_string();

  for (key, output) in [
    ("master", "name"),
    (&*test.read("keychain/master.public"), "public-key"),
  ] {
    Test::new()
      .data_dir(test.path().as_str())
      .args([
        "download",
        "--server",
        &server.address(),
        "--revision",
        &revision,
        "--key",
        key,
        output,
      ])
      .assert_dir(output)
      .success();
  }

  server.terminate().success();
}

#[test]
fn private_download_requires_auth() {
  let server = Test::new()
    .write_key_pair("master")
    .write_server_file("bar")
    .ready_address()
    .args([
      "serve",
      "--address",
      "127.0.0.1",
      "--http-port",
      "0",
      "--domain",
      "localhost",
      "--admin-key",
      "master",
      "--private",
    ])
    .spawn();

  let hash = Hash::bytes(b"bar");

  Test::new()
    .args([
      "download",
      "--server",
      &server.address(),
      "--file",
      &hash.to_string(),
      "foo",
    ])
    .stderr(&format!(
      "error: response from {}/api/file/{hash} failed with status 401 Unauthorized: missing authorization header\n",
      server.address(),
    ))
    .failure();

  Test::new()
    .write_key_pair("master")
    .args([
      "download",
      "--server",
      &server.address(),
      "--auth",
      "master",
      "--file",
      &hash.to_string(),
      "foo",
    ])
    .assert_file("foo", "bar")
    .success();

  server.terminate().success();
}
