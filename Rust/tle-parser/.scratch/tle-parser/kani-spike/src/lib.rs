//! SPIKE (throwaway): can Kani finish the column-map and tier-3 proofs?
#[derive(Debug, PartialEq)]
pub enum TleError { NotAscii, WrongLength, WrongLineNumber, Checksum, CatalogMismatch, InvalidField(&'static str), OutOfRange(&'static str) }

pub fn checksum(line: &str) -> u8 {
    let mut sum: u32 = 0;
    for b in line.bytes().take(68) {
        match b { b'0'..=b'9' => sum += (b - b'0') as u32, b'-' => sum += 1, _ => {} }
    }
    (sum % 10) as u8
}

pub fn alpha5(text: &str) -> Result<u32, TleError> {
    let b = text.as_bytes();
    if b.len() != 5 { return Err(TleError::InvalidField("catalog")); }
    let first = match b[0] {
        b' ' => 0, // leading-space padding
        d @ b'0'..=b'9' => (d - b'0') as u32,
        l @ b'A'..=b'Z' if l != b'I' && l != b'O' => {
            let mut v = (l - b'A') as u32 + 10;
            if l > b'I' { v -= 1; }
            if l > b'O' { v -= 1; }
            v
        }
        _ => return Err(TleError::InvalidField("catalog")),
    };
    let mut rest = 0u32;
    for &d in &b[1..] {
        if !d.is_ascii_digit() { return Err(TleError::InvalidField("catalog")); }
        rest = rest * 10 + (d - b'0') as u32;
    }
    Ok(first * 10_000 + rest)
}

pub struct RawTle<'a> { pub catalog1: &'a str, pub catalog2: &'a str, pub epoch_year: &'a str, pub inclination: &'a str, pub raan: &'a str, pub mean_motion: &'a str, pub rev: &'a str }

fn check_line(line: &str, n: u8) -> Result<(), TleError> {
    if !line.is_ascii() { return Err(TleError::NotAscii); }
    if line.len() != 69 { return Err(TleError::WrongLength); }
    let b = line.as_bytes();
    if b[0] != b'0' + n || b[1] != b' ' { return Err(TleError::WrongLineNumber); }
    if b[68].wrapping_sub(b'0') != checksum(line) { return Err(TleError::Checksum); }
    Ok(())
}

pub fn slice<'a>(l1: &'a str, l2: &'a str) -> Result<RawTle<'a>, TleError> {
    check_line(l1, 1)?;
    check_line(l2, 2)?;
    let f = |l: &'a str, r: core::ops::Range<usize>, name| l.get(r).ok_or(TleError::InvalidField(name));
    Ok(RawTle {
        catalog1: f(l1, 2..7, "catalog")?, catalog2: f(l2, 2..7, "catalog")?,
        epoch_year: f(l1, 18..20, "epoch year")?,
        inclination: f(l2, 8..16, "inclination")?, raan: f(l2, 17..25, "raan")?,
        mean_motion: f(l2, 52..63, "mean motion")?, rev: f(l2, 63..68, "rev")?,
    })
}

pub fn parse_f64(text: &str, field: &'static str) -> Result<f64, TleError> {
    text.trim().parse::<f64>().map_err(|_| TleError::InvalidField(field))
}

fn parse_u32(text: &str, field: &'static str) -> Result<u32, TleError> {
    let t = text.trim_matches(' ');
    if t.is_empty() { return Err(TleError::InvalidField(field)); }
    let mut v = 0u32;
    for d in t.bytes() {
        if !d.is_ascii_digit() { return Err(TleError::InvalidField(field)); }
        v = v.checked_mul(10).and_then(|v| v.checked_add((d - b'0') as u32)).ok_or(TleError::InvalidField(field))?;
    }
    Ok(v)
}

#[derive(Debug)]
pub struct Tle { pub catalog: u32, pub epoch_year: u16, pub inclination: f64, pub raan: f64, pub mean_motion: f64, pub rev: u32 }

pub fn parse(l1: &str, l2: &str) -> Result<Tle, TleError> {
    let raw = slice(l1, l2)?;
    let catalog = alpha5(raw.catalog1)?;
    if catalog != alpha5(raw.catalog2)? { return Err(TleError::CatalogMismatch); }
    let yy = parse_u32(raw.epoch_year, "epoch year")? as u16;
    let epoch_year = if yy >= 57 { 1900 + yy } else { 2000 + yy };
    let inclination = parse_f64(raw.inclination, "inclination")?;
    if !(inclination.is_finite() && (0.0..=180.0).contains(&inclination)) { return Err(TleError::OutOfRange("inclination")); }
    let raan = parse_f64(raw.raan, "raan")?;
    if !(raan.is_finite() && (0.0..360.0).contains(&raan)) { return Err(TleError::OutOfRange("raan")); }
    let mean_motion = parse_f64(raw.mean_motion, "mean motion")?;
    if !(mean_motion.is_finite() && mean_motion > 0.0) { return Err(TleError::OutOfRange("mean motion")); }
    let rev = parse_u32(raw.rev, "rev")?;
    Ok(Tle { catalog, epoch_year, inclination, raan, mean_motion, rev })
}

#[cfg(test)]
mod tests {
    use super::*;
    const L1: &str = "1 25544U 98067A   08264.51782528 -.00002182  00000-0 -11606-4 0  2927";
    const L2: &str = "2 25544  51.6416 247.4627 0006703 130.5360 325.0288 15.72125391563537";
    #[test] fn iss_parses() {
        let t = parse(L1, L2).unwrap();
        assert_eq!((t.catalog, t.epoch_year, t.rev), (25544, 2008, 56353));
        assert_eq!(t.inclination, 51.6416);
    }
    #[test] fn alpha5_a0001() { assert_eq!(alpha5("A0001"), Ok(100_001)); assert_eq!(alpha5("Z9999"), Ok(339_999)); }
}

#[cfg(kani)]
mod proofs {
    use super::*;

    fn any_line<const N: usize>(buf: &[u8; N]) -> &str {
        let len: usize = kani::any();
        kani::assume(len <= N);
        let bytes = &buf[..len];
        kani::assume(bytes.iter().all(|b| *b < 128));
        // ASCII is valid UTF-8, so skipping the check is sound here.
        unsafe { core::str::from_utf8_unchecked(bytes) }
    }

    fn stub_parse_f64(_text: &str, field: &'static str) -> Result<f64, TleError> {
        if kani::any() { Ok(kani::any()) } else { Err(TleError::InvalidField(field)) }
    }

    #[kani::proof]
    #[kani::unwind(71)]
    fn checksum_is_a_digit() {
        let buf: [u8; 69] = kani::any();
        let s = any_line(&buf);
        assert!(checksum(s) < 10);
    }

    #[kani::proof]
    #[kani::unwind(7)]
    fn alpha5_never_panics_and_is_bounded() {
        let b: [u8; 5] = kani::any();
        kani::assume(b.iter().all(|x| *x < 128));
        let s = unsafe { core::str::from_utf8_unchecked(&b) };
        if let Ok(v) = alpha5(s) { assert!(v <= 339_999); }
    }

    #[kani::proof]
    #[kani::unwind(71)]
    fn slice_reads_exact_columns() {
        let b1: [u8; 69] = kani::any();
        let b2: [u8; 69] = kani::any();
        kani::assume(b1.iter().all(|b| *b < 128) && b2.iter().all(|b| *b < 128));
        let l1 = unsafe { core::str::from_utf8_unchecked(&b1) };
        let l2 = unsafe { core::str::from_utf8_unchecked(&b2) };
        if let Ok(raw) = slice(l1, l2) {
            assert!(raw.inclination == &l2[8..16]);
            assert!(raw.raan == &l2[17..25]);
            assert!(raw.mean_motion == &l2[52..63]);
            assert!(raw.catalog1 == &l1[2..7] && raw.catalog2 == &l2[2..7]);
        }
    }

    #[kani::proof]
    #[kani::stub(parse_f64, stub_parse_f64)]
    #[kani::unwind(71)]
    fn parse_never_panics_and_ok_is_valid() {
        let b1: [u8; 70] = kani::any();
        let b2: [u8; 70] = kani::any();
        let l1 = any_line(&b1);
        let l2 = any_line(&b2);
        if let Ok(t) = parse(l1, l2) {
            assert!(checksum(l1) == l1.as_bytes()[68] - b'0');
            assert!(checksum(l2) == l2.as_bytes()[68] - b'0');
            assert!((0.0..=180.0).contains(&t.inclination));
            assert!((0.0..360.0).contains(&t.raan));
            assert!(t.mean_motion > 0.0);
            assert!((1957..=2056).contains(&t.epoch_year));
        }
    }

    fn stub_checksum(_l: &str) -> u8 { let d: u8 = kani::any(); kani::assume(d < 10); d }
    fn stub_alpha5(_t: &str) -> Result<u32, TleError> { if kani::any() { Ok(kani::any()) } else { Err(TleError::InvalidField("catalog")) } }

    #[kani::proof]
    #[kani::stub(parse_f64, stub_parse_f64)]
    #[kani::stub(checksum, stub_checksum)]
    #[kani::stub(alpha5, stub_alpha5)]
    #[kani::unwind(71)]
    fn parse_69_compositional() {
        let b1: [u8; 69] = kani::any();
        let b2: [u8; 69] = kani::any();
        kani::assume(b1.iter().all(|b| *b < 128) && b2.iter().all(|b| *b < 128));
        let l1 = unsafe { core::str::from_utf8_unchecked(&b1) };
        let l2 = unsafe { core::str::from_utf8_unchecked(&b2) };
        if let Ok(t) = parse(l1, l2) {
            assert!((0.0..=180.0).contains(&t.inclination));
            assert!((0.0..360.0).contains(&t.raan));
            assert!(t.mean_motion > 0.0);
            assert!((1957..=2056).contains(&t.epoch_year));
        }
    }
}
