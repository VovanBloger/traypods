//! Synthetic input only. No Win32 discovery code is compiled for this target.
use super::*;
use crate::handoff::{self, Review};
use traypods_aap_service::preparation::{Choice, Inventory, Radio};

const SID: &str = "S-1-5-21-10-20-30-1001";
const NODE: &str = r"BTHENUM\{0000110B-0000-1000-8000-00805F9B34FB}_VID&0001004C_PID&200A\7&458DEF&0&020000000001_C00000000";
fn radio() -> Radio {
    Radio {
        instance: r"USB\VID_1234&PID_7001\LABONLY".into(),
        parent: r"USB\ROOT_HUB30\LAB".into(),
        container: 1,
        inf: "BTH.INF".into(),
        section: "BTHUSB".into(),
        service: "BthUsb".into(),
        version: 0x000a000000010001,
        winusb: 0x000a000065000001,
    }
}
fn rows(reverse: bool) -> Res<Inventory> {
    let mut second = radio();
    second.instance.push('2');
    second.container = 2;
    let a = Choice::build(radio(), NODE, SID).map_err(|_| Fault::Plan)?;
    let b = Choice::build(second, &NODE.replace("000001_C", "000002_C"), SID)
        .map_err(|_| Fault::Plan)?;
    let mut items = Inventory::default();
    for c in if reverse { [b, a] } else { [a, b] } {
        items.add(c).map_err(|_| Fault::Conflict)?
    }
    Ok(items)
}
pub(super) fn exercise() -> Res<()> {
    let db = Sim::default();
    let inventory = rows(false)?;
    prove(inventory.choices().len() == 2 && inventory.selected(None).is_none())?;
    let selected = inventory.selected(Some(0)).ok_or(Fault::Plan)?;
    let data = selected.plan();
    prove(data == PLAN && engine::preview(&db, &data)?.contains("LABONLY"))?;
    let now = rows(true)?;
    prove(now.refresh(selected).as_deref() == Ok(PLAN))?;
    prove(Inventory::default().refresh(selected).is_err())?;
    let key = Review::new(&data, Some(selected))?;
    let mut sent = 0;
    handoff::offer(
        key,
        |retry| Ok(!retry),
        |arg| {
            sent += 1;
            let ticket = handoff::route(Some(arg.as_bytes()), true)?.ok_or(Fault::Conflict)?;
            prove(
                ticket.find(&now)?.same(selected)
                    && handoff::existing(Some(ticket)).is_err()
                    && ticket.require_manual(&data).is_err(),
            )?;
            Ok(true)
        },
    )?;
    prove(sent == 1)?;
    prove(db.clean() && db.change_count == 0 && db.moves == 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn selected() -> Choice {
        Choice::build(radio(), NODE, SID).unwrap()
    }
    #[test]
    fn preparation_round_trip_and_explicit_selection() {
        exercise().unwrap();
        let mut one = Inventory::default();
        one.add(selected()).unwrap();
        assert!(one.selected(None).is_none());
        assert!(one.selected(Some(1)).is_none());
        let c = one.selected(Some(0)).unwrap();
        assert_eq!(c.plan(), PLAN);
        let label = c.label();
        assert!(
            label.contains("AirPods Max") && label.contains("0001") && label.contains("LABONLY")
        );
        assert!(!label.contains(SID) && !label.contains("020000000001"));
    }
    #[test]
    fn preparation_installs_only_the_selected_pair_on_the_simulator() {
        let list = rows(false).unwrap();
        let mut db = Sim::default();
        let second = list.selected(Some(1)).unwrap();
        let data = second.plan();
        let summary = engine::preview(&db, &data).unwrap();
        assert!(summary.contains("LABONLY2"));
        assert_eq!(engine::enroll(&data).unwrap().pairs(), 1);
        assert_eq!(
            engine::confirmed(&mut db, &data, PLAN, ID),
            Err(Fault::Conflict)
        );
        assert!(db.clean() && db.moves == 0);
        let current = rows(true).unwrap().refresh(second).unwrap();
        assert_eq!(
            engine::confirmed(&mut db, &data, &current, ID),
            Ok(Outcome::Installed)
        );
        assert_eq!(db.take(), Ok(Outcome::Removed));
        assert!(db.clean());
    }
    #[test]
    fn preparation_never_uses_a_name_or_a_nearby_ble_advertisement() {
        for bad in ["AirPods Max", "", r"USB\VID_1234&PID_7001\LABONLY"] {
            assert!(Choice::build(radio(), bad, SID).is_err())
        }
        for (field, bad) in [
            ("110B", "110A"),
            ("004C", "FFFF"),
            ("200A", "2002"),
            ("200A", "200A_FAKE"),
            ("000001_C", "000001_"),
            ("020000000001", "000000000000"),
            ("020000000001", "FFFFFFFFFFFF"),
            ("_C00000000", "_C0000000G"),
            ("458DEF", "A\\B"),
        ] {
            assert!(
                Choice::build(radio(), &NODE.replace(field, bad), SID).is_err(),
                "{bad}"
            );
        }
    }
    #[test]
    fn preparation_accepts_all_eight_supported_model_codes() {
        for model in [
            "200A", "201F", "202D", "200E", "2014", "2024", "2027", "201B",
        ] {
            let node = NODE.replace("200A", model).to_ascii_lowercase();
            let c = Choice::build(radio(), &node, SID).unwrap();
            assert!(c.label().contains("AirPods"));
            let expected = core::str::from_utf8(PLAN)
                .unwrap()
                .replace("200a", &model.to_ascii_lowercase());
            assert_eq!(c.plan(), expected.as_bytes());
        }
    }
    #[test]
    fn preparation_rejects_ambiguous_pairs_or_display_collisions() {
        let mut inventory = Inventory::default();
        inventory.add(selected()).unwrap();
        assert!(inventory.add(selected()).is_err());
        assert!(inventory
            .add(Choice::build(radio(), &NODE.replace("0200", "0300"), SID).unwrap())
            .is_err());
        let mut other = radio();
        other.container += 1;
        assert!(inventory
            .add(Choice::build(other, &NODE.replace("000001_C", "000002_C"), SID).unwrap())
            .is_err());
    }
    #[test]
    fn preparation_rejects_stale_radio_driver_operator_and_stereo() {
        let sel = selected();
        for i in 0..8 {
            let mut r = radio();
            let mut sid = SID;
            let mut id = NODE.to_owned();
            match i {
                0 => r.version += 1,
                1 => r.winusb += 1,
                2 => r.instance.push('B'),
                3 => r.container += 1,
                4 => sid = "S-1-5-21-10-20-30-1002",
                5 => id = id.replace("458DEF", "458DED"),
                6 => id = id.replace("200A", "201F"),
                _ => r.parent.push('2'),
            }
            let mut now = Inventory::default();
            now.add(Choice::build(r, &id, sid).unwrap()).unwrap();
            assert!(now.refresh(&sel).is_err());
            let ticket = Review::new(&sel.plan(), Some(&sel)).unwrap();
            assert!(matches!(ticket.find(&now), Err(Fault::Conflict)));
        }
    }
    #[test]
    fn preparation_rejects_composites_unknown_parents_and_injected_fields() {
        for i in 0..8 {
            let mut r = radio();
            match i {
                0 => r.instance = r.instance.replace("7001", "7001&MI_00"),
                1 => r.version = 0,
                2 => r.winusb = 0,
                3 => r.parent = r"USB\VID_1111&PID_2222\HUB".into(),
                4 => r.service = "other".into(),
                5 => r.inf = r"..\bth.inf".into(),
                6 => r.container = 0,
                _ => r.section = "BTHUSB\nbridge=x".into(),
            }
            assert!(Choice::build(r, NODE, SID).is_err());
        }
        assert!(
            Choice::build(radio(), NODE, &format!("{SID}\nheadset=020000000002/200a")).is_err()
        );
    }
    #[test]
    fn preparation_limits_the_number_of_visible_choices() {
        let mut inventory = Inventory::default();
        for i in 1..=9 {
            let id = NODE.replace("000001_C", &format!("00000{i}_C"));
            assert_eq!(
                inventory
                    .add(Choice::build(radio(), &id, SID).unwrap())
                    .is_ok(),
                i <= 8
            );
        }
    }

    fn ticket() -> Review {
        Review::new(PLAN, Some(&selected())).unwrap()
    }
    #[test]
    fn close_preview_does_not_request_elevation() {
        handoff::offer(
            ticket(),
            |retry| {
                assert!(!retry);
                Ok(false)
            },
            |_| panic!(),
        )
        .unwrap();
    }
    #[test]
    fn cancelled_uac_never_retries_by_itself() {
        let mut presses = vec![false, true].into_iter();
        let mut calls = 0;
        handoff::offer(
            ticket(),
            |retry| {
                assert_eq!(presses.next(), Some(retry));
                Ok(!retry)
            },
            |_| {
                calls += 1;
                Ok(false)
            },
        )
        .unwrap();
        assert_eq!(calls, 1);
        assert_eq!(presses.next(), None);
    }
    #[test]
    fn retry_after_denial_keeps_second_pair_even_after_reordering() {
        let old = rows(false).unwrap();
        let choice = old.selected(Some(1)).unwrap();
        let key = Review::new(&choice.plan(), Some(choice)).unwrap();
        let mut calls = 0;
        let mut db = Sim::default();
        let mut presses = vec![false, true].into_iter();
        handoff::offer(
            key,
            |retry| {
                assert_eq!(presses.next(), Some(retry));
                Ok(true)
            },
            |arg| {
                calls += 1;
                assert_eq!(arg, key.argument());
                if calls == 1 {
                    return Ok(false);
                }
                let review = handoff::route(Some(arg.as_bytes()), true)?.unwrap();
                let now = rows(true)?;
                let row = review.find(&now)?;
                assert!(row.same(choice));
                let bytes = row.plan();
                assert!(engine::preview(&db, &bytes)?.contains("LABONLY2"));
                assert!(db.clean() && db.moves == 0 && db.change_count == 0);
                let current = rows(false)?.refresh(row).unwrap();
                assert_eq!(
                    engine::confirmed(&mut db, &bytes, &current, ID),
                    Ok(Outcome::Installed)
                );
                assert_eq!(db.take(), Ok(Outcome::Removed));
                Ok(true)
            },
        )
        .unwrap();
        assert!(db.clean() && calls == 2);
    }
    #[test]
    fn handoff_selects_only_exact_source_and_profile() {
        let auto = ticket();
        let manual = Review::new(PLAN, None).unwrap();
        assert!(manual.require_manual(PLAN).is_ok());
        assert!(manual.require_manual(&PLAN[1..]).is_err());
        assert!(auto.require_manual(PLAN).is_err());
        assert!(manual.find(&rows(false).unwrap()).is_err());
        assert!(auto.find(&Inventory::default()).is_err());
    }
    #[test]
    fn malformed_argument_or_wrong_privileges_stop_before_review() {
        let s = ticket().argument();
        let h = s.strip_prefix("--review-v1=").unwrap();
        assert!(
            h.len() == 64
                && h.bytes()
                    .all(|x| x.is_ascii_hexdigit() && !x.is_ascii_uppercase())
        );
        for bad in [
            "".to_owned(),
            s[1..].to_owned(),
            s[0..s.len() - 1].to_owned(),
            format!("{s}0"),
            format!("{s} --install"),
            format!("--review-v1=A{}", &h[1..]),
            format!("--review-v1=/{}", &h[1..]),
            s.replace("v1", "v2"),
        ] {
            assert!(matches!(
                handoff::route(Some(bad.as_bytes()), true),
                Err(Fault::Conflict)
            ));
        }
        assert!(matches!(
            handoff::route(Some(s.as_bytes()), false),
            Err(Fault::Permission)
        ));
        for admin in [true, false] {
            assert!(handoff::route(None, admin).unwrap().is_none());
        }
    }
    #[test]
    fn review_must_not_turn_into_recovery_or_removal() {
        assert!(handoff::existing(None).is_ok());
        assert_eq!(handoff::existing(Some(ticket())), Err(Fault::Conflict));
    }
    #[test]
    fn launcher_failure_does_not_fall_back_to_install() {
        let mut calls = 0;
        assert_eq!(
            handoff::offer(
                ticket(),
                |_| Ok(true),
                |_| {
                    calls += 1;
                    Err(Fault::Trust)
                }
            ),
            Err(Fault::Trust)
        );
        assert_eq!(calls, 1);
    }
}
