// This module runs only at build time. No parsers or files to ship.
use std::{collections::BTreeMap, fmt::Write, fs, path::Path};

type Catalog = BTreeMap<String, String>;

fn read(source: &str, path: &str) -> Catalog {
    let mut out = Catalog::new();
    for (idx, line) in source.lines().enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let loc = format!("{path}:{}", idx + 1);
        let (key, raw) = line
            .split_once('=')
            .unwrap_or_else(|| panic!("Missing = in {loc}"));
        assert!(
            key.starts_with(|c: char| c.is_ascii_uppercase())
                && key.bytes().all(|c| c.is_ascii_alphanumeric()),
            "Invalid key at {loc}"
        );
        assert!(
            !raw.trim().is_empty() && !raw.chars().any(char::is_control) && !raw.contains('&'),
            "Invalid value at {loc}"
        );
        let value = raw.replace("\\n", "\n");
        assert!(!value.contains('\\'), "Invalid escape at {loc}");
        assert!(
            out.insert(key.to_owned(), value).is_none(),
            "Duplicate {key} at {loc}"
        );
    }
    assert!(!out.is_empty(), "Missing translations in {path}");
    out
}

// Explicit numeric slots allow word order to differ between languages.
fn slots(key: &str, message: &str) -> usize {
    let mut plain = message.to_owned();
    let mut count = 0;
    for slot in ["{0}", "{1}"] {
        if !plain.contains(slot) {
            break;
        }
        assert_eq!(plain.matches(slot).count(), 1, "Duplicate {slot} in {key}");
        plain = plain.replace(slot, "");
        count += 1;
    }
    assert!(!plain.contains(['{', '}']), "Bad placeholder in {key}");
    count
}

struct Translation {
    code: String,
    primary: u16,
    native: String,
    strings: Catalog,
}

fn language(code: &str, source: &str) -> Translation {
    assert!(
        code.len() == 2 && code.bytes().all(|x| x.is_ascii_lowercase()),
        "Invalid ISO code {code}"
    );
    let (line, messages) = source.split_once('\n').expect("Missing language metadata");
    let (id, name) = line
        .trim_end()
        .split_once(' ')
        .expect("Expected @0x19 Русский");
    let primary =
        u16::from_str_radix(id.strip_prefix("@0x").expect("Missing language ID"), 16).unwrap();
    assert!(
        (1..=0x3ff).contains(&primary),
        "Invalid Windows primary language ID"
    );
    assert!(
        !name.trim().is_empty()
            && name.len() <= 64
            && !name.contains('&')
            && !name.chars().any(char::is_control),
        "Invalid display name for {code}"
    );
    Translation {
        code: code.into(),
        primary,
        native: name.into(),
        strings: read(messages, code),
    }
}

fn compile(mut packs: Vec<Translation>) -> String {
    // Stable order for the existing menu. The ini always stores ISO codes, never indices.
    packs.sort_by_key(|p| {
        (
            match p.code.as_str() {
                "ru" => 0,
                "en" => 1,
                _ => 2,
            },
            p.code.clone(),
        )
    });
    let count = packs.len();
    assert!(
        (2..=31).contains(&count) && packs[0].code == "ru" && packs[1].code == "en",
        "The two base translations ru/en must be present and menu IDs must fit"
    );
    let default = &packs[0].strings;
    let mut metadata = String::new();
    for (i, pack) in packs.iter().enumerate() {
        assert!(
            !packs[..i]
                .iter()
                .any(|prev| prev.primary == pack.primary || prev.code == pack.code),
            "Duplicate language or Windows ID for {}",
            pack.code
        );
        for id in default.keys() {
            assert!(
                pack.strings.contains_key(id),
                "Missing {id} in {}",
                pack.code
            );
        }
        assert!(
            pack.strings.keys().eq(default.keys()),
            "Unknown key in {}",
            pack.code
        );
        // The compiler quotes all values as literals. Translator input is never Rust code.
        writeln!(
            metadata,
            "({},{:?},{:?}),",
            pack.primary,
            pack.native,
            format!(" lang={}", pack.code)
        )
        .unwrap();
    }
    let mut keys = Vec::new();
    let mut blob = String::new();
    let mut offsets = vec![0u16];
    let mut formats = String::new();
    for (id, msg) in default {
        let n = slots(id, msg);
        if n == 0 {
            keys.push(id.as_str());
        } else {
            let params = if n == 1 { "$a:expr" } else { "$a:expr,$b:expr" };
            writeln!(
                formats,
                "({id},{params} $(,)?) => {{{{ match $crate::i18n::active() {{"
            )
            .unwrap();
        }
        for (i, p) in packs.iter().enumerate() {
            let value = &p.strings[id];
            assert_eq!(
                n,
                slots(id, value),
                "Inconsistent arguments in {id} ({})",
                p.code
            );
            assert_eq!(
                msg.matches('\n').count(),
                value.matches('\n').count(),
                "Inconsistent paragraphs in {id} ({})",
                p.code
            );
            if n == 0 {
                blob.push_str(value);
                offsets.push(u16::try_from(blob.len()).expect("Increase the offset width"));
            } else {
                let tag = if i + 1 == count {
                    "_".to_string()
                } else {
                    i.to_string()
                };
                let args = if n == 1 { "$a" } else { "$a,$b" };
                writeln!(formats, "{tag} => ::alloc::format!({value:?}, {args}),").unwrap();
            }
        }
        if n != 0 {
            formats.push_str("} }};\n");
        }
    }
    format!(
        r#"
        #[allow(dead_code)]
        #[derive(Clone,Copy,Debug,PartialEq,Eq)]
        pub(crate) enum Key {{ {} }}
        static TEXT: &str = {blob:?};
        static OFFSETS: [u16; {}] = {offsets:?};
        static PACKS: [(u16,&str,&str);{count}] = [{metadata}];
        macro_rules! tr {{
            {formats}
            ($key:ident) => {{ $crate::i18n::text($crate::i18n::Key::$key) }};
        }}
    "#,
        keys.join(","),
        offsets.len()
    )
}

#[derive(Clone, Copy)]
pub enum Target {
    Desktop,
    AirPods,
}

fn sections(code: &str, source: &str) -> [Translation; 2] {
    let source = source.replace("\r\n", "\n");
    let (header, body) = source
        .split_once("\n[desktop]\n")
        .expect("Missing [desktop] section");
    let (desktop, setup) = body
        .split_once("\n[airpods]\n")
        .expect("Missing [airpods] section");
    assert!(
        !header.contains('\n'),
        "Expected a one-line language header in {code}"
    );
    [desktop, setup].map(|part| language(code, &format!("{header}\n{part}")))
}

pub fn generate(target: Target) {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../locales");
    println!("cargo:rerun-if-changed={}", folder.display());
    let mut desktop = Vec::new();
    let mut setup = Vec::new();
    for entry in fs::read_dir(&folder).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|s| s.to_str()) == Some("txt") {
            let code = path.file_stem().unwrap().to_str().unwrap();
            let [app, wizard] = sections(code, &fs::read_to_string(&path).unwrap());
            desktop.push(app);
            setup.push(wizard);
        }
    }
    let (desktop, setup) = (compile(desktop), compile(setup));
    let generated = match target {
        Target::Desktop => desktop,
        Target::AirPods => setup,
    };
    let out = std::env::var_os("OUT_DIR").unwrap();
    fs::write(Path::new(&out).join("strings.rs"), generated).unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn applications_share_metadata_but_not_strings() {
        let text = "@0x09 English\r\n[desktop]\r\nA=Speaker\r\n[airpods]\r\nA=Driver\r\n";
        let [app, setup] = sections("en", text);
        assert_eq!(app.strings["A"], "Speaker");
        assert_eq!(setup.strings["A"], "Driver");
        assert_eq!(
            (app.code, app.primary, app.native),
            (setup.code, setup.primary, setup.native)
        );
        for bad in ["[desktop]", "[airpods]"] {
            assert!(std::panic::catch_unwind(|| sections("en", &text.replace(bad, ""))).is_err());
        }
    }
    #[test]
    fn third_language_can_reorder_arguments_and_keys() {
        let a = language("ru", "@0x19 Русский\nOne=Два\nMessage={0} затем {1}");
        let b = language("en", "@0x09 English\nMessage={1} before {0}\nOne=Two");
        let c = language("fr", "@0x0c Français\nOne=Deux\nMessage={0} puis {1}");
        let out = compile(vec![c, a, b]);
        assert!(out.contains("Français") && out.contains(" puis ") && out.contains(" lang=fr"));
    }
    #[test]
    fn invalid_pack_never_reaches_the_app() {
        for bad in [
            "",
            "A=",
            "B=1",
            "A=1\nA=2",
            "A=a\tb",
            "A={1}",
            "A={0}",
            "A={0}{0}",
            "A={name}",
            "A=bad&item",
            "A=v\\n2",
            "A=bad\0",
            "A=bad\\t",
            "A=a\nB=b",
        ] {
            assert!(
                std::panic::catch_unwind(|| compile(vec![
                    language("ru", "@0x19 Русский\nA=Привет"),
                    language("en", &format!("@0x09 English\n{bad}"))
                ]))
                .is_err(),
                "{bad:?}"
            );
        }
        for (code, header) in [
            ("XX", "@0x10 xx"),
            ("fr", "@0x19 Français"),
            ("de", "@0x500 Deutsch"),
            ("fr", "@0x0c F&rançais"),
            ("de", "@0x07 "),
        ] {
            assert!(std::panic::catch_unwind(|| compile(vec![
                language("ru", "@0x19 Русский\nA=Привет"),
                language("en", "@0x09 English\nA=Hello"),
                language(code, &format!("{header}\nA=Test")),
            ]))
            .is_err());
        }
    }
}
