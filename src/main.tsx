import { StrictMode } from "react"
import { createRoot } from "react-dom/client"
import { App } from "./App"
import { UpdateScreen } from "./features/updater/update-screen"
import { inTauri, platformName } from "./lib/api"
import "./styles.css"

// Inside the window the system's glass (Mica on Windows, the sidebar material
// on macOS) shows through; elsewhere, a solid ground. The platform class drives
// window chrome: macOS keeps the traffic lights, Windows draws its own.
const platform = platformName()
// The update screen is this same page in the window labelled "updater" (src-tauri/src/update_screen.rs);
// in the browser mock, ?view=updater&update=available shows it.
const label = inTauri
  ? (window as { __TAURI_INTERNALS__?: { metadata?: { currentWindow?: { label?: string } } } }).__TAURI_INTERNALS__?.metadata
      ?.currentWindow?.label
  : new URLSearchParams(location.search).get("view")
const updater = label === "updater"
if (inTauri && platform !== "other" && !updater) document.body.classList.add("has-glass")
document.body.classList.add(platform === "macos" ? "is-mac" : "is-windows")
document.addEventListener("contextmenu", (e) => {
  if (!(e.target as HTMLElement).closest("input, textarea, [data-selectable]")) e.preventDefault()
})

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    {updater ? <UpdateScreen /> : <App />}
  </StrictMode>,
)
