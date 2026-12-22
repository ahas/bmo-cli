//! Where the tool verb stands: the data root, a variable read from the environment, else from the env file
//! a unit publishes under the data root, and a variable of the run the verb is in (docs/api.md, 「The tool verb」).

use std::path::{Path, PathBuf};

use serde_json::Value;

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

/// A variable of the run: the one `run.json` records in the place `BMO_AGENT_PLACE` names, or the process's
/// own where no place is named. A line a person typed, and a record that does not read, name none.
pub fn run_variable(name: &str) -> Option<String> {
  let Some(place) = variable("BMO_AGENT_PLACE") else {
    return variable(name);
  };
  let text = std::fs::read_to_string(Path::new(&place).join("run.json")).ok()?;
  let record: Value = serde_json::from_str(&text).ok()?;

  if record["person"] == Value::Bool(true) {
    return None;
  }

  record["env"][name]
    .as_str()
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
