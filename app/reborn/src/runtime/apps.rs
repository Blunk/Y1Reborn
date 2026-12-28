//! Apps: the platform installs, opens and removes them; each request runs on its own thread.
use crate::*;
use reborn_core::apps::{AppRequest, Apps};
use std::sync::mpsc::{sync_channel, Receiver};

/// How a request went (`None`: only the list was asked for), and the apps there are after it.
pub(crate) type AppReply = Receiver<(Option<(AppRequest, Result<(), String>)>, Option<Apps>)>;

/// The apps at the start, before the first platform observation: Home shows its Apps row at once.
pub(crate) fn list_apps() -> AppReply {
    let (tx, rx) = sync_channel(1);
    let _ = thread::Builder::new().name("apps".into()).spawn(move || {
        let _ = tx.send((None, client::apps()));
    });
    rx
}

impl Runtime {
    pub(crate) fn apps_request(&mut self, request: AppRequest) -> Result<(), String> {
        match &request {
            AppRequest::Store => return self.open_app_store(),
            AppRequest::Get(id) => return self.get_app(id.clone()),
            AppRequest::Cancel => {
                self.cancel_app();
                return Ok(());
            }
            AppRequest::Open(id) => {
                if let Some(why) = self.app_taken_back(id) {
                    return Err(format!("Taken back from the store: {why}"));
                }
            }
            _ => {}
        }
        // One download or installation at a time.
        if self.model.platform.apps_busy || self.app_store.busy() {
            return Err("Try again in a moment.".into());
        }
        // An app starts with everything saved: Reborn is told to end when it opens.
        self.checkpoint();
        let (tx, rx) = sync_channel(1);
        thread::Builder::new()
            .name("apps".into())
            .spawn(move || {
                let result = client::app_request(&request);
                let _ = tx.send((Some((request, result)), client::apps()));
            })
            .map_err(|e| e.to_string())?;
        self.apps_reply = Some(rx);
        self.model.platform.apps_busy = true;
        Ok(())
    }

    pub(crate) fn poll_apps(&mut self) {
        let Some((done, apps)) = self.apps_reply.as_ref().and_then(|r| r.try_recv().ok()) else {
            return;
        };
        self.apps_reply = None;
        self.dirty.mark_render();
        let platform = &mut self.model.platform;
        platform.snapshot.apps = apps.or(platform.snapshot.apps.take());
        let Some((request, result)) = done else {
            return;
        };
        platform.apps_busy = false;
        match result {
            Ok(()) => match request {
                AppRequest::Install(_) => self.ui.flash("Installed"),
                AppRequest::Remove(_) => self.ui.flash("Removed"),
                AppRequest::Open(_)
                | AppRequest::Home(_)
                | AppRequest::Store
                | AppRequest::Get(_)
                | AppRequest::Cancel => {}
            },
            Err(why) => self.ui.flash(why),
        }
    }
}
