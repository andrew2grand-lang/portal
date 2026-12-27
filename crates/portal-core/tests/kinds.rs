//! Mission 09 §2.3: what sort of computer this is (laptop or desktop),
//! detected or picked, sent to the other computers as optional fields that
//! older versions ignore, and shown there. Detection is always faked here:
//! no test asks this computer anything (§0.1).

mod common;

use common::*;
use portal_core::model::Role;
use portal_core::model::{DeviceKind, FormFactor, KindChoice, KindReason};
use portal_core::node::SettingsPatch;
use portal_core::proto::Msg;

fn detected(kind: DeviceKind, reason: KindReason) -> Option<FormFactor> {
    Some(FormFactor { kind, reason })
}

#[tokio::test]
async fn this_computers_kind_is_what_ithmo_found_until_the_person_picks_one() {
    let mut air = start("MacBook Air", |c| c.form_factor = detected(DeviceKind::Laptop, KindReason::Battery)).await;
    let s = air.core.snapshot().await.unwrap();
    assert_eq!(
        (s.me.kind, s.me.kind_choice, s.me.kind_reason),
        (DeviceKind::Laptop, KindChoice::Auto, KindReason::Battery)
    );

    air.core.update_settings(SettingsPatch { device_kind: Some(KindChoice::Desktop), ..Default::default() }).await;
    air.wait_for("the picked kind", |s| s.me.kind == DeviceKind::Desktop && s.me.kind_reason == KindReason::Picked)
        .await;

    // Back to Ithmo's own choice
    air.core.update_settings(SettingsPatch { device_kind: Some(KindChoice::Auto), ..Default::default() }).await;
    air.wait_for("the detected kind again", |s| {
        s.me.kind == DeviceKind::Laptop && s.me.kind_reason == KindReason::Battery
    })
    .await;
}

#[tokio::test]
async fn each_computer_shows_the_others_kind_and_hears_when_it_changes() {
    let mut studio = start("Studio", |c| c.form_factor = detected(DeviceKind::Desktop, KindReason::NoBattery)).await;
    let mut pc = start("Desk PC", |c| c.form_factor = detected(DeviceKind::Laptop, KindReason::ChassisLaptop)).await;
    pair(&mut studio, &mut pc).await;
    studio
        .wait_for("the PC as a laptop", |s| {
            s.peers.iter().any(|p| p.name == "Desk PC" && p.kind == Some(DeviceKind::Laptop))
        })
        .await;
    pc.wait_for("the Studio as a desktop", |s| {
        s.peers.iter().any(|p| p.name == "Studio" && p.kind == Some(DeviceKind::Desktop))
    })
    .await;

    // The PC's owner says it's a desktop: the Studio hears it while connected
    pc.core.update_settings(SettingsPatch { device_kind: Some(KindChoice::Desktop), ..Default::default() }).await;
    studio
        .wait_for("the PC now a desktop", |s| {
            s.peers.iter().any(|p| p.name == "Desk PC" && p.kind == Some(DeviceKind::Desktop))
        })
        .await;
}

#[test]
fn a_status_from_an_older_version_has_no_kind_and_still_reads() {
    // The kind rides on Status (sent on every connection, after pairing and
    // when it changes) and on the announcement; the hello is unchanged
    let old = r#"{"t":"status","role":"both","name":"MacBook Air","accepts":"ask"}"#;
    let msg: Msg = serde_json::from_str(old).expect("reads");
    assert!(matches!(msg, Msg::Status { kind: None, system: None, .. }), "{msg:?}");
    let new = Msg::Status {
        role: Role::Both,
        name: "Desk PC".into(),
        accepts: None,
        kind: None,
        system: None,
        one_folder: None,
    };
    let wire = serde_json::to_string(&new).unwrap();
    assert!(!wire.contains("kind") && !wire.contains("system"), "not sent when unknown: {wire}");
}

#[test]
fn a_kind_this_version_doesnt_know_reads_as_unknown() {
    // A phone, a tablet or something later: never an error
    let k: DeviceKind = serde_json::from_str(r#""watch""#).unwrap();
    assert_eq!(k, DeviceKind::Unknown);
    assert_eq!(serde_json::to_string(&DeviceKind::Laptop).unwrap(), r#""laptop""#);
}
