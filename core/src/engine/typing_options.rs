//! Opt-in typing options independent of the English mixing strategy: vChewing-style basic punctuation shortcuts
//! (docs/spec/keys-and-composition.md §11.1) and candidates to the right of the cursor (§11.2).
use super::*;

impl Engine {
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

    /// Basic Ctrl shortcuts and the two literal dunhao keys, after vChewing's basic table (docs/spec/keys-and-composition.md §11.1).
    pub(super) fn vchewing_punctuation_key(&self, k: Key) -> Option<char> {
        if k.kind != KeyKind::Char { return None; }
        if k.modifiers == MOD_CONTROL {
            return match k.ch { ',' => Some('，'), '.' => Some('。'), ';' => Some('；'), '\'' => Some('、'), '/' => Some('？'), _ => None };
        }
        if k.modifiers == 0 && self.run.is_empty() && !self.is_zhuyin_or_tone(k.ch) && matches!(k.ch, '\'' | '\\') {
            return Some('、');
        }
        None
    }

    pub(super) fn insert_vchewing_punctuation(&mut self, p: char) -> Result<Output, EngineError> {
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
