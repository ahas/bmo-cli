//! Where the tool verb stands: the data root, and a variable read from the environment, else from the env file
//! a unit publishes under the data root (docs/api.md, 「The tool verb」).

use std::path::{Path, PathBuf};

/// The data root: `BMO_DATA_DIR`, else `.local/share/bmo/data` in the home directory; why not where neither
/// variable is set.
pub fn data_root() -> Result<PathBuf, String> {
  if let Some(root) = variable("BMO_DATA_DIR") {
    return Ok(PathBuf::from(root));
  }

  variable("HOME")
    .map(|home| PathBuf::from(home).join(".local/share/bmo/data"))
    .ok_or_else(|| "the data root is named by neither BMO_DATA_DIR nor HOME".to_owned())
}

/// A variable of the environment, trimmed, where it is set and not blank.
pub fn variable(name: &str) -> Option<String> {
  std::env::var(name)
    .ok()
    .map(|value| value.trim().to_owned())
    .filter(|value| !value.is_empty())
}

/// A variable of the environment, else the value the env file `file` under `root` gives it.
pub fn published(name: &str, root: &Path, file: &str) -> Option<String> {
  variable(name).or_else(|| {
    dotenvy::from_path_iter(root.join(file))
      .ok()?
      .filter_map(Result::ok)
      .find(|(key, _)| key == name)
      .map(|(_, value)| value)
      .filter(|value| !value.is_empty())
  })
}

/// The namespace `bmo` calls other units under.
pub const NAMESPACE: &str = "cli";

/// The key `bmo` calls under: the file `env/identity/cli.token` of the data root, trimmed, where it stands and is
/// not blank. A unit that takes keys asks the account service whom the key belongs to.
pub fn own_key(root: &Path) -> Option<String> {
  std::fs::read_to_string(root.join("env/identity").join(format!("{NAMESPACE}.token")))
    .ok()
    .map(|key| key.trim().to_owned())
    .filter(|key| !key.is_empty())
}
