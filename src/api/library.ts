// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// The project list: projects, their activity, versions, and adding a build.
// Each function sends one of the launcher's actions (src-tauri/src/api/actions/library.rs) and answers what it answers.

import { act, backend } from "./backend"
import type { ActivityFeed, AdoptedBuild, FoundBuild, LinkProbe, ProjectVersions, UpdateNotes } from "./types/library"

export function selectProject(repo: string | null): Promise<null> {
  return act({ area: "library", type: "select", repo })
}

export function refreshProjects(): Promise<null> {
  return act({ area: "library", type: "refresh_projects" })
}

export function resetPersonalFps(repo: string): Promise<null> {
  return act({ area: "library", type: "reset_personal_fps", repo })
}

export function setCustomBuild(path: string | null): Promise<null> {
  return act({ area: "library", type: "set_custom_build", path })
}

export function setIncludeExact60Fps(include: boolean): Promise<null> {
  return act({ area: "library", type: "set_include_exact60_fps", include })
}

export function setGpuFilter(value: number): Promise<null> {
  return act({ area: "library", type: "set_gpu_filter", value })
}

export function setListOptions(showNuked: boolean, sort: number, tier: number): Promise<null> {
  return act({ area: "library", type: "set_list_options", show_nuked: showNuked, sort, tier })
}

export function setSpec(ramGb: number | null, vramGb: number | null): Promise<null> {
  return act({ area: "library", type: "set_spec", ram_gb: ramGb, vram_gb: vramGb })
}

export function checkRepo(repo: string): Promise<null> {
  return act({ area: "library", type: "check_repo", repo })
}

export function remindLater(repo: string, remote: string): Promise<null> {
  return act({ area: "library", type: "later", repo, remote })
}

export function setFavorite(repo: string, on: boolean): Promise<null> {
  return act({ area: "library", type: "set_favorite", repo, on })
}

export function trustProject(repo: string): Promise<null> {
  return act({ area: "library", type: "trust_project", repo })
}

export function findBuilds(folder: string): Promise<FoundBuild[]> {
  return act({ area: "library", type: "find_builds", folder })
}

export function adoptBuilds(builds: { folder: string; repo: string }[]): Promise<AdoptedBuild[]> {
  return act({ area: "library", type: "adopt_builds", builds })
}

export function stopJob(): Promise<null> {
  return act({ area: "library", type: "stop" })
}

export function removeCustom(repo: string): Promise<null> {
  return act({ area: "library", type: "remove_custom", repo })
}

export function addRepoLink(link: string): Promise<string> {
  return act({ area: "library", type: "add_repo_link", link })
}

/** Adds a download link and installs it; `file` is the chosen file's manifest key or name. */
export function addDownload(link: string, file?: string | null, name?: string | null): Promise<string> {
  return act({ area: "library", type: "add_download", link, file, name })
}

export function importBuildZip(path: string): Promise<null> {
  return act({ area: "library", type: "import_build_zip", path })
}

export function dismissImportError(): Promise<null> {
  return act({ area: "library", type: "dismiss_import_error" })
}

export function setProjectNotes(repo: string, notes: string): Promise<null> {
  return act({ area: "library", type: "set_project_notes", repo, notes })
}

/** What a link in Add a build is: a Git repository, or the files it offers (download.rs). */
export async function probeLink(link: string): Promise<LinkProbe> {
  return (await backend()).probeLink(link)
}

/** The commits an offered update brings (main.rs project_update_notes). */
export async function projectUpdateNotes(repo: string): Promise<UpdateNotes> {
  return (await backend()).projectUpdateNotes(repo)
}

/** The versions the Changes tab offers (main.rs project_versions, versions.rs). */
export async function projectVersions(repo: string): Promise<ProjectVersions> {
  return (await backend()).projectVersions(repo)
}

/** A build's newest events on actiVIty (main.rs build_activity_feed). */
export async function buildActivityFeed(id: string): Promise<ActivityFeed> {
  return (await backend()).buildActivityFeed(id)
}
