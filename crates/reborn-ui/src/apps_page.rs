//! Home > Apps: the installed apps, those on a storage ready to install, and each one's page.
//! Pages of `Screen::SettingsSystem` with a filter, so a saved session reads in older versions.
use crate::pages::{row, Page};
use crate::{RowKind, Ui};
use reborn_core::apps::{App, AppRequest, Apps};
use reborn_core::{AppModel, Effect, Screen};

/// The list's filter; an installed app's page adds ":id:<id>", one on a storage ":from:<folder>",
/// the question before removing ":remove:<id>".
pub(crate) const APPS: &str = "apps";
const INSTALLED: &str = "apps:id:";
const OFFERED: &str = "apps:from:";
const REMOVE: &str = "apps:remove:";

/// A filter of `Screen::SettingsSystem` that is one of these pages.
pub(crate) fn is_page(filter: &str) -> bool {
    filter == APPS || filter.starts_with("apps:")
}

pub(crate) fn title(m: &AppModel, filter: &str) -> String {
    of(m, filter).map_or_else(|| "Apps".into(), |app| app.name.clone())
}

fn apps(m: &AppModel) -> Option<&Apps> {
    m.platform.snapshot.apps.as_ref()
}

fn of<'a>(m: &'a AppModel, filter: &str) -> Option<&'a App> {
    let apps = apps(m)?;
    if let Some(from) = filter.strip_prefix(OFFERED) {
        return apps.offered(from);
    }
    let id = filter
        .strip_prefix(INSTALLED)
        .or_else(|| filter.strip_prefix(REMOVE))?;
    apps.installed(id)
}

pub(crate) fn page(m: &AppModel) -> Page {
    let filter = m.navigation.filter.as_str();
    let mut page = match of(m, filter) {
        Some(app) if filter.starts_with(REMOVE) => Page::hero(
            format!("Remove {}?", app.name),
            "Everything it saved on the player is removed too.",
        )
        .with_rows(vec![row("Remove", &format!("app_remove:{}", app.id), "")]),
        Some(app) => about(app),
        // The list, also for an app that is gone.
        None => list(m),
    };
    if m.platform.apps_busy {
        page.rows.iter_mut().for_each(|r| r.enabled = false);
        page.status = Some("One moment…".into());
    }
    page
}

fn list(m: &AppModel) -> Page {
    let Some(apps) = apps(m).filter(|a| a.any()) else {
        return Page::hero(
            "No Apps Yet",
            "Copy an app's folder into Apps on Internal Storage or the SD card.",
        );
    };
    let mut rows = Vec::new();
    if apps.other_home.is_some() {
        rows.push(row("Always Start Reborn", "app_home:reborn", ""));
    }
    rows.extend(apps.apps.iter().map(|app| {
        let (key, note) = match (&app.from, &app.installed) {
            (None, _) => (format!("{INSTALLED}{}", app.id), String::new()),
            (Some(from), Some(_)) => (format!("{OFFERED}{from}"), "Update".into()),
            (Some(from), None) => (format!("{OFFERED}{from}"), format!("On {}", app.storage)),
        };
        row(&app.name, &key, note).with_kind(RowKind::Chevron)
    }));
    rows.extend(apps.rejected.iter().map(|(folder, why)| {
        let mut row = row(folder, "app_rejected", format!("Can't be used · {why}"));
        row.enabled = false;
        row
    }));
    let mut page = Page::rows(rows);
    page.status = apps
        .failed
        .as_ref()
        .map(|name| format!("{name} stopped by itself the last time."));
    page
}

/// What an app is, and what can be done with it.
fn about(app: &App) -> Page {
    let version = format!("Version {}", app.version);
    let body = if app.description.is_empty() {
        version
    } else {
        format!("{} · {version}", app.description)
    };
    let mut rows = Vec::new();
    if let Some(from) = &app.from {
        let verb = if app.installed.is_some() {
            "Update"
        } else {
            "Install"
        };
        rows.push(row(verb, &format!("app_install:{from}"), ""));
    } else {
        rows.push(if app.home {
            row("Start with the Player", &format!("app_home:{}", app.id), "")
        } else {
            row("Open", &format!("app_open:{}", app.id), "")
        });
        if app.removable {
            rows.push(
                row("Remove", &format!("{REMOVE}{}", app.id), "").with_kind(RowKind::Chevron),
            );
        }
    }
    let mut page = Page::hero(&app.name, body).with_rows(rows);
    page.status = Some(
        match (&app.from, app.home) {
            (Some(_), _) => "An app can use everything on the player. Install only what you trust.",
            (None, true) => "Replaces Reborn. Hold Back while the player starts to return.",
            (None, false) => "Music stops while it is open. Hold Back to return to Reborn.",
        }
        .into(),
    );
    page
}

impl Ui {
    /// A row of these pages was chosen; `None`: the key is another page's.
    pub(crate) fn select_app(&mut self, m: &mut AppModel, key: &str) -> Option<Effect> {
        if is_page(key) {
            Self::go(m, Screen::SettingsSystem, key);
            return Some(Effect::None);
        }
        let (action, target) = key.strip_prefix("app_")?.split_once(':')?;
        let target = target.to_owned();
        let request = match action {
            "open" => AppRequest::Open(target),
            "install" => AppRequest::Install(target),
            "remove" => AppRequest::Remove(target),
            "home" => AppRequest::Home(target),
            _ => return None,
        };
        // Its page is about to change or go: back to the list.
        if !matches!(request, AppRequest::Open(_)) {
            while m.navigation.filter != APPS && !m.navigation.history.is_empty() {
                Self::back(m);
            }
        }
        Some(Effect::Apps(request))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use reborn_core::Action;

    fn model() -> AppModel {
        let app = |id: &str, home, from: Option<&str>| App {
            id: id.into(),
            name: id.to_uppercase(),
            version: "1".into(),
            home,
            removable: from.is_none(),
            from: from.map(str::to_owned),
            storage: "SD Card",
            ..App::default()
        };
        let mut m = AppModel::default();
        m.platform.snapshot.apps = Some(Apps {
            apps: vec![
                app("hello", false, None),
                app("shell", true, None),
                app("maps", false, Some("/media/sd/Apps/maps")),
            ],
            ..Apps::default()
        });
        m
    }

    fn select(ui: &mut Ui, m: &mut AppModel, key: &str) -> Effect {
        let rows = ui.rows(m, &[]);
        m.navigation.focus = rows
            .iter()
            .position(|r| r.key == key)
            .unwrap_or_else(|| panic!("{key} not in {rows:?}"));
        ui.model_action(m, Action::Select)
    }

    #[test]
    fn apps_stand_on_home_once_there_is_one_and_open_install_and_go() {
        let (mut ui, mut m) = (Ui::default(), model());
        assert!(!ui
            .rows(&AppModel::default(), &[])
            .iter()
            .any(|r| r.key == APPS));
        select(&mut ui, &mut m, APPS);
        assert_eq!(crate::screens::screen_title(&m), "Apps");
        select(&mut ui, &mut m, "apps:id:hello");
        assert_eq!(
            select(&mut ui, &mut m, "app_open:hello"),
            Effect::Apps(AppRequest::Open("hello".into()))
        );
        select(&mut ui, &mut m, "apps:remove:hello");
        assert_eq!(
            select(&mut ui, &mut m, "app_remove:hello"),
            Effect::Apps(AppRequest::Remove("hello".into()))
        );
        assert_eq!(m.navigation.filter, APPS, "back on the list");
        select(&mut ui, &mut m, "apps:from:/media/sd/Apps/maps");
        assert_eq!(
            select(&mut ui, &mut m, "app_install:/media/sd/Apps/maps"),
            Effect::Apps(AppRequest::Install("/media/sd/Apps/maps".into()))
        );
        select(&mut ui, &mut m, "apps:id:shell");
        assert_eq!(
            select(&mut ui, &mut m, "app_home:shell"),
            Effect::Apps(AppRequest::Home("shell".into()))
        );
    }

    #[test]
    fn nothing_can_be_pressed_while_the_platform_works() {
        let mut m = model();
        m.screen = Screen::SettingsSystem;
        m.navigation.filter = APPS.into();
        m.platform.apps_busy = true;
        assert!(page(&m).rows.iter().all(|r| !r.enabled));
    }
}
