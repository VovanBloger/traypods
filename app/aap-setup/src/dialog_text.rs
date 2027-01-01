//! Presentation only. The installer always revalidates the original Choice and
//! plan. No display text or adapter number is used as an installation target.
use alloc::{string::String, vec::Vec};

pub fn choices(labels: &[String]) -> Option<(Vec<String>, String)> {
    let mut adapters = Vec::new();
    let mut names = Vec::with_capacity(labels.len());
    for label in labels {
        let (name, id) = label.split_once('\n')?;
        if name.is_empty() || id.is_empty() || id.contains('\n') {
            return None;
        }
        let index = adapters.iter().position(|s| *s == id).unwrap_or_else(|| {
            adapters.push(id);
            adapters.len() - 1
        });
        names.push((name, index));
    }
    let mut details = String::from(tr!(PickDetails));
    for (index, id) in adapters.iter().enumerate() {
        details.push_str(&format!("\n\n{}\n{id}", tr!(AdapterNumber, index + 1)));
    }
    let buttons = names
        .into_iter()
        .map(|(name, index)| {
            if adapters.len() > 1 {
                format!("{name}\n{}", tr!(AdapterNumber, index + 1))
            } else {
                String::from(name)
            }
        })
        .collect();
    Some((buttons, details))
}

pub fn review(source: &str, adapter: &str, shared: bool) -> (String, String) {
    let summary = format!("{source}\n\n{}", tr!(BeforeUac));
    let details = if shared {
        format!("{}\n\n{adapter}", tr!(ExternalUsb))
    } else {
        String::from(adapter)
    };
    (summary, details)
}

pub fn install(source: &str, adapter: &str, usage: &str) -> (String, String) {
    let summary = format!("{source}\n\n{usage}\n{}", tr!(InstallRisk));
    let details = format!("{}\n\n{adapter}", tr!(InstallDetails));
    (summary, details)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::Language;

    #[test]
    fn labels_preserve_order_and_distinguish_identical_suffixes_on_two_radios() {
        let labels = [
            String::from("AirPods Max · …1234\nUSB\\RADIO_B"),
            String::from("AirPods Max · …1234\nUSB\\RADIO_A"),
            String::from("AirPods Pro · …4321\nUSB\\RADIO_B"),
        ];
        for lang in [Language::RU, Language::EN] {
            lang.apply();
            let (one, details) = choices(&labels[..1]).unwrap();
            assert_eq!(one, ["AirPods Max · …1234"]);
            assert!(details.contains("USB\\RADIO_B"));
            let (many, details) = choices(&labels).unwrap();
            let first = tr!(AdapterNumber, 1);
            let second = tr!(AdapterNumber, 2);
            assert_eq!(many[0], format!("{}\n{first}", one[0]));
            assert_eq!(many[1], format!("{}\n{second}", one[0]));
            assert_eq!(many[2], format!("AirPods Pro · …4321\n{first}"));
            assert!(details.contains(&format!("{first}\nUSB\\RADIO_B")));
            assert!(details.contains(&format!("{second}\nUSB\\RADIO_A")));
            assert_eq!(details.matches("USB\\RADIO_B").count(), 1);
            assert!(many.iter().all(|s| !s.contains("USB\\")));
        }
        for invalid in ["Name", "\nUSB", "Name\n", "Name\nID\nextra"] {
            assert!(choices(&[invalid.into()]).is_none());
        }
    }

    #[test]
    fn diagnostics_can_collapse_but_not_risks_or_headset_identity() {
        let name = "AirPods Max · …1234";
        let adapter = "USB\\VID_1234&PID_5678\\TEST\noem1.inf → winusb.inf";
        for lang in [Language::RU, Language::EN] {
            lang.apply();
            for shared in [false, true] {
                let (body, details) = review(name, adapter, shared);
                assert!(body.contains(name) && body.contains(tr!(BeforeUac)));
                assert!(!body.contains("VID_") && !body.contains(".inf"));
                assert!(details.contains(adapter));
                assert_eq!(details.contains(tr!(ExternalUsb)), shared);
            }
            for usage in [tr!(UpgradeSummary), tr!(ReuseSummary), tr!(InstallSummary)] {
                let (body, details) = install(name, adapter, usage);
                assert!(body.contains(name) && body.contains(tr!(InstallRisk)));
                assert!(!body.contains("VID_") && !body.contains(".inf"));
                assert!(details.contains(adapter) && body.contains(usage));
                assert!(details.contains(tr!(InstallDetails)));
                assert!(body.chars().count() <= 320);
            }
        }
    }
}
