use super::*;

#[test]
fn invite() {
  let server = Test::new()
    .write_key_pair("master")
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
    ])
    .spawn();

  Test::new()
    .write_key_pair("master")
    .args([
      "invite",
      "--server",
      &server.address(),
      "--auth",
      "master",
      "foo",
    ])
    .stdout_regex(&format!(
      "{}/invite/invite1[0-9a-f]{{32}}\n",
      server.address(),
    ))
    .success();

  server.terminate().success();
}

#[test]
fn invite_requires_https() {
  let server = Test::new()
    .ready_address()
    .args([
      "serve",
      "--address",
      "127.0.0.1",
      "--http-port",
      "0",
      "--domain",
      "foo",
      "--unrestricted-writes",
    ])
    .spawn();

  Test::new()
    .args(["invite", "--server", &server.address(), "bar"])
    .stderr(&format!(
      "error: response from {}/api/invite failed with status 400 Bad Request: invites require HTTPS\n",
      server.address(),
    ))
    .failure();

  server.terminate().success();
}
