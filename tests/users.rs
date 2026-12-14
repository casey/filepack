use super::*;

#[test]
fn users() {
  let server = Test::new()
    .ready_address()
    .args([
      "serve",
      "--address",
      "127.0.0.1",
      "--http-port",
      "0",
      "--domain",
      "localhost",
      "--unrestricted-writes",
    ])
    .spawn();

  server.register("foo", "bar");

  Test::new()
    .args(["users", "--server", &server.address()])
    .stdout(
      r#"
        {
          "foo": {
            "id": 1,
            "invite": "bar"
          }
        }
      "#,
    )
    .success();

  server.terminate().success();
}
