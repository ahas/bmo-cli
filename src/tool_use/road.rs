//! The road to the tool host, as bmo-app-sdk's `docs/transport.md` states it for every unit client of this
//! machine: the Unix socket standing beside the host's port where one answers, else the port itself. This
//! repository holds no dependency on the transport crate: its client tree re-resolves this repository's
//! shared-version lock.

use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};

use ureq::unversioned::resolver::DefaultResolver;
use ureq::unversioned::transport::{
  Buffers, ConnectionDetails, Connector, LazyBuffers, NextTimeout, TcpConnector, Transport,
};
use ureq::{Agent, Error};

use super::ground;

/// The agent asking the tool host on `port`; a refusal of the host's is an answer read, not an error.
pub fn agent(port: &str) -> Agent {
  let config = Agent::config_builder().http_status_as_error(false).build();
  let road = Road(folder().map(|folder| folder.join(format!("{port}.sock"))));

  Agent::with_parts(config, road.chain(TcpConnector::default()), DefaultResolver::default())
}

// The folder the sockets stand in; none where the deployment pins the process to TCP.
fn folder() -> Option<PathBuf> {
  if ground::variable("BMO_TRANSPORT").is_some_and(|road| road.eq_ignore_ascii_case("tcp")) {
    return None;
  }

  if let Some(named) = ground::variable("BMO_SOCKET_DIR") {
    let named = PathBuf::from(named);

    return named.is_absolute().then_some(named);
  }

  Some(
    ground::variable("XDG_RUNTIME_DIR")
      .map_or_else(|| PathBuf::from("/tmp/bmo"), |runtime| Path::new(&runtime).join("bmo")),
  )
}

// Opens the socket; where it does not stand or answers nobody, the connector chained after takes the port.
#[derive(Debug)]
struct Road(Option<PathBuf>);

impl Connector for Road {
  type Out = Socket;

  fn connect(&self, details: &ConnectionDetails, _: Option<()>) -> Result<Option<Socket>, Error> {
    Ok(self.0.as_ref().and_then(|road| UnixStream::connect(road).ok()).map(|stream| Socket {
      stream,
      buffers: LazyBuffers::new(details.config.input_buffer_size(), details.config.output_buffer_size()),
    }))
  }
}

// A call carried over the socket. No call carries a time budget, so none is set on it.
#[derive(Debug)]
struct Socket {
  stream: UnixStream,
  buffers: LazyBuffers,
}

impl Transport for Socket {
  fn buffers(&mut self) -> &mut dyn Buffers {
    &mut self.buffers
  }

  fn transmit_output(&mut self, amount: usize, _: NextTimeout) -> Result<(), Error> {
    Ok(self.stream.write_all(&self.buffers.output()[..amount])?)
  }

  fn await_input(&mut self, _: NextTimeout) -> Result<bool, Error> {
    let amount = self.stream.read(self.buffers.input_append_buf())?;

    self.buffers.input_appended(amount);

    Ok(amount > 0)
  }

  // Never kept for another call: each opens the socket anew.
  fn is_open(&mut self) -> bool {
    false
  }
}
