//! The road the tool verb's calls travel: the socket beside the port of an address of this machine, and
//! the address itself everywhere else (`docs/api.md`, 「The tool verb」).
//!
//! A road is named by the port beside which it stands, so which door a call reaches is decided by the URL
//! the call carries. Both doors are stood on here by hand — a `UnixListener` and a TCP listener answering
//! one route on one port — because the road is this module's own and the test says which door answered, and
//! what a door answers says the URL travelled whole: its path, its host and port, its bearer and its body.

use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpListener};
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::thread;

use serde_json::{Value, json};

/// The folder the road takes its roads from, read the way the road itself reads the machine's settings. A
/// test stands a road of its own in that folder, which is where the base would stand one, and takes it away
/// again when its own assertions have run.
struct Roads {
  path: PathBuf,
}

impl Roads {
  fn found() -> Self {
    let path = bmo_cli::tool_use::road::roads().expect("this machine has a folder roads stand in");
    std::fs::create_dir_all(&path).expect("the road folder is made");
    Self { path }
  }

  /// Where the road beside `port` stands.
  fn file(&self, port: u16) -> PathBuf {
    bmo_cli::tool_use::road::beside(&self.path, port)
  }

  /// The road a call to `url` would be taken by, which is how a test says a road stands where the road
  /// looks for one.
  fn taken(&self, url: &str) -> Option<PathBuf> {
    let _ = self;
    bmo_cli::tool_use::road::taken(url)
  }

  /// The road beside `port`, taken away again.
  fn clear(&self, port: u16) {
    let _ = std::fs::remove_file(self.file(port));
  }

  /// A port of this machine nothing stands on: found and let go again, so a call to it is refused and no
  /// road can stand beside it.
  fn free(&self) -> u16 {
    let listener = TcpListener::bind(own_address(0)).expect("a port is found");
    let port = listener.local_addr().expect("the port is read").port();
    self.clear(port);
    port
  }

  /// A road of a test's own, stood beside a port the test holds, so no two tests share a port and none of
  /// them ever asks a real unit's port whether a road stands beside it. The road is taken away when the test
  /// ends.
  fn road(&self) -> Road {
    let listener = TcpListener::bind(own_address(0)).expect("a port of this machine is held");
    let port = listener.local_addr().expect("the held port is read").port();
    let file = self.file(port);
    let _ = std::fs::remove_file(&file);
    let standing = UnixListener::bind(&file).expect("a road stands beside the held port");
    Road {
      address: Address {
        listener,
        port,
        roads: self.clone(),
      },
      standing,
      file,
    }
  }

  /// A port of this machine nothing stands a road beside, held for one test.
  fn address(&self) -> Address {
    let listener = TcpListener::bind(own_address(0)).expect("a port of this machine is held");
    let port = listener.local_addr().expect("the held port is read").port();
    self.clear(port);
    Address {
      listener,
      port,
      roads: self.clone(),
    }
  }
}

impl Clone for Roads {
  fn clone(&self) -> Self {
    Self {
      path: self.path.clone(),
    }
  }
}

/// A port of this machine, held by a listener that answers nobody: the call a test sends it is carried to
/// whatever road stands beside it, and refused where none does.
struct Address {
  listener: TcpListener,
  port: u16,
  roads: Roads,
}

impl Address {
  /// The URL of a route on this port.
  fn url(&self, path: &str) -> String {
    format!("http://127.0.0.1:{}/{}", self.port, path.trim_start_matches('/'))
  }

  /// The port the address stands on.
  fn port(&self) -> u16 {
    self.port
  }

  /// The address itself stood on, until one whole call has been read and answered. A door opened and sent
  /// nothing — a call's asking whether a road stands — is left and the next door waited for.
  fn answered_by(&self, by: &'static str) -> thread::JoinHandle<()> {
    let listener = self.listener.try_clone().expect("the held port answers again");
    thread::spawn(move || {
      while let Ok((door, _)) = listener.accept() {
        if served(door, by) {
          return;
        }
      }
    })
  }
}

impl Drop for Address {
  fn drop(&mut self) {
    // The road beside the port is taken away; the port itself goes with the last handle on it, which is
    // this struct's field and is dropped in the same breath.
    self.roads.clear(self.port);
  }
}

/// A road stood beside a held port, with the address it stands beside behind it.
struct Road {
  address: Address,
  standing: UnixListener,
  file: PathBuf,
}

impl Road {
  fn url(&self, path: &str) -> String {
    self.address.url(path)
  }

  /// The road, answered until one whole call has been read and answered, a door that was opened and sent
  /// nothing being left for the next.
  fn answered_by(&self, by: &'static str) -> thread::JoinHandle<()> {
    let standing = self.standing.try_clone().expect("the road answers as often as it is called on");
    thread::spawn(move || {
      while let Ok((door, _)) = standing.accept() {
        if served(door, by) {
          return;
        }
      }
    })
  }

  /// Where this road stands.
  fn file(&self) -> &Path {
    &self.file
  }

  /// The port the road stands beside.
  fn port(&self) -> u16 {
    self.address.port
  }
}

/// One call as a door took it in.
struct Asked {
  method: String,
  path: String,
  host: String,
  bearer: String,
  body: String,
}

impl Asked {
  /// The door's answer: which door it was and the call it was sent, so the test reads the road off the
  /// answer alone.
  fn answered(&self, by: &str) -> String {
    json!({
      "by": by,
      "method": self.method,
      "path": self.path,
      "host": self.host,
      "bearer": self.bearer,
      "body": self.body,
    })
    .to_string()
  }
}

/// One call asked of `url` over the road: its status and its answer, so a call the caller refuses is read
/// as the refusal the caller reads and not as a failed test.
fn ask(url: &str, body: &str) -> (u16, Value) {
  let agent = bmo_cli::tool_use::road::agent(ureq::Agent::config_builder().http_status_as_error(false));
  let mut response = agent
    .post(url)
    .header("Authorization", "Bearer road-token")
    .send(body)
    .expect("a door answered the call");
  let status = response.status().as_u16();
  let said: Value = response.body_mut().read_json().expect("the door answered JSON");
  (status, said)
}

/// The same call read as a success, for the doors that are stood to answer one.
fn answered(url: &str, body: &str) -> Value {
  let (status, said) = ask(url, body);
  assert_eq!(status, 200, "the door refused the call: {said}");
  said
}

/// One call answered on `door`: whether a whole call was read and answered, or the door was opened and
/// left without one. The answer is sent with `connection: close`, so the road ends with it and no half read
/// is ever left on it for the next call.
fn served(mut door: impl Read + Write, by: &str) -> bool {
  let Some(asked) = asked(&mut door) else {
    return false;
  };
  let body = asked.answered(by);
  let answer = format!(
    "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
    body.len()
  );
  door.write_all(answer.as_bytes()).is_ok() && door.flush().is_ok()
}

// The whole of one call: the line and the headers up to the blank line that ends them, then the body those
// headers count out. The door waits for each byte, so a call is neither slept for nor answered half read.
fn asked(door: &mut impl Read) -> Option<Asked> {
  let head = read_head(door)?;
  let mut body = String::new();
  let mut byte = [0u8; 1];
  for _ in 0..head.wanted {
    match door.read(&mut byte) {
      Ok(1) => body.push(byte[0] as char),
      Ok(_) => return None,
      Err(why) if why.kind() == io::ErrorKind::Interrupted => continue,
      Err(_) => return None,
    }
  }
  Some(Asked {
    method: head.method,
    path: head.path,
    host: head.host,
    bearer: head.bearer,
    body,
  })
}

// The line and the headers of a call, read up to the blank line that ends them.
fn read_head(door: &mut impl Read) -> Option<Head> {
  let mut text = String::new();
  let mut byte = [0u8; 1];
  while !text.ends_with("\r\n\r\n") {
    match door.read(&mut byte) {
      Ok(1) => text.push(byte[0] as char),
      Ok(_) => return None,
      Err(why) if why.kind() == io::ErrorKind::Interrupted => continue,
      Err(_) => return None,
    }
  }
  Some(parse(&text))
}

// One call's line and headers, with the length of the body they count out.
struct Head {
  method: String,
  path: String,
  host: String,
  bearer: String,
  wanted: usize,
}

fn parse(head: &str) -> Head {
  let mut lines = head.lines();
  let line: Vec<&str> = lines.next().unwrap_or_default().split_whitespace().collect();
  let mut asked = Head {
    method: line.first().copied().unwrap_or_default().to_owned(),
    path: line.get(1).copied().unwrap_or_default().to_owned(),
    host: String::new(),
    bearer: String::new(),
    wanted: 0,
  };
  for field in lines {
    let (name, value) = field.split_once(':').unwrap_or(("", ""));
    let value = value.trim().to_owned();
    match name.trim().to_ascii_lowercase().as_str() {
      "host" => asked.host = value,
      "authorization" => asked.bearer = value,
      "content-length" => asked.wanted = value.parse().unwrap_or_default(),
      _ => {}
    }
  }
  asked
}

// The address of this machine a test holds a port on.
fn own_address(port: u16) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], port))
}

#[test]
fn a_call_to_a_port_of_this_machine_with_a_road_beside_it_is_answered_on_that_road() {
  let roads = Roads::found();
  let road = roads.road();
  let url = road.url("mcp/toolbook");
  let doors = road.answered_by("road");

  assert_eq!(roads.taken(&url), Some(road.file().to_path_buf()), "the road is taken where it stands");
  let said = answered(&url, r#"{"ask":"round"}"#);

  assert_eq!(said["by"], json!("road"), "a call to a port with a road beside it takes the road");
  assert_eq!(said["path"], json!("/mcp/toolbook"), "the path travelled as it stood");
  assert_eq!(
    said["host"],
    json!(format!("127.0.0.1:{}", road.port())),
    "the host and port travelled as they stood"
  );
  assert_eq!(said["bearer"], json!("Bearer road-token"), "the credential travelled as it stood");
  assert_eq!(said["body"], json!(r#"{"ask":"round"}"#), "the body travelled whole");
  let _ = doors;
}

#[test]
fn a_call_to_a_port_of_this_machine_with_no_road_beside_it_is_answered_on_its_address() {
  let roads = Roads::found();
  let address = roads.address();
  let url = address.url("instructions");
  assert_eq!(roads.taken(&url), None, "no road stands beside a port that has none");
  let doors = address.answered_by("address");

  let said = answered(&url, "{}");

  assert_eq!(said["by"], json!("address"), "with no road the address carries the call");
  assert_eq!(said["path"], json!("/instructions"));
  assert_eq!(said["host"], json!(format!("127.0.0.1:{}", address.port())));
  let _ = doors;
}

#[test]
fn a_body_left_where_a_road_stands_takes_no_call_and_the_address_carries_it() {
  let roads = Roads::found();
  let address = roads.address();
  let url = address.url("use");
  // A plain body stands where no road was ever left: it is entered by nobody, so the road is not taken for
  // it and the call is carried to the address, where the unit that owns the port answers.
  std::fs::write(roads.file(address.port()), "no road stands here\n")
    .expect("a body stands where the road would");
  assert_eq!(roads.taken(&url), None, "a body at the road's name is no road");
  let doors = address.answered_by("address");

  let said = answered(&url, "{}");

  assert_eq!(said["by"], json!("address"), "the call was carried to the address, not the body");
  assert_eq!(said["path"], json!("/use"), "the answer came from the door the call was sent to");
  let _ = doors;
}

#[test]
fn a_call_to_a_port_that_answers_nobody_is_refused_on_the_address_and_never_on_a_road() {
  let roads = Roads::found();
  // A port of this machine that answers nothing at all, which is what a machine running no such unit looks
  // like from here. The road is not taken for it, and the call is refused as it was before the road.
  let port = roads.free();
  assert_eq!(roads.taken(&format!("http://127.0.0.1:{port}/health")), None, "no road stands here");

  let agent = bmo_cli::tool_use::road::agent(ureq::Agent::config_builder().http_status_as_error(false));
  assert!(
    agent.get(&format!("http://127.0.0.1:{port}/health")).call().is_err(),
    "an address no unit stands on answers nothing, road or no road"
  );
}
