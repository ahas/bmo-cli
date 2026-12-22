//! The tool host's calls face (`docs/api.md`, 「Asynchronous: the tool host keeps the call」): a call asked of the host, which keeps its
//! record and runs it, and the records it answers back. Nothing of a call is written in the caller's file system.

use std::path::Path;

use serde_json::Value;

use super::ground;
use super::toolbook::DEFAULT_PORT;

/// The tool host's calls face: the port and the token the toolbook is asked with.
pub struct Calls {
  base: String,
  token: String,
  agent: ureq::Agent,
}

impl Calls {
  /// The calls face the caller reaches, or why not where it holds no tool session token.
  pub fn found(root: &Path) -> Result<Self, String> {
    let token = ground::variable("BMO_MCP_TOKEN").ok_or(
      "the calls kept are read from an agent's session, and this shell holds none (BMO_MCP_TOKEN is not set)",
    )?;
    let port = ground::published("BMO_MCP_HOST_PORT", root, "env/pocket.env")
      .unwrap_or_else(|| DEFAULT_PORT.to_owned());
    let agent = super::road::agent(ureq::Agent::config_builder().http_status_as_error(false));

    Ok(Self {
      base: format!("http://127.0.0.1:{port}"),
      token,
      agent,
    })
  }

  /// The call `asked` started by the host: its id and state.
  pub fn start(&self, asked: &Value) -> Result<Value, String> {
    let response = self
      .agent
      .post(&format!("{}/use", self.base))
      .header("Authorization", format!("Bearer {}", self.token))
      .send_json(asked)
      .map_err(|why| format!("the tool host at {} is out of reach: {why}", self.base))?;

    answer(response)
  }

  /// Every call the caller's session keeps, oldest first.
  pub fn list(&self) -> Result<Value, String> {
    let response = self
      .agent
      .get(&format!("{}/use", self.base))
      .header("Authorization", format!("Bearer {}", self.token))
      .call()
      .map_err(|why| format!("the tool host at {} is out of reach: {why}", self.base))?;

    answer(response)
  }

  /// One call the caller's session keeps, as it stands.
  pub fn one(&self, id: &str) -> Result<Value, String> {
    if !readable(id) {
      return Err(format!("`{id}` names no call"));
    }

    let response = self
      .agent
      .get(&format!("{}/use/{id}", self.base))
      .header("Authorization", format!("Bearer {}", self.token))
      .call()
      .map_err(|why| format!("the tool host at {} is out of reach: {why}", self.base))?;

    answer(response)
  }
}

// One answer of the calls face: its body, or its refusal by the code and error it answers.
fn answer(mut response: ureq::http::Response<ureq::Body>) -> Result<Value, String> {
  let status = response.status();
  let body: Value = response.body_mut().read_json().unwrap_or(Value::Null);

  if !status.is_success() {
    let code = body["code"].as_str().unwrap_or("refused");
    let why = body["error"].as_str().unwrap_or_default();

    return Err(format!("the tool host answered {code}: {why}"));
  }

  Ok(body)
}

// Whether `id` can name a call: letters, digits, `_` and `-` alone.
fn readable(id: &str) -> bool {
  !id.is_empty()
    && id
      .chars()
      .all(|character| character.is_ascii_alphanumeric() || matches!(character, '_' | '-'))
}
