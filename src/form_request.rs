use {
  super::*,
  axum::{
    Form,
    extract::{FromRequest, Request},
  },
  serde::de::DeserializeOwned,
};

pub(crate) struct FormRequest<T>(T);

impl<T: Json> Describe for FormRequest<T> {
  fn describe(endpoint: &mut reference::Endpoint, _registry: &mut deco::Registry) {
    let json::Schema::Struct { fields, .. } = T::schema() else {
      unreachable!()
    };

    endpoint.request = Some(reference::Request::Form { fields });
  }
}

impl<T> Deref for FormRequest<T> {
  type Target = T;

  fn deref(&self) -> &T {
    &self.0
  }
}

impl<T: DeserializeOwned, S: Send + Sync> FromRequest<S> for FormRequest<T> {
  type Rejection = PageError;

  async fn from_request(request: Request, state: &S) -> Result<Self, PageError> {
    let Form(form) = Form::<T>::from_request(request, state)
      .await
      .context(server_error::Form)?;

    Ok(Self(form))
  }
}
