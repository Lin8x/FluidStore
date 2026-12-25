use std::cmp::Ordering;

/// Compares versions the way people read them: numbers as numbers, and "1.0-beta" before "1.0".
pub fn compare(a: &str, b: &str) -> Ordering {
    let (a, b) = (parts(a), parts(b));
    for i in 0..a.len().max(b.len()) {
        let o = match (a.get(i), b.get(i)) {
            (Some(x), Some(y)) => cmp_part(x, y),
            (Some(x), None) => tail(x),
            (None, Some(y)) => tail(y).reverse(),
            (None, None) => Ordering::Equal,
        };
        if o != Ordering::Equal {
            return o;
        }
    }
    Ordering::Equal
}

pub fn newer(candidate: &str, current: &str) -> bool {
    compare(candidate, current) == Ordering::Greater
}

fn parts(v: &str) -> Vec<String> {
    let v = v.trim();
    let v = v.strip_prefix(['v', 'V']).filter(|r| r.starts_with(|c: char| c.is_ascii_digit())).unwrap_or(v);
    let v = v.split('+').next().unwrap_or(v);
    let mut out: Vec<String> = vec![];
    let mut digit = None;
    for c in v.chars() {
        if !c.is_ascii_alphanumeric() {
            digit = None;
            continue;
        }
        let d = c.is_ascii_digit();
        if digit != Some(d) {
            out.push(String::new());
            digit = Some(d);
        }
        out.last_mut().unwrap().push(c.to_ascii_lowercase());
    }
    out
}

fn is_num(s: &str) -> bool {
    s.starts_with(|c: char| c.is_ascii_digit())
}

fn cmp_part(a: &str, b: &str) -> Ordering {
    match (is_num(a), is_num(b)) {
        (true, true) => {
            let (a, b) = (a.trim_start_matches('0'), b.trim_start_matches('0'));
            a.len().cmp(&b.len()).then_with(|| a.cmp(b))
        }
        (true, false) => Ordering::Greater,
        (false, true) => Ordering::Less,
        (false, false) => a.cmp(b),
    }
}

/// How a version with this extra part compares to the same version without it.
fn tail(p: &str) -> Ordering {
    if is_num(p) {
        if p.trim_start_matches('0').is_empty() {
            Ordering::Equal
        } else {
            Ordering::Greater
        }
    } else if ["alpha", "beta", "rc", "pre", "dev", "a", "b", "preview", "nightly"].contains(&p) {
        Ordering::Less
    } else {
        Ordering::Greater
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn orders_versions() {
        for (new, old) in [
            ("1.10.0", "1.9.9"),
            ("v2.0", "1.9"),
            ("1.0.1", "1.0"),
            ("1.0", "1.0-beta2"),
            ("1.0-rc1", "1.0-beta9"),
            ("2026.12.1", "2026.2.30"),
            ("1.2.15.3-1ubuntu1.7", "1.2.15.3-1ubuntu1.5"),
            ("7.0.0-51", "7.0.0-48"),
            ("99999999999999999999999.1", "99999999999999999999999.0"),
        ] {
            assert!(newer(new, old), "{new} > {old}");
            assert!(!newer(old, new), "{old} < {new}");
        }
        for (a, b) in [("1.0", "1.0.0"), ("v1.2", "1.2"), ("1.0+build5", "1.0"), ("01.2", "1.2")] {
            assert_eq!(compare(a, b), Ordering::Equal, "{a} = {b}");
        }
    }
}
