//! Writing styles per kind of app, as in Wispr Flow: "Formal", "Casual" or
//! "Very casual" for personal messages, work messages, email and the rest.
//!
//! A style is applied in code to the finished text, after any AI cleanup,
//! and only touches the first letter and the final period: asking the small
//! local model for a register made it translate or rewrite (see
//! `eval/cleanup`). Code editors and terminals are never restyled.

use crate::context::{AppKind, Target};
use serde::{Deserialize, Serialize};

/// How a dictation is written.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Style {
    /// "Hi Marc, the invoice is attached." Capital letter, final period.
    #[default]
    Formal,
    /// "Sounds good, see you tomorrow" Capital letter; one sentence keeps no
    /// final period.
    Casual,
    /// "sounds good see you tomorrow" Lowercase start, no final period.
    VeryCasual,
}

impl Style {
    /// The style stored under `name`, if it is one.
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "formal" => Some(Self::Formal),
            "casual" => Some(Self::Casual),
            "very_casual" => Some(Self::VeryCasual),
            _ => None,
        }
    }

    /// The name it is stored under.
    pub fn name(self) -> &'static str {
        match self {
            Self::Formal => "formal",
            Self::Casual => "casual",
            Self::VeryCasual => "very_casual",
        }
    }
}

/// Which style setting applies to an app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Category {
    /// WhatsApp, Telegram, Signal, Discord, Messenger…
    Personal,
    /// Slack, Microsoft Teams, Google Chat…
    Work,
    /// Outlook, Gmail, Thunderbird…
    Email,
    /// Documents, notes, browsers and anything unknown.
    Other,
}

/// Chat apps used for work; any other chat app counts as personal.
const WORK_CHATS: &[&str] = &[
    "slack",
    "microsoft teams",
    "teams",
    "google chat",
    "mattermost",
    "zoom",
    "webex",
];

/// The style setting for the app dictated into, or `None` where text must
/// stay exactly as written (code editors, terminals).
pub fn category(target: &Target) -> Option<Category> {
    match target.kind {
        AppKind::Code | AppKind::Terminal => None,
        AppKind::Email => Some(Category::Email),
        AppKind::Chat => {
            let name = target.display.to_lowercase();
            if WORK_CHATS.iter().any(|work| name == *work) {
                Some(Category::Work)
            } else {
                Some(Category::Personal)
            }
        }
        AppKind::Document | AppKind::Other => Some(Category::Other),
    }
}

/// The style chosen for each category.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Styles {
    /// Personal messages.
    pub personal: Style,
    /// Work messages.
    pub work: Style,
    /// Email.
    pub email: Style,
    /// Everything else.
    pub other: Style,
}

impl Default for Styles {
    /// Wispr Flow's defaults: messages casual, the rest formal.
    fn default() -> Self {
        Self {
            personal: Style::Casual,
            work: Style::Casual,
            email: Style::Formal,
            other: Style::Formal,
        }
    }
}

impl Styles {
    /// The style for a category.
    pub fn for_category(&self, category: Category) -> Style {
        match category {
            Category::Personal => self.personal,
            Category::Work => self.work,
            Category::Email => self.email,
            Category::Other => self.other,
        }
    }
}

/// Words whose capital stays in a very casual text: "I" and its forms.
fn keeps_capital(word: &str) -> bool {
    let word = word.trim_end_matches(|c: char| !c.is_alphanumeric() && c != '\'' && c != '’');
    if matches!(
        word,
        "I" | "I'm" | "I’m" | "I'll" | "I’ll" | "I'd" | "I’d" | "I've" | "I’ve"
    ) {
        return true;
    }
    // A name written with inner capitals (GitHub, iOS) or an acronym (API)
    // keeps its spelling; only a plain capitalized word is lowered.
    let mut letters = word.chars().filter(|c| c.is_alphabetic());
    letters.next();
    letters.any(char::is_uppercase)
}

/// Whether the text is one sentence: no sentence end before its last mark,
/// and no line break.
fn one_sentence(core: &str) -> bool {
    let body = core.trim_end_matches(['.', '!', '?', '…']);
    !body.contains(['.', '!', '?', '\n'])
}

/// Applies `style` to a finished dictation. Only the first letter and the
/// final mark change; surrounding spaces are kept.
pub fn apply(text: &str, style: Style) -> String {
    let start = text.len() - text.trim_start().len();
    let end = text.trim_end().len();
    if start >= end {
        return text.to_string();
    }
    let (lead, core, trail) = (&text[..start], &text[start..end], &text[end..]);
    let mut core = core.to_string();

    // The first letter.
    let first_word = core
        .split_whitespace()
        .next()
        .unwrap_or_default()
        .to_string();
    if let Some(first) = core.chars().next() {
        if first.is_alphabetic() {
            let rest = &core[first.len_utf8()..];
            core = match style {
                Style::Formal | Style::Casual => first.to_uppercase().collect::<String>() + rest,
                Style::VeryCasual if !keeps_capital(&first_word) => {
                    first.to_lowercase().collect::<String>() + rest
                }
                Style::VeryCasual => core.clone(),
            };
        }
    }

    // The final mark. An ellipsis, a question or an exclamation stays.
    let ends_with_period = core.ends_with('.') && !core.ends_with("..");
    match style {
        Style::Formal => {
            if core.chars().last().is_some_and(char::is_alphanumeric) {
                core.push('.');
            }
        }
        Style::Casual => {
            if ends_with_period && one_sentence(&core) {
                core.pop();
            }
        }
        Style::VeryCasual => {
            if ends_with_period {
                core.pop();
            }
        }
    }
    format!("{lead}{core}{trail}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context::{understand, Foreground};

    fn target(process: &str, title: &str) -> Target {
        understand(&Foreground {
            process: process.into(),
            title: title.into(),
        })
    }

    #[test]
    fn apps_fall_in_their_category() {
        assert_eq!(
            category(&target("WhatsApp.exe", "")),
            Some(Category::Personal)
        );
        assert_eq!(
            category(&target("Discord.exe", "")),
            Some(Category::Personal)
        );
        assert_eq!(category(&target("slack.exe", "")), Some(Category::Work));
        assert_eq!(category(&target("ms-teams.exe", "")), Some(Category::Work));
        assert_eq!(category(&target("OUTLOOK.EXE", "")), Some(Category::Email));
        assert_eq!(category(&target("WINWORD.EXE", "")), Some(Category::Other));
        assert_eq!(category(&target("Code.exe", "main.rs")), None);
        assert_eq!(category(&target("WindowsTerminal.exe", "")), None);
    }

    #[test]
    fn formal_capitalizes_and_ends_the_sentence() {
        assert_eq!(
            apply("hi Marc, the invoice is attached", Style::Formal),
            "Hi Marc, the invoice is attached."
        );
        assert_eq!(
            apply("On se voit demain ?", Style::Formal),
            "On se voit demain ?"
        );
        assert_eq!(apply("Already done.", Style::Formal), "Already done.");
    }

    #[test]
    fn casual_drops_the_period_of_one_sentence_only() {
        assert_eq!(
            apply("sounds good, see you tomorrow.", Style::Casual),
            "Sounds good, see you tomorrow"
        );
        assert_eq!(
            apply("Done. I'll send it tonight.", Style::Casual),
            "Done. I'll send it tonight."
        );
        assert_eq!(apply("Wait...", Style::Casual), "Wait...");
    }

    #[test]
    fn very_casual_lowers_the_start_but_not_names_or_i() {
        assert_eq!(
            apply("Sounds good, see you tomorrow.", Style::VeryCasual),
            "sounds good, see you tomorrow"
        );
        assert_eq!(
            apply("D'accord, à demain.", Style::VeryCasual),
            "d'accord, à demain"
        );
        assert_eq!(apply("I'm on my way.", Style::VeryCasual), "I'm on my way");
        assert_eq!(
            apply("GitHub is down again.", Style::VeryCasual),
            "GitHub is down again"
        );
        assert_eq!(
            apply("API keys rotated!", Style::VeryCasual),
            "API keys rotated!"
        );
        assert_eq!(
            apply("Ready? Let's go.", Style::VeryCasual),
            "ready? Let's go"
        );
    }

    #[test]
    fn spaces_and_line_breaks_around_the_text_are_kept() {
        assert_eq!(apply("  hello there ", Style::Formal), "  Hello there. ");
        assert_eq!(apply("\n", Style::Formal), "\n");
        assert_eq!(apply("", Style::VeryCasual), "");
        assert_eq!(
            apply("Line one.\nLine two.", Style::Casual),
            "Line one.\nLine two.",
            "two lines are not one sentence"
        );
    }

    #[test]
    fn a_period_after_a_lone_period_is_dropped_as_usual() {
        // Found by the property test on CI: only the last period goes.
        assert_eq!(apply(". .", Style::VeryCasual), ". ");
        assert_eq!(apply(". .", Style::Casual), ". .");
    }

    #[test]
    fn styles_are_stored_by_name() {
        for style in [Style::Formal, Style::Casual, Style::VeryCasual] {
            assert_eq!(Style::parse(style.name()), Some(style));
        }
        assert_eq!(Style::parse("shouty"), None);
    }

    proptest::proptest! {
        #[test]
        fn only_case_and_the_final_period_change(text in "[ a-zA-Zéà'.?!,\\n]{0,60}") {
            let norm = |s: &str| {
                s.to_lowercase()
                    .trim_end_matches(|c: char| c == '.' || c.is_whitespace())
                    .to_string()
            };
            for style in [Style::Formal, Style::Casual, Style::VeryCasual] {
                let styled = apply(&text, style);
                proptest::prop_assert_eq!(norm(&styled), norm(&text));
            }
        }
    }
}
