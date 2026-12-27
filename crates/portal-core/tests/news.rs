//! What Ithmo says to somebody who isn't looking at it (Mission 11 §7.1), from
//! two real cores: every message comes once, at the right moment, with the
//! right words. Where it's shown is the app's (`src-tauri/src/popup`).

mod common;

use std::path::PathBuf;
use std::time::Duration;

use common::{TestNode, Transfers, pair_ours, start};
use portal_core::events::{Event, Snapshot, TransferPhase};
use portal_core::model::Incoming;
use portal_core::news::{Kind, News};
use portal_core::node::Config;

const LONG: Duration = Duration::from_secs(30);

struct Two {
    mac: TestNode,
    pc: TestNode,
}

/// The Mac sends, the PC is where nobody is looking.
async fn two(on_pc: impl FnOnce(&mut Config)) -> Two {
    let mut mac = start("MacBook Pro", |_| {}).await;
    let mut pc = start("Desk PC", on_pc).await;
    let addr = mac.addr().parse().unwrap();
    pair_ours(&mut mac, &mut pc, addr).await;
    let mut two = Two { mac, pc };
    two.said();
    two
}

impl Two {
    fn files(&self, names: &[&str]) -> Vec<PathBuf> {
        let out = self.mac.dir.path().join("out");
        std::fs::create_dir_all(&out).unwrap();
        let make = |n: &&str| {
            let path = out.join(n);
            if n.contains('.') {
                std::fs::write(&path, format!("this is {n}")).unwrap();
            } else {
                std::fs::create_dir_all(&path).unwrap();
                std::fs::write(path.join("inside.txt"), "x").unwrap();
            }
            path
        };
        names.iter().map(make).collect()
    }

    async fn send(&mut self, names: &[&str]) {
        let r = self.mac.core.send_many(vec![self.pc.id().await], self.files(names)).await;
        r[0].1.clone().unwrap();
    }

    async fn there(&mut self, what: &str, phase: TransferPhase) {
        self.pc.wait_for_within(LONG, what, |s: &Snapshot| s.transfer().is_some_and(|t| t.phase == phase)).await;
        // (said right behind that)
        tokio::time::sleep(Duration::from_millis(150)).await;
    }

    /// What the PC has said since, as (small, open).
    fn said(&mut self) -> Vec<(String, String)> {
        news(&mut self.pc).iter().map(|n| n.message()).map(|m| (m.title.whole(), m.line)).collect()
    }
}

fn news(node: &mut TestNode) -> Vec<News> {
    let (_, events) = node.drain_logs_keeping(|e| matches!(e, Event::News(_)));
    events.into_iter().filter_map(|e| if let Event::News(n) = e { Some(*n) } else { None }).collect()
}

fn pairs<const N: usize>(all: [(&str, &str); N]) -> Vec<(String, String)> {
    all.iter().map(|(a, b)| ((*a).into(), (*b).into())).collect()
}

#[tokio::test]
async fn what_arrived_is_said_once_by_what_it_is() {
    let mut t = two(|_| {}).await;
    let line = "From MacBook Pro · in Received";
    for (names, small) in [
        (&["plan.pdf"][..], "plan.pdf arrived"),
        (&["IMG_1.jpg", "IMG_2.heic", "IMG_3.png"], "3 photos arrived"),
        (&["notes.txt", "IMG_4.jpg"], "2 files arrived"),
        (&["Site photos", "list.txt"], "2 items arrived"),
    ] {
        t.send(names).await;
        t.there("arrived", TransferPhase::Done).await;
        assert_eq!(t.said(), pairs([(small, line)]));
        t.pc.core.dismiss(t.pc.core.snapshot().await.unwrap().transfers[0].id).await;
        t.pc.wait_for("put away", |s| s.transfers.is_empty()).await;
    }
}

/// Mission 12, item 11: "there are no notifications from successful sends or received files to
/// alert someone that it's complete." Once, by what it is.
#[tokio::test]
async fn a_send_thats_complete_is_said_once_too() {
    let mut t = two(|_| {}).await;
    for (names, small) in [(&["3gb.bin"][..], "3gb.bin sent"), (&["IMG_1.jpg", "IMG_2.heic"], "2 photos sent")] {
        news(&mut t.mac);
        t.send(names).await;
        t.there("arrived", TransferPhase::Done).await;
        t.mac.wait_for("sent", |s| s.transfer().is_some_and(|x| x.phase == TransferPhase::Done)).await;
        tokio::time::sleep(Duration::from_millis(300)).await;
        let said: Vec<_> = news(&mut t.mac).iter().map(|n| n.message()).map(|m| (m.title.whole(), m.line)).collect();
        assert_eq!(said, pairs([(small, "To Desk PC")]));
        for node in [&t.mac, &t.pc] {
            node.core.dismiss(node.core.snapshot().await.unwrap().transfers[0].id).await;
        }
        t.pc.wait_for("put away", |s| s.transfers.is_empty()).await;
    }
}

/// One to several computers is one message, once the last one has it; and to a computer that didn't
/// take it, it wasn't sent.
#[tokio::test]
async fn a_send_to_several_computers_is_said_once_when_the_last_one_has_it() {
    let mut mac = start("MacBook Pro", |_| {}).await;
    let mut others = Vec::new();
    for name in ["Desk PC", "Studio iMac", "Old Laptop"] {
        let mut node = start(name, |_| {}).await;
        let addr = mac.addr().parse().unwrap();
        pair_ours(&mut mac, &mut node, addr).await;
        others.push(node);
    }
    let mut ids = Vec::new();
    for node in &others {
        ids.push(node.id().await);
    }
    let me = mac.id().await;
    let file = mac.dir.path().join("plan.pdf");
    std::fs::write(&file, "the plan").unwrap();
    // The last one asks first, and says yes a while after the others have it
    others[2].core.set_incoming(&me, Incoming::Ask).await;
    news(&mut mac);
    for r in mac.core.send_many(ids.clone(), vec![file.clone()]).await {
        r.1.unwrap();
    }
    others[2].wait_for("it asks", |s| s.transfer().is_some_and(|t| t.phase == TransferPhase::Offered)).await;
    let done =
        |n: usize| move |s: &Snapshot| s.transfers.iter().filter(|t| t.phase == TransferPhase::Done).count() == n;
    mac.wait_for_within(LONG, "two have it", done(2)).await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(news(&mut mac), [], "not before the last one has it");
    others[2].accept(false).await;
    mac.wait_for_within(LONG, "all have it", done(3)).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    let lines = |all: Vec<News>| all.iter().map(|n| n.message()).map(|m| (m.title.whole(), m.line)).collect::<Vec<_>>();
    assert_eq!(lines(news(&mut mac)), pairs([("plan.pdf sent", "To 3 computers")]));

    // Once more, and that one says no
    for t in mac.core.snapshot().await.unwrap().transfers {
        mac.core.dismiss(t.id).await;
    }
    mac.wait_for("put away", |s| s.transfers.is_empty()).await;
    for r in mac.core.send_many(ids, vec![file]).await {
        r.1.unwrap();
    }
    others[2].wait_for("it asks", |s| s.transfers.iter().any(|t| t.phase == TransferPhase::Offered)).await;
    mac.wait_for_within(LONG, "two have it", done(2)).await;
    others[2].decline().await;
    mac.wait_for_within(LONG, "it said no", |s| s.transfers.iter().any(|t| t.phase == TransferPhase::Declined)).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    let said = lines(news(&mut mac));
    let want = [
        ("Transfer stopped", "Old Laptop declined, so nothing was sent"),
        ("plan.pdf sent", "To Desk PC and Studio iMac"),
    ];
    assert_eq!(said, pairs(want));
}

#[tokio::test]
async fn more_than_fifty_ask_whether_to_keep_them_together() {
    let mut t = two(|_| {}).await;
    let names: Vec<String> = (0..51).map(|n| format!("{n}.pdf")).collect();
    t.send(&names.iter().map(|n| &**n).collect::<Vec<_>>()).await;
    t.there("arrived", TransferPhase::Done).await;
    assert_eq!(t.said(), pairs([("51 files arrived", "Keep them together in one folder?")]));
}

#[tokio::test]
async fn somebody_elses_computer_asks_first() {
    let mut t = two(|_| {}).await;
    let mac = t.mac.id().await;
    t.pc.core.set_incoming(&mac, Incoming::Ask).await;
    t.send(&["plan.pdf"]).await;
    t.there("it asks", TransferPhase::Offered).await;
    let said = t.said();
    assert_eq!(said.len(), 1, "{said:?}");
    assert_eq!(said[0].0, "MacBook Pro wants to send");
    assert!(said[0].1.contains("plan.pdf") && said[0].1.contains("bytes"), "{said:?}");
    // Accepted: it's on its way, and then it has arrived
    t.pc.accept(false).await;
    t.there("arrived", TransferPhase::Done).await;
    assert_eq!(t.said(), pairs([("plan.pdf arrived", "From MacBook Pro · in Received")]));
}

/// A person's own doing isn't told to them; what the other side does is.
#[tokio::test]
async fn an_end_before_its_time_is_said_to_the_one_who_didnt_make_it() {
    let mut t = two(|_| {}).await;
    let mac = t.mac.id().await;
    t.pc.core.set_incoming(&mac, Incoming::Ask).await;
    t.send(&["plan.pdf"]).await;
    t.there("it asks", TransferPhase::Offered).await;
    news(&mut t.mac);
    t.pc.decline().await;
    t.mac.wait_for("declined", |s| s.transfer().is_some_and(|x| x.phase == TransferPhase::Declined)).await;
    tokio::time::sleep(Duration::from_millis(150)).await;
    let told: Vec<_> = news(&mut t.mac).iter().map(|n| n.message()).map(|m| (m.title.whole(), m.line)).collect();
    assert_eq!(told, pairs([("Transfer stopped", "Desk PC declined, so nothing was sent")]));
    assert_eq!(t.said().len(), 1, "on the PC only the question");
}

#[tokio::test]
async fn a_failure_is_said_in_one_line() {
    // (the PC's disk is full after a megabyte)
    let mut t = two(|c| c.fault_write_limit = Some(1024 * 1024)).await;
    let big = t.mac.dir.path().join("film.mov");
    std::fs::write(&big, vec![7; 6 * 1024 * 1024]).unwrap();
    t.mac.core.send(&t.pc.id().await, vec![big]).await.unwrap();
    t.there("stopped", TransferPhase::Failed).await;
    let said = t.said();
    assert_eq!(said.len(), 1, "once: {said:?}");
    assert_eq!(said[0].0, "Transfer stopped");
    assert!(said[0].1.ends_with("ran out of space") && !said[0].1.contains('.'), "{said:?}");
}

#[tokio::test]
async fn somebody_who_wants_to_pair_is_said_once() {
    let mac = start("Anna’s laptop", |_| {}).await;
    let mut pc = start("Desk PC", |_| {}).await;
    let (addr, pc_id) = (pc.addr(), pc.id().await);
    mac.core.connect(&addr).await.unwrap();
    mac.core.pair(&pc_id).await.unwrap();
    pc.wait_for("it asks", |s| s.pairing.is_some()).await;
    tokio::time::sleep(Duration::from_millis(150)).await;
    let said = news(&mut pc);
    assert_eq!(said.iter().map(News::kind).collect::<Vec<_>>(), [Kind::WantsToPair]);
    let m = said[0].message();
    assert_eq!((&*m.title.whole(), &*m.line), ("Anna’s laptop wants to pair", "Open Ithmo to show the code"));
}
