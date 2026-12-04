use super::*;

pub(crate) struct JsonResponse(pub(crate) serde_json::Value);

impl IntoResponse for JsonResponse {
  fn into_response(self) -> Response {
    (
      [(header::CONTENT_TYPE, "application/json")],
      self.0.to_string(),
    )
      .into_response()
  }
}

impl Describe for JsonResponse {
  fn describe(endpoint: &mut crate::reference::Endpoint, _registry: &mut deco::Registry) {
    endpoint.response = Some(crate::reference::Response::Json);
  }
}
