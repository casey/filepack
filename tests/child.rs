use super::*;

pub(crate) struct Child {
  child: Option<std::process::Child>,
  port: Option<u16>,
  test: Option<Test>,
}

impl Child {
  pub(crate) fn address(&self) -> String {
    format!("http://localhost:{}", self.port.unwrap())
  }

  pub(crate) fn get(&self, path: impl Into<String>) -> Request<'_> {
    Request::new(self, Method::GET, path)
  }

  pub(crate) fn new(child: std::process::Child, port: Option<u16>, test: Test) -> Self {
    Self {
      child: Some(child),
      port,
      test: Some(test),
    }
  }

  pub(crate) fn port(&self) -> u16 {
    self.port.unwrap()
  }

  pub(crate) fn put(&self, path: impl Into<String>) -> Request<'_> {
    Request::new(self, Method::PUT, path)
  }

  #[track_caller]
  pub(crate) fn register(&self, username: &str, label: &str) {
    let (child, _test) = Test::new()
      .args(["invite", "--server", &self.address(), label])
      .spawn()
      .take();

    let output = child.wait_with_output().unwrap();

    assert!(output.status.success());

    let url = String::from_utf8(output.stdout).unwrap();

    let invite = url.trim().rsplit_once('/').unwrap().1;

    Request::new(self, Method::POST, format!("/register/{invite}"))
      .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
      .body(
        url::form_urlencoded::Serializer::new(String::new())
          .append_pair(
            "credential",
            &passkey::Authenticator::new(username.as_bytes()).registration(),
          )
          .append_pair("username", username)
          .finish(),
      )
      .status(StatusCode::SEE_OTHER)
      .send();
  }

  #[track_caller]
  pub(crate) fn success(mut self) -> Test {
    let (child, test) = self.take();

    let output = child.wait_with_output().unwrap();

    test.status_with_output(0, output)
  }

  pub(crate) fn take(&mut self) -> (std::process::Child, Test) {
    (self.child.take().unwrap(), self.test.take().unwrap())
  }

  #[cfg(unix)]
  pub(crate) fn terminate(self) -> Self {
    let pid = self.child.as_ref().unwrap().id();

    let result = unsafe { libc::kill(pid.try_into().unwrap(), libc::SIGTERM) };

    assert_eq!(result, 0, "{}", std::io::Error::last_os_error());

    self
  }

  #[cfg(windows)]
  pub(crate) fn terminate(self) -> Self {
    use windows_sys::Win32::System::Console::{CTRL_BREAK_EVENT, GenerateConsoleCtrlEvent};

    let pid = self.child.as_ref().unwrap().id();

    let result = unsafe { GenerateConsoleCtrlEvent(CTRL_BREAK_EVENT, pid) };

    assert_ne!(result, 0, "{}", std::io::Error::last_os_error());

    self
  }
}

impl Drop for Child {
  fn drop(&mut self) {
    if let Some(child) = self.child.as_mut() {
      child.kill().unwrap();
      child.wait().unwrap();
    }
  }
}
