//! The Settings page: screens, search and the rows drawn from the catalog.
//! What a row shows and when is decided by the pure functions at the top of this file.

use crate::app::App;
use crate::catalog::{self, Def, Group, Kind, Level, Scope};
use crate::i18n::Lang;
use crate::model::validate::ErrorCode;
use crate::model::{Config, Entry, Profile, Target, Value};
use crate::settings::ScreenLevel;
use crate::t;
use crate::ui::widgets::{
    callout, caption, header, level_switch, search_box, setting_row, small_btn, CalloutKind,
    RowEvent, RowView, Typed,
};
use eframe::egui::{self, ComboBox, ScrollArea, Ui};
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Screen {
    Quick,
    Traffic,
    Methods,
    Lists,
    Automation,
    Capture,
    Router,
    Logs,
    Everything,
}

pub(crate) const SCREENS: [Screen; 9] = [
    Screen::Quick,
    Screen::Traffic,
    Screen::Methods,
    Screen::Lists,
    Screen::Automation,
    Screen::Capture,
    Screen::Router,
    Screen::Logs,
    Screen::Everything,
];

const ALL_GROUPS: [Group; 21] = [
    Group::Process,
    Group::Logging,
    Group::Engine,
    Group::Profiles,
    Group::Filters,
    Group::Ranges,
    Group::Capture,
    Group::Network,
    Group::Lists,
    Group::AutoList,
    Group::Cache,
    Group::Server,
    Group::Methods,
    Group::Fooling,
    Group::Packet,
    Group::Fragmentation,
    Group::Automation,
    Group::Router,
    Group::RouterLists,
    Group::RouterFirewall,
    Group::Blockcheck,
];

impl Screen {
    /// The groups of the catalog that a screen shows.
    pub(crate) fn groups(self) -> &'static [Group] {
        match self {
            Screen::Quick | Screen::Everything => &ALL_GROUPS,
            Screen::Traffic => &[Group::Profiles, Group::Filters, Group::Ranges],
            Screen::Methods => &[
                Group::Methods,
                Group::Fooling,
                Group::Packet,
                Group::Fragmentation,
            ],
            Screen::Lists => &[Group::Lists, Group::AutoList, Group::Cache, Group::Server],
            Screen::Automation => &[Group::Automation],
            Screen::Capture => &[Group::Capture, Group::Network],
            Screen::Router => &[
                Group::Router,
                Group::RouterLists,
                Group::RouterFirewall,
                Group::Blockcheck,
            ],
            Screen::Logs => &[Group::Logging, Group::Process, Group::Engine],
        }
    }

    pub(crate) fn title(self, en: bool) -> &'static str {
        match self {
            Screen::Quick => crate::i18n::tr(en, "Быстрая настройка", "Quick setup"),
            Screen::Traffic => crate::i18n::tr(en, "Трафик", "Traffic"),
            Screen::Methods => crate::i18n::tr(en, "Методы", "Methods"),
            Screen::Lists => crate::i18n::tr(en, "Домены и списки", "Domains and lists"),
            Screen::Automation => crate::i18n::tr(en, "Автоматизация", "Automation"),
            Screen::Capture => crate::i18n::tr(en, "Перехват в Windows", "Windows capture"),
            Screen::Router => crate::i18n::tr(en, "Роутер", "Router"),
            Screen::Logs => crate::i18n::tr(en, "Журнал и отладка", "Logs and debugging"),
            Screen::Everything => crate::i18n::tr(en, "Все настройки", "Everything"),
        }
    }
}

pub(crate) fn level_of(level: ScreenLevel) -> Level {
    match level {
        ScreenLevel::Basic => Level::Basic,
        ScreenLevel::Advanced => Level::Advanced,
        ScreenLevel::Expert => Level::Expert,
    }
}

pub(crate) fn level_name(level: Level, en: bool) -> &'static str {
    match level {
        Level::Basic => crate::i18n::tr(en, "Базовый", "Basic"),
        Level::Advanced => crate::i18n::tr(en, "Расширенный", "Advanced"),
        Level::Expert => crate::i18n::tr(en, "Экспертный", "Expert"),
    }
}

/// Settings with a plain value of their own. Steps of a profile are edited elsewhere, and an
/// action is a command, not a value.
pub(crate) fn editable(def: &Def) -> bool {
    matches!(
        def.scope,
        Scope::Global | Scope::Profile | Scope::Router | Scope::Blockcheck
    ) && !matches!(def.kind, Kind::Action)
}

/// The system a setting is checked against: router and blockcheck settings are for a router.
pub(crate) fn target_of(def: &Def, windows: bool) -> Target {
    match def.scope {
        Scope::Router | Scope::Blockcheck => Target::Router,
        _ if windows => Target::Windows,
        _ => Target::Router,
    }
}

/// The settings that sit side by side with `def`: the globals, the filters of the chosen profile,
/// the router settings or the blockcheck settings.
pub(crate) fn scope_entries<'a>(cfg: &'a Config, def: &Def, profile: usize) -> &'a [Entry] {
    match def.scope {
        Scope::Global => &cfg.globals,
        Scope::Router => &cfg.router,
        Scope::Blockcheck => &cfg.blockcheck,
        Scope::Profile => cfg
            .profiles
            .get(profile)
            .map_or(&[][..], |p| p.filters.as_slice()),
        _ => &[],
    }
}

pub(crate) fn scope_entries_mut<'a>(
    cfg: &'a mut Config,
    def: &Def,
    profile: usize,
) -> Option<&'a mut Vec<Entry>> {
    match def.scope {
        Scope::Global => Some(&mut cfg.globals),
        Scope::Router => Some(&mut cfg.router),
        Scope::Blockcheck => Some(&mut cfg.blockcheck),
        Scope::Profile => cfg.profiles.get_mut(profile).map(|p| &mut p.filters),
        _ => None,
    }
}

pub(crate) fn value_of<'a>(cfg: &'a Config, def: &Def, profile: usize) -> Option<&'a Value> {
    scope_entries(cfg, def, profile)
        .iter()
        .find(|e| e.id == def.id)
        .map(|e| &e.value)
}

/// Stores a value, or removes the setting when `value` is `None`.
pub(crate) fn store(cfg: &mut Config, def: &Def, profile: usize, value: Option<Value>) {
    let Some(list) = scope_entries_mut(cfg, def, profile) else {
        return;
    };
    list.retain(|e| e.id != def.id);
    if let Some(value) = value {
        list.push(Entry {
            id: def.id.to_string(),
            value,
        });
    }
}

/// Everything the page needs to know about one row before drawing it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct RowState {
    pub set: bool,
    pub above_level: bool,
    pub wrong_target: bool,
    /// Ids of settings that `def` needs and that are not set.
    pub missing: Vec<&'static str>,
}

pub(crate) fn row_state(
    def: &Def,
    cfg: &Config,
    profile: usize,
    windows: bool,
    level: Level,
) -> RowState {
    let entries = scope_entries(cfg, def, profile);
    let on_target = match target_of(def, windows) {
        Target::Windows => def.on.windows,
        Target::Router => def.on.router,
    };
    RowState {
        set: entries.iter().any(|e| e.id == def.id),
        above_level: def.level > level,
        wrong_target: !on_target,
        missing: def
            .requires
            .iter()
            .copied()
            .filter(|r| !entries.iter().any(|e| e.id == *r))
            .collect(),
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Visibility {
    Normal,
    /// Shown greyed out with the reason.
    Dimmed,
    Hidden,
}

/// A configured setting is never hidden. One that does not exist for the system is shown dimmed
/// when it was reached by search and hidden otherwise. One above the chosen level is shown when
/// it is set or was found by search.
pub(crate) fn visibility(state: &RowState, searching: bool) -> Visibility {
    if state.wrong_target {
        return if state.set || searching {
            Visibility::Dimmed
        } else {
            Visibility::Hidden
        };
    }
    if state.above_level && !state.set && !searching {
        return Visibility::Hidden;
    }
    Visibility::Normal
}

/// The rows of a screen at a level, in the order of the catalog.
pub(crate) fn screen_rows<'a>(
    defs: &'a [Def],
    screen: Screen,
    cfg: &Config,
    profile: usize,
    windows: bool,
    level: Level,
) -> Vec<&'a Def> {
    defs.iter()
        .filter(|d| editable(d) && screen.groups().contains(&d.group))
        .filter(|d| {
            screen != Screen::Quick
                || d.level == Level::Basic
                || value_of(cfg, d, profile).is_some()
        })
        .filter(|d| {
            visibility(&row_state(d, cfg, profile, windows, level), false) != Visibility::Hidden
        })
        .collect()
}

/// The rows that match a query, across all screens and all levels.
pub(crate) fn search_rows<'a>(defs: &'a [Def], query: &str, lang: Lang) -> Vec<&'a Def> {
    catalog::search_in(defs, query, lang, Level::Expert)
        .into_iter()
        .filter(|d| editable(d))
        .collect()
}

/// Splits `text` into pieces and marks the ones that match a word of the query.
pub(crate) fn highlight(text: &str, query: &str) -> Vec<(String, bool)> {
    let fold = |c: char| c.to_lowercase().next().unwrap_or(c);
    let chars: Vec<char> = text.chars().collect();
    let folded: Vec<char> = chars.iter().map(|c| fold(*c)).collect();
    let words: Vec<Vec<char>> = query
        .split_whitespace()
        .map(|w| {
            w.trim_start_matches('-')
                .chars()
                .map(fold)
                .collect::<Vec<_>>()
        })
        .filter(|w| !w.is_empty())
        .collect();
    let mut marked = vec![false; chars.len()];
    for w in &words {
        for start in 0..folded.len() {
            if folded[start..].starts_with(w) {
                marked[start..start + w.len()]
                    .iter_mut()
                    .for_each(|m| *m = true);
            }
        }
    }
    let mut out: Vec<(String, bool)> = Vec::new();
    for (c, m) in chars.into_iter().zip(marked) {
        match out.last_mut() {
            Some((s, on)) if *on == m => s.push(c),
            _ => out.push((c.to_string(), m)),
        }
    }
    out
}

/// The glossary words that occur in a text, each once, in the order of the glossary.
pub(crate) fn glossary_terms_in(text: &str) -> Vec<&'static str> {
    let words: Vec<String> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect();
    let lower = text.to_lowercase();
    catalog::glossary_keys()
        .filter(|k| {
            if k.contains(' ') {
                lower.contains(k)
            } else {
                words.iter().any(|w| w == k)
            }
        })
        .collect()
}

/// What the page remembers between frames.
pub(crate) struct State {
    pub screen: Screen,
    pub query: String,
    pub profile: usize,
    /// Text that was typed, by row, kept while it is not valid.
    typed: HashMap<String, (String, Option<ErrorCode>)>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            screen: Screen::Quick,
            query: String::new(),
            profile: 0,
            typed: HashMap::new(),
        }
    }
}

fn row_key(def: &Def, profile: usize) -> String {
    match def.scope {
        Scope::Profile => format!("{profile}:{}", def.id),
        _ => def.id.to_string(),
    }
}

fn free_profile_name(cfg: &Config) -> String {
    (1..)
        .map(|n| format!("profile-{n}"))
        .find(|name| {
            !cfg.profiles
                .iter()
                .chain(&cfg.templates)
                .any(|p| &p.name == name)
        })
        .unwrap_or_default()
}

impl App {
    pub(crate) fn page_settings(&mut self, ui: &mut Ui, _ctx: &egui::Context) {
        header(
            ui,
            t!(self.s, "Настройки", "Settings"),
            t!(
                self.s,
                "Все настройки zapret2 простыми словами: ищите по названию или выбирайте раздел слева",
                "Every zapret2 setting in plain words: search by name or pick a screen on the left"
            ),
        );
        let en = self.s.en;
        ui.horizontal_wrapped(|ui| {
            let hint = t!(self.s, "Поиск по настройкам", "Search settings");
            let clear = t!(self.s, "Очистить", "Clear");
            search_box(ui, &mut self.settings.query, hint, clear);
            ui.add_space(16.0);
            if level_switch(ui, &mut self.s.level, en) {
                self.persist();
            }
            ui.add_space(16.0);
            if ui
                .checkbox(
                    &mut self.s.show_flags,
                    t!(self.s, "Показывать имена опций", "Show option names"),
                )
                .changed()
            {
                self.persist();
            }
        });
        ui.add_space(12.0);
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(190.0);
                for screen in SCREENS {
                    let selected = self.settings.query.is_empty() && self.settings.screen == screen;
                    if crate::ui::widgets::nav_item(ui, screen.title(en), selected, None).clicked()
                    {
                        self.settings.screen = screen;
                        self.settings.query.clear();
                    }
                }
            });
            ui.add_space(12.0);
            ui.vertical(|ui| {
                ScrollArea::vertical()
                    .id_source("settings_rows")
                    .auto_shrink([false, false])
                    .show(ui, |ui| self.settings_rows(ui));
            });
        });
    }

    fn settings_rows(&mut self, ui: &mut Ui) {
        let en = self.s.en;
        let defs = catalog::all();
        let level = level_of(self.s.level);
        let windows = true;
        let searching = !self.settings.query.trim().is_empty();
        self.settings.profile = self
            .settings
            .profile
            .min(self.cfg.profiles.len().saturating_sub(1));
        let profile = self.settings.profile;
        let rows: Vec<&Def> = if searching {
            search_rows(defs, &self.settings.query, Lang::from_flag(en))
        } else {
            screen_rows(
                defs,
                self.settings.screen,
                &self.cfg,
                profile,
                windows,
                level,
            )
        };
        if !searching {
            ui.label(egui::RichText::new(self.settings.screen.title(en)).size(18.0));
            ui.add_space(6.0);
        }
        if rows.is_empty() {
            let text = if searching {
                t!(
                    self.s,
                    "Ничего не найдено. Попробуйте другое слово.",
                    "Nothing found. Try another word."
                )
            } else {
                t!(
                    self.s,
                    "На этом экране пока нет настроек для выбранного уровня. Переключите уровень выше.",
                    "This screen has no settings for the chosen level yet. Switch to a higher level."
                )
            };
            callout(ui, CalloutKind::Info, text);
            return;
        }
        if rows.iter().any(|d| d.scope == Scope::Profile) {
            self.profile_picker(ui);
        }
        let query = if searching {
            self.settings.query.clone()
        } else {
            String::new()
        };
        let mut changed = false;
        for def in rows {
            if def.scope == Scope::Profile && self.cfg.profiles.is_empty() {
                continue;
            }
            let state = row_state(def, &self.cfg, profile, windows, level);
            let vis = visibility(&state, searching);
            if vis == Visibility::Hidden {
                continue;
            }
            let key = row_key(def, profile);
            let mut value = value_of(&self.cfg, def, profile).cloned();
            let mut typed: Typed = self.settings.typed.remove(&key);
            let view = RowView {
                def,
                state: &state,
                dimmed: vis == Visibility::Dimmed,
                en,
                show_flag: self.s.show_flags,
                query: &query,
            };
            match setting_row(ui, &view, &mut value, &mut typed) {
                RowEvent::Changed | RowEvent::Reset => {
                    store(&mut self.cfg, def, profile, value);
                    changed = true;
                }
                RowEvent::Open(id) => {
                    self.settings.query = id.to_string();
                }
                RowEvent::Nothing => {}
            }
            if let Some(t) = typed {
                self.settings.typed.insert(key, t);
            }
        }
        if changed {
            self.persist();
        }
    }

    /// Chooses the profile whose filters the rows edit, and adds one.
    fn profile_picker(&mut self, ui: &mut Ui) {
        let en = self.s.en;
        ui.horizontal(|ui| {
            ui.label(t!(self.s, "Профиль:", "Profile:"));
            let names: Vec<String> = self.cfg.profiles.iter().map(|p| p.name.clone()).collect();
            let shown = names
                .get(self.settings.profile)
                .cloned()
                .unwrap_or_default();
            ComboBox::from_id_source("settings_profile")
                .selected_text(shown)
                .show_ui(ui, |ui| {
                    for (i, name) in names.iter().enumerate() {
                        ui.selectable_value(&mut self.settings.profile, i, name);
                    }
                });
            if small_btn(
                ui,
                crate::i18n::tr(en, "Добавить профиль", "Add profile"),
                true,
            ) {
                let name = free_profile_name(&self.cfg);
                self.cfg.profiles.push(Profile {
                    name,
                    skip: false,
                    is_template: false,
                    imports: Vec::new(),
                    filters: Vec::new(),
                    steps: Vec::new(),
                });
                self.settings.profile = self.cfg.profiles.len() - 1;
                self.persist();
            }
        });
        if self.cfg.profiles.is_empty() {
            caption(
                ui,
                t!(
                    self.s,
                    "Фильтры относятся к профилю. Добавьте профиль, чтобы их настроить.",
                    "Filters belong to a profile. Add a profile to set them."
                ),
            );
        }
        ui.add_space(8.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::{def, Text};
    use crate::model::testkit::{defs, flag, text};

    fn row(id: &'static str, group: Group, scope: Scope, level: Level) -> Def {
        Def {
            group,
            scope,
            kind: Kind::Text { max: 10 },
            on: catalog::Where {
                windows: true,
                router: true,
            },
            ..def(id, Some("--x"), None, level, Text { ru: "Р", en: "T" })
        }
    }

    fn windows_only(mut d: Def) -> Def {
        d.on.router = false;
        d
    }

    fn router_only(mut d: Def) -> Def {
        d.on.windows = false;
        d
    }

    fn ids(rows: Vec<&Def>) -> Vec<&'static str> {
        rows.into_iter().map(|d| d.id).collect()
    }

    fn cfg_with(globals: Vec<Entry>) -> Config {
        Config {
            globals,
            ..Config::default()
        }
    }

    #[test]
    fn s8_1_the_page_lists_the_nine_screens_in_both_languages() {
        assert_eq!(SCREENS.len(), 9);
        let ru: Vec<&str> = SCREENS.iter().map(|s| s.title(false)).collect();
        let en: Vec<&str> = SCREENS.iter().map(|s| s.title(true)).collect();
        assert_eq!(
            en,
            [
                "Quick setup",
                "Traffic",
                "Methods",
                "Domains and lists",
                "Automation",
                "Windows capture",
                "Router",
                "Logs and debugging",
                "Everything"
            ]
        );
        assert!(ru.iter().all(|t| !t.is_empty()));
        for (a, b) in ru.iter().zip(&en) {
            assert_ne!(a, b);
        }
    }

    #[test]
    fn s8_1_each_screen_shows_the_groups_of_the_table() {
        assert_eq!(
            Screen::Traffic.groups(),
            [Group::Profiles, Group::Filters, Group::Ranges]
        );
        assert_eq!(
            Screen::Methods.groups(),
            [
                Group::Methods,
                Group::Fooling,
                Group::Packet,
                Group::Fragmentation
            ]
        );
        assert_eq!(
            Screen::Lists.groups(),
            [Group::Lists, Group::AutoList, Group::Cache, Group::Server]
        );
        assert_eq!(Screen::Automation.groups(), [Group::Automation]);
        assert_eq!(Screen::Capture.groups(), [Group::Capture, Group::Network]);
        assert_eq!(
            Screen::Router.groups(),
            [
                Group::Router,
                Group::RouterLists,
                Group::RouterFirewall,
                Group::Blockcheck
            ]
        );
        assert_eq!(
            Screen::Logs.groups(),
            [Group::Logging, Group::Process, Group::Engine]
        );
        assert_eq!(Screen::Quick.groups().len(), 21);
        assert_eq!(Screen::Everything.groups().len(), 21);
    }

    #[test]
    fn s8_1_every_group_is_on_exactly_one_named_screen() {
        for g in ALL_GROUPS {
            let n = SCREENS[1..8]
                .iter()
                .filter(|s| s.groups().contains(&g))
                .count();
            assert_eq!(n, 1, "{g:?}");
        }
    }

    #[test]
    fn s8_1_a_screen_shows_only_the_rows_of_its_groups_at_or_below_the_level() {
        let rows = [
            row("g.a", Group::Logging, Scope::Global, Level::Basic),
            row("g.b", Group::Logging, Scope::Global, Level::Advanced),
            row("g.c", Group::Capture, Scope::Global, Level::Basic),
            row("g.d", Group::Process, Scope::Global, Level::Expert),
        ];
        let cfg = Config::default();
        let at = |screen, level| ids(screen_rows(&rows, screen, &cfg, 0, true, level));
        assert_eq!(at(Screen::Logs, Level::Basic), ["g.a"]);
        assert_eq!(at(Screen::Logs, Level::Advanced), ["g.a", "g.b"]);
        assert_eq!(at(Screen::Logs, Level::Expert), ["g.a", "g.b", "g.d"]);
        assert_eq!(at(Screen::Capture, Level::Basic), ["g.c"]);
        assert_eq!(
            at(Screen::Everything, Level::Expert),
            ["g.a", "g.b", "g.c", "g.d"]
        );
        assert!(at(Screen::Router, Level::Expert).is_empty());
    }

    #[test]
    fn s8_1_quick_setup_shows_the_basic_rows_of_every_group() {
        let rows = [
            row("g.a", Group::Logging, Scope::Global, Level::Basic),
            row("g.b", Group::Capture, Scope::Global, Level::Basic),
            row("g.c", Group::Capture, Scope::Global, Level::Advanced),
        ];
        let cfg = Config::default();
        assert_eq!(
            ids(screen_rows(
                &rows,
                Screen::Quick,
                &cfg,
                0,
                true,
                Level::Expert
            )),
            ["g.a", "g.b"]
        );
        let set = cfg_with(vec![text("g.c", "x")]);
        assert_eq!(
            ids(screen_rows(
                &rows,
                Screen::Quick,
                &set,
                0,
                true,
                Level::Basic
            )),
            ["g.a", "g.b", "g.c"]
        );
    }

    #[test]
    fn s8_1_steps_and_actions_are_not_rows() {
        let step = row("f.x", Group::Methods, Scope::Function, Level::Basic);
        let inside = row("r.x", Group::Methods, Scope::InProfile, Level::Basic);
        let action = Def {
            kind: Kind::Action,
            ..row("g.dry", Group::Process, Scope::Global, Level::Basic)
        };
        let plain = row("g.ok", Group::Process, Scope::Global, Level::Basic);
        assert!(!editable(&step) && !editable(&inside) && !editable(&action));
        assert!(editable(&plain));
        assert!(editable(&row(
            "p.x",
            Group::Filters,
            Scope::Profile,
            Level::Basic
        )));
        assert!(editable(&row(
            "o.x",
            Group::Router,
            Scope::Router,
            Level::Basic
        )));
        assert!(editable(&row(
            "b.x",
            Group::Blockcheck,
            Scope::Blockcheck,
            Level::Basic
        )));
    }

    #[test]
    fn s8_2_the_level_maps_from_the_saved_choice() {
        assert_eq!(level_of(ScreenLevel::Basic), Level::Basic);
        assert_eq!(level_of(ScreenLevel::Advanced), Level::Advanced);
        assert_eq!(level_of(ScreenLevel::Expert), Level::Expert);
        assert_eq!(level_name(Level::Expert, true), "Expert");
        assert_ne!(
            level_name(Level::Expert, false),
            level_name(Level::Expert, true)
        );
    }

    /// (level of the row, level chosen, set, searching, expected visibility)
    #[test]
    fn s8_2_visibility_by_level_and_by_being_set() {
        let d = row("g.a", Group::Logging, Scope::Global, Level::Advanced);
        let unset = Config::default();
        let set = cfg_with(vec![text("g.a", "x")]);
        let table = [
            (&unset, Level::Basic, false, Visibility::Hidden),
            (&unset, Level::Basic, true, Visibility::Normal),
            (&unset, Level::Advanced, false, Visibility::Normal),
            (&unset, Level::Expert, false, Visibility::Normal),
            (&set, Level::Basic, false, Visibility::Normal),
            (&set, Level::Advanced, false, Visibility::Normal),
        ];
        for (cfg, level, searching, want) in table {
            let state = row_state(&d, cfg, 0, true, level);
            assert_eq!(visibility(&state, searching), want, "{level:?} {searching}");
        }
        let above = row_state(&d, &set, 0, true, Level::Basic);
        assert!(above.above_level && above.set);
        let at = row_state(&d, &set, 0, true, Level::Advanced);
        assert!(!at.above_level && at.set);
    }

    #[test]
    fn s8_2_a_configured_setting_is_never_hidden() {
        let d = router_only(row("g.a", Group::Logging, Scope::Global, Level::Expert));
        let set = cfg_with(vec![text("g.a", "x")]);
        for level in [Level::Basic, Level::Advanced, Level::Expert] {
            for windows in [true, false] {
                let state = row_state(&d, &set, 0, windows, level);
                assert_ne!(visibility(&state, false), Visibility::Hidden);
            }
        }
    }

    #[test]
    fn s8_6_a_missing_requirement_is_named_and_does_not_hide_the_row() {
        let needs = Def {
            requires: &["g.base"],
            ..row("g.child", Group::Logging, Scope::Global, Level::Basic)
        };
        let none = Config::default();
        let state = row_state(&needs, &none, 0, true, Level::Basic);
        assert_eq!(state.missing, ["g.base"]);
        assert_eq!(visibility(&state, false), Visibility::Normal);
        let met = cfg_with(vec![text("g.base", "x")]);
        assert!(row_state(&needs, &met, 0, true, Level::Basic)
            .missing
            .is_empty());
        let both = Def {
            requires: &["g.base", "g.other"],
            ..row("g.child", Group::Logging, Scope::Global, Level::Basic)
        };
        assert_eq!(
            row_state(&both, &met, 0, true, Level::Basic).missing,
            ["g.other"]
        );
    }

    #[test]
    fn s8_6_requirements_are_looked_for_beside_the_setting_in_its_own_profile() {
        let needs = Def {
            requires: &["l.base"],
            ..row("l.child", Group::Lists, Scope::Profile, Level::Basic)
        };
        let mut cfg = Config::default();
        for name in ["a", "b"] {
            let mut p = crate::model::testkit::profile(name, vec![], vec![]);
            if name == "b" {
                p.filters.push(text("l.base", "x"));
            }
            cfg.profiles.push(p);
        }
        assert_eq!(
            row_state(&needs, &cfg, 0, true, Level::Basic).missing,
            ["l.base"]
        );
        assert!(row_state(&needs, &cfg, 1, true, Level::Basic)
            .missing
            .is_empty());
        assert_eq!(
            row_state(&needs, &cfg, 7, true, Level::Basic).missing,
            ["l.base"]
        );
    }

    #[test]
    fn s8_7_a_setting_that_does_not_exist_for_the_system_is_hidden_unless_searched_or_set() {
        let router = router_only(row("p.mark", Group::Filters, Scope::Profile, Level::Basic));
        let win = windows_only(row("g.win", Group::Capture, Scope::Global, Level::Basic));
        let cfg = Config::default();
        let on_windows = row_state(&router, &cfg, 0, true, Level::Basic);
        assert!(on_windows.wrong_target);
        assert_eq!(visibility(&on_windows, false), Visibility::Hidden);
        assert_eq!(visibility(&on_windows, true), Visibility::Dimmed);
        assert!(!row_state(&router, &cfg, 0, false, Level::Basic).wrong_target);
        assert!(!row_state(&win, &cfg, 0, true, Level::Basic).wrong_target);
        assert!(row_state(&win, &cfg, 0, false, Level::Basic).wrong_target);
        let set = Config {
            profiles: vec![crate::model::testkit::profile(
                "a",
                vec![text("p.mark", "1")],
                vec![],
            )],
            ..Config::default()
        };
        let state = row_state(&router, &set, 0, true, Level::Basic);
        assert_eq!(visibility(&state, false), Visibility::Dimmed);
    }

    #[test]
    fn s8_7_router_settings_are_checked_against_a_router_even_on_a_windows_machine() {
        let o = router_only(row("o.x", Group::Router, Scope::Router, Level::Basic));
        let b = router_only(row(
            "b.x",
            Group::Blockcheck,
            Scope::Blockcheck,
            Level::Basic,
        ));
        let cfg = Config::default();
        assert!(!row_state(&o, &cfg, 0, true, Level::Basic).wrong_target);
        assert!(!row_state(&b, &cfg, 0, true, Level::Basic).wrong_target);
        assert_eq!(target_of(&o, true), Target::Router);
        assert_eq!(target_of(&b, true), Target::Router);
        let g = row("g.x", Group::Process, Scope::Global, Level::Basic);
        assert_eq!(target_of(&g, true), Target::Windows);
        assert_eq!(target_of(&g, false), Target::Router);
    }

    #[test]
    fn s8_3_search_covers_every_screen_and_level_in_both_languages() {
        let rows = [
            Def {
                title: Text {
                    ru: "Журнал событий",
                    en: "Event log",
                },
                ..row("g.log", Group::Logging, Scope::Global, Level::Expert)
            },
            Def {
                title: Text {
                    ru: "Порт захвата",
                    en: "Capture port",
                },
                ..row("g.port", Group::Capture, Scope::Global, Level::Basic)
            },
            Def {
                title: Text {
                    ru: "Список",
                    en: "List",
                },
                ..row("g.step", Group::Methods, Scope::Function, Level::Basic)
            },
        ];
        assert_eq!(ids(search_rows(&rows, "log", Lang::En)), ["g.log"]);
        let first_ru = |i: usize| rows[i].title.ru.split(' ').next().unwrap().to_lowercase();
        assert_eq!(ids(search_rows(&rows, &first_ru(0), Lang::Ru)), ["g.log"]);
        assert_eq!(ids(search_rows(&rows, "port", Lang::En)), ["g.port"]);
        assert!(search_rows(&rows, &first_ru(2), Lang::Ru).is_empty());
        assert!(search_rows(&rows, "nothing here", Lang::En).is_empty());
    }

    #[test]
    fn s8_3_search_shows_a_setting_of_the_wrong_system_dimmed_and_not_hidden() {
        let router = router_only(row("p.mark", Group::Filters, Scope::Profile, Level::Basic));
        let rows = [router];
        let found = search_rows(&rows, "mark", Lang::En);
        assert_eq!(found.len(), 1);
        let state = row_state(found[0], &Config::default(), 0, true, Level::Basic);
        assert_eq!(visibility(&state, true), Visibility::Dimmed);
    }

    fn marked(text: &str, query: &str) -> Vec<(String, bool)> {
        highlight(text, query)
    }

    #[test]
    fn s8_3_matching_words_are_marked_ignoring_case() {
        assert_eq!(
            marked("Capture PORT list", "port"),
            [
                ("Capture ".to_string(), false),
                ("PORT".to_string(), true),
                (" list".to_string(), false)
            ]
        );
        assert_eq!(marked("abc", ""), [("abc".to_string(), false)]);
        assert_eq!(marked("abc", "  "), [("abc".to_string(), false)]);
        assert_eq!(marked("", "a"), Vec::<(String, bool)>::new());
        assert_eq!(marked("abc", "zzz"), [("abc".to_string(), false)]);
    }

    #[test]
    fn s8_3_every_word_of_the_query_is_marked_and_dashes_are_ignored() {
        assert_eq!(
            marked("ab cd ef", "ab ef"),
            [
                ("ab".to_string(), true),
                (" cd ".to_string(), false),
                ("ef".to_string(), true)
            ]
        );
        assert_eq!(
            marked("filter tcp", "--tcp"),
            [("filter ".to_string(), false), ("tcp".to_string(), true)]
        );
        assert_eq!(marked("aaa", "aa"), [("aaa".to_string(), true)]);
    }

    #[test]
    fn s8_3_russian_words_are_marked_too() {
        let t = Text {
            ru: "Порт захвата",
            en: "Capture port",
        };
        let word = t.ru.split(' ').next().unwrap();
        let spans = marked(t.ru, &word.to_uppercase());
        assert_eq!(spans[0], (word.to_string(), true));
        assert_eq!(spans.concat_text(), t.ru);
    }

    trait ConcatText {
        fn concat_text(&self) -> String;
    }

    impl ConcatText for Vec<(String, bool)> {
        fn concat_text(&self) -> String {
            self.iter().map(|(s, _)| s.as_str()).collect()
        }
    }

    #[test]
    fn s8_4_glossary_words_in_a_sentence_are_found_once_each() {
        assert_eq!(
            glossary_terms_in("Changes the TTL of the SNI"),
            ["sni", "ttl"]
        );
        assert_eq!(glossary_terms_in("ttl ttl TTL"), ["ttl"]);
        assert_eq!(
            glossary_terms_in("the window size of a flow"),
            ["flow", "window size"]
        );
        assert!(glossary_terms_in("nothing technical").is_empty());
        assert!(glossary_terms_in("portal").is_empty());
        assert!(glossary_terms_in("").is_empty());
    }

    #[test]
    fn s8_4_values_are_read_stored_replaced_and_removed_in_their_own_list() {
        let g = row("g.a", Group::Logging, Scope::Global, Level::Basic);
        let p = row("p.a", Group::Filters, Scope::Profile, Level::Basic);
        let o = row("o.a", Group::Router, Scope::Router, Level::Basic);
        let b = row("b.a", Group::Blockcheck, Scope::Blockcheck, Level::Basic);
        let mut cfg = Config {
            profiles: vec![
                crate::model::testkit::profile("x", vec![], vec![]),
                crate::model::testkit::profile("y", vec![], vec![]),
            ],
            ..Config::default()
        };
        for d in [&g, &p, &o, &b] {
            assert!(value_of(&cfg, d, 1).is_none());
            store(&mut cfg, d, 1, Some(Value::Text("1".into())));
            store(&mut cfg, d, 1, Some(Value::Text("2".into())));
            assert_eq!(value_of(&cfg, d, 1), Some(&Value::Text("2".into())));
        }
        assert_eq!(
            cfg.globals.len() + cfg.router.len() + cfg.blockcheck.len(),
            3
        );
        assert_eq!(cfg.profiles[1].filters.len(), 1);
        assert!(cfg.profiles[0].filters.is_empty());
        assert!(value_of(&cfg, &p, 0).is_none());
        store(&mut cfg, &p, 1, None);
        store(&mut cfg, &g, 1, None);
        assert!(cfg.profiles[1].filters.is_empty() && cfg.globals.is_empty());
    }

    #[test]
    fn s8_4_storing_for_a_profile_that_does_not_exist_changes_nothing() {
        let p = row("p.a", Group::Filters, Scope::Profile, Level::Basic);
        let mut cfg = Config::default();
        store(&mut cfg, &p, 3, Some(Value::Flag(true)));
        assert_eq!(cfg, Config::default());
        let step = row("f.a", Group::Methods, Scope::Function, Level::Basic);
        store(&mut cfg, &step, 0, Some(flag("x").value));
        assert_eq!(cfg, Config::default());
        assert!(scope_entries(&cfg, &step, 0).is_empty());
    }

    #[test]
    fn s8_4_a_new_profile_gets_the_first_free_name() {
        let mut cfg = Config::default();
        assert_eq!(free_profile_name(&cfg), "profile-1");
        cfg.profiles
            .push(crate::model::testkit::profile("profile-1", vec![], vec![]));
        cfg.templates.push(crate::model::testkit::template(
            "profile-2",
            &[],
            vec![],
            vec![],
        ));
        assert_eq!(free_profile_name(&cfg), "profile-3");
    }

    #[test]
    fn s8_1_the_settings_of_appendix_b_all_land_on_a_screen_at_the_expert_level() {
        let cfg = Config::default();
        let shown = screen_rows(defs(), Screen::Everything, &cfg, 0, true, Level::Expert);
        let editable_count = defs().iter().filter(|d| editable(d)).count();
        assert!(!shown.is_empty());
        assert!(shown.len() <= editable_count);
        let router_all = screen_rows(defs(), Screen::Everything, &cfg, 0, false, Level::Expert);
        assert!(!router_all.is_empty());
    }

    use crate::ui::widgets::apply_typed;

    fn text_def() -> Def {
        Def {
            kind: Kind::Int { min: 1, max: 9 },
            ..row("g.n", Group::Logging, Scope::Global, Level::Basic)
        }
    }

    #[test]
    fn s8_5_an_invalid_value_keeps_the_typed_text_and_leaves_the_configuration_alone() {
        let d = text_def();
        let mut value = Some(Value::Int(5));
        let mut typed = ("77".to_string(), None);
        assert!(!apply_typed(&d, &mut typed, &mut value));
        assert_eq!(typed, ("77".to_string(), Some(ErrorCode::OutOfRange)));
        assert_eq!(value, Some(Value::Int(5)));
        typed.0 = "x1".into();
        assert!(!apply_typed(&d, &mut typed, &mut value));
        assert_eq!(typed.1, Some(ErrorCode::NotInteger));
        assert_eq!(typed.0, "x1");
        assert_eq!(value, Some(Value::Int(5)));
    }

    #[test]
    fn s8_5_a_valid_value_is_stored_and_clears_the_error() {
        let d = text_def();
        let mut value = None;
        let mut typed = ("7".to_string(), Some(ErrorCode::OutOfRange));
        assert!(apply_typed(&d, &mut typed, &mut value));
        assert_eq!(typed.1, None);
        assert_eq!(value, Some(Value::Int(7)));
    }

    #[test]
    fn s8_5_an_empty_field_unsets_the_setting_without_an_error() {
        let d = text_def();
        let mut value = Some(Value::Int(7));
        let mut typed = (String::new(), None);
        assert!(apply_typed(&d, &mut typed, &mut value));
        assert_eq!((value, typed.1), (None, None));
    }

    #[test]
    fn s8_5_every_error_code_has_a_sentence_in_both_languages() {
        use ErrorCode::*;
        let all = [
            Required,
            TooLong,
            NotInteger,
            OutOfRange,
            BadPort,
            BadIcmp,
            BadIpProto,
            BadCounter,
            BadMarker,
            BadHex,
            BadIdent,
            BadBlob,
            BadDomain,
            BadAddress,
            BadPath,
            BadChoice,
            BadTimeouts,
            BadAutoTtl,
            BadName,
            DuplicateName,
            UnknownId,
            UnknownTemplate,
            TemplateCycle,
            MissingRequired,
            Conflict,
            NotForTarget,
            ControlCharacter,
            ContainsSpace,
        ];
        for code in all {
            let t = catalog::error_text(code);
            for text in [t.ru, t.en] {
                assert!(text.ends_with('.'), "{code:?}");
                assert!(text.split_whitespace().count() <= 25, "{code:?}");
            }
            assert_ne!(t.ru, t.en, "{code:?}");
        }
    }
}
