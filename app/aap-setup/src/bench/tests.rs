use super::*;
use crate::{
    pack::PACKED,
    receipt::{Phase, LEN, OEM_LIMIT},
};
fn package() -> Package {
    Package::decode(PACKED).unwrap()
}
fn ready() -> Sim {
    let mut s = Sim::default();
    assert_eq!(s.add(&package()), Ok(Outcome::Installed));
    s
}
#[test]
fn seven_steps_before_after_and_deferred_uninstalls() {
    assert_eq!(matrix(&package()), Ok((12, 2, 7)));
}
#[test]
fn repeated_installation_and_removal_are_idempotent() {
    let p = package();
    let mut db = Sim::default();
    for _ in 0..32 {
        assert_eq!(db.add(&p), Ok(Outcome::Installed));
        assert_eq!(db.add(&p), Ok(Outcome::Unchanged));
        assert_eq!(db.take(), Ok(Outcome::Removed));
        assert_eq!(db.take(), Ok(Outcome::Absent));
        assert!(db.clean());
    }
    assert_eq!(db.change_count, 32 * 14);
}
#[test]
fn reject_all_truncations_and_individual_bit_errors() {
    let good = ready().raw.unwrap();
    for n in 0..LEN {
        assert!(Receipt::decode(&good[..n]).is_none())
    }
    for i in 0..LEN * 8 {
        let mut altered = good;
        altered[i / 8] ^= 1 << (i % 8);
        assert!(Receipt::decode(&altered).is_none());
    }
}
#[test]
fn impossible_receipt_combinations_are_rejected() {
    let r = ready().read().unwrap().unwrap();
    for x in [
        Receipt { count: 0, ..r },
        Receipt {
            incomplete: true,
            ..r
        },
        Receipt { count: 8, ..r },
        Receipt {
            published: [None, Some(1)],
            ..r
        },
        Receipt {
            published: [Some(1), Some(1)],
            ..r
        },
        Receipt {
            published: [Some(OEM_LIMIT + 1), Some(1)],
            ..r
        },
        Receipt { plan: [0; 32], ..r },
    ] {
        assert!(x.encode().is_none())
    }
}
#[test]
fn malformed_or_replaced_plan_cannot_retarget_a_service() {
    let p = package();
    let mut db = Sim::default();
    for n in [0, 8, 61, PLAN.len() - 1] {
        assert_eq!(
            engine::install(&mut db, &p, &PLAN[..n], ID),
            Err(Fault::Plan)
        )
    }
    assert!(db.clean());
    assert_eq!(db.add(&p), Ok(Outcome::Installed));
    let other = core::str::from_utf8(PLAN)
        .unwrap()
        .replace("LABONLY", "OTHER");
    assert_eq!(
        engine::install(&mut db, &p, other.as_bytes(), ID),
        Err(Fault::Conflict)
    );
    assert_eq!(db.change_count, 7);
}
#[test]
fn unsafe_inbox_plan_fails_before_first_journal_write() {
    let p = package();
    let plan = core::str::from_utf8(PLAN).unwrap();
    let mut db = Sim::default();
    for (field, invalid) in [
        ("winusb.inf", r"other\winusb.inf"),
        ("|WINUSB|", "|Other|"),
        ("000a000065000001", "0000000000000000"),
        (
            "a5dcbf10653011d2901f00c04fb951ed",
            "00000000000000000000000000000002",
        ),
    ] {
        let bad = plan.replace(field, invalid);
        assert_eq!(
            engine::install(&mut db, &p, bad.as_bytes(), ID),
            Err(Fault::Plan)
        );
        assert!(db.clean());
        assert_eq!((db.moves, db.change_count), (0, 0));
    }
}
#[test]
fn different_bridge_requires_completed_removal() {
    let p = package();
    let oem = core::str::from_utf8(PLAN)
        .unwrap()
        .replace(
            "a5dcbf10653011d2901f00c04fb951ed",
            "00000000000000000000000000000002",
        )
        .replace(
            "winusb.inf|WINUSB|winusb|000a000065000001",
            "oem144.inf|LabStub|winusb|000a000000010002",
        );
    for (first, second) in [(PLAN, oem.as_bytes()), (oem.as_bytes(), PLAN)] {
        let mut db = Sim::default();
        assert_eq!(
            engine::install(&mut db, &p, first, ID),
            Ok(Outcome::Installed)
        );
        let receipt = db.raw;
        assert_eq!(
            engine::install(&mut db, &p, second, ID),
            Err(Fault::Conflict)
        );
        assert_eq!(db.raw, receipt);
        assert_eq!(db.change_count, 7);
        assert_eq!(db.take(), Ok(Outcome::Removed));
        assert!(db.clean());
    }
}
#[test]
fn unconfirmed_inbox_return_blocks_failed_launch_cleanup() {
    let p = package();
    let mut db = Sim {
        fail: Some((Step::Start, true)),
        recovery: true,
        ..Sim::default()
    };
    let pending = Ok(Outcome::Pending(Fault::ReturnPending));
    assert_eq!(db.add(&p), pending);
    let r = db.read().unwrap().unwrap();
    assert_eq!(r.phase, Phase::Returning);
    assert_eq!(r.plan, crate::digest::sha(PLAN).unwrap());
    assert!(r.incomplete);
    assert_eq!(db.add(&p), Ok(Outcome::Pending(Fault::Journal)));
    assert_eq!(db.take(), pending);
    assert_eq!(db.state, [ID.get(); 7]);
    assert_eq!(db.change_count, 7);
    db.recovery = false;
    assert_eq!(db.take(), Ok(Outcome::Recovered));
    assert!(db.clean());
}
#[test]
fn never_overwrite_a_broken_receipt() {
    let mut s = ready();
    s.raw.as_mut().unwrap()[37] ^= 1;
    let raw = s.raw;
    assert_eq!(s.take(), Err(Fault::Journal));
    assert_eq!(s.add(&package()), Err(Fault::Journal));
    assert_eq!(s.raw, raw);
    assert_eq!(s.change_count, 7);
}
#[test]
fn cannot_change_an_object_replaced_by_its_owner() {
    for step in STEPS {
        let mut s = ready();
        let i = ordinal(step);
        s.state[i] = 189;
        assert_eq!(s.take(), Ok(Outcome::Pending(Fault::Conflict)));
        assert_eq!(s.state[i], 189);
        assert!(s.raw.is_some());
        assert_eq!(s.add(&package()), Ok(Outcome::Pending(Fault::Journal)));
        assert_eq!(s.state[i], 189);
    }
}
#[test]
fn stop_when_settings_or_recovery_are_in_use() {
    let mut s = ready();
    s.recovery = true;
    for _ in 0..3 {
        assert_eq!(s.take(), Ok(Outcome::Pending(Fault::ReturnPending)));
        assert_eq!(s.state, [71; 7]);
        assert_eq!(s.change_count, 7);
    }
    s.recovery = false;
    assert_eq!(s.take(), Ok(Outcome::Recovered));
}
#[test]
fn no_pending_return_allows_a_fresh_claim() {
    let p = package();
    let mut s = Sim {
        deferred: Some(Step::Root),
        ..Sim::default()
    };
    assert_eq!(s.add(&p), Ok(Outcome::Pending(Fault::Reboot)));
    assert_eq!(s.read().unwrap().unwrap().phase, Phase::AwaitingUsb);
    assert_eq!(s.add(&p), Ok(Outcome::Pending(Fault::Journal)));
    assert_eq!(s.take(), Ok(Outcome::Recovered));
    assert!(s.clean());
}
#[test]
fn usb_restart_only_resumes_a_proven_controller_once() {
    let mut s = Sim {
        deferred: Some(Step::Root),
        ..Sim::default()
    };
    assert_eq!(s.add(&package()), Ok(Outcome::Pending(Fault::Reboot)));
    let paused = s.read().unwrap().unwrap();
    assert_eq!(paused.phase, Phase::AwaitingUsb);
    assert_eq!(
        engine::resume(&mut s, paused, b"different"),
        Err(Fault::Conflict)
    );
    s.conflict = true;
    assert_eq!(engine::resume(&mut s, paused, PLAN), Err(Fault::Device));
    s.conflict = false;
    assert_eq!(s.read(), Ok(Some(paused)));
    assert_eq!(s.change_count, 4);
    let mut broken = s.clone();
    broken.fail = Some((Step::Start, true));
    assert_eq!(
        engine::resume(&mut broken, paused, PLAN),
        Ok(Outcome::RolledBack(Fault::Start))
    );
    assert!(broken.clean());
    assert_eq!(engine::resume(&mut s, paused, PLAN), Ok(Outcome::Installed));
    assert_eq!(s.change_count, 7);
    assert_eq!(engine::resume(&mut s, paused, PLAN), Err(Fault::Conflict));
    assert_eq!(s.take(), Ok(Outcome::Removed));
    assert!(s.clean());
}
#[test]
fn interruption_before_and_after_every_store_operation() {
    let p = package();
    let mut base = ready();
    let writes = base.moves;
    base.take().unwrap();
    for cut in 1..=base.moves {
        for after in [false, true] {
            let mut s = Sim {
                fail_save: cut,
                fail_saved: after,
                ..Sim::default()
            };
            let first = s.add(&p);
            if cut > writes {
                assert_eq!(first, Ok(Outcome::Installed));
                let _ = s.take();
            }
            let result = s.take();
            if result == Ok(Outcome::Pending(Fault::UnknownOwner)) {
                let r = s.read().unwrap().unwrap();
                assert!(r.incomplete);
                assert!(STEPS[r.count as usize - 1].driver().is_some());
            } else {
                assert!(s.clean(), "cut={cut} after={after} result={result:?}");
            }
        }
    }
}
mod crash;

#[test]
fn preview_distinguishes_identical_models_and_does_not_persist() {
    let db = Sim::default();
    let original = core::str::from_utf8(PLAN).unwrap();
    let other = original.replace("LABONLY", "LABSECOND");
    let first = engine::preview(&db, PLAN).unwrap();
    let second = engine::preview(&db, other.as_bytes()).unwrap();
    assert_ne!(first, second);
    assert!(first.contains("LABONLY") && first.contains("bth.inf → winusb.inf"));
    assert!(second.contains("LABSECOND"));
    assert!(!first.contains("S-1-") && !first.contains("020000000001"));
    assert_eq!((db.moves, db.change_count), (0, 0));
    assert!(db.clean());
}
#[test]
fn invalid_preview_and_changes_after_confirmation_cannot_start() {
    let mut db = Sim::default();
    assert_eq!(engine::preview(&db, b""), Err(Fault::Plan));
    engine::preview(&db, PLAN).unwrap();
    for field in ["LABONLY", "020000000001", "1001\nheadset"] {
        let other = core::str::from_utf8(PLAN).unwrap().replace(field, "OTHER");
        assert_eq!(
            engine::confirmed(&mut db, PLAN, other.as_bytes(), ID),
            Err(Fault::Conflict)
        );
    }
    db.conflict = true;
    assert_eq!(engine::preview(&db, PLAN), Err(Fault::Conflict));
    assert_eq!(
        engine::confirmed(&mut db, PLAN, PLAN, ID),
        Err(Fault::Conflict)
    );
    assert!(db.clean());
    assert_eq!((db.moves, db.change_count), (0, 0));
}
#[test]
fn new_receipt_after_preview_blocks_fresh_install() {
    let mut db = Sim::default();
    engine::preview(&db, PLAN).unwrap();
    assert_eq!(
        engine::confirmed(&mut db, PLAN, PLAN, ID),
        Ok(Outcome::Installed)
    );
    let installed = db.raw;
    assert_eq!(engine::preview(&db, PLAN), Err(Fault::Journal));
    assert_eq!(
        engine::confirmed(&mut db, PLAN, PLAN, ID),
        Err(Fault::Conflict)
    );
    assert_eq!(db.raw, installed);
    assert_eq!(db.change_count, 7);
    db.take().unwrap();
    assert!(db.clean());
}

#[test]
fn v1_upgrade_cannot_authorize_kernel_service_deletion() {
    let r = ready().read().unwrap().unwrap();
    let mut old = [0u8; 164];
    old[..132].copy_from_slice(&r.encode().unwrap()[..132]);
    old[..8].copy_from_slice(b"TP-AIR01");
    let sum = crate::digest::sha(&old[..132]).unwrap();
    old[132..].copy_from_slice(&sum);
    let recovered = Receipt::decode(&old).unwrap();
    assert_eq!(recovered.bindings, [[0; 32]; 2]);
    assert_eq!(r.id, recovered.id);
    assert_eq!(r.published, recovered.published);
    old[128] ^= 1;
    assert!(Receipt::decode(&old).is_none());
}
#[test]
fn both_bindings_survive_package_removal_and_interrupted_file_cleanup() {
    let mut db = ready();
    let r = db.read().unwrap().unwrap();
    let expected = [[1; 32], [2; 32]];
    let active = Receipt {
        bindings: expected,
        ..r
    };
    db.write(Some(r), Some(active)).unwrap();
    db.block = Some(Step::Files);
    assert_eq!(db.take(), Ok(Outcome::Pending(Fault::Busy)));
    let torn = db.read().unwrap().unwrap();
    assert_eq!(torn.published, [None, None]);
    assert_eq!(torn.bindings, expected);
    assert_eq!(torn.phase, Phase::Returning);
    assert_eq!(torn.count, 1);
    db.block = None;
    assert_eq!(db.take(), Ok(Outcome::Recovered));
    assert!(db.clean());
}
#[test]
fn incomplete_or_duplicate_bindings_are_never_authoritative() {
    let r = ready().read().unwrap().unwrap();
    for bindings in [[[1; 32], [0; 32]], [[0; 32], [1; 32]], [[1; 32], [1; 32]]] {
        assert!(Receipt { bindings, ..r }.encode().is_none())
    }
    let mut raw = Receipt {
        bindings: [[1; 32], [2; 32]],
        ..r
    }
    .encode()
    .unwrap();
    raw[132] ^= 1;
    assert!(Receipt::decode(&raw).is_none());
}

#[test]
fn shared_packages_survive_the_journal_and_cannot_be_claimed() {
    use crate::receipt::Shared;
    let active = ready().read().unwrap().unwrap();
    let shared = Shared {
        upgrade: false,
        original: active.published.map(Option::unwrap),
        node: [42; 32],
    };
    let saved = Receipt {
        shared: Some(shared),
        ..active
    };
    let raw = saved.encode().unwrap();
    assert_eq!(Receipt::decode(&raw), Some(saved));
    for wrong in [
        Shared {
            upgrade: true,
            ..shared
        },
        Shared {
            node: [0; 32],
            ..shared
        },
        Shared {
            original: [100, 100],
            ..shared
        },
        Shared {
            original: [600, 601],
            ..shared
        },
    ] {
        assert!(Receipt {
            shared: Some(wrong),
            ..active
        }
        .encode()
        .is_none());
    }
    let upgrade = Shared {
        upgrade: true,
        original: [501, 502],
        ..shared
    };
    for n in 0..=7 {
        let r = Receipt {
            shared: Some(upgrade),
            count: n,
            phase: Phase::Returning,
            published: [
                if n >= 2 { active.published[0] } else { None },
                if n >= 3 { active.published[1] } else { None },
            ],
            ..active
        };
        assert_eq!(Receipt::decode(&r.encode().unwrap()), Some(r));
    }
    for pos in [123, 196, 200, 204, 235, 236, 267] {
        let mut damaged = raw;
        damaged[pos] ^= 1;
        assert!(Receipt::decode(&damaged).is_none());
    }
}
#[test]
fn v2_upgrade_never_infers_shared_ownership() {
    let r = ready().read().unwrap().unwrap();
    let mut old = [0u8; 228];
    old[..196].copy_from_slice(&r.encode().unwrap()[..196]);
    old[..8].copy_from_slice(b"TP-AIR02");
    let proof = crate::digest::sha(&old[..196]).unwrap();
    old[196..].copy_from_slice(&proof);
    assert_eq!(Receipt::decode(&old), Some(r));
    old[123] = 1;
    let proof = crate::digest::sha(&old[..196]).unwrap();
    old[196..].copy_from_slice(&proof);
    assert!(Receipt::decode(&old).is_none());
}
