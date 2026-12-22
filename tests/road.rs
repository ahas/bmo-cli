//! The road to the tool host: the socket beside its port where one answers, else the port.

use std::os::unix::net::UnixListener;
use std::process::Output;

use crate::support;

use support::stand_ins::{self, SESSION_TOKEN};
use support::{Bench, errors};

// A tool called with the host on `port` and the sockets in the bench's own folder.
fn called(bench: &Bench, port: u16) -> Output {
  let mut command = bench.bmo_command(&["use", "web/shape"]);

  command
    .env("BMO_DATA_DIR", bench.path().join("data"))
    .env("BMO_SOCKET_DIR", bench.path())
    .env("BMO_MCP_TOKEN", SESSION_TOKEN)
    .env("BMO_MCP_HOST_PORT", port.to_string());

  support::run(command, None)
}

#[test]
fn a_socket_beside_the_hosts_port_takes_the_calls_and_the_port_none() {
  let bench = Bench::new();
  let address = stand_ins::tool_host();
  let socket = stand_ins::tool_host_beside(bench.path(), address.port);

  let output = called(&bench, address.port);

  assert!(output.status.success(), "{}", errors(&output));
  assert_eq!(socket.sent().len(), 2);
  assert!(address.sent().is_empty());
}

#[test]
fn a_socket_file_that_answers_nobody_leaves_the_calls_to_the_port() {
  let bench = Bench::new();
  let address = stand_ins::tool_host();

  drop(UnixListener::bind(bench.path().join(format!("{}.sock", address.port))).unwrap());

  let output = called(&bench, address.port);

  assert!(output.status.success(), "{}", errors(&output));
  assert_eq!(address.sent().len(), 2);
}
