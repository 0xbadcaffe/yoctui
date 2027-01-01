# Keyboard shortcuts

Build Environment: `1` environment profile, `2` setup catalogue, `w` new BitBake
setup wizard. Catalogue: `o` choose top directory, `r` refresh, arrows/Page/Home/End
select, `Enter` import for review. Wizard: `Tab` field, `Enter` edit/accept,
`Ctrl+U` clear field, `s` review, `Enter` confirm, `Esc` back/cancel.

Selected setup: `f`/`3` fragments, `s` status, `u` update (review required).
Fragments: `e` enable, `d` disable, `n` custom ID, `Enter` show, `r` refresh,
arrows/Page/Home/End scroll. Operation review: `e` edit fragment ID; update
`c` configuration policy, `b` conflict policy, `n` network; Enter confirms,
Escape cancels. Details use arrows/Page/Home/End and Escape returns to the list.

The focused dialog/editor/search/terminal owns input before global commands.
F1, contextual Help, and the footer show the current view's exact bindings.

## Global destinations

| Key | Action |
| --- | --- |
| F1 / F2 / F3 / F4 | Help / Tasks / History / Dashboard |
| F5 / F6 / F7 / F8 | Logs / Layers / Recipes / Images |
| F9 or Ctrl+P / F12 | Command palette / application menu |
| F10 | Running operations and recent results |
| Alt+i / Alt+b / Alt+g | Inspector toggle / image build options / GitUI |
| `a` or right-click / `?` | Context actions / contextual Help |
| `!` / `q` or Ctrl+C | Inherited shell / request quit or contextual cancellation |

In an editable field or search box, Ctrl+C copies the current value and Ctrl+V
pastes from the desktop clipboard. Editors copy the selection or current line.
Your terminal's Paste command also works. In an embedded terminal, the running
program owns Ctrl+C. Terminal paste uses the terminal session's paste review.

The header shows background progress while you move between screens. Counts
appear when the worker reports a total. Click the progress in the header or
press F10 to list active operations and recent successes, failures and
cancellations. Use the arrows to scroll and Esc to close.

F5 opens logs, not a build. Recipe `b` builds the selected recipe after review.
Uppercase action aliases generally have Alt+lowercase equivalents.
F2 opens Tasks under OVERVIEW. In Insights, press `9` for Build costs,
`s` to cycle duration, memory and I/O, `p`/`n` for older/newer runs and
`r` to refresh the latest timed run.

In Kernel or U-Boot / BIOS, choose `2` for Device trees. Use `j`/`k` to move,
`l` or Enter to open and `h` for the parent folder. In Hardware, press `y` on
a PDF or image to preview it in place and Esc to return.
Tools → GitUI in the navigator opens the same launcher as Alt+g or F12 → Tools → Open GitUI.
Choose Embedded to run the full GitUI interface inside Yoctui.

In Images (F8), `i` opens the image picker. On the Artifacts tab (`1`), `b`
reviews the selected image build; Enter confirms it and Esc cancels the review.
Outside that review, Enter (or `o`/`e`) views the selected artifact; DTB opens a
decompilation review. `p` or `2` opens rootfs packages and `3` opens Files.
On the [package chart](rootfs-inspection.md), use ↑/↓ to select a category
and Enter or → to see its packages. PgUp/PgDn changes pages. Esc or ← goes back.
Use Tab to focus the workspace. These keys do not override editors or terminals.

In **Security**, use Tab or Shift+Tab to switch between CVEs and SBOM.
Alt+i imports reports while the workspace has focus. To toggle the Inspector,
press Alt+i with the Navigator focused. Enter opens an SBOM's components.
Esc returns to the report list, then to the Navigator.

## Focus and collection movement

| Intent | Keys |
| --- | --- |
| Pane focus / activate / close | Tab, Shift+Tab / Enter / Esc |
| Row / page / first-last | arrows or j/k / PgUp-PgDn / Home-End or gg/G |
| Tree collapse-expand | Left-Right or h/l |
| Search / clear / next-previous match | `/` / Ctrl+U / n or Alt+n |
| Checkbox / editor save | Space / Ctrl+S |
| Editor file/workspace search | Ctrl+F / Alt+f |

Navigator Enter/Right opens and focuses a destination. In a tabbed workspace,
Left selects the previous tab. Press Left on the first tab to return to the
Navigator. In Images, Left first closes a package detail or moves up the file
tree. Esc keeps its usual back or cancel action.

Zoom preserves selection and scroll. Dialogs trap focus. Terminal writers
forward keys to the running program.

Global `/` searches build/config/log/pkgdata/deploy/rootfs file contents using
case-insensitive Rust regex. Tab (or Shift+Tab) switches between File contents and File names;
Alt+n also works when the terminal sends Alt as an escape-prefixed key. If Alt+n
inserts a character because of your keyboard layout/terminal, use Tab instead.
Switching modes keeps the expression. For example, `\.dts$` finds DTS filenames; filename mode
also finds empty, binary and oversized files without reading them. Matches appear
while scanning and append below existing results without changing selection.
Enter opens a hit. At most 500 hits; content mode excludes binary/oversized files.
Both modes exclude symlinks, .git, downloads, sstate and caches. Esc cancels the
scan and retains partial results; typing another query replaces them.
Editors, terminals, and contextual searches keep their own `/` handling.
In Devtool, `/` filters the recipe list; Enter/Esc finishes typing and Ctrl+U clears it.
In its source editor, Ctrl+S saves files and Ctrl+B reviews a recipe build.
Confirming or cancelling the build retains your editor, file and cursor. Building
does not publish patches or run devtool finish/reset. Save and explicitly close
the editor when stopping for now; the Devtool source workspace stays on disk.
GNOME Terminal can reserve Ctrl+Shift+F for its own search. Use Alt+f for
workspace search in the recipe editor.

Ctrl+V pastes into fields/editors with wl-paste, xclip, or xsel available;
native terminals retain their own paste behavior.

Decompiled DTS opens at the first line with document focus. PgUp/PgDn and the
mouse wheel scroll; Home/End reach the first/last line. Alt+f searches that DTS.
In Errors, Esc closes retained diagnostics back to the selected error list;
a second Esc returns to the navigator.

## Development Workbench

Open **Build → Workbench** in the navigator or **F12 → Build → Open Workbench**.
`n` creates a named session; Enter reopens one, `r` renames, Delete removes its
saved session metadata only. Folders, source files and processes are not deleted.

Click **Actions** in the Workbench header, or press `Ctrl+p` in the explorer or
editor. Inside the workspace terminal, use `Ctrl+b` then `m`. Press `Ctrl+b`
twice to send a literal `Ctrl+b` to the shell. Use arrows or Page Up/Down to
browse actions and Enter or a click to run one. Home/End jump to the menu ends.
The menu includes workspace folders, Devtool, build, GDB, editor tabs, find,
save, and focus controls. `Alt+m` still opens the same menu.
In **Add folder**, type a path or press Tab/Down to browse directories. Arrows or
j/k move the selection, Enter opens a directory, Left/Backspace opens its parent,
and Space adds the selected folder. Enter on `./` adds the current directory.
Tab returns to path entry; Esc cancels. Mouse clicks and the wheel also navigate.
Explorer arrows/Enter expand directories or open files; `[`/`]` (or Alt+Up/Down)
switch folders, `.` toggles hidden files, and `r` refreshes. Ctrl+S saves the current
file, Ctrl+W closes a saved tab, Alt+Left/Right switches tabs, Ctrl+Z/Y undo/redo,
and Ctrl+F finds text. If the host terminal uses Alt+number to switch its own
tabs, choose **Actions → Switch editor tab**. Unsaved buffers survive tab/session
changes and reopening.
Ctrl+A selects all, Shift+arrows extends selection, Ctrl+C copies and Ctrl+X cuts.
Esc returns editor → explorer → session list → navigator. Inside the terminal,
Esc, Tab, Ctrl+C and ordinary letters belong to the shell; Alt+e/f/o returns control.
Alt+/ searches terminal output; multiline terminal paste uses the existing review.

Workbench editor controls:

| Action | Shortcut |
| --- | --- |
| Compile / recipe build / Devtool build | Alt+c / Alt+b / Alt+u |
| Devtool modify / prepare SDK | Alt+d / Alt+i |
| GDB settings and launch review | Alt+g, or F5 in editor |
| Stage/remove current-line breakpoint | Alt+k, F9 in editor, or click gutter |
| Show spaces/tabs | Alt+w |
| Find / next / previous match | Ctrl+f / Ctrl+g (or Alt+n) / Alt+p |
| Tab picker / select tab / cycle tabs | Alt+v / Alt+1..9 / Alt+Left/Right |
| Scroll without moving cursor | Mouse wheel, scrollbar, Ctrl+Up/Down |
| Beginning/end of file | Ctrl+Home/End |

Inside GDB, use its normal commands (`run`, `continue`, `next`, `step`, `bt`).
Alt+e returns to the editor; Alt+t resumes that terminal. Editor breakpoint markers
are staged for the next GDB launch. See [Workbench debugging](tools-and-workflows.md#development-workbench).

Bind a recipe in Alt+m before Alt+b reviews its build. Save edited tabs first.
Build confirmation/cancellation stays in Workbench. Modify, devshell, patch
creation, finish and reset use existing capability checks and review dialogs;
nothing publishes a patch automatically. See [Workbench storage and limits](tools-and-workflows.md#development-workbench).

## Diff tool

Open Tools → Diff tool (navigator or F12). Tab/Shift+Tab switches file trees;
Space marks/unmarks one file per side; F5 compares. Enter toggles a directory,
Right expands, Left collapses, Backspace goes to the parent root, `.` toggles
hidden files, and `r` refreshes. Comparison panes scroll together with arrows,
PgUp/PgDn and Home/End; Left/Right pans horizontally. Esc returns to the trees,
then Esc returns to the navigator. F5 still opens Logs outside this workspace.

## Terminal prefix

Press Ctrl+B, then a command within one second:

| Command | Result |
| --- | --- |
| c / n / p | Create build shell / next / previous session |
| % / " / z | Horizontal split / vertical split / zoom |
| x / d | Close pane / detach; keep process |
| : / ? / t | Palette / prefix Help / Terminal Sessions |
| o / Alt+o | Take / release writer |
| e / r | Return to retained editor / rename session |
| `[` / `/` | Copy / search |
| Alt+k | Confirm process-group termination |
| Ctrl+B | Send literal Ctrl+B |
| Esc | Send literal Escape |

In the Terminal Sessions tree, `/` opens global search without opening a console.
Press Alt+o in a console to return to the session tree and keep the process running.
Esc goes to the embedded application while you have writer control. In a read-only
console, Esc returns to the session tree.
Press Esc or Left in the tree to return focus to the Navigator.
In an open terminal, Alt+/ also opens Yoctui search directly. A writer's plain
`/` is passed through to the shell or application; viewers can use `/` to search.
Search mode supports arrows, PgUp/PgDn and Home/End to inspect retained history;
Ctrl+U clears the query without leaving search. Matches are counted in the current viewport.

The inherited `!` shell uses Ctrl+] to return. See [Terminal sessions](terminal-sessions.md).

## Customize safely

Preferences → Keybindings: Enter/`c` captures up to three strokes; Ctrl+S saves;
`x` removes, `r` resets one, `R` resets all, `e` exports, `p` retries persistence.
Collisions, ambiguous/reserved prefixes, and loss of critical routes are rejected
without replacing the working map.

## Build performance

Open **Build → Performance** or **F12 → Build → Build performance**, then Tab to
focus the report. **b** selects Balanced; **d** uses existing BitBake configuration.
**1/2/3** selects the CPU/I/O/memory threshold; **Left/Right** changes it.
**Up/Down**, **j/k**, **PgUp/PgDn**, **Home/End** and the mouse wheel scroll.
**c** opens Sstate cache; **s** opens signatures; **Esc** focuses the navigator.
Profiles apply to future confirmed UI builds, are shown in the review, and leave
running tasks and local.conf unchanged. See the [user guide](user-guide.md#build-performance).

**F12 → Build → Sstate cache** reuses Maintenance's Sstate workspace. **e** opens
cache settings; **i** edits; **Esc** ends insertion; **Enter** reviews/saves.
**u** restores existing configuration for future builds. **t**/**Esc** opens the
original tools; **p** returns to the report. **r/c/d** inspect/readiness/cleanup,
**[**/**]** switches Maintenance tabs. Scroll with arrows/jk, pages, Home/End or wheel.
See [cache profiles](user-guide.md#sstate-cache-performance).
