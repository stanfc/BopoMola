//! Space preference: concrete key traces, with original Chinese/English arbitration retained.
use core::engine::*;
use std::sync::Arc;

fn engine(first: bool, behavior: u32) -> Engine {
    let lex = core::Lexicon::parse("ㄋㄧˇ 你 -1\nㄋㄧˇ 祢 -2\nㄏㄠˇ 好 -1\nㄏㄠˇ 郝 -2\nㄋㄧˇ-ㄏㄠˇ 你好 -0.1\nㄇㄛ 摸 -1\nㄟˋ 欸 -1\n").unwrap();
    let mut e = Engine::with_lexicon(Arc::new(lex), Layout::Standard);
    e.set_english(true).unwrap();
    e.set_english_overwrite(false).unwrap();
    e.set_english_first(first).unwrap();
    assert!(e.set_space_behavior(behavior).unwrap().is_some());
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
fn original_is_the_default_and_invalid_values_do_not_change_it() {
    let (mut a, mut b) = (engine(true, 0), engine(true, 0));
    assert!(b.set_space_behavior(3).unwrap().is_none());
    assert!(b.set_space_behavior(u32::MAX).unwrap().is_none());
    for c in "su3cl3hello ".chars() {
        let key = if c == ' ' { Key::new(KeyKind::Space) } else { Key::ch(c, 0) };
        assert!(a.key(key).unwrap() == b.key(key).unwrap());
    }
    a.reset(ResetMode::Discard);
    text(&mut a, "su3");
    let out = a.key(Key::new(KeyKind::Space)).unwrap();
    assert!(out.commit.is_empty() && out.candidates == ["你", "祢"]);
}

#[test]
fn commit_sends_finished_text_and_exactly_one_space() {
    for first in [false, true] {
        let mut e = engine(first, 1);
        text(&mut e, "su3");
        let out = e.key(Key::new(KeyKind::Space)).unwrap();
        assert!(out.commit == "你 " && out.preedit.is_empty() && out.candidates.is_empty());
        assert!(text(&mut e, "cl3").preedit == "好", "Chinese can start again without Enter");
    }
    let mut e = engine(true, 1);
    assert!(text(&mut e, "hello ").commit == "hello ");
    assert!(text(&mut e, "world ").commit == "world ");
}

#[test]
fn compose_keeps_spaces_and_earlier_text_editable() {
    let mut e = engine(true, 2);
    let out = text(&mut e, "su3 pr ");
    assert!(out.preedit == "你 pr " && out.commit.is_empty() && out.candidates.is_empty());
    e.key(Key::new(KeyKind::Home)).unwrap();
    let out = e.key(Key::new(KeyKind::Down)).unwrap();
    assert!(out.candidates == ["你", "祢"]);
    assert!(e.pick(1).unwrap().unwrap().preedit == "祢 pr ");
}

#[test]
fn both_new_choices_preserve_first_tone_and_open_candidates() {
    for behavior in [1, 2] {
        let mut e = engine(true, behavior);
        let out = text(&mut e, "ai ");
        assert!(out.preedit == "摸" && out.commit.is_empty(), "Space still completes a single syllable");
        e.reset(ResetMode::Discard);
        text(&mut e, "su3");
        e.key(Key::new(KeyKind::Down)).unwrap();
        let out = e.key(Key::new(KeyKind::Space)).unwrap();
        assert!(out.commit.is_empty() && !out.candidates.is_empty(), "an open window keeps its Space handling");
    }
}

#[test]
fn both_new_choices_keep_middle_insertion_editable() {
    for behavior in [1, 2] {
        let mut e = engine(true, behavior);
        text(&mut e, "su3cl3");
        e.key(Key::new(KeyKind::Left)).unwrap();
        let out = e.key(Key::new(KeyKind::Space)).unwrap();
        assert!(out.preedit == "你 好" && out.commit.is_empty() && out.cursor_utf16 == 2);
        assert!(e.key(Key::new(KeyKind::Backspace)).unwrap().preedit == "你好");
    }
}

#[test]
fn ascii_runs_do_not_swallow_spaces_with_either_new_choice() {
    for behavior in [1, 2] {
        let mut e = engine(true, behavior);
        text(&mut e, "su3");
        e.set_ascii(true).unwrap();
        text(&mut e, "pr");
        let out = e.key(Key::new(KeyKind::Space)).unwrap();
        if behavior == 1 { assert!(out.commit == "你pr " && out.preedit.is_empty()); }
        else { assert!(out.preedit == "你pr " && out.commit.is_empty()); }
        e.set_ascii(false).unwrap();
        let out = text(&mut e, "cl3");
        assert!(out.preedit == if behavior == 1 { "好" } else { "你pr 好" });
    }
}

#[test]
fn space_choices_do_not_change_the_known_pro4_tone_decision() {
    let table = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().join("data/lexicon/english.tsv");
    for behavior in [0, 1, 2] {
        let mut e = engine(true, behavior);
        assert!(e.load_auto_english(&table));
        assert!(text(&mut e, "pro4").preedit == "pro4", "keep the existing English-table decision");
    }
}

#[test]
fn literal_word_spacing_does_not_split_off_a_phonetic_suffix() {
    for behavior in [1, 2] {
        let mut e = engine(true, behavior);
        let out = text(&mut e, "helloai ");
        if behavior == 1 { assert!(out.commit == "helloai " && out.preedit.is_empty()); }
        else { assert!(out.preedit == "helloai " && out.commit.is_empty()); }
        e.reset(ResetMode::Discard);
        text(&mut e, "ai");
        let out = e.key(Key { kind: KeyKind::Space, ch: '\0', modifiers: MOD_SHIFT }).unwrap();
        if behavior == 1 { assert!(out.commit == "ai " && out.preedit.is_empty()); }
        else { assert!(out.preedit == "ai " && out.commit.is_empty()); }
    }
}

#[test]
fn preference_changes_keep_pending_text_and_modifier_shortcuts_pass_through() {
    let mut e = engine(true, 0);
    text(&mut e, "su");
    let out = e.set_space_behavior(1).unwrap().unwrap();
    assert!(out.preedit == "su" && out.commit.is_empty());
    let out = e.key(Key { kind: KeyKind::Space, ch: '\0', modifiers: MOD_CONTROL }).unwrap();
    assert!(!out.handled && out.preedit == "su" && out.commit.is_empty());
    assert!(text(&mut e, "3 ").commit == "你 ");
    text(&mut e, "cl3");
    assert!(e.key(Key::new(KeyKind::Space)).unwrap().commit == "好 ", "reset/commit preserves the choice");
}

#[test]
fn space_choices_do_not_override_windows_key_scheme() {
    let mut e = engine(false, 1);
    e.set_key_scheme(1).unwrap();
    text(&mut e, "su3");
    let out = e.key(Key::new(KeyKind::Space)).unwrap();
    assert!(out.preedit == "你 " && out.commit.is_empty());
}

#[test]
fn repeated_spaces_across_the_composition_cap_are_never_lost_or_duplicated() {
    for behavior in [1, 2] {
        let mut e = engine(true, behavior);
        text(&mut e, "su3");
        let mut committed = String::new();
        for _ in 0..140 {
            let out = e.key(Key::new(KeyKind::Space)).unwrap();
            committed.push_str(&out.commit);
            if !out.handled { committed.push(' '); } // the host inserts a passed-through Space
        }
        committed.push_str(&e.reset(ResetMode::Commit).commit);
        assert!(committed == format!("你{}", " ".repeat(140)));
    }
}
