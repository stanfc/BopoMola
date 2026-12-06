//! Behavior checks for the opt-in strategy, independent of the raw-display-only option.
use core::engine::*;
use std::sync::Arc;

fn engine(first: bool) -> Engine {
    let lex = core::Lexicon::parse("ㄋㄧˇ 你 -1\nㄋㄧˇ 祢 -2\nㄏㄠˇ 好 -1\nㄏㄠˇ 郝 -2\nㄋㄧˇ-ㄏㄠˇ 你好 -0.1\nㄇㄛ 摸 -1\n").unwrap();
    let mut e = Engine::with_lexicon(Arc::new(lex), Layout::Standard);
    e.set_english(true).unwrap();
    e.set_english_overwrite(false).unwrap();
    e.set_english_first(first).unwrap();
    e
}

fn text(e: &mut Engine, keys: &str) -> Output {
    let mut out = e.set_english_raw_preedit(false).unwrap();
    for c in keys.chars() {
        out = e.key(if c == ' ' { Key::new(KeyKind::Space) } else { Key::ch(c, 0) }).unwrap();
    }
    out
}

#[test]
fn raw_input_uses_the_existing_chinese_decoder_at_the_closing_key() {
    let mut e = engine(true);
    assert!(text(&mut e, "su").preedit == "su");
    assert!(e.pending_units() == ["ㄋㄧ"]);
    assert!(text(&mut e, "3cl3").preedit == "你好");
    assert!(e.syllables() == ["ㄋㄧˇ", "ㄏㄠˇ"]);
    e.reset(ResetMode::Discard);
    let out = text(&mut e, "Hellosu3cl3");
    assert!(out.preedit == "Hello你好" && out.commit.is_empty(), "the English prefix remains editable");
    assert!(e.key(Key::new(KeyKind::Enter)).unwrap().commit == "Hello你好");
}

#[test]
fn english_spaces_case_and_long_runs_keep_every_character() {
    for word in ["hello", "macOS", "NASA", "1984", "192.168.100.1", "x@y.com", "hello/world"] {
        let mut e = engine(true);
        text(&mut e, word);
        e.key(Key::new(KeyKind::Space)).unwrap();
        assert!(e.key(Key::new(KeyKind::Enter)).unwrap().commit == format!("{word} "));
    }
    let mut e = engine(true);
    let word = "x".repeat(70);
    text(&mut e, &word);
    assert!(e.key(Key::new(KeyKind::Enter)).unwrap().commit == word);
}

#[test]
fn a_legal_short_reading_needs_an_explicit_literal_escape() {
    let mut e = engine(true);
    assert!(text(&mut e, "ai ").preedit == "摸");
    e.reset(ResetMode::Discard);
    text(&mut e, "ai");
    e.key(Key { kind: KeyKind::Space, ch: '\0', modifiers: MOD_SHIFT }).unwrap();
    assert!(e.key(Key::new(KeyKind::Enter)).unwrap().commit == "ai ");
}

#[test]
fn deletion_reparses_raw_input_and_escape_preserves_prior_chinese() {
    let mut e = engine(true);
    text(&mut e, "sus");
    assert!(e.key(Key::new(KeyKind::Backspace)).unwrap().preedit == "su");
    assert!(text(&mut e, "3hello").preedit == "你hello");
    assert!(e.key(Key::new(KeyKind::Backspace)).unwrap().preedit == "你hell");
    assert!(e.key(Key::new(KeyKind::Esc)).unwrap().preedit == "你");
    text(&mut e, "cl");
    assert!(e.reset(ResetMode::Commit).commit == "你cl");
}

#[test]
fn punctuation_shortcuts_are_independent_and_keep_pending_english() {
    let mut e = engine(true);
    assert!(!e.key(Key::ch(',', MOD_CONTROL)).unwrap().handled);
    e.set_vchewing_punctuation(true).unwrap();
    for (key, want) in [(',', '，'), ('.', '。'), (';', '；'), ('\'', '、'), ('/', '？')] {
        e.reset(ResetMode::Discard);
        text(&mut e, "hello");
        let out = e.key(Key::ch(key, MOD_CONTROL)).unwrap();
        assert!(out.preedit == format!("hello{want}") && out.commit.is_empty());
    }
    for key in ['\'', '\\'] {
        e.reset(ResetMode::Discard);
        e.set_half_punct(HALF_PUNCT_ALL_MASK).unwrap();
        assert!(e.key(Key::ch(key, 0)).unwrap().preedit == "、");
    }
}

#[test]
fn candidate_direction_selects_the_right_span_and_falls_back_at_the_end() {
    let mut e = engine(true);
    text(&mut e, "su3cl3");
    e.key(Key::new(KeyKind::Left)).unwrap();
    e.set_candidate_forward(true).unwrap();
    let out = e.key(Key::new(KeyKind::Down)).unwrap();
    assert!(out.candidates == ["好", "郝"]);
    assert!(e.pick(1).unwrap().unwrap().preedit == "你郝");
    e.key(Key::new(KeyKind::End)).unwrap();
    let out = e.key(Key::new(KeyKind::Down)).unwrap();
    assert!(out.candidates.iter().all(|w| w != "你好"));
    e.set_candidate_forward(false).unwrap();
    e.key(Key::new(KeyKind::Left)).unwrap();
    let out = e.key(Key::new(KeyKind::Down)).unwrap();
    assert!(out.candidates == ["你", "祢"]);
}

#[test]
fn strategy_changes_settle_pending_text_without_sending_it_to_the_app() {
    let mut e = engine(true);
    text(&mut e, "su");
    let out = e.set_english_first(false).unwrap();
    assert!(out.preedit == "su" && out.commit.is_empty());
    assert!(e.key(Key::new(KeyKind::Enter)).unwrap().commit == "su");
}

#[test]
fn ascii_toggle_preserves_the_entire_raw_run_instead_of_its_phonetic_suffix() {
    let mut e = engine(true);
    text(&mut e, "hellosu");
    assert!(e.set_ascii(true).unwrap().preedit == "hellosu");
    text(&mut e, "X");
    assert!(e.set_ascii(false).unwrap().preedit == "hellosuX");
    assert!(e.key(Key::new(KeyKind::Enter)).unwrap().commit == "hellosuX");
}

#[test]
fn raw_input_can_be_settled_edited_and_reopened_in_the_middle() {
    let mut e = engine(true);
    text(&mut e, "su3cl3");
    e.key(Key::new(KeyKind::Left)).unwrap();
    assert!(text(&mut e, "x@y").preedit == "你x@y好");
    e.key(Key::new(KeyKind::Left)).unwrap();
    e.key(Key::new(KeyKind::Right)).unwrap();
    assert!(e.key(Key::new(KeyKind::Backspace)).unwrap().preedit == "你x@好");
    assert!(e.key(Key::new(KeyKind::Esc)).unwrap().preedit == "你好");
}

#[test]
fn all_new_switches_default_to_the_existing_behavior() {
    let (mut a, mut b) = (engine(false), engine(false));
    b.set_vchewing_punctuation(false).unwrap();
    b.set_candidate_forward(false).unwrap();
    for c in "su3cl3hello ".chars() {
        let k = if c == ' ' { Key::new(KeyKind::Space) } else { Key::ch(c, 0) };
        assert!(a.key(k).unwrap() == b.key(k).unwrap());
    }
}

#[test]
fn reading_preview_requires_a_whole_ordered_syllable_with_a_lexicon_prefix() {
    for (keys, want) in [("s", "ㄋ"), ("su", "ㄋㄧ"), ("cl", "ㄏㄠ"), ("a", "ㄇ"),
                         ("fi", ""), ("us", ""), ("sus", ""), ("hello", ""), ("hellosu", ""), ("This", "")] {
        let mut e = engine(true);
        text(&mut e, keys);
        assert!(e.english_reading_preview() == want);
    }
    let mut e = engine(true);
    text(&mut e, "su");
    e.key(Key::new(KeyKind::Backspace)).unwrap();
    assert!(e.english_reading_preview() == "ㄋ");
    text(&mut e, "u3");
    assert!(e.english_reading_preview().is_empty());
    text(&mut e, "cl");
    e.set_ascii(true).unwrap();
    assert!(e.english_reading_preview().is_empty());
    let mut e = engine(false);
    text(&mut e, "su");
    assert!(e.english_reading_preview().is_empty());
}

#[test]
fn querying_reading_preview_does_not_change_subsequent_key_outputs() {
    let (mut a, mut b) = (engine(true), engine(true));
    for c in "su3cl3hello ".chars() {
        let _ = b.english_reading_preview();
        let k = if c == ' ' { Key::new(KeyKind::Space) } else { Key::ch(c, 0) };
        assert!(a.key(k).unwrap() == b.key(k).unwrap());
    }
    assert!(a.reset(ResetMode::Commit) == b.reset(ResetMode::Commit));
}
