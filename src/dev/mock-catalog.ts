// The mod catalog for the mock launcher (src-tauri/src/mod_catalog.rs, `mod_catalog`).
// ?catalog=empty (the default: no mods from either catalog) · sample (a few entries, two from the feed)
// · offline (no answer, nothing cached) · newer (the index needs a newer launcher).

import type { CatalogMod, CatalogRuntime, CatalogView } from "@/lib/types"

const RUNTIMES: CatalogRuntime[] = [
  { id: "victory-nvidia", name: "VIctory-NVIDIA", repos: ["trustno1-coder/VIctory-NVIDIA", "tiadiff/VIctory-NVIDIA-LowStutter"] },
  { id: "victory-hydra", name: "VIctory-Hydra", repos: ["ToLIManl/VIctory-Hydra"] },
  { id: "victory-unified", name: "VIctoryUnified", repos: ["Keel62155/VIctoryUnified"] },
  { id: "neptune", name: "Project Neptune", repos: ["PossiblyPix/ProjectNeptune", "ECHOZwei/TRIDENT"] },
  { id: "leonida", name: "Leonida family", repos: ["ProjectLeonida/mandy", "luizwidmer/palmetto"] },
  { id: "viper", name: "VIper", repos: ["viper-community/viper"] },
]

const base: Pick<CatalogMod, "license" | "tags" | "language" | "requires" | "delivery" | "icon" | "translations" | "installed" | "catalog" | "grade" | "thumbnail"> = { license: "MIT", tags: [], language: null, requires: [], delivery: "files", icon: null, translations: {}, installed: false, catalog: "vil", grade: null, thumbnail: null }

/** Mods from the community mod catalog's feed: no runtimes, a grade. */
const FEED: CatalogMod[] = [
  {
    ...base,
    catalog: "feed",
    grade: "A",
    // A local picture, so the design shots don't depend on the network.
    thumbnail: "/gta6/art/thumbs/beach.webp",
    id: "mod-nullbrik-rageforge",
    name: "RageForge",
    version: "v0.4.1",
    summary: "Explore and analyse the game's archives.",
    authors: [{ name: "nullbrik", github: "nullbrik" }],
    license: "LGPL-3.0",
    source: "https://github.com/nullbrik/RageForge",
    tags: ["tools"],
    kind: "tool",
    runtimes: [],
    size: 8_123_456,
  },
  {
    ...base,
    catalog: "feed",
    grade: "C",
    id: "mod-sample-free-roam-menu",
    name: "Free Roam Menu",
    version: "",
    summary: "A trainer menu for the PC ports, built from its source.",
    authors: [{ name: "sample", github: "sample" }],
    license: null,
    source: "https://github.com/sample/free-roam-menu",
    tags: ["scripts"],
    kind: "menu",
    runtimes: [],
    delivery: "source",
    size: 0,
  },
]

const SAMPLE: CatalogMod[] = [
  {
    ...base,
    id: "modpapi.scripthook-vi",
    name: "ScriptHook VI",
    version: "0.4.1",
    summary: "The script host most code mods are built on: loads .asi plugins and gives them the game's natives.",
    authors: [{ name: "modpapi", github: "modpapi" }],
    source: "https://github.com/modpapi/scripthook-vi",
    tags: ["framework", "library"],
    kind: "host-dll",
    language: "cpp",
    runtimes: ["victory-hydra", "victory-unified"],
    size: 1_842_176,
  },
  {
    ...base,
    id: "sample.fps-overlay",
    name: "FPS Overlay",
    version: "1.2.0",
    summary: "A small frame-time graph in the corner, with the 1% low, drawn over the game.",
    authors: [{ name: "Sample Author", github: "sample" }],
    source: "https://github.com/sample/fps-overlay",
    tags: ["performance", "ui"],
    kind: "victory-dll",
    language: "rust",
    runtimes: ["victory-nvidia"],
    size: 412_160,
    installed: true,
    translations: { fr: { summary: "Un petit graphe des temps d'image dans un coin, avec le 1 % bas, par-dessus le jeu." } },
  },
  {
    ...base,
    id: "sample.free-camera",
    name: "Free Camera",
    version: "0.9.3",
    summary: "Detach the camera and fly it anywhere, with a slow-motion toggle for screenshots.",
    authors: [{ name: "Another Author" }],
    license: "NOASSERTION",
    source: "https://github.com/another/free-camera",
    tags: ["camera", "tool"],
    kind: "shvi-plugin",
    language: "c",
    runtimes: ["victory-hydra", "victory-unified"],
    requires: ["modpapi.scripthook-vi"],
    size: 96_256,
  },
  {
    ...base,
    id: "sample.sharper-roads",
    name: "Sharper Roads",
    version: "2.0.0",
    summary: "Road and pavement textures at twice the resolution, built from the player's own copy.",
    authors: [{ name: "Texture Person" }],
    license: "GPL-3.0-only",
    source: "https://github.com/texture/sharper-roads",
    tags: ["graphics", "world"],
    kind: "stream-replace",
    language: "data",
    runtimes: ["neptune"],
    delivery: "source",
    size: 0,
  },
]

let firstAsk = 0

export function mockCatalog(param: string | null, refresh: boolean): CatalogView {
  const now = Date.now()
  if (!firstAsk || refresh) firstAsk = now
  // The first answer of a fresh launcher, while the index downloads.
  const fetching = now - firstAsk < 900
  const which = param ?? "empty"
  const view: CatalogView = {
    status: "ready",
    fetching,
    failed: false,
    generated: "2026-11-30T04:35:33.745Z",
    repo: "https://github.com/dazacode/ViL-mods",
    contribute: "https://github.com/dazacode/ViL-mods/blob/main/CONTRIBUTING.md",
    runtimes: RUNTIMES,
    mods: which === "sample" ? [...SAMPLE, ...FEED] : [],
  }
  if (fetching) return { ...view, status: "loading", generated: null, runtimes: [], mods: [] }
  if (which === "offline") return { ...view, status: "offline", failed: true, generated: null, runtimes: [], mods: [] }
  if (which === "newer") return { ...view, status: "newer", failed: true, generated: null, runtimes: [], mods: [] }
  return view
}
