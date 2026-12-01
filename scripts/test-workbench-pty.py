#!/usr/bin/env python3
"""Real terminal/editor/persistence acceptance using an isolated fixture daemon.

This exercises native PTYs and filesystem writes, not a real BitBake build.
"""
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))
from pty_acceptance import binary_path, isolated_environment, snapshot_fixture, start_terminal


def send(terminal, keys):
    os.write(terminal.master, keys)


def paste(terminal, text):
    send(terminal, b"\x1b[200~" + text.encode() + b"\x1b[201~")


def click(terminal, label):
    row, column = next(
        (row, line.index(label)) for row, line in enumerate(terminal.screen.text().splitlines(), 1)
        if label in line
    )
    send(terminal, f"\x1b[<0;{column + 1};{row}M\x1b[<0;{column + 1};{row}m".encode())


def wait_line(terminal, text):
    deadline = time.monotonic() + 8
    while time.monotonic() < deadline:
        terminal.read()
        if any(segment.strip() == text for line in terminal.screen.text().splitlines() for segment in line.split("│")):
            return
    raise AssertionError(f"Missing terminal result {text!r}:\n{terminal.screen.text()}")


def open_workbench(terminal):
    send(terminal, b"\x1b[20~")  # F9, then choose the actual catalog command.
    terminal.wait_for("Command")
    paste(terminal, "Open Workbench")
    terminal.wait_for("Open Workbench")
    send(terminal, b"\r")
    terminal.wait_for("Workbench · Sessions")
    # Global navigation preserves the caller's pane focus; enter the workspace.
    if "h/l groups" in terminal.screen.text():
        send(terminal, b"\t")
        terminal.wait_for("n new")


def main():
    live = "--live-daemon" in sys.argv
    capture = Path(sys.argv[sys.argv.index("--capture-dir") + 1]) if "--capture-dir" in sys.argv else None
    with tempfile.TemporaryDirectory(prefix="yoctui-workbench-") as tmp:
        directory = Path(tmp)
        environment = isolated_environment(tmp)
        build = None if live else snapshot_fixture(tmp, ROOT, environment)
        if live:
            environment["XDG_RUNTIME_DIR"] = os.environ.get("XDG_RUNTIME_DIR", f"/run/user/{os.getuid()}")
        source = directory / "source"
        source.mkdir()
        script = source / "000-script.sh"
        script.write_text("#!/bin/sh\necho original_marker\n")
        for index in range(100):
            (source / f"file-{index:03}.txt").write_text(f"payload_{index}\n")
        browse_root = directory / "browse"
        browse_root.mkdir()
        extra = browse_root / "extra"
        extra.mkdir()
        draft = extra / "draft.txt"
        draft.write_text("draft_original\n")
        prefix = [binary_path(ROOT), "--backend", "process", "--build-dir", build or tmp, "daemon"]
        terminal = None
        if not live:
            subprocess.run(prefix + ["start"], env=environment, check=True, capture_output=True)
        try:
            terminal = start_terminal(ROOT, environment, 160, 50, "attach")
            terminal.dismiss_onboarding()
            open_workbench(terminal)
            send(terminal, b"n")
            terminal.wait_for("New workspace · name")
            paste(terminal, "Recipe lab")
            send(terminal, b"\r")
            terminal.wait_for("Add folder · browse filesystem")
            send(terminal, b"\x15")
            paste(terminal, str(source))
            send(terminal, b"\r")
            terminal.wait_for("000-script.sh")
            send(terminal, b"\r")
            terminal.wait_for("original_marker")
            paste(terminal, "# edited\n")
            terminal.wait_for("# edited")
            terminal.resize(80, 24)
            terminal.wait_for("[ Actions ]")
            send(terminal, b"\x10")  # Ctrl+p, without a host Alt chord.
            terminal.wait_for("Devtool & workspace actions")
            send(terminal, b"\x1b[F")  # Scroll to the last page of menu items.
            terminal.wait_for("▶ Back to sessions")
            assert script.read_text() == "#!/bin/sh\necho original_marker\n"
            click(terminal, "Save current file")
            terminal.wait_for("Saved ")
            assert script.read_text().startswith("# edited\n")
            terminal.resize(160, 50)
            terminal.wait_for("[ Actions ]")
            # A completed save notification is dismissed before the next action.
            if "Notice" in terminal.screen.text():
                send(terminal, b"\x1b")
                terminal.wait_for("Explorer", absent="Notice")
            send(terminal, b"\x1bf")
            send(terminal, b"\x1b[F")
            terminal.wait_for("file-099.txt")
            send(terminal, b"\x1b[H")
            terminal.wait_for("000-script.sh")
            click(terminal, "[ Actions ]")
            terminal.wait_for("Devtool & workspace actions")
            click(terminal, "Add folder")
            terminal.wait_for("Add folder · browse filesystem")
            send(terminal, b"\x15")
            paste(terminal, str(browse_root))
            send(terminal, b"\t")
            terminal.wait_for("extra/")
            # This parent has exactly one child directory.
            send(terminal, b"\x1b[H")
            terminal.wait_for("▶ ./")
            send(terminal, b"\x1b[B")
            terminal.wait_for("▶ extra/")
            if capture is not None:
                capture.mkdir(parents=True, exist_ok=True)
                (capture / "folder-browser.cells").write_text(terminal.screen.cell_golden())
            send(terminal, b"\r")
            terminal.wait_for(str(extra))
            terminal.wait_for("0 folder(s)")
            send(terminal, b" ")
            terminal.wait_for("draft.txt")
            send(terminal, b"\r")
            terminal.wait_for("draft_original")
            send(terminal, b"\x10")
            terminal.wait_for("Devtool & workspace actions")
            click(terminal, "Switch editor tab")
            terminal.wait_for("Delete close saved tab")
            send(terminal, b"\x1b[H")
            terminal.wait_for("▶ 1")
            send(terminal, b"\r")
            terminal.wait_for("original_marker", absent="draft_original")
            send(terminal, b"\x10")
            terminal.wait_for("Devtool & workspace actions")
            click(terminal, "Switch editor tab")
            terminal.wait_for("Delete close saved tab")
            send(terminal, b"\x1b[F")
            terminal.wait_for("▶ 2")
            send(terminal, b"\r")
            terminal.wait_for("draft_original", absent="original_marker")
            paste(terminal, "unsaved_")
            terminal.wait_for("unsaved_▏draft_original")
            send(terminal, b"\x1bo")
            terminal.wait_for("Workbench · Sessions")
            terminal.wait_for("unsaved")
            send(terminal, b"\x1b")
            terminal.wait_for("h/l groups")
            terminal.finish()
            os.close(terminal.master)
            terminal = start_terminal(ROOT, environment, 160, 50, "attach")
            terminal.wait_for("Quit")
            open_workbench(terminal)
            send(terminal, b"\r")
            terminal.wait_for("Explorer")
            send(terminal, b"\x1be")
            terminal.wait_for("unsaved_▏draft_original")
            assert draft.read_text() == "draft_original\n", "recovery must not save source implicitly"
            if capture is not None:
                capture.mkdir(parents=True, exist_ok=True)
                (capture / "workbench.cells").write_text(terminal.screen.cell_golden())
                send(terminal, b"\x10")
                terminal.wait_for("Devtool & workspace actions")
                (capture / "workbench-menu.cells").write_text(terminal.screen.cell_golden())
                send(terminal, b"\x1b")
                terminal.wait_for("Explorer", absent="Devtool & workspace actions")
            if live:
                send(terminal, b"\x1bt")
                terminal.wait_for("Choose terminal destination")
                send(terminal, b"\r")
                terminal.wait_for("WRITER")
                send(terminal, b"printf 'WORKBENCH_SHELL_OK\\n'\r")
                wait_line(terminal, "WORKBENCH_SHELL_OK")
                send(terminal, b"\x02")
                terminal.wait_for("twice sends Ctrl+b")
                send(terminal, b"m")
                terminal.wait_for("Devtool & workspace actions")
                send(terminal, b"\x1b")
                terminal.wait_for("WRITER", absent="Devtool & workspace actions")
                send(terminal, b"printf 'WAIT_FOR_ARROW\\n'; read -rsn6 keys; printf '%q\\n' \"$keys\"\r")
                wait_line(terminal, "WAIT_FOR_ARROW")
                send(terminal, b"\x1b[1;3D")
                wait_line(terminal, r"$'\E[1;3D'")
                click(terminal, "[ Actions ]")
                terminal.wait_for("Devtool & workspace actions")
                click(terminal, "Show/hide whitespace")
                terminal.wait_for("WRITER", absent="Devtool & workspace actions")
                send(terminal, b"printf 'WORKBENCH_MENU_KEPT_WRITER\\n'\r")
                wait_line(terminal, "WORKBENCH_MENU_KEPT_WRITER")
                click(terminal, "[ Actions ]")
                terminal.wait_for("Devtool & workspace actions")
                click(terminal, "  Focus editor")
                terminal.wait_for("Ctrl+p Actions", absent="Devtool & workspace actions")
                send(terminal, b"\x10")
                terminal.wait_for("Devtool & workspace actions")
                click(terminal, "Workspace terminal")
                terminal.wait_for("WRITER", absent="Devtool & workspace actions")
                send(terminal, b"printf 'WORKBENCH_RESUMED_OK\\n'\r")
                wait_line(terminal, "WORKBENCH_RESUMED_OK")
                send(terminal, b"printf 'WAIT_FOR_CTRL_B\\n'; read -rsn1 key; printf '%q\\n' \"$key\"\r")
                wait_line(terminal, "WAIT_FOR_CTRL_B")
                send(terminal, b"\x02\x02")
                wait_line(terminal, r"$'\002'")
                send(terminal, b"\x1bz")
                terminal.wait_for("WRITER")
                send(terminal, b"exit\r")
                terminal.wait_for("Exited")
                send(terminal, b"\x1be")
                terminal.wait_for("Ctrl+p Actions")
            draft.write_text("external edit\n")
            send(terminal, b"\x13")
            terminal.wait_for("the file changed on disk")
            assert draft.read_text() == "external edit\n"
            terminal.wait_for("unsaved_▏draft_original")
            send(terminal, b"\x1bo")
            terminal.wait_for("Workbench · Sessions")
            send(terminal, b"\x1b")
            terminal.wait_for("h/l groups")
            terminal.finish()
            print("Workbench PTY PASS: create, folder browser, tree scrolling, edit, keyboard/mouse menu and tab picker, atomic save at 80x24, draft recovery and save-conflict protection")
            print("Live shell PASS: writer control, Actions prefix, focus switch and resume, literal Alt+Left and Ctrl+b, clean exit" if live
                  else "Live shell validation skipped; use --live-daemon")
        finally:
            if terminal is not None:
                terminal.cleanup()
                try:
                    os.close(terminal.master)
                except OSError:
                    pass
            if not live:
                subprocess.run(prefix + ["stop"], env=environment, check=True, capture_output=True)


if __name__ == "__main__":
    main()
