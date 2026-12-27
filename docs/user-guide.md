# User guide

[Install Yoctui](../README.md#install), then open your initialized Yocto build.
Opening a workspace does not start a build. The footer and F1 show current controls.
For recipe patches or general source development, open **Build → Workbench**;
see [development sessions](tools-and-workflows.md#development-workbench) and
[their shortcuts](keyboard-shortcuts.md#development-workbench).
Use `yoctui --help` for CLI options and [screenshots](screenshots.md) for the gallery.

## Build performance

Open **Build → Performance** in the navigator, or **F12 → Build → Build performance**.
Press **Tab** to focus the report. It shows daemon-host available RAM, filesystem
cache, swap rates, CPU/memory/I/O pressure, cache configuration and the top 16
sampled recipe/task process-tree memory peaks from the current or last build.

Press **b** to select Balanced for future confirmed image/recipe builds. Press
**1**, **2** or **3** to select the CPU/I/O/memory pressure threshold and use
**Left/Right** to adjust it. Press **d** to return to the existing BitBake settings.
The selection is saved in your Yoctui preferences; every build review shows it.
**c** opens Sstate cache and **s** opens signature comparisons. **Up/Down**, **PgUp/PgDn**
and **Home/End** scroll; **Esc** returns focus to the navigator.

Balanced requires an updated, connected daemon, Linux PSI and BitBake 2.2+.
The daemon passes a stable native BitBake postread file without editing local.conf.
It limits starting additional tasks when pressure rises; existing task, make and
parser limits remain unchanged. It is not a hard RAM cap and does not retune a
running build. Raw commands and CLI builds retain their own configuration.

The report shows the 10-second PSI average next to the configured limit in
equivalent percent. BitBake evaluates shorter intervals. The editable thresholds
use microseconds stalled per second, so 15000 corresponds to 1.5%.
Memory peaks can miss short-lived processes and count shared pages more than once.
Sampling continues during detached active builds. Reconnect
gets the daemon's retained in-memory observations. Daemon restart clears these
samples. Cache checks report configuration, not mirror reachability or compatibility.
See [performance measurement](performance.md#build-performance-workspace).

## Sstate cache performance

The existing **Tools → Maintenance → Sstate** view includes readiness and protected
cleanup tools. Press **p** there, **c** in Build Performance, or choose
**F12 → Build → Sstate cache** for the reuse report. It displays BitBake's reported
wanted/local/mirror/missed counts and current cache configuration. No summary means
reuse has not been reported; completed setscene tasks alone are not a hit rate.

Press **e** to configure a per-build profile. Blank fields preserve existing values:

```toml
sstate_directory = "/srv/yocto/sstate-cache"
downloads_directory = "/srv/yocto/downloads"
mirror_url = "https://cache.example.org/sstate-cache"
hash_server = "auto"
hash_upstream = ""
```

Paths refer to the daemon host. Use a mirror base URL or a template ending in
`/PATH`; Yoctui supplies BitBake's mirror mapping. Put authenticated HTTP credentials
in the daemon user's `~/.netrc` (mode 600), rather than in URLs or preferences.
A remote hash endpoint must correspond to the shared cache; `hash_upstream` is
optional and requires `hash_server = "auto"`. This profile selects `OEEquivHash`
when a hash server is specified. See the official
[mirror](https://docs.yoctoproject.org/dev-manual/sstate-mirrors-setup.html) and
[hash-equivalence](https://docs.yoctoproject.org/dev/dev-manual/hashequivserver.html)
guides for server setup and cache compatibility.

Use **i** to edit, **Esc** to leave insert mode, **Enter** to review, then **Enter**
to save. Settings are stored in Yoctui preferences for this exact build directory
(maximum 16 profiles), and shown in subsequent image/recipe build reviews. An
updated daemon and native BitBake 2.0+ are required. Profiles use the same secure
postread mechanism as Balanced, without editing local.conf or existing work.
Raw commands and CLI builds keep their own configuration. **u** disables the
current profile; cache files remain intact.

**Up/Down**, **PgUp/PgDn**, **Home/End** and the mouse wheel scroll the report.
**t** or **Esc** returns to the original Sstate tools; **r**, **c**, **d** retain
capability inspection, readiness review and protected cleanup. **[**/**]** switches
Maintenance tabs. Compatible warm caches reduce repeated compilation/downloads;
configuring a mirror does not prove reachability, cache hits or a speed improvement.

## Installation requirements

Linux, an 80×24+ terminal, Python 3, a C compiler/linker, and
[stable Rust/Cargo](https://www.rust-lang.org/tools/install) are required.
After the [official install](../README.md#install), add Cargo's bin directory to PATH:

```bash
export PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH"
```

Persist that setting in your shell configuration if needed. For unpublished changes,
see [building from source](development.md#build-from-source). Reopen the client after
updates; restart the daemon only after its builds and sessions finish.

## Start a workspace safely

For a complete Poky checkout, replace the paths and run in Bash:

```bash
export POKY_DIR="$HOME/src/poky"
export BUILDDIR="$POKY_DIR/build-yoctui"
test -f "$POKY_DIR/oe-init-build-env" || {
  echo "Missing oe-init-build-env; check the source layout." >&2
  exit 1
}
source "$POKY_DIR/oe-init-build-env" "$BUILDDIR"
yoctui daemon status
```

If status names a different workspace, finish its jobs/sessions before switching.
Otherwise use `yoctui daemon start`, then
`yoctui --backend bridge --build-dir "$BUILDDIR"`; later visits use `yoctui attach`.
Run as the build user. Split layouts may use layers/openembedded-core; BSPs can
require a vendor setup wrapper. Configure MACHINE and parallelism before building.
An existing daemon is not retargeted by daemon start.

Yoctui runs in the terminal where you start it, including with `yoctui attach`
over SSH or on a Linux text console. It does not automatically open another
terminal window. Quit returns to your shell; daemon-owned work keeps running.

Without an initialized shell, open **Build Environment** and press `e`.
Use **Tab** to move between Source directory, Build directory and Environment
script. Press `e` to type or paste an absolute path, or `b` to browse.
Choosing a source folder marks a discovered initializer as **detected**. Choose
a custom script if the source does not contain an initializer.
When browsing scripts, `Enter` opens a folder or selects a file. Press `Left` to
go to the parent. Press `s` in the form to review the connection. Custom scripts
need no filename extension or executable bit; they are sourced after confirmation.
Confirm with `Enter` to source the selected script, start/reload the daemon and
refresh recipes, images and configuration. `Esc` cancels. `Alt+v` repeats this
connection/refresh flow. A replacement is refused while jobs or terminals are
active; finish or close them explicitly first. The UI remains responsive during
initialization and shows failures. After attaching, the header and Recipes
indicate when the daemon is still loading metadata. The initializer may create a new build directory;
custom scripts stay editable. Verified paths are remembered for reattaching to
the same daemon. The process backend
is a fallback with fewer capabilities; see [Compatibility](compatibility.md).
Install the release's [Yocto host requirements](https://docs.yoctoproject.org/brief-yoctoprojectqs/index.html)
separately; Yoctui does not install BitBake, BSP layers, or target tools.

### Create or import a modern BitBake setup

Open **Build Environment** (also available through **F12 → Workspace**).
Press `w` for the new-setup wizard. Set the `bitbake-setup` executable, top
directory and a unique setup name; the template and registry are optional.
`Enter` edits a field, `Tab` changes fields, and `s` opens the review. Nothing
runs until you confirm the review with `Enter`.

The official tool runs in an embedded, daemon-owned terminal. Press `o` if it
offers writer control, then answer its new-top-directory confirmation and
template/configuration, Machine and Distro choices. A connected local daemon is
required, but it does not need an initialized BitBake environment. Use only
trusted templates: setup may download sources and execute setup scripts. The
tool may create a shared `site.conf`; cancellation can leave partial files.
Existing destinations are refused, not overwritten or automatically deleted.
Yoctui does not install the tool, modify its global settings or start an image build.
Install it separately following the
[upstream setup guide](https://docs.yoctoproject.org/bitbake/dev/bitbake-user-manual/bitbake-user-manual-environment-setup.html),
or select `bitbake/bin/bitbake-setup` from a recent checkout.

After setup finishes, `Alt+o` returns to the terminal list. Reopen Build Environment,
press `2` for Setups and `r` to refresh. `o` chooses a top directory; the selection
is remembered on normal exit. Discovery is local and bounded to 1024 immediate
entries / 256 profiles, with no network calls or recursive walk. `Enter` imports
the selected profile for review; `s` reviews the daemon connection. Confirming
initializes the script and loads the generated `build` directory after its existing
jobs and terminals have finished. `Alt+v` reviews a reconnect/refresh. Generated `build/init-build-env` scripts are supported even without
an executable bit. `1` returns to the existing environment/profile view; legacy
`oe-init-build-env` and vendor-wrapper profiles remain available.

### Configuration fragments and setup updates

In **Build Environment → 2 Setups**, select a setup and press `f` (or `3`) to
review fragment inspection. `3` from the profile view uses that configured build.
Confirm only trusted initializers: inspection sources the selected script and
runs the build's `bitbake-config-build list-fragments`. It does not parse recipes
or start an image build. Unsupported/changed tool output produces an error, not
an invented fragment state.

The fragment list shows enabled, unused and built-in pattern entries. Use arrows,
Page Up/Down and Home/End; `r` refreshes and Enter reviews showing a fragment.
`e` reviews enabling, `d` disabling, and `n` opens a custom fragment ID. In the
review, `e` edits the ID (paste supported), Enter accepts it, then Enter confirms.
For a built-in pattern enter a complete value, such as `machine/qemuarm64` or
`distro/poky`. Enabling replaces the same built-in prefix according to the tool's
rules. Prefix-wide disabling is deliberately unavailable. Changes go through the
official tool to `build/conf/toolcfg.conf`; other configuration assignments can
still override the effective result. Successful changes refresh the inventory
while the client remains attached; otherwise reopen and refresh it explicitly.
For built-in values the list's summary is the useful detail; some tool versions
do not return content from `show-fragment` for these entries.

`s` reviews setup status; its output remains in a scrollable native view. Escape
returns from details to the list, then to the setup catalogue/profile. Inspection
has a 60-second timeout and bounded output; Escape cancels its owned process.

`u` reviews an **actual update**, not a dry run. This is available only for managed
setups with `config/config-upstream.json`, not arbitrary legacy build directories.
`c` cycles configuration handling: `prompt` (default), `no` (keep existing build
configuration), or `yes` (apply changes). `b` changes rebase-conflict handling from
`abort` (default) to `backup`, which can rename a repository and fetch a fresh clone.
`n` toggles `--no-network` for status/update; otherwise configuration/source checks
may fetch. Enter confirms and launches updates in a daemon-owned terminal; `o`
takes writer control for upstream prompts. Closing the client does not cancel an
update; use Terminal Sessions to manage its process.

Yoctui refuses these operations while daemon jobs or live terminal sessions are
active, and checks again before launching. Stop external BitBake processes too:
client-side activity checks are not an atomic lock against other tools/users.
Save/commit source changes first. Shared sources can affect other builds; aborting
on a later repository conflict does **not** undo earlier changes. Yoctui never
automatically rolls back repositories, retargets the daemon or starts a build.
Refresh and reverify the selected environment before building after changes.

## Understand the persistent shell

### Daemon management

Open **Tools → Daemons** in the navigator or **F12 → Tools → Daemons**.
The single local daemon has two views: `1` health/activity and `2` debug logs.
Health shows systemd status, PID, hostname/IP addresses, IPC state, startup
readiness, active jobs/terminals, memory, uptime and queue-pressure counters.
Logs are the latest 200 lines of the daemon's user-service journal, not the
BitBake task log. Refresh uses `r`; arrows, Page Up/Down and Home/End scroll.
Recovery notices and recent activity have distinct colors. Journal timestamps,
hostnames, processes/PIDs and message severity are highlighted separately;
monochrome mode preserves the text and uses heading emphasis.
Inspection refreshes in the background while the screen is open.

Use `s` start, `x` stop, `t` restart or `c` configure. Enter reviews/confirms;
Escape cancels. Stop/restart/reconfiguration refuses active jobs or terminal
sessions and disconnects clients when successful. Controls target only the local
`yoctui.service`; install it first with `yoctui daemon service install` if needed.
No remote/TCP daemon is supported here; the shown IPs identify the host only.

Configuration uses Tab to switch between the absolute build and source paths;
the build needs `conf/local.conf` and `conf/bblayers.conf`, with either the generated
`build/init-build-env` or a legacy `oe-init-build-env`. Clipboard paste is supported. Confirmation writes a separate
`yoctui.service.d/zz-yoctui-manager.conf` drop-in, reloads systemd and restarts the
daemon. It overrides any existing custom launch command without deleting it.
Vendor setup wrappers may need their own service configuration instead.
The source path is passed as `YOCTUI_SOURCE_DIR`, allowing sibling source/build
directories. Source trees, build outputs and Devtool workspaces are preserved.
The client reconnects automatically. Background compatibility discovery is
read-only, batches build-identity variables and reuses tool help output within
one discovery generation; it does not skip required evidence checks.

### Navigation

Navigator selects workspaces. Tab switches visible panes, Enter activates, and
Esc closes the innermost view. Ctrl+P searches commands; `a` opens context actions.
Alt+i toggles the Inspector, which starts hidden. Yoctui needs at least 80×24 cells.
Below 100 columns, Dashboard and Layer Relationships stay beside the Navigator.
For interactive screens, press Enter to use the full width and Esc to return to
the Navigator. Below 32 rows, shortcuts and operation notices each use one row.
`q` requests exit; exiting does not cancel daemon-owned builds.

## Daily image-build loop

1. Check build directory, MACHINE, DISTRO, and compatibility.
2. Press F8 for Images, `1` for Artifacts, then `i` to select an image such as
   `core-image-minimal`; Enter accepts the selection. Tab focuses the workspace.
3. Press `b` to review the image build; final Enter starts it, Esc cancels the draft.
   For task/options selection, use Alt+b, then `e` to choose the target.
4. Follow Tasks, Logs (F5), and Errors. Cancel through the owning build controls.

Unknown totals stay unknown. Success, failure, cancellation, timeout, and loss
are distinct. `yoctui daemon build <target>` confirms submission, not image
completion; inspect status after an ambiguous connection failure before retrying.

## Core workspaces

| View | Purpose |
| --- | --- |
| Dashboard / History | Build status and retained builds. |
| Tasks / Logs / Errors | Progress, output, exact diagnostic context. |
| Layers / Recipes / Devtool | Source browsing, editing, recipe-scoped work. |
| Configuration / BBMASK | Values, provenance, reviewed supported edits. |
| Images / Packages | Artifacts, packages, [rootfs inspection](rootfs-inspection.md). |
| Kernel / U-Boot / BIOS | [Sources, configuration, debugging](kernel-and-firmware.md). |
| Terminal Sessions | [Persistent shells, QEMU, SSH](terminal-sessions.md). |

## Offline use and saved builds

Without a daemon, local files/Git and saved history remain available; disconnected
views label data as last observed. F3 → select build → Enter opens Summary/Logs/Tasks/Errors.
`o` reviews loading its existing environment; active jobs/terminals prevent switching.
Loading refreshes metadata, not the historical build or MACHINE. Missing paths are not recreated.
History retains at most 32 builds/8 MiB under $XDG_STATE_HOME/yoctui/build-history
(default ~/.local/state/yoctui/build-history), not complete logs or running processes.

## Reading logs

F5 opens Logs, `f` follows, and `w` wraps; manual navigation pauses follow.
Context actions offer filters, search, bookmarks, source opens, and export.
Loss counters and `[viewport truncated]` explain retention/display limits.
Errors opens selected failure context; SSH/QEMU remain interactive terminals.

## Browse and edit layers, recipes, and configuration

### Layers

Enter browses a configured layer, `e` opens the editor, and `o` uses the external
editor. Arrows expand/collapse, `.` shows hidden files, and `r` refreshes.
The file tree shows its current path and visible row range. Use **Home/End**,
**Page Up/Down**, the wheel, or click a row to navigate. Press **Left** from a
focused preview to return to the same file.
Ctrl+S saves; conflicting disk changes block a save.

F12 → Settings → Editor selects the editor used when opening source files.
Enter a command such as `vi`, `vim`, `nvim -u NONE`, or an absolute executable
path; install that editor first. Tab chooses an embedded terminal session
(default) or the full-screen current terminal; Enter saves, Esc cancels.
Arguments support quoted spaces without an implicit shell. The filename is
appended automatically. Select `builtin` to restore the built-in editor.
Embedded editors use terminal writer control; Ctrl+B e restores the retained
workbench. Save and quit the external editor to reload its changes in Yoctui.
The choice persists across launches. A missing executable leaves the built-in
editor available instead.

### Recipes and Devtool

Enter loads details; `b` reviews a recipe build, `f` chooses a task, `e` opens
its provider, `o` selects a task log, and `p` selects a patch. `A` opens Dependencies;
`Z` opens signature comparison. Tasks and paths require current metadata.

Devtool: `/` filters recipes, `t` refreshes status, `d` modifies/opens,
`u` creates patches, Alt+f finishes, Alt+p deploys, and Alt+d reviews reset.
Editor Ctrl+B refuses dirty content before recipe-build review.
Alt+w opens the selected source workspace; save/build, commit source changes,
then Alt+f reviews finishing the patch into a layer. Inspect it and rebuild.
Include the appropriate `Upstream-Status` in source commit messages before
exporting patches; Yocto's patch QA may reject patches without it.
Attached clients use the daemon's validated tool paths for status refresh;
modify, patch update and finish refresh automatically when their new job completes.
Managed GitUI needs writer control (Ctrl+B o); Ctrl+B e returns to the retained editor.

### Source Git

Header status shows branch, staged/unstaged/untracked/conflicts and ahead/behind
against the last fetched upstream; synced does not mean a clean worktree.
Status refresh never fetches. Install [GitUI](https://github.com/gitui-org/gitui#installation)
on PATH and reopen Yoctui. Alt+g reviews repository/terminal choice. Without a daemon,
use the current or a supported detached terminal; embedded GitUI uses writer leases.

### Configuration and BBMASK

Configuration refreshes when opened and when watched build/layer configuration
files change. `r` refreshes values explicitly; Enter refreshes selected-variable
detail without blocking navigation. `s` changes scope, `c` compares, and `o`
opens the reported source. Values come from a fresh BitBake connection, not a
local.conf text approximation. Recipe scopes include their recipe overrides.
`Alt+e` edits supported global values, including `EXTRA_IMAGE_FEATURES`,
`IMAGE_FEATURES`, `MACHINE`, `DISTRO`, parallelism, cache paths and network flags,
after exact `conf/local.conf` assignment/destination review. Derived paths remain
read-only; opening a source file is a separate action.
BBMASK edits also require preview and confirmation.

## Dependency, package, and signature evidence

Dependencies: Enter opens the recipe, `o` its provider, `L` a task log, `r` refreshes.
Packages requires generated pkgdata; `R` refreshes and `D` changes dependency direction.
Signatures requires exact artifacts: choose sides with `1`/`2`, then `c` compares.

Overview → Insights offers timeline, rebuild causes, cache outcomes, size deltas,
provenance, package topology, supply-chain reports and disk history (`1`–`8`).

Choose **9 Build costs** to find expensive BitBake tasks. Press `s` to rank by
duration, peak RSS or disk I/O. Move with `j`/`k` or the arrows. Use `p` for
the previous run, `n` for a newer run and `r` for the latest timed build.
The run ID is the BitBake buildstats directory name. A run can include a
single recipe or an interactive task such as menuconfig. Parallel task
durations can add up to more than the build's wall time.

Yoctui reads `BUILDSTATS_BASE` (normally `$TMPDIR/buildstats`) in the
background. Keep `buildstats` in `USER_CLASSES` to collect measurements.
The browser reads up to 64 recent runs and 32,768 task files per request.
It marks incomplete data and excludes missing readings from the ranking.
Timeline uses saved task starts when live timing is unavailable.

## Image, SDK, QEMU, and Wic operations

Images: `i` chooses a target, `b` reviews a build, `R` rescans, `o` opens an artifact.
The built-in viewer opens text artifacts up to 8 MiB, including SPDX JSON.
Text artifacts over 1 MiB open as read-only previews.
Artifacts refresh automatically after builds, on returning to the screen, and when
the deploy directory changes. Modification dates come from filesystem metadata
and use the client's local timezone (including its UTC offset), not the filename
or build completion time. Refresh preserves the selected file if it still exists.
`T` opens [QEMU/SSH consoles](terminal-sessions.md#image-consoles); `Q` offers advanced
QEMU review. `W` reviews Wic creation. Device writing (`D`) requires an eligible
removable device, the exact `WRITE <device-path>` phrase, and another confirmation.

SDK: `s`/`E` review standard/extensible builds; `t`/`T` tests; `R` rescan;
`P` publishing; `n` native-tool operation; `c` owned-job cancellation.

## Testing, Security, and QA

Testing launches supported tests, imports exact result paths, compares fingerprints,
and exports JUnit. Security inspects CVE/SBOM; QA offers recipe/kernel/layer checks.
Requests use typed review and owned cancellation; missing/partial results stay explicit.

In **Security**, press **Alt+i** and paste the absolute path of a report or a
folder containing both CVE and SBOM reports. Use the real path without symlinks.
Press **Enter** to load it and **Alt+r** to reread it. **Tab** and **Shift+Tab**
switch views. In SBOM, **Enter** lists components and **Esc** returns to reports.
Use **/** to search the current list and **Ctrl+U** to clear the search.

Raw Mode provides a structured command catalog, argument reviews, favorites, and history.
In its workspace, `/` filters commands, `Enter` finishes filtering, and another
`Enter` opens the selected command form. `Tab`/`Shift+Tab` changes fields; review
the exact arguments before confirming execution. `PgUp`/`PgDn` scroll long reviews.
With a Recipe field selected in Normal mode, press `/` to open recipe search.
Type or paste part of a recipe name, then use the arrow keys and `Enter` to select it.
`Ctrl+C` copies the selected recipe or form text to the desktop clipboard.
`Ctrl+V` and terminal paste work in the recipe search and in form fields.
`Esc` steps back through search, review, form, commands, and categories before
returning focus to the navigator. Leaving running output detaches, not cancels.

`Alt+h` opens Raw history: `Enter` views retained output; `r` reviews a **new**
command without running it. Metadata-only history cannot recreate old output.
`Alt+f` manages favorites (`r` rename, `[`/`]` reorder, `x` review removal).
In execution output, `/` finds text, `1`/`2` selects stdout/stderr, and `End`
resumes following. For an interactive command, `o` opens its real terminal with
the usual writer-control checks. `c` requests cancellation of a running command.

## Maintenance

`[`/`]` selects Sstate/Services/Release/Integrations; `r` refreshes, `x` cancels.
Cleanup requires exact candidates, a deletion phrase, and confirmation.
Services/Integrations provide observations; Release mutations use review,
with a separate confirmation for network push.

## Background jobs, cancellation, and terminal outcomes

Navigate while jobs run; return to their workspace for output/outcome. Request
cancellation there and wait for acknowledgement. Lost is not cancelled or successful;
inspect external state before retrying.

## View and edit Hardware text files

Readable text of any extension, including extensionless files, opens from
Content → Hardware with Enter/`e` (1 MiB limit); `i` inserts, Ctrl+F searches,
Ctrl+S saves. Binary files cannot be text-edited. Saves preserve permissions and
reject conflicts, symlinks, and paths outside the project.
See [Hardware projects](hardware-projects.md) for imports, schematics, and manual bring-up.

## View Hardware PDFs

In **Hardware** or **Hardware → Projects**, select a PDF or an image and
press `y` to preview it in Yazi in the same terminal. Press `q` to return
to Yoctui. Install `yazi` on the client and `pdftoppm` (Poppler) for PDFs.
Without a supported graphics protocol, Yazi can use Chafa for a character
preview. Use the desktop reader for small print.

To open a PDF in a separate window, select it and press Enter.
Yoctui opens it in your desktop's default PDF reader and keeps your place
in the list. Use the reader to zoom, search, copy text or print. You can
switch back to Yoctui while the document stays open.

The computer running the Yoctui client needs a graphical desktop session,
GLib's `gio` command and a registered PDF reader. Run `gio mime application/pdf`
to check the default application. If the reader cannot start, Yoctui shows
an error and leaves the list open.

## Application menu

F12: Workspace, Build, Actions, Navigate, Config, View, Devtool, Tools, Help.
Arrows move, typing selects a prefix, Enter opens, Esc closes. BBMASK is in
Config; Preferences is first in View. Disabled actions explain why.

F1 opens the keyboard/action reference (arrows, PgUp/PgDn and Home/End scroll).
F12 → Help → Operator guide opens the separate interactive workflow guide;
`g` in Help opens it too. F12 → Help → About Yoctui shows the startup wordmark,
version, build revision and project description; F1 returns to keyboard help.
The startup wordmark stays visible for at least 750 ms,
including time spent connecting to the daemon.

In the operator guide, Enter opens the selected step; `n` completes the current
step only when its evidence is available, and `s` explicitly skips it. The image
picker uses the connected workspace's current recipe inventory and returns to
the guide on selection or cancellation. At the build step, Enter opens options,
`b` reviews the target, and Enter advances to the final build confirmation.
Cancelling returns to the guide without starting a job. After a confirmed build,
reopen the guide with F12 → Help → Operator guide to continue through logs,
artifacts/rootfs and Terminal Sessions. Unrelated recipe/raw jobs do not count
as a completed build of the selected image.

## File comparison

Tools → Diff tool in the navigator or F12 opens a built-in, read-only comparison.
Each side has its own layer-style filesystem tree. Tab/Shift+Tab switches sides;
Enter toggles directories, Right expands, Left collapses and Backspace browses
the parent root. `.` shows hidden files; `r` refreshes the current directory.
Mark one file on each side with Space (green `[*]`), then F5 compares them.

The synchronized text panes show line numbers, additions in green, removals
in red and changed lines in yellow. Arrows/PgUp/PgDn/Home/End scroll;
Left/Right pans long lines. Esc returns to both trees with your marks retained;
another Esc returns to the navigator. UTF-8 text files up to 2 MiB and 20,000
lines each are supported; binary, oversized and unreadable files explain why
they cannot be compared. No external diff program is required.

## Settings, configuration, and sessions

Choose **Midnight violet** in F12 → View → Preferences for a purple background
with cyan and mint accents. The CPU, RAM and disk meters combine current
levels with recent samples when space permits. RX and TX use a shared scale.

F12 → View → Preferences shows current/default/custom values. Arrows/Enter change,
Backspace resets one, Alt+r resets all; `r` retries a failed save to `session.toml`.
“Inspector at startup” saves the default; Alt+i changes only the current session.
“F12 menu theme” follows the active theme by default. Choose a separate theme in
Preferences to override it, or press Backspace on that row to follow the app again.

Settings cover appearance, density, motion, mouse, logs, charts, pane restoration,
preview policy, and [keybindings](keyboard-shortcuts.md#customize-safely). CLI choices override
environment/config/session defaults; `--no-color` preserves the saved setting.
[Team profiles](terminal-sessions.md#team-profiles) share supported presets/workflows.

## Troubleshooting

| Problem | Check |
| --- | --- |
| Wrong workspace or old binary | `type -a yoctui`, `yoctui --version`, daemon status; restart only after work finishes. |
| Unknown release/empty inventory | Initialized shell, build directory, `yoctui doctor`. |
| Disabled action | Its tool/task/artifact/configuration prerequisite. |
| Missing packages/filesystem | Packaging/image tasks; rm_work can remove the logical rootfs. |
| Lost/failed job | Retained output and external state before retrying. |
| Damaged terminal after child exit | `reset`, `stty sane`, EDITOR configuration. |

## Reference boundaries

Fixtures illustrate behavior; they do not certify boot or every live workflow.
See [Compatibility](compatibility.md), [tools](tools-and-workflows.md), and [all guides](README.md).
