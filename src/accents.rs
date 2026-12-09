//! Looking up accented variants in the `config::ACCENTS` table.

use crate::config::ACCENTS;

/// Returns the variants of `c`, or `None` if it has none.
///
/// If `c` is uppercase, so are the variants (N → Ñ). Those without a
/// single-character uppercase form (ß, ª, €…) are left as they are.
pub fn variants_for(c: char) -> Option<Vec<String>> {
    let lower = c.to_lowercase().next()?;
    let (_, variants) = ACCENTS.iter().find(|(base, _)| *base == lower)?;
    let is_upper = c != lower;

    let variants = variants
        .iter()
        .map(|v| if is_upper { to_upper_if_single_char(v) } else { v.to_string() })
        .collect();
    Some(variants)
}

/// `true` if holding `c` down should open the popup.
pub fn has_variants(c: char) -> bool {
    variants_for(c).is_some()
}

fn to_upper_if_single_char(s: &str) -> String {
    let upper = s.to_uppercase();
    if upper.chars().count() == 1 { upper } else { s.to_string() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lowercase() {
        assert_eq!(variants_for('n'), Some(vec!["ñ".to_string()]));
    }

    #[test]
    fn uppercase() {
        assert_eq!(variants_for('N'), Some(vec!["Ñ".to_string()]));
    }

    #[test]
    fn uppercase_keeps_variants_without_single_char_upper() {
        // "ß".to_uppercase() == "SS" (two characters): "ß" is kept.
        assert_eq!(variants_for('S'), Some(vec!["ß".to_string(), "§".to_string()]));
    }

    #[test]
    fn symbols() {
        assert_eq!(variants_for('?'), Some(vec!["¿".to_string()]));
    }

    #[test]
    fn no_variants() {
        assert_eq!(variants_for('x'), None);
        assert!(!has_variants('1'));
    }
}
