//! Who's who, for a report of a problem (`report`): the computers with all the
//! names they go by, what they run and how they're connected.
//!
//! All of it is answered from memory. A snapshot and History look on the disk
//! whether files are still there, and a drive that doesn't answer is just when
//! somebody wants to report something.

use std::time::Duration;

use super::{Cmd, Core, Node};
use crate::in_time::within;
use crate::model::DeviceId;
use crate::net::link::Link;
use crate::proto::ItemKind;
use crate::report::{Machine, Reach, Report, Told, Who};

/// A core that takes longer than this to answer is stuck: the report is
/// written without the computers then.
const ANSWERS_WITHIN: Duration = Duration::from_secs(5);
/// What another computer says of itself is a version, no essay
const LONGEST: usize = 100;

impl Core {
    /// The text of a report, made now. `about`: what Ithmo filled in, which
    /// `what` begins with unless somebody changed it. `log`: the technical log
    /// as it is (or why it can't be read); None when the person left it out.
    pub async fn report(
        &self,
        what: &str,
        about: &str,
        log: Option<Result<String, String>>,
        utc_offset_min: i32,
    ) -> crate::Result<String> {
        let who = within(ANSWERS_WITHIN, self.call(Cmd::Who)).await.and_then(Result::ok);
        let report = Report {
            what: what.to_owned(),
            about: about.to_owned(),
            who,
            user: dirs::home_dir().and_then(|h| Some(h.file_name()?.to_string_lossy().into_owned())),
            log,
            at_ms: crate::util::now_ms(),
            utc_offset_min,
        };
        // (a second of work for a long log: not where the transfers run)
        tokio::task::spawn_blocking(move || report.text()).await.map_err(|e| crate::Error::Io(std::io::Error::other(e)))
    }
}

impl Node {
    pub(super) fn who(&self) -> Who {
        let told = |version: &str| Some(Told { version: version.to_owned(), earlier: false });
        let mut computers = vec![Machine {
            names: vec![self.store.settings().device_name.clone()],
            os: crate::model::Os::current(),
            kind: Some(self.form().kind),
            app: told(&self.cfg.app_version),
            system: told(&self.os_version),
            reach: Reach::This,
        }];
        let mut others = Vec::new();
        for t in self.store.peers() {
            if !t.trusted {
                others.push(t.name.clone());
                continue;
            }
            // What it's called here first; then what it calls itself, in this run and in the hello
            // of each of its links (which keeps the name it had then); then what History has it as
            let seen = self.peers.get(&t.id);
            let mut names = vec![t.name.clone()];
            names.extend(seen.map(|p| p.name.clone()));
            names
                .extend(self.links.values().filter(|l| l.info().hello.id == t.id).map(|l| l.info().hello.name.clone()));
            names.extend(self.history.entries().iter().filter(|e| e.peer == t.id).map(|e| e.peer_name.clone()));
            let latest = |now: Option<&String>, before: &Option<String>| {
                let (version, earlier) = now.map(|v| (v, false)).or(before.as_ref().map(|v| (v, true)))?;
                Some(Told { version: version.clone(), earlier })
            };
            computers.push(Machine {
                names,
                os: seen.map_or(t.os, |p| p.os),
                kind: seen.and_then(|p| p.kind).or(t.kind),
                app: latest(seen.and_then(|p| p.their_app.as_ref()), &t.app),
                system: latest(seen.and_then(|p| p.system.as_ref()), &t.system),
                reach: match self.link_for(&t.id).filter(|_| self.online(&t.id)) {
                    Some(l) => Reach::Over(self.link_kind(&l.info().remote, Some(l.info().local.ip()), None).shown()),
                    None if t.disconnected => Reach::LetGo,
                    None => Reach::Away,
                },
            });
        }
        let paired = |id: &DeviceId| self.store.peer(id).is_some_and(|t| t.trusted);
        others.extend(self.peers.values().filter(|p| !paired(&p.id)).map(|p| p.name.clone()));
        others.extend(self.history.entries().iter().filter(|e| !paired(&e.peer)).map(|e| e.peer_name.clone()));
        let sent = self.transfers.iter().filter_map(|t| t.offer.as_ref()).flat_map(|o| &o.items);
        let folders = sent.filter(|i| i.kind == ItemKind::Folder).map(|i| i.name.clone());
        let kept = self.history.entries().iter().flat_map(|e| &e.items).filter(|i| i.folder).map(|i| i.name.clone());
        Who { computers, others, folders: folders.chain(kept).collect() }
    }

    /// Keeps what a paired computer runs with its pairing. Every change writes
    /// the file, so only what's new is one.
    pub(super) fn remember_versions(&mut self, link: &Link, app: Option<String>, system: Option<String>) {
        if !self.link_trusted(link) {
            return;
        }
        let id = link.info().hello.id.clone();
        let Some(had) = self.store.peer(&id) else { return };
        let new = |now: Option<String>, had: &Option<String>| {
            now.filter(|v| !v.is_empty() && v.len() <= LONGEST && had.as_ref() != Some(v))
        };
        let (app, system) = (new(app, &had.app), new(system, &had.system));
        if app.is_none() && system.is_none() {
            return;
        }
        let _ = self.store.update_peer(&id, |t| {
            t.app = app.or(t.app.take());
            t.system = system.or(t.system.take());
        });
    }
}
