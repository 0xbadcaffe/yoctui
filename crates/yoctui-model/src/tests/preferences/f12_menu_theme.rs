use super::*;
use crate::{Action, Effect, update};

#[test]
fn f12_menu_theme_defaults_to_follow_and_persists_cycle_and_reset() {
    let mut app = App::new(10, 1024);
    app.theme = Theme::MatrixGreen;
    app.settings_selection = SETTINGS
        .iter()
        .position(|setting| *setting == Setting::MenuTheme)
        .unwrap();
    assert_eq!(
        app.preference_rows()[app.settings_selection].value,
        "Follow application"
    );
    assert_eq!(app.preferences.menu_theme, None);
    assert_eq!(
        update(&mut app, Action::ChangeSelectedSetting { backwards: true }),
        Some(Effect::PersistSettings)
    );
    assert_eq!(app.theme, Theme::MatrixGreen);
    assert_eq!(app.preferences.menu_theme, Some(Theme::HighContrast));
    let saved = toml::to_string(&app.effective_preferences()).unwrap();
    let restored: WorkbenchPreferences = toml::from_str(&saved).unwrap();
    assert_eq!(restored.menu_theme, Some(Theme::HighContrast));
    assert_eq!(
        update(&mut app, Action::ResetSelectedPreference),
        Some(Effect::PersistSettings)
    );
    assert_eq!(app.preferences.menu_theme, None);
    let legacy: WorkbenchPreferences = toml::from_str("theme = 'matrix-green'").unwrap();
    assert_eq!(legacy.menu_theme, None);
}
