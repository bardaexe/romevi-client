// The Mods page's VISE section (src-tauri/src/vise.rs, `vise` and its actions) in the browser mock.
// ?vise=missing (the default: not installed) · installed (VISE on, two mods) · update (a newer VISE
// went in by itself, and one mod has an update) · managed (the build is set up in Vice Mods VI). Off Windows the section says VISE comes later.

import type { Action, ViseMod, ViseView } from "@/lib/types"

type Build = { repo: string; name: string }

interface MockVise {
  installed: boolean
  on: boolean
  version: string
  updatedFrom: string | null
  mods: ViseMod[]
  notice: string | null
  choose: ViseView["choose"]
}

const byBuild = new Map<string, MockVise>()

function start(param: string | null): MockVise {
  const which = param ?? "missing"
  const installed = which === "installed" || which === "update"
  return {
    installed,
    on: true,
    version: which === "update" ? "0.3.2" : "0.3.1",
    updatedFrom: which === "update" ? "0.3.1" : null,
    notice: null,
    choose: null,
    mods: installed
      ? [
          { id: "letilav0-vise-photo-mode", name: "Photo Mode Director", source: "letilav0/vise-photo-mode", page: "https://github.com/letilav0/vise-photo-mode", version: "1.0.0", on: true, update: which === "update" ? "1.1.0" : null },
          { id: "someone-better-sky", name: "Better Sky", source: "someone/better-sky", page: "https://github.com/someone/better-sky", version: "a1b2c3d", on: false, update: null },
        ]
      : [],
  }
}

function of(repo: string, param: string | null): MockVise {
  let v = byBuild.get(repo)
  if (!v) {
    v = start(param)
    byBuild.set(repo, v)
  }
  return v
}

let shown: string | null = null

/** The section's view, or the answer to one of its actions. */
export function mockVise(a: Action, param: string | null, platform: string, builds: Build[]): ViseView | null {
  if (a.type === "vise") {
    const empty: ViseView = {
      available: platform === "windows",
      builds: [],
      build: null,
      installed: false,
      on: false,
      version: null,
      missing: false,
      blocker: null,
      updated_from: null,
      mnk_off: false,
      blocked: null,
      managed: false,
      latest: "0.3.2",
      busy: null,
      error: null,
      notice: null,
      choose: null,
      checking: false,
      mods: [],
    }
    if (platform !== "windows") return { ...empty, latest: null }
    const build = builds.find((b) => b.repo === a.repo) ?? builds.find((b) => b.repo === shown) ?? builds[0]
    if (!build) return { ...empty, builds }
    shown = build.repo
    const v = of(build.repo, param)
    return {
      ...empty,
      builds,
      build: build.repo,
      installed: v.installed,
      on: v.installed && v.on,
      version: v.installed ? v.version : null,
      updated_from: v.updatedFrom,
      mnk_off: false,
      latest: v.installed ? null : "0.3.2",
      notice: v.notice,
      choose: v.choose,
      mods: v.installed ? v.mods : [],
      // ?vise=managed: the build is set up in Vice Mods VI, which manages its script mods.
      managed: param === "managed",
    }
  }
  if (!("repo" in a) || typeof a.repo !== "string") return null
  const v = of(a.repo, param)
  v.notice = null
  switch (a.type) {
    case "vise_install":
      Object.assign(v, { installed: true, on: true, version: "0.3.2", updatedFrom: null })
      break
    case "vise_set_on":
      v.on = a.on
      break
    case "vise_remove":
      Object.assign(v, { installed: false, mods: [] })
      break
    case "vise_mod_add": {
      const source = a.source.replace(/^https?:\/\/(www\.)?github\.com\//, "").replace(/\.git$|\/$/g, "")
      if (!/^[\w-]+\/[\w.-]+$/.test(source)) throw new Error("Enter a GitHub repository: owner/name, or its github.com address.")
      // A repository whose release has two fitting files asks which one, once.
      if (source.endsWith("-multi") && !a.asset) {
        v.choose = { build: a.repo, source, version: "2.0.0", names: [`${source.split("/")[1]}-2.0.0-larp.zip`, `${source.split("/")[1]}-2.0.0-darner.zip`] }
        break
      }
      v.choose = null
      const name = source.split("/")[1]
      v.mods.push({ id: source.toLowerCase().replace("/", "-"), name, source, page: `https://github.com/${source}`, version: "2.0.0", on: true, update: null })
      v.notice = `Added ${name}. Not installed: README.md, LICENSE. Only plugins, scripts and loose files go in, and a file already there is kept.`
      break
    }
    case "vise_mod_set_on": {
      const m = v.mods.find((m) => m.id === a.id)
      if (m) m.on = a.on
      break
    }
    case "vise_mod_remove":
      v.mods = v.mods.filter((m) => m.id !== a.id)
      break
    case "vise_mod_update": {
      const m = v.mods.find((m) => m.id === a.id)
      if (m?.update) {
        v.notice = `Updated ${m.name} to ${m.update}.`
        Object.assign(m, { version: m.update, update: null })
      }
      break
    }
    case "vise_dismiss":
      v.choose = null
      break
    default:
      return null
  }
  return null
}
