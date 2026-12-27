use super::*;

pub(super) fn tone(p: ThemePalette, group: usize) -> Color {
    match group {
        0 => p.informational,
        1 => p.accent,
        2 => p.warning,
        3 => p.success,
        _ => p.focused_border,
    }
}

// Only replace the positive availability marker. A limited or unavailable
// destination must always retain its explicit status, even without color.
pub(super) fn glyph(destination: WorkspaceDestination, screen: Screen) -> &'static str {
    use WorkspaceDestination::*;
    match destination {
        Dashboard if screen == Screen::Insights => "▥",
        Dashboard => "◈",
        Tasks => "≡",
        Layers => "▱",
        Recipes => "λ",
        Packages => "▦",
        Images => "◩",
        Hardware => "▣",
        Kernel => "◎",
        Firmware => "◇",
        Sdk => "⊞",
        Workbench => "▤",
        BuildPerformance => "↗",
        Logs => "≣",
        Errors => "△",
        Configuration => "≔",
        Dependencies => "⊶",
        BuildDirectory => "⊟",
        Testing => "▷",
        Security => "◊",
        Qa => "✓",
        RawMode => "⌘",
        TerminalSessions => "❯",
        Devtool => "∆",
        QemuWic => "▸",
        Maintenance => "✧",
        BuildEnvironment => "⊕",
        Compatibility => "≈",
        Daemons => "⊙",
        DiffTool => "±",
        GitUi => "⋔",
        Settings => "⚙",
        _ => "▱",
    }
}
