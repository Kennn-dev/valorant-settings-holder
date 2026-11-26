//! Riot Client lockfile: `name:pid:port:password:protocol`.

#[derive(Debug, Clone, PartialEq)]
pub struct Lockfile {
    pub port: u16,
    pub password: String,
}

pub fn parse(s: &str) -> Option<Lockfile> {
    let parts: Vec<&str> = s.trim().split(':').collect();
    if parts.len() < 5 {
        return None;
    }
    Some(Lockfile {
        port: parts[2].parse().ok()?,
        password: parts[3].to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_lockfile() {
        let l = parse("Riot Client:1234:56789:pw:https").unwrap();
        assert_eq!(l.port, 56789);
        assert_eq!(l.password, "pw");
    }

    #[test]
    fn parse_lockfile_bad() {
        assert!(parse("x:y").is_none());
        assert!(parse("Riot Client:1:notaport:pw:https").is_none());
    }
}
