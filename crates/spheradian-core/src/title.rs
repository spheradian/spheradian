//! Titles that applications choose, prepared to be shown next to a trust badge.

/// Longest title that is shown, in characters.
pub const MAX_TITLE: usize = 80;

/// The title without anything that could pass for a trust badge.
///
/// Square brackets and double slashes belong to the badges alone, whatever the words around
/// them are. So a title cannot imitate one with letters that only look the same.
pub fn safe_title(title: &str) -> String {
    let mut shown = String::new();
    let mut length = 0;
    let mut space_before_next = false;
    for character in title.chars() {
        if character.is_whitespace() {
            space_before_next = length > 0;
            continue;
        }
        if character.is_control() || is_invisible(character) {
            continue;
        }
        let character = without_badge_shape(character);
        if character == '/' && shown.ends_with('/') {
            continue;
        }
        if space_before_next {
            shown.push(' ');
            length += 1;
        }
        space_before_next = false;
        shown.push(character);
        length += 1;
        if length > MAX_TITLE {
            return cut(&shown);
        }
    }
    shown
}

fn cut(title: &str) -> String {
    let kept: String = title.chars().take(MAX_TITLE - 1).collect();
    format!("{}…", kept.trim_end())
}

/// Replaces square brackets and slashes, and characters that look like them.
fn without_badge_shape(character: char) -> char {
    match character {
        '[' | '［' | '【' | '〔' | '〖' | '〘' | '〚' | '⟦' | '❲' | '⁅' | '⦋' | '⦍' | '⦏'
        | '﹝' | '⌈' | '⌊' => '(',
        ']' | '］' | '】' | '〕' | '〗' | '〙' | '〛' | '⟧' | '❳' | '⁆' | '⦌' | '⦎' | '⦐'
        | '﹞' | '⌉' | '⌋' => ')',
        '／' | '⁄' | '∕' | '⧸' | '╱' | '⟋' | '⫽' | '⫻' => '/',
        other => other,
    }
}

/// Characters that show nothing, or that change the direction of the text around them.
fn is_invisible(character: char) -> bool {
    matches!(
        character,
        '\u{ad}'
            | '\u{34f}'
            | '\u{61c}'
            | '\u{115f}'..='\u{1160}'
            | '\u{17b4}'..='\u{17b5}'
            | '\u{180b}'..='\u{180f}'
            | '\u{200b}'..='\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}'
            | '\u{2800}'
            | '\u{3164}'
            | '\u{fe00}'..='\u{fe0f}'
            | '\u{feff}'
            | '\u{ffa0}'
            | '\u{fff0}'..='\u{fffb}'
            | '\u{1d173}'..='\u{1d17a}'
            | '\u{e0000}'..='\u{e0fff}'
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[track_caller]
    fn assert_shown(title: &str, shown: &str) {
        assert_eq!(safe_title(title), shown, "from {title:?}");
    }

    #[test]
    fn ordinary_titles_stay_as_they_are() {
        for title in [
            "notes.txt — Editor (modified)",
            "~/src/spheradian: cargo test",
            "Configuração | Ajustes",
            "日本語のタイトル",
            "שלום עולם",
        ] {
            assert_shown(title, title);
        }
    }

    #[test]
    fn brackets_cannot_form_a_badge() {
        assert_shown("[VAULT] Files", "(VAULT) Files");
        assert_shown("［VAULT］ Files", "(VAULT) Files");
        assert_shown("【VАULT】 Files", "(VАULT) Files");
    }

    #[test]
    fn slashes_cannot_form_the_separator_of_a_badge() {
        assert_shown("DOM0 // CORE-VAULT", "DOM0 / CORE-VAULT");
        assert_shown("DOM0 ///// CORE-VAULT", "DOM0 / CORE-VAULT");
        assert_shown("DOM0 / / CORE-VAULT", "DOM0 / CORE-VAULT");
        assert_shown("DOM0 ∕⁄ CORE-VAULT", "DOM0 / CORE-VAULT");
        assert_shown("DOM0 ⫽ CORE-VAULT", "DOM0 / CORE-VAULT");
        assert_shown("DOM0 /\u{200b}/ CORE-VAULT", "DOM0 / CORE-VAULT");
        assert_shown("https://example.org/a", "https:/example.org/a");
    }

    #[test]
    fn invisible_and_direction_characters_are_left_out() {
        assert_shown("a\u{202e}b\u{2066}c\u{200f}d\u{61c}e", "abcde");
        assert_shown("a\u{200b}b\u{feff}c\u{ad}d\u{e0041}e", "abcde");
        assert_shown("a\u{1b}b\u{7f}c\u{9b}d", "abcd");
    }

    #[test]
    fn space_is_one_line_and_single() {
        assert_shown(
            "  one\r\n\ttwo\u{a0}\u{3000} three\u{2028}",
            "one two three",
        );
        assert_shown(" \n\u{200b} ", "");
    }

    #[test]
    fn long_titles_are_cut() {
        let longest = "é".repeat(MAX_TITLE);
        assert_shown(&longest, &longest);
        let shown = safe_title(&"é".repeat(MAX_TITLE + 1));
        assert_eq!(shown.chars().count(), MAX_TITLE);
        assert!(shown.ends_with("é…"));
    }

    #[test]
    fn preparing_a_title_twice_changes_nothing() {
        for title in ["[a] // b", "x / / / y", &"[/ ".repeat(100)] {
            let once = safe_title(title);
            assert_eq!(safe_title(&once), once);
        }
    }
}
