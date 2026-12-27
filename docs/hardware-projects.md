# Hardware projects

Hardware → `p` opens Projects. `n` creates a project/subfolder; `a` imports without
moving or overwriting source files (256 MiB limit). Projects persist under
$XDG_DATA_HOME/yoctui/hardware-projects (default ~/.local/share/yoctui/hardware-projects).

Readable text of any extension uses the Vim-style editor; Ctrl+S saves with
conflict/permission checks (1 MiB limit). Unknown languages remain plain text.
Press `y` on a PDF or image for a Yazi preview in the terminal. Press `q` to return.
Press Enter on a PDF to open it in your [desktop reader](user-guide.md#view-hardware-pdfs).
KiCad previews use `kicad-cli` and Poppler. For Altium or Xpedition, place a PDF
with the same base name alongside the schematic. Enter opens that export in
the desktop reader. Press `e` to edit [readable source text](user-guide.md#view-and-edit-hardware-text-files).

`s` edits manual 0–100% Bootloader/Kernel/Device tree/Drivers/RootFS/Packages values.
Enter saves, Esc cancels. The overall bar averages these entries, not build progress.
