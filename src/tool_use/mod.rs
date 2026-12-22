//! The tool verb, `bmo use`: one hosted tool reached through the tool host's toolbook, its answer printed at
//! once or, asked of the tool host to run beyond the request, handed to the agent by a wake (docs/api.md, 「The tool
//! verb」).

pub mod calls;
pub mod described;
pub mod ground;
pub mod road;
pub mod toolbook;

use std::ffi::OsString;
use std::path::Path;
use std::process::ExitCode;

use clap::Parser;
use serde_json::json;

use self::toolbook::{Refusal, Toolbook};

/// The words `bmo use` reads.
#[derive(Parser, Debug)]
#[command(
  name = "bmo use",
  about = "Calls one hosted tool through the tool host's toolbook",
  disable_version_flag = true
)]
pub struct UseLine {
  /// The tool's full name, `<namespace>/<name>`.
  #[arg(value_name = "TOOL", required_unless_present_any = ["list", "status", "tools"])]
  pub tool: Option<String>,
  /// Print the tool as the host describes it, as text to read, instead of calling it.
  #[arg(long, conflicts_with_all = ["asynchronous", "sync", "args", "json"])]
  pub describe: bool,
  /// With --describe, print the host's object as JSON instead of the text.
  #[arg(long, requires = "describe")]
  pub raw: bool,
  /// Call the tool and wait for its answer (the default).
  #[arg(long, conflicts_with = "asynchronous")]
  pub sync: bool,
  /// Ask the tool host to run the call, which wakes the agent once it is done.
  #[arg(long = "async", id = "asynchronous")]
  pub asynchronous: bool,
  /// One argument; a value is typed by the tool's input schema.
  #[arg(long = "arg", value_name = "KEY=VALUE")]
  pub args: Vec<String>,
  /// The arguments as one JSON object, each `--arg` laid over it.
  #[arg(long, value_name = "OBJECT")]
  pub json: Option<String>,
  /// What to hand back with the answer when it comes.
  #[arg(long, value_name = "WORDS", requires = "asynchronous")]
  pub memory: Option<String>,
  /// The room the wake is for, else BMO_TURN_CHAT.
  #[arg(long, value_name = "ROOM", requires = "asynchronous", allow_negative_numbers = true)]
  pub room: Option<i64>,
  /// The agent the wake is for, else BMO_TURN_AGENT.
  #[arg(long, value_name = "NAME", requires = "asynchronous")]
  pub agent: Option<String>,
  /// The tools use reaches, one a line.
  #[arg(long, conflicts_with_all = ["tool", "status", "list"])]
  pub tools: bool,
  /// Words a listed tool's full name or description holds.
  #[arg(long, value_name = "WORDS", requires = "tools")]
  pub query: Option<String>,
  /// Every call the tool host keeps, one a line.
  #[arg(long, conflicts_with_all = ["tool", "status"])]
  pub list: bool,
  /// One call, as JSON.
  #[arg(long, value_name = "ID", conflicts_with_all = ["tool"])]
  pub status: Option<String>,
}

/// Answers `bmo use` given `words`, the road the caller named before the first word with it.
pub fn run(words: &[OsString], via: Option<&str>) -> ExitCode {
  let line = match UseLine::try_parse_from(
    std::iter::once(OsString::from("bmo use")).chain(words.iter().cloned()),
  ) {
    Ok(line) => line,
    Err(why) => why.exit(),
  };
  let root = match ground::data_root() {
    Ok(root) => root,
    Err(why) => return unread(&why),
  };
  if line.list {
    return listed(&root);
  }

  if let Some(id) = &line.status {
    return status(&root, id);
  }

  if line.tools {
    return tools(&root, line.query.as_deref());
  }

  let tool = line.tool.clone().unwrap_or_default();
  let book = Toolbook::found(&root);

  if let Some(why) = book.uncallable(&tool).filter(|_| !line.describe) {
    return unread(&why);
  }

  let described = match book.describe(&tool) {
    Ok(described) => described,
    Err(refusal) => return refused(&tool, &refusal),
  };

  if line.describe {
    if line.raw {
      println!("{}", serde_json::to_string_pretty(&described.shape).unwrap_or_default());
    } else {
      print!("{}", described::text(&tool, &described.shape));
    }

    return ExitCode::SUCCESS;
  }

  let arguments = match toolbook::arguments(line.json.as_deref(), &line.args, &described.input) {
    Ok(arguments) => arguments,
    Err(why) => return unread(&why),
  };

  if !line.asynchronous {
    return match book.call(&tool, &described.reached_by, arguments) {
      Ok(result) => match toolbook::refusal_of(&result) {
        Some(refusal) => refused(&tool, &refusal),
        None => {
          print!("{}", toolbook::printed(&result));

          ExitCode::SUCCESS
        }
      },
      Err(refusal) => refused(&tool, &refusal),
    };
  }

  let asked = json!({
    "tool": tool,
    "arguments": arguments,
    "memory": line.memory,
    "room": line
      .room
      .or_else(|| ground::variable("BMO_TURN_CHAT").and_then(|room| room.trim().parse().ok())),
    "agent": line.agent.or_else(|| ground::variable("BMO_TURN_AGENT")),
    "via": via.map(str::to_owned).or_else(|| ground::variable("BMO_TURN_VIA")),
  });

  match calls::Calls::found(&root).and_then(|calls| calls.start(&asked)) {
    Ok(answer) => {
      println!("{}", serde_json::to_string_pretty(&answer).unwrap_or_default());

      ExitCode::SUCCESS
    }
    Err(why) => not_started(&tool, &why),
  }
}

// The tools the toolbook lists, one a line: the full name, the proxy reaching it and its first sentence.
fn tools(root: &Path, query: Option<&str>) -> ExitCode {
  let book = Toolbook::found(root);

  match book.list(query) {
    Ok(listing) => {
      if listing.sessionless {
        eprintln!("bmo: use: {}", toolbook::SESSIONLESS);
      }

      listed_tools(&listing.items, query)
    }
    Err(refusal) => refused("list", &refusal),
  }
}

// The tools listed, one a line, or that none is.
fn listed_tools(listed: &[toolbook::Listed], query: Option<&str>) -> ExitCode {
  match listed {
    [] => {
      eprintln!(
        "bmo: use: no tool is listed{}",
        query.map(|query| format!(" for `{query}`")).unwrap_or_default()
      );

      ExitCode::SUCCESS
    }
    listed => {
      for item in listed {
        println!("{}  {}  {}", item.tool, item.reached_by, item.summary);
      }

      ExitCode::SUCCESS
    }
  }
}

// Every call the tool host keeps, one a line: its id, its state and its tool.
fn listed(root: &Path) -> ExitCode {
  match calls::Calls::found(root).and_then(|calls| calls.list()) {
    Ok(answer) => {
      for call in answer["items"].as_array().into_iter().flatten() {
        println!(
          "{}  {}  {}",
          call["id"].as_str().unwrap_or_default(),
          call["state"].as_str().unwrap_or_default(),
          call["tool"].as_str().unwrap_or_default()
        );
      }

      ExitCode::SUCCESS
    }
    Err(why) => unread(&why),
  }
}

// One call the tool host keeps, as JSON.
fn status(root: &Path, id: &str) -> ExitCode {
  match calls::Calls::found(root).and_then(|calls| calls.one(id)) {
    Ok(call) => {
      println!("{}", serde_json::to_string_pretty(&call).unwrap_or_default());

      ExitCode::SUCCESS
    }
    Err(why) => unread(&why),
  }
}

// A call that could not be started, and why.
fn not_started(tool: &str, why: &str) -> ExitCode {
  eprintln!("bmo: `{tool}` could not be started: {why}");

  ExitCode::from(1)
}

// A call refused, by its code and why.
fn refused(tool: &str, refusal: &Refusal) -> ExitCode {
  eprintln!("bmo: `{tool}` was refused: {}: {}", refusal.code, refusal.why);

  ExitCode::from(1)
}

// Words or a configuration that do not read.
fn unread(why: &str) -> ExitCode {
  eprintln!("bmo: use: {why}");

  ExitCode::from(2)
}
