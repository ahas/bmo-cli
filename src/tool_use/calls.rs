//! The tool host's calls face (`docs/api.md`, 「Asynchronous: the tool host keeps the call」): a call asked of the
//! host, which keeps its record and runs it, and the records it answers back. Nothing of a call is written in the
//! caller's file system.

use serde_json::Value;

use super::host::Host;

impl Host {
  /// The call `asked` started by the host: its id and state.
  pub fn start(&self, asked: &Value) -> Result<Value, String> {
    let bearer = self.bearer()?;

    self.answered(
      self
        .agent
        .post(&format!("{}/use", self.base))
        .header("Authorization", bearer)
        .send_json(asked),
    )
  }

  /// Every call the caller's session keeps, oldest first.
  pub fn calls(&self) -> Result<Value, String> {
    self.read("/use")
  }

  /// One call the caller's session keeps, as it stands.
  pub fn one(&self, id: &str) -> Result<Value, String> {
    self.bearer()?;

    if !readable(id) {
      return Err(format!("`{id}` names no call"));
    }

    self.read(&format!("/use/{id}"))
  }

  fn read(&self, route: &str) -> Result<Value, String> {
    let bearer = self.bearer()?;

    self.answered(self.agent.get(&format!("{}{route}", self.base)).header("Authorization", bearer).call())
  }

  // The calls face is asked under a tool session alone.
  fn bearer(&self) -> Result<String, String> {
    self.token.as_ref().map(|token| format!("Bearer {token}")).ok_or_else(|| {
      "the calls kept are read from an agent's session, and this shell holds none (BMO_MCP_TOKEN is not set)"
        .to_owned()
    })
  }

  // One answer of the calls face: its body, or its refusal by the code and error it answers.
  fn answered(
    &self,
    response: Result<ureq::http::Response<ureq::Body>, ureq::Error>,
  ) -> Result<Value, String> {
    let mut response =
      response.map_err(|why| format!("the tool host at {} is out of reach: {why}", self.base))?;
    let status = response.status();
    let body: Value = response.body_mut().read_json().unwrap_or(Value::Null);

    if !status.is_success() {
      let code = body["code"].as_str().unwrap_or("refused");
      let why = body["error"].as_str().unwrap_or_default();

      return Err(format!("the tool host answered {code}: {why}"));
    }

    Ok(body)
  }
}

// Whether `id` can name a call: letters, digits, `_` and `-` alone.
fn readable(id: &str) -> bool {
  !id.is_empty()
    && id
      .chars()
      .all(|character| character.is_ascii_alphanumeric() || matches!(character, '_' | '-'))
}
