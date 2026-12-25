// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// The snapshot the mock launcher sends, built from its state (src-tauri/src/api/view/).

import type { AntiCheatState, PcCheck, PcCheckReason, MacRunner, Project, ReshadeView, Snapshot, StageKind } from "@/lib/types"
import { BUILD_NOW, mockSessions } from "./bench"
import { CONTROLLER_CONTROLS } from "./data/controller-controls"
import { MOCK_DEV_TOOLS } from "./data/developer"
import { RESHADE_PACKAGES } from "./data/reshade"
import { mockLocale, PACK_INFO } from "./languages"
import { DEVELOPER_ROLE, MAIN_SAMPLE, OTHER_SAMPLE, params, platform, SAMPLE, state } from "./state"
import { update, UPDATE_BYTES } from "./updater"
import { mockViceModsBuild } from "./vicemods"

function pcCheck(said: string | null): PcCheck | null {
  return said ? { reason: said === "ready" ? null : (said as PcCheckReason), memory_integrity: said !== "ready", pass_until: null } : null
}

/** As the launcher's `stage_kind` reads its (English) stages. */
function stageKind(stage: string, failed = false): StageKind {
  if (failed && !stage.startsWith("Update failed:")) return "failed"
  if (!stage) return "none"
  if (stage === "Playing") return "playing"
  if (stage.startsWith("Update failed:")) return "update_failed"
  if (stage === "Waiting for the other build to finish") return "queued"
  if (stage.startsWith("Preparing the game's shaders") || stage.startsWith("Preparing the pipelines of earlier runs")) return "warming"
  for (const [prefix, kind] of [["Downloading", "downloading"], ["Building", "building"], ["Warming", "warming"], ["Installing tools", "installing_tools"], ["Uninstalling", "uninstalling"], ["Moving", "moving"], ["Extracting", "importing"], ["Checking", "checking"]] as const) {
    if (stage.startsWith(prefix)) return kind
  }
  return "other"
}

/** A larp build's ReShade, on Windows only, as reshade.rs reports it. */
function reshadeView(repo: string): ReshadeView | null {
  if (platform !== "windows") return null
  const reshade = state.reshade.get(repo)
  return {
    installed: !!reshade,
    on: reshade?.on ?? false,
    version: reshade ? "6.7.3" : null,
    foreign: false,
    missing: false,
    look: reshade?.look ?? "none",
    packages: reshade?.packages ?? [],
    latest: "6.8.0",
    update: !!reshade,
    checked: true,
    busy: null,
    waiting: false,
    error: null,
    package_list: RESHADE_PACKAGES.map((p) => ({ ...p, installed: !!reshade?.packages.includes(p.name) })),
  }
}

/** Developer mode's own build, as the launcher lists it (src-tauri/src/projects/list.rs custom_build_project). */
function customBuild(folder: string): Project {
  const custom = project({ name: "Custom build", repo: "romevi://custom", gpu: [], fps: null, render: null, verified: false, summary: `Your own build, not an official one, played from ${folder}.` }, SAMPLE.length)
  return { ...custom, kind: "local", installed: true, update: null, listing: { ...custom.listing, activity: null, nuked: null } }
}

function project(sample: (typeof SAMPLE)[number], index: number): Project {
  const installed = state.installed.has(sample.repo)
  // ?release=1 shows the main sample as installed from its GitHub release.
  const fromRelease = installed && index === MAIN_SAMPLE && !!params.get("release")
  return {
    ...sample,
    favorite: state.favorites.has(sample.repo),
    personal_fps: installed && !state.resetPersonalFps.has(sample.repo) ? (state.includeExact60Fps ? 38.7 : 37.2) : null,
    playtime: installed ? "1h 18m" : null,
    build_job: null,
    highlights: index === MAIN_SAMPLE ? ["Open world renders lit, with textures, people and vehicles", "Plays through story missions without crashing"] : [],
    blockers: index === MAIN_SAMPLE ? ["About 3 fps in busy streets", "Needs 30 GB of system memory"] : [],
    advice: [],
    listing: {
      id: `mock-${index}`,
      url: `https://activity.wtf/builds/mock-${index}`,
      activity: index === 4 ? null : {
        id: `mock-${index}`,
        author: ["skuza-oss", "marvisak", "figa-0", "ellion369"][index % 4],
        rank: index + 1,
        // One build without a score: not enough measured data yet.
        score: index === 3 ? null : Math.max(20, 86 - index * 9),
        score_delta: index === 0 ? 3 : index === 1 ? -2 : null,
        confidence: (["high", "medium", "low"] as const)[index % 3],
        coverage: index === 3 ? 0.2 : 0.9 - index * 0.1,
        status: index < 2 ? "Playable" : index === 2 ? "Boots" : "In progress",
        os: index === 5 ? "linux" : "windows",
        bench_gpu: index === 3 ? null : index % 2 ? "AMD Radeon RX 7800 XT 16 GB" : "NVIDIA RTX 5050 Laptop 8 GB",
        reference_rig: index === 0,
        events_7d: index * 3 + 1,
        last_event_at: new Date(Date.now() - (index + 1) * 3_600_000 * 7).toISOString(),
        updated_at: new Date(Date.now() - 600_000).toISOString(),
      },
      nuked: index === 2 ? "Taken down (mock)." : null,
      mirror: null,
      tier: index % 2 ? "tracked" : "watchlist",
      stars: 100 - index,
      commits7d: index * 3,
    },
    reported: index === MAIN_SAMPLE ? { ram_gb: 30, vram_gb: 12, commit_gb: 40 } : { ram_gb: null, vram_gb: null, commit_gb: null },
    commit_short: index === MAIN_SAMPLE ? true : null,
    owner: sample.repo.split("/")[0],
    custom: false,
    kind: index === 3 ? "zip" : "git",
    binary: index === 3 ? (platform === "macos" ? "windows" : "native") : "native",
    branch: state.branches.get(sample.repo) ?? (index === 4 ? "main" : null),
    branch_chosen: state.branches.has(sample.repo),
    web_url: `https://github.com/${sample.repo}`,
    installed,
    checking: false,
    built: fromRelease ? "v1.0.14" : installed ? (state.picked.get(sample.repo)?.built ?? "a1b2c3d4e5f6") : null,
    build_identity: installed && !state.picked.has(sample.repo) ? BUILD_NOW : null,
    update: installed && index === 4 ? "f00dbabe1234" : null,
    previous_build: installed && state.picked.has(sample.repo) ? state.picked.get(sample.repo)!.previous : installed && index === 4 ? "9a8b7c6d5e4f" : null,
    release: fromRelease ? { tag: "v1.0.14", asset: "Belobug_1.0.14_x64-setup.exe", kind: "setup" } : null,
    own_launcher: installed && index === OTHER_SAMPLE ? { name: "VesperLauncher", ready: false } : null,
    standalone: fromRelease,
    runnable: true,
    single_player: installed && sample.repo.startsWith("romevi://") && (state.developer.on || state.agentAccess),
    // `?profile=larp` previews a build with a launch profile (its Graphics tab).
    launch_profile: installed && index === MAIN_SAMPLE ? params.get("profile") : null,
    reshade: installed && index === MAIN_SAMPLE && params.get("profile") ? reshadeView(sample.repo) : null,
    vicemods: installed ? mockViceModsBuild(sample.repo, sample.name, params.get("vicemods"), platform) : null,
    activity: installed ? { updated_ago: "Updated 2 days ago", updated_when: "2 days ago", pending: null, new_install: false, last_run: "Yesterday, 21:14", warm_up: index === 0 } : null,
    launch: {
      args: null,
      switches: null,
      script_options: null,
      script_state: { ray_tracing: false, probe_rays: false, hooks: false },
      selected_preset: null,
      graphics: state.overrides.get(sample.repo) ?? state.graphics,
      graphics_override: state.overrides.has(sample.repo),
      keep_game_settings: state.keepGame.has(sample.repo),
      prepare_shaders: state.prepareShaders.get(sample.repo)?.before_play ?? false,
      prepare_pipelines: state.prepareShaders.get(sample.repo)?.pipelines ?? false,
      notes: state.notes.get(sample.repo) ?? "",
    },
    sessions: installed ? mockSessions(index, platform) : [],
  }
}

// The mocked PC follows the previewed platform, so both states look real.
export const system: Snapshot["system"] =
  platform === "macos"
    ? { gpus: [{ name: "Apple M3 (Unified Memory)", vendor: "Apple", vram_gb: 12 }], ram_gb: 16, cpu: "Apple M3", cpu_cores: 8, translated: false }
    : { gpus: [{ name: "NVIDIA GeForce RTX 4060", vendor: "NVIDIA", vram_gb: 8 }], ram_gb: 16, cpu: "AMD Ryzen 7 5800X 8-Core Processor", cpu_cores: 16, translated: false, commit_limit_gb: 34, commit_used_gb: 14, graphics: { mesh_shaders: true, upload_heaps: false, shader_model: "6.8", windows_build: 22631 } }

export function snapshot(): Snapshot {
  const locale = mockLocale()
  return {
    version: "0.1.0",
    locale,
    locale_rtl: PACK_INFO.some((p) => p.tag === locale && p.rtl),
    languages: PACK_INFO,
    notice_accepted: state.notice,
    // `?antiCheat=watching` previews a state of the anti-cheat (src-tauri/src/online/guard.rs);
    // `?pcCheck=tpm_old` a reason of the PC check, `?pcCheck=ready` a PC that passed.
    brand: { anti_cheat: state.developer.on ? "off" : ((params.get("antiCheat") as AntiCheatState | null) ?? "none"), pc_check: pcCheck(params.get("pcCheck")), name: "ROME VI", team: "ROME VI team", site: "https://romevi.net", site_label: "Website", support: "", support_label: "", source: "https://github.com/bardaexe/vilauncher", platform, portal: "https://portal.romevi.net" },
    list: {
      status: "ready",
      error: null,
      items: [
        ...SAMPLE.filter((p) => p.repo !== "romevi://dev" || state.developer.on || state.agentAccess).map(project),
        ...(state.customBuild && (state.developer.on || state.agentAccess) ? [customBuild(state.customBuild)] : []),
      ],
    },
    custom: [],
    selected: state.selected,
    settings: {
      proxy_url: state.proxyUrl,
      game_dir: state.gameDir,
      workspace: "C:\\Users\\you\\AppData\\Local\\romevi",
      install_dir_custom: false,
      cache_dir: "C:\\Users\\you\\AppData\\Local\\romevi\\cache",
      cache_dir_custom: false,
      saves_dir: "C:\\Users\\you\\AppData\\Local\\romevi\\data",
      saves_shared: false,
      warm_before_play: state.warm,
      play_on_open: state.playOnOpen,
      ingame_bar: state.ingameBar,
      quit_hotkey: state.quitHotkey,
      pages_strict_handles: state.pagesStrictHandles,
      server_assets: { ...state.serverAssets },
      voice: state.voice,
      overlay: state.overlay,
      audio_devices: {
        inputs: [{ id: "{0.0.1.00000000}.{mic}", name: "Microphone (USB Headset)" }],
        outputs: [{ id: "{0.0.0.00000000}.{speakers}", name: "Speakers (USB Headset)" }],
      },
      warm_pipelines: false,
      launch_args: "",
      extra_env: "",
      graphics: state.graphics,
      nvidia: { busy: false, status: null, ready: false, got_mb: 0, total_mb: 0, dir: "C:\\Users\\you\\AppData\\Local\\Neptune\\streamline" },
      fsr_dll: null,
      fsr_ok: true,
      mac_runner: macRunnerView(),
      gpu_filter: state.gpu,
      show_nuked: state.showNuked ?? false,
      list_sort: state.listSort ?? 0,
      include_exact_60_fps: state.includeExact60Fps,
      share_sessions: state.shareSessions,
      list_tier: state.listTier ?? 0,
      spec_ram_gb: state.specRam ?? null,
      spec_vram_gb: state.specVram ?? null,
      backgrounds_dir:
        platform === "macos"
          ? "/Users/you/Library/Application Support/romevi/backgrounds"
          : "C:\\Users\\you\\AppData\\Local\\romevi\\backgrounds",
      skip_update_warning: state.skipUpdateWarning,
      save_protection: state.saveProtection,
      agent_access: state.agentAccess,
      developer: {
        ...state.developer,
        on: state.developer.on || state.agentAccess,
        allowed: DEVELOPER_ROLE,
        logs_dir: "C:\\Users\\you\\AppData\\Local\\romevi\\logs",
        kit_dir: state.developer.on || state.agentAccess ? "C:\\Users\\you\\AppData\\Local\\romevi\\agent" : null,
        tools: MOCK_DEV_TOOLS.map((tool) => ({
          ...tool,
          found: tool.found || state.devInstalls[tool.id] === "done",
          install: state.devInstalls[tool.id] ? { state: state.devInstalls[tool.id] } : null,
        })),
        harness_on: state.harnessOn,
        harness_last: (state.developer.on || state.agentAccess) && state.harnessOn ? (state.harnessVerdicts[0] ?? null) : null,
        agent_runner:
          state.developer.on || state.agentAccess
            ? {
                on: state.agentRunner.on,
                // ?agents=0 previews a PC with no agent installed.
                agent: params.get("agents") === "0" ? null : state.agentRunner.agent,
                agents: params.get("agents") === "0" ? [] : [{ id: "claude", name: "Claude Code" }, { id: "codex", name: "Codex CLI" }],
                auto_approve: state.agentRunner.auto && state.agentAccess,
                run: state.agentRunner.repo
                  ? {
                      repo: state.agentRunner.repo,
                      agent: state.agentRunner.agent,
                      running: state.agentRunner.running,
                      events: state.agentRunner.events.length,
                      pending: state.agentRunner.pending,
                    }
                  : null,
              }
            : null,
      },
      never_ask_share: state.neverAskShare,
      discord_presence: state.discordPresence,
      discord_server: state.discordServer,
      telemetry_notice_accepted: state.telemetryNotice,
      controller_keys: {
        on: state.controllerKeysOn,
        controls: CONTROLLER_CONTROLS.map((c) => ({ ...c, key: state.controllerBindings[c.id] ?? c.default_key })),
      },
      // As the launcher: the mods folder is a Windows one.
      mods:
        platform !== "windows"
          ? null
          : {
              folder: "C:\\Users\\you\\AppData\\Local\\victory\\mods",
              items: state.mods
                .map((m) => ({ file: m.entry.replace(/\.off$/i, ""), entry: m.entry, on: !/\.off$/i.test(m.entry), bytes: m.bytes }))
                .sort((a, b) => a.file.localeCompare(b.file) || Number(b.on) - Number(a.on)),
              bindings: true,
            },
      ps_pads: { on: state.psPadsOn, available: platform === "windows" },
      acknowledged: state.acknowledged,
      trusted: state.trusted,
      language: state.language,
    },
    // ?offline previews an unplugged external drive holding the install and game folders.
    offline: new URLSearchParams(location.search).has("offline")
      ? [
          { what: "install", path: "D:\\romevi", drive: "D:" },
          { what: "game", path: "D:\\Games\\VI", drive: "D:" },
        ]
      : [],
    files: { chosen: !!state.gameDir, ok: !!state.gameDir, empty: false, unplugged: false, missing: state.gameDir ? [] : [], searching: false, find_error: null },
    tools: {
      ready: state.toolsReady,
      missing: state.toolsReady ? [] : [platform === "macos" ? "Xcode Command Line Tools" : "C++ build tools"],
    },
    play: state.play,
    active_builds: 0,
    bulk: state.bulk,
    job: {
      running: !!state.job,
      generation: 0,
      repo: state.job?.repo ?? null,
      stage: state.job?.stage ?? "",
      stage_kind: stageKind(state.job?.stage ?? "", state.job?.failed),
      failed: state.job?.failed ?? false,
      stoppable: false,
      progress: state.job?.progress ?? null,
      log_lines: state.log.length,
      import_error: null,
      session: state.session, assets_prompt: state.assetsPrompt,
    },
    updater: {
      state: update.state,
      tag: update.state === "current" ? null : "v1.3.0",
      error:
        update.state !== "failed"
          ? null
          : update.limited
            ? "The portal is limiting requests from your network right now. Try again in 37 min, or download the update from the portal."
            : "The download did not match GitHub’s size and SHA-256 checksum.",
      restart_error: null,
      releases: "https://portal.romevi.net/downloads",
      self_update: true,
      got: update.got,
      total: update.state === "downloading" && update.got === 0 ? 0 : update.state === "available" ? 0 : UPDATE_BYTES,
      limited_until: update.limited ? Date.now() + 37 * 60_000 : null,
    },
    pending_move: null,
    presets: [],
    backgrounds: [],
    system,
    autoplay: state.autoplay,
    profile_prompt: state.profilePrompt && state.profilePrompt.until > Date.now()
      ? { id: state.profilePrompt.id, server: state.profilePrompt.server, fields: state.profilePrompt.fields, email_verified: state.profilePrompt.email_verified, expires_in: Math.ceil((state.profilePrompt.until - Date.now()) / 1000) }
      : null,
    site_consent: state.siteConsent, capture_consent: state.captureConsent, captures_running: state.capturesRunning,
  }
}

// The previewed Mac has CrossOver with two bottles and the Game Porting Toolkit's wine64; the
// previewed Linux PC (?platform=linux) has GE-Proton, Steam's Proton and Wine. On Windows the
// section is empty, as the launcher sends it.
function macRunnerView(): MacRunner {
  const runner = state.macRunner
  if (platform === "linux") {
    const protons = [
      { path: "/home/you/.steam/root/compatibilitytools.d/GE-Proton11-14", name: "GE-Proton11-14" },
      { path: "/home/you/.local/share/Steam/steamapps/common/Proton 10.0", name: "Proton 10.0" },
    ]
    return { ...runner, problem: null, crossover: false, bottles: [], found_wine: "/usr/bin/wine", streamline_ok: false, protons }
  }
  if (platform !== "macos") return { ...runner, kind: "none", problem: null, crossover: false, bottles: [], found_wine: null, streamline_ok: false, protons: [] }
  const problem =
    runner.kind === "crossover" && !runner.bottle
      ? "Choose a CrossOver bottle in Settings."
      : runner.kind === "wine" && !runner.wine
        ? "Choose the Wine program in Settings."
        : runner.kind === "wine" && !runner.prefix
          ? "Choose a Wine prefix folder in Settings."
          : null
  return { ...runner, problem, crossover: true, bottles: ["Games", "Steam"], found_wine: "/usr/local/opt/game-porting-toolkit/bin/wine64", streamline_ok: !!runner.streamline_dir, protons: [] }
}
