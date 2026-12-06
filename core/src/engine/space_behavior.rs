//! Optional Space actions; unfinished readings and an open candidate window retain their key handling.
use super::*;

impl Engine {
    /// 0 original rules (default), 1 commit with a space at the end, 2 keep a space in the composition.
    /// Invalid values change nothing. Existing candidates and unfinished text are not settled by a setting change.
    pub fn set_space_behavior(&mut self, behavior: u32) -> Result<Option<Output>, EngineError> {
        if behavior > 2 { return Ok(None); }
        self.setting_changed();
        self.space_behavior = behavior as u8;
        self.handled().map(Some)
    }

    pub(super) fn space_active(&self) -> bool {
        self.key_scheme == 0 && self.space_behavior != 0
    }

    fn space_commits_at_end(&self) -> bool {
        self.space_behavior == 1 && self.key_scheme == 0 && self.cursor == self.syls.len()
    }

    pub(super) fn space_after_run(&mut self) -> Result<Output, EngineError> {
        // Ending a raw run inserts a token and decodes again. A direct commit must keep the current reranked display.
        let commit = if self.space_commits_at_end() { String::new() } else { self.end_run()? };
        self.space_after_text(commit)
    }

    /// Commit exactly what is shown at the end, including an open raw run, without inserting a token or decoding again.
    /// Editable insertion (also in the middle) retains the usual token/decode path and any cap-triggered commits.
    pub(super) fn space_after_text(&mut self, mut commit: String) -> Result<Output, EngineError> {
        if self.space_commits_at_end() {
            commit.push_str(&self.take_commit());
            commit.push(' ');
            return Ok(self.view(true, commit));
        }
        let out = self.insert_token(format!("{PUNCT_PREFIX} "), Some(" ".to_string()), None)?;
        commit.push_str(&out.commit);
        Ok(self.view(true, commit))
    }
}
