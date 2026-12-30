//! The random code that opens the library when the passphrase is forgotten.

use age::secrecy::{ExposeSecret, SecretString};

/// Crockford's Base32. It leaves out I, L, O, and U, which are easy to misread.
const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
/// Five bits each, so 140 bits.
const CHARS: usize = 28;
const GROUP: usize = 4;

/// Always in the form the patient sees, with uppercase letters and hyphens.
/// That exact text locks the recovery copy, so other age tools accept it too.
pub struct RecoveryCode(SecretString);

impl RecoveryCode {
    pub fn random() -> Result<Self, getrandom::Error> {
        let mut bytes = [0; CHARS];
        getrandom::fill(&mut bytes)?;
        // 256 is a multiple of 32, so every character is equally likely.
        Ok(Self::format(
            bytes.map(|byte| ALPHABET[usize::from(byte % 32)]),
        ))
    }

    /// Accepts any case, spacing, and hyphens, and the usual misreadings.
    pub fn parse(typed: &str) -> Option<Self> {
        let mut chars = [0; CHARS];
        let mut count = 0;
        for char in typed.chars() {
            let char = match char.to_ascii_uppercase() {
                'O' => '0',
                'I' | 'L' => '1',
                '-' | '‐' | '‑' | '–' | '—' => continue,
                char if char.is_whitespace() => continue,
                char => char,
            };
            let char = u8::try_from(char).ok().filter(|c| ALPHABET.contains(c))?;
            *chars.get_mut(count)? = char;
            count += 1;
        }
        (count == CHARS).then(|| Self::format(chars))
    }

    fn format(chars: [u8; CHARS]) -> Self {
        let mut code = String::with_capacity(CHARS + CHARS / GROUP - 1);
        for (index, char) in chars.into_iter().enumerate() {
            if index > 0 && index % GROUP == 0 {
                code.push('-');
            }
            code.push(char::from(char));
        }
        Self(code.into())
    }

    pub fn secret(&self) -> &SecretString {
        &self.0
    }
}

impl PartialEq for RecoveryCode {
    fn eq(&self, other: &Self) -> bool {
        self.0.expose_secret() == other.0.expose_secret()
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    fn text(code: &RecoveryCode) -> &str {
        code.0.expose_secret()
    }

    #[test]
    fn a_code_has_at_least_128_random_bits_and_is_easy_to_copy() {
        let codes: Vec<_> = (0..500).map(|_| RecoveryCode::random().unwrap()).collect();
        let mut seen = vec![HashSet::new(); CHARS];
        for code in &codes {
            let groups: Vec<_> = text(code).split('-').collect();
            assert_eq!(groups.len(), 7);
            assert!(groups.iter().all(|group| group.len() == 4));
            for (index, char) in groups.concat().bytes().enumerate() {
                seen[index].insert(char);
            }
        }
        // Every place takes all 32 values, which is 5 bits.
        assert!(seen.iter().all(|values| values.len() == 32));
        const { assert!(CHARS * 5 >= 128) };
        let distinct: HashSet<_> = codes.iter().map(text).collect();
        assert_eq!(distinct.len(), codes.len());
    }

    #[test]
    fn reads_a_code_however_it_was_typed() {
        let code = RecoveryCode::parse("0123-4567-89AB-CDEF-GHJK-MNPQ-RSTV").unwrap();
        assert_eq!(text(&code), "0123-4567-89AB-CDEF-GHJK-MNPQ-RSTV");
        for typed in [
            "0123456789abcdefghjkmnpqrstv",
            " o12 3—4567 89ab-cdef ghjk\nmnpq rstv ",
            "Ol23-4567-89AB-CDEF-GHJK-MNPQ-RSTV",
        ] {
            assert!(RecoveryCode::parse(typed) == Some(RecoveryCode(code.0.clone())));
        }
        for typed in [
            "",
            "0123-4567-89AB-CDEF-GHJK-MNPQ-RST",
            "0123-4567-89AB-CDEF-GHJK-MNPQ-RSTVW",
            "0123-4567-89AB-CDEF-GHJK-MNPQ-RSTU",
            "0123-4567-89AB-CDEF-GHJK-MNPQ-RSTñ",
        ] {
            assert!(RecoveryCode::parse(typed).is_none(), "{typed}");
        }
    }
}
