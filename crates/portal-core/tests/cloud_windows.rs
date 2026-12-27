//! Files that are only in the cloud, with Windows' own placeholders (Mission 12 §36): this test is the cloud's
//! program. It registers a folder with the system (`CfRegisterSyncRoot`), puts files there that are only a name,
//! a size and a date, and the system asks it for what's in them when somebody reads one, as it asks OneDrive.
//! On GitHub's Windows. Elsewhere there's nothing of this: `tests/cloud.rs` has a made-up cloud.
#![cfg(windows)]

mod common;

use std::collections::HashMap;
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use common::{TestNode, Transfers, pair_ours, start, within};
use portal_core::events::{Snapshot, TransferPhase, TransferView};
use portal_core::proto::CloudPlace;
use portal_core::transfer::plan;
use windows::Win32::Foundation::{NTSTATUS, STATUS_CLOUD_FILE_NETWORK_UNAVAILABLE, STATUS_SUCCESS};
use windows::Win32::Storage::CloudFilters::*;
use windows::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_NORMAL, FILE_BASIC_INFO};
use windows::core::{HSTRING, PCWSTR};

const S: Duration = Duration::from_secs(1);

/// What the cloud's program does when the system asks for a file.
#[derive(Clone, Copy, PartialEq)]
enum Answers {
    After(Duration),
    /// It has no network.
    Not,
    /// It has the question, and never says anything.
    Never,
}

struct Files {
    inside: HashMap<String, Vec<u8>>,
    answers: Answers,
    asked: Mutex<Vec<String>>,
}

/// A folder of the cloud's, for as long as this is there.
struct Cloud {
    root: PathBuf,
    key: Option<CF_CONNECTION_KEY>,
    /// (its address is what the system hands back)
    files: Box<Files>,
}

fn size_of_u32<T>() -> u32 {
    size_of::<T>() as u32
}

impl Cloud {
    /// `root`: a new folder. (Its name says whose cloud it is.)
    fn new(root: &Path, files: &[(&str, Vec<u8>)], answers: Answers) -> Self {
        std::fs::create_dir_all(root).unwrap();
        let at = HSTRING::from(root.as_os_str());
        let (name, version) = (HSTRING::from("Ithmo test"), HSTRING::from("1"));
        let id = b"ithmo-test";
        let registration = CF_SYNC_REGISTRATION {
            StructSize: size_of_u32::<CF_SYNC_REGISTRATION>(),
            ProviderName: PCWSTR(name.as_ptr()),
            ProviderVersion: PCWSTR(version.as_ptr()),
            SyncRootIdentity: id.as_ptr().cast(),
            SyncRootIdentityLength: id.len() as u32,
            ..Default::default()
        };
        let policies = CF_SYNC_POLICIES {
            StructSize: size_of_u32::<CF_SYNC_POLICIES>(),
            Hydration: CF_HYDRATION_POLICY { Primary: CF_HYDRATION_POLICY_FULL, ..Default::default() },
            Population: CF_POPULATION_POLICY { Primary: CF_POPULATION_POLICY_ALWAYS_FULL, ..Default::default() },
            InSync: CF_INSYNC_POLICY_NONE,
            HardLink: CF_HARDLINK_POLICY_NONE,
            PlaceholderManagement: CF_PLACEHOLDER_MANAGEMENT_POLICY_DEFAULT,
        };
        let inside = files.iter().map(|(n, data)| ((*n).to_owned(), data.clone())).collect();
        let files_here = Box::new(Files { inside, answers, asked: Mutex::default() });
        let table = [
            CF_CALLBACK_REGISTRATION { Type: CF_CALLBACK_TYPE_FETCH_DATA, Callback: Some(fetch) },
            CF_CALLBACK_REGISTRATION { Type: CF_CALLBACK_TYPE_NONE, Callback: None },
        ];
        // SAFETY: every pointer is to something that lives longer than the call; the table is copied by it, and
        // `files_here` stays where it is until the folder is let go of (`Drop`).
        let key = unsafe {
            CfRegisterSyncRoot(&at, &registration, &policies, CF_REGISTER_FLAG_NONE)
                .expect("the system takes a cloud folder");
            CfConnectSyncRoot(&at, table.as_ptr(), Some((&raw const *files_here).cast()), CF_CONNECT_FLAG_NONE)
                .expect("…and its program")
        };
        for (n, data) in files {
            put(&at, n, data.len() as i64);
        }
        Self { root: root.to_owned(), key: Some(key), files: files_here }
    }

    /// The program is closed: its files stay what they are.
    fn close(&mut self) {
        if let Some(key) = self.key.take() {
            // SAFETY: the key is this connection's, and it's used once.
            let _ = unsafe { CfDisconnectSyncRoot(key) };
        }
    }

    fn asked(&self) -> Vec<String> {
        self.files.asked.lock().unwrap().clone()
    }
}

impl Drop for Cloud {
    fn drop(&mut self) {
        self.close();
        // SAFETY: a path that lives longer than the call.
        let _ = unsafe { CfUnregisterSyncRoot(&HSTRING::from(self.root.as_os_str())) };
    }
}

/// A file that's only a name, a size and a date here.
fn put(root: &HSTRING, name: &str, size: i64) {
    const A_DAY_IN_2025: i64 = 133_800_000_000_000_000;
    let wide = HSTRING::from(name);
    let info = CF_PLACEHOLDER_CREATE_INFO {
        RelativeFileName: PCWSTR(wide.as_ptr()),
        FsMetadata: CF_FS_METADATA {
            BasicInfo: FILE_BASIC_INFO {
                CreationTime: A_DAY_IN_2025,
                LastAccessTime: A_DAY_IN_2025,
                LastWriteTime: A_DAY_IN_2025,
                ChangeTime: A_DAY_IN_2025,
                FileAttributes: FILE_ATTRIBUTE_NORMAL.0,
            },
            FileSize: size,
        },
        FileIdentity: name.as_ptr().cast(),
        FileIdentityLength: name.len() as u32,
        Flags: CF_PLACEHOLDER_CREATE_FLAG_MARK_IN_SYNC,
        ..Default::default()
    };
    // SAFETY: the names live longer than the call, which copies them.
    unsafe { CfCreatePlaceholders(root, &mut [info], CF_CREATE_FLAG_NONE, None) }.expect("a placeholder");
}

/// The system asks for what's in a file, because somebody reads it.
unsafe extern "system" fn fetch(info: *const CF_CALLBACK_INFO, params: *const CF_CALLBACK_PARAMETERS) {
    // SAFETY: the system's own structures, valid during the call; the context is the `Files` it was given, which
    // outlives the connection.
    let (info, wanted, files) = unsafe {
        let info = &*info;
        (info, (*params).Anonymous.FetchData, &*info.CallbackContext.cast_const().cast::<Files>())
    };
    // SAFETY: the identity is the name `put` gave it.
    let id = unsafe { std::slice::from_raw_parts(info.FileIdentity.cast::<u8>(), info.FileIdentityLength as usize) };
    let name = String::from_utf8_lossy(id).into_owned();
    files.asked.lock().unwrap().push(name.clone());
    let (answers, data) = (files.answers, files.inside.get(&name).cloned().unwrap_or_default());
    let (connection, transfer) = (info.ConnectionKey, info.TransferKey);
    let (from, len) = (wanted.RequiredFileOffset, wanted.RequiredLength);
    if answers == Answers::Never {
        return;
    }
    std::thread::spawn(move || {
        let status = match answers {
            Answers::After(d) => {
                std::thread::sleep(d);
                STATUS_SUCCESS
            }
            _ => STATUS_CLOUD_FILE_NETWORK_UNAVAILABLE,
        };
        let end = ((from + len) as usize).min(data.len());
        give(connection, transfer, status, from, &data[(from as usize).min(end)..end], len);
    });
}

fn give(connection: CF_CONNECTION_KEY, transfer: i64, status: NTSTATUS, from: i64, data: &[u8], len: i64) {
    let what = CF_OPERATION_INFO {
        StructSize: size_of_u32::<CF_OPERATION_INFO>(),
        Type: CF_OPERATION_TYPE_TRANSFER_DATA,
        ConnectionKey: connection,
        TransferKey: transfer,
        ..Default::default()
    };
    let data = CF_OPERATION_PARAMETERS_0_0 {
        CompletionStatus: status,
        Buffer: data.as_ptr().cast::<c_void>(),
        Offset: from,
        Length: if data.is_empty() { len } else { data.len() as i64 },
        ..Default::default()
    };
    let mut params = CF_OPERATION_PARAMETERS {
        ParamSize: (std::mem::offset_of!(CF_OPERATION_PARAMETERS, Anonymous) + size_of_val(&data)) as u32,
        Anonymous: CF_OPERATION_PARAMETERS_0 { TransferData: data },
    };
    // SAFETY: the buffer lives longer than the call.
    if let Err(e) = unsafe { CfExecute(&what, &mut params) } {
        eprintln!("the system didn't take it: {e}");
    }
}

fn view(s: &Snapshot) -> TransferView {
    s.transfer().cloned().expect("a transfer")
}

fn over(s: &Snapshot) -> bool {
    s.transfer().is_some_and(|t| {
        matches!(t.phase, TransferPhase::Done | TransferPhase::Failed | TransferPhase::Cancelled) && t.shown.is_none()
    })
}

async fn two() -> (TestNode, TestNode) {
    let mut pc = start("Desk PC", |_| {}).await;
    let mut other = start("Studio iMac", |_| {}).await;
    let addr = pc.addr().parse().unwrap();
    pair_ours(&mut pc, &mut other, addr).await;
    (pc, other)
}

fn photos() -> Vec<(&'static str, Vec<u8>)> {
    let names = ["one.jpg", "two.jpg", "three.pdf", "four.jpg", "five.txt", "six.jpg"];
    names.into_iter().enumerate().map(|(i, n)| (n, vec![i as u8 + 1; 3000 * (i + 1)])).collect()
}

/// Nothing of Ithmo's reads one before Send is pressed; then all of them come first, and they arrive whole.
#[tokio::test]
async fn the_systems_own_placeholders_come_first_and_arrive_whole() {
    let (mut pc, mut other) = two().await;
    let root = pc.dir.path().join("OneDrive");
    let cloud = Cloud::new(&root, &photos(), Answers::After(700 * Duration::from_millis(1)));
    for (name, _) in photos() {
        assert!(portal_sys::fs::only_in_cloud(&root.join(name)), "{name}");
    }
    // The list before sending: counted by what the system says of them, with no picture
    let (item, up) = plan::describe_with_cloud(&root, true).unwrap();
    let up = up.unwrap();
    assert_eq!((item.files, up.files, up.bytes, up.place), (6, 6, item.bytes, CloudPlace::OneDrive));
    assert!(portal_core::preview::image_preview(&root.join("one.jpg")).is_none());
    assert!(portal_core::thumbs::ThumbCache::new(1 << 20).thumbnail(&root.join("one.jpg")).is_none());
    assert_eq!(cloud.asked(), Vec::<String>::new(), "something read one");

    let began = Instant::now();
    pc.core.send(&other.id().await, vec![root.clone()]).await.unwrap();
    let s = pc.wait_for("they come first", |s| s.transfer().is_some_and(|t| t.from_cloud.is_some())).await;
    assert_eq!(view(&s).from_cloud.map(|c| (c.place, c.of)), Some((CloudPlace::OneDrive, 6)));
    other.wait_for("the other side knows", |s| s.transfer().is_some_and(|t| t.from_cloud.is_some())).await;
    let sent = view(&pc.wait_for_within(30 * S, "over", over).await);
    let got = view(&other.wait_for_within(30 * S, "over", over).await);
    assert_eq!(
        (sent.phase, got.phase),
        (TransferPhase::Done, TransferPhase::Done),
        "{:?} {:?}",
        sent.failure,
        sent.missed
    );
    assert!(sent.missed.is_none(), "{:?}", sent.missed);
    eprintln!("6 files of 0.7 s each, there after {:?}", began.elapsed());
    for (name, data) in photos() {
        assert!(std::fs::read(other.received().join("OneDrive").join(name)).unwrap() == data, "{name}");
    }
    let mut asked = cloud.asked();
    asked.sort();
    asked.dedup();
    assert_eq!(asked.len(), 6);
}

/// The one of his log, as the system really says it: OneDrive isn't running.
#[tokio::test]
async fn with_the_clouds_program_closed_nothing_was_sent_and_it_says_why() {
    let (mut pc, mut other) = two().await;
    let root = pc.dir.path().join("OneDrive");
    let mut cloud = Cloud::new(&root, &photos()[..1], Answers::After(Duration::ZERO));
    cloud.close();
    pc.core.send(&other.id().await, vec![root.join("one.jpg")]).await.unwrap();
    let sent = view(&pc.wait_for_within(90 * S, "over", over).await);
    let got = view(&other.wait_for_within(30 * S, "over", over).await);
    assert_eq!((sent.phase, got.phase), (TransferPhase::Failed, TransferPhase::Failed));
    assert_eq!(sent.failure.as_deref(), Some("OneDrive isn’t running on this PC. Open it, then try again."));
    assert_eq!(got.failure.as_deref(), Some("OneDrive isn’t running on Desk PC."));
}

/// It runs, and has no network: asked about, with the reason, as long as others can go.
#[tokio::test]
async fn with_no_network_its_asked_about() {
    let (mut pc, other) = two().await;
    let root = pc.dir.path().join("OneDrive");
    let _cloud = Cloud::new(&root, &photos()[..1], Answers::Not);
    let here = pc.dir.path().join("notes.txt");
    std::fs::write(&here, b"this one is here").unwrap();
    pc.core.send(&other.id().await, vec![root.join("one.jpg"), here]).await.unwrap();
    let s = pc.wait_for_within(90 * S, "it asks", |s| s.transfer().is_some_and(|t| t.asks.is_some())).await;
    let asks = format!("{:?}", view(&s).asks);
    eprintln!("{asks}");
    assert!(asks.contains("This PC isn’t online."), "{asks}");
}

/// One that never answers: Cancel doesn't wait for it.
#[tokio::test]
async fn cancel_doesnt_wait_for_a_cloud_that_says_nothing() {
    let (mut pc, mut other) = two().await;
    let root = pc.dir.path().join("OneDrive");
    let _cloud = Cloud::new(&root, &photos()[..2], Answers::Never);
    pc.core.send(&other.id().await, vec![root.clone()]).await.unwrap();
    pc.wait_for("they come first", |s| s.transfer().is_some_and(|t| t.from_cloud.is_some())).await;
    let began = Instant::now();
    pc.cancel().await;
    pc.wait_for("cancelled", |s| view(s).phase == TransferPhase::Cancelled).await;
    other.wait_for("cancelled there", |s| view(s).phase == TransferPhase::Cancelled).await;
    assert!(began.elapsed() < within(S), "{:?}", began.elapsed());
}
