use super::*;

#[derive(Default, Deserialize, Serialize)]
pub struct Endpoint {
  pub admin: bool,
  pub authenticated: bool,
  pub description: String,
  pub parameters: Vec<Parameter>,
  pub public: bool,
  pub query: Vec<QueryParameter>,
  pub range: bool,
  pub request: Option<Request>,
  pub response: Option<Response>,
  pub secure: bool,
}
