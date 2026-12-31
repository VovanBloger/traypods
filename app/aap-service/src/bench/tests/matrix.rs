//! Synthetic identity and power-loss scenarios. No PnP or physical radios.
//! Build tokens below vary the driver records only. They do NOT emulate an OS.
use super::*;
use crate::contract::{Phase, Target};
use traypods_aap_service::preparation::{Choice, Inventory, Radio};
use DriverState::*;

const SID: &str = "S-1-5-21-10-20-30-1001";
const HEADSETS: [u16; 8] = [
    0x200a, 0x201f, 0x202d, 0x200e, 0x2014, 0x2024, 0x2027, 0x201b,
];
const HUBS: [&str; 3] = ["ROOT_HUB", "ROOT_HUB20", "ROOT_HUB30"];
const VERSIONS: [u16; 5] = [19045, 22631, 26100, 26200, 26300];

// Device identifiers intentionally synthetic. A bus ID is not certification of a product.
struct Case {
    adapter: u16,
    hub: &'static str,
    build: u16,
    headset: u16,
}
impl Case {
    fn port(&self) -> u32 {
        [1, 2, 7, 10, 16, 256][self.adapter as usize]
    }
    fn radio(&self) -> Radio {
        let id = self.adapter;
        let intel = id % 2 == 1;
        Radio {
            instance: format!(
                r"USB\VID_{:04X}&PID_{:04X}\5&ABCD123&0&{}",
                0xf100 + id,
                0xe201 + id,
                self.port()
            ),
            parent: format!(r"USB\{}\4&1{:06X}&0&0", self.hub, id),
            container: 0x1000 + u128::from(id),
            inf: if intel {
                format!("oem{}.inf", id + 13)
            } else {
                "bth.inf".into()
            },
            section: if intel { "LAB_IBT" } else { "BTHUSB" }.into(),
            service: if intel { "ibtusb" } else { "bthusb" }.into(),
            version: identity::version(&format!("10.0.{}.{}", self.build, id + 1)).unwrap(),
            winusb: identity::version(&format!("10.0.{}.1", self.build)).unwrap(),
        }
    }
    fn endpoint(&self) -> String {
        format!(
            r"BTHENUM\{{0000110B-0000-1000-8000-00805F9B34FB}}_VID&0001004C_PID&{:04X}\8&ABC&0&02000000{:04X}_C00000001",
            self.headset,
            self.adapter + 1
        )
    }
    fn choice(&self) -> Choice {
        Choice::build(self.radio(), &self.endpoint(), SID).unwrap()
    }
    fn target(&self) -> Target {
        let bytes = self.choice().plan();
        Profile::parse(core::str::from_utf8(&bytes).unwrap())
            .unwrap()
            .target
    }
    fn db(&self) -> Fake {
        let db = Fake::new();
        db.inner.borrow_mut().matrix_target = Some(self.target());
        db
    }
    fn record(&self) -> Record {
        Record {
            target: self.target(),
            ..record()
        }
    }
}
fn each(mut test: impl FnMut(&Case)) {
    let mut count = 0;
    for adapter in 0..6 {
        for hub in HUBS {
            for build in VERSIONS {
                for headset in HEADSETS {
                    test(&Case {
                        adapter,
                        hub,
                        build,
                        headset,
                    });
                    count += 1;
                }
            }
        }
    }
    assert_eq!(count, 720);
}

#[test]
fn switch_and_return_with_real_plan_parser() {
    each(|case| {
        let db = case.db();
        let mut s = Supervisor::default();
        let mut p = ReturnPath::new(db.clone(), case.record());
        let mut lease = p.start(&mut s, 0).unwrap();
        p.worker_started();
        s.heartbeat(&mut p, &mut lease, 300).unwrap();
        assert_eq!(p.handback(&mut s, 301), Err(Fault::Busy));
        p.worker_gone();
        assert_eq!(p.handback(&mut s, 302), Ok(Outcome::Restored));
        assert_eq!(p.handback(&mut s, 303), Ok(Outcome::Clean));
        db.verify().unwrap();
    })
}
#[test]
fn two_radios_reorder_replacement_and_disappearance() {
    each(|c| {
        let alt = Case {
            adapter: (c.adapter + 1) % 6,
            ..*c
        };
        let chosen = c.choice();
        let mut new_list = Inventory::default();
        new_list.add(alt.choice()).unwrap();
        assert!(new_list.refresh(&chosen).is_err());
        new_list.add(c.choice()).unwrap();
        assert_eq!(new_list.refresh(&chosen).unwrap(), chosen.plan());
        assert!(new_list.add(c.choice()).is_err());
        let target = c.target();
        for mut sibling in [c.radio(), alt.radio()] {
            sibling.instance.push('B');
            let mut inv = Inventory::default();
            inv.add(Choice::build(sibling, &c.endpoint(), SID).unwrap())
                .unwrap();
            assert!(inv.refresh(&chosen).is_err());
        }
        let db = alt.db();
        let mut path = ReturnPath::new(db.clone(), c.record());
        assert!(path.start(&mut Supervisor::default(), 0).is_err());
        assert_eq!(db.inner.borrow().changes, 0);
        assert!(db.stored().unwrap().is_none());
        for variant in 0..4 {
            let mut other = target.clone();
            match variant {
                0 => other.instance.push('F'),
                1 => other.container += 100,
                2 => other.parent.push('1'),
                _ => other.bridge.version += 1,
            }
            let state = Snapshot {
                instance: &other.instance,
                parent: &other.parent,
                container: other.container,
                driver: Some(&other.bridge),
                class: identity::USB_DEVICE,
                started: true,
                unconfigured: false,
            }
            .classify(&target);
            assert_eq!(state, Foreign);
            let mut r = c.record();
            r.phase = Phase::Live;
            let db = c.db();
            {
                let mut world = db.inner.borrow_mut();
                world.journal = Some(r.pack());
                world.state = state;
            }
            assert!(recovery::replay(db.clone()).is_err());
            assert_eq!(db.stored().unwrap(), Some(r.pack()));
            assert_eq!(db.inner.borrow().returns, 0);
        }
    })
}
#[test]
fn surprise_removal_while_running_then_restart() {
    each(|c| {
        for transient in [Absent, Transition] {
            let db = c.db();
            let mut s = Supervisor::default();
            let mut p = ReturnPath::new(db.clone(), c.record());
            let mut lease = p.start(&mut s, 0).unwrap();
            p.worker_started();
            db.inner.borrow_mut().state = transient;
            assert!(s.heartbeat(&mut p, &mut lease, 99).is_err());
            p.worker_gone();
            drop(p);
            let saved = db.stored().unwrap().unwrap();
            assert!(recovery::replay(db.clone()).is_err());
            assert_eq!(db.stored().unwrap(), Some(saved));
            assert_eq!(db.inner.borrow().returns, 0);
            db.inner.borrow_mut().state = Bridge;
            recovery::replay(db).unwrap().verify().unwrap();
        }
    })
}
#[test]
fn reject_unsupported_topologies_and_driver_services() {
    each(|c| {
        for i in 0..5 {
            let mut r = c.radio();
            match i {
                0 => r.parent = r"USB\VID_FFFF&PID_1000\EXTERNAL".into(),
                1 => r.instance = r"USB\VID_FFFF&PID_1000&MI_00\COMPOSITE".into(),
                2 => r.service = "foreignusb".into(),
                3 => r.winusb = 0,
                _ => r.container = 0,
            }
            assert!(Choice::build(r, &c.endpoint(), SID).is_err());
        }
    })
}
#[test]
fn virtual_port_target_and_identity() {
    each(|c| {
        let t = c.target();
        let node = format!("{}\\VIRTUAL", t.instance.rsplit_once('\\').unwrap().0);
        let port = c.port();
        let loc = os::wide(&format!("PCIROOT(0)#PCI(0100)#USBROOT(0)#USB({port})\0"));
        let check = |p, name, start| {
            identity::virtual_match(&t, p, name, &loc, true, &t.original.service, start)
        };
        assert!(check(port, &node, true));
        assert!(!check(port, &t.instance, true));
        assert!(!check(port, &node, false));
        assert!(!check(port % 256 + 1, &node, true));
        assert!(!check(port, &node.replace("VID_F", "VID_A"), true));
    })
}
