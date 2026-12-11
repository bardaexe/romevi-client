/**
 * The one page column every page below the nav uses (Settings, Servers, Mods, a build's details),
 * so a page never looks narrower than the one before it: centred, up to 1200 px, 48 px sides.
 * The portal uses the same column (leonidamp-portal web/src/layouts/app-shell.tsx).
 */
export const PAGE_COLUMN = "mx-auto w-full max-w-[1200px] px-12"

/** Long explanations inside the column keep a readable line length. */
export const READABLE = "max-w-[680px]"
