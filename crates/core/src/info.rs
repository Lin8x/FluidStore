//! Reads what a package manager says about one package into the same few fields.
use serde_json::{json, Value};

pub fn read(out: &str) -> Value {
    let (mut f, mut last): (Vec<(String, String)>, Option<usize>) = (vec![], None);
    for l in out.lines() {
        let indented = l.starts_with([' ', '\t']);
        // "Description-en: text", "Description         : text", "summary:   text"
        let kv = l.split_once(':').filter(|(k, v)| {
            let k = k.trim();
            !k.is_empty()
                && k.len() <= 24
                && !k.contains("://")
                && k.split_whitespace().count() <= 3
                && (v.is_empty() || v.starts_with([' ', '\t']))
                && k.chars().all(|c| c.is_alphanumeric() || " -_()".contains(c))
        });
        match (kv, last) {
            // A line below its field that starts with spaces belongs to it.
            (Some((k, v)), _) if !indented || f.is_empty() => {
                f.push((k.trim().to_lowercase(), v.trim().trim_start_matches('|').trim().into()));
                last = Some(f.len() - 1);
            }
            // dnf repeats an empty key: "             : more text"
            _ if l.trim_start().starts_with(": ") && last.is_some() => {
                let t = &mut f[last.unwrap()].1;
                t.push(' ');
                t.push_str(l.trim_start().trim_start_matches(": ").trim());
            }
            (_, Some(i)) if indented => {
                let t = l.trim();
                f[i].1.push('\n');
                // apt writes " ." for an empty line.
                f[i].1.push_str(if t == "." { "" } else { t });
            }
            (None, None) if !l.trim().is_empty() => {}
            _ => last = None,
        }
    }
    let get = |names: &[&str]| {
        names
            .iter()
            .find_map(|n| {
                f.iter()
                    .find(|(k, v)| (k == n || k.starts_with(&format!("{n}-"))) && !v.is_empty())
                    .map(|x| x.1.trim().to_string())
            })
            .unwrap_or_default()
    };
    let mut text = get(&["description", "summary"]);
    // apt's first line is a summary; the rest is the description.
    if let Some((a, b)) = text.split_once('\n') {
        if out.contains("Description") && !a.ends_with('.') && b.trim().len() > 40 {
            text = b.to_string();
        }
    }
    let home = get(&["homepage", "url", "website", "contact", "software site"]);
    json!({
        "text": join(&text),
        "version": get(&["version", "installed"]).split_whitespace().next().unwrap_or(""),
        "home": if home.starts_with("http") { home.split_whitespace().next().unwrap_or("") } else { "" },
        "license": get(&["license", "licenses"]).lines().next().unwrap_or(""),
        "dev": get(&["publisher", "author", "maintainer", "packager", "vendor"]).split('<').next().unwrap_or("").trim_end_matches('*').trim(),
        "size": get(&["installed-size", "installed size", "size"]).lines().next().unwrap_or(""),
    })
}

/// Joins lines that were only broken to fit a terminal, and keeps lists and paragraphs.
fn join(t: &str) -> String {
    let mut out = String::new();
    for l in t.lines().map(str::trim) {
        let bullet = l.starts_with(['-', '*', '•', '·']) && l.chars().nth(1) == Some(' ');
        if l.is_empty() {
            out.push_str("\n\n");
        } else if bullet {
            out.push_str("\n• ");
            out.push_str(l.get(1..).unwrap_or("").trim_start_matches('\u{80}').trim());
        } else {
            if !out.is_empty() && !out.ends_with('\n') {
                out.push(' ');
            }
            out.push_str(l);
        }
    }
    while out.contains("\n\n\n") {
        out = out.replace("\n\n\n", "\n\n");
    }
    out.trim().into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_different_layouts() {
        let apt = "Package: pigment\nVersion: 3.9-1\nInstalled-Size: 4096\nMaintainer: Sample Team <a@example.org>\nHomepage: https://example.org\nDescription-en: paint things\n Pigment lets you paint with brushes that\n feel real.\n .\n It has:\n  - layers\n  - masks\nDescription-md5: abc\n";
        let v = read(apt);
        assert_eq!(
            (v["version"].as_str(), v["dev"].as_str(), v["home"].as_str()),
            (Some("3.9-1"), Some("Sample Team"), Some("https://example.org"))
        );
        assert_eq!(
            v["text"],
            "Pigment lets you paint with brushes that feel real.\n\nIt has:\n• layers\n• masks"
        );
        let snap = "name:      pigment\nsummary:   Paint\npublisher: Atelier**\nlicense:   GPL-3.0\ndescription: |\n  Paint with brushes.\n\n  See https://example.org\nsnap-id: x\n";
        let v = read(snap);
        assert_eq!(
            (v["text"].as_str(), v["license"].as_str(), v["dev"].as_str()),
            (Some("Paint with brushes."), Some("GPL-3.0"), Some("Atelier"))
        );
        let dnf = "Name         : pigment\nVersion      : 4.2\nURL          : https://example.org\nDescription  : Paint with\n             : brushes.\n";
        let v = read(dnf);
        assert_eq!(
            (v["text"].as_str(), v["version"].as_str(), v["home"].as_str()),
            (Some("Paint with brushes."), Some("4.2"), Some("https://example.org"))
        );
        assert_eq!(read("")["text"], "");
    }
}
