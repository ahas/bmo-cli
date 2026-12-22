//! The tool verb (docs/api.md, 「The tool verb」): a tool resolved through a stand-in toolbook and called with
//! `call` or `act`, its answer printed or refused, and an asynchronous call asked of the stand-in host and read
//! back from it.

use crate::support;

use std::path::PathBuf;
use std::process::Output;

use serde_json::{Value, json};
use support::stand_ins::{self, SESSION_TOKEN, StandIn};
use support::{Bench, errors, lines};

// A bench with a stand-in tool host.
struct Stage {
  bench: Bench,
  host: StandIn,
}

impl Stage {
  fn new() -> Self {
    Self {
      bench: Bench::new(),
      host: stand_ins::tool_host(),
    }
  }

  fn root(&self) -> PathBuf {
    self.bench.path().join("data")
  }

  // `bmo` run with `words` as a turn of agent-a in room -5 would run it.
  fn bmo(&self, words: &[&str]) -> Output {
    self.bmo_with(words, &[])
  }

  // As `bmo`, with `variables` laid over the turn's own.
  fn bmo_with(&self, words: &[&str], variables: &[(&str, &str)]) -> Output {
    let port = self.host.port.to_string();
    let mut command = self.bench.bmo_command(words);

    command
      .env("BMO_DATA_DIR", self.root())
      .envs([
        ("BMO_MCP_TOKEN", SESSION_TOKEN),
        ("BMO_MCP_HOST_PORT", &port),
        ("BMO_RUN_CHAT", "-5"),
        ("BMO_RUN_AGENT", "agent-a"),
      ])
      .envs(variables.iter().copied());

    support::run(command, None)
  }

  // The toolbook tools the host was asked, with the inner tool each named.
  fn asked(&self) -> Vec<(String, String)> {
    self
      .host
      .sent()
      .iter()
      .filter(|sent| sent.path == "/mcp/toolbook")
      .map(|sent| {
        let params = &sent.body["params"];

        (
          params["name"].as_str().unwrap().to_owned(),
          params["arguments"]["tool"].as_str().unwrap().to_owned(),
        )
      })
      .collect()
  }

  // An asynchronous call started, its id answered.
  fn started(&self, words: &[&str]) -> String {
    let output = self.bmo(words);

    assert!(output.status.success(), "{}", errors(&output));

    let answer: Value = serde_json::from_slice(&output.stdout).unwrap();

    answer["id"].as_str().unwrap().to_owned()
  }
}

#[test]
fn a_sync_call_of_a_read_reaches_it_with_call_and_prints_its_text() {
  let stage = Stage::new();

  let output = stage.bmo(&["use", "web/read", "--arg", "name=12", "--arg", "count=3"]);

  assert!(output.status.success(), "{}", errors(&output));
  assert_eq!(lines(&output), [r#"read {"count":3,"name":"12"}"#, "second line"]);
  assert_eq!(
    stage.asked(),
    [
      ("describe".to_owned(), "web/read".to_owned()),
      ("call".to_owned(), "web/read".to_owned())
    ]
  );
  assert!(stage.host.sent().iter().all(|sent| sent.path == "/mcp/toolbook"));
}

#[test]
fn a_sync_call_of_an_act_reaches_it_with_act() {
  let stage = Stage::new();

  let output =
    stage.bmo(&["use", "bmo/say", "--sync", "--json", r#"{"text":"hi","to":1}"#, "--arg", "text=5"]);

  assert!(output.status.success(), "{}", errors(&output));
  assert_eq!(lines(&output), [r#"acted {"text":"5","to":1}"#]);
  assert_eq!(stage.asked()[1], ("act".to_owned(), "bmo/say".to_owned()));
}

#[test]
fn structured_content_is_printed_as_json() {
  let stage = Stage::new();

  let output = stage.bmo(&["use", "web/shape"]);

  assert!(output.status.success(), "{}", errors(&output));
  assert_eq!(serde_json::from_slice::<Value>(&output.stdout).unwrap(), json!({ "shape": "round" }));
}

#[test]
fn a_refused_call_ends_with_1_and_says_the_code() {
  let stage = Stage::new();

  let unknown = stage.bmo(&["use", "web/nope"]);

  assert_eq!(unknown.status.code(), Some(1));
  assert_eq!(
    errors(&unknown),
    "bmo: `web/nope` was refused: refused: ERROR: Tool web/nope not found\n"
  );
  assert!(unknown.stdout.is_empty());

  let wrong_token = stage.bmo_with(&["use", "web/read"], &[("BMO_MCP_TOKEN", "not-a-session")]);

  assert_eq!(wrong_token.status.code(), Some(1));
  assert_eq!(
    errors(&wrong_token),
    "bmo: `web/read` was refused: unauthorized: the token names no session\n"
  );
}

#[test]
fn words_that_do_not_read_end_with_2() {
  let stage = Stage::new();

  for words in [
    &["use", "web/read", "--arg", "name"][..],
    &["use", "web/read", "--json", "[1]"],
    &["use"],
  ] {
    assert_eq!(stage.bmo(words).status.code(), Some(2), "{words:?}");
  }

  assert_eq!(stage.bmo(&["use", "web/read", "--memory", "m"]).status.code(), Some(2));
}

#[test]
fn use_is_bmos_own_word_whatever_a_unit_declares() {
  let stage = Stage::new();
  stage.bench.unit("bmo-use", &["use"]);

  let output = stage.bmo(&["use", "web/shape"]);

  assert!(output.status.success(), "{}", errors(&output));
  assert!(!lines(&output).contains(&"bmo-use".to_owned()));
}

#[test]
fn an_async_call_is_asked_of_the_host_and_kept_there() {
  let stage = Stage::new();

  let output = stage.bmo(&[
    "--via",
    "road-1",
    "use",
    "web/read",
    "--async",
    "--memory",
    "tell the owner",
    "--arg",
    "name=page",
  ]);

  assert!(output.status.success(), "{}", errors(&output));

  let answer: Value = serde_json::from_slice(&output.stdout).unwrap();
  let id = answer["id"].as_str().unwrap();

  assert_eq!(id, "web-read-00000007");
  assert_eq!(answer["state"], json!("running"));
  assert_eq!(answer["record"], json!(format!("/kept/use/{id}")));

  let asked: Vec<_> = stage
    .host
    .sent()
    .into_iter()
    .filter(|sent| sent.method == "POST" && sent.path == "/use")
    .collect();

  assert_eq!(asked.len(), 1, "{asked:?}");
  assert_eq!(asked[0].method, "POST");
  assert_eq!(asked[0].body["tool"], json!("web/read"));
  assert_eq!(asked[0].body["arguments"], json!({ "name": "page" }));
  assert_eq!(asked[0].body["memory"], json!("tell the owner"));
  assert_eq!(asked[0].body["room"], json!(-5));
  assert_eq!(asked[0].body["agent"], json!("agent-a"));
  assert_eq!(asked[0].body["via"], json!("road-1"));
  assert_eq!(asked[0].body.get("maxSeconds"), None);
}

// The `room`, `agent` and `via` asked of the host by a call whose place records `record`.
fn asked_from_a_place(record: &Value) -> [Value; 3] {
  let stage = Stage::new();
  let place = stage.bench.path().join("place");

  std::fs::create_dir_all(&place).unwrap();
  std::fs::write(place.join("run.json"), record.to_string()).unwrap();

  let output = stage.bmo_with(
    &["use", "web/read", "--async"],
    &[("BMO_AGENT_PLACE", place.to_str().unwrap()), ("BMO_RUN_VIA", "road-of-the-process")],
  );

  assert!(output.status.success(), "{}", errors(&output));

  let sent = stage.host.sent();
  let asked = sent.iter().find(|sent| sent.path == "/use").unwrap();

  ["room", "agent", "via"].map(|key| asked.body[key].clone())
}

#[test]
fn an_async_call_names_the_run_its_place_records() {
  let env = json!({ "BMO_RUN_CHAT": "7", "BMO_RUN_AGENT": "agent-p", "BMO_RUN_VIA": "road-p" });

  assert_eq!(
    asked_from_a_place(&json!({ "person": false, "env": env })),
    [json!(7), json!("agent-p"), json!("road-p")]
  );
  assert_eq!(
    asked_from_a_place(&json!({ "person": true, "env": env })),
    [Value::Null, Value::Null, Value::Null]
  );
  assert_eq!(
    asked_from_a_place(&json!({ "person": false, "env": { "BMO_RUN_CHAT": "0" } })),
    [Value::Null, Value::Null, Value::Null]
  );
}

#[test]
fn a_status_and_a_list_ask_the_host_for_its_calls() {
  let stage = Stage::new();
  let id = stage.started(&["use", "web/read", "--async", "--room", "42", "--agent", "agent-b"]);

  let status: Value = serde_json::from_slice(&stage.bmo(&["use", "--status", &id]).stdout).unwrap();

  assert_eq!(status["id"], json!(id));
  assert_eq!(status["tool"], json!("web/read"));
  assert_eq!(status["state"], json!("running"));
  assert_eq!((status["room"].clone(), status["agent"].clone()), (json!(42), json!("agent-b")));
  assert_eq!(lines(&stage.bmo(&["use", "--list"])), [format!("{id}  running  web/read")]);
}

#[test]
fn an_unknown_tool_is_refused_before_the_host_is_asked_to_keep_it() {
  let stage = Stage::new();

  let output = stage.bmo(&["use", "web/nope", "--async"]);

  assert_eq!(output.status.code(), Some(1));
  assert!(stage.host.sent().iter().all(|sent| sent.path != "/use"));
}

#[test]
fn the_hosts_port_is_read_from_the_data_roots_env_file_where_the_environment_names_none() {
  let stage = Stage::new();
  let env = stage.root().join("env");

  std::fs::create_dir_all(&env).unwrap();
  std::fs::write(env.join("pocket.env"), format!("BMO_MCP_HOST_PORT={}\n", stage.host.port)).unwrap();

  let mut command = stage.bench.bmo_command(&["use", "web/shape"]);

  command.env("BMO_DATA_DIR", stage.root()).env("BMO_MCP_TOKEN", SESSION_TOKEN);

  let output = support::run(command, None);

  assert!(output.status.success(), "{}", errors(&output));
  assert_eq!(stage.asked().len(), 2);
}

#[test]
fn a_status_of_no_record_ends_with_2() {
  let stage = Stage::new();

  for id in ["web-read-00000000", "../escape"] {
    assert_eq!(stage.bmo(&["use", "--status", id]).status.code(), Some(2), "{id}");
  }
}

#[test]
fn a_call_with_neither_data_root_variable_is_refused_naming_both() {
  let stage = Stage::new();
  let mut command = stage.bench.bmo_command(&["use", "web/read"]);

  command.env_remove("HOME").env("BMO_MCP_TOKEN", SESSION_TOKEN);

  let output = support::run(command, None);

  assert_eq!(output.status.code(), Some(2));
  assert_eq!(errors(&output), "bmo: use: the data root is named by neither BMO_DATA_DIR nor HOME\n");
  assert!(stage.host.sent().is_empty());
}

#[test]
fn the_tools_are_listed_one_a_line_and_narrowed_by_a_query() {
  let stage = Stage::new();

  let output = stage.bmo(&["use", "--tools"]);

  assert!(output.status.success(), "{}", errors(&output));
  assert_eq!(
    lines(&output),
    [
      "bmo/say  act  Says a line.",
      "web/read  call  Reads a page.",
      "web/shape  call  Shapes."
    ]
  );
  assert_eq!(stage.host.sent()[0].body["params"], json!({ "name": "list", "arguments": {} }));

  let narrowed = stage.bmo(&["use", "--tools", "--query", "say"]);

  assert_eq!(lines(&narrowed), ["bmo/say  act  Says a line."]);
  assert_eq!(stage.host.sent()[1].body["params"]["arguments"], json!({ "query": "say" }));

  let none = stage.bmo(&["use", "--tools", "--query", "nothing"]);

  assert!(none.status.success(), "{}", errors(&none));
  assert!(lines(&none).is_empty());
  assert!(errors(&none).contains("no tool is listed for `nothing`"), "{}", errors(&none));
}

#[test]
fn a_tool_described_is_printed_as_the_hosts_object_and_not_called() {
  let stage = Stage::new();

  let output = stage.bmo(&["use", "bmo/say", "--describe", "--raw"]);

  assert!(output.status.success(), "{}", errors(&output));

  let shape: Value = serde_json::from_slice(&output.stdout).unwrap();

  assert_eq!(shape["reachedBy"], "act");
  assert_eq!(shape["manual"], "Call bmo/say well.");
  assert_eq!(shape["input"]["properties"]["text"]["type"], "string");
  assert_eq!(stage.asked(), [("describe".to_owned(), "bmo/say".to_owned())]);
  assert_eq!(stage.bmo(&["use", "web/nope", "--describe"]).status.code(), Some(1));
  assert_eq!(stage.bmo(&["use", "bmo/say", "--describe", "--async"]).status.code(), Some(2));
  assert_eq!(stage.bmo(&["use", "bmo/say", "--raw"]).status.code(), Some(2));
}

#[test]
fn a_tool_described_is_printed_as_text_to_read() {
  let stage = Stage::new();
  let output = stage.bmo(&["use", "bmo/say", "--describe"]);

  assert!(output.status.success(), "{}", errors(&output));

  let text = String::from_utf8(output.stdout).unwrap();

  assert!(text.starts_with("bmo/say (reached by act)\n"), "{text}");
  assert!(text.contains("Manual:\nCall bmo/say well."), "{text}");
  assert!(text.contains("- text (string, "), "{text}");
  assert!(text.contains("bmo use bmo/say --json"), "{text}");
  assert!(text.contains("isError"), "{text}");
}

// "A manual is read with no session" (docs/api.md, 「Reaching the tool host」): with no token, the toolbook is
// asked with none, and what it marks as read with no session is said so.
#[test]
fn with_no_session_a_tool_is_described_from_the_whole_catalogue_and_marked_so() {
  let stage = Stage::new();
  let output = stage.bmo_with(&["use", "bmo/say", "--describe"], &[("BMO_MCP_TOKEN", "")]);

  assert!(output.status.success(), "{}", errors(&output));

  let text = String::from_utf8(output.stdout).unwrap();

  assert!(text.contains("Manual:\nCall bmo/say well."), "{text}");
  assert!(
    text.ends_with(
      "Note: read with no session, from the whole catalogue the tool host serves; a tool is called from an \
       agent's session.\n"
    ),
    "{text}"
  );
  assert_eq!(stage.host.sent()[0].bearer, "");

  let raw = stage.bmo_with(&["use", "bmo/say", "--describe", "--raw"], &[("BMO_MCP_TOKEN", "")]);
  let shape: Value = serde_json::from_slice(&raw.stdout).unwrap();

  assert_eq!((shape["reachedBy"].clone(), shape["sessionless"].clone()), (json!("act"), json!(true)));
}

#[test]
fn with_no_session_the_tools_are_listed_from_the_whole_catalogue_and_marked_so() {
  let stage = Stage::new();
  let output = stage.bmo_with(&["use", "--tools", "--query", "web"], &[("BMO_MCP_TOKEN", "")]);

  assert!(output.status.success(), "{}", errors(&output));
  assert_eq!(lines(&output), ["web/read  call  Reads a page.", "web/shape  call  Shapes."]);
  assert_eq!(
    errors(&output),
    "bmo: use: read with no session, from the whole catalogue the tool host serves; a tool is called from an \
     agent's session\n"
  );
  assert_eq!(stage.host.sent()[0].bearer, "");
}

// "A call is made from an agent's session" (docs/api.md, 「Reaching the tool host」): with no token, neither a call
// nor an asynchronous one, a list nor a status asks the host anything, and a refused call names the next step.
#[test]
fn with_no_session_a_call_is_refused_naming_where_it_is_made_from() {
  let stage = Stage::new();

  for (words, token) in [
    (&["use", "web/read"][..], ""),
    (&["use", "web/read", "--async"], ""),
    (&["use", "web/read"], " \t "),
  ] {
    let output = stage.bmo_with(words, &[("BMO_MCP_TOKEN", token)]);

    assert_eq!(output.status.code(), Some(2), "{words:?} {token:?}");
    assert_eq!(
      errors(&output),
      "bmo: use: `web/read` was not called: a tool is called from an agent's session, and this shell holds none \
       (BMO_MCP_TOKEN is not set); read it here with `bmo use web/read --describe`, and call it from an agent's \
       session\n"
    );
    assert!(output.stdout.is_empty(), "{words:?}");
  }

  for words in [&["use", "--list"][..], &["use", "--status", "web-read-00000007"]] {
    let output = stage.bmo_with(words, &[("BMO_MCP_TOKEN", "")]);

    assert_eq!(output.status.code(), Some(2), "{words:?}");
    assert!(errors(&output).contains("agent's session"), "{}", errors(&output));
  }

  assert!(stage.host.sent().is_empty());
}
