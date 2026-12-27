# Hardware projects

Hardware → `p` opens Projects. `n` creates a project/subfolder; `a` imports without
moving or overwriting source files (256 MiB limit). Projects persist under
$XDG_DATA_HOME/yoctui/hardware-projects (default ~/.local/share/yoctui/hardware-projects).

Readable text of any extension uses the Vim-style editor; Ctrl+S saves with
conflict/permission checks (1 MiB limit). Unknown languages remain plain text.
Press Enter or `y` to preview a PDF or image here. Esc returns to the list.
In [PDF preview](user-guide.md#view-hardware-pdfs), `o` opens the desktop reader.
KiCad previews use `kicad-cli` and Poppler. For Altium or Xpedition, place a PDF
with the same base name alongside the schematic. Enter opens that export in
the preview pane. Press `e` to edit [readable source text](user-guide.md#view-and-edit-hardware-text-files).

`s` edits manual 0–100% Bootloader/Kernel/Device tree/Drivers/RootFS/Packages values.
Enter saves, Esc cancels. The overall bar averages these entries, not build progress.
