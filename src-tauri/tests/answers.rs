//! What the window's commands answer, id by id (Mission 11 §1.2): every row
//! of `fixtures/answers.json`, asked through the commands themselves, as the
//! window asks, of a real core that has just had a real transfer with another
//! one (loopback). The browser preview's core gives the same answers
//! (`src/dev/mockAnswers.test.ts`): Copy on a delivery failed for every file
//! while the preview, which never refused anything, said that it worked.
//!
//! On macOS only: a Windows test program can't start a mock Tauri app without
//! the app's manifest (`updater.rs` neither).
#![cfg(target_os = "macos")]

#[path = "../../crates/portal-core/tests/common/mod.rs"]
mod common;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use common::{TestNode, Transfers, pair, start};
use portal_app_lib::bridge::{self, Bridge};
use portal_core::Core;
use portal_core::events::{Direction, Snapshot, TransferPhase};
use portal_core::ids::TransferId;
use serde_json::{Value, json};
use tauri::test::{INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder, mock_context, noop_assets};
use tauri::webview::InvokeRequest;
use tauri::{State, Webview, WebviewWindow, WebviewWindowBuilder};

fn write(path: &Path, text: &str) -> PathBuf {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
    path.to_path_buf()
}

/// Of the app's own command only what the core answers: it tells the pop-up, too, and this mock app has none.
mod without_the_popup {
    use super::*;

    #[tauri::command]
    pub async fn portal_dismiss(core: State<'_, Core>, transfer_id: TransferId) -> Result<(), String> {
        core.dismiss(transfer_id).await;
        Ok(())
    }
}

async fn deliver(from: &mut TestNode, to: &mut TestNode, file: &str) {
    let path = write(&from.dir.path().join("out").join(file), "what's in it");
    from.core.send(&to.id().await, vec![path]).await.unwrap();
    let phase = |s: &Snapshot| s.transfer().map(|t| t.phase);
    to.wait_for("the offer", |s| phase(s) == Some(TransferPhase::Offered)).await;
    to.accept(false).await;
    from.wait_for("sent", |s| phase(s) == Some(TransferPhase::Done)).await;
    to.wait_for("received", |s| phase(s) == Some(TransferPhase::Done)).await;
}

/// The row's `$names` as the ids they stand for.
fn real(v: &Value, ids: &HashMap<&str, String>) -> Value {
    match v {
        Value::String(s) if s.starts_with('$') => json!(ids.get(s.as_str()).unwrap_or_else(|| panic!("no {s}"))),
        Value::Array(a) => a.iter().map(|v| real(v, ids)).collect(),
        Value::Object(o) => Value::Object(o.iter().map(|(k, v)| (k.clone(), real(v, ids))).collect()),
        other => other.clone(),
    }
}

/// What a row mustn't change unless it says so.
async fn scene(core: &Core) -> Value {
    let s = serde_json::to_value(core.snapshot().await.unwrap()).unwrap();
    let pick = |list: &str, keys: &[&str]| -> Value {
        let items = s[list].as_array().unwrap_or_else(|| panic!("no list {list}"));
        items
            .iter()
            .map(|i| keys.iter().map(|k| i.pointer(k).cloned().unwrap_or(Value::Null)).collect::<Value>())
            .collect()
    };
    let history: Vec<Value> =
        core.history().await.iter().map(|h| serde_json::to_value(h).unwrap()["id"].clone()).collect();
    json!([
        pick("transfers", &["/id", "/phase"]),
        pick("peers", &["/id", "/name", "/paired", "/incoming", "/disconnected", "/yours", "/clip/mine", "/clip/to"]),
        s["pairing"]["peerId"],
        pick("shelf", &["/id", "/name", "/preview"]),
        pick("clips", &["/id"]),
        pick("next", &["/id"]),
        history,
    ])
}

/// The scene once nothing in it moves by itself (a file sent again is
/// prepared, then offered).
async fn settled(core: &Core) -> Value {
    let mut before = scene(core).await;
    loop {
        tokio::time::sleep(Duration::from_millis(60)).await;
        let now = scene(core).await;
        if now == before {
            return now;
        }
        before = now;
    }
}

fn ask(window: &impl AsRef<Webview<MockRuntime>>, cmd: &str, args: Value) -> Result<Value, Value> {
    let request = InvokeRequest {
        cmd: cmd.into(),
        callback: tauri::ipc::CallbackFn(0),
        error: tauri::ipc::CallbackFn(1),
        url: "tauri://localhost".parse().unwrap(),
        body: tauri::ipc::InvokeBody::Json(args),
        headers: Default::default(),
        invoke_key: INVOKE_KEY.into(),
    };
    get_ipc_response(window, request).map(|body| body.deserialize::<Value>().unwrap())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_core_answers_as_the_table_says() {
    let mut mac = start("MacBook Pro", |_| {}).await;
    let mut pc = start("Desk PC", |_| {}).await;
    pair(&mut mac, &mut pc).await;
    deliver(&mut mac, &mut pc, "Quarterly report.pdf").await;
    deliver(&mut pc, &mut mac, "plan.pdf").await;
    mac.core.shelf_add("", "Flat 3, 18 Example Road", false).await.unwrap();
    pc.core.send_text(Some(vec![mac.id().await]), "Meeting moved to 4pm".into(), false).await.unwrap();
    let s = mac.wait_for("the text", |s| !s.clips.is_empty() && !s.shelf.is_empty()).await;

    let history = mac.core.history().await;
    let line = |d: Direction| history.iter().find(|h| h.direction == d).unwrap().id.to_string();
    let got = s.transfers.iter().find(|t| t.direction == Direction::In && t.phase == TransferPhase::Done).unwrap();
    let ids: HashMap<&str, String> = HashMap::from([
        ("$received", got.id.to_string()),
        ("$inHistory", line(Direction::In)),
        ("$sent", line(Direction::Out)),
        ("$computer", pc.id().await.to_string()),
        ("$shelf", s.shelf[0].id.to_string()),
        ("$stranger", "f0".repeat(16)),
        ("$noTransfer", "00000000deadbeef".into()),
        ("$noLine", "00000000deadbeef".into()),
        ("$noShelf", "f0".repeat(16)),
        ("$file", write(&mac.dir.path().join("out/another.pdf"), "x").display().to_string()),
    ]);
    assert_ne!(ids["$received"], ids["$inHistory"], "a delivery and its line in History have an id each");

    let app = mock_builder()
        .manage(Bridge::new(mac.core.clone()))
        .manage(mac.core.clone())
        .invoke_handler(tauri::generate_handler![
            bridge::portal_copy_received,
            bridge::portal_put_away,
            bridge::portal_history_send_again,
            bridge::portal_history_remove,
            bridge::portal_accept,
            bridge::portal_decline,
            bridge::portal_cancel,
            bridge::portal_pause,
            bridge::portal_resume,
            bridge::portal_try_now,
            bridge::portal_continue,
            bridge::portal_send_the_rest,
            bridge::portal_take_off,
            bridge::portal_receive_into,
            bridge::portal_send_again,
            without_the_popup::portal_dismiss,
            bridge::portal_pair,
            bridge::portal_send,
            bridge::portal_send_clipboard,
            bridge::portal_send_text,
            bridge::portal_remove_peer,
            bridge::portal_rename_peer,
            bridge::portal_set_incoming,
            bridge::portal_set_connected,
            bridge::portal_set_yours,
            bridge::portal_set_shelf_share,
            bridge::portal_set_clip_sync,
            bridge::portal_set_clip_to,
            bridge::portal_clip_not_now,
            bridge::portal_shelf_copy,
            bridge::portal_shelf_edit,
            bridge::portal_shelf_reveal,
            bridge::portal_shelf_remove,
            bridge::portal_shelf_undo,
            bridge::portal_draft,
            bridge::portal_keep_draft,
            bridge::portal_is_private_copy,
            bridge::portal_copy_clip,
            bridge::portal_clip_read,
            bridge::portal_shelf_put_received,
            bridge::portal_save_clip_image,
            bridge::portal_remove_clip,
            bridge::portal_unqueue_next,
        ])
        .build(mock_context(noop_assets()))
        .unwrap();
    let window: WebviewWindow<MockRuntime> =
        WebviewWindowBuilder::new(&app, "main", Default::default()).build().unwrap();

    let table: Value = serde_json::from_str(include_str!("fixtures/answers.json")).unwrap();
    let rows = table["rows"].as_array().unwrap();
    let mut wrong = Vec::new();
    for (i, row) in rows.iter().enumerate() {
        let cmd = row["cmd"].as_str().unwrap();
        let before = settled(&mac.core).await;
        let said = ask(&window, cmd, real(&row["args"], &ids));
        let right = match (&said, row["refused"].as_str(), row["refusedWith"].as_str()) {
            (Err(e), Some(why), _) => e.as_str() == Some(why),
            (Err(e), _, Some(part)) => e.as_str().is_some_and(|e| e.contains(part)),
            (Ok(answer), None, None) => *answer == real(&row["answer"], &ids),
            _ => false,
        };
        if !right {
            wrong.push(format!("{}. {cmd} {}: {said:?}", i + 1, row["args"]));
        }
        let changed = scene(&mac.core).await != before;
        if changed != (row["changes"] == true) {
            wrong.push(format!(
                "{}. {cmd} {}: {}",
                i + 1,
                row["args"],
                if changed { "changed something" } else { "changed nothing" }
            ));
        }
    }
    assert!(wrong.is_empty(), "not what the table says:\n  {}", wrong.join("\n  "));
}
