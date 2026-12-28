//! Every demo scene (`BLYGGER_DEMO=<scene>`), named once. `DevFlags`
//! parses the variable into a [`Scene`] at startup (an unknown name stops
//! the app, naming near matches), `MainView::demo_step` dispatches on its
//! [`Area`], and each area's handler matches on the variants. `blygger
//! +scenes` prints [`Scene::all`]; `scripts/verify/burrow-verify.sh scenes`
//! reads that, so the script and the app can't disagree.
//!
//! A new scene: a row below, then an arm in its area's handler.

use std::fmt;

use crate::app::onboarding::steps;

/// Which handler plays a scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Area {
    Main,
    Upkeep,
    Ai,
    Reading,
    Profiles,
    Onboarding,
    Composer,
    Toolbar,
    Browser,
    Notes,
    Side,
    Extensions,
    AccessAi,
    Site,
    Contacts,
}

macro_rules! scenes {
    ($( $(#[$doc:meta])* $area:ident { $( $variant:ident = $name:literal, )* } )*) => {
        /// A demo scene: the fixed ones below, and the tutorial's families.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub(crate) enum Scene {
            $( $( $variant, )* )*
            /// `tut-<step id>`: the tutorial at that step; `tut-<step id>+`:
            /// after its key.
            TutStep { id: &'static str, after_key: bool },
            /// `tut-tour-<id>`: a tour from its start; `tut-tour-<id>-end`:
            /// at its end card.
            TutTour { id: &'static str, end: bool },
        }

        /// The fixed scenes: name and area.
        const FIXED: &[(Scene, &str, Area)] = &[
            $( $( (Scene::$variant, $name, Area::$area), )* )*
        ];
    };
}

scenes! {
    /// demo.rs's own steps
    Main {
        Search = "search",
        Create = "create",
        NewPost = "new-post",
        NewPostTyped = "new-post-typed",
        Publish = "publish",
        Published = "published",
        Long = "long",
        Studio = "studio",
        StudioEdit = "studio-edit",
        Preview = "preview",
        Conflict = "conflict",
        Offline = "offline",
        Settings = "settings",
        SettingsFull = "settings-full",
        SettingsPreview = "settings-preview",
        Toast = "toast",
        Empty = "empty",
        Connect = "connect",
        SkippedSetup = "skipped-setup",
        Disconnect = "disconnect",
        Switcher = "switcher",
        Switched = "switched",
        SwitcherManage = "switcher-manage",
        Update = "update",
        About = "about",
        Capture = "capture",
        Image = "image",
        Edit = "edit",
        LivePublish = "live-publish",
        LiveOpen = "live-open",
        LiveImage = "live-image",
        LivePreview = "live-preview",
        ConnectCheck = "connect-check",
    }
    /// upkeep/mod.rs
    Upkeep {
        UpkeepStale = "upkeep-stale",
        UpkeepNeedsYou = "upkeep-needs-you",
        UpkeepSignals = "upkeep-signals",
        UpkeepActivity = "upkeep-activity",
        UpkeepDiff = "upkeep-diff",
        UpkeepAlt = "upkeep-alt",
        // --- quote refresh --- Stale Refs with a judgment outcome and the
        // runs open; Settings scrolled to HOUSEKEEPING.
        UpkeepStaleRefs = "upkeep-stale-refs",
        UpkeepHousekeeping = "upkeep-housekeeping",
    }
    /// ai/view.rs
    Ai {
        AiFill = "ai-fill",
        AiPalette = "ai-palette",
        AiShorten = "ai-shorten",
        AiSettings = "ai-settings",
        // --- studio 0.71 --- ⌃⌘G on the blyg: the checkpoint, what it read.
        AiCheckpoint = "ai-checkpoint",
        AiCheckpointDetails = "ai-checkpoint-details",
        AiTkRead = "ai-tk-read",
        AiTkReadPreview = "ai-tk-read-preview",
    }
    /// reading/demo.rs (rd-browse*, rd-stream-nested: reading/browse.rs)
    Reading {
        RdStream = "rd-stream",
        RdStreamQuote = "rd-stream-quote",
        RdStreamLink = "rd-stream-link",
        RdStreamCatchup = "rd-stream-catchup",
        RdStreamCatchupWhole = "rd-stream-catchup-whole",
        RdStreamPane = "rd-stream-pane",
        RdStreamSearch = "rd-stream-search",
        RdStreamMarkAll = "rd-stream-mark-all",
        RdMarkAllReader = "rd-mark-all-reader",
        RdStreamCompose = "rd-stream-compose",
        RdStreamComposeHold = "rd-stream-compose-hold",
        RdComposeReader = "rd-compose-reader",
        RdStreamOriginal = "rd-stream-original",
        RdStreamFetch = "rd-stream-fetch",
        RdStreamResponses = "rd-stream-responses",
        RdStreamLineage = "rd-stream-lineage",
        RdStreamLineageRing = "rd-stream-lineage-ring",
        RdInResponse = "rd-in-response", // --- in response to ---
        RdThreePane = "rd-three-pane",
        // --- studio 0.71 --- a card's date opens the post; what a post's
        // generated text read, at the end of the post in the Reader.
        RdStreamDate = "rd-stream-date",
        RdGenRead = "rd-gen-read",
        // --- video clips --- a post with a clip open in the Reader, a player.
        RdClip = "rd-clip",
        RdHoppers = "rd-hoppers",
        RdHopperPicker = "rd-hopper-picker",
        RdPicks = "rd-picks",
        RdPostMenu = "rd-post-menu",
        RdMoreMenu = "rd-more-menu",
        RdSubMenu = "rd-sub-menu",
        RdSubRename = "rd-sub-rename",
        RdStub = "rd-stub",
        RdStubSelect = "rd-stub-select",
        RdStubPassage = "rd-stub-passage",
        RdFolderMenu = "rd-folder-menu",
        RdMentionsFeed = "rd-mentions-feed",
        RdSmartToday = "rd-smart-today",
        RdSourcesHidden = "rd-sources-hidden",
        RdSubsFolder = "rd-subs-folder",
        RdNewFolder = "rd-new-folder",
        RdReading = "rd-reading",
        RdAuthorSite = "rd-author-site",
        RdStreamAuthorSite = "rd-stream-author-site",
        RdChangelog = "rd-changelog",
        RdSummary = "rd-summary",
        RdSearch = "rd-search",
        RdNomatch = "rd-nomatch",
        RdNotes = "rd-notes",
        RdPill = "rd-pill",
        RdVersions = "rd-versions",
        RdPin = "rd-pin",
        RdMentions = "rd-mentions",
        RdSubs = "rd-subs",
        RdDiscover = "rd-discover",
        RdSubscribe = "rd-subscribe",
        RdEmpty = "rd-empty",
        RdStreamEmpty = "rd-stream-empty",
        RdAllRead = "rd-all-read",
        RdSubsEmpty = "rd-subs-empty",
        RdSite = "rd-site",
        RdOwn = "rd-own",
        RdOwnPost = "rd-own-post",
        RdOwnFork = "rd-own-fork",
        RdBackground = "rd-background",
        RdStreamLead = "rd-stream-lead",
        RdQuote = "rd-quote",
        RdBrowse = "rd-browse",
        RdBrowseHistory = "rd-browse-history",
        RdBrowsePeek = "rd-browse-peek",
        RdStreamNested = "rd-stream-nested",
        RdBurst = "rd-burst",
        // --- maths --- a post with formulas in the reader; a draft's preview
        RdMaths = "rd-maths",
        RdMathsPreview = "rd-maths-preview",
        // Reply to it, then select a passage that takes in a formula.
        RdMathsQuote = "rd-maths-quote",
        // --- title marks --- a title with ~~, ~, == and ^ marks drawn as
        // styles: in the Reader's list, the Stream, and the posts list.
        RdTitleMarks = "rd-title-marks",
        RdStreamTitleMarks = "rd-stream-title-marks",
        RdTitleMarksPosts = "rd-title-marks-posts",
    }
    /// profiles/demo.rs
    Profiles {
        PfAsk = "pf-ask",
        PfBlogroll = "pf-blogroll",
        PfConnections = "pf-connections",
        PfFeed = "pf-feed",
        PfOwn = "pf-own",
        PfPosts = "pf-posts",
        PfReading = "pf-reading",
    }
    /// onboarding/mod.rs (and the tut-<step> / tut-tour-<id> families)
    Onboarding {
        ObWelcome = "ob-welcome",
        ObConnect = "ob-connect",
        ObAi = "ob-ai",
        ObButtons = "ob-buttons",
        ObTour = "ob-tour",
        ObNews = "ob-news",
        ObNewsGo = "ob-news-go",
        TutTours = "tut-tours",
    }
    /// composer/demo.rs
    Composer {
        CmMention = "cm-mention",
        CmLink = "cm-link",
        CmQuote = "cm-quote",
        CmSpell = "cm-spell",
        CmSpellMenu = "cm-spell-menu",
    }
    /// toolbar.rs (tb-delete, tb-withdraw, tb-discard: discard.rs)
    Toolbar {
        TbMain = "tb-main",
        TbLong = "tb-long",
        TbSettings = "tb-settings",
        TbDelete = "tb-delete",
        TbWithdraw = "tb-withdraw",
        TbDiscard = "tb-discard",
        TbCapture = "tb-capture",
        // --- 0.33.0 --- the Aa row and the TK position warning
        TbFormatRow = "tb-format-row",
        TbTkWarning = "tb-tk-warning",
    }
    /// browser/view.rs
    Browser {
        BrBlock = "br-block",
        BrSlide = "br-slide",
        BrFull = "br-full",
        BrTeardown = "br-teardown",
        BrReader = "br-reader",
        BrMacro = "br-macro",
        BrMacroExt = "br-macro-ext",
    }
    /// notes/drawer.rs
    Notes {
        NotesOpen = "notes-open",
        NotesAfterAdd = "notes-after-add",
        NotesOverBrowser = "notes-over-browser",
        NotesPosts = "notes-posts",
        NotesMenu = "notes-menu",
    }
    /// side.rs
    Side {
        SideWriting = "side-writing",
        SidePreview = "side-preview",
    }
    /// extensions/mod.rs (ext-slots*: extensions/reading_slots.rs)
    Extensions {
        ExtConsent = "ext-consent",
        ExtPalette = "ext-palette",
        ExtManage = "ext-manage",
        ExtNotes = "ext-notes",
        ExtSlots = "ext-slots",
        ExtSlotsInspect = "ext-slots-inspect",
    }
    /// access.rs
    AccessAi {
        AaAccess = "aa-access",
        AaConfirm = "aa-confirm",
        AaToken = "aa-token",
        AaAi = "aa-ai",
        AaPublish = "aa-publish",
        AaDictionary = "aa-dictionary", // --- dictionary ---
    }
    /// site/mod.rs
    Site {
        SiteAppearance = "site-appearance",
        SiteCustom = "site-custom",
        SiteHome = "site-home",
        SiteLinks = "site-links",
        SiteProfile = "site-profile",
        SiteNetwork = "site-network",
        SiteUpdates = "site-updates",
        SiteExtensions = "site-extensions",
        SiteNotice = "site-notice",
        // --- 0.39 scenes --- Appearance scrolled to the "Studio theme".
        SiteStudioTheme = "site-studio-theme",
    }
    /// contacts/demo.rs
    Contacts {
        CtBook = "ct-book",
        CtAuthor = "ct-author",
        CtSent = "ct-sent",
        CtSubs = "ct-subs",
    }
    /// app/publish.rs (--- tangle ---)
    Main {
        RdTangle = "rd-tangle",
        RdTanglePreview = "rd-tangle-preview",
    }
    /// reading/demo.rs: studio 0.64 link notices on Responses
    Reading {
        RdLinkedFrom = "rd-linked-from",
        // --- background --- "Parts published with a thread" turned off in
        // Settings: Lin's first part open, back in the main lists.
        RdBackgroundRuleOff = "rd-background-rule-off",
        // The stream at Lin's burst thread, its "+2 parts" still folded.
        RdStreamBurst = "rd-stream-burst",
    }
    /// reading/demo.rs (--- render ---): studio 0.64.1's labelled and nested
    /// provenance, lazy quote lines and comments to self, in the preview
    Reading {
        RdProvenance = "rd-provenance",
    }
    /// reading/demo.rs (--- reader order ---): studio 0.68's tabs: the
    /// Reader on the pace-layered Feed, its controls in the header; Raw
    Reading {
        RdFeed = "rd-feed",
        RdRaw = "rd-raw",
    }
    /// app/demo.rs (--- FX1 ---): Settings with the keyboard on BACKGROUND's
    /// second rule (⇥ ×5, →), scrolled to it
    Main {
        SettingsBackgroundKeys = "settings-background-keys",
    }
    /// reading/demo.rs (--- FX1 ---): Responses with the row cursor on the
    /// link notice (j ×3)
    Reading {
        RdResponsesKeys = "rd-responses-keys",
    }
    /// reading/demo.rs (--- ux 0.28 ---): the user-testing pass's steps:
    /// the Agentic feed's edition (with none yet: `rd-agentic-unwritten`),
    /// Saved, Kit's tides (a copy
    /// elsewhere) opened from the stream
    Reading {
        RdAgentic = "rd-agentic",
        RdSaved = "rd-saved",
        RdStreamCopies = "rd-stream-copies",
        RdStreamCatchupSummary = "rd-stream-catchup-summary",
    }
    /// demo.rs (--- ux 0.28 ---): the toast sync shows for a blyg on a
    /// newer studio; Settings for a sign-in that can't change Background
    /// rules (the fake's `background_placing` is off for the scene)
    Main {
        Newer = "newer",
        // --- private items --- contract 7's two new notices, which until
        // now no scene showed: this sign-in can't see your private posts;
        // the blyg doesn't record generated text's sources. Both are sticky, so a
        // shot catches them. And Saved's sheet, where its sync line is.
        PrivateHidden = "private-hidden",
        NoDisclosure = "no-disclosure",
        SavedSheet = "saved-sheet",
        SettingsBackgroundLocked = "settings-background-locked",
        // --- studio 0.71 --- READ MARKS' "Count an entry as read".
        SettingsCountRead = "settings-count-read",
    }
    /// reading/agentic_writer.rs (--- agentic writer ---): the Agentic feed
    /// with no edition (how one gets made); Burrow's AI writing one (a
    /// stand-in provider that takes its time); the edition it wrote
    Reading {
        RdAgenticUnwritten = "rd-agentic-unwritten",
        RdAgenticWriting = "rd-agentic-writing",
        RdAgenticWritten = "rd-agentic-written",
    }
    /// extensions/mod.rs (--- ux 0.28 ---): cross-post on and allowed, a
    /// published post edited, ⌘⏎: the Publish sheet's "Then cross-post to";
    /// `-palette`: ⌃⌘P on that post instead (its on/off rows)
    Extensions {
        ExtAutoCrosspost = "ext-auto-crosspost",
        ExtAutoCrosspostPalette = "ext-auto-crosspost-palette",
    }
    /// demo.rs (--- 0.39 scenes ---): Blyg › Set Up Your Blyg… at its first
    /// step on a blyg never set up (onboarding/blyg_setup.rs), and on one
    /// whose studio has new settings (the what's-new walk); an HEVC `.mov`
    /// and an H.264 one over the limit handed to the editor, "Can't attach
    /// that" (app/upload_plan.rs); Help › Error Log… holding a sync error
    /// and that refusal (app/error_log.rs)
    Main {
        BlygSetupWalk = "blyg-setup-walk",
        BlygWhatsNewWalk = "blyg-whats-new-walk",
        ClipRefused = "clip-refused",
        ErrorLog = "error-log",
    }
    /// app/scan_text.rs (--- 0.41 scenes ---): Post › Scan Text… on the
    /// sample draft, a sign's image being read (the notice), then read (its
    /// text at the end of the draft, "Scanned … words"); a canned reader
    /// stands in for the helper
    Main {
        ScanTextReading = "scan-text",
        ScanTextDone = "scan-text-done",
    }
}

impl Scene {
    /// The scene `BLYGGER_DEMO` names.
    pub(crate) fn parse(name: &str) -> Result<Self, UnknownScene> {
        if let Some(&(s, _, _)) = FIXED.iter().find(|(_, n, _)| *n == name) {
            return Ok(s);
        }
        if let Some(rest) = name.strip_prefix("tut-tour-") {
            let (id, end) = match rest.strip_suffix("-end") {
                Some(id) => (id, true),
                None => (rest, false),
            };
            if let Some(id) = tour_ids().find(|t| *t == id) {
                return Ok(Scene::TutTour { id, end });
            }
        } else if let Some(rest) = name.strip_prefix("tut-") {
            let (id, after_key) = match rest.strip_suffix('+') {
                Some(id) => (id, true),
                None => (rest, false),
            };
            let acts = !after_key || crate::app::onboarding::tutorial::DEMO_ACTS.contains(&id);
            if let Some(st) = steps::STEPS.iter().find(|st| st.id == id).filter(|_| acts) {
                return Ok(Scene::TutStep {
                    id: st.id,
                    after_key,
                });
            }
        }
        Err(UnknownScene(name.to_string()))
    }

    /// Which handler plays it.
    pub(crate) fn area(self) -> Area {
        match self {
            Scene::TutStep { .. } | Scene::TutTour { .. } => Area::Onboarding,
            s => FIXED
                .iter()
                .find(|(f, _, _)| *f == s)
                .map(|(_, _, a)| *a)
                .expect("every fixed scene is in FIXED"),
        }
    }

    /// Every scene's name, as `BLYGGER_DEMO` takes it.
    pub(crate) fn all() -> Vec<String> {
        let mut all: Vec<String> = FIXED.iter().map(|(_, n, _)| n.to_string()).collect();
        for st in steps::STEPS {
            all.push(format!("tut-{}", st.id));
            // `+` only where the scene can do the step's key.
            if crate::app::onboarding::tutorial::DEMO_ACTS.contains(&st.id) {
                all.push(format!("tut-{}+", st.id));
            }
        }
        for t in tour_ids() {
            all.push(format!("tut-tour-{t}"));
            all.push(format!("tut-tour-{t}-end"));
        }
        all
    }
}

fn tour_ids() -> impl Iterator<Item = &'static str> {
    std::iter::once(steps::QUICK.id).chain(steps::TOURS.iter().map(|t| t.id))
}

impl fmt::Display for Scene {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Scene::TutStep { id, after_key } => {
                write!(f, "tut-{id}{}", if *after_key { "+" } else { "" })
            }
            Scene::TutTour { id, end } => {
                write!(f, "tut-tour-{id}{}", if *end { "-end" } else { "" })
            }
            s => {
                let name = FIXED.iter().find(|(f, _, _)| f == s).map(|(_, n, _)| *n);
                f.write_str(name.expect("every fixed scene is in FIXED"))
            }
        }
    }
}

/// `BLYGGER_DEMO` names no scene.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct UnknownScene(pub String);

impl fmt::Display for UnknownScene {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "BLYGGER_DEMO={}: no such demo scene", self.0)?;
        let near = near_matches(&self.0);
        if !near.is_empty() {
            write!(f, "; did you mean {}?", near.join(", "))?;
        }
        write!(f, " (`blygger +scenes` lists them all)")
    }
}

/// Up to five scene names closest to `name`: a small edit distance, or the
/// same family (the part before the first `-`).
fn near_matches(name: &str) -> Vec<String> {
    let family = |s: &str| s.split('-').next().unwrap_or("").to_string();
    let mut scored: Vec<(usize, String)> = Scene::all()
        .into_iter()
        .map(|s| (edit_distance(name, &s), s))
        .filter(|(d, s)| *d <= 2.max(name.len() / 3) || family(s) == family(name))
        .collect();
    scored.sort();
    scored.into_iter().take(5).map(|(_, s)| s).collect()
}

fn edit_distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let cur = row[j + 1];
            row[j + 1] = (prev + usize::from(ca != *cb)).min(row[j] + 1).min(cur + 1);
            prev = cur;
        }
    }
    row[b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_name_parses_back_to_itself() {
        let all = Scene::all();
        for name in &all {
            let s = Scene::parse(name).unwrap_or_else(|e| panic!("{e}"));
            assert_eq!(&s.to_string(), name);
        }
        let mut unique = all.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), all.len(), "a scene name is listed twice");
    }

    #[test]
    fn families_parse() {
        assert_eq!(Scene::parse("rd-stream"), Ok(Scene::RdStream));
        assert_eq!(
            Scene::parse("tut-catch-up+"),
            Ok(Scene::TutStep {
                id: "catch-up",
                after_key: true
            })
        );
        // A step whose key no scene does has no `+` scene.
        assert!(Scene::parse("tut-search+").is_err());
        assert_eq!(
            Scene::parse("tut-tour-quick-end"),
            Ok(Scene::TutTour {
                id: "quick",
                end: true
            })
        );
        assert_eq!(Scene::RdStream.area(), Area::Reading);
        assert_eq!(
            Scene::parse("tut-tours").map(Scene::area),
            Ok(Area::Onboarding)
        );
    }

    /// The verify skill's feature files name scenes in their tables'
    /// first column (`| \`rd-stream\` | ...`): each is a real one.
    #[test]
    fn the_feature_files_name_real_scenes() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../skills/verify-burrow/features");
        let mut seen = 0;
        for entry in std::fs::read_dir(&dir).expect("features dir") {
            let path = entry.unwrap().path();
            let text = std::fs::read_to_string(&path).unwrap();
            for line in text.lines().filter(|l| l.starts_with("| `")) {
                let cell = line.split('|').nth(1).unwrap_or("");
                for name in cell.split('`').skip(1).step_by(2) {
                    if name.contains('=') {
                        continue; // a variable that tunes the scene
                    }
                    assert!(
                        Scene::parse(name).is_ok(),
                        "{}: `{name}` is no scene",
                        path.display()
                    );
                    seen += 1;
                }
            }
        }
        assert!(
            seen > 10,
            "found only {seen} scene names in {}",
            dir.display()
        );
    }

    #[test]
    fn an_unknown_name_names_near_matches() {
        let e = Scene::parse("rd-strem").unwrap_err().to_string();
        assert!(e.contains("no such demo scene"), "{e}");
        assert!(e.contains("rd-stream"), "{e}");
        assert!(Scene::parse("tut-no-such-step").is_err());
        assert!(Scene::parse("tut-tour-nope").is_err());
    }
}
