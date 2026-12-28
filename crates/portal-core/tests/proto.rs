//! Frames and control messages (brief §5 protocol, §9 "protocol encode/decode").

use portal_core::model::{DeviceId, Incoming, Os, Role};
use portal_core::proto::{
    self, AddedThing, B32, CancelReason, CloudPlace, DeclineReason, DirEntry, ErrorCode, Frame, Hello, ItemKind,
    LinkName, Msg, Mtime, Named, NotSent, Offer, OfferItem, Share, SkipNote, SkipReason, Summary, TransferId,
};

fn id() -> DeviceId {
    DeviceId::parse("0123456789abcdef0123456789abcdef").unwrap()
}

fn samples() -> Vec<Msg> {
    let tid = TransferId::from_number(0x1234_5678_9abc_def0);
    vec![
        Msg::Hello(Hello {
            proto: 1,
            id: id(),
            name: "Desk PC".into(),
            os: Os::Windows,
            role: Role::Both,
            app: "0.1.0".into(),
            port: 47920,
            can: vec![],
            now: None,
        }),
        Msg::Error { code: ErrorCode::IncompatibleVersion, msg: "update".into() },
        Msg::Ping,
        Msg::Pong,
        Msg::Bye { why: None },
        Msg::Bye { why: Some(portal_core::proto::ByeWhy::Asleep) },
        Msg::Superseded,
        Msg::LinkHeard { about: LinkName(7), ms: 2100, spare: false, better: None },
        Msg::LinkQuiet { ms: 2100 },
        Msg::LinkHeard { about: LinkName(u32::MAX), ms: 0, spare: true, better: None },
        Msg::LinkUse { quiet: false },
        Msg::LinkUse { quiet: true },
        Msg::Addrs { addrs: vec!["192.0.2.7:47920".into(), "[fe80::7]:47920".into()], uport: Some(47920) },
        Msg::Status {
            role: Role::Send,
            name: "Studio".into(),
            accepts: Some(Incoming::Never),
            kind: Some(portal_core::model::DeviceKind::Desktop),
            system: Some("Windows 11 24H2 (build 26100)".into()),
            one_folder: Some(true),
        },
        Msg::Welcome { paired: false },
        Msg::PairAsk,
        Msg::PairReady,
        Msg::PairKey { share: Share([4; 65]) },
        Msg::PairCheck { mac: B32([5; 32]) },
        Msg::PairWrong { tries_left: 2 },
        Msg::PairDone,
        Msg::PairStop { why: None },
        Msg::PairStop { why: Some(portal_core::proto::StopWhy::Expired) },
        Msg::PairStop { why: Some(portal_core::proto::StopWhy::Cancelled) },
        Msg::Offer(Offer {
            tid,
            items: vec![
                OfferItem { name: "Photos".into(), kind: ItemKind::Folder, bytes: 10, files: 2 },
                OfferItem { name: "a.pdf".into(), kind: ItemKind::File, bytes: 5, files: 1 },
            ],
            total_bytes: 15,
            file_count: 3,
            dir_count: 1,
            skipped: vec![SkipNote::new(vec!["Photos".into(), "link".into()], SkipReason::Symlink)],
            sender_role: Role::Both,
            chosen: vec![1, 0],
        }),
        Msg::Accept { tid },
        Msg::Decline { tid, reason: DeclineReason::NoSpace { needed: 10, available: 5 } },
        Msg::Decline { tid, reason: DeclineReason::NotAccepting },
        Msg::Dirs {
            tid,
            entries: vec![DirEntry { path: vec!["Photos".into()], mtime: Some(Mtime { s: 1, ns: 2 }), link: None }],
        },
        Msg::File {
            tid,
            idx: 0,
            path: vec!["Photos".into(), "é.jpg".into()],
            size: 7,
            mtime: None,
            from: 0,
            bundle: false,
        },
        Msg::FileEnd { tid, idx: 0, blake3: B32([9; 32]), changing: false },
        Msg::Done { tid },
        Msg::Complete {
            tid,
            summary: Summary {
                files: 3,
                bytes: 15,
                renamed: 1,
                skipped: 0,
                long_paths: 0,
                saved_in: None,
                renames: vec![],
                skips: vec![],
                missing: Named { count: 1, paths: vec![vec!["Photos".into(), "a.jpg".into()]] },
                changing: Named::default(),
                taken_off: Named { count: 60, paths: vec![vec!["Trip".into()]] },
            },
        },
        Msg::Skip {
            tid,
            idx: 1,
            path: vec!["Photos".into(), "locked.jpg".into()],
            size: 9,
            reason: portal_core::proto::SkipReason::Unreadable,
            why: Some(NotSent::CloudClosed),
            cloud: Some(CloudPlace::OneDrive),
        },
        Msg::Added {
            tid,
            things: vec![AddedThing { id: 3, name: "é.jpg".into(), kind: ItemKind::File, bytes: 7, files: 1 }],
            more: 2,
        },
        Msg::TakeOff { tid, ids: Some(vec![3]) },
        Msg::TakeOff { tid, ids: None },
        Msg::FromCloud {
            tid,
            on: true,
            place: CloudPlace::Icloud,
            files: 3,
            of: 27,
            bytes: 6_500_000,
            total: 58_800_000,
            asks: true,
            added: true,
        },
        Msg::Progress { tid, bytes: 99 },
        Msg::Cancel { tid, reason: CancelReason::User },
        Msg::Cancel { tid, reason: CancelReason::Error { code: "disk_full".into(), msg: "no space".into() } },
    ]
}

#[tokio::test]
async fn every_message_survives_a_round_trip_through_frames() {
    let (mut a, mut b) = tokio::io::duplex(1 << 20);
    for msg in samples() {
        proto::write_frame(&mut a, &Frame::Control(msg.clone())).await.unwrap();
        let got = proto::read_frame(&mut b).await.unwrap();
        assert_eq!(got, Frame::Control(msg));
    }
}

#[tokio::test]
async fn data_frames_carry_raw_bytes() {
    let (mut a, mut b) = tokio::io::duplex(1 << 21);
    let payload: Vec<u8> = (0..proto::MAX_DATA_LEN as usize).map(|i| (i % 251) as u8).collect();
    proto::write_frame(&mut a, &Frame::Data(payload.clone())).await.unwrap();
    assert_eq!(proto::read_frame(&mut b).await.unwrap(), Frame::Data(payload));
}

#[tokio::test]
async fn oversized_frames_are_rejected_before_reading_the_body() {
    let (mut a, mut b) = tokio::io::duplex(64);
    use tokio::io::AsyncWriteExt;
    // Control frame claiming 64 MiB: must fail from the header alone.
    a.write_all(&[1, 0x04, 0x00, 0x00, 0x00]).await.unwrap();
    assert!(proto::read_frame(&mut b).await.is_err());

    let (mut a, mut b) = tokio::io::duplex(64);
    a.write_all(&[2, 0x00, 0x20, 0x00, 0x01]).await.unwrap();
    assert!(proto::read_frame(&mut b).await.is_err());
}

#[tokio::test]
async fn unknown_frame_kinds_are_rejected() {
    let (mut a, mut b) = tokio::io::duplex(64);
    use tokio::io::AsyncWriteExt;
    a.write_all(&[7, 0, 0, 0, 1, 0]).await.unwrap();
    assert!(proto::read_frame(&mut b).await.is_err());
}

#[tokio::test]
async fn a_frame_cut_short_is_an_error() {
    let (mut a, mut b) = tokio::io::duplex(64);
    use tokio::io::AsyncWriteExt;
    a.write_all(&[2, 0, 0, 0, 10, 1, 2, 3]).await.unwrap();
    drop(a);
    assert!(proto::read_frame(&mut b).await.is_err());
}

#[test]
fn unknown_message_types_decode_as_unknown_for_forward_compatibility() {
    let msg: Msg = serde_json::from_str(r#"{"t":"something_new","x":1}"#).unwrap();
    assert_eq!(msg, Msg::Unknown);
}

#[test]
fn malformed_messages_are_errors() {
    assert!(serde_json::from_str::<Msg>(r#"{"t":"accept"}"#).is_err());
    assert!(serde_json::from_str::<Msg>(r#"{"t":"pair_check","mac":"zz"}"#).is_err());
    assert!(serde_json::from_str::<Msg>(r#"{"no_tag":true}"#).is_err());
}

#[test]
fn hello_from_another_protocol_version_is_refused() {
    assert!(proto::check_version(proto::PROTOCOL_VERSION).is_ok());
    assert_eq!(proto::check_version(proto::PROTOCOL_VERSION + 1), Err(ErrorCode::IncompatibleVersion));
    assert_eq!(proto::check_version(0), Err(ErrorCode::IncompatibleVersion));
}

/// Mission 01 builds speak the same protocol version: what they send must
/// still read, and what they expect must still be there.
#[test]
fn files_from_settings_travel_in_fields_mission_01_builds_understand() {
    let old_status = r#"{"t":"status","role":"both","name":"Desk PC"}"#;
    let msg: Msg = serde_json::from_str(old_status).expect("an old Status still reads");
    assert!(matches!(msg, Msg::Status { accepts: None, .. }), "{msg:?}");

    let new = serde_json::to_value(Msg::Status {
        role: Role::Send,
        name: "Desk PC".into(),
        accepts: Some(Incoming::Never),
        kind: None,
        system: None,
        one_folder: None,
    })
    .unwrap();
    assert_eq!(new["role"], "send", "old builds read Never as a computer set to Send and block before offering");
    let decline =
        serde_json::to_value(Msg::Decline { tid: TransferId::from_number(1), reason: DeclineReason::NotAccepting })
            .unwrap();
    assert_eq!(decline["reason"]["why"], "role_send", "old builds show their own blocked screen");
}

/// Fields added during Mission 03 are optional both ways: a build without
/// them still reads (and is read by) one with them.
#[test]
fn resume_prefix_and_saved_folder_are_optional_on_the_wire() {
    let old = r#"{"t":"resume_from","tid":7,"dirs":0,"file":1,"offset":10,"bytes":20}"#;
    match serde_json::from_str::<Msg>(old).unwrap() {
        Msg::ResumeFrom { prefix, offset, .. } => assert_eq!((prefix, offset), (None, 10)),
        other => panic!("{other:?}"),
    }
    let old = r#"{"t":"complete","tid":7,"summary":{"files":1,"bytes":2,"renamed":0,"skipped":0,"long_paths":0}}"#;
    match serde_json::from_str::<Msg>(old).unwrap() {
        Msg::Complete { summary, .. } => {
            assert_eq!((&summary.saved_in, &summary.taken_off), (&None, &Named::default()));
            let again = serde_json::to_string(&Msg::Complete { tid: TransferId::from_number(7), summary }).unwrap();
            assert_eq!(again, old, "with nothing new to say: unchanged");
        }
        other => panic!("{other:?}"),
    }
    let none = Msg::ResumeFrom { tid: TransferId::from_number(7), dirs: 0, file: 1, offset: 0, bytes: 0, prefix: None };
    assert!(!serde_json::to_string(&none).unwrap().contains("prefix"), "left out when there's none");
}

/// Mission 04 §2, no downgrade: the numeric-comparison messages of protocol
/// 2 mean nothing to protocol 3 (they decode as unknown and are dropped).
#[test]
fn the_old_pairing_messages_are_not_understood_any_more() {
    for old in [
        r#"{"t":"pair_request"}"#,
        r#"{"t":"pair_commit","c":"0101010101010101010101010101010101010101010101010101010101010101"}"#,
        r#"{"t":"pair_nonce","n":"0202020202020202020202020202020202020202020202020202020202020202"}"#,
        r#"{"t":"pair_reveal","n":"0303030303030303030303030303030303030303030303030303030303030303"}"#,
        r#"{"t":"pair_confirm","ok":true}"#,
    ] {
        assert_eq!(serde_json::from_str::<Msg>(old).unwrap(), Msg::Unknown, "{old}");
    }
    assert_eq!(proto::PROTOCOL_VERSION, 6, "Mission 08 speaks protocol 6");
}

#[test]
fn a_share_is_exactly_65_bytes() {
    assert!(serde_json::from_str::<Msg>(&format!(r#"{{"t":"pair_key","share":"{}"}}"#, "04".repeat(64))).is_err());
    assert!(serde_json::from_str::<Msg>(&format!(r#"{{"t":"pair_key","share":"{}"}}"#, "04".repeat(66))).is_err());
    assert!(serde_json::from_str::<Msg>(&format!(r#"{{"t":"pair_key","share":"{}"}}"#, "04".repeat(65))).is_ok());
}

/// Mission 07 §4.1: device pictures are gone. A picture message from an
/// older build (or a newer one that brings them back) decodes as unknown and
/// is dropped; it doesn't break the link.
#[test]
fn an_old_picture_message_is_ignored() {
    for old in [
        r#"{"t":"picture","picture":null}"#,
        r#"{"t":"picture","picture":{"kind":"colour","colour":3,"icon":"laptop"}}"#,
    ] {
        assert_eq!(serde_json::from_str::<Msg>(old).unwrap(), Msg::Unknown, "{old}");
    }
}

/// Mission 10 §1.5: a stop says why (the code ran out, or a person
/// cancelled). Nothing before it knows the field, and the wire protocol
/// number stays: both ways of reading it are checked here.
#[test]
fn a_stop_with_a_reason_is_still_a_stop_to_an_older_version() {
    use portal_core::proto::StopWhy;
    // This version's stop, as an older version's `Msg` (a unit `PairStop`) reads it.
    #[derive(Debug, PartialEq, serde::Deserialize)]
    #[serde(tag = "t", rename_all = "snake_case")]
    enum Older {
        PairStop,
        #[serde(other)]
        Unknown,
    }
    for why in [None, Some(StopWhy::Expired), Some(StopWhy::Cancelled)] {
        let wire = serde_json::to_string(&Msg::PairStop { why }).unwrap();
        assert_eq!(serde_json::from_str::<Older>(&wire).unwrap(), Older::PairStop, "{wire}");
    }
    assert_eq!(
        serde_json::to_string(&Msg::PairStop { why: None }).unwrap(),
        r#"{"t":"pair_stop"}"#,
        "unchanged on the wire"
    );
    assert_eq!(
        serde_json::to_string(&Msg::PairStop { why: Some(StopWhy::Expired) }).unwrap(),
        r#"{"t":"pair_stop","why":"expired"}"#
    );
    // An older version's stop, and a reason from a newer one, read here.
    assert_eq!(serde_json::from_str::<Msg>(r#"{"t":"pair_stop"}"#).unwrap(), Msg::PairStop { why: None });
    assert_eq!(
        serde_json::from_str::<Msg>(r#"{"t":"pair_stop","why":"too_many_tries"}"#).unwrap(),
        Msg::PairStop { why: Some(StopWhy::Other) },
        "a reason this version doesn't know is still a stop"
    );
}

/// Mission 11 §2: what beta.4 (the same protocol number) makes of this
/// version's words. It has to read each as if the new part weren't there.
#[test]
fn beta_4_reads_a_hello_and_a_goodbye_from_this_version_as_before() {
    use portal_core::proto::{ByeWhy, CAN_MOVE};
    #[derive(Debug, PartialEq, serde::Deserialize)]
    struct OlderHello {
        proto: u32,
        id: DeviceId,
        name: String,
        os: Os,
        role: Role,
        app: String,
        port: u16,
    }
    #[derive(Debug, PartialEq, serde::Deserialize)]
    #[serde(tag = "t", rename_all = "snake_case")]
    enum Older {
        Hello(OlderHello),
        Bye,
        Superseded,
        #[serde(other)]
        Unknown,
    }
    let hello = |can: Vec<String>| {
        Msg::Hello(Hello {
            proto: 6,
            id: id(),
            name: "Desk PC".into(),
            os: Os::Windows,
            role: Role::Both,
            app: "0.6.0".into(),
            port: 47920,
            can,
            now: Some(1_766_500_000_000),
        })
    };
    let wire = serde_json::to_string(&hello(vec![CAN_MOVE.into()])).unwrap();
    assert!(wire.contains(r#""can":["move"]"#), "{wire}");
    assert!(matches!(serde_json::from_str::<Older>(&wire).unwrap(), Older::Hello(h) if h.port == 47920), "{wire}");
    // …and its hello, without the field, is one that can't
    let old = r#"{"t":"hello","proto":6,"id":"0123456789abcdef0123456789abcdef","name":"Desk PC","os":"windows","role":"both","app":"0.6.0-beta.4","port":47920}"#;
    assert_eq!(
        serde_json::from_str::<Msg>(old).unwrap(),
        Msg::Hello(Hello {
            proto: 6,
            id: id(),
            name: "Desk PC".into(),
            os: Os::Windows,
            role: Role::Both,
            app: "0.6.0-beta.4".into(),
            port: 47920,
            can: vec![],
            now: None,
        })
    );
    for why in [None, Some(ByeWhy::Asleep), Some(ByeWhy::Closed)] {
        let wire = serde_json::to_string(&Msg::Bye { why }).unwrap();
        assert_eq!(serde_json::from_str::<Older>(&wire).unwrap(), Older::Bye, "{wire}");
    }
    assert_eq!(serde_json::to_string(&Msg::Bye { why: None }).unwrap(), r#"{"t":"bye"}"#);
    assert_eq!(serde_json::from_str::<Msg>(r#"{"t":"bye"}"#).unwrap(), Msg::Bye { why: None });
    assert_eq!(
        serde_json::from_str::<Msg>(r#"{"t":"bye","why":"moving_house"}"#).unwrap(),
        Msg::Bye { why: Some(ByeWhy::Other) },
        "a reason this version doesn't know is still a goodbye"
    );
    let addrs = Msg::Addrs { addrs: vec!["192.0.2.7:47920".into()], uport: None };
    for new in [
        Msg::LinkHeard { about: LinkName(7), ms: 2000, spare: true, better: None },
        Msg::LinkUse { quiet: true },
        addrs,
    ] {
        let wire = serde_json::to_string(&new).unwrap();
        assert_eq!(serde_json::from_str::<Older>(&wire).unwrap(), Older::Unknown, "{wire}");
    }
}

/// Mission 12 §5: beta.4 and beta.5 read what this version says as if the new parts weren't there, and
/// what they say reads here.
#[test]
fn beta_5_reads_a_skipped_file_and_a_status_from_this_version_as_before() {
    #[derive(Debug, PartialEq, serde::Deserialize)]
    #[serde(tag = "t", rename_all = "snake_case")]
    enum Older {
        Skip {
            tid: TransferId,
            idx: u64,
            path: Vec<String>,
            size: u64,
            reason: SkipReason,
        },
        Status {
            role: Role,
            name: String,
            #[serde(default)]
            accepts: Option<Incoming>,
        },
        #[serde(other)]
        Unknown,
    }
    let tid = TransferId::from_number(9);
    let read = |m: &Msg| serde_json::from_str::<Older>(&serde_json::to_string(m).unwrap()).unwrap();
    let (path, reason) = (vec!["a.pdf".to_owned()], SkipReason::Unreadable);
    let skip = |why, cloud| Msg::Skip { tid, idx: 0, path: path.clone(), size: 5, reason, why, cloud };
    let new = skip(Some(NotSent::CloudClosed), Some(CloudPlace::OneDrive));
    assert_eq!(read(&new), Older::Skip { tid, idx: 0, path: path.clone(), size: 5, reason });
    let old = r#"{"t":"skip","tid":9,"idx":0,"path":["a.pdf"],"size":5,"reason":"unreadable"}"#;
    assert_eq!(serde_json::from_str::<Msg>(old).unwrap(), skip(None, None));
    assert_eq!(serde_json::to_string(&skip(None, None)).unwrap(), old, "with nothing new to say: unchanged");
    let status = Msg::Status {
        role: Role::Both,
        name: "Desk PC".into(),
        accepts: Some(Incoming::Always),
        kind: None,
        system: None,
        one_folder: Some(true),
    };
    let there = Older::Status { role: Role::Both, name: "Desk PC".into(), accepts: Some(Incoming::Always) };
    assert_eq!(read(&status), there);
    // What's new altogether is ignored there
    for new in samples() {
        if matches!(new, Msg::Added { .. } | Msg::TakeOff { .. } | Msg::FromCloud { .. }) {
            assert_eq!(read(&new), Older::Unknown, "{new:?}");
            assert_eq!(new.transfer_id(), None, "it reaches the node while files move");
        }
    }
    // A cloud and a reason that only a later version knows
    let later = r#"{"path":["a.pdf"],"reason":"unreadable","why":"eaten_by_the_dog","cloud":"box"}"#;
    let note: SkipNote = serde_json::from_str(later).unwrap();
    assert_eq!((note.why, note.cloud), (Some(NotSent::Other), Some(CloudPlace::Other)));
}

/// Mission 12 §20: beta.5 reads an offer that says in which order things were chosen as before, and one without it
/// reads here.
#[test]
fn beta_5_reads_an_offer_from_this_version_as_before() {
    #[derive(Debug, PartialEq, serde::Deserialize)]
    struct Older {
        tid: TransferId,
        items: Vec<OfferItem>,
        total_bytes: u64,
        file_count: u64,
        dir_count: u64,
        skipped: Vec<SkipNote>,
        sender_role: Role,
    }
    let offers = || samples().into_iter().filter_map(|m| if let Msg::Offer(o) = m { Some(o) } else { None });
    let new = offers().next().unwrap();
    assert_eq!(new.chosen, [1, 0]);
    let there: Older = serde_json::from_str(&serde_json::to_string(&Msg::Offer(new.clone())).unwrap()).unwrap();
    let Offer { tid, items, total_bytes, file_count, dir_count, skipped, sender_role, .. } = new.clone();
    assert_eq!(there, Older { tid, items, total_bytes, file_count, dir_count, skipped, sender_role });
    let old = r#"{"t":"offer","tid":9,"items":[{"name":"a.pdf","kind":"file","bytes":5,"files":1}],"total_bytes":5,"file_count":1,"dir_count":0,"skipped":[],"sender_role":"both"}"#;
    let read: Msg = serde_json::from_str(old).unwrap();
    assert!(matches!(&read, Msg::Offer(o) if o.chosen.is_empty()));
    assert_eq!(serde_json::to_string(&read).unwrap(), old, "with nothing new to say: unchanged");
}

/// Mission 11 §12.7: the log says how far apart the two clocks are.
#[test]
fn how_far_apart_two_clocks_are_in_words() {
    use portal_core::proto::clock_words;
    assert_eq!(clock_words(-420), "same clock");
    assert_eq!(clock_words(2_140), "its clock is 2.1 s ahead");
    assert_eq!(clock_words(-61_000), "its clock is 61.0 s behind");
    assert_eq!(clock_words(i64::MIN), format!("its clock is {:.1} s behind", i64::MIN.unsigned_abs() as f64 / 1000.0));
}
