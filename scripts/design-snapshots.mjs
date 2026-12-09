#!/usr/bin/env node
// Design baselines: screenshots of the key screens from the browser mock, saved as PNGs in
// docs/design/screens/ (see docs/DESIGN.md). No dependencies: it drives a Chrome or Edge already
// installed on this PC through the DevTools protocol (Node 22+ has WebSocket built in).
//
//   pnpm dev                      # in another terminal; the mock runs at http://localhost:1420
//   pnpm design:shots             # every screen
//   pnpm design:shots --only settings,mods
//   pnpm design:shots --url http://localhost:1421 --out some/other/folder
//
// CHROME_PATH=<path> picks the browser. Shots are taken with reduced motion emulated, so the
// liquid logo, the Vice City pattern and the fade-ins hold still and the PNGs repeat run to run.
// Compare after a merge: `git diff --stat docs/design/screens` lists what changed; open both
// versions side by side (or any image diff) for each changed file.

import { spawn, execFileSync } from "node:child_process"
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join, resolve } from "node:path"

const arg = (name, fallback) => {
  const i = process.argv.indexOf(`--${name}`)
  return i > 0 && process.argv[i + 1] ? process.argv[i + 1] : fallback
}
const BASE = arg("url", "http://localhost:1420").replace(/\/$/, "")
const OUT = resolve(arg("out", "docs/design/screens"))
const ONLY = arg("only", "")
  .split(",")
  .map((s) => s.trim())
  .filter(Boolean)

const UA = {
  windows: "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0.0.0 Safari/537.36",
  macos: "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0.0.0 Safari/537.36",
}

// Steps run in the page. `store(...)` and `sections(...)` reach the app's own zustand stores: the
// page imports the module at the exact URL the app loaded (Vite may add ?t=), so it is the same instance.
const PRELUDE = `
const mod = async (path) => {
  const hit = performance.getEntriesByType("resource").map((e) => e.name).find((n) => new URL(n).pathname === path)
  return import(hit ?? path)
}
const store = async () => (await mod("/src/lib/store.ts")).useStore.getState()
const sections = async () => (await mod("/src/features/settings/sections.tsx")).useSettingsSection.getState()
const details = () => document.getElementById("library-details")?.scrollIntoView({ block: "start" })
`

/**
 * The screens. `platforms` lists the looks to take (file name gets -windows / -macos); `query`
 * is the mock's URL; `run` is page code after the first snapshot arrives; `wait` extra ms; `clip`
 * [x, y, w, h] keeps part of the window (the photo art makes full PNGs about 1 MB each).
 */
const SHOTS = [
  { name: "builds", platforms: ["windows", "macos"], query: "" },
  // The folded rail and the first of the hero: the rail grid is what this one guards.
  { name: "builds-rail", platforms: ["windows", "macos"], query: "", run: "(await store()).setCollapsed(true)", clip: [0, 0, 400, 800] },
  {
    name: "builds-whats-new",
    platforms: ["windows"],
    query: "select=avatarmanz/VIctory-7900XTX",
    // The "What's new" card, opened.
    run: `(await store()).setTab("overview"); await new Promise((r) => setTimeout(r, 300)); details()
      document.querySelector("#library-details section[aria-labelledby] button[aria-expanded=false]")?.click()`,
    wait: 800,
  },
  {
    name: "builds-session-report",
    platforms: ["windows"],
    query: "select=Belobug/VIctory-Belobug-AMD",
    // Recent sessions, under the log: its first card at the top of the page.
    run: `(await store()).setTab("activity"); await new Promise((r) => setTimeout(r, 300)); details()
      const list = document.querySelector("#library-details article")?.closest("section")
      if (list) { list.scrollIntoView({ block: "start" }); document.getElementById("library-details").parentElement.scrollTop -= 96 }`,
  },
  // "Your PC": the verdict, other players' numbers and the hardware at a glance, then with Details open.
  {
    name: "builds-your-pc",
    platforms: ["windows"],
    query: "select=Belobug/VIctory-Belobug-AMD",
    run: `(await store()).setTab("overview"); await new Promise((r) => setTimeout(r, 600)); details()
      const h = [...document.querySelectorAll("#library-details h3")].find((e) => e.closest("section")?.querySelector("button[aria-expanded]"))
      h?.closest("section")?.scrollIntoView({ block: "start" }); document.getElementById("library-details").parentElement.scrollTop -= 96`,
    wait: 800,
  },
  {
    name: "builds-your-pc-details",
    platforms: ["windows"],
    query: "select=Belobug/VIctory-Belobug-AMD",
    run: `(await store()).setTab("overview"); await new Promise((r) => setTimeout(r, 600)); details()
      const s = [...document.querySelectorAll("#library-details section")].find((e) => e.querySelector("h3") && e.querySelector(":scope > div > button[aria-expanded]"))
      s?.querySelector("button[aria-expanded=false]")?.click(); await new Promise((r) => setTimeout(r, 200)); s?.scrollIntoView({ block: "start" }); document.getElementById("library-details").parentElement.scrollTop -= 96`,
    wait: 800,
  },
  // Add a build with a download link: what the link offers, the error, and a build for another card.
  ...[
    ["dialog-download-manifest", "manifest"],
    ["dialog-download-offvendor", "single-off-vendor"],
    ["dialog-download-error", "error"],
  ].map(([name, probe]) => ({
    name,
    platforms: ["windows"],
    query: `probe=${probe}`,
    run: `(await store()).open({ kind: "import" }); await new Promise((r) => setTimeout(r, 300))
      const input = document.querySelector("[role=dialog] input")
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(input, "https://files.example.com/whiplash/index.json")
      input.dispatchEvent(new Event("input", { bubbles: true })); await new Promise((r) => setTimeout(r, 100))
      ;[...document.querySelectorAll("[role=dialog] button")].find((b) => b.textContent.includes("Add to library"))?.click()`,
    wait: 1200,
  })),
  // GitHub limiting the update check: the card at the foot of the sidebar.
  { name: "builds-update-limited", platforms: ["windows"], query: "update=limited", clip: [0, 0, 272, 800] },
  // A build at work with three projects waiting in the queue (#334); the selected one is queued.
  { name: "builds-queue", platforms: ["windows"], query: "queue=1&select=DexNom/VIctory" },
  { name: "mods-empty", platforms: ["windows"], query: "catalog=empty", run: `(await store()).setView("mods")`, wait: 2000 },
  { name: "mods-sample", platforms: ["windows", "macos"], query: "catalog=sample", run: `(await store()).setView("mods")`, wait: 2000 },
  { name: "mods-offline", platforms: ["windows"], query: "catalog=offline", run: `(await store()).setView("mods")`, wait: 2000 },
  // Mods per build, with Vice Mods VI in each state (?vicemods=, mock-catalog.ts). Belobug is the mock's larp build.
  { name: "mods-vm-ready", platforms: ["windows"], query: "catalog=sample&vicemods=ready&select=Belobug/VIctory-Belobug-AMD", run: `(await store()).setView("mods")`, wait: 2000 },
  {
    name: "mods-vm-browse",
    platforms: ["windows"],
    query: "catalog=sample&vicemods=ready&select=Belobug/VIctory-Belobug-AMD",
    run: `(await store()).setView("mods"); await new Promise((r) => setTimeout(r, 1500))
      ;[...document.querySelectorAll("[role=radio], button")].find((b) => b.textContent.trim() === "Browse")?.click()`,
    wait: 1200,
  },
  { name: "mods-vm-missing", platforms: ["windows"], query: "catalog=sample&vicemods=missing&select=Belobug/VIctory-Belobug-AMD", run: `(await store()).setView("mods")`, wait: 2000 },
  { name: "mods-vm-signedout", platforms: ["windows"], query: "catalog=sample&vicemods=signedout&select=Belobug/VIctory-Belobug-AMD", run: `(await store()).setView("mods")`, wait: 2000 },
  { name: "mods-vm-notlinked", platforms: ["windows"], query: "catalog=sample&vicemods=notlinked&select=Belobug/VIctory-Belobug-AMD", run: `(await store()).setView("mods")`, wait: 2000 },
  { name: "mods-vm-unknown", platforms: ["windows"], query: "catalog=sample&vicemods=unknown&select=Belobug/VIctory-Belobug-AMD", run: `(await store()).setView("mods")`, wait: 2000 },
  // Install pressed before Vice Mods VI is there: the one step, then Install {mod}.
  {
    name: "mods-vm-before-install",
    platforms: ["windows"],
    query: "catalog=sample&vicemods=missing&select=Belobug/VIctory-Belobug-AMD",
    run: `(await store()).setView("mods"); await new Promise((r) => setTimeout(r, 1500))
      ;[...document.querySelectorAll("[role=radio], button")].find((b) => b.textContent.trim() === "Browse")?.click(); await new Promise((r) => setTimeout(r, 600))
      ;[...document.querySelectorAll("button")].find((b) => b.textContent.trim() === "Install")?.click()`,
    wait: 1000,
  },
  // The build page's Mods row: the preset Play uses (None plays clean).
  {
    name: "builds-mods-row",
    platforms: ["windows"],
    query: "vicemods=ready&select=Belobug/VIctory-Belobug-AMD",
    run: `(await store()).setTab("overview"); await new Promise((r) => setTimeout(r, 600)); details()
      ;[...document.querySelectorAll("#library-details h3")].find((h) => h.textContent === "Mods")?.closest("section")?.scrollIntoView({ block: "center" })`,
    wait: 800,
  },
  // Play with a preset while signed out of Vice Mods VI: the sign-in step.
  {
    name: "builds-mods-signin",
    platforms: ["windows"],
    query: "vicemods=signedout&select=Belobug/VIctory-Belobug-AMD",
    run: `await new Promise((r) => setTimeout(r, 600)); [...document.querySelectorAll("button")].find((b) => b.textContent.trim() === "Play")?.click()`,
    wait: 1000,
  },
  // The VISE page behind the Mods tab's last row: a newer VISE went in by itself, one mod has an update.
  {
    name: "mods-vise",
    platforms: ["windows"],
    query: "catalog=sample&vise=update",
    run: `(await store()).setView("mods"); await new Promise((r) => setTimeout(r, 1500))
      ;[...document.querySelectorAll("button")].find((b) => b.textContent.includes("Script mods (VISE)"))?.click()`,
    wait: 800,
  },
  // A build set up in Vice Mods VI: the last row only says its script mods are managed there.
  { name: "mods-vise-managed", platforms: ["windows"], query: "catalog=sample&vise=managed", run: `(await store()).setView("mods"); await new Promise((r) => setTimeout(r, 2500)); document.querySelector("[aria-label='Script mods (VISE)']")?.scrollIntoView({ block: "end" })`, wait: 800 },
  { name: "settings-general", platforms: ["windows", "macos"], query: "", run: `(await store()).setView("settings")` },
  {
    name: "settings-appearance",
    platforms: ["windows"],
    query: "",
    run: `(await store()).setView("settings"); (await sections()).setActive("appearance")`,
  },
  {
    name: "settings-graphics",
    platforms: ["windows"],
    query: "",
    run: `(await store()).setView("settings"); (await sections()).setActive("graphics")`,
  },
  {
    name: "settings-launch",
    platforms: ["windows"],
    query: "",
    run: `(await store()).setView("settings"); (await sections()).setActive("launch")`,
  },
  // The in-game bar opens in its own 520 x 40 window over the game (src-tauri/src/ingame_bar.rs).
  { name: "ingame-bar", platforms: ["windows"], query: "view=ingame-bar", size: [600, 72] },
  // The update screen opens in its own 460 x 280 window (src-tauri/src/update_screen.rs).
  { name: "updater-downloading", platforms: ["windows"], query: "view=updater&update=available", size: [460, 280], wait: 2500 },
  { name: "updater-failed", platforms: ["windows"], query: "view=updater&update=fail", size: [460, 280], wait: 7000 },
]

function findBrowser() {
  if (process.env.CHROME_PATH) return process.env.CHROME_PATH
  const candidates =
    process.platform === "win32"
      ? [
          `${process.env.PROGRAMFILES}\\Google\\Chrome\\Application\\chrome.exe`,
          `${process.env["PROGRAMFILES(X86)"]}\\Google\\Chrome\\Application\\chrome.exe`,
          `${process.env.LOCALAPPDATA}\\Google\\Chrome\\Application\\chrome.exe`,
          `${process.env["PROGRAMFILES(X86)"]}\\Microsoft\\Edge\\Application\\msedge.exe`,
          `${process.env.PROGRAMFILES}\\Microsoft\\Edge\\Application\\msedge.exe`,
        ]
      : process.platform === "darwin"
        ? [
            "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
            "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
            "/Applications/Chromium.app/Contents/MacOS/Chromium",
          ]
        : []
  for (const c of candidates) if (c && existsSync(c)) return c
  if (process.platform !== "win32") {
    for (const name of ["google-chrome", "google-chrome-stable", "chromium", "chromium-browser", "microsoft-edge"]) {
      try {
        return execFileSync("which", [name], { encoding: "utf8" }).trim()
      } catch {}
    }
  }
  return null
}

const sleep = (ms) => new Promise((r) => setTimeout(r, ms))

async function startBrowser(path) {
  const profile = mkdtempSync(join(tmpdir(), "vil-design-"))
  const child = spawn(
    path,
    [
      "--headless=new",
      "--remote-debugging-port=0",
      `--user-data-dir=${profile}`,
      "--no-first-run",
      "--no-default-browser-check",
      "--hide-scrollbars",
      "--force-device-scale-factor=1",
      "--force-color-profile=srgb",
      "--font-render-hinting=none",
      // WebGL (the liquid logo) in headless runs on SwiftShader.
      "--enable-unsafe-swiftshader",
      "--window-size=1280,800",
      "about:blank",
    ],
    { stdio: "ignore" },
  )
  const portFile = join(profile, "DevToolsActivePort")
  for (let i = 0; i < 100 && !existsSync(portFile); i++) await sleep(100)
  if (!existsSync(portFile)) throw new Error("the browser did not open its DevTools port")
  const port = readFileSync(portFile, "utf8").split("\n")[0].trim()
  const stop = () => {
    child.kill()
    try {
      rmSync(profile, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 })
    } catch {}
  }
  return { port, stop }
}

function connect(wsUrl) {
  const ws = new WebSocket(wsUrl)
  let id = 0
  const pending = new Map()
  ws.addEventListener("message", (e) => {
    const msg = JSON.parse(e.data)
    if (msg.id && pending.has(msg.id)) {
      const { ok, fail } = pending.get(msg.id)
      pending.delete(msg.id)
      msg.error ? fail(new Error(msg.error.message)) : ok(msg.result)
    }
  })
  const send = (method, params = {}) =>
    new Promise((ok, fail) => {
      const n = ++id
      pending.set(n, { ok, fail })
      ws.send(JSON.stringify({ id: n, method, params }))
    })
  return new Promise((ok, fail) => {
    ws.addEventListener("open", () => ok({ send, close: () => ws.close() }))
    ws.addEventListener("error", () => fail(new Error("could not reach the browser's DevTools")))
  })
}

async function evaluate(cdp, expression) {
  const r = await cdp.send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true })
  if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description ?? r.exceptionDetails.text)
  return r.result.value
}

async function waitFor(cdp, expression, ms = 15000) {
  const end = Date.now() + ms
  while (Date.now() < end) {
    if (await evaluate(cdp, expression).catch(() => false)) return
    await sleep(100)
  }
  throw new Error(`timed out waiting for: ${expression}`)
}

async function shoot(cdp, shot, platform) {
  const [width, height] = shot.size ?? [1280, 800]
  await cdp.send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 1, mobile: false })
  await cdp.send("Emulation.setUserAgentOverride", { userAgent: UA[platform], platform: platform === "macos" ? "MacIntel" : "Win32" })
  await cdp.send("Emulation.setEmulatedMedia", { features: [{ name: "prefers-reduced-motion", value: "reduce" }] })
  // A clean start: no folded sidebar, theme or backdrop left from the shot before.
  await evaluate(cdp, "try { localStorage.clear() } catch {}; true").catch(() => undefined)
  const params = new URLSearchParams(shot.query)
  params.set("platform", platform)
  await cdp.send("Page.navigate", { url: `${BASE}/?${params}` })
  await sleep(300)
  await waitFor(cdp, "document.readyState === 'complete' && document.getElementById('root')?.childElementCount > 0")
  // The first snapshot is in when the top nav or the update screen's status line shows.
  await waitFor(cdp, "!!document.querySelector('nav, [role=status]')")
  await evaluate(cdp, "document.fonts.ready.then(() => true)")
  if (shot.run) await evaluate(cdp, `(async () => { ${PRELUDE}; ${shot.run}; return true })()`)
  await sleep(900 + (shot.wait ?? 0))
  const clip = shot.clip && { x: shot.clip[0], y: shot.clip[1], width: shot.clip[2], height: shot.clip[3], scale: 1 }
  const { data } = await cdp.send("Page.captureScreenshot", { format: "png", captureBeyondViewport: false, ...(clip && { clip }) })
  const file = join(OUT, `${shot.name}-${platform}.png`)
  writeFileSync(file, Buffer.from(data, "base64"))
  return file
}

async function main() {
  const reachable = await fetch(BASE).then((r) => r.ok, () => false)
  if (!reachable) {
    console.error(`No dev server at ${BASE}. Start it with \`pnpm dev\` (or pass --url).`)
    process.exit(2)
  }
  const browser = findBrowser()
  if (!browser) {
    console.error("No Chrome, Edge or Chromium found. Set CHROME_PATH, or take the shots by hand (docs/DESIGN.md).")
    process.exit(2)
  }
  mkdirSync(OUT, { recursive: true })
  const { port, stop } = await startBrowser(browser)
  try {
    const target = await fetch(`http://127.0.0.1:${port}/json/new?about:blank`, { method: "PUT" }).then((r) => r.json())
    const cdp = await connect(target.webSocketDebuggerUrl)
    await cdp.send("Page.enable")
    await cdp.send("Runtime.enable")
    let total = 0
    let failed = 0
    for (const shot of SHOTS) {
      if (ONLY.length && !ONLY.some((o) => shot.name.startsWith(o))) continue
      for (const platform of shot.platforms) {
        try {
          const file = await shoot(cdp, shot, platform)
          const size = statSync(file).size
          total += size
          console.log(`${file.replace(process.cwd(), ".")}  ${(size / 1024).toFixed(0)} KB`)
        } catch (error) {
          failed++
          console.error(`${shot.name}-${platform}: ${error.message}`)
        }
      }
    }
    console.log(`total ${(total / 1024 / 1024).toFixed(2)} MB`)
    cdp.close()
    if (failed) process.exitCode = 3
  } finally {
    stop()
  }
}

main().catch((error) => {
  console.error(error.message)
  process.exit(3)
})
