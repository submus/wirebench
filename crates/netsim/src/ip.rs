//! IPv4 helpers. Addresses stay as strings in the model so the UI can show exactly what was typed.

pub fn parse_ip(s: &str) -> Option<u32> {
    let parts: Vec<&str> = s.trim().split('.').collect();
    if parts.len() != 4 {
        return None;
    }
    let mut n = 0u32;
    for p in parts {
        if p.is_empty() || p.len() > 3 || !p.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let v: u32 = p.parse().ok()?;
        if v > 255 {
            return None;
        }
        n = (n << 8) | v;
    }
    Some(n)
}

pub fn mask(prefix: u8) -> u32 {
    match prefix {
        0 => 0,
        p if p >= 32 => u32::MAX,
        p => u32::MAX << (32 - p),
    }
}

pub fn same_net(a: &str, b: &str, prefix: u8) -> bool {
    match (parse_ip(a), parse_ip(b)) {
        (Some(x), Some(y)) => x & mask(prefix) == y & mask(prefix),
        _ => false,
    }
}

pub fn to_ip(n: u32) -> String {
    format!("{}.{}.{}.{}", n >> 24, (n >> 16) & 255, (n >> 8) & 255, n & 255)
}

pub fn net_of(ip: &str, prefix: u8) -> String {
    format!("{}/{}", to_ip(parse_ip(ip).unwrap_or(0) & mask(prefix)), prefix)
}

/// Dotted mask, e.g. 24 -> 255.255.255.0.
pub fn mask_str(prefix: u8) -> String {
    to_ip(mask(prefix))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses() {
        assert_eq!(parse_ip("10.0.0.1"), Some(0x0A000001));
        assert_eq!(parse_ip(" 192.168.1.10 "), Some(0xC0A8010A));
        for bad in ["", "1.2.3", "1.2.3.4.5", "256.1.1.1", "a.b.c.d", "1..2.3", "1.2.3.-4"] {
            assert_eq!(parse_ip(bad), None, "{bad}");
        }
    }
    #[test]
    fn subnets() {
        assert!(same_net("192.168.1.10", "192.168.1.200", 24));
        assert!(!same_net("192.168.1.10", "192.168.2.10", 24));
        assert!(same_net("10.1.2.3", "10.9.9.9", 8));
        assert_eq!(net_of("10.0.0.77", 24), "10.0.0.0/24");
        assert_eq!(mask(0), 0);
        assert_eq!(mask(32), u32::MAX);
    }
}
