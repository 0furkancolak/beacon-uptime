//! Finds the expiry date in a DER encoded X.509 certificate (RFC 5280, section 4.1).

use crate::clock::{Timestamp, UtcDateTime};

#[cfg(test)]
mod tests;

const SEQUENCE: u8 = 0x30;
const UTC_TIME: u8 = 0x17;
const GENERALIZED_TIME: u8 = 0x18;
const EXPLICIT_VERSION: u8 = 0xa0;
const LONG_LENGTH_FLAG: u8 = 0x80;

struct Element<'a> {
    tag: u8,
    content: &'a [u8],
}

struct Reader<'a> {
    remaining: &'a [u8],
}

pub fn expiry(certificate: &[u8]) -> Option<Timestamp> {
    let mut signed_certificate = Reader::new(certificate).enter_sequence()?;
    let mut fields = signed_certificate.enter_sequence()?;
    // The version is optional; without it the first element is already the serial number.
    if fields.next()?.tag == EXPLICIT_VERSION {
        fields.next()?;
    }
    let _signature_algorithm = fields.next()?;
    let _issuer = fields.next()?;
    let mut validity = fields.enter_sequence()?;
    let _not_before = validity.next()?;
    parse_time(&validity.next()?)
}

impl<'a> Reader<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { remaining: bytes }
    }

    fn enter_sequence(&mut self) -> Option<Self> {
        let element = self.next()?;
        (element.tag == SEQUENCE).then(|| Self::new(element.content))
    }

    fn next(&mut self) -> Option<Element<'a>> {
        let tag = self.take_byte()?;
        let length = self.take_length()?;
        let (content, rest) = self.remaining.split_at_checked(length)?;
        self.remaining = rest;
        Some(Element { tag, content })
    }

    fn take_byte(&mut self) -> Option<u8> {
        let (first, rest) = self.remaining.split_first()?;
        self.remaining = rest;
        Some(*first)
    }

    /// A length below 128 is a single byte. Otherwise the first byte tells how many bytes hold it.
    fn take_length(&mut self) -> Option<usize> {
        let first = self.take_byte()?;
        if first < LONG_LENGTH_FLAG {
            return Some(usize::from(first));
        }
        let byte_count = first - LONG_LENGTH_FLAG;
        let mut length: usize = 0;
        for _ in 0..byte_count {
            length = length.checked_mul(256)?.checked_add(usize::from(self.take_byte()?))?;
        }
        Some(length)
    }
}

fn parse_time(element: &Element) -> Option<Timestamp> {
    let text = std::str::from_utf8(element.content).ok()?.strip_suffix('Z')?;
    if !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    match element.tag {
        UTC_TIME => {
            let (short_year, rest) = text.split_at_checked(2)?;
            let short_year: u64 = short_year.parse().ok()?;
            let century = if short_year < 50 { 2000 } else { 1900 };
            parse_after_year(century + short_year, rest)
        }
        GENERALIZED_TIME => {
            let (year, rest) = text.split_at_checked(4)?;
            parse_after_year(year.parse().ok()?, rest)
        }
        _ => None,
    }
}

/// Parses `MMDDHHMMSS`.
fn parse_after_year(year: u64, text: &str) -> Option<Timestamp> {
    if text.len() != "MMDDHHMMSS".len() {
        return None;
    }
    let two_digits_at = |start: usize| text.get(start..start + 2)?.parse().ok();
    UtcDateTime {
        year,
        month: two_digits_at(0)?,
        day: two_digits_at(2)?,
        hour: two_digits_at(4)?,
        minute: two_digits_at(6)?,
        second: two_digits_at(8)?,
    }
    .to_timestamp()
}
