//! LeonidaMP: what makes this launcher Leonida's own rather than a community library.
//!
//! - [`channels`]: the library, the four build channels, and who may see Dev.
//! - [`feed`]: the signed feeds for the four build channels and for the launcher itself.
//! - [`servers`]: the public server list, from the portal.

pub(crate) mod channels;
pub(crate) mod servers;
// Installing from a feed (downloads, serials) and the launcher's own feed come next.
#[allow(dead_code)]
pub(crate) mod feed;
