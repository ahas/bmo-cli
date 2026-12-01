//! The road the tool verb's calls travel: the one bmo-app-sdk's `docs/transport.md` states, which every
//! unit client of this machine follows. This repository holds no dependency on the transport crate: its
//! client tree re-resolves this repository's shared-version lock, and the calling here is ureq, so the
//! contract's folder, port name, permission and `BMO_TRANSPORT=tcp` opt-out are read in this module. A
//! call to a port of this machine goes down the socket standing beside that port; every other call goes
//! down its address, as it did before, and the URL the call carries is the same either way.
//!
//! The verb's three unit calls are made with ureq, which has no option for a Unix socket, so the road is
//! set through the one extension ureq offers for it: `Agent::with_parts` takes a connector, and this
//! module's connector opens a `UnixStream` beside the port of an address of this machine and hands ureq a
//! plain HTTP/1.1 transport over it. Every other address goes the way ureq's own connector takes it, to the
//! address its standard name resolver answers.
//!
//! The base answers which road one of its own clients takes, and answers nothing of a name that is no
//! address of this machine: the settings it reads are read here for that reason, and a road is named by the
//! port beside which it stands, which is what both ends of a call already hold.
//!
//! Both doors are set as ureq's own TCP transport sets its socket, and ureq's budgets are what end a call:
//! a call that carries no budget of its own is waited on whole, and a call that carries one is waited on
//! for at most the year, so no live unit is ever cut short by the door. A road that stands with nobody
//! behind it carries nothing: the call is carried to the address, where the unit's replacement answers.

use std::fmt::{self, Debug};
use std::io::{self, Read, Write};
use std::net::{IpAddr, TcpStream};
use std::os::fd::AsRawFd;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::Duration;

use libc::{MSG_DONTWAIT, MSG_PEEK, recv};
use ureq::unversioned::resolver::DefaultResolver;
use ureq::unversioned::transport::{
  Buffers, ConnectionDetails, Connector, LazyBuffers, NextTimeout, Transport,
};
use ureq::{Agent, Error};

/// How long a door waits for one read or one write before ureq is asked again: a year, so only a budget the
/// caller gave the call ever ends it.
const FOREVER: Duration = Duration::from_secs(31_536_000);

/// Where this machine's roads stand, as `docs/transport.md` states it: the folder the deployment names,
/// else the machine's runtime folder under `bmo/`, else `/tmp/bmo`; none where the deployment pins the
/// process to TCP.
fn folder() -> Option<PathBuf> {
  if setting("BMO_TRANSPORT").is_some_and(|road| road.eq_ignore_ascii_case("tcp")) {
    return None;
  }
  if let Some(named) = setting("BMO_SOCKET_DIR") {
    let named = PathBuf::from(named);
    return named.is_absolute().then_some(named);
  }
  match setting("XDG_RUNTIME_DIR") {
    Some(runtime) => Some(Path::new(&runtime).join("bmo")),
    None => Some(PathBuf::from("/tmp/bmo")),
  }
}

// One of the machine's settings, where it stands and is not blank.
fn setting(name: &str) -> Option<String> {
  std::env::var(name)
    .ok()
    .map(|value| value.trim().to_owned())
    .filter(|value| !value.is_empty())
}

/// The road beside a call, named for the folder it stands in and the port it stands beside.
#[must_use]
pub fn beside(folder: &Path, port: u16) -> PathBuf {
  folder.join(format!("{port}.sock"))
}

/// Where this machine's roads stand: the folder a road is named in. A caller that reaches a road by hand
/// asks for the road of an address here, so that the folder it looks in is the folder the road reads.
#[must_use]
pub fn roads() -> Option<PathBuf> {
  folder()
}

/// The road a call to `url` travels: the socket standing beside the port of an address of this machine and
/// answering now, or none where the address is none of this machine's, where no road folder is reachable,
/// or where the road that stands there answers nobody.
#[must_use]
pub fn taken(url: &str) -> Option<PathBuf> {
  let road = beside(&roads()?, port(&url.parse::<ureq::http::Uri>().ok()?)?);
  UnixStream::connect(&road).is_ok().then_some(road)
}

/// The port of an address of this machine, whose road may stand beside it: a loopback address only, since a
/// socket stands on one machine and nowhere else. A name of this machine is none of its addresses: no road
/// is named by anything but the port beside which it stands, so a call made to a name travels the address
/// the name answers.
fn port(uri: &ureq::http::Uri) -> Option<u16> {
  let authority = uri.authority()?;
  if !authority.host().parse::<IpAddr>().is_ok_and(|address| address.is_loopback()) {
    return None;
  }
  let over_tls = uri.scheme_str().is_some_and(|scheme| scheme.eq_ignore_ascii_case("https"));
  authority.port_u16().or(if over_tls { Some(443) } else { Some(80) })
}

/// The agent of the road, on ureq's own parts: this module's connector, and the name resolver ureq uses by
/// default for every address that is not this machine's own.
pub fn agent(builder: ureq::config::ConfigBuilder<ureq::typestate::AgentScope>) -> Agent {
  Agent::with_parts(builder.build(), Road, DefaultResolver::default())
}

/// The connector of the road: this machine's socket where one stands beside the port, the address where
/// none does.
#[derive(Debug)]
struct Road;

impl Connector for Road {
  type Out = Box<dyn Transport>;

  fn connect(&self, details: &ConnectionDetails, chained: Option<()>) -> Result<Option<Self::Out>, Error> {
    // Nothing stands ahead of this connector, so nothing is chained into it.
    debug_assert!(chained.is_none(), "the road connector is never chained behind another");
    match road(details) {
      Some(transport) => Ok(Some(transport)),
      None => address(details).map(Some),
    }
  }
}

// This machine's own road for a connection, opened for the call. Where no socket stands beside the port,
// or the one that stands answers nobody, the call is carried to the address instead.
fn road(details: &ConnectionDetails) -> Option<Box<dyn Transport>> {
  let standing = beside(&roads()?, port(details.uri)?);
  match Socket::open(&standing, details) {
    Ok(transport) => Some(Box::new(transport) as Box<dyn Transport>),
    Err(_) => address(details).ok(),
  }
}

// The address the resolver answered, tried in turn the way ureq's own connector tries them.
fn address(details: &ConnectionDetails) -> Result<Box<dyn Transport>, Error> {
  let mut refused = io::ErrorKind::ConnectionRefused;
  for one in details.addrs.iter() {
    match TcpStream::connect_timeout(one, until(details)) {
      Ok(stream) => return Ok(Box::new(Address::new(stream, details))),
      Err(later) => refused = later.kind(),
    }
  }
  Err(io::Error::new(refused, "no address answered the name").into())
}

// How long one address may be reached for: the caller's own connect budget, else none.
fn until(details: &ConnectionDetails) -> Duration {
  details.config.timeouts().connect.unwrap_or(FOREVER)
}

/// A call carried over the socket standing beside the port of its address.
struct Socket {
  stream: UnixStream,
  buffers: LazyBuffers,
  read: Option<Duration>,
  write: Option<Duration>,
}

impl Socket {
  /// The socket, reached within the caller's connect budget and set to wait as the call is bounded.
  fn open(road: &Path, details: &ConnectionDetails) -> Result<Self, Error> {
    let timeouts = details.config.timeouts();
    let stream = match timeouts.connect {
      Some(span) => reached(road, span)?,
      None => UnixStream::connect(road)?,
    };
    let _ = wait_both(&stream, details.config);
    Ok(Self {
      stream,
      buffers: buffers(details),
      read: None,
      write: None,
    })
  }
}

// The socket, reached within `span`: asked of a thread of its own, which is left to finish a connect that
// outlived the wait, so a road that never answers costs the caller its budget and no more.
fn reached(road: &Path, span: Duration) -> io::Result<UnixStream> {
  let (told, answer) = std::sync::mpsc::channel();
  let road = road.to_path_buf();
  std::thread::spawn(move || {
    let _ = told.send(UnixStream::connect(&road));
  });
  match answer.recv_timeout(span) {
    Ok(opened) => opened,
    Err(_) => Err(io::Error::new(io::ErrorKind::TimedOut, "the road did not answer")),
  }
}

/// A call carried to the address a name answered, HTTP/1.1 over the loopback or the wire, as before.
struct Address {
  stream: TcpStream,
  buffers: LazyBuffers,
  read: Option<Duration>,
  write: Option<Duration>,
}

impl Address {
  fn new(stream: TcpStream, details: &ConnectionDetails) -> Self {
    let _ = stream.set_nodelay(true);
    let _ = wait_both(&stream, details.config);
    Self {
      stream,
      buffers: buffers(details),
      read: None,
      write: None,
    }
  }
}

/// A socket, told how long its next read and its next write may wait for.
trait Wait {
  fn read_wait(&self, span: Option<Duration>) -> io::Result<()>;
  fn write_wait(&self, span: Option<Duration>) -> io::Result<()>;
}

impl Wait for UnixStream {
  fn read_wait(&self, span: Option<Duration>) -> io::Result<()> {
    self.set_read_timeout(span)
  }

  fn write_wait(&self, span: Option<Duration>) -> io::Result<()> {
    self.set_write_timeout(span)
  }
}

impl Wait for TcpStream {
  fn read_wait(&self, span: Option<Duration>) -> io::Result<()> {
    self.set_read_timeout(span)
  }

  fn write_wait(&self, span: Option<Duration>) -> io::Result<()> {
    self.set_write_timeout(span)
  }
}

// The door set for the whole call at once: a call with no budget of its own is waited on with no limit at
// all, and one that carries a budget is waited on for at most the year between ureq's own budgets, which
// ureq puts on the door again for every read and every write.
fn wait_both(stream: &impl Wait, config: &ureq::config::Config) -> io::Result<()> {
  let bounded = config.timeouts().global.or(config.timeouts().per_call).is_some();
  let span = || if bounded { Some(FOREVER) } else { None };
  stream.read_wait(span())?;
  stream.write_wait(span())
}

// The budget ureq gives this read: none where the call carries none, and where it does, what is left of it.
fn allowed(timeout: NextTimeout) -> Option<Duration> {
  (!timeout.after.is_not_happening()).then(|| *timeout.after)
}

// One read or write's wait, put on the door only when it differs from what the last one left.
fn waited<S: Wait>(
  span: Option<Duration>,
  stood: &mut Option<Duration>,
  stream: &S,
  write: bool,
) -> Result<(), Error> {
  if span == *stood {
    return Ok(());
  }
  if write {
    stream.write_wait(span)?;
  } else {
    stream.read_wait(span)?;
  }
  *stood = span;
  Ok(())
}

// The buffers a door of this connection is handed, as ureq sizes them.
fn buffers(details: &ConnectionDetails) -> LazyBuffers {
  LazyBuffers::new(details.config.input_buffer_size(), details.config.output_buffer_size())
}

// The road ended by the other side: an answer that stops before it is whole.
fn ended() -> Error {
  io::Error::new(io::ErrorKind::UnexpectedEof, "the road ended").into()
}

// Whether the wait ran out: a door asked rather than waited on says so by refusing to wait.
fn waited_out(why: &io::Error) -> bool {
  matches!(why.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut)
}

// Whether the read was cut by a signal, which ureq retries rather than reporting.
fn interrupted(why: &io::Error) -> bool {
  why.kind() == io::ErrorKind::Interrupted
}

// Whether the road still holds its other end: the next byte is looked at without being taken and without
// waiting, so a road the other end left is closed and a road that has nothing yet is kept for the next read.
fn still_there(stream: &impl AsRawFd) -> bool {
  let mut byte = [0u8; 1];
  match unsafe { recv(stream.as_raw_fd(), byte.as_mut_ptr().cast(), 1, MSG_PEEK | MSG_DONTWAIT) } {
    n if n > 0 => true,
    // Nothing waits on the road, which is what an open one says before it has been answered.
    -1 => io::Error::last_os_error().kind() == io::ErrorKind::WouldBlock,
    // The other end is gone.
    _ => false,
  }
}

impl Transport for Socket {
  fn buffers(&mut self) -> &mut dyn Buffers {
    &mut self.buffers
  }

  fn transmit_output(&mut self, amount: usize, timeout: NextTimeout) -> Result<(), Error> {
    let budget = allowed(timeout.for_write());
    let left = timeout.for_write();
    waited(budget, &mut self.write, &self.stream, true)?;
    match self.stream.write_all(&self.buffers.output()[..amount]) {
      Ok(()) => Ok(()),
      Err(why) if waited_out(&why) => Err(Error::Timeout(left.reason)),
      Err(why) => Err(why.into()),
    }
  }

  fn await_input(&mut self, timeout: NextTimeout) -> Result<bool, Error> {
    let budget = allowed(timeout.for_read());
    let left = timeout.for_read();
    waited(budget, &mut self.read, &self.stream, false)?;
    match self.stream.read(self.buffers.input_append_buf()) {
      Ok(0) => Err(ended()),
      Ok(amount) => {
        self.buffers.input_appended(amount);
        Ok(amount > 0)
      }
      Err(why) if interrupted(&why) => Ok(false),
      Err(why) if waited_out(&why) => Err(Error::Timeout(left.reason)),
      Err(why) => Err(why.into()),
    }
  }

  fn is_open(&mut self) -> bool {
    still_there(&self.stream)
  }
}

impl Debug for Socket {
  fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
    formatter.write_str("the machine's socket")
  }
}

impl Transport for Address {
  fn buffers(&mut self) -> &mut dyn Buffers {
    &mut self.buffers
  }

  fn transmit_output(&mut self, amount: usize, timeout: NextTimeout) -> Result<(), Error> {
    let budget = allowed(timeout.for_write());
    let left = timeout.for_write();
    waited(budget, &mut self.write, &self.stream, true)?;
    match self.stream.write_all(&self.buffers.output()[..amount]) {
      Ok(()) => Ok(()),
      Err(why) if waited_out(&why) => Err(Error::Timeout(left.reason)),
      Err(why) => Err(why.into()),
    }
  }

  fn await_input(&mut self, timeout: NextTimeout) -> Result<bool, Error> {
    let budget = allowed(timeout.for_read());
    let left = timeout.for_read();
    waited(budget, &mut self.read, &self.stream, false)?;
    match self.stream.read(self.buffers.input_append_buf()) {
      Ok(0) => Err(ended()),
      Ok(amount) => {
        self.buffers.input_appended(amount);
        Ok(amount > 0)
      }
      Err(why) if interrupted(&why) => Ok(false),
      Err(why) if waited_out(&why) => Err(Error::Timeout(left.reason)),
      Err(why) => Err(why.into()),
    }
  }

  fn is_open(&mut self) -> bool {
    still_there(&self.stream)
  }
}

impl Debug for Address {
  fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
    formatter.write_str("the address of a name")
  }
}
