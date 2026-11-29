//! Lenient deserializers for ffprobe's JSON, which encodes many numbers as strings
//! and boolean flags as 0/1 integers.

use crate::probe::Rational;
use serde::{Deserialize, Deserializer};

#[derive(Deserialize)]
#[serde(untagged)]
enum NumOrStr {
    Int(i64),
    Float(f64),
    Str(String),
    Bool(bool),
}

/// 0/1 integer (or bool) -> bool
pub fn flag<'de, D: Deserializer<'de>>(d: D) -> Result<bool, D::Error> {
    Ok(match Option::<NumOrStr>::deserialize(d)? {
        Some(NumOrStr::Int(i)) => i != 0,
        Some(NumOrStr::Float(f)) => f != 0.0,
        Some(NumOrStr::Bool(b)) => b,
        Some(NumOrStr::Str(s)) => matches!(s.trim(), "1" | "true"),
        None => false,
    })
}

/// "12345" or 12345 -> Some(12345); "N/A", missing or garbage -> None
pub fn opt_u64<'de, D: Deserializer<'de>>(d: D) -> Result<Option<u64>, D::Error> {
    Ok(match Option::<NumOrStr>::deserialize(d)? {
        Some(NumOrStr::Int(i)) => u64::try_from(i).ok(),
        Some(NumOrStr::Float(f)) if f >= 0.0 => Some(f as u64),
        Some(NumOrStr::Str(s)) => s.trim().parse().ok(),
        _ => None,
    })
}

/// "123.456" or 123.456 -> Some(123.456)
pub fn opt_f64<'de, D: Deserializer<'de>>(d: D) -> Result<Option<f64>, D::Error> {
    Ok(match Option::<NumOrStr>::deserialize(d)? {
        Some(NumOrStr::Int(i)) => Some(i as f64),
        Some(NumOrStr::Float(f)) => Some(f),
        Some(NumOrStr::Str(s)) => s.trim().parse().ok().filter(|f: &f64| f.is_finite()),
        _ => None,
    })
}

/// "24000/1001" -> Some(Rational); "0/0" -> None
pub fn opt_rational<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Rational>, D::Error> {
    Ok(Option::<String>::deserialize(d)?.and_then(|s| s.parse().ok()))
}
