pub mod ai;
pub mod audit;
pub mod briefing;
pub mod build;
pub mod bundle;
pub mod composition;
pub(crate) mod diagnostics;
pub mod dna;
pub mod docling;
pub mod ebook;
pub mod font;
pub mod graph;
pub mod inspect;
pub mod lyrics;
pub mod plugin;
pub mod presentation;
pub mod publication;
pub mod screenplay;
pub mod screenplay_pdf;
pub mod screenplay_recovery;
pub mod sonic;
pub mod spec;
pub mod speech;
pub mod subtitles;
pub mod summary;
pub mod system;
pub mod tools;
pub mod video;
pub mod watch;

/// Generated bundle members and the final receipt bytes, with unchanged layout.
type BundleMember = (String, Vec<u8>);
pub(super) type BundlePayload = (Vec<BundleMember>, Vec<u8>);

pub mod svg;
