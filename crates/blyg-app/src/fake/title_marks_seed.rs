//! --- title marks --- Sample data for the title-marks scenes (studio
//! 0.80 keeps a title's formatting): a thread of Ada's and a draft of
//! yours whose titles strike, lower, highlight and raise a word.

use blyg_core::*;
use chrono::Utc;

use super::FakeBackend;

/// Ada's thread with marks in its title (a Crockford id, 26 characters).
pub const ADA_MARKS: &str = "01k2adamarks00000000000001";

/// The title line both samples start with.
pub const OWN_MARKS: &str = "Low ~~tide~~ water: H~2~O at ==noon==, x^2^";

const ADA_BODY: &str =
    "The harbour emptied by noon and the boats sat on the mud until the evening tide.";

const OWN_BODY: &str = "A reply to Ada about the harbour, still a draft.";

impl FakeBackend {
    /// The title-marks samples: Ada's thread, the newest in Reading, and a
    /// draft of yours at the top of the posts list (the `*-title-marks`
    /// scenes, tests).
    pub fn add_title_marks_sample(&self) {
        let ada_text = format!("{OWN_MARKS}\n\n{ADA_BODY}");
        let own_text = format!("{OWN_MARKS}\n\n{OWN_BODY}");
        let sink = {
            let mut st = self.lock();
            if let Some(template) = st
                .rd
                .reading
                .iter()
                .find(|r| &*r.subscription_id == "sub-ada")
                .cloned()
                && !st.rd.reading.iter().any(|r| r.remote_id == ADA_MARKS)
            {
                let at = Utc::now().to_rfc3339();
                st.rd.reading.push(ReadingItem {
                    remote_id: ADA_MARKS.into(),
                    kind: Kind::Thread,
                    version: 1,
                    created: Some(at.clone()),
                    updated: Some(at.clone()),
                    observed_at: at,
                    content_md: ada_text.clone(),
                    content_html: blyg_render::render_markdown(&ada_text),
                    page: Some(format!("t/{ADA_MARKS}")),
                    read_version: None,
                    ..template
                });
            }
            st.sink.clone()
        };
        if !self.items().iter().any(|i| i.content_md == own_text) {
            self.insert(Kind::Thread, &own_text, Status::Draft);
        }
        Self::emit(&sink, CoreEvent::ReadingChanged);
        Self::emit(&sink, CoreEvent::ItemsChanged);
    }
}
