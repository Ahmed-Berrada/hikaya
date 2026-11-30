//! Learning from edits made where the text was typed, as Wispr Flow does.
//!
//! Some time after Hikaya types a dictation, the app reads the text field it
//! typed into. [`corrected_span`] finds the part of that field that is the
//! dictation, as the user left it. When a few words changed ("a med" →
//! "Ahmed"), the pair goes to [`crate::corrections::extract_substitutions`]
//! like a correction made in History. The rest of the field is never kept.

use similar::{capture_diff_slices, Algorithm, DiffOp};

/// Dictations longer than this are not followed: the longer the text, the
/// more an edit is a rewrite rather than a fixed word.
pub const MAX_WORDS: usize = 120;
/// Fields longer than this are not searched.
pub const MAX_FIELD_CHARS: usize = 20_000;
/// The edited dictation keeps at least this share of its words; below it,
/// the user rewrote the text or the field holds something else.
const MIN_KEPT: f64 = 0.6;
/// How many words longer or shorter than the dictation the edited span may
/// be.
const SLACK: usize = 3;

/// A word of a text and where it sits.
struct Word {
    key: String,
    start: usize,
    end: usize,
}

fn words(text: &str) -> Vec<Word> {
    let mut out = Vec::new();
    let mut start = None;
    let inside = |c: char| c.is_alphanumeric() || c == '\'' || c == '’';
    for (i, c) in text.char_indices() {
        match (inside(c), start) {
            (true, None) => start = Some(i),
            (false, Some(s)) => {
                out.push(Word {
                    key: text[s..i].to_lowercase().replace('’', "'"),
                    start: s,
                    end: i,
                });
                start = None;
            }
            _ => {}
        }
    }
    if let Some(s) = start {
        out.push(Word {
            key: text[s..].to_lowercase().replace('’', "'"),
            start: s,
            end: text.len(),
        });
    }
    out
}

/// Words that appear in both, in order, over the dictation's length.
fn kept_share(typed: &[String], span: &[String]) -> f64 {
    let kept: usize = capture_diff_slices(Algorithm::Myers, typed, span)
        .iter()
        .map(|op| match op {
            DiffOp::Equal { len, .. } => *len,
            _ => 0,
        })
        .sum();
    kept as f64 / typed.len().max(1) as f64
}

/// The dictation as the user left it in `field`, when they changed some of
/// its words; `None` when it is unchanged, gone, rewritten, too long, or
/// cannot be told apart from the rest of the field.
pub fn corrected_span(typed: &str, field: &str) -> Option<String> {
    if field.chars().count() > MAX_FIELD_CHARS {
        return None;
    }
    let typed_words: Vec<String> = words(typed).into_iter().map(|w| w.key).collect();
    if typed_words.len() < 2 || typed_words.len() > MAX_WORDS {
        return None;
    }
    let field_words = words(field);
    let keys: Vec<String> = field_words.iter().map(|w| w.key.clone()).collect();
    // Unchanged: the dictation's words are all there, in a row.
    if keys
        .windows(typed_words.len())
        .any(|window| window == typed_words.as_slice())
    {
        return None;
    }

    // Candidate spans start where one of the dictation's first words is, or
    // end where one of its last words is: a correction rarely changes both
    // ends of a sentence.
    let heads: Vec<&String> = typed_words.iter().take(SLACK).collect();
    let tails: Vec<&String> = typed_words.iter().rev().take(SLACK).collect();
    let n = typed_words.len();
    let lengths = n.saturating_sub(SLACK).max(1)..=n + SLACK;
    let mut best: Option<(f64, usize, usize)> = None;
    let mut consider = |from: usize, to: usize| {
        if to > keys.len() || from >= to {
            return;
        }
        let score = kept_share(&typed_words, &keys[from..to]);
        // Ties go to the span whose length is closest to the dictation's.
        let closer = |a: (usize, usize), b: (usize, usize)| {
            (a.1 - a.0).abs_diff(n) < (b.1 - b.0).abs_diff(n)
        };
        let better = match best {
            None => true,
            Some((s, f, t)) => score > s || (score == s && closer((from, to), (f, t))),
        };
        if better {
            best = Some((score, from, to));
        }
    };
    for (i, key) in keys.iter().enumerate() {
        if heads.contains(&key) {
            let offset = typed_words.iter().position(|w| w == key).unwrap_or(0);
            let from = i.saturating_sub(offset);
            for len in lengths.clone() {
                consider(from, from + len);
            }
        }
        if tails.contains(&key) {
            let from_end = typed_words.iter().rev().position(|w| w == key).unwrap_or(0);
            let to = i + 1 + from_end;
            for len in lengths.clone() {
                if let Some(from) = to.checked_sub(len) {
                    consider(from, to);
                }
            }
        }
    }
    let (score, mut from, mut to) = best?;
    if score < MIN_KEPT {
        return None;
    }
    // Words only added at the edges belong to the rest of the field
    // ("Thanks" on the next line), not to the edit. A replaced word at an
    // edge ("get hub" → "GitHub") is the edit, and stays.
    let ops = capture_diff_slices(Algorithm::Myers, &typed_words, &keys[from..to]);
    if let Some(DiffOp::Insert { new_len, .. }) = ops.first() {
        from += new_len;
    }
    if let Some(DiffOp::Insert { new_len, .. }) = ops.last() {
        to = to.saturating_sub(*new_len);
    }
    if from >= to {
        return None;
    }
    let span = &field[field_words[from].start..field_words[to - 1].end];
    // A typographic apostrophe the app put in is not a correction.
    let span = if typed.contains('’') {
        span.to_string()
    } else {
        span.replace('’', "'")
    };
    let span = span.as_str();
    // Only an edit of the words themselves counts, not of their case alone
    // or punctuation, which the style or the user's taste may change.
    let changed = !crate::corrections::extract_substitutions(typed, span).is_empty();
    changed.then(|| span.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::corrections::extract_substitutions;

    #[test]
    fn a_fixed_name_in_a_longer_message_is_found() {
        let typed = "Send the notes to a med and Sarah before noon.";
        let field = "Hi team,\nSend the notes to Ahmed and Sarah before noon.\nThanks";
        let span = corrected_span(typed, field).expect("edited");
        assert_eq!(span, "Send the notes to Ahmed and Sarah before noon");
        let learned = extract_substitutions(typed, &span);
        assert_eq!(learned.len(), 1);
        assert_eq!(learned[0].from, "a med");
        assert_eq!(learned[0].to, "Ahmed");
    }

    #[test]
    fn a_fix_at_the_first_word_is_found_from_the_end() {
        let typed = "get hub is down again for everyone";
        let field = "GitHub is down again for everyone";
        let span = corrected_span(typed, field).expect("edited");
        let learned = extract_substitutions(typed, &span);
        assert_eq!(learned[0].from, "get hub");
        assert_eq!(learned[0].to, "GitHub");
    }

    #[test]
    fn an_unchanged_dictation_teaches_nothing() {
        let typed = "On se voit demain à dix heures.";
        assert_eq!(
            corrected_span(typed, "Salut ! On se voit demain à dix heures."),
            None
        );
        // Only punctuation or capitals changed.
        assert_eq!(
            corrected_span(typed, "on se voit demain, à dix heures"),
            None
        );
    }

    #[test]
    fn a_rewrite_or_a_vanished_dictation_teaches_nothing() {
        let typed = "Can you send me the report before the meeting tomorrow";
        assert_eq!(
            corrected_span(typed, "Please share the Q3 numbers when you can"),
            None
        );
        assert_eq!(corrected_span(typed, ""), None);
        assert_eq!(corrected_span(typed, "Can you send"), None);
    }

    #[test]
    fn too_long_texts_are_not_followed() {
        let long = "word ".repeat(MAX_WORDS + 1);
        assert_eq!(corrected_span(&long, &long.replace("word", "ward")), None);
        let field = "x".repeat(MAX_FIELD_CHARS + 1);
        assert_eq!(corrected_span("a b c", &field), None);
        assert_eq!(
            corrected_span("hello", "hullo"),
            None,
            "one word is too little to place"
        );
    }

    #[test]
    fn french_apostrophes_match_either_way() {
        let typed = "J'ai envoyé le devis à mardi Tine";
        let field = "J’ai envoyé le devis à Martine";
        let span = corrected_span(typed, field).expect("edited");
        let learned = extract_substitutions(typed, &span);
        assert_eq!(learned[0].from, "mardi Tine");
        assert_eq!(learned[0].to, "Martine");
    }

    proptest::proptest! {
        #[test]
        fn never_panics(typed in "[a-zé’' .,\\n]{0,80}", field in "[a-zé’' .,\\n]{0,200}") {
            let _ = corrected_span(&typed, &field);
        }
    }
}
