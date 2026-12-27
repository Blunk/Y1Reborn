//! Apps: other programs of the player (Y2Linux docs/planning/PROGRAMS-PLAN.md), which the platform
//! installs, opens and removes. One program is in front: Reborn ends when an app opens and starts
//! again after it.

/// One program that is not Reborn.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct App {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    /// It can be started instead of Reborn.
    pub home: bool,
    /// Installed by the owner (one of the system can't be removed).
    pub removable: bool,
    /// On a storage, ready to install from this folder.
    pub from: Option<String>,
    /// The storage it is on ("SD Card").
    pub storage: &'static str,
    /// The version installed now, for one on a storage.
    pub installed: Option<String>,
}

/// What `y2-platform app list` tells.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Apps {
    pub apps: Vec<App>,
    /// Folders in Apps that can't be used: (folder, why).
    pub rejected: Vec<(String, String)>,
    /// The home that starts with the player, when it is not Reborn.
    pub other_home: Option<String>,
    /// The name of the last program that ended by itself with an error.
    pub failed: Option<String>,
}

impl Apps {
    /// Something to show on the Apps page.
    pub fn any(&self) -> bool {
        !self.apps.is_empty() || !self.rejected.is_empty()
    }
    pub fn installed(&self, id: &str) -> Option<&App> {
        self.apps.iter().find(|a| a.from.is_none() && a.id == id)
    }
    pub fn offered(&self, from: &str) -> Option<&App> {
        self.apps.iter().find(|a| a.from.as_deref() == Some(from))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AppRequest {
    Open(String),
    /// From its folder on a storage.
    Install(String),
    /// With everything it saved.
    Remove(String),
    /// Start this home with the player from now on.
    Home(String),
}
