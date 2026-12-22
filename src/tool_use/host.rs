//! The tool host as the caller reaches it: its port on this machine and the caller's own tool session
//! (docs/api.md, 「Reaching the tool host」).

use std::path::Path;

use super::{ground, road};

// The tool host's port where neither the environment nor the data root names one.
const DEFAULT_PORT: &str = "3290";

/// The tool host: under the caller's own tool session where it holds one, else read with no session.
pub struct Host {
  pub(super) base: String,
  pub(super) token: Option<String>,
  pub(super) agent: ureq::Agent,
}

impl Host {
  /// The host the caller reaches: its token from `BMO_MCP_TOKEN`, none where it is not set, and its port from
  /// `BMO_MCP_HOST_PORT`, else from the data root's `env/pocket.env`, else the default.
  pub fn found(root: &Path) -> Self {
    let port = ground::published("BMO_MCP_HOST_PORT", root, "env/pocket.env")
      .unwrap_or_else(|| DEFAULT_PORT.to_owned());

    Self {
      base: format!("http://127.0.0.1:{port}"),
      token: ground::variable("BMO_MCP_TOKEN"),
      agent: road::agent(&port),
    }
  }

  /// Why `tool` is not called from here, where the caller holds no tool session: a tool is called from an
  /// agent's session, and a shell with none reads its manual alone.
  pub fn uncallable(&self, tool: &str) -> Option<String> {
    self.token.is_none().then(|| {
      format!(
        "`{tool}` was not called: a tool is called from an agent's session, and this shell holds none \
         (BMO_MCP_TOKEN is not set); read it here with `bmo use {tool} --describe`, and call it from an agent's \
         session"
      )
    })
  }
}
