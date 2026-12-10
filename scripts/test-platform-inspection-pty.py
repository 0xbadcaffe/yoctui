"""Exercise Kernel and U-Boot inspection with a real client and fixture daemon."""

import os
from pathlib import Path
import subprocess
import tempfile

from pty_acceptance import (
    binary_path,
    isolated_environment,
    snapshot_fixture,
    start_terminal,
)

root = Path(__file__).resolve().parents[1]
binary = binary_path(root)
bridge_fixture = root / "scripts/fixtures/bitbake-ipc-latency-bridge.py"
with tempfile.TemporaryDirectory(prefix="yoctui-platform-pty-") as tmp:
    scratch = Path(tmp)
    env = isolated_environment(scratch)
    build = Path(snapshot_fixture(scratch, root, env))
    source = scratch / "source"
    source.mkdir()
    (scratch / "oe-init-build-env").rename(source / "oe-init-build-env")
    env["YOCTUI_SOURCE_DIR"] = str(source)
    for component in ("fixture-kernel", "fixture-u-boot"):
        directory = build / component
        directory.mkdir()
        (directory / ".config").write_text("CONFIG_PLATFORM_TEST=y\n")
    bridge = scratch / "platform-bridge.py"
    bridge.write_text(
        "import os, time, importlib.util\nfrom pathlib import Path\n"
        f"spec = importlib.util.spec_from_file_location('fixture', {str(bridge_fixture)!r})\n"
        "fixture = importlib.util.module_from_spec(spec)\nspec.loader.exec_module(fixture)\n"
        """
original_handle = fixture.handle
cwd = Path.cwd()
def handle(message, correlation):
    kind, recipe = message["type"], message.get("recipe")
    if kind == "get_layer_relationships":
        (cwd / "layers-requested").touch()
        deadline = time.monotonic() + 30
        while not (cwd / "layers-released").exists() and time.monotonic() < deadline:
            time.sleep(0.025)
        fixture.emit({"type": "layer_relationships", "layers": [{
            "name": "fixture-layer", "priority": 5, "compatible": ["fixture"],
            "depends": [], "overlays": [], "appends": [],
        }]}, correlation)
        return True
    if not os.environ.get("YOCTUI_BRIDGE_FAST_RECIPE_INSPECTION"):
        return original_handle(message, correlation)
    if kind == "get_recipe_metadata":
        if recipe == "virtual/kernel":
            deadline = time.monotonic() + 30
            while not (cwd / "kernel-released").exists() and time.monotonic() < deadline:
                time.sleep(0.025)
        if recipe != "virtual/kernel" and (cwd / "firmware-fails").exists():
            fixture.emit({"type": "command_failed", "code": "fixture", "message": "fixture rejects bootloader metadata"}, correlation)
        else:
            fixture.emit({"type":"recipe_metadata","data":{"recipe":recipe,"tasks":[]}}, correlation)
        return True
    if kind == "get_variable":
        name = message["name"]
        if recipe is None:
            value = "u-boot-fixture" if name == "PREFERRED_PROVIDER_virtual/bootloader" else None
        else:
            directory = cwd / ("fixture-kernel" if recipe == "virtual/kernel" else "fixture-u-boot")
            value = str(directory / "recipe.bb") if name == "FILE" else str(directory)
            time.sleep(0.20)
        fixture.emit({"type": "variable","name":name,"recipe":recipe,"value":value}, correlation)
        return True
    return original_handle(message, correlation)
fixture.handle = handle
raise SystemExit(fixture.main())
"""
    )
    env["YOCTUI_BRIDGE_PATH"] = str(bridge)
    daemon = [binary, "--backend", "bridge", "--build-dir", str(build), "daemon"]
    started = subprocess.run(
        daemon + ["start"], env=env, capture_output=True, text=True, timeout=65
    )
    assert started.returncode == 0, started.stderr
    terminal = None
    evidence = root / "artifacts/release-quality/platform-inspection"
    evidence.mkdir(parents=True, exist_ok=True)
    try:
        terminal = start_terminal(
            root, env, 160, 48, "--backend", "bridge", "--build-dir", str(build)
        )
        terminal.dismiss_onboarding()

        def show(name):
            os.write(terminal.master, b"\x10")
            terminal.wait_for("Command Palette")
            os.write(terminal.master, name.encode())
            terminal.wait_for(name)
            os.write(terminal.master, b"\r")

        show("Open Kernel")
        terminal.wait_for("Resolving the provider recipe", absent="Command Palette")
        assert "2/6 steps complete" in terminal.screen.text()
        (evidence / "kernel-provider.txt").write_text(terminal.screen.text())
        show("Open U-Boot / BIOS")
        terminal.wait_for("Waiting for metadata access", absent="Command Palette")
        assert "0/6 steps complete" in terminal.screen.text()
        (evidence / "firmware-queued.txt").write_text(terminal.screen.text())
        # While the fixture holds BitBake's response, leave both workspaces
        # and verify that the same requests are still visible in Operations.
        os.write(terminal.master, b"\x1bOS")  # F4
        terminal.wait_for("Build Overview", absent="Waiting for metadata access")
        os.write(terminal.master, b"\x1b[<0;159;3M")  # Click the header progress
        terminal.wait_for("2 running")
        assert "Kernel inspection" in terminal.screen.text()
        assert "Firmware inspection" in terminal.screen.text()
        (evidence / "operations-elsewhere.txt").write_text(terminal.screen.text())
        (build / "kernel-released").touch()
        terminal.wait_for("Kernel inspection · Operation completed", timeout=18)
        terminal.wait_for("Firmware inspection · Operation completed", timeout=18)
        os.write(terminal.master, b"\x1b[21~")
        terminal.wait_for("Build Overview", absent="↑/↓ scroll · Esc close")
        show("Open U-Boot / BIOS")
        terminal.wait_for("fixture-u-boot/.config", timeout=18)
        show("Open Kernel")
        terminal.wait_for("fixture-kernel/.config", absent="Command Palette")
        (evidence / "kernel-loaded.txt").write_text(terminal.screen.text())
        show("Open U-Boot / BIOS")
        terminal.wait_for("fixture-u-boot/.config", absent="Command Palette")
        (build / "firmware-fails").touch()
        os.write(terminal.master, b"r")
        terminal.wait_for("Inspection failed. Press r to retry.")
        assert "fixture rejects bootloader metadata" in terminal.screen.text()
        (evidence / "firmware-failure.txt").write_text(terminal.screen.text())
        os.write(terminal.master, b"\x1b[21~")
        terminal.wait_for("Firmware inspection · Operation failed")
        os.write(terminal.master, b"\x1b[21~")
        terminal.wait_for("Inspection failed. Press r to retry.", absent="↑/↓ scroll · Esc close")
        (build / "firmware-fails").unlink()
        os.write(terminal.master, b"r")
        terminal.wait_for("fixture-u-boot/.config", timeout=18)

        show("Open Layers")
        terminal.wait_for("Active layer tree", absent="Command Palette")
        os.write(terminal.master, b"\x1br")  # Alt+r
        terminal.wait_for("Inspect layer relationships")
        os.write(terminal.master, b"\x1bOS")
        terminal.wait_for("Build Overview")
        (build / "layers-released").touch()
        os.write(terminal.master, b"\x1b[21~")
        terminal.wait_for("Inspect layer relationships · Operation completed", timeout=18)
        os.write(terminal.master, b"\x1b[21~")
        terminal.wait_for("Build Overview", absent="↑/↓ scroll · Esc close")
        assert (build / "layers-requested").is_file()
        show("Open Layer Relationships")
        terminal.wait_for("fixture-layer")
        terminal.finish()
        print(
            "Platform PTY passed: measured progress, off-screen completion, failure and retry."
        )
    finally:
        if terminal is not None:
            (evidence / "terminal.ansi").write_bytes(terminal.raw)
            terminal.cleanup()
            os.close(terminal.master)
        subprocess.run(
            daemon + ["stop"], env=env, check=True, capture_output=True, timeout=20
        )
