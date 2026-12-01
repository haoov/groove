# Config

Set Groove up and keep its preferences. Surface: settings, as
[../design.md](../design.md#settings) draws it.

**Every change saves to the file on the spot.** No save button, no restart; every reader
sees it at once. The user's file is `~/.config/groove/config.json`. Groove's own state is
`~/.local/share/groove/app.db`, and the window's boundaries are
`~/.local/share/groove/panes.json`.

**A token stays out of every view and log.**

## Setup

**The environment check runs each time Settings opens**: git, claude, curl, glab, gh,
kubectl and jq, each with its version, and the sign-in for claude, glab and gh. It also
runs the program each language server of the config starts, which Language servers shows.

**A language server is switched on and off in Settings.** The switch writes the server's
`off` into `language_servers`, the defaults first written out when the file names none,
and every running server stops for the open files to start theirs again.
`a_server_switched_off_is_written_with_the_others_as_they_were` holds the write. The claude login runs in
a terminal inside Setup and the check runs again when it exits.

**The agent needs no MCP setup.** Each launch passes Groove's tool server through
`--mcp-config`.

## Providers

**Turning a source on only proves Groove can reach it**: Notion's token must read the
database, GitHub's host must answer the `gh` token. Notion needs a token, a database id
and the user's id, since Groove lists only the user's tasks. Its assignee and sprint are
required: until both are named, it lists and files nothing.

**The mapping is its own step.** A source starts with every name a gap. Groove reads what
the source holds once while Providers shows it, and offers only properties of the right
type: a date for start and due, a number for estimate and logged, people for the
assignee, a relation for the sprint. Under the status, ready, in progress and done each
take one of the source's values; under the priority, high, medium and low.

**The last source stays on.** Turning a source off asks once more, removes its block and
reads the tasks again.

## Clusters

**A cluster is added to Groove before a session can use it.** Groove keeps the kubeconfig
context's name; the credentials stay in the kubeconfig, exec plugins included. A context
Groove does not know cannot be attached.

**Each context has a configuration of its own**: a hue and read-only. A new context takes
the first hue no other context holds. Read-only refuses every write to the context, the
user's and the agent's, before any request leaves. Enforced by
`a_read_only_context_refuses_the_patch_before_any_request`.
Namespaces belong to the session that attaches the context, not to the context.

**A context may name its metrics service.** Settings finds the Prometheus and Thanos query
services by their labels, Thanos first, and checks that the user may `get` their
`services/proxy`. A refusal is said, never fixed from Groove. Enforced by
`the_query_services_are_found_by_their_labels_thanos_first` and
`an_access_review_says_whether_the_proxy_may_be_read`.

**The kubeconfig is read again each time Settings opens**, and every added context is
checked. A refused sign-in is said, never fixed from Groove: the user signs in from a
terminal.

## Agent

The auto-approve default, which a new session takes; the shared repo; the skills with
their switches; the routines, as [../shared.md](../shared.md) describes them.

## Appearance

**The theme repaints everything at once**, the running agent and shell terminals
included.

**The UI font is Inter.** The mono font is IBM Plex Mono, JetBrains Mono or Lilex,
all vendored, and draws code, the diff, the agent and the shells. Mono draws no
ligatures. An empty or unknown family is IBM Plex Mono. A change redraws at once.

**Three sizes**, stepped by one point: the interface, the editor (code and diff), and the
terminals (agent and shells). An unset terminal size is the editor's.

## Preferences

| Setting | Read by |
|---|---|
| attention thresholds — review waiting, due soon, approved unmerged, in days | the task capability's attention fold |
| poll interval, no shorter than ten seconds | the forge poll |
| stale threshold: an MR read longer ago reads as old, as a failed read does | the forge poll |

## Keymap

**One table in `ui` holds every action** with its group, its ring and its default chords.
The palette and Settings read their labels from it. The config's `keymap` block holds
only what the user rebound.

**Three rings, heard in this order:**

| Ring | Modifier | Heard |
|---|---|---|
| app | `alt`, `alt+shift` | from any pane; in a terminal only these chords are taken, every other alt key passes through |
| code | `ctrl`, `ctrl+shift` | by the focused pane: the editor, the diff, find |
| terminal | `ctrl+shift+c`, `ctrl+shift+v` | in the agent and the shells, which take every other key |

**A chord matches the key without its modifier**, so it stays on its key whatever the
layout, AltGr or Option make of it.

**The chords are the same on macOS.** `ctrl` and `alt`, which is Option; Cmd is never a
modifier of a chord.

**The defaults keep clear of Claude Code's and readline's alt keys**: p, o, t, v, up and
down; b, f, d, the digits and the arrows.

**A chord is rebound by pressing it.** It needs ctrl or alt, and it comes off whatever
action held it.
