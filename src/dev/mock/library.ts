// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// The project list in the mock: found builds, links, versions, update notes and activity.

import type { Action, ActivityFeed, DownloadFile, FoundBuild, LinkProbe, ProjectVersions, UpdateNotes } from "@/lib/types"
import { CHANGED, MAIN_SAMPLE, params, platform, SAMPLE, SKIP, state } from "./state"

/** How long the mock takes to look at a link, in milliseconds. */
const PROBE_DELAY_MS = 400

/** Add a build › On this PC: what a Downloads folder could hold (find_builds.rs). */
function mockFoundBuilds(folder: string): FoundBuild[] {
  const sep = folder.includes("/") ? "/" : "\\"
  const at = (name: string) => `${folder}${sep}${name}`
  const exe = (path: string) => (platform === "windows" ? `${path}.exe` : path).replaceAll("/", sep)
  const pick = (i: number) => SAMPLE[i % SAMPLE.length]
  const row = (i: number, folderName: string, how: FoundBuild["how"], checkout: boolean, program: string | null): FoundBuild => {
    const sample = pick(i)
    const skip = state.installed.has(sample.repo) ? "installed" : null
    return { folder: at(folderName), repo: sample.repo, name: sample.name, how, checkout, program: program && at(exe(`${folderName}/${program}`)), skip }
  }
  const base = (i: number) => pick(i).repo.split("/").pop() ?? "build"
  return [
    row(0, base(0), "remote", true, "target/release/victory"),
    row(2, `${base(2)}-main`, "remote", true, null),
    row(3, `${base(3)}-v1.2.3`, "name", false, "bin/larp"),
    row(1, base(1), "remote", true, "target/release/victory"),
  ]
}

// What Add a build finds at a link. `?probe=manifest|single-off-vendor|unsure|git|error` picks a
// case for screenshots; otherwise a link ending in .json is a manifest with one file per card
// maker (as files.zortos.me's), one ending in .zip a single file, anything else a Git repo, and a
// private address fails as the launcher would.
export async function mockProbe(link: string): Promise<LinkProbe> {
  await new Promise((r) => setTimeout(r, PROBE_DELAY_MS))
  const mode = params.get("probe")
  if (mode === "error" || /localhost|127\.0\.0\.1|192\.168\./.test(link))
    throw mode === "error"
      ? "The file needs a login or is not shared publicly (the server answered 403)."
      : "That link points to this PC or a private network, which the launcher does not download from."
  if (mode === "git") return { kind: "git" }
  const leans = (clues: DownloadFile["clues"]): DownloadFile["leans"] => clues[0]?.vendor ?? null
  const file = (key: string | null, name: string, size: number, clues: DownloadFile["clues"], extra = false): DownloadFile => ({
    leans: leans(clues),
    key,
    name,
    url: `https://files.example.com/${name}`,
    size,
    sha256: null,
    format: "zip",
    version: "2026.11.30",
    extra,
    clues,
  })
  if (mode === "single-off-vendor") {
    const amd = file(null, "whiplash-amd-source.zip", 2362731, [{ vendor: "amd", kind: "name", detail: "whiplash-amd-source.zip" }])
    return { kind: "download", name: "whiplash-amd-source", version: "2026-11-30 08:54", host: "files.example.com", link, files: [amd], chosen: 0, decision: "only", vendor: "nvidia" }
  }
  if (mode === "unsure") {
    return {
      kind: "download",
      name: "Builds",
      version: null,
      host: "files.example.com",
      link,
      files: [file(null, "build-a.zip", 104857600, []), file(null, "build-b.zip", 98566144, [])],
      chosen: null,
      decision: "unsure",
      vendor: "nvidia",
    }
  }
  if (mode === "manifest" || link.endsWith(".json")) {
    return {
      kind: "download",
      name: "Whiplash source mirror",
      version: "2026.11.30",
      host: "files.example.com",
      link,
      files: [
        file("nvidia", "whiplash-nvidia-source.zip", 3470847, [
          { vendor: "nvidia", kind: "name", detail: "whiplash-nvidia-source.zip" },
          { vendor: "nvidia", kind: "key", detail: "nvidia" },
        ]),
        file("amd", "whiplash-amd-source.zip", 2362731, [{ vendor: "amd", kind: "dll", detail: "amd_fidelityfx_dx12.dll" }]),
        file("launcher", "whiplash-launcher-source.zip", 611704, [], true),
      ],
      chosen: 0,
      decision: "matched",
      vendor: "nvidia",
    }
  }
  if (link.endsWith(".zip")) {
    return { kind: "download", name: "build", version: null, host: "files.example.com", link, files: [file(null, "build.zip", 52428800, [])], chosen: 0, decision: "only", vendor: "nvidia" }
  }
  return { kind: "git" }
}

// The Changes tab's versions: recent commits (the installed one among them), or with ?release=1
// the main sample's releases.
export function mockVersions(repo: string): ProjectVersions {
  if (SAMPLE.findIndex((s) => s.repo === repo) === MAIN_SAMPLE && params.get("release")) {
    const releases = [["v1.0.15", "", false, "2026-11-28"], ["v1.0.14", "", false, "2026-11-12"], ["v1.0.14-rc1", "Release candidate", true, "2026-11-05"], ["v1.0.13", "", false, "2026-10-21"]] as const
    return { kind: "releases", versions: releases.map(([tag, title, prerelease, date]) => ({ id: `release:${tag}`, commit: null, tag, title, date: `${date}T12:00:00Z`, prerelease })) }
  }
  const titles = ["Add NVIDIA Reflex low-latency toggle to the F1 settings menu", "Fix crash on alt-tab while a cutscene is loading", "Clamp FOV slider to 60–110", "Reduce texture streaming stalls on 8 GB cards", "Port audio occlusion from the console branch", "Fix shader cache invalidation after a driver update", "Bump dependencies", "Refactor input mapping so controller and keyboard share one table", "Update README build steps"]
  const heads = ["f00dbabe1234", "0b1e2c3d4f50", "a1b2c3d4e5f6", "9a8b7c6d5e4f", "1c2d3e4f5a6b", "2d3e4f5a6b7c", "3e4f5a6b7c8d", "4f5a6b7c8d9e", "5a6b7c8d9e0f"]
  const tags: Record<number, string> = { 2: "v0.9.2", 6: "v0.9.1" }
  const versions: ProjectVersions["versions"] = heads.map((head, i) => {
    const commit = head + "0".repeat(28)
    return { id: `commit:${commit}`, commit, tag: tags[i] ?? null, title: titles[i], date: new Date(Date.UTC(2026, 11, 3 - i * 2)).toISOString(), prerelease: false }
  })
  versions.push({ id: "tag:v0.9.0", commit: "6b7c8d9e0f1a" + "0".repeat(28), tag: "v0.9.0", title: "", date: null, prerelease: false })
  return { kind: "commits", versions }
}

// The offered update's comparison for the one mock project with an update (base and head match it).
export function mockUpdateNotes(): UpdateNotes {
  const titles = [
    "Fix shader cache invalidation when the driver version changes between sessions",
    "Add NVIDIA Reflex low-latency toggle to the F1 settings menu",
    "Merge pull request #212 from contributor/streaming-fixes",
    "Reduce texture streaming stalls on 8 GB cards by capping the residency budget at 85% of reported video memory",
    "Update README build steps",
    "Clamp FOV slider to 60–110",
    "Port audio occlusion from the console branch",
    "Refactor input mapping so controller and keyboard bindings share one table",
    "Fix crash on alt-tab while a cutscene is loading",
    "Bump dependencies",
  ]
  const commits = titles.map((title, i) => ({ sha: (i + 1).toString(16).padStart(2, "0") + "c0ffee" + "9".repeat(32), title, parent_count: title.startsWith("Merge") ? 2 : 1 }))
  return { base: "a1b2c3d4e5f6", head: "f00dbabe1234", url: "https://github.com/", total: commits.length, files: 29, partial: false, category: "other", commits }
}

/** A build's newest events on actiVIty; "mock-2" has none. */
export function mockActivityFeed(id: string): ActivityFeed {
  if (id === "mock-2") return { events: [], url: `https://activity.wtf/activity?build=${id}` }
  const hour = 3_600_000
  const at = (hours: number) => new Date(Date.now() - hours * hour).toISOString()
  return {
    url: `https://activity.wtf/activity?build=${id}`,
    events: [
      { kind: "release", title: "v0.4.1", actor: "skuza-oss", created_at: at(2), time_is_estimate: false, source_url: "https://github.com/example/build/releases/tag/v0.4.1", url: `https://activity.wtf/activity?build=${id}` },
      { kind: "commit", title: "Fix the stutter when the map streams in", actor: "skuza-oss", created_at: at(5), time_is_estimate: false, source_url: "https://github.com/example/build/commit/abc1234", url: `https://activity.wtf/activity?build=${id}` },
      { kind: "tag", title: "nightly-1208", actor: null, created_at: at(26), time_is_estimate: true, source_url: null, url: `https://activity.wtf/activity?build=${id}` },
      { kind: "fork", title: "someone/build", actor: "someone", created_at: at(70), time_is_estimate: false, source_url: "https://github.com/someone/build", url: `https://activity.wtf/activity?build=${id}` },
      { kind: "commit", title: "Read the controller layout from the settings file", actor: "marvisak", created_at: at(140), time_is_estimate: false, source_url: "https://github.com/example/build/commit/def5678", url: `https://activity.wtf/activity?build=${id}` },
    ],
  }
}

/** The library actions, as the launcher answers them; SKIP for another area's action. */
export async function actLibrary(action: Action): Promise<unknown> {
  switch (action.type) {
    case "select":
      state.selected = action.repo
      break
    case "reset_personal_fps":
      state.resetPersonalFps.add(action.repo)
      break
    case "set_include_exact60_fps":
      state.includeExact60Fps = action.include
      break
    case "set_gpu_filter":
      state.gpu = action.value
      break
    case "set_list_options":
      state.showNuked = action.show_nuked
      state.listSort = action.sort
      state.listTier = action.tier
      break
    case "set_spec":
      state.specRam = action.ram_gb
      state.specVram = action.vram_gb
      break
    case "set_custom_build":
      state.customBuild = action.path
      if (action.path) state.selected = "romevi://custom"
      else if (state.selected === "romevi://custom") state.selected = SAMPLE[0]?.repo ?? null
      break
    case "set_favorite":
      if (action.on) state.favorites.add(action.repo)
      else state.favorites.delete(action.repo)
      break
    case "set_project_notes":
      state.notes.set(action.repo, action.notes)
      break
    case "find_builds":
      return mockFoundBuilds(action.folder)
    case "adopt_builds":
      for (const b of action.builds) state.installed.add(b.repo)
      return action.builds.map((b) => ({ repo: b.repo, error: null }))
    case "trust_project":
      if (!state.trusted.includes(action.repo)) state.trusted = [...state.trusted, action.repo]
      break
    default:
      return SKIP
  }
  return CHANGED
}
