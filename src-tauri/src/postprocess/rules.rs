use once_cell::sync::Lazy;
use regex::Regex;

// Pre-compiled regexy — Lazy żeby kompilacja działa się raz przy pierwszym wywołaniu.
static MULTI_WS: Lazy<Regex> = Lazy::new(|| Regex::new(r"\s+").unwrap());
// "tekst ." → "tekst."  (spacja przed interpunkcją podstawową)
static SPACE_BEFORE_PUNCT: Lazy<Regex> = Lazy::new(|| Regex::new(r"\s+([,;.:?!])").unwrap());
// Capitalize litera po `.`, `!`, `?` + spacja(-e)
static SENTENCE_START: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"([.!?])\s+(\p{Ll})").unwrap());

/// Zamienia ASCII cudzysłowy `"..."` na polskie `„..."` (paruje od lewej do prawej).
/// Nieparzysty cudzysłów na końcu zostawia jako jest.
fn ascii_to_polish_quotes(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + s.matches('"').count() * 2);
    let mut open = true;
    for ch in s.chars() {
        if ch == '"' {
            // Polskie cudzysłowy: dolny otwierający „ (U+201E), górny zamykający " (U+201D).
            out.push(if open { '\u{201E}' } else { '\u{201D}' });
            open = !open;
        } else {
            out.push(ch);
        }
    }
    out
}

/// Apply text replacements zdefiniowane przez usera w settings.
/// Implementacja literalna (substring replace), bez regex — user-friendly.
/// Wykonywane PRZED regułami stylistycznymi, żeby user mógł np. zamienić "małpa" → "@".
fn apply_replacements(s: &str, replacements: &[[String; 2]]) -> String {
    let mut out = s.to_string();
    for pair in replacements {
        let from = &pair[0];
        let to = &pair[1];
        if from.is_empty() {
            continue;
        }
        out = out.replace(from.as_str(), to);
    }
    out
}

/// Kapitalizuje pierwszą literę (jeśli mała) + literę po `.`, `!`, `?` + spacji.
fn capitalize_sentences(s: &str) -> String {
    let mut chars: Vec<char> = s.chars().collect();

    // Pierwsza znak
    if let Some(first) = chars.first().copied() {
        if first.is_lowercase() {
            let mut upper = first.to_uppercase();
            if let Some(u) = upper.next() {
                chars[0] = u;
            }
        }
    }

    // Po `[.!?]\s+(\p{Ll})` zamień małą literę na dużą
    // Implementacja przez regex — łatwiej niż ręczne skanowanie.
    let s2: String = chars.into_iter().collect();
    SENTENCE_START
        .replace_all(&s2, |caps: &regex::Captures| {
            let punct = caps.get(1).unwrap().as_str();
            let space = &caps[0][punct.len()..caps[0].len() - caps.get(2).unwrap().as_str().len()];
            let letter = caps.get(2).unwrap().as_str();
            let upper: String = letter
                .chars()
                .next()
                .map(|c| c.to_uppercase().collect::<String>())
                .unwrap_or_default();
            format!("{punct}{space}{upper}")
        })
        .into_owned()
}

/// Pełen pipeline reguł PL (deterministyczne, bez LLM).
/// Stosowane zawsze (chyba że `rules_enabled = false` w settings).
pub fn apply(text: &str, replacements: &[[String; 2]]) -> String {
    let mut s = text.trim().to_string();
    if s.is_empty() {
        return s;
    }

    // 1. User text replacements
    s = apply_replacements(&s, replacements);

    // 2. Trim + collapse whitespace
    s = MULTI_WS.replace_all(&s, " ").into_owned();

    // 3. No space before basic punct
    s = SPACE_BEFORE_PUNCT.replace_all(&s, "$1").into_owned();

    // 4. Polskie cudzysłowy
    s = ascii_to_polish_quotes(&s);

    // 5. Capitalize
    s = capitalize_sentences(&s);

    s.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collapses_whitespace() {
        assert_eq!(apply("ala  ma   kota", &[]), "Ala ma kota");
    }

    #[test]
    fn removes_space_before_punctuation() {
        assert_eq!(apply("kot , pies .", &[]), "Kot, pies.");
    }

    #[test]
    fn capitalizes_sentences() {
        assert_eq!(
            apply("kot zjadł mysz. potem zasnął.", &[]),
            "Kot zjadł mysz. Potem zasnął."
        );
    }

    #[test]
    fn polish_quotes() {
        assert_eq!(
            apply(r#"powiedział "cześć" i wyszedł."#, &[]),
            "Powiedział „cześć\u{201D} i wyszedł."
        );
    }

    #[test]
    fn applies_replacements() {
        let reps = [[" małpa ".into(), "@".into()], [" kropka ".into(), ".".into()]];
        assert_eq!(
            apply("admin małpa example kropka com", &reps),
            "Admin@example.com"
        );
    }

    #[test]
    fn rules_idempotent_on_clean_text() {
        let s = "Krótkie zdanie. Drugie zdanie.";
        assert_eq!(apply(s, &[]), s);
    }

    #[test]
    fn preserves_diacritics() {
        assert_eq!(
            apply("zażółć gęślą jaźń", &[]),
            "Zażółć gęślą jaźń"
        );
    }
}
