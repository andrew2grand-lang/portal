//! `examples/peer.rs` as a computer that takes orders (Mission 11 §1.1): the
//! real app's end-to-end test (`e2e/smoke.mjs`) pairs with it and has it send,
//! answer, pause and cancel. Here it's told what to do by this test, and does
//! it with a core in this process, over loopback.

mod common;

use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use common::{TestNode, start};
use portal_core::events::{Direction, PairStep, PausedBy, Snapshot, TransferPhase};
use portal_core::model::Incoming;
use portal_core::node::PairAction;
use serde_json::Value;

const MB: usize = 1024 * 1024;
const LONG: Duration = Duration::from_secs(20);

/// The other computer, and what it has said so far.
struct Peer {
    child: Child,
    stdin: ChildStdin,
    lines: mpsc::Receiver<String>,
    said: Vec<String>,
    /// Where the next event is looked for. What it does is often said before
    /// it answers the order, so an answer moves nothing here.
    at: usize,
    orders: u64,
}

impl Drop for Peer {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        if std::thread::panicking() {
            eprintln!("---- the other computer said:\n{}", self.said.join("\n"));
        }
    }
}

impl Peer {
    fn open(data: &Path, args: &[&str]) -> Peer {
        let mut child = Command::new(common::peer::peer_binary())
            .args(["--loopback", "--no-mdns", "--no-broadcast", "--name", "Desk PC", "--data"])
            .arg(data)
            .arg("--receive")
            .arg(data.join("Received"))
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("examples/peer.rs starts");
        let (tx, lines) = mpsc::channel();
        let out = child.stdout.take().unwrap();
        std::thread::spawn(move || {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                if tx.send(line).is_err() {
                    return;
                }
            }
        });
        Peer { stdin: child.stdin.take().unwrap(), child, lines, said: Vec::new(), at: 0, orders: 0 }
    }

    /// The first line from number `from` on that `pick` takes, and its number:
    /// what it has said already, then what it says next.
    fn find<T>(&mut self, what: &str, from: usize, pick: impl Fn(&str) -> Option<T>) -> (usize, T) {
        let until = Instant::now() + LONG;
        let mut i = from;
        loop {
            while let Some(line) = self.said.get(i) {
                if let Some(found) = pick(line) {
                    return (i, found);
                }
                i += 1;
            }
            match self.lines.recv_timeout(until.saturating_duration_since(Instant::now())) {
                Ok(line) => self.said.push(line),
                Err(e) => panic!("the other computer never said {what} ({e})"),
            }
        }
    }

    fn told(line: &str) -> Option<Value> {
        line.strip_prefix("@ ").map(|json| serde_json::from_str(json).expect("one JSON object after “@ ”"))
    }

    /// The next event of this kind that `pred` takes, after the last one that was found.
    fn event(&mut self, kind: &str, pred: impl Fn(&Value) -> bool) -> Value {
        let fits = |l: &str| Peer::told(l).filter(|v| v["event"] == kind && pred(v));
        let (i, event) = self.find(&format!("a fitting {kind}"), self.at, fits);
        self.at = i + 1;
        event
    }

    /// Gives one order and returns its answer.
    fn order(&mut self, order: &str) -> Value {
        writeln!(self.stdin, "{order}").unwrap();
        self.stdin.flush().unwrap();
        self.orders += 1;
        let (n, from) = (self.orders, self.said.len());
        let (_, answer) =
            self.find(&format!("its answer to {order:?}"), from, |l| Peer::told(l).filter(|v| v["n"] == n));
        assert_eq!(answer["answer"], order.split(' ').next().unwrap(), "{answer}");
        answer
    }

    fn does(&mut self, order: &str) -> Value {
        let answer = self.order(order);
        assert_eq!(answer["ok"], true, "{order:?}: {answer}");
        answer
    }

    fn refuses(&mut self, order: &str) -> String {
        let answer = self.order(order);
        assert_eq!(answer["ok"], false, "{order:?}: {answer}");
        answer["why"].as_str().expect("a reason").to_owned()
    }

    fn ends(&mut self) -> ExitStatus {
        let until = Instant::now() + LONG;
        loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                return status;
            }
            assert!(Instant::now() < until, "it's still running");
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

fn file(dir: &Path, name: &str, bytes: usize) -> std::path::PathBuf {
    let path = dir.join("out").join(name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, vec![7u8; bytes]).unwrap();
    path
}

fn json(path: &Path) -> String {
    serde_json::to_string(path.to_str().unwrap()).unwrap()
}

/// The two paired, the way the end-to-end test does it: the app dials it and
/// asks, it shows its code when told to, and the code is typed in the app.
fn paired(peer: &mut Peer, mac: &mut TestNode, rt: &tokio::runtime::Runtime) {
    let ready = peer.event("ready", |_| true);
    let (id, port) = (ready["id"].as_str().unwrap().to_owned(), ready["port"].as_u64().unwrap());
    assert_eq!(ready["name"], "Desk PC");
    rt.block_on(async {
        mac.core.connect(&format!("127.0.0.1:{port}")).await.unwrap();
        let s = mac.wait_for("it to be there", |s| s.peers.iter().any(|p| p.id.to_string() == id)).await;
        mac.core.pair(&s.peers[0].id).await.unwrap();
    });
    let asked = peer.event("pairing", |v| v["step"] == "asked");
    assert_eq!(asked["peerName"], "MacBook Pro");
    peer.does("show-code");
    let code = peer.event("pairing", |v| v["code"].is_string())["code"].as_str().unwrap().to_owned();
    rt.block_on(async {
        // (nobody can type it before there's a field for it here, too)
        mac.wait_for("type it", |s| s.pairing.as_ref().is_some_and(|p| p.step == PairStep::Code)).await;
        mac.core.pairing(PairAction::Code(code)).await.unwrap();
        mac.wait_for("paired", common::paired_online).await;
    });
    peer.event("peer", |v| v["paired"] == true && v["online"] == true);
}

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap()
}

fn last(s: &Snapshot) -> Option<(Direction, TransferPhase)> {
    s.transfers.last().map(|t| (t.direction, t.phase))
}

#[test]
fn it_pairs_sends_answers_pauses_and_cancels_as_told() {
    let rt = runtime();
    let (dir, mut mac) = (tempfile::tempdir().unwrap(), rt.block_on(start("MacBook Pro", |_| {})));
    // Slow enough to be stopped in the middle
    let mut pc = Peer::open(dir.path(), &["--orders", "--rate", "4000000"]);
    paired(&mut pc, &mut mac, &rt);

    // Whose it is, and what it does with files
    pc.does("yours");
    pc.event("peer", |v| v["yours"] == true);
    pc.does("not-yours");
    pc.event("peer", |v| v["yours"] == false);
    pc.does("yours");
    pc.does("incoming ask");
    pc.event("peer", |v| v["incoming"] == "ask");

    // An offer it accepts, and one it declines
    let pc_id = rt.block_on(mac.core.snapshot()).unwrap().peers[0].id.clone();
    let note = file(mac.dir.path(), "note.txt", 1000);
    rt.block_on(mac.core.send(&pc_id, vec![note.clone()])).unwrap();
    let offered = pc.event("transfer", |v| v["phase"] == "offered" && v["direction"] == "in");
    assert_eq!(offered["items"][0]["name"], "note.txt");
    pc.does("accept");
    let done = pc.event("transfer", |v| v["phase"] == "done" && v["id"] == offered["id"]);
    assert_eq!(done["result"]["files"], 1);
    assert_eq!(std::fs::read(dir.path().join("Received/note.txt")).unwrap(), std::fs::read(&note).unwrap());
    rt.block_on(mac.wait_for("sent", |s| last(s) == Some((Direction::Out, TransferPhase::Done))));
    rt.block_on(mac.core.send(&pc_id, vec![note])).unwrap();
    pc.event("transfer", |v| v["phase"] == "offered");
    pc.does("decline");
    rt.block_on(mac.wait_for("declined", |s| last(s) == Some((Direction::Out, TransferPhase::Declined))));

    // It sends two things; paused and resumed there, then cancelled
    rt.block_on(mac.core.set_incoming(&pc_id, Incoming::Always));
    let (big, small) = (file(dir.path(), "ein Bild ü.bin", 24 * MB), file(dir.path(), "b.txt", 10));
    pc.does(&format!("send [{}, {}]", json(&big), json(&small)));
    rt.block_on(mac.wait_for("some of it", |s| s.transfers.last().is_some_and(|t| t.bytes > MB as u64)));
    pc.does("pause");
    pc.event("transfer", |v| v["phase"] == "paused" && v["pausedBy"] == "here");
    rt.block_on(mac.wait_for("paused there", |s| {
        s.transfers.last().is_some_and(|t| t.paused_by == Some(PausedBy::There) && t.items.len() == 2)
    }));
    pc.does("resume");
    pc.event("transfer", |v| v["phase"] == "running");
    // Both hold it: Pause pressed there while the other computer's was on its way
    let tid = rt.block_on(mac.core.snapshot()).unwrap().transfers.last().unwrap().id;
    rt.block_on(mac.core.pause(tid));
    pc.event("transfer", |v| v["phase"] == "paused" && v["pausedBy"] == "there");
    pc.does("pause");
    let held = |who| move |s: &Snapshot| s.transfers.last().is_some_and(|t| t.paused_by == Some(who));
    rt.block_on(mac.wait_for("held by both", held(PausedBy::Both)));
    rt.block_on(mac.core.resume(tid));
    rt.block_on(mac.wait_for("held there only", held(PausedBy::There)));
    pc.does("resume");
    pc.event("transfer", |v| v["phase"] == "running");
    pc.does("cancel");
    pc.event("transfer", |v| v["phase"] == "cancelled");
    let s = rt.block_on(mac.wait_for("cancelled", |s| last(s) == Some((Direction::In, TransferPhase::Cancelled))));
    assert_eq!(s.transfers.last().unwrap().cancelled_by.as_deref(), Some("Desk PC"));

    // One path, as it is, without JSON
    pc.does(&format!("send {}", small.display()));
    rt.block_on(mac.wait_for("received", |s| last(s) == Some((Direction::In, TransferPhase::Done))));
    assert!(mac.received().join("b.txt").exists());

    // Everything it knows, on request
    let status = pc.does("status");
    assert_eq!(status["me"]["name"], "Desk PC");
    assert_eq!(status["peers"][0]["paired"], true);
    assert_eq!(status["transfers"][0]["phase"], "done");

    // Quit: a goodbye, and the program ends well
    pc.does("quit");
    assert!(pc.ends().success());
    rt.block_on(mac.wait_for("gone", |s| !common::paired_online(s)));
}

#[test]
fn it_shares_the_clipboard_and_the_shelf_and_says_why_it_cannot() {
    let rt = runtime();
    let (dir, mut mac) = (tempfile::tempdir().unwrap(), rt.block_on(start("MacBook Pro", |_| {})));
    let mut pc = Peer::open(dir.path(), &["--orders"]);

    // Nothing to do it with yet
    assert!(pc.refuses("send /nowhere.txt").contains("No other computer"));
    for order in ["accept", "decline", "pause", "resume", "cancel"] {
        assert!(!pc.refuses(order).is_empty(), "{order}");
    }
    assert!(pc.refuses("dance").contains("dance"));
    assert!(pc.refuses("incoming sometimes").contains("sometimes"));

    paired(&mut pc, &mut mac, &rt);
    assert!(pc.refuses("send /nowhere.txt").contains("/nowhere.txt"));

    let pc_id = rt.block_on(mac.core.snapshot()).unwrap().peers[0].id.clone();
    rt.block_on(mac.core.set_yours(&pc_id, true));
    pc.does("yours");

    // By hand, and with its own switch on
    pc.does("clip written on the PC");
    rt.block_on(mac.wait_for("its text", |s| s.clips.iter().any(|c| c.preview.contains("written on the PC"))));
    pc.does("sync on");
    pc.event("peer", |v| v["clip"]["mine"] == true);
    pc.does(r#"copy "two\nlines""#);
    rt.block_on(mac.wait_for("its copy", |s| s.clips.iter().any(|c| c.preview.contains("two"))));
    pc.does("sync off");
    pc.event("peer", |v| v["clip"]["mine"] == false);

    // The other way: what arrives is on its clipboard
    rt.block_on(mac.core.send_text(Some(vec![pc_id]), "written on the Mac".into(), false)).unwrap();
    pc.event("clip", |v| v["preview"].as_str().is_some_and(|p| p.contains("written on the Mac")));
    assert_eq!(pc.does("status")["clipboard"]["text"], "written on the Mac");

    // The Shelf, both ways
    pc.does("shelf from the PC");
    rt.block_on(mac.wait_for("its item", |s| s.shelf.iter().any(|i| i.preview.as_deref() == Some("from the PC"))));
    rt.block_on(mac.core.shelf_add("", "from the Mac", false)).unwrap();
    pc.event("shelf", |v| v["items"].as_array().is_some_and(|l| l.iter().any(|i| i["preview"] == "from the Mac")));

    // Asleep and awake again
    pc.does("sleep");
    pc.does("wake");

    // Removed there: this computer hears it
    pc.does("forget");
    rt.block_on(mac.wait_for("removed", |s| s.peers.iter().any(|p| p.revoked)));
    pc.does("quit");
}

/// The other tests read what it has always printed, and some leave it the
/// terminal's own input: without `--orders` there's nothing new, and it takes none.
#[test]
fn without_orders_it_is_as_it_was() {
    let dir = tempfile::tempdir().unwrap();
    let mut pc = Peer::open(dir.path(), &[]);
    let (_, first) = pc.find("its first line", 0, |l| l.starts_with("peer Desk PC (").then(|| l.to_owned()));
    assert!(first.contains(") on port ") && first.contains(" — data in "), "{first}");
    writeln!(pc.stdin, "quit").unwrap();
    pc.stdin.flush().unwrap();
    std::thread::sleep(Duration::from_secs(2));
    assert!(pc.child.try_wait().unwrap().is_none(), "it took an order");
    pc.said.extend(pc.lines.try_iter());
    assert!(!pc.said.iter().any(|l| l.starts_with("@ ")), "{:?}", pc.said);
}
