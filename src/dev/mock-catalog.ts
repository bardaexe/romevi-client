// The mod catalog for the mock launcher (src-tauri/src/mod_catalog.rs, `mod_catalog`).
// ?catalog=empty (the default: no mods from either catalog) · sample (a few entries, two from the feed)
// · offline (no answer, nothing cached) · newer (the index needs a newer launcher).
// Vice Mods VI (src-tauri/src/vice_mods.rs and vicemods_bridge.rs, `vice_mods`): ?vicemods=missing
// (the default) · signedout · notlinked · ready (installed is the same) · unknown (an older app,
// no status file) · downloading · failed. With ready, Belobug (a larp build here) plays with the
// "Driving" preset. `sample` lists two Vice Mods mods between ViL-mods' and the feed's.

import type { CatalogMod, CatalogRuntime, CatalogView, ViceModsBuild, ViceModsStep, ViceModsView } from "@/lib/types"

const RUNTIMES: CatalogRuntime[] = [
  { id: "victory-nvidia", name: "VIctory-NVIDIA", repos: ["trustno1-coder/VIctory-NVIDIA", "tiadiff/VIctory-NVIDIA-LowStutter"] },
  { id: "victory-hydra", name: "VIctory-Hydra", repos: ["ToLIManl/VIctory-Hydra"] },
  { id: "victory-unified", name: "VIctoryUnified", repos: ["Keel62155/VIctoryUnified"] },
  { id: "neptune", name: "Project Neptune", repos: ["PossiblyPix/ProjectNeptune", "ECHOZwei/TRIDENT"] },
  { id: "leonida", name: "Leonida family", repos: ["ProjectLeonida/mandy", "luizwidmer/palmetto"] },
  { id: "viper", name: "VIper", repos: ["viper-community/viper"] },
  // Vice Mods VI's loaders (vice_mods.rs LOADERS), with the mock's builds of each.
  { id: "vicemods-larp", name: "larp", repos: ["larpcity/larp", "Belobug/VIctory-Belobug-AMD"] },
  { id: "vicemods-darner", name: "Darner", repos: [] },
  { id: "vicemods-revictory", name: "ReVIctory", repos: [] },
]

const base: Pick<CatalogMod, "license" | "tags" | "language" | "requires" | "delivery" | "icon" | "translations" | "installed" | "catalog" | "grade" | "thumbnail" | "vicemods"> = { license: "MIT", tags: [], language: null, requires: [], delivery: "files", icon: null, translations: {}, installed: false, catalog: "vil", grade: null, thumbnail: null, vicemods: null }

/** Mods from Vice Mods VI's catalog: installed through that app. */
const VICE: CatalogMod[] = [
  {
    ...base,
    catalog: "vicemods",
    vicemods: "vicemods/speedometer",
    license: null,
    id: "vicemods:vicemods/speedometer",
    name: "Speedometer",
    version: "0.1.0",
    summary: "A round dial with your speed, gear, revs, NOS and fuel while you drive. Needs no other mod.",
    authors: [{ name: "Mikhail" }],
    source: "https://vicemods6.com/mods/maksim-mods/speedometer",
    tags: ["hud", "speedometer", "vehicles"],
    kind: "utility",
    runtimes: ["vicemods-larp", "vicemods-darner", "vicemods-revictory"],
    size: 262_219,
  },
  {
    ...base,
    catalog: "vicemods",
    vicemods: "vicemods/weapons-trainer",
    license: null,
    id: "vicemods:vicemods/weapons-trainer",
    name: "Weapons Trainer",
    version: "0.3.0",
    summary: "Give yourself any weapon and ammo from the Mod Menu.",
    authors: [{ name: "Mikhail" }],
    source: "https://vicemods6.com/mods/maksim-mods/weapons-trainer",
    tags: ["mod-menu", "trainer", "weapons"],
    kind: "weapon",
    runtimes: ["vicemods-larp", "vicemods-darner", "vicemods-revictory"],
    requires: ["vicemods:vicemods/mod-menu"],
    size: 1_204_224,
  },
]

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
    mods: which === "sample" ? [...SAMPLE, ...VICE, ...FEED] : [],
  }
  if (fetching) return { ...view, status: "loading", generated: null, runtimes: [], mods: [] }
  if (which === "offline") return { ...view, status: "offline", failed: true, generated: null, runtimes: [], mods: [] }
  if (which === "newer") return { ...view, status: "newer", failed: true, generated: null, runtimes: [], mods: [] }
  return view
}

let downloadStarted = 0

/** ?vicemods= as the status file would say it. */
function mockStep(param: string | null): ViceModsStep {
  switch (param) {
    case "signedout":
      return "signed_out"
    case "notlinked":
      return "not_linked"
    case "ready":
    case "installed":
      return "ready"
    case "unknown":
      return "unknown"
    default:
      return "missing"
  }
}

/** The presets (Vice Mods VI profiles) of the mock's larp build. */
const PRESETS = [
  { id: "p1", name: "Driving", count: 2 },
  { id: "p2", name: "Story", count: 1 },
]
const PRESET_MODS: Record<string, ViceModsBuild["mods"]> = {
  p1: [
    { ref: "vicemods/speedometer", version: "0.1.0", on: true, works: true },
    { ref: "vicemods/weapons-trainer", version: "0.3.0", on: true, works: true },
    { ref: "darner-mods/radio-plus", version: "0.3.0", on: false, works: false },
  ],
  p2: [{ ref: "vicemods/speedometer", version: "0.1.0", on: true, works: true }],
}
/** Each build's preset, as the player chose it here (`vice_mods_preset`). */
const chosen = new Map<string, string | null>([["Belobug/VIctory-Belobug-AMD", "p1"]])

export function mockChoosePreset(repo: string, preset: string | null) {
  chosen.set(repo, preset)
}

/** A build as vicemods_bridge.rs `build_view` gives it: Belobug runs on larp, the others on VIctory. */
export function mockViceModsBuild(repo: string, name: string, param: string | null, platform: string): ViceModsBuild | null {
  if (platform !== "windows") return null
  const loader = repo === "Belobug/VIctory-Belobug-AMD"
  const step = mockStep(param)
  const linked = loader && (step === "ready" || step === "signed_out")
  const known = linked
  const preset = known ? (chosen.get(repo) ?? null) : null
  const found = PRESETS.find((p) => p.id === preset)
  return {
    repo,
    name,
    id: repo.replace("/", "_").toLowerCase(),
    runtime: loader ? "larp" : "VIctory",
    loader,
    step: loader && step === "ready" ? "ready" : step === "ready" ? "not_linked" : step,
    presets_known: known,
    own_saves: null,
    supports: step === "unknown" || step === "missing" ? [] : ["games/detect", "play", "play?profile", "profile", "profile/new", "profile/import", "profile/mod", "install?profile"],
    install: linked ? "01MOCKINSTALL" : null,
    preset: found ? found.id : null,
    preset_name: found?.name ?? null,
    count: found?.count ?? 0,
    presets: known ? PRESETS : [],
    mods: found ? PRESET_MODS[found.id] : [],
    library: linked ? ["vicemods/speedometer", "vicemods/weapons-trainer"] : [],
  }
}

/** Vice Mods VI's view: `param` is ?vicemods= (see the top of this file); `builds` the installed ones. */
export function mockViceMods(param: string | null, platform: string, install: boolean, builds: { repo: string; name: string }[] = []): ViceModsView {
  const which = install ? "downloading" : (param ?? "missing")
  if (install && !downloadStarted) downloadStarted = Date.now()
  const step = mockStep(param)
  const installed = step !== "missing"
  const view: ViceModsView = {
    available: platform === "windows",
    installed,
    version: installed ? "0.2.14" : null,
    offer: { version: "0.2.14", size: 14_059_896 },
    install: { state: "idle" },
    download_page: "https://vicemods6.com/download",
    state: step === "not_linked" ? "ready" : step,
    builds: builds.map((b) => mockViceModsBuild(b.repo, b.name, param, platform)).filter((b): b is ViceModsBuild => !!b),
  }
  if (!view.available) return { ...view, installed: false, version: null, offer: null, state: "missing", builds: [] }
  if (which === "failed") return { ...view, install: { state: "failed", error: "The downloaded Vice Mods VI setup does not match its published SHA-256 checksum, so it was not started." } }
  if (which === "downloading" || downloadStarted) {
    const got = Math.min(14_059_896, ((Date.now() - (downloadStarted || Date.now() - 3000)) / 6000) * 14_059_896)
    return { ...view, install: got >= 14_059_896 ? { state: "started" } : { state: "downloading", got, total: 14_059_896 } }
  }
  return view
}
