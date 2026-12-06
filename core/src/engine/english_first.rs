//! Opt-in English-first input. The existing run is the bounded raw buffer; accepted readings use the normal decoder.
//! Behaviors are specified independently in docs/spec/english-mixed.md §18; no foreign parser or language model is used.
use super::*;

impl Engine {
    pub fn set_english_first(&mut self, on: bool) -> Result<Output, EngineError> {
        if self.english_first == on {
            return self.handled();
        }
        self.catch_up_pred();
        self.setting_changed();
        // Settle the previous strategy before changing it. In particular, never reinterpret a pending numeric run.
        let flushed = self.digit_flush()?;
        let out = self.settle_with(flushed)?;
        self.cands = None;
        self.clear_pred();
        self.english_first = on;
        if self.first_active() && self.pend.iter().any(Option::is_some) {
            self.first_adopt_pending()?;
        }
        self.pred_dirty = true;
        self.refresh_pred();
        Ok(self.view(true, out.commit))
    }

    pub fn set_vchewing_punctuation(&mut self, on: bool) -> Result<Output, EngineError> {
        self.vchewing_punctuation = on;
        self.setting_changed();
        self.handled()
    }

    pub fn set_candidate_forward(&mut self, on: bool) -> Result<Output, EngineError> {
        if self.candidate_forward != on {
            self.candidate_forward = on;
            self.cands = None; // an existing window's spans belong to the previous direction
            self.setting_changed();
        }
        self.handled()
    }

    pub(super) fn first_active(&self) -> bool {
        self.english_first && self.shadow_on() && !self.ascii && self.key_scheme == 0
    }

    /// A read-only preview of a whole unresolved syllable, never an arbitrary English suffix.
    /// The lexicon's interned readings supply both complete syllables and their possible prefixes.
    pub fn english_reading_preview(&self) -> String {
        if !self.first_active() || self.cands.is_some() || self.drun.is_some() { return String::new(); }
        let Some(cols) = Self::first_columns(&self.run) else { return String::new() };
        let reading: String = cols.iter().flatten().collect();
        if self.lex.syllables().iter().any(|s| s.starts_with(&reading)) { reading } else { String::new() }
    }

    /// Wider literal ASCII runs remain local to this strategy; legacy English-token recognition is unchanged.
    pub(super) fn first_literal_at(&self, at: usize) -> Option<&str> {
        if !self.first_active() { return None; }
        let text = self.syls.get(at)?.strip_prefix(PUNCT_PREFIX)?;
        (text.len() > 1 && text.bytes().all(|b| b.is_ascii_graphic())).then_some(text)
    }

    /// A strictly advancing standard-layout syllable; uppercase letters and replacement keys are ASCII evidence.
    fn first_columns(keys: &str) -> Option<[Option<char>; 3]> {
        if keys.is_empty() || keys.len() > 3 { return None; }
        let mut cols = [None; 3];
        let mut next = 0;
        for key in keys.chars() {
            let (col, sym) = Layout::Standard.symbol_of(key)?;
            if col < next { return None; }
            cols[col] = Some(sym);
            next = col + 1;
        }
        Some(cols)
    }

    /// Rebuild the phonetic projection from raw input, including after a character was deleted.
    fn first_sync(&mut self) {
        self.clear_pend();
        for len in (1..=self.run.len().min(3)).rev() {
            let keys = &self.run[self.run.len() - len..];
            if let Some(cols) = Self::first_columns(keys) {
                let keys = keys.to_string();
                for key in keys.chars() {
                    if let Some((col, _)) = Layout::Standard.symbol_of(key) { self.shadow_push(key, col); }
                }
                self.pend = cols;
                break;
            }
        }
        self.run_ascii = !self.run.is_empty(); // keep exact case and spelling on every commit/reset path
        self.run_rev = false;
        self.revert_point = None;
        self.pred_dirty = true;
    }

    fn first_adopt_pending(&mut self) -> Result<(), EngineError> {
        if !self.run.is_empty() { return Ok(()); }
        let keys = if self.typed.len() < ENGLISH_RECORD_MAX { self.typed.clone() } else { self.shadow_text() };
        self.clear_pend();
        self.run = keys;
        self.first_sync();
        if !self.run.is_empty() && self.cursor < self.syls.len() { self.refresh()?; }
        Ok(())
    }

    fn first_known(&self, keys: &str, tone: usize, fuzzy: bool) -> bool {
        let Some(cols) = Self::first_columns(keys) else { return false };
        let syl: String = cols.iter().flatten().copied().chain(TONE_MARKS[tone].chars()).collect();
        !self.lex.entries(std::slice::from_ref(&syl)).is_empty()
            || (fuzzy && (self.tone3_accepts(&syl).is_some() || self.adjacent_accepts(&syl) || self.one_sym_accepts(&syl, tone)))
    }

    fn first_accept(&mut self, keys: &str, tone: usize, head: &str) -> Result<Output, EngineError> {
        self.run.clear();
        self.run_ascii = false;
        self.clear_pend();
        let mut commit = if head.is_empty() { String::new() }
            else { self.put_english(format!("{PUNCT_PREFIX}{head}"), head.to_string(), None)? };
        self.pend = Self::first_columns(keys).expect("checked syllable");
        for key in keys.chars() {
            if let Some((col, _)) = Layout::Standard.symbol_of(key) { self.shadow_push(key, col); }
        }
        self.pred_dirty = true;
        let out = self.finish_syllable(tone, Vec::new(), false)?;
        commit.push_str(&out.commit);
        self.split = !head.is_empty();
        Ok(self.view(true, commit))
    }

    fn first_close(&mut self, tone: usize) -> Result<Option<Output>, EngineError> {
        let raw = self.run.clone();
        if self.first_known(&raw, tone, true) {
            return self.first_accept(&raw, tone, "").map(Some);
        }
        let full = if tone == 0 { raw.clone() } else { format!("{raw}{}", TONE_KEYS_STANDARD[tone - 1]) };
        // Reuse the shipped English evidence. Never split a known word merely because its last key is a syllable.
        if self.auto_table.as_ref().is_some_and(|t| t.has(&full.to_ascii_lowercase())) {
            return Ok(None);
        }
        let min_len = if tone == 0 { 2 } else { 1 };
        for len in (min_len..=raw.len().min(3)).rev() {
            let (head, tail) = raw.split_at(raw.len() - len);
            if head.is_empty() { continue; }
            if head.bytes().any(|b| b.is_ascii_alphabetic()) && head.len() < 2 { continue; }
            // Preserve numeric strings, email addresses, URLs and paths; explicit Shift+Space always commits literally.
            if head.contains(['@', '.', '/', '\\', ':']) || tail.bytes().all(|b| b.is_ascii_digit()) { continue; }
            if self.first_known(tail, tone, false) {
                return self.first_accept(tail, tone, head).map(Some);
            }
        }
        Ok(None)
    }

    fn first_visible(k: Key) -> Option<char> {
        if k.kind != KeyKind::Char || !(k.modifiers == 0 || k.modifiers == MOD_SHIFT) || !k.ch.is_ascii_graphic() { return None; }
        if k.modifiers == 0 { return Some(k.ch); }
        if k.ch.is_ascii_alphabetic() { return Some(k.ch.to_ascii_uppercase()); }
        let base = "1234567890-=[]\\;',./`";
        let shifted = "!@#$%^&*()_+{}|:\"<>?~";
        base.find(k.ch).and_then(|i| shifted.as_bytes().get(i).copied()).map(char::from)
    }

    pub(super) fn first_key(&mut self, k: Key) -> Result<Option<Output>, EngineError> {
        if self.drun.is_some() || self.pend_from_digits { return Ok(None); } // retain numeric/phonetic arbitration, independently of raw-key display
        if self.run.is_empty() && self.pend.iter().any(Option::is_some) {
            self.first_adopt_pending()?;
        }
        if !self.run.is_empty() {
            self.run_ascii = true;
            self.run_rev = false;
            self.revert_point = None;
            match k.kind {
                KeyKind::Space => {
                    if k.modifiers == 0 && (self.space_behavior == 0 || Self::first_columns(&self.run).is_some()) {
                        if let Some(out) = self.first_close(0)? { return Ok(Some(out)); }
                    }
                    return self.space_after_run().map(Some);
                }
                KeyKind::Backspace if k.modifiers == 0 => {
                    self.run.pop();
                    self.first_sync();
                    self.run_closed()?;
                    return self.handled().map(Some);
                }
                KeyKind::Esc if k.modifiers == 0 => {
                    self.run.clear();
                    self.first_sync();
                    self.run_closed()?;
                    return self.handled().map(Some);
                }
                _ => {}
            }
            if k.kind == KeyKind::Char && k.modifiers == 0 {
                if let Some(tone) = Layout::Standard.tone_of(k.ch) {
                    if let Some(out) = self.first_close(tone)? { return Ok(Some(out)); }
                }
            }
            // Enter sends what is shown, the raw run included, as `space_after_run` does: no token and no second decode, so a rerank
            // already applied to the units around the run is what goes out (the run is ASCII here, so its token would show the same text).
            if k.kind == KeyKind::Enter && k.modifiers & !MOD_SHIFT == 0 {
                return self.commit_enter(k.modifiers).map(Some);
            }
            if Self::first_visible(k).is_none() {
                return self.end_run_then(k).map(Some);
            }
        }
        let Some(ch) = Self::first_visible(k) else { return Ok(None) };
        if self.run.is_empty() {
            if k.modifiers == 0 && self.digits_active() && crate::digits::is_alphabet(ch) { return Ok(None); }
            if !ch.is_ascii_alphabetic() && (k.modifiers != 0 || !self.is_zhuyin_or_tone(ch)) { return Ok(None); }
        }
        let opened = self.run.is_empty();
        self.run_ascii = true;
        let commit = self.run_push(ch)?;
        self.first_sync();
        if opened && self.cursor < self.syls.len() { self.refresh()?; }
        Ok(Some(self.view(true, commit)))
    }

    /// Basic Ctrl shortcuts and the two literal dunhao keys, verified against vChewing's source table.
    pub(super) fn first_punctuation_key(&self, k: Key) -> Option<char> {
        if k.kind != KeyKind::Char { return None; }
        if k.modifiers == MOD_CONTROL {
            return match k.ch { ',' => Some('，'), '.' => Some('。'), ';' => Some('；'), '\'' => Some('、'), '/' => Some('？'), _ => None };
        }
        if k.modifiers == 0 && self.run.is_empty() && !self.is_zhuyin_or_tone(k.ch) && matches!(k.ch, '\'' | '\\') {
            return Some('、');
        }
        None
    }

    pub(super) fn insert_first_punctuation(&mut self, p: char) -> Result<Output, EngineError> {
        // Runs before the entered row sees the key: like rule 1m's Ctrl+<symbol>, the mark takes the row (and its selection) with it,
        // so a later Enter commits instead of choosing a row item computed for the text before the mark.
        self.up_run = None;
        self.clear_pred();
        let (mut commit, _) = self.digit_flush()?;
        if !self.run.is_empty() {
            self.run_ascii = true;
            commit.push_str(&self.end_run()?);
        }
        let out = self.insert_punct(p)?;
        commit.push_str(&out.commit);
        Ok(self.view(true, commit))
    }
}
