//! Versions as numbers, whatever stands between them.

/// Zeros at the end say nothing: `2.10` is `2.10.0`.
pub fn numbers(version: &str) -> Vec<u64> {
    let parts = version.split(|c: char| !c.is_ascii_digit());
    let mut out: Vec<u64> = parts.map_while(|part| part.parse().ok()).collect();
    while out.last() == Some(&0) {
        out.pop();
    }
    out
}

pub fn is_newer(version: &str, than: &str) -> bool {
    numbers(version) > numbers(than)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_are_compared_by_number() {
        assert!(is_newer("310.10.0", "310.9.16"));
        assert!(!is_newer("2.14.16.0", "2.14.16"));
        assert!(!is_newer("310.9.16 (20/30/40/50)", "310.9.16"));
    }
}
