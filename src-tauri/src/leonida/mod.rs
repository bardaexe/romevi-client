//! State of Leonida: what makes this launcher Leonida's own rather than a community library.
//!
//! - [`feed`]: the signed feeds for the four build channels and for the launcher itself.

// Nothing calls into these yet: the channel library (launcher.rs) is wired to them next.
#[allow(dead_code)]
pub(crate) mod feed;
