# Interface behavior

Use the [user guide](user-guide.md) and [shortcuts](keyboard-shortcuts.md) for controls;
this guide defines shared behavior.

## Layout and focus

The top row puts the resource meters beside the workspace tabs. The meters show the
current readings and chart recent samples with Braille dots or ASCII characters,
depending on the symbol preference. Project, machine, and local time sit below them.
Daemon connection appears before BitBake status on the next row. The last row groups the
build target with task count, elapsed time, and workers, and shows the workspace path
when there is room.
The Navigator highlights the open workspace and shows the keyboard selection
when it has focus. The footer shows shortcuts for the current input owner. On
wide terminals the Dashboard puts build history beside quick actions and cache
status. Narrow terminals use a pane switcher. Open Help for full workspace
identity and Git status. Terminal consoles label writer and read-only states,
and Ctrl+B exposes terminal prefix commands. Inspector defaults off: Alt+i toggles
this session; Preferences saves startup visibility. Hidden panes cannot take focus.

The header fits workspace tabs into the space beside the meters. **All screens**
opens the Navigate menu, which lists every destination even on narrow terminals.
The Tasks and Errors tabs show current counts when they are nonzero.

One pane/dialog/editor/terminal owns input. Tab visits visible targets and Esc closes
the innermost owner. Left also goes back toward the Navigator in lists where it is
available. PgUp and PgDn move by a page in lists and pickers.
Stable IDs preserve selection through refresh/filter/resize;
zoom restores selection, scroll, follow, and subfocus. Navigation keeps work running.

## Menus and commands

F12: Workspace, Build, Actions, Navigate, Config, View, Devtool, Tools, Help.
Setup comes first; BBMASK is in Config; Preferences is first in View; Navigate
covers every destination. Arrows move, typing selects a prefix, Enter dispatches,
Esc closes; j/k navigate only without a typed prefix. All command/input routes
project one catalog and preserve disabled reasons and review requirements.

## Workbench usability contract

Views show title, selection, state, and actions. Empty/loading/unavailable/partial/
failed/cancelled/timed-out/lost states differ; missing is not zero. Identity/state
columns precede detail. Charts pair exact text; narrow, ASCII, no-color,
high-contrast, accessible-chart, and reduced-motion modes retain facts/actions.

| Family | Information |
| --- | --- |
| Dashboard / Tasks / Logs / Errors / History | Build status, output, diagnostics. |
| Layers / Recipes / Devtool / GitUI | Sources, metadata, edits, managed terminals. |
| Configuration / BBMASK / Signatures / Build History | Provenance, edits, comparisons. |
| Dependencies / Layer Relationships | Reported edges, cycles, partial results. |
| Images / Packages | Artifacts, packages, rootfs, installed services/rules. |
| Kernel / U-Boot / BIOS / Hardware | Provider/project files, debugging, viewers. |
| SDK / QEMU / Wic / Testing / Security / QA / Maintenance | Reviewed capability-aware jobs. |
| Terminal Sessions / Insights | Persistent terminals and typed summaries. |

## Builds, forms, and editors

Progress uses aggregates and observed timing; unknown totals/durations stay absent.
The Tasks table uses BitBake's reported percentages for individual tasks. When a
running task reports no percentage, the Progress column shows elapsed time if
the Time column is hidden, or indicates that no percentage was reported.
Tasks gives the table the full workspace width until the workspace can fit
both the table and a log preview. The history stays below them when space allows.
Build success cannot turn Lost tasks into successes. Log navigation pauses follow;
loss/truncation is independent of outcome. Dialogs trap input; confirmation
revalidates authority. Editors provide modes/search/undo/diff/conflict-checked saves;
single-line fields reject newline/control injection. Consequential operations
retain exact review.

## Terminals and viewers

Writers receive ordinary keys; Ctrl+B introduces Yoctui controls. Focus does not
grant ownership. Closing/detaching keeps processes; multiline paste and termination
require confirmation. Native render/mouse/resize geometry agrees. PDFs open in the current pane.
Press `o` to launch the desktop reader. If the reader cannot start, Yoctui shows the error and
keeps the selected document visible.

## Preferences and freshness

Preferences shows current/default/custom values; Backspace resets one, Alt+r all.
Save failures expose retry. Binding validation rejects collisions, ambiguous
prefixes, reserved routes, and removal of critical navigation. Launch-only flags
preserve saved color. Daemon build/instance/generation capability authority gates
results/actions; client PATH and stale results cannot enable them.

Attaching does not wait for recursive filesystem watcher registration. Git status
starts as scanning while source watches initialize in the background; existing
status remains visible on refresh. Tracked-directory and Git metadata edits
request refresh, while new/unwatched directories and unavailable/overflowed
watchers retain a 30-second polling fallback. Generated build output is not
recursively watched. A workspace change discards stale watcher setup.

## Rendering and validation

Input and resize are independent of dirty-frame cadence. The persistent
header shows CPU and RAM utilization, build filesystem usage, and live network
RX and TX rates to the right of the BitBake status. The readings take precedence
over their bars on narrow terminals. When a long status and the readings cannot fit together, the
meters use the bottom of the header. Network bars share a scale based on the
peak among the last 60 valid samples in each direction. Missing readings appear
as `n/a`. Tests cover 80x24, larger/below-minimum sizes,
resize, themes, and ownership. [Six production scenes](design/README.md#ui-regression-scenes)
have exact cell/style/raster checks; fixtures do not certify live Yocto/boot.
