# The fixed API: how `bmo` finds a unit's command and hands it on

**Fixed at the release the commit is tagged with.**

`bmo` holds no API and runs no service. It reads the words it is given, finds the unit command that carries
them, and hands them on; what it answers itself is the help, the version, a refusal and its one verb, `use`,
which reaches a hosted tool. This document is the whole of that contract: the command-finding rule, the
hand-over and the verb, and nothing else. `bmo` publishes no HTTP API, so it publishes no OpenAPI schema and no
generated client; its fixed API is the command line below.

## The unit command

- **A unit command is an executable file named `bmo-<name>`.** `bmo` looks for them first in the directory
  holding `bmo` itself, then in each directory of `PATH` in order. Where one name stands in several places, the
  first one found is the unit command of that name and the rest are not read.
- **Every such executable is taken for a unit command** and asked `nouns`, so a program that is not one, a
  service's own server binary among them, is not installed under a `bmo-` name in those directories.
- **How `nouns` is asked:** with standard input closed and standard error discarded, every unit command at
  once, each as the leader of a process group of its own, and each waited for until it has ended and its output
  has closed. A command that ends with any code but 0 or prints nothing declares no nouns.
- **The wait is bounded:** five seconds, or the whole number of milliseconds `BMO_NOUNS_WAIT_MS` names; a
  value there that is no whole number ends the call with exit 2, naming it. A
  command that has not ended and closed its output by then is killed with its whole process group, declares no
  nouns for this call and is asked again on the next; `bmo` names it on standard error (「What `bmo` answers
  itself」) and goes on with the nouns the others declared.
- **The answers are cached** in `bmo-cli/nouns.json` under the user's cache directory (`XDG_CACHE_HOME`, else
  `.cache` in the home directory), each keyed by the unit command's path, size and modification time. A unit
  command that changes is asked again; one that no longer stands is dropped. A unit command this call did not
  find, its directory being off this call's `PATH`, keeps its answer while its file stands unchanged. A unit
  command that did not answer within the bound keeps no answer. A cache that cannot be read or written is
  passed over, and every unit command is asked afresh.

## The nouns a unit declares

- **A noun is one line of the answer:** the noun's words with one space between them, then, after a tab, its
  marks separated by spaces. A mark `bmo` does not know is passed over.
- **The mark `home`** says the noun's commands run on the operations machine. Where a run is asked on a work
  node, `bmo` hands such a command to the home bridge (「The home bridge」).
- **The mark `former`** says the noun is a spelling its unit keeps running by while callers move to another:
  `bmo` dispatches it as any noun, and neither the help nor the list of nouns some words begin names it.
- **The word `nouns` is the protocol's own** and is never dispatched.
- **The word `use` is `bmo`'s own** (「The tool verb」): a unit declaring it as a noun, or a unit command
  `bmo-use`, is never reached by it.
- **Every unit's command list is its own.** A unit's document names the nouns its command carries; `bmo` keeps
  no list of them, and a noun a unit does not declare is not served.

## Resolving a command

The words `bmo` is given are read in this order, and the first rule that matches decides.

1. **`bmo`'s own verb.** Where the first word is `use`, `bmo` answers the command itself (「The tool verb」).
2. **A declared noun.** The leading words are compared with every noun every unit command declares, and the
   longest noun matching them wins. `bmo` runs that unit command with all the words, the noun included:
   `bmo job add` runs `bmo-job job add`, while `bmo job done` runs `bmo-agency job done`, whose `job done` is longer
   than `job`. Where two unit commands declare the longest matching noun, `bmo` refuses, naming the noun and both
   commands, and ends with 2.
3. **The git rule.** Where the first word is `<name>` and a unit command `bmo-<name>` stands, `bmo` runs it
   with the words after the first: `bmo note list` runs `bmo-note list`. The unit's own answer stands, its
   refusal of words it does not carry included.
4. **Nothing matched.** Where the leading words begin one or more declared nouns without being one, `bmo`
   names the longest run of them that does and lists every noun it begins, each with the unit command declaring
   it: `bmo deploy`, `bmo deploy --help` and `bmo deploy foo` all list the nouns beginning with `deploy`. Where
   no noun begins with the first word, the words are not served. Either way `bmo` ends with 2 (「What `bmo`
   answers itself」).

- **What is handed on unchanged:** the words, in their order; the environment; standard input, output and
  error; and the unit's exit code, which is `bmo`'s.
- **`--via <road>`**, the road a caller was told its turn is read on, may stand before the first word, as
  `--via <road>` or `--via=<road>`. `bmo` takes it out to read the words, and hands it on just after the noun's
  words: `bmo --via r room say --text t` runs a unit's `room say --via r --text t`. Under the git rule it is
  handed on first, before the remaining words. A `--via` after the first word is a word like any other and
  passes unchanged.
- **A word starting with `-` before the first word** other than `--via`, `--help`, `-h` and `--version` is
  refused with 2 (「What `bmo` answers itself」).

## What `bmo` answers itself

| Asked | Answer | Exit |
|---|---|---|
| `bmo --version` | `bmo <version>` on standard output | 0 |
| `bmo help`, `bmo --help`, `bmo -h` | the help, on standard output | 0 |
| `bmo help <words>` | `<words> --help`, resolved and handed on as any command is | the unit's |
| `bmo` with no words | the help, on standard error | 2 |
| words beginning declared nouns without being one | ``bmo: `<begun>` is not a command of its own; the nouns beginning with it are:`` then each such noun on a line of its own, with the unit command declaring it, on standard error | 2 |
| words nothing serves | ``bmo: `<words>` is not served yet: no installed unit carries it`` on standard error | 2 |
| a noun two unit commands declare | ``bmo: `<noun>` is declared by both `bmo-<one>` and `bmo-<other>` `` on standard error | 2 |
| a unit command that cannot be started | ``bmo: `bmo-<unit>` could not be started: <reason>`` on standard error | 1 |
| a unit command that did not answer `nouns` within the bound | ``bmo: `bmo-<unit>` did not answer `nouns` within <bound> ms; its nouns are left out of this call`` on standard error, and the call goes on | the call's |
| an option before the first word that `bmo` does not read | ``bmo: `<option>` is not an option of bmo; options of a command follow its words`` on standard error | 2 |
| `bmo use …` | the tool verb's own answer (「The tool verb」) | the verb's |

- **The help** lists the global options and the tool verb, then every noun found but a `former` one, each with
  the unit command declaring it, then every unit command the git rule reaches.
- **The words of a not-served answer** are the words as given, the leading options taken out.
- **The begun words** are the longest run of leading words that the start of a declared noun other than a
  `former` one spells; the nouns beginning with them, a `former` one left out, are listed in order, each
  indented, the unit commands aligned in a column after them, as the help lists nouns.

## The home bridge

Some commands read or write what only the operations machine holds. Run on a work node, such a command is
handed whole to the operations machine, and what comes back is the run's own.

- **When:** `BMO_HOME_BRIDGE` names the bridge's socket, a non-empty path, and the command resolves to a
  declared noun carrying the `home` mark. Any other command, or any command where no bridge is named, runs
  where it was asked.
- **Reaching the bridge:** the socket is connected to once. Where it stands nowhere or refuses the connection,
  the bridge is out of reach: `bmo` says on standard error that the operations machine is out of reach from the
  node `BMO_NODE` names, or that `BMO_NODE` is not set, and that the command was not run, and ends with 2. A
  command asked from a directory that cannot be read is not handed on: `bmo` says so and ends with 2.
- **The request:** one line of JSON: `script`, the binary as the bridge names it under the deploy tree,
  `bin/bmo`; `args`, every word `bmo` was given, its own options included, in their order; `env`, every
  variable of the run whose name starts with `BMO_` or `CLAUDE`; and `cwd`, the directory it was asked from.
- **Frames:** after the request both ways speak in frames: one byte naming the channel, the length of the body
  as four bytes, most significant first, then the body.
- **Standing input** goes to the bridge as frames on channel 1, read as it comes, and an empty frame on
  channel 0 says it ended. The socket stays open both ways.
- **The answer** comes as frames: channel 1 is written to standard output, channel 2 to standard error, and
  channel 3 ends the answer with the exit code as a signed four-byte number, most significant first, which
  `bmo` ends with; a code outside 0 to 255 ends it with 1. Frames on any other channel are passed over. A
  bridge that drops the connection before channel 3 is answered on standard error, and `bmo` ends with 2.

## The tool verb

`bmo use` reaches one hosted tool: it asks the tool host's toolbook what the tool is, calls it, and answers what
it said, either at once or, run by the tool host, by waking the asking agent once it is done. It also lists
the tools it reaches and describes one, so a caller finds a tool and reads how to fill its arguments through `use`
alone. The tool host's own documents state the toolbook and the tools face. `use` calls it across that published
contract and reads nothing else of the tool host's.

| Asked | What it does |
|---|---|
| `bmo use <tool> [--sync] [--arg <key>=<value>]… [--json <object>]` | calls the tool and waits for its answer |
| `bmo use <tool> --async [--memory <words>] [--room <room>] [--agent <name>] [--arg …]… [--json …]` | asks the tool host to run the call and answers its id |
| `bmo use --tools [--query <words>]` | the tools `use` reaches, one a line; with no session, every tool the host serves |
| `bmo use <tool> --describe` | the tool as the host describes it, as text to read; with `--raw`, as JSON; with or without a session |
| `bmo use --list` | every call kept, one a line |
| `bmo use --status <id>` | one call, as JSON |
| `bmo use --help` | the verb's usage |

### Reaching the tool host

- **`<tool>` is a full name,** `<namespace>/<name>`, as the toolbook's `list` names it.
- **The toolbook is asked over the tools face,** MCP over HTTP at `/mcp/toolbook` on the loopback address,
  every request one `tools/call` standing alone. The port is `BMO_MCP_HOST_PORT`, else the one the data root's
  `env/pocket.env` names, else 3290.
- **The token is the caller's own tool session's,** `BMO_MCP_TOKEN`, so the call is made under the caller's own
  record, its capabilities and grants.
- **Every variable `use` reads is read trimmed,** and one set blank counts as not set, so a blank `BMO_MCP_TOKEN`
  is no token.
- **A manual is read with no session.** Where no token is set, `--tools` and `--describe` ask the toolbook with no
  token at all, and the tool host answers them from the whole catalogue it serves: every tool of every namespace
  it holds, filtered by no record and no organisation's withheld apps, and no account's personal tool. So anyone
  on the machine reads a tool's manual from a plain shell. Each such answer is marked as read with no session
  (「Finding a tool」).
- **A call is made from an agent's session.** Where no token is set, a call of a tool, synchronous or `--async`, is
  refused before the host is asked: `use` says on standard error that a tool is called from an agent's session and
  that the shell holds none in `BMO_MCP_TOKEN`, names `bmo use <tool> --describe` as what it can read here and the
  agent's session as where the call is made, and ends with 2. `--list` and `--status` with no token say that the
  calls kept are read from an agent's session, and end with 2.
- **The data root** is `BMO_DATA_DIR`, else `.local/share/bmo/data` in the home directory `HOME` names. Where
  neither variable is set, `use` says on standard error that the data root is named by neither and ends with 2.
- **The tool is resolved first with `describe`,** read by its structured content alone: `reachedBy` names which of
  `call` and `act` reaches it and `input` is its input schema. A tool that only reads is called with `call`, one
  that acts with `act`.

### Finding a tool

- **`--tools` asks the toolbook's `list`,** with `query` where `--query` names words, and writes each item of its
  structured content one a line: the tool's full name, `call` or `act`, and the first sentence of its description,
  separated by two spaces. These are the tools the caller's session reaches through the toolbook rather than by
  their own names, as the tool host states it; a tool the session is shown by its own name is called through `use`
  as well, by its full name. Where none is listed, `use` says so on standard error and ends with 0. A refusal of
  the list is said as a call's is (「The answer」), the tool named `list`.
- **A list read with no session,** which the host marks so, is every tool the host serves, and `use` says on
  standard error that it was read with no session from the whole catalogue and that a tool is called from an
  agent's session; the lines on standard output are as above.
- **`<tool> --describe` asks the toolbook's `describe`** and writes it as text to read: the tool's name and which
  of `call` and `act` reaches it, its description, its manual as written, each argument on a line of its own (its
  type, whether it is required, its description, its values and its default), the shape of its answer where it
  names one, and how a call of it is written, with the line that an answer marked `isError` is a refusal. With
  `--raw` it writes the structured content as one JSON object instead: the tool in the shape the tool host answers
  a tool in, whose `description`, `manual`, `input`, `output`, `hints` and `reachedBy` say the same. An unknown
  tool is refused as a call of it is.
- **A tool described with no session,** which the host marks so, ends its text with a line saying it was read with
  no session from the whole catalogue and that a call of it is made from an agent's session; with `--raw`, its
  object carries the host's `sessionless: true`.

### The arguments

- **`--arg <key>=<value>`,** given any number of times, sets one argument. Where the tool's input schema types
  the key as a string, the value is that string as written; otherwise it is read as JSON where it reads, a number,
  a boolean, an array or an object, and as a string where it does not.
- **`--json <object>`** gives the arguments as one JSON object; each `--arg` is laid over it. No argument given
  is the empty object.

### The answer

- **Synchronous, the default:** the tool's answer on standard output. Where the tool answers structured content,
  that object as JSON; where every piece it answers is text, each piece's text as it stands; otherwise its
  content pieces as one JSON array.
- **A refusal** is a line on standard error, ``bmo: `<tool>` was refused: <code>: <why>``, and `use` ends with 1:
  - the host's refusal of the request, by its error body's `code` and `error`;
  - a tool answer marked failed, the toolbook's refusal of an unknown tool or of a `call` of a tool that acts
    among them, by the code `refused` and the answer's text;
  - a host out of reach, by the code `unreachable`;
  - a `describe` or `list` answer without the structured content stated above, by the code `unread`.
- **Exit codes:** 0 where the tool, or the toolbook asked by `--tools` or `--describe`, answered, 1 where the call
  was refused, 2 where the words could not be read, where a call, a list or a status was asked with no token,
  or where a list or a status was not answered.

### Asynchronous: the tool host keeps the call

- **`--async` resolves the tool as a synchronous call does,** so an unknown tool is refused at once, then asks the
  tool host to keep and run the call: the host takes the request over its calls face (`POST /use` on the tools
  face, under the caller's own token, as the tool host's documents state it), keeps the record, runs the call
  under the caller's session and wakes the agent. The caller's shell writes nothing, so a shell under a file
  sandbox asks as any other does.
- **The answer on standard output** is the host's: one JSON object `{id, state, record}`, the call's id, its state
  and where the host keeps the record. The caller's turn goes on; the answer comes as a wake.
- **A call the host refuses** — an unknown tool, a body it does not read, a host out of reach — is said on
  standard error and `use` ends with 1.
- **`--memory <words>`** is what the caller wants handed back with the answer: what it was waiting for and what it
  meant to do next. It is carried in the request and in the wake.
- **Whom the wake is for:** the room `--room` names, else the run's `BMO_RUN_CHAT`; the agent `--agent` names,
  else its `BMO_RUN_AGENT`; the road `--via` before the first word names, else its `BMO_RUN_VIA`. The run is the
  one the `run.json` of the place `BMO_AGENT_PLACE` names records in `env`, and the process's own variables where
  no place is named; a line a person typed names none. A run's room `0` is no room. Each is null in the request
  where none is named.
### The wake

The tool host keeps the call and wakes the agent once it is done; its documents state how.

### Reading the records

- **`bmo use --list`** asks the host's `GET /use` and writes each call, oldest first, one a line: its id, its state
  and its tool, separated by two spaces.
- **`bmo use --status <id>`** asks the host's `GET /use/{id}` and writes the record the host answers as a JSON
  object. An id the host does not hold ends with 2.

### Waiting is the caller's, not the tool's

- **Whether a turn waits for a tool is chosen once, by `--sync` or `--async`,** never by an argument of the tool:
  every tool runs the same either way, and the flag decides only whether the asking call or a later wake takes
  the answer.
- **A reminder** is an asynchronous `use` of a tool that waits for a moment and answers with a note, the
  receiver's `bmo/wait`; **a watch** is one of the same tool with its `check`, answering once the condition
  holds; **a long call** is any tool run asynchronously, a draw that announces its result in a later turn
  among them. Each wakes the agent once, as 「The wake」 states, with the tool's answer and the `--memory` it was
  given; a repeating reminder is the next one set by the turn its wake opens.
- **A wait of any length** is the same call: the host runs it until the tool answers.

## Where `bmo` stands

- **Every deployment links `bmo` into `.local/bin` under the home directory,** before the flip, making the folder
  where it does not stand and replacing whatever stood under that name. The link names the deploy tree's own link,
  `.local/share/bmo-cli/deploy/bin/bmo`, which stands across releases, so it names whichever release is live and
  never dangles once an older one is pruned.
- **A program finds `bmo` by its bare name where its `PATH` holds that folder,** a session's harness among them.
  The deployment guarantees the link, not any program's `PATH`: a service that starts programs puts the folder on
  the `PATH` it hands them, as its own documents state.
- **A unit command another unit's deployment links beside `bmo`** is found there first (「The unit command」).

## What `bmo` does not hold

- **No per-unit command list.** Each unit's own document names the words its command carries; `bmo` serves a
  noun only where the unit declares it, and the git rule only where the unit command stands.
- **No call to a unit's service but the tool verb's.** `bmo` calls no unit's route but the tool host's tools
  face, for `use`, and reads no unit's code, tables or files; of the data root it reads only the env file the
  tool host publishes for its callers, and writes nothing there.
- **No settings of its own.** `bmo` keeps no settings file; a unit reads what its own settings name, and the tool
  verb reads the variables and env files 「The tool verb」 names.
- **No alias table.** An alias is served only where a unit declares it as a noun or the git rule reaches it.

## Versioning

- **The version is the set's,** read off the git tag when a build is made and handed to the build as
  `BMO_VERSION`, as bmo-chat's `docs/conventions.md` 「Versions」 states; `bmo --version` prints it. The Cargo
  manifest's version is a placeholder that never moves; a contract change moves no version, and a deployment
  is told apart by its commit.
