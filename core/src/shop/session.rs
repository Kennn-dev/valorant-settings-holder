//! The refresh value inside Riot's session file. Line-based so the rest of
//! the file stays byte-identical.

use anyhow::anyhow;

const SECTION: &str = "riot-client:";
const KEY: &str = "refresh_token:";
const ID_KEY: &str = "id_token:";

fn indent(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

/// Index of the `key` line nested under `riot-client:`.
fn find_key(lines: &[&str], key: &str) -> Option<usize> {
    let mut section: Option<usize> = None;
    for (i, l) in lines.iter().enumerate() {
        let t = l.trim_start();
        if t.is_empty() {
            continue;
        }
        if let Some(ind) = section {
            if indent(l) <= ind {
                section = None;
            } else if t.starts_with(key) {
                return Some(i);
            }
        }
        if section.is_none() && t.starts_with(SECTION) {
            section = Some(indent(l));
        }
    }
    None
}

fn find_line(lines: &[&str]) -> Option<usize> {
    find_key(lines, KEY)
}

fn value_of(yaml: &str, key: &str) -> Option<String> {
    let lines: Vec<&str> = yaml.split('\n').collect();
    let i = find_key(&lines, key)?;
    let v = lines[i].trim_start()[key.len()..].trim();
    let (inner, _) = unquote(v);
    (!inner.is_empty()).then(|| inner.to_string())
}

/// A real "Stay signed in" session (Riot can write the file before login
/// or without the box ticked; those have no refresh value).
pub fn is_session(yaml: &str) -> bool {
    refresh_of(yaml).is_some()
}

/// Riot account id (`sub`) of the session, when its id token is readable.
pub fn owner_of(yaml: &str) -> Option<String> {
    crate::shop::api::subject_of_jwt(&value_of(yaml, ID_KEY)?).ok()
}

fn unquote(v: &str) -> (&str, &str) {
    for q in ["\"", "'"] {
        if v.len() >= 2 && v.starts_with(q) && v.ends_with(q) {
            return (&v[1..v.len() - 1], q);
        }
    }
    (v, "")
}

pub fn refresh_of(yaml: &str) -> Option<String> {
    value_of(yaml, KEY)
}

pub fn with_refresh(yaml: &str, new: &str) -> anyhow::Result<String> {
    let lines: Vec<&str> = yaml.split('\n').collect();
    let i = find_line(&lines).ok_or_else(|| anyhow!("session has no refresh field"))?;
    let line = lines[i];
    let v = line.trim_start()[KEY.len()..].trim();
    let (_, q) = unquote(v);
    let cr = if line.ends_with('\r') { "\r" } else { "" };
    let rebuilt = format!("{}{} {q}{new}{q}{cr}", &line[..indent(line)], KEY);
    let mut out: Vec<String> = lines.iter().map(|s| s.to_string()).collect();
    out[i] = rebuilt;
    Ok(out.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const Y: &str = "private:\n  psl:\n    authorization:\n      riot-client:\n        id_token: \"I-OLD\"\n        is_dpop_bound: false\n        refresh_token: \"R-OLD\"\n        scopes: x\nother: 1\n";

    #[test]
    fn refresh_of_reads_value() {
        assert_eq!(refresh_of(Y).as_deref(), Some("R-OLD"));
    }

    #[test]
    fn refresh_of_none_when_missing() {
        assert_eq!(refresh_of("private:\n  riot-client:\n    id_token: x\n"), None);
        assert_eq!(refresh_of("refresh_token: \"X\"\n"), None, "must be under riot-client");
    }

    #[test]
    fn with_refresh_replaces_only_that_value() {
        let out = with_refresh(Y, "R-NEW").unwrap();
        assert_eq!(refresh_of(&out).as_deref(), Some("R-NEW"));
        assert_eq!(out, Y.replace("R-OLD", "R-NEW"));
    }

    #[test]
    fn with_refresh_keeps_unquoted_style() {
        let y = "riot-client:\n  refresh_token: R-OLD\n";
        assert_eq!(with_refresh(y, "R-NEW").unwrap(), "riot-client:\n  refresh_token: R-NEW\n");
    }

    #[test]
    fn crlf_file_keeps_crlf() {
        let y = "riot-client:\r\n  refresh_token: \"R-OLD\"\r\nx: 1\r\n";
        assert_eq!(refresh_of(y).as_deref(), Some("R-OLD"));
        assert_eq!(with_refresh(y, "R-NEW").unwrap(), y.replace("R-OLD", "R-NEW"));
    }

    #[test]
    fn with_refresh_errors_when_missing() {
        assert!(with_refresh("a: 1\n", "R-NEW").is_err());
    }
}
