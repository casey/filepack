use super::*;

#[test]
fn gc_removes_orphaned_package_data() {
  let server = Test::new().serve().spawn();

  Test::new()
    .write("foo", "bar")
    .arg("create")
    .success()
    .args([
      "upload",
      "--server",
      &server.address(),
      "--new",
      "manifest.filepack",
    ])
    .stderr(
      "
        uploading 1 of 1 file
        created package number 1
      ",
    )
    .success();

  Test::new()
    .args(["delete", "--server", &server.address(), "1"])
    .success();

  Test::new()
    .args(["gc", "--server", &server.address()])
    .stderr("removed 1 revision, 0 signatures, 1 package, 1 directory, and 3 files, freeing 84 B\n")
    .success();

  Test::new()
    .args(["gc", "--server", &server.address()])
    .stderr(
      "removed 0 revisions, 0 signatures, 0 packages, 0 directories, and 0 files, freeing 0 B\n",
    )
    .success();

  server.terminate().success();
}

#[test]
fn quiet() {
  let server = Test::new().serve().spawn();

  Test::new()
    .args(["--quiet", "gc", "--server", &server.address()])
    .success();

  server.terminate().success();
}
