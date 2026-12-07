//! Core building blocks shared by every Snipr crate: geometry, the OCR engine
//! trait, image preprocessing and reading-order text layout.

pub mod engine;
pub mod geom;
pub mod keys;
pub mod layout;
pub mod preprocess;
pub mod timing;

pub use engine::{OcrEngine, TextLine};
pub use geom::Rect;
pub use layout::{join_lines, JoinMode};
pub use preprocess::{preprocess, Preprocessed};
pub use timing::Stopwatch;

/// The application version, shown in the tray menu and `--version`.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
