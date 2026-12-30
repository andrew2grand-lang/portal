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

/// Until this is so, with every message left to be heard. (`wait_for` drops what it hears meanwhile, and on
/// a slow computer that was the message itself.)
async fn until(node: &TestNode, what: &str, pred: impl Fn(&Snapshot) -> bool) {
    let end = std::time::Instant::now() + LONG;
    while !pred(&node.core.snapshot().await.unwrap()) {
        assert!(std::time::Instant::now() < end, "{}: never happened: {what}", node.name);
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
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
        until(&t.mac, "sent", |s| s.transfer().is_some_and(|x| x.phase == TransferPhase::Done)).await;
        tokio::time::sleep(Duration::from_millis(300)).await;
        let said: Vec<_> = news(&mut t.mac).iter().map(|n| n.message()).map(|m| (m.title.whole(), m.line)).collect();
        assert_eq!(said, pairs([(small, "To Desk PC")]));
        for node in [&t.mac, &t.pc] {
            node.core.dismiss(node.core.snapshot().await.unwrap().transfers[0].id).await;
        }
        t.pc.wait_for("put away", |s| s.transfers.is_empty()).await;
    }
}

/// Not all of it went (item 37): each side says how much did, as its screen does, and "sent" is never
/// said of all of it.
#[tokio::test]
async fn a_send_that_left_some_behind_says_how_much_went() {
    let mut t = two(|_| {}).await;
    let names: Vec<String> = (1..=27).map(|n| format!("IMG_{n:02}.jpg")).collect();
    let files = t.files(&names.iter().map(String::as_str).collect::<Vec<_>>());
    for n in [3, 11] {
        std::fs::remove_file(&files[n]).unwrap();
    }
    news(&mut t.mac);
    t.mac.core.send_many(vec![t.pc.id().await], files).await[0].1.clone().unwrap();
    for node in [&t.pc, &t.mac] {
        until(node, "over", |s| s.transfer().is_some_and(|x| x.phase == TransferPhase::Done)).await;
    }
    tokio::time::sleep(Duration::from_millis(300)).await;
    let said: Vec<_> = news(&mut t.mac).iter().map(|n| n.message()).map(|m| (m.title.whole(), m.line)).collect();
    assert_eq!(said, pairs([("25 of 27 sent", "2 didn’t go: IMG_04.jpg and 1 more")]));
    assert_eq!(t.said(), pairs([("25 of 27 arrived", "2 didn’t come: IMG_04.jpg and 1 more")]));
}

/// None of it went: that's said, and never "sent"; to two computers just as to one.
#[tokio::test]
async fn a_send_of_nothing_is_never_called_sent() {
    let mut t = two(|_| {}).await;
    let mut third = start("Studio iMac", |_| {}).await;
    let addr = t.mac.addr().parse().unwrap();
    pair_ours(&mut t.mac, &mut third, addr).await;
    let everybody = vec![t.pc.id().await, third.id().await];
    for to in [everybody[..1].to_vec(), everybody] {
        let files = t.files(&["plan.pdf"]);
        std::fs::remove_file(&files[0]).unwrap();
        news(&mut t.mac);
        for r in t.mac.core.send_many(to.clone(), files).await {
            r.1.unwrap();
        }
        let over = |s: &Snapshot| s.transfers.iter().filter(|t| t.phase == TransferPhase::Failed).count() == to.len();
        until(&t.mac, "it says so", over).await;
        tokio::time::sleep(Duration::from_millis(300)).await;
        let said: Vec<_> = news(&mut t.mac).iter().map(|n| n.message()).map(|m| (m.title.whole(), m.line)).collect();
        assert_eq!(said, vec![("Nothing was sent".to_owned(), "It was moved or deleted".to_owned()); to.len()]);
        for x in t.mac.core.snapshot().await.unwrap().transfers {
            t.mac.core.dismiss(x.id).await;
        }
        t.mac.wait_for("put away", |s| s.transfers.is_empty()).await;
    }
    assert!(t.said().is_empty() && news(&mut third).is_empty(), "nothing was offered to them");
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
    until(&mac, "two have it", done(2)).await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(news(&mut mac), [], "not before the last one has it");
    others[2].accept(false).await;
    until(&mac, "all have it", done(3)).await;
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
    until(&mac, "two have it", done(2)).await;
    others[2].decline().await;
    until(&mac, "it said no", |s| s.transfers.iter().any(|t| t.phase == TransferPhase::Declined)).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    let said = lines(news(&mut mac));
    let want = [
        ("Transfer stopped", "Old Laptop declined, so nothing was sent"),
        ("plan.pdf sent", "To Desk PC and Studio iMac"),
    ];
    assert_eq!(said, pairs(want));
}

/// One of the three has something else on its way: it gets this one after that, and it's still one message,
/// once that one has it too. (It was said in two parts.)
#[tokio::test]
async fn a_send_to_several_is_said_once_also_when_one_of_them_was_busy() {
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
    others[2].core.set_incoming(&mac.id().await, Incoming::Ask).await;
    let file = |name: &str| {
        let path = mac.dir.path().join(name);
        std::fs::write(&path, name).unwrap();
        path
    };
    let (first, plan) = (file("first.txt"), file("plan.pdf"));
    let offered = |s: &Snapshot| s.transfers.iter().any(|t| t.phase == TransferPhase::Offered);
    mac.core.send(&ids[2], vec![first]).await.unwrap();
    others[2].wait_for("it asks about the first one", offered).await;
    news(&mut mac);
    for r in mac.core.send_many(ids, vec![plan]).await {
        r.1.unwrap();
    }
    let has = |n: usize| move |s: &Snapshot| s.transfers.iter().filter(|t| t.phase == TransferPhase::Done).count() >= n;
    until(&mac, "two have it", has(2)).await;
    tokio::time::sleep(Duration::from_millis(700)).await;
    assert_eq!(news(&mut mac), [], "not before the last one has it");
    others[2].accept(false).await;
    // (that takes the first one's place at once)
    let second = |s: &Snapshot| offered(s) && s.transfers.iter().any(|t| t.items.iter().any(|i| i.name == "plan.pdf"));
    until(&others[2], "it asks about the second one", second).await;
    others[2].accept(false).await;
    until(&mac, "all have it", |s| s.transfers.iter().all(|t| t.phase == TransferPhase::Done) && s.next.is_empty())
        .await;
    tokio::time::sleep(Duration::from_millis(700)).await;
    let said: Vec<_> = news(&mut mac).iter().map(|n| n.message()).map(|m| (m.title.whole(), m.line)).collect();
    let of_all: Vec<_> = said.iter().filter(|(_, line)| line != "To Old Laptop").cloned().collect();
    assert_eq!(of_all, pairs([("plan.pdf sent", "To 3 computers")]), "{said:?}");
}

/// Mission 12 §15, instead of asking (Mission 11 §4.5): they're in one folder already, and Received has the way back.
#[tokio::test]
async fn more_than_fifty_are_said_to_be_in_one_folder() {
    let mut t = two(|_| {}).await;
    let names: Vec<String> = (0..51).map(|n| format!("{n}.pdf")).collect();
    t.send(&names.iter().map(|n| &**n).collect::<Vec<_>>()).await;
    t.there("arrived", TransferPhase::Done).await;
    assert_eq!(t.said(), pairs([("51 files arrived", "From MacBook Pro · in one folder in Received")]));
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
