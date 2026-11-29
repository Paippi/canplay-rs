//! Language code normalisation.
//!
//! Files tag languages inconsistently: ISO 639-1 (`en`), ISO 639-2/B (`ger`),
//! ISO 639-2/T (`deu`) or with a region (`en-US`). [`normalize`] maps all of these
//! to the three-letter ISO 639-2/T code for the languages in the table below;
//! anything else is lower-cased and returned with its region removed.

/// (ISO 639-1, ISO 639-2/T, ISO 639-2/B if different)
const LANGUAGES: &[(&str, &str, Option<&str>)] = &[
    ("ar", "ara", None),
    ("bg", "bul", None),
    ("cs", "ces", Some("cze")),
    ("da", "dan", None),
    ("de", "deu", Some("ger")),
    ("el", "ell", Some("gre")),
    ("en", "eng", None),
    ("es", "spa", None),
    ("et", "est", None),
    ("fa", "fas", Some("per")),
    ("fi", "fin", None),
    ("fr", "fra", Some("fre")),
    ("he", "heb", None),
    ("hi", "hin", None),
    ("hr", "hrv", None),
    ("hu", "hun", None),
    ("id", "ind", None),
    ("is", "isl", Some("ice")),
    ("it", "ita", None),
    ("ja", "jpn", None),
    ("ko", "kor", None),
    ("lt", "lit", None),
    ("lv", "lav", None),
    ("nb", "nob", None),
    ("nl", "nld", Some("dut")),
    ("nn", "nno", None),
    ("no", "nor", None),
    ("pl", "pol", None),
    ("pt", "por", None),
    ("ro", "ron", Some("rum")),
    ("ru", "rus", None),
    ("sk", "slk", Some("slo")),
    ("sl", "slv", None),
    ("sr", "srp", None),
    ("sv", "swe", None),
    ("th", "tha", None),
    ("tr", "tur", None),
    ("uk", "ukr", None),
    ("vi", "vie", None),
    ("zh", "zho", Some("chi")),
];

/// Codes meaning "no particular language".
const UNDETERMINED: &[&str] = &["und", "zxx", "mis", "mul", "qaa"];

/// Normalise a language code: `"en"`, `"EN-us"`, `"eng"` -> `"eng"`; `"ger"` -> `"deu"`.
pub fn normalize(code: &str) -> String {
    let base = code
        .trim()
        .split(['-', '_'])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    LANGUAGES
        .iter()
        .find(|(one, t, b)| base == *one || base == *t || b.is_some_and(|b| base == b))
        .map(|(_, t, _)| (*t).to_owned())
        .unwrap_or(base)
}

/// True if both codes refer to the same language.
pub fn same(a: &str, b: &str) -> bool {
    let a = normalize(a);
    !a.is_empty() && a == normalize(b)
}

/// True for `und` and similar codes, and for empty strings.
pub fn is_undetermined(code: &str) -> bool {
    let n = normalize(code);
    n.is_empty() || UNDETERMINED.contains(&n.as_str())
}

/// True if the code is in the built-in table (used to spot language tokens in file names).
pub fn is_known(code: &str) -> bool {
    let n = normalize(code);
    LANGUAGES.iter().any(|(_, t, _)| *t == n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalises() {
        assert_eq!(normalize("en"), "eng");
        assert_eq!(normalize("ENG"), "eng");
        assert_eq!(normalize("en-US"), "eng");
        assert_eq!(normalize("ger"), "deu");
        assert_eq!(normalize("fi"), "fin");
        assert_eq!(normalize("tlh"), "tlh");
        assert!(same("en", "eng"));
        assert!(!same("en", "fin"));
        assert!(is_undetermined("und"));
        assert!(is_undetermined(""));
        assert!(is_known("sv"));
        assert!(!is_known("forced"));
    }
}
