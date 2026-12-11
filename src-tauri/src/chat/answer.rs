//! Voice answers: short ones stay in a small card on the island, long or
//! structured ones go to the chat. The island (src/desktop/voiceReply.ts)
//! applies the same rules to the same text, so both sides agree.

/// Longest answer, in characters, that stays in the island's card.
pub(crate) const COMPACT_CHARS: usize = 230;
/// Most sentences that stay in the island's card.
pub(crate) const COMPACT_SENTENCES: usize = 3;
/// What Buzu says when the answer moves to the chat.
pub(crate) const LEAD_IN: &str = "Here's the full answer in the chat.";

/// True while `text` is short and plain enough for the island's card: no code,
/// table, heading or list, at most [`COMPACT_CHARS`] characters and
/// [`COMPACT_SENTENCES`] sentences.
pub(crate) fn fits_compact(text: &str) -> bool {
    let text = text.trim();
    if text.chars().count() > COMPACT_CHARS || text.contains("```") || text.contains("$$") {
        return false;
    }
    let mut list_lines = 0;
    for line in text.lines().map(str::trim_start) {
        if line.starts_with('|') || line.starts_with('#') || line.starts_with('>') {
            return false;
        }
        let numbered = line.split_once(['.', ')']).is_some_and(|(n, rest)| {
            !n.is_empty()
                && n.len() <= 2
                && n.chars().all(|c| c.is_ascii_digit())
                && rest.starts_with(' ')
        });
        if line.starts_with("- ") || line.starts_with("* ") || line.starts_with("• ") || numbered
        {
            list_lines += 1;
        }
    }
    if list_lines >= 2 {
        return false;
    }
    sentences(text) <= COMPACT_SENTENCES
}

/// Sentence ends: . ! ? followed by a space or the end, not inside numbers.
fn sentences(text: &str) -> usize {
    let chars: Vec<char> = text.chars().collect();
    let mut count = 0;
    for (i, c) in chars.iter().enumerate() {
        if matches!(c, '.' | '!' | '?' | '؟') {
            let next = chars.get(i + 1);
            let ends = next.is_none_or(|n| n.is_whitespace());
            let repeated = next.is_some_and(|n| matches!(n, '.' | '!' | '?'));
            if ends && !repeated {
                count += 1;
            }
        }
    }
    count.max(usize::from(!text.is_empty()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_plain_answers_stay_compact() {
        assert!(fits_compact("It's 3:45 PM."));
        assert!(fits_compact(
            "Paris is the capital of France. It has about 2.1 million people."
        ));
        assert!(fits_compact("Done! Volume is 40%. Anything else?"));
        assert!(fits_compact("Sure"));
    }

    #[test]
    fn long_or_structured_answers_go_to_chat() {
        assert!(!fits_compact(&"word ".repeat(60)));
        assert!(!fits_compact("One. Two. Three. Four."));
        assert!(!fits_compact("Try this:\n```\nls\n```"));
        assert!(!fits_compact("Steps:\n1. Open it\n2. Click Save"));
        assert!(!fits_compact("- milk\n- eggs"));
        assert!(!fits_compact("| a | b |\n|---|---|"));
        assert!(!fits_compact("# Title\nText"));
        assert!(fits_compact("Version 2.5 is out... finally."));
    }
}
