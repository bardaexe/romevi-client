// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Everything the window can ask the launcher to do. Each action answers
//! with a value (often nothing) or a message for the player when it can't.
use crate::app::jobs::ProjectBuilds;
use crate::app::App;
use crate::app::Job;
use crate::app::Kind;
use crate::build::install::may_compile;
use crate::build::output::dev_program;
use crate::build::uninstall::remove_tree_forcibly;
use crate::core::brand;
use crate::core::dirs::cache_root;
use crate::core::dirs::default_workspace;
use crate::core::dirs::project_data;
use crate::core::dirs::project_state;
use crate::core::dirs::repo_dir;
use crate::core::dirs::set_cache_dir;
use crate::core::dirs::set_saves_dir;
use crate::core::dirs::shared_saves;
use crate::core::dirs::target_dir;
use crate::core::dirs::workspace;
use crate::core::i18n::localize;
use crate::core::text::project_key;
use crate::core::text::slug;
use crate::core::text::split_args;
use crate::fix::fixers::disk::free_bytes;
use crate::fix::fixers::disk::game_running_from;
use crate::gamefiles::search::search_drives;
use crate::play::presets::{self, PlayPresetPicker};
use crate::play::standalone::asks_for_save;
use crate::projects::installed::build_identity;
use crate::projects::installed::built_file;
use crate::projects::installed::channel_package;
use crate::projects::installed::mark;
use crate::projects::installed::pc_settings_marker;
use crate::projects::installed::previous_dir;
use crate::projects::installed::project_installed;
use crate::projects::links::parse_git_link;
use crate::projects::Project;
use crate::saves;
use crate::settings::saved::NOTICE_VERSION;
use crate::settings::GraphicsSettings;
use crate::settings::LaunchPreset;
use crate::settings::ProjectLaunch;
use crate::settings::Saved;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::Path;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::Mutex;

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(crate) enum Action {
    Select {
        repo: Option<String>,
    },
    RefreshProjects,
    ResetPersonalFps {
        repo: String,
    },
    SetIncludeExact60Fps {
        include: bool,
    },
    /// Settings › Privacy: whether sessions go to the portal's benchmark when they end.
    SetShareSessions {
        value: bool,
    },
    /// Every session of a project kept on this PC (bench.rs `kept`), summed up.
    BenchMine {
        repo: String,
    },
    SetGpuFilter {
        value: usize,
    },
    SetListOptions {
        show_nuked: bool,
        sort: usize,
        tier: usize,
    },
    SetSpec {
        ram_gb: Option<f64>,
        vram_gb: Option<f64>,
    },
    Report {
        repo: String,
    },
    /// Sends the report to ROME VI support on the portal, with the player's own words first.
    SendReport {
        repo: String,
        #[serde(default)]
        note: String,
    },
    /// The plain-text diagnostic summary for a bug report (report.rs).
    DiagnosticSummary {
        repo: String,
    },
    OpenLink {
        url: String,
    },
    CheckRepo {
        repo: String,
    },
    /// Install, update or reinstall.
    Install {
        repo: String,
    },
    Later {
        repo: String,
        remote: String,
    },
    /// The same job for several projects, one after another (bulk.rs).
    StartBulk {
        kind: crate::app::bulk::BulkKind,
        repos: Vec<String>,
    },
    /// Drops the projects still waiting; after the end, drops the summary.
    StopBulk,
    /// Moves a project waiting in the queue one place up (sooner) or down.
    MoveQueued {
        repo: String,
        up: bool,
    },
    /// Takes a project out of the queue before it starts.
    Unqueue {
        repo: String,
    },
    /// Play on open is done with: its countdown was cancelled, or the game was started.
    CancelAutoplay,
    /// Developer mode's own build: the game client package folder to play (online::channels::CUSTOM),
    /// or none to take it off the list. The folder itself is left as it is.
    SetCustomBuild {
        path: Option<String>,
    },
    /// Adds a project to the favourites, or takes it off.
    SetFavorite {
        repo: String,
        on: bool,
    },
    /// The first step of Play: answers what to ask before the game starts.
    Play {
        repo: String,
    },
    /// Looks up one server on the portal by its id (Join, or a `romevi://connect/<id>` link):
    /// its name, players and whether it is running, for the window to confirm.
    ServerInfo {
        id: String,
    },
    /// Starts the game into a server: the installed channel build (`repo`, else the one the
    /// player is on: selected, else played last, else the safest installed) with its address.
    JoinServer {
        id: String,
        repo: Option<String>,
    },
    /// Joins the server running on this PC (romevi/local.rs) the way [`Action::JoinServer`]
    /// joins a listed one; refused when none answers now.
    JoinLocal {
        #[serde(default)]
        repo: Option<String>,
    },
    /// Developer mode: starts the installed channel build `repo` as the plain game, without the
    /// framework, a server or the online mode, where its package offers that (features.json
    /// `single_player`): its options, settings, keys and shader cache as for Join.
    PlaySinglePlayer {
        repo: String,
    },
    /// A launch preset picked (or none: the current settings), then on to the saves.
    ConfirmPreset {
        repo: String,
        index: Option<usize>,
    },
    StartWithSave {
        repo: String,
        choice: SaveChoice,
    },
    Warm {
        repo: String,
    },
    /// A ROME VI build's shaders prepared ahead (its package's `prepare-shaders.ps1`).
    PrepareShaders {
        repo: String,
    },
    /// A ROME VI build's runtimes (`bin\runtimes.json`), each checked against its pinned SHA-256.
    Runtimes {
        repo: String,
    },
    /// Repair a ROME VI build's runtimes from their publishers: the required ones, or the
    /// component named (an optional one is installed so).
    RepairRuntimes {
        repo: String,
        #[serde(default)]
        name: Option<String>,
    },
    /// A ROME VI build's shader preparation: before each Play, and with the pipelines.
    SetProjectShaders {
        repo: String,
        before_play: bool,
        pipelines: bool,
    },
    /// Open the project's own launcher (Vesper's VesperLauncher), fetching it first if needed.
    OpenOwnLauncher {
        repo: String,
    },
    /// Check the installed build for known problems, fix what can be fixed and verify it.
    Fix {
        repo: String,
    },
    /// The player's opt-in: delete the project's shader cache and check it is empty.
    ClearShaderCache {
        repo: String,
    },
    /// Set the NVIDIA driver's shader heap for the installed larp build (`nv-profile`).
    SetShaderHeap {
        repo: String,
    },
    /// Swap the installed build with the one before the last update.
    Rollback {
        repo: String,
    },
    /// Install a version from the Changes tab's list (versions.rs).
    InstallVersion {
        repo: String,
        version: String,
    },
    /// Show the warning before an update (false: from now on, not again).
    SetUpdateWarning {
        show: bool,
    },
    /// Turns the keyboard-as-controller keys on or off (controller_keys.rs).
    SetControllerKeys {
        on: bool,
    },
    /// Turns the PS4/PS5 controller bridge on or off (pad_bridge.rs). On applies at the next
    /// Play; off takes the bridge away from every project at once.
    SetPsPads {
        on: bool,
    },
    /// Gives a controller control another key; `key` None goes back to the layer's own.
    SetControllerKey {
        control: String,
        key: Option<u16>,
    },
    /// Let AI agents help with builds (off by default; turning it on needs the "agent-access" warning first).
    SetSaveProtection {
        enabled: bool,
    },
    SetAgentAccess {
        enabled: bool,
    },
    /// Developer mode's "Run in console": one start of an installed build the way Play does it,
    /// with its command saved as a script and its output kept live (dev_run.rs).
    DevRun {
        repo: String,
    },
    /// Developer mode's test harness (harness.rs): one run of an installed build under a
    /// scenario, its verdict written to `logs/harness/`. Needs the harness on.
    HarnessRun {
        repo: String,
        scenario: String,
        /// Minutes to run instead of the scenario's timeout (a soak's length).
        #[serde(default)]
        minutes: Option<u32>,
    },
    /// The test harness scenarios a project can run, and the scenario files that were skipped.
    HarnessScenarios {
        repo: String,
    },
    /// The newest test harness verdicts (`last`, 10 by default) of a project, or of all of them.
    HarnessResults {
        #[serde(default)]
        repo: Option<String>,
        #[serde(default)]
        last: Option<usize>,
    },
    /// Opens one verdict file, by its name in `logs/harness/`.
    HarnessOpen {
        file: String,
    },
    /// Settings › Developer › Test harness: on or off.
    SetHarness {
        on: bool,
    },
    /// Developer mode: what builds need around them on this PC, and the libraries a build's
    /// program links (runtime_deps.rs). Returns the report.
    RuntimeDeps {
        #[serde(default)]
        repo: Option<String>,
    },
    /// Settings › Developer › Tools: installs a recommended or optional tool (dev_tools.rs).
    /// Only in Developer mode.
    InstallDevTool {
        id: String,
    },
    /// Settings › Developer › Tools: opens a tool's page from the catalog.
    OpenDevToolPage {
        id: String,
    },
    /// Settings › Developer › AI agents: copies the agent kit's Claude Code skill to
    /// `~/.claude/skills/romevi` (dev_kit.rs). Only in Developer mode. Returns the folder.
    InstallAgentSkill,
    /// Settings › Developer › Agent runner (agent_runner.rs): its switch, and which agent runs.
    SetAgentRunner {
        #[serde(default)]
        on: Option<bool>,
        #[serde(default)]
        agent: Option<String>,
        /// Approve every changing step without asking (the window shows the "agent-auto-approve"
        /// warning before each turn on). Needs agent access.
        #[serde(default)]
        auto_approve: Option<bool>,
    },
    /// Starts the chosen agent on a project's clone with the player's description of the
    /// problem. One run at a time; needs Developer mode, agent access and the runner on.
    AgentStart {
        repo: String,
        prompt: String,
    },
    /// Stops the agent's run: the agent and every program it started.
    AgentStop,
    /// The player's answer to a changing step the agent asked for (its MCP request).
    AgentApprove {
        id: String,
        approved: bool,
    },
    /// Settings › Developer: Developer mode and its options. Turning Developer mode on needs the
    /// "dev-mode" warning first; turning it off turns agent access off too.
    SetDeveloper {
        #[serde(default)]
        developer_mode: Option<bool>,
        #[serde(default)]
        keep_log_history: Option<bool>,
        #[serde(default)]
        verbose_builds: Option<bool>,
        #[serde(default)]
        diagnostics_builds: Option<bool>,
    },
    /// The community benchmark payload for one recorded session of a channel build (bench.rs),
    /// to show before sharing. Nothing is sent: the window sends what it showed (main.rs
    /// `bench_send`).
    BenchShare {
        repo: String,
        at: u64,
    },
    /// "Players with a card like yours" for a channel, from the published aggregate.
    BenchCommunity {
        repo: String,
    },
    /// Discord shows what the player is doing (discord.rs).
    SetDiscordPresence {
        value: bool,
    },
    /// Settings › Privacy: whether the game may record gameplay telemetry (romevi/online.rs).
    SetGameplayTelemetry {
        value: bool,
    },
    /// No question when a session ends.
    SetNeverAskShare {
        value: bool,
    },
    /// The player accepted one of the responsibility warnings (only the known ids are kept).
    Acknowledge {
        id: String,
    },
    /// The player trusts this project's author: asked once per project, before its first install.
    TrustProject {
        repo: String,
    },
    Uninstall {
        repo: String,
    },
    /// Add a build › Find builds on this PC: the builds of listed projects in `folder`
    /// (find_builds.rs), nothing changed.
    FindBuilds {
        folder: String,
    },
    /// Takes the matches the player confirmed in, where they are (find_actions.rs).
    AdoptBuilds {
        builds: Vec<crate::app::find_actions::Pick>,
    },
    /// Disk use per project and in total, for the Storage section of Settings.
    StorageScan,
    /// "Get NVIDIA's files": downloads and checks NVIDIA's Streamline files for DLSS (only on the player's press).
    GetNvidiaFiles,
    /// Sets (or clears, with none) the FSR upscaler DLL the title's FidelityFX path uses.
    SetFsrDll {
        path: Option<String>,
    },
    /// Windows builds on a Mac: the runner, and DLSS through MetalFX (runner.rs).
    SetMacRunner {
        runner: crate::play::runner::Choice,
    },
    /// Deletes a project's shader cache. Its saves and sources stay.
    ClearCache {
        repo: String,
    },
    /// Deletes the build kept for rollback, if there is one.
    ClearPrevious {
        repo: String,
    },
    Stop,
    RemoveCustom {
        repo: String,
    },
    AddRepoLink {
        link: String,
    },
    /// Adds a download link (download.rs) and installs it: `file` is the file chosen in the
    /// dialog (its manifest key or name), `name` the name the link gives.
    AddDownload {
        link: String,
        #[serde(default)]
        file: Option<String>,
        #[serde(default)]
        name: Option<String>,
    },
    ImportBuildZip {
        path: String,
    },
    DismissImportError,
    InstallTools,
    SetGameDir {
        path: String,
    },
    FindGameFiles,
    SetSettings {
        patch: SettingsPatch,
    },
    SetDefaultGraphics {
        graphics: GraphicsSettings,
    },
    SetProjectGraphics {
        repo: String,
        graphics: Option<GraphicsSettings>,
    },
    /// Keeps the game's own F1 settings for resolution, render scale and upscaler (see launcher.rs).
    SetProjectKeepGameSettings {
        repo: String,
        value: bool,
    },
    SetProjectArgs {
        repo: String,
        value: Option<String>,
    },
    /// The branch a git project is built from; `None` goes back to the feed's branch.
    SetProjectBranch {
        repo: String,
        value: Option<String>,
    },
    SetProjectSwitches {
        repo: String,
        value: Option<String>,
    },
    /// The player pressed Apply on a piece of advice: sets its one switch on the project.
    ApplyAdvice {
        repo: String,
        id: String,
    },
    /// larp's own game settings for a project (larp_settings.rs): every option and its value.
    LarpSettings {
        repo: String,
    },
    /// Sets one of larp's game settings for a project; refused while its game runs.
    SetLarpSetting {
        repo: String,
        key: String,
        value: String,
    },
    /// "Configure for my PC": the game settings that suit this PC (pc_settings.rs), against
    /// the project's settings file and console. Nothing is changed.
    LarpRecommendation {
        repo: String,
    },
    /// Makes every change of the recommendation, and sets the console it names.
    ApplyLarpRecommendation {
        repo: String,
    },
    /// A channel build's launch options (launch_options.rs): the ones its package lists.
    LaunchOptions {
        repo: String,
    },
    /// Sets one launch option of a channel build; it applies at the game's next start.
    SetLaunchOption {
        repo: String,
        key: String,
        value: String,
    },
    /// A channel build's mouse and keyboard controls (mnk_bindings.rs).
    Bindings {
        repo: String,
    },
    /// Sets the keys of one control (none: unbound).
    SetBinding {
        repo: String,
        key: String,
        keys: Vec<String>,
    },
    /// Sets one mouse or keyboard option (a sensitivity, a switch, a mode).
    SetBindingOption {
        repo: String,
        key: String,
        value: String,
    },
    /// Writes the runtime's default controls over the build's own.
    ResetBindings {
        repo: String,
    },
    /// The add-ons the player can turn on for a project, with whether each is on and
    /// whether its patches were made for this project.
    Addons {
        repo: String,
    },
    /// Turns an add-on on or off for a project. Turning on needs `confirmed`.
    AddonSet {
        repo: String,
        id: String,
        on: bool,
        #[serde(default)]
        confirmed: bool,
    },
    SetScriptOption {
        repo: String,
        option: String,
        enabled: bool,
    },
    SetProjectNotes {
        repo: String,
        notes: String,
    },
    SavePreset {
        repo: String,
        name: String,
        include_switches: bool,
    },
    ApplyPreset {
        repo: String,
        name: Option<String>,
    },
    DeletePreset {
        repo: String,
        name: String,
    },
    ImportPresetFile {
        repo: String,
        path: String,
    },
    ImportPresetText {
        repo: String,
        text: String,
    },
    ExportPreset {
        name: String,
        path: String,
    },
    PresetText {
        name: String,
    },
    DetectedPreset {
        repo: String,
    },
    ChooseInstallDir {
        path: String,
    },
    UseDefaultInstallDir,
    /// Settings: Shader cache folder. Each build keeps its own folder inside.
    ChooseCacheDir {
        path: String,
    },
    UseDefaultCacheDir,
    /// Settings: Saves folder, shared by every build.
    ChooseSavesDir {
        path: String,
    },
    UseDefaultSavesDir,
    /// The answer to "move the installed projects?": "move", "keep" or "cancel".
    ConfirmMove {
        answer: String,
    },
    Open {
        what: String,
        repo: Option<String>,
    },
    ExportLog {
        path: String,
        repo: Option<String>,
    },
    CheckUpdate,
    DownloadUpdate,
    RestartToUpdate,
    /// Swaps the launcher's window for the update screen, which downloads the update and restarts.
    UpdateNow,
    /// Leaves the update screen for the launcher's window; a download goes on in the background.
    LeaveUpdate,
    SavesList {
        repo: String,
    },
    Checkpoint {
        name: String,
        source: String,
    },
    ImportSaveZip {
        path: String,
    },
    /// Lists the slots of an Xbox connected-storage folder the player chose (save_wgs.rs).
    SaveWgsScan {
        repo: String,
        folder: String,
    },
    /// Imports those slots into the build's active save, after a backup (`at`: its time).
    SaveWgsImport {
        repo: String,
        folder: String,
        names: Vec<String>,
        at: Option<u64>,
    },
    /// Lists the saves other launchers keep, or the ones in a folder the player picked
    /// (save_transfer.rs).
    SaveTransferScan {
        repo: String,
        folder: Option<String>,
    },
    /// Copies the saves in a source's title folder into the build's active save, after a
    /// backup (`at`: its time).
    SaveTransferImport {
        repo: String,
        path: String,
        at: Option<u64>,
    },
    /// The slots of the build's active save.
    SaveSlots {
        repo: String,
    },
    /// Gives a slot of the build's active save another name, after a backup.
    SaveRename {
        repo: String,
        slot: String,
        name: String,
        at: Option<u64>,
    },
    /// The picture a slot keeps, as a `data:` address, or null.
    SavePicture {
        repo: String,
        slot: String,
    },
    SaveBackups {
        repo: String,
    },
    /// The build's own list of launch switches and those suggested for this PC
    /// (switch_guide.rs), or null when the build has none.
    SwitchGuide {
        repo: String,
    },
    SaveRestore {
        repo: String,
        id: String,
        at: Option<u64>,
    },
    /// Copies a DLL into VIctory-NVIDIA's mods folder (mods.rs), on.
    ModAdd {
        path: String,
    },
    /// Turns a mod in the mods folder on or off, by its name there (`x.dll` or `x.dll.off`).
    ModSetOn {
        entry: String,
        on: bool,
    },
    /// Deletes a mod from the mods folder, by its name there.
    ModRemove {
        entry: String,
    },
    /// ReShade (reshade.rs): looks up reshade.me's newest version and ReShade's package list,
    /// once a start, or again when `again`.
    ReshadeCheck {
        #[serde(default)]
        again: bool,
    },
    /// Installs ReShade beside a larp build's program, or updates it to the newest.
    ReshadeInstall {
        repo: String,
    },
    ReshadeSetOn {
        repo: String,
        on: bool,
    },
    /// Takes out every file the launcher put there for ReShade.
    ReshadeRemove {
        repo: String,
    },
    ReshadePackage {
        repo: String,
        name: String,
        on: bool,
    },
    ReshadeLook {
        repo: String,
        look: String,
    },
    /// The Mods tab (vice_mods.rs): Vice Mods VI installed or not, the setup offered, where the
    /// player stands with it, and the installed builds with their presets. The release list is
    /// asked for again when `refresh`.
    ViceMods {
        #[serde(default)]
        refresh: bool,
    },
    /// Downloads Vice Mods VI's setup from its own host, checks its SHA-256 and starts it. The
    /// player agreed in the window first.
    ViceModsInstall,
    /// Opens Vice Mods VI.
    ViceModsOpen,
    /// Sends a `vicemods://` link (vicemods_bridge.rs `Link`): detection, a preset, a new preset.
    ViceModsSend {
        link: crate::mods::vicemods_bridge::Link,
    },
    /// The Vice Mods VI preset `repo` plays with; None plays clean.
    ViceModsPreset {
        repo: String,
        #[serde(default)]
        preset: Option<String>,
    },
    /// Opens the folder Vice Mods VI deploys `repo`'s mods into (vicemods_bridge.rs `ModsFolder`).
    ViceModsFolder {
        repo: String,
    },
    ExportSave {
        source: String,
        path: String,
    },
    DeleteSave {
        path: String,
    },
    /// The player agreed to the legal notice.
    AcceptNotice,
    /// The window's language: a tag ("en", or an installed pack's), or none to follow the system.
    SetLanguage {
        language: Option<String>,
    },
    /// Installs the language pack at `path` (language_pack.rs) and shows the window in it.
    ImportLanguage {
        path: String,
    },
    /// Removes an installed language pack; the window follows the system's language again if
    /// it was showing it.
    RemoveLanguage {
        tag: String,
    },
    /// Writes a language pack template to `path`: `window` is the window's English messages.
    ExportLanguageTemplate {
        path: String,
        window: Value,
    },
    /// An installed pack's window messages, for the window to show it.
    LanguageWindow {
        tag: String,
    },
    /// The system's languages in order of preference (the window's `navigator.languages`).
    SetSystemLanguages {
        languages: Vec<String>,
    },
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum SaveChoice {
    Continue,
    Fresh,
    Copy { path: String },
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(crate) struct SettingsPatch {
    proxy_url: Option<String>,
    warm_before_play: Option<bool>,
    play_on_open: Option<bool>,
    warm_pipelines: Option<bool>,
    ingame_bar: Option<bool>,
    /// "Alt+F4", "Ctrl+Shift+Q" or "off" (quit_hotkey.rs).
    quit_hotkey: Option<String>,
    /// Strict handle checks in the sandbox that draws server pages; the next game start uses it.
    pages_strict_handles: Option<bool>,
    launch_args: Option<String>,
    extra_env: Option<String>,
}

/// What an action may ask of the window itself.
pub(crate) enum Outcome {
    Value(Value),
    /// The update is in place: close so the new version runs.
    Exit,
    /// Swap the launcher's window for the update screen.
    OpenUpdateScreen,
    /// Swap the update screen back for the launcher's window.
    CloseUpdateScreen,
}

impl App {
    pub(crate) fn act(&mut self, action: Action) -> Result<Outcome, String> {
        let ctx = self.ctx.clone();
        // A job writes to the install, cache and saves folders: none starts while one of their
        // drives is unplugged (an external SSD), whatever else the job checks.
        let starts_job = matches!(
            action,
            Action::Install { .. }
                | Action::StartBulk { .. }
                | Action::Play { .. }
                | Action::JoinServer { .. }
                | Action::JoinLocal { .. }
                | Action::PlaySinglePlayer { .. }
                | Action::ConfirmPreset { .. }
                | Action::StartWithSave { .. }
                | Action::Warm { .. }
                | Action::PrepareShaders { .. }
                | Action::RepairRuntimes { .. }
                | Action::Fix { .. }
                | Action::ClearShaderCache { .. }
                | Action::Rollback { .. }
                | Action::InstallVersion { .. }
                | Action::DevRun { .. }
                | Action::HarnessRun { .. }
        );
        if starts_job {
            if let Some(why) = self.settings.saved.offline_block() {
                return Err(why);
            }
        }
        let value = match action {
            Action::Select { repo } => {
                self.settings.saved.selected = repo;
                Value::Null
            }
            Action::RefreshProjects => {
                self.refresh_projects(&ctx);
                Value::Null
            }
            Action::ResetPersonalFps { repo } => {
                self.project(&repo)?;
                self.settings
                    .saved
                    .play_stats
                    .reset_fps(&project_key(&repo));
                Value::Null
            }
            Action::SetIncludeExact60Fps { include } => {
                self.settings.saved.include_exact_60_fps = include;
                Value::Null
            }
            Action::SetShareSessions { value } => {
                self.settings.saved.share_sessions = Some(value);
                Value::Null
            }
            Action::BenchMine { repo } => {
                let p = self.project(&repo)?;
                let kept = crate::bench::kept(&workspace().join("bench"), &project_key(&p.repo));
                json!(crate::bench::mine(&kept))
            }
            Action::SetGpuFilter { value } => {
                self.settings.saved.gpu_filter = value.min(2);
                Value::Null
            }
            Action::OpenLink { url } => {
                open_link(&url)?;
                Value::Null
            }
            Action::Report { repo } => {
                // Nothing is sent: the report is text, and a project's link opens GitHub's form.
                serde_json::to_value(self.problem_report(&repo)?)
                    .map_err(|error| error.to_string())?
            }
            Action::SendReport { repo, note } => {
                // Only what the player read in the window, after they pressed Send.
                let report = self.problem_report(&repo)?;
                let subject: String = report.title.chars().take(120).collect();
                let body = crate::fix::report::with_note(&note, &report.ticket);
                let (number, url) = crate::online::account::send_report(&subject, &body)?;
                serde_json::json!({ "number": number, "url": url })
            }
            Action::DiagnosticSummary { repo } => {
                // Nothing is probed here: only what the launcher already knows, and the
                // project's last job log (already scrubbed when it was written).
                let p = self.project(&repo)?;
                let system = self
                    .services
                    .system
                    .lock()
                    .unwrap()
                    .clone()
                    .unwrap_or_default();
                let (_, switches) = self.settings.saved.launch_overrides(&p.repo);
                let text =
                    crate::fix::report::diagnostic_summary(&crate::fix::report::SummaryFacts {
                        launcher_version: env!("CARGO_PKG_VERSION"),
                        project: &p.name,
                        slug: &slug(&p.repo),
                        commit: std::fs::read_to_string(built_file(&p.repo))
                            .ok()
                            .map(|commit| commit.trim().to_string())
                            .filter(|commit| !commit.is_empty()),
                        switches: &switches,
                        gpus: system.gpus.clone(),
                        ram_gb: system.ram_gb,
                        log_tail: crate::job::log::read_tail(&workspace(), &slug(&p.repo), 200),
                        private: self.private_text(),
                    });
                serde_json::to_value(text).map_err(|error| error.to_string())?
            }
            Action::SetListOptions {
                show_nuked,
                sort,
                tier,
            } => {
                self.settings.saved.show_nuked = show_nuked;
                self.settings.saved.list_sort = sort.min(5);
                self.settings.saved.list_tier = tier.min(2);
                Value::Null
            }
            Action::SetSpec { ram_gb, vram_gb } => {
                // Only plausible amounts are kept; anything else goes back to what the launcher found.
                let keep = |v: Option<f64>| v.filter(|g| g.is_finite() && *g > 0.0 && *g <= 1024.0);
                self.settings.saved.spec_ram_gb = keep(ram_gb);
                self.settings.saved.spec_vram_gb = keep(vram_gb);
                Value::Null
            }
            Action::CheckRepo { repo } => {
                let p = self.project(&repo)?;
                self.check_repo(&ctx, &p);
                Value::Null
            }
            Action::Install { repo } => {
                let p = self.project(&repo)?;
                if self
                    .jobs
                    .bulk
                    .as_ref()
                    .is_some_and(|bulk| bulk.holds(&p.repo))
                {
                    // Already waiting (or at work): pressing again changes nothing.
                    return Ok(Outcome::Value(Value::Null));
                }
                if self.should_queue(&p) {
                    install_allowed(&self.settings.saved, &p)?;
                    let kind = if self.installed_on_disk(&p) {
                        crate::app::bulk::BulkKind::Update
                    } else {
                        crate::app::bulk::BulkKind::Install
                    };
                    self.enqueue_build(p.repo, kind);
                } else {
                    self.start_install(p)?;
                }
                Value::Null
            }
            Action::Later { repo, remote } => {
                self.settings.saved.later.retain(|(r, _)| r != &repo);
                self.settings.saved.later.push((repo, remote));
                Value::Null
            }
            Action::StartBulk { kind, repos } => {
                self.start_bulk(kind, repos)?;
                Value::Null
            }
            Action::StopBulk => {
                self.stop_bulk();
                Value::Null
            }
            Action::MoveQueued { repo, up } => {
                if !self
                    .jobs
                    .bulk
                    .as_mut()
                    .is_some_and(|bulk| bulk.move_waiting(&repo, up))
                {
                    return Err(msg_str!("It is not waiting in the queue.").into());
                }
                Value::Null
            }
            Action::Unqueue { repo } => {
                if !self
                    .jobs
                    .bulk
                    .as_mut()
                    .is_some_and(|bulk| bulk.remove_waiting(&repo))
                {
                    return Err(msg_str!("It is not waiting in the queue.").into());
                }
                Value::Null
            }
            Action::CancelAutoplay => {
                self.jobs.autoplay = crate::app::autoplay::Autoplay::Off;
                Value::Null
            }
            Action::SetCustomBuild { path } => {
                let custom = crate::online::channels::CUSTOM;
                match path {
                    Some(path) => {
                        if !self.settings.saved.developer() {
                            return Err(msg_str!("Turn on Developer mode first.").into());
                        }
                        let dir = crate::online::channels::custom_package_at(Path::new(&path))?;
                        self.settings.saved.custom_build = Some(dir.display().to_string());
                        self.settings.saved.selected = Some(custom.to_owned());
                    }
                    None => {
                        self.settings.saved.custom_build = None;
                        if self.settings.saved.selected.as_deref() == Some(custom) {
                            self.settings.saved.selected = None;
                        }
                    }
                }
                // The window's short-lived answer from disk is stale now.
                self.library.installed_cache.lock().unwrap().remove(custom);
                let _ = self.custom_build();
                Value::Null
            }
            Action::SetFavorite { repo, on } => {
                self.project(&repo)?;
                mark(&mut self.settings.saved.favorites, &repo, on);
                Value::Null
            }
            Action::ServerInfo { id } => {
                let server = crate::online::servers::by_id(&id)?;
                serde_json::to_value(server).map_err(|error| error.to_string())?
            }
            Action::JoinServer { id, repo } => {
                if self.job_running().0 {
                    return Err(msg_str!("Wait for the current job to finish.").into());
                }
                let server = crate::online::servers::by_id(&id)?;
                let (Some(address), Some(port)) = (server.address.as_deref(), server.port) else {
                    return Err(msg_str!("This server is not running right now.").into());
                };
                let p = self.join_build(repo.as_deref())?;
                self.start_join(
                    p,
                    crate::play::server::OnlineServer {
                        address: format!("{address}:{port}"),
                        id: server.id.clone(),
                        world: crate::online::servers::world_of(&server.id),
                        name: server.name.clone(),
                        players: server.players,
                        max_players: server.max_players,
                        key: server.key.clone(),
                    },
                )
            }
            Action::JoinLocal { repo } => {
                self.join_local(crate::online::local::PORTS, repo.as_deref())?
            }
            Action::PlaySinglePlayer { repo } => {
                if !self.settings.saved.developer() {
                    return Err(msg_str!("Turn on Developer mode first.").into());
                }
                let p = self.project(&repo)?;
                if self.job_running().0 {
                    return Err(msg_str!("Wait for the current job to finish.").into());
                }
                if !self.single_player_offered(&p.repo) {
                    return Err(msg_str!(
                        "This build cannot start single player: update it to a newer version."
                    )
                    .into());
                }
                self.jobs.single_player = true;
                self.settings.saved.selected = Some(p.repo.clone());
                self.start(&ctx, p, Kind::Play(saves::LaunchSave::Continue));
                // A start refused (another job began meanwhile) leaves nothing behind.
                self.jobs.single_player = false;
                json!({ "next": "started" })
            }
            Action::Play { repo } => {
                let p = self.project(&repo)?;
                if self.job_running().0 {
                    return Err(msg_str!("Wait for the current job to finish.").into());
                }
                // A Vice Mods VI preset while signed out: the sign-in step, not a failed start.
                if self.vicemods_needs_sign_in(&p) {
                    return Ok(Outcome::Value(json!({ "next": "vicemods_signin" })));
                }
                let launch = self
                    .settings
                    .saved
                    .project_launch
                    .get(&project_key(&p.repo));
                match PlayPresetPicker::for_project(&p, &self.settings.saved.launch_presets, launch)
                {
                    Some(picker) => json!({ "next": "presets", "choice": picker.describe() }),
                    None => self.continue_play(&p),
                }
            }
            Action::ConfirmPreset { repo, index } => {
                let p = self.project(&repo)?;
                if self.job_running().0 {
                    return Err(msg_str!("Wait for the current job to finish.").into());
                }
                let launch = self
                    .settings
                    .saved
                    .project_launch
                    .get(&project_key(&p.repo));
                let preset =
                    PlayPresetPicker::for_project(&p, &self.settings.saved.launch_presets, launch)
                        .and_then(|picker| index.and_then(|i| picker.options.into_iter().nth(i)));
                let key = project_key(&p.repo);
                let launch = self
                    .settings
                    .saved
                    .project_launch
                    .entry(key.clone())
                    .or_default();
                if let Some(preset) = preset {
                    presets::apply_to_profile(
                        &mut self.settings.saved.launch_presets,
                        launch,
                        &key,
                        preset,
                    )
                    .map_err(|error| msg!("Could not apply the launch preset: {error}"))?;
                }
                launch.preset_choice_confirmed = true;
                self.continue_play(&p)
            }
            Action::StartWithSave { repo, choice } => {
                let p = self.project(&repo)?;
                if self.job_running().0 {
                    return Err(msg_str!("Wait for the current job to finish.").into());
                }
                // Looked at right now: the drive may have been unplugged since the last check.
                self.gamefiles.files_checked = None;
                self.check_files();
                if !self.files_ok() {
                    if self.gamefiles.unplugged {
                        return Err(msg_str!("The drive with your game files is not connected. Plug it in and press Play again.").into());
                    }
                    return Err(msg_str!("Choose the folder with your game files first.").into());
                }
                let choice = match choice {
                    SaveChoice::Continue => saves::LaunchSave::Continue,
                    SaveChoice::Fresh => saves::LaunchSave::Fresh,
                    SaveChoice::Copy { path } => saves::LaunchSave::Copy(PathBuf::from(path)),
                };
                self.start(&ctx, p, Kind::Play(choice));
                Value::Null
            }
            Action::Warm { repo } => {
                let p = self.project(&repo)?;
                self.start(&ctx, p, Kind::Warm);
                Value::Null
            }
            Action::OpenOwnLauncher { repo } => {
                let p = self.project(&repo)?;
                if self.job_running().0 {
                    return Err(msg_str!("Wait for the current job to finish.").into());
                }
                self.start(&ctx, p, Kind::OwnLauncher);
                Value::Null
            }
            Action::Rollback { repo } => {
                let p = self.project(&repo)?;
                if self.job_running().0 {
                    return Err(msg_str!("Wait for the current job to finish.").into());
                }
                if crate::build::previous::previous_commit(&previous_dir(&p.repo)).is_none() {
                    return Err(msg_str!(
                        "There is no previous build to restore for this project."
                    )
                    .into());
                }
                self.start(&ctx, p, Kind::Rollback);
                Value::Null
            }
            Action::InstallVersion { repo, version } => {
                self.install_version(&repo, &version)?;
                Value::Null
            }
            Action::SetUpdateWarning { show } => {
                self.settings.saved.skip_update_warning = !show;
                Value::Null
            }
            Action::SetControllerKeys { on } => {
                self.settings.saved.controller_keys_on = on;
                crate::game_settings::controller_keys::configure(
                    on,
                    &self.settings.saved.controller_key_bindings,
                );
                Value::Null
            }
            Action::SetPsPads { on } => {
                self.settings.saved.ps_pads_on = on;
                crate::play::pad_bridge::configure(on);
                if !on {
                    crate::play::pad_bridge::remove_placed(&crate::core::dirs::workspace(), &[]);
                }
                Value::Null
            }
            Action::SetControllerKey { control, key } => {
                if crate::game_settings::controller_keys::control(&control).is_none() {
                    return Err(format!("There is no controller control {control}."));
                }
                match key {
                    Some(key) => {
                        crate::game_settings::controller_keys::check_key(
                            &self.settings.saved.controller_key_bindings,
                            &control,
                            key,
                        )?;
                        self.settings
                            .saved
                            .controller_key_bindings
                            .insert(control, key);
                    }
                    None => {
                        self.settings.saved.controller_key_bindings.remove(&control);
                    }
                }
                crate::game_settings::controller_keys::configure(
                    self.settings.saved.controller_keys_on,
                    &self.settings.saved.controller_key_bindings,
                );
                Value::Null
            }
            Action::SetSaveProtection { enabled } => {
                self.settings.saved.save_protection = enabled;
                Value::Null
            }
            Action::SetAgentAccess { enabled } => {
                // Agents live in Developer mode: letting them in turns it on.
                if enabled {
                    if !crate::online::channels::developer_role() {
                        return Err(crate::online::channels::NEEDS_ROLE.into());
                    }
                    self.settings.saved.developer_mode = true;
                }
                self.settings.saved.agent_access = enabled;
                self.settings.saved.agent_gates_changed();
                if !enabled {
                    crate::dev::agent_runner::stop()?;
                }
                Value::Null
            }
            Action::SetAgentRunner {
                on,
                agent,
                auto_approve,
            } => {
                if !self.settings.saved.developer() {
                    return Err(msg_str!("Turn on Developer mode first.").into());
                }
                if let Some(agent) = agent {
                    if !crate::dev::agent_runner::AGENTS
                        .iter()
                        .any(|a| a.id == agent)
                    {
                        return Err(format!("There is no agent {agent}."));
                    }
                    self.settings.saved.agent_runner_agent = Some(agent);
                }
                if let Some(auto) = auto_approve {
                    if auto && !self.settings.saved.agent_access {
                        return Err(msg_str!(
                            "The agent runner needs Developer mode, agent access and its own switch on."
                        )
                        .into());
                    }
                    self.settings.saved.agent_runner_auto_approve = auto;
                    self.settings.saved.agent_gates_changed();
                }
                if let Some(on) = on {
                    self.settings.saved.agent_runner_on = on;
                    if !on {
                        crate::dev::agent_runner::stop()?;
                    }
                }
                Value::Null
            }
            Action::AgentStart { repo, prompt } => {
                self.agent_runner_allowed()?;
                self.settings.saved.agent_gates_changed();
                let p = self.project(&repo)?;
                crate::dev::agent_runner::start(crate::dev::agent_runner::Start {
                    agent: self.settings.saved.agent_runner_agent.as_deref(),
                    repo: &p.repo,
                    prompt: &prompt,
                    workspace: &workspace(),
                    clone: repo_dir(&p.repo),
                    slug: slug(&p.repo),
                    private: self.private_text(),
                    ctx: ctx.clone(),
                })?;
                Value::Null
            }
            Action::AgentStop => {
                crate::dev::agent_runner::stop()?;
                Value::Null
            }
            Action::AgentApprove { id, approved } => {
                // A no is always allowed; a yes needs everything a start needs.
                if approved {
                    self.agent_runner_allowed()?;
                }
                crate::dev::agent_runner::answer(&id, approved)?;
                Value::Null
            }
            Action::DevRun { repo } => {
                if !self.settings.saved.developer() {
                    return Err(msg_str!("Turn on Developer mode first.").into());
                }
                let p = self.project(&repo)?;
                if self.job_running().0 {
                    return Err(msg_str!("Wait for the current job to finish.").into());
                }
                self.start(&ctx, p, Kind::DevRun);
                Value::Null
            }
            Action::HarnessRun {
                repo,
                scenario,
                minutes,
            } => {
                if !self.settings.saved.developer() {
                    return Err(msg_str!("Turn on Developer mode first.").into());
                }
                if !self.settings.saved.harness_on {
                    return Err(msg_str!(
                        "Turn on the test harness first (Settings › Developer › Test harness)."
                    )
                    .into());
                }
                let p = self.project(&repo)?;
                if self.job_running().0 {
                    return Err(msg_str!("Wait for the current job to finish.").into());
                }
                let found = crate::dev::harness::scenarios(&repo_dir(&p.repo), &workspace());
                let chosen = found
                    .get(&scenario)
                    .cloned()
                    .ok_or_else(|| msg!("No test harness scenario is named {scenario}."))?;
                let chosen = match minutes {
                    Some(minutes) => crate::dev::harness::with_minutes(chosen, minutes),
                    None => chosen,
                };
                self.start(&ctx, p, Kind::Harness(Box::new(chosen)));
                Value::Null
            }
            Action::HarnessScenarios { repo } => {
                let p = self.project(&repo)?;
                let found = crate::dev::harness::scenarios(&repo_dir(&p.repo), &workspace());
                serde_json::to_value(found).map_err(|e| e.to_string())?
            }
            Action::HarnessResults { repo, last } => {
                let slug = match repo {
                    Some(repo) => Some(slug(&self.project(&repo)?.repo)),
                    None => None,
                };
                let last = last.unwrap_or(10).clamp(1, crate::dev::harness::KEEP);
                let list = crate::dev::harness::results(&workspace(), slug.as_deref(), last)
                    .into_iter()
                    .map(|(file, verdict)| {
                        let mut value = serde_json::to_value(verdict).unwrap_or(Value::Null);
                        if let Value::Object(map) = &mut value {
                            map.insert("file".into(), Value::String(file));
                        }
                        value
                    })
                    .collect();
                Value::Array(list)
            }
            Action::HarnessOpen { file } => {
                if !crate::dev::harness::is_file_name(&file) {
                    return Err(msg_str!("No such verdict.").into());
                }
                let path = crate::dev::harness::dir(&workspace()).join(&file);
                if !path.is_file() {
                    return Err(msg_str!("No such verdict.").into());
                }
                // The system's own app for JSON (Explorer, open, xdg-open take a file too).
                open_folder(&path)?;
                Value::Null
            }
            Action::SetHarness { on } => {
                self.settings.saved.harness_on = on;
                Value::Null
            }
            Action::RuntimeDeps { repo } => {
                let program = match repo {
                    Some(repo) => dev_program(&self.project(&repo)?),
                    None => None,
                };
                let report = crate::fix::runtime_deps::report(program.as_deref());
                let private = crate::fix::report::private_text(
                    &workspace(),
                    self.settings.saved.chosen_dirs(),
                );
                let text = serde_json::to_string(&report).map_err(|e| e.to_string())?;
                serde_json::from_str(&crate::fix::report::scrub(&text, &private))
                    .map_err(|e: serde_json::Error| e.to_string())?
            }
            Action::InstallDevTool { id } => {
                if !self.settings.saved.developer() {
                    return Err(msg_str!("Turn on Developer mode first.").into());
                }
                crate::dev::tools::start_install(&id, &ctx)?;
                Value::Null
            }
            Action::OpenDevToolPage { id } => {
                let page =
                    crate::dev::tools::page(&id).ok_or_else(|| msg!("Unknown tool: {id}"))?;
                open_link(page)?;
                Value::Null
            }
            Action::InstallAgentSkill => {
                if !self.settings.saved.developer() {
                    return Err(msg_str!("Turn on Developer mode first.").into());
                }
                let to = crate::dev::kit::install_skill(&workspace())?;
                Value::String(to.display().to_string())
            }
            Action::SetDeveloper {
                developer_mode,
                keep_log_history,
                verbose_builds,
                diagnostics_builds,
            } => {
                if let Some(on) = developer_mode {
                    if on && !crate::online::channels::developer_role() {
                        return Err(crate::online::channels::NEEDS_ROLE.into());
                    }
                    // The Dev channel comes and goes with it.
                    let listed = self.settings.saved.developer();
                    self.settings.saved.developer_mode = on;
                    if self.settings.saved.developer() != listed {
                        self.refresh_projects(&ctx);
                    }
                    if !on {
                        self.settings.saved.agent_access = false;
                        self.settings.saved.agent_gates_changed();
                        crate::dev::agent_runner::stop()?;
                    }
                }
                if let Some(v) = keep_log_history {
                    self.settings.saved.keep_log_history = v;
                }
                if let Some(v) = verbose_builds {
                    self.settings.saved.verbose_builds = v;
                }
                if let Some(v) = diagnostics_builds {
                    self.settings.saved.diagnostics_builds = v;
                }
                Value::Null
            }
            Action::BenchShare { repo, at } => {
                let p = self.project(&repo)?;
                let channel = crate::online::channels::of(&p.repo)
                    .ok_or(msg_str!("Only ROME VI channel builds can be shared."))?;
                let record = self
                    .settings
                    .saved
                    .play_stats
                    .sessions(&project_key(&p.repo))
                    .into_iter()
                    .find(|r| r.at == at)
                    .ok_or(msg_str!("That session is no longer recorded."))?;
                let (session, pc) = crate::bench::from_record(&record).ok_or(msg_str!(
                    "This session's build was not recorded, so it cannot be shared."
                ))?;
                let payload = crate::bench::payload(&session, &pc, channel, &self.private_text());
                // The portal's own rules: a payload it would refuse is not offered (a
                // measurement bug, not the player's doing).
                let text = serde_json::to_string(&payload).map_err(|error| error.to_string())?;
                if let Err(refusal) = crate::bench::validate_text(&text) {
                    let reason = refusal.detail;
                    return Err(msg!("This session can't be shared: {reason}."));
                }
                serde_json::to_value(crate::bench::preview(&payload))
                    .map_err(|error| error.to_string())?
            }
            Action::BenchCommunity { repo } => {
                let p = self.project(&repo)?;
                let sessions = self
                    .settings
                    .saved
                    .play_stats
                    .sessions(&project_key(&p.repo));
                let last = sessions.last();
                let wanted = crate::bench::Wanted {
                    rt: last.and_then(|r| r.cfg.rt),
                    up: last.and_then(|r| r.cfg.up.clone()),
                    fg: last.and_then(|r| r.cfg.fg),
                    run: last.and_then(|r| r.run.clone()),
                };
                let build = build_identity(&p).or_else(|| last.and_then(|r| r.b.clone()));
                let gpu = self.services.system.lock().unwrap().as_ref().and_then(|s| {
                    crate::integrations::system::main_gpu(&s.gpus).map(|g| g.name.clone())
                });
                let ctx = self.ctx.clone();
                let (aggregate, fetching) =
                    crate::bench::aggregate(&workspace().join("bench"), move || {
                        ctx.request_repaint()
                    });
                let channel = crate::online::channels::of(&p.repo).map_or("", |c| c.id());
                let mut view = crate::bench::community(
                    aggregate.as_deref(),
                    channel,
                    build.as_deref(),
                    gpu.as_deref(),
                    &wanted,
                    std::env::consts::OS,
                );
                view.fetching = fetching;
                serde_json::to_value(view).map_err(|error| error.to_string())?
            }
            Action::SetDiscordPresence { value } => {
                self.settings.saved.discord_off = !value;
                crate::integrations::discord::configure(value);
                Value::Null
            }
            Action::SetGameplayTelemetry { value } => {
                self.settings.saved.gameplay_telemetry_off = !value;
                // A game playing now hears it within seconds, on its pipe.
                crate::online::join::set_gameplay_telemetry(value);
                Value::Null
            }
            Action::SetNeverAskShare { value } => {
                self.settings.saved.never_ask_share = value;
                Value::Null
            }
            Action::Acknowledge { id } => {
                let id = known_responsibility(&id).ok_or_else(|| msg!("Unknown warning: {id}"))?;
                if !self.settings.saved.acknowledged.iter().any(|a| a == id) {
                    self.settings.saved.acknowledged.push(id.to_string());
                }
                Value::Null
            }
            Action::TrustProject { repo } => {
                let p = self.project(&repo)?;
                if !self.settings.saved.trusted.contains(&p.repo) {
                    self.settings.saved.trusted.push(p.repo);
                }
                Value::Null
            }
            Action::Fix { repo } => {
                let p = self.project(&repo)?;
                self.start(&ctx, p, Kind::Fix);
                Value::Null
            }
            Action::ClearShaderCache { repo } => {
                let p = self.project(&repo)?;
                if self.job_running().0 {
                    return Err(msg_str!("Wait for the current job to finish.").into());
                }
                self.start(&ctx, p, Kind::ClearCache);
                Value::Null
            }
            Action::SetShaderHeap { repo } => {
                let p = self.project(&repo)?;
                if self.job_running().0 {
                    return Err(msg_str!("Wait for the current job to finish.").into());
                }
                self.start(&ctx, p, Kind::ShaderHeap);
                Value::Null
            }
            Action::FindBuilds { folder } => serde_json::to_value(self.find_builds(&folder)?)
                .map_err(|error| error.to_string())?,
            Action::AdoptBuilds { builds } => {
                let adopted = self.adopt_builds(builds);
                serde_json::to_value(adopted).map_err(|error| error.to_string())?
            }
            Action::Uninstall { repo } => {
                // A program found on this PC is forgotten, never deleted.
                if self.forget_found_program(&repo) {
                    return Ok(Outcome::Value(Value::Null));
                }
                let p = self.project(&repo)?;
                self.start(&ctx, p, Kind::Uninstall);
                Value::Null
            }
            Action::StorageScan => {
                let ws = workspace();
                let projects = self.all_projects();
                let slugs: Vec<String> = projects.iter().map(|p| slug(&p.repo)).collect();
                let mut view = crate::fix::storage::scan(&ws, &cache_root(), &slugs);
                for (row, p) in view.projects.iter_mut().zip(&projects) {
                    row.repo = p.repo.clone();
                    row.label = p.name.clone();
                }
                view.free_bytes = free_bytes(&ws);
                serde_json::to_value(view).map_err(|error| error.to_string())?
            }
            Action::ClearCache { repo } => {
                let p = self.project(&repo)?;
                self.clear_folder(&p, "cache")?;
                Value::Null
            }
            Action::GetNvidiaFiles => {
                crate::play::streamline::start(
                    &self.services.streamline,
                    &ctx,
                    crate::play::streamline::default_dir(),
                );
                Value::Null
            }
            Action::SetFsrDll { path } => {
                let path = path.map(|p| p.trim().to_string()).filter(|p| !p.is_empty());
                if let Some(path) = &path {
                    let file = std::path::Path::new(path);
                    if !file.is_file() {
                        return Err(msg!("The upscaler DLL {path} is not a file."));
                    }
                    if !file
                        .extension()
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("dll"))
                    {
                        return Err(msg_str!("The upscaler must be a .dll file.").into());
                    }
                }
                self.settings.saved.fsr_dll = path;
                Value::Null
            }
            Action::SetMacRunner { runner } => {
                self.settings.saved.mac_runner = runner;
                crate::play::runner::apply(&self.settings.saved.mac_runner);
                Value::Null
            }
            Action::ClearPrevious { repo } => {
                let p = self.project(&repo)?;
                self.clear_folder(&p, "previous")?;
                Value::Null
            }
            Action::Stop => {
                self.stop_job();
                Value::Null
            }
            Action::RemoveCustom { repo } => {
                if self
                    .jobs
                    .builds
                    .get(&repo)
                    .is_some_and(|job| job.lock().unwrap().state.running)
                {
                    return Err(msg_str!("Wait for the current job to finish.").into());
                }
                self.jobs.builds.0.remove(&ProjectBuilds::key(&repo));
                crate::play::pad_bridge::remove_placed(
                    &crate::core::dirs::workspace(),
                    &crate::build::uninstall::pad_bridge_roots(&repo),
                );
                self.settings.saved.custom.retain(|q| q.repo != repo);
                mark(&mut self.settings.saved.favorites, &repo, false);
                if self.settings.saved.selected.as_deref() == Some(repo.as_str()) {
                    self.settings.saved.selected = None;
                }
                Value::Null
            }
            // Only builds of the listed projects, already on this PC, can be added outside Developer mode.
            Action::AddRepoLink { link } => {
                if !self.settings.saved.developer() {
                    return Err(msg_str!("Adding your own build needs Developer mode.").into());
                }
                let parsed = parse_git_link(&link).ok_or(msg_str!(
                    "Enter an HTTPS, HTTP, SSH or Git clone link without a password in it."
                ))?;
                let repo = parsed.repo.clone();
                self.add_custom(repo.clone(), parsed.branch);
                json!(repo)
            }
            Action::AddDownload { link, file, name } => {
                if !self.settings.saved.developer() {
                    return Err(msg_str!("Adding your own build needs Developer mode.").into());
                }
                let repo = crate::net::download::checked(&link)?.to_string();
                if self.jobs.job.lock().unwrap().state.running {
                    return Err(msg_str!("Wait for the current job to finish.").into());
                }
                self.add_custom(repo.clone(), None);
                if let Some(added) = self.settings.saved.custom.first_mut() {
                    added.download = Some(file.unwrap_or_default());
                    let name: String = name
                        .unwrap_or_default()
                        .chars()
                        .filter(|c| !c.is_control())
                        .take(80)
                        .collect();
                    if !name.trim().is_empty() {
                        added.name = name.trim().to_owned();
                    }
                }
                let p = self.project(&repo)?;
                self.start(&ctx, p, Kind::Install);
                json!(repo)
            }
            Action::ImportBuildZip { path } => {
                if !self.settings.saved.developer() {
                    return Err(msg_str!("Adding your own build needs Developer mode.").into());
                }
                self.import_build_zip(&ctx, PathBuf::from(path));
                Value::Null
            }
            Action::DismissImportError => {
                self.jobs.job.lock().unwrap().set_import_error(None);
                Value::Null
            }
            Action::InstallTools => {
                self.start_tools(&ctx);
                Value::Null
            }
            Action::SetGameDir { path } => {
                self.settings.saved.game_dir = path;
                self.gamefiles.files.clear();
                Value::Null
            }
            Action::FindGameFiles => {
                self.gamefiles.find_error = None;
                *self.gamefiles.finding.lock().unwrap() = Some(None);
                let (slot, notify) = (self.gamefiles.finding.clone(), ctx.clone());
                std::thread::spawn(move || {
                    let r = search_drives();
                    *slot.lock().unwrap() = Some(Some(r));
                    notify.request_repaint();
                });
                Value::Null
            }
            Action::SetSettings { patch } => {
                if let Some(value) = patch.proxy_url {
                    let value = value.trim();
                    if !value.is_empty() && !crate::net::proxy::valid(value) {
                        return Err(msg_str!("Enter an HTTP proxy URL with a host and port, such as http://127.0.0.1:7890, without credentials.").into());
                    }
                    self.settings.saved.proxy_url = value.to_string();
                }
                if let Some(v) = patch.warm_before_play {
                    self.settings.saved.warm_before_play = v;
                }
                if let Some(v) = patch.play_on_open {
                    self.settings.saved.play_on_open = v;
                }
                if let Some(v) = patch.warm_pipelines {
                    self.settings.saved.warm_pipelines = v;
                }
                if let Some(v) = patch.ingame_bar {
                    self.settings.saved.ingame_bar = v;
                }
                if let Some(v) = patch.quit_hotkey {
                    let Some(keys) = crate::play::quit_hotkey::Setting::from_text(&v) else {
                        return Err(msg_str!("Those keys can't close the game. Use a function key, or a key with Ctrl or Alt.").into());
                    };
                    self.settings.saved.quit_hotkey = keys;
                    // A game running now follows the new keys.
                    crate::play::quit_hotkey::set_current(keys);
                }
                if let Some(v) = patch.pages_strict_handles {
                    self.settings.saved.pages_strict_handles_off = !v;
                }
                if let Some(v) = patch.launch_args {
                    self.settings.saved.launch_args = v;
                }
                if let Some(v) = patch.extra_env {
                    self.settings.saved.extra_env = v;
                }
                Value::Null
            }
            Action::SetDefaultGraphics { graphics } => {
                self.settings.saved.set_default_graphics(graphics);
                Value::Null
            }
            Action::SetProjectGraphics { repo, graphics } => {
                self.launch_mut(&repo).graphics = graphics;
                self.tidy_launch(&repo);
                Value::Null
            }
            Action::SetProjectBranch { repo, value } => {
                let value = value.map(|v| v.trim().to_owned()).filter(|v| !v.is_empty());
                if let Some(branch) = &value {
                    if !crate::core::text::valid_branch(branch) {
                        return Err(msg_str!("That is not a branch name.").into());
                    }
                }
                self.settings.saved.branches.retain(|(saved, _)| {
                    crate::core::text::project_key(saved) != crate::core::text::project_key(&repo)
                });
                if let Some(branch) = value {
                    self.settings.saved.branches.push((repo, branch));
                }
                Value::Null
            }
            Action::SetProjectKeepGameSettings { repo, value } => {
                self.launch_mut(&repo).keep_game_settings = value;
                self.tidy_launch(&repo);
                Value::Null
            }
            Action::SetProjectShaders {
                repo,
                before_play,
                pipelines,
            } => {
                let launch = self.launch_mut(&repo);
                launch.prepare_shaders = before_play;
                launch.prepare_pipelines = pipelines;
                self.tidy_launch(&repo);
                Value::Null
            }
            Action::PrepareShaders { repo } => {
                let p = self.project(&repo)?;
                if self
                    .package_features(&p.repo)
                    .is_none_or(|f| !f.prepare_shaders)
                {
                    return Err(msg_str!(
                        "This build cannot prepare its shaders ahead: update it to a newer version."
                    )
                    .to_owned());
                }
                if self.larp_game_running(&repo) {
                    return Err(msg_str!(
                        "Close the game first: it uses the shaders being prepared."
                    )
                    .to_owned());
                }
                self.start(&ctx, p, Kind::PrepareShaders);
                Value::Null
            }
            Action::Runtimes { repo } => serde_json::to_value(self.runtimes_view(&repo)?)
                .map_err(|error| error.to_string())?,
            Action::RepairRuntimes { repo, name } => {
                let p = self.project(&repo)?;
                if !p.is_channel() {
                    return Err(msg_str!(
                        "This build does not list its runtimes. Fix and verify checks its files."
                    )
                    .to_owned());
                }
                if self.larp_game_running(&repo) {
                    return Err(
                        msg_str!("Close the game first: it has the runtimes' files open.")
                            .to_owned(),
                    );
                }
                if self.job_running().0 {
                    return Err(msg_str!("Wait for the current job to finish.").into());
                }
                self.start(&ctx, p, Kind::Runtimes(name));
                Value::Null
            }
            Action::SetProjectArgs { repo, value } => {
                self.launch_mut(&repo).args = value;
                self.tidy_launch(&repo);
                Value::Null
            }
            Action::ApplyAdvice { repo, id } => {
                self.apply_advice(&repo, &id)?;
                Value::Null
            }
            Action::SetProjectSwitches { repo, value } => {
                let launch = self.launch_mut(&repo);
                if value.is_none() {
                    launch.script_options = None;
                }
                launch.switches = value;
                self.tidy_launch(&repo);
                Value::Null
            }
            Action::LarpSettings { repo } => json!(self.larp_settings(&repo)?),
            Action::SetLarpSetting { repo, key, value } => {
                json!(self.set_larp_setting(&repo, &key, &value)?)
            }
            Action::LarpRecommendation { repo } => json!(self.larp_recommendation(&repo)?),
            Action::ApplyLarpRecommendation { repo } => {
                json!(self.apply_larp_recommendation(&repo)?)
            }
            Action::LaunchOptions { repo } => json!(self.launch_options(&repo)?),
            Action::Bindings { repo } => json!(self.bindings(&repo)?),
            Action::SetBinding { repo, key, keys } => json!(self
                .change_bindings(&repo, |text| crate::game_settings::bindings::set_keys(
                    text, &key, &keys
                ))?),
            Action::SetBindingOption { repo, key, value } => json!(self
                .change_bindings(&repo, |text| crate::game_settings::bindings::set_option(
                    text, &key, &value
                ))?),
            Action::ResetBindings { repo } => {
                json!(self.change_bindings(&repo, |_| Ok(
                    crate::game_settings::bindings::DEFAULT_TEXT.to_owned()
                ))?)
            }
            Action::SetLaunchOption { repo, key, value } => {
                json!(self.set_launch_option(&repo, &key, &value)?)
            }
            Action::Addons { repo } => json!(self.addons_for(&repo)?),
            Action::AddonSet {
                repo,
                id,
                on,
                confirmed,
            } => {
                self.set_addon(&repo, &id, on, confirmed)?;
                Value::Null
            }
            Action::SetScriptOption {
                repo,
                option,
                enabled,
            } => {
                use crate::play::script_preset::{set_enabled, HOOKS, PROBE_RAYS, RAY_TRACING};
                let global = self.settings.saved.extra_env.clone();
                let launch = self.launch_mut(&repo);
                let options = launch.script_options.unwrap_or_default();
                let mut switches = launch.switches.clone().unwrap_or(global);
                match option.as_str() {
                    "ray_tracing" => {
                        set_enabled(&mut switches, RAY_TRACING, enabled);
                        if enabled && options.probe_rays {
                            set_enabled(&mut switches, PROBE_RAYS, false);
                        }
                    }
                    "probe_rays" => set_enabled(&mut switches, PROBE_RAYS, enabled),
                    "hooks" => set_enabled(&mut switches, HOOKS, enabled),
                    _ => return Err(msg!("Unknown switch {option}.")),
                }
                launch.switches = Some(switches);
                Value::Null
            }
            Action::SetProjectNotes { repo, notes } => {
                self.launch_mut(&repo).notes = notes;
                self.tidy_launch(&repo);
                Value::Null
            }
            Action::SavePreset {
                repo,
                name,
                include_switches,
            } => {
                let p = self.project(&repo)?;
                let standalone = p.runs_standalone();
                let key = project_key(&repo);
                let (global_args, global_switches) = (
                    self.settings.saved.launch_args.clone(),
                    self.settings.saved.extra_env.clone(),
                );
                let launch = self.settings.saved.project_launch.get(&key);
                let inherited_args = if standalone {
                    String::new()
                } else {
                    global_args
                };
                let include_switches = include_switches && !standalone;
                let preset = LaunchPreset {
                    name: name.trim().to_owned(),
                    args: launch
                        .and_then(|l| l.args.clone())
                        .unwrap_or(inherited_args),
                    switches: include_switches.then(|| {
                        launch
                            .and_then(|l| l.switches.clone())
                            .unwrap_or(global_switches)
                    }),
                    script_options: if include_switches {
                        launch.and_then(|l| l.script_options)
                    } else {
                        None
                    },
                    projects: vec![key],
                    repo_script: None,
                };
                let index = presets::store(&mut self.settings.saved.launch_presets, preset)?;
                json!(self.settings.saved.launch_presets[index].name)
            }
            Action::ApplyPreset { repo, name } => {
                let p = self.project(&repo)?;
                let preset = match name {
                    Some(name) => self
                        .settings
                        .saved
                        .launch_presets
                        .iter()
                        .find(|x| x.name == name)
                        .cloned(),
                    None => presets::detected_preset(&p),
                }
                .ok_or(msg_str!("That preset is gone."))?;
                let key = project_key(&repo);
                let launch = self
                    .settings
                    .saved
                    .project_launch
                    .entry(key.clone())
                    .or_default();
                let applied = presets::apply_to_profile(
                    &mut self.settings.saved.launch_presets,
                    launch,
                    &key,
                    preset,
                )?;
                json!(applied)
            }
            Action::DeletePreset { repo, name } => {
                self.settings
                    .saved
                    .launch_presets
                    .retain(|preset| preset.name != name);
                if let Some(launch) = self
                    .settings
                    .saved
                    .project_launch
                    .get_mut(&project_key(&repo))
                {
                    if launch.selected_preset.as_deref() == Some(&name) {
                        launch.selected_preset = None;
                    }
                }
                Value::Null
            }
            Action::ImportPresetFile { repo, path } => {
                let imported = presets::import_file(Path::new(&path));
                json!(self.accept_import(&repo, imported)?)
            }
            Action::ImportPresetText { repo, text } => {
                let imported = presets::decode(&text);
                json!(self.accept_import(&repo, imported)?)
            }
            Action::ExportPreset { name, path } => {
                let preset = self
                    .settings
                    .saved
                    .launch_presets
                    .iter()
                    .find(|p| p.name == name)
                    .ok_or(msg_str!("That preset is gone."))?;
                let json = presets::encode(preset)?;
                std::fs::write(&path, json)
                    .map_err(|error| msg!("Could not export the preset: {error}"))?;
                Value::Null
            }
            Action::PresetText { name } => {
                let preset = self
                    .settings
                    .saved
                    .launch_presets
                    .iter()
                    .find(|p| p.name == name)
                    .ok_or(msg_str!("That preset is gone."))?;
                json!(presets::encode(preset)?)
            }
            Action::DetectedPreset { repo } => {
                let p = self.project(&repo)?;
                let key = project_key(&repo);
                let detected = (!p.runs_standalone())
                    .then(|| presets::detected_preset(&p))
                    .flatten()
                    .filter(|candidate| {
                        !self.settings.saved.launch_presets.iter().any(|saved| {
                            saved.repo_script == candidate.repo_script
                                && saved.projects.contains(&key)
                        })
                    });
                json!(detected.map(|d| d.name))
            }
            Action::ChooseInstallDir { path } => {
                if self.job_running().0 {
                    return Err(msg_str!("Wait for the current job to finish.").into());
                }
                self.choose_install_dir(PathBuf::from(path).join(brand::FOLDER));
                Value::Null
            }
            Action::UseDefaultInstallDir => {
                self.choose_install_dir(default_workspace());
                Value::Null
            }
            Action::ChooseCacheDir { path } => {
                refuse_while_job(self.job_running().0)?;
                self.settings.saved.cache_dir = path.trim().to_string();
                set_cache_dir(&self.settings.saved.cache_dir);
                Value::Null
            }
            Action::UseDefaultCacheDir => {
                refuse_while_job(self.job_running().0)?;
                self.settings.saved.cache_dir.clear();
                set_cache_dir("");
                Value::Null
            }
            Action::ChooseSavesDir { path } => {
                refuse_while_job(self.job_running().0)?;
                self.settings.saved.saves_dir = path.trim().to_string();
                set_saves_dir(&self.settings.saved.saves_dir);
                Value::Null
            }
            Action::UseDefaultSavesDir => {
                refuse_while_job(self.job_running().0)?;
                self.settings.saved.saves_dir.clear();
                set_saves_dir("");
                Value::Null
            }
            Action::ConfirmMove { answer } => {
                if self.job_running().0 {
                    return Err(msg_str!("Wait for the current job to finish.").into());
                }
                if let Some((old, new)) = self.settings.pending_move.take() {
                    match answer.as_str() {
                        "move" => {
                            self.apply_install_dir(&new);
                            self.start_move(&ctx, old, new);
                        }
                        "keep" => self.apply_install_dir(&new),
                        _ => {}
                    }
                }
                Value::Null
            }
            Action::Open { what, repo } => {
                let path = match (what.as_str(), repo.as_deref()) {
                    ("project_folder", Some(repo)) => {
                        let p = self.project(repo)?;
                        p.local_exe
                            .as_deref()
                            .and_then(|exe| Path::new(exe).parent())
                            .map_or_else(|| repo_dir(&p.repo), Path::to_path_buf)
                    }
                    // The save dialog: where this build's active save is (the build's own data
                    // folder for one found on this PC), worked out here, never taken from the window.
                    ("build_saves", Some(repo)) => {
                        let p = self.project(repo)?;
                        let data = project_data(&p.repo);
                        saves::active_save_folder(&data)
                            .filter(|folder| folder.is_dir())
                            .unwrap_or(data)
                    }
                    // The System page: a ROME VI build's runtimes, in its package's bin folder.
                    ("runtimes", Some(repo)) => {
                        let p = self.project(repo)?;
                        channel_package(&p.repo)
                            .filter(|_| p.is_channel())
                            .map(|package| package.join("bin"))
                            .ok_or(msg_str!(
                                "This build's files are incomplete: press Fix and verify, or install it again."
                            ))?
                    }
                    ("backgrounds", _) => crate::settings::backgrounds::folder(),
                    ("workspace", _) => workspace(),
                    // Settings › Developer: the job logs, their history and the agent tool's record.
                    ("logs", _) => workspace().join("logs"),
                    ("agent_kit", _) => crate::dev::kit::folder(&workspace()),
                    ("dev_runs", _) => workspace().join("logs").join("devrun"),
                    ("harness", _) => crate::dev::harness::dir(&workspace()),
                    ("cache", _) => cache_root(),
                    ("saves", _) => shared_saves().unwrap_or_else(|| workspace().join("data")),
                    ("mods", _) => crate::mods::folder().ok_or(NO_MODS)?,
                    // The game's own mouse and keyboard keys: its file is shown where it is.
                    ("bindings", _) => {
                        let home = crate::mods::victory_home().ok_or(NO_MODS)?;
                        let file = home.join("bindings.ini");
                        if file.is_file() {
                            reveal(&file)?;
                            return Ok(Outcome::Value(Value::Null));
                        }
                        home
                    }
                    ("update", _) => match &self.services.updater.state {
                        crate::selfupdate::State::Downloaded(update) => update
                            .path
                            .parent()
                            .map(Path::to_path_buf)
                            .ok_or(msg_str!("No update folder."))?,
                        _ => return Err(msg_str!("No update has been downloaded.").into()),
                    },
                    _ => return Err(msg!("Nothing to open for {what}.")),
                };
                let _ = std::fs::create_dir_all(&path);
                // A build's folder opens with its program selected where the
                // system can (Finder); everything else opens the folder itself.
                match repo.as_deref().and_then(|repo| self.project(repo).ok()) {
                    Some(p) if what == "project_folder" => match p.local_exe.as_deref() {
                        Some(exe) if Path::new(exe).is_file() => reveal(Path::new(exe))?,
                        _ => open_folder(&path)?,
                    },
                    _ => open_folder(&path)?,
                }
                Value::Null
            }
            Action::ExportLog { path, repo } => {
                std::fs::write(&path, self.whole_log(repo.as_deref()))
                    .map_err(|error| msg!("Could not export the log: {error}"))?;
                Value::Null
            }
            Action::CheckUpdate => {
                self.services.updater.check(&ctx);
                Value::Null
            }
            Action::DownloadUpdate => {
                if crate::selfupdate::INSTALLS_UPDATES {
                    self.services.updater.download(&ctx);
                }
                Value::Null
            }
            // Linux, and a development build, update from the portal's Downloads page
            // (crate::selfupdate::INSTALLS_UPDATES).
            Action::UpdateNow if !crate::selfupdate::INSTALLS_UPDATES => {
                crate::platform::open_url(crate::selfupdate::RELEASES)?;
                Value::Null
            }
            Action::UpdateNow => {
                match &self.services.updater.state {
                    crate::selfupdate::State::Available(_)
                    | crate::selfupdate::State::Failed(_)
                    | crate::selfupdate::State::Limited(_)
                        if self.services.updater.release.is_some() =>
                    {
                        self.services.updater.download(&ctx)
                    }
                    crate::selfupdate::State::Downloading
                    | crate::selfupdate::State::Downloaded(_) => {}
                    _ => return Err(msg_str!("No update is ready.").into()),
                }
                return Ok(Outcome::OpenUpdateScreen);
            }
            Action::LeaveUpdate => return Ok(Outcome::CloseUpdateScreen),
            Action::RestartToUpdate => {
                if self.job_running().0 {
                    return Err(msg_str!("Wait for the current job to finish first.").into());
                }
                let crate::selfupdate::State::Downloaded(update) = &self.services.updater.state
                else {
                    return Err(msg_str!("No update is ready.").into());
                };
                match crate::selfupdate::restart_with(update) {
                    Ok(()) => return Ok(Outcome::Exit),
                    Err(error) => {
                        self.services.updater.restart_error = Some(error.clone());
                        return Err(error);
                    }
                }
            }
            Action::SavesList { repo } => {
                let p = self.project(&repo)?;
                saves_list(&p)
            }
            Action::Checkpoint { name, source } => {
                let root = workspace().join("checkpoints");
                saves::checkpoint(&root, &name, Path::new(&source))
                    .map_err(|error| msg!("Could not save the checkpoint: {error}"))?;
                Value::Null
            }
            Action::ImportSaveZip { path } => {
                let root = workspace().join("checkpoints");
                let (name, _) = crate::saves::zip::import(&root, Path::new(&path))
                    .map_err(|error| msg!("Could not import the save: {error}"))?;
                json!(name)
            }
            Action::SaveWgsScan { repo, folder } => {
                let p = self.project(&repo)?;
                crate::saves::import::scan(&p.repo, Path::new(&folder))?
            }
            Action::SaveWgsImport {
                repo,
                folder,
                names,
                at,
            } => {
                let p = self.project(&repo)?;
                refuse_while_job(self.job_running().0)?;
                crate::saves::import::import(&p.repo, Path::new(&folder), &names, at)?
            }
            Action::SaveTransferScan { repo, folder } => {
                let p = self.project(&repo)?;
                crate::saves::import::transfer_scan(&p.repo, folder.as_deref().map(Path::new))?
            }
            Action::SaveTransferImport { repo, path, at } => {
                let p = self.project(&repo)?;
                refuse_while_job(self.job_running().0)?;
                crate::saves::import::transfer_import(&p.repo, Path::new(&path), at)?
            }
            Action::SaveSlots { repo } => {
                let p = self.project(&repo)?;
                crate::saves::import::slots(&p.repo)?
            }
            Action::SaveRename {
                repo,
                slot,
                name,
                at,
            } => {
                let p = self.project(&repo)?;
                refuse_while_job(self.job_running().0)?;
                crate::saves::import::rename(&p.repo, &slot, &name, at)?
            }
            Action::SavePicture { repo, slot } => {
                let p = self.project(&repo)?;
                crate::saves::import::picture(&p.repo, &slot)?
            }
            Action::SaveBackups { repo } => {
                let p = self.project(&repo)?;
                crate::saves::import::backups(&p.repo)
            }
            Action::SwitchGuide { repo } => {
                let p = self.project(&repo)?;
                let vram_gb = self.settings.saved.spec_vram_gb.or_else(|| {
                    self.services
                        .system
                        .lock()
                        .unwrap()
                        .as_ref()
                        .and_then(|system| crate::integrations::system::main_gpu(&system.gpus))
                        .and_then(|gpu| gpu.vram_gb)
                });
                let roots = [repo_dir(&p.repo), target_dir(&p.repo)];
                json!(crate::play::switch_guide::for_build(&roots, vram_gb))
            }
            Action::SaveRestore { repo, id, at } => {
                let p = self.project(&repo)?;
                refuse_while_job(self.job_running().0)?;
                crate::saves::import::restore(&p.repo, &id, at)?
            }
            Action::ModAdd { path } => {
                let folder = crate::mods::folder().ok_or(NO_MODS)?;
                json!(crate::mods::add(&folder, Path::new(&path))?)
            }
            Action::ModSetOn { entry, on } => {
                let folder = crate::mods::folder().ok_or(NO_MODS)?;
                crate::mods::set_on(&folder, &entry, on)?;
                Value::Null
            }
            Action::ModRemove { entry } => {
                let folder = crate::mods::folder().ok_or(NO_MODS)?;
                crate::mods::remove(&folder, &entry)?;
                Value::Null
            }
            Action::ReshadeCheck { again } => {
                self.reshade_check(again);
                Value::Null
            }
            Action::ReshadeInstall { repo } => {
                self.reshade_install(&repo)?;
                Value::Null
            }
            Action::ReshadeSetOn { repo, on } => {
                self.reshade_set_on(&repo, on)?;
                Value::Null
            }
            Action::ReshadeRemove { repo } => {
                self.reshade_remove(&repo)?;
                Value::Null
            }
            Action::ReshadePackage { repo, name, on } => {
                self.reshade_set_package(&repo, &name, on)?;
                Value::Null
            }
            Action::ReshadeLook { repo, look } => {
                self.reshade_set_look(&repo, &look)?;
                Value::Null
            }
            Action::ViceMods { refresh } => {
                let ctx = self.ctx.clone();
                let status = crate::mods::vicemods_status::cached();
                let builds = self.vicemods_build_views(status.as_deref());
                let view =
                    crate::mods::vice_mods::view(refresh, builds, status.as_deref(), move || {
                        ctx.request_repaint()
                    });
                serde_json::to_value(view).map_err(|error| error.to_string())?
            }
            Action::ViceModsInstall => {
                let ctx = self.ctx.clone();
                crate::mods::vice_mods::install(
                    &workspace().join("downloads").join("vice-mods"),
                    move || ctx.request_repaint(),
                )?;
                Value::Null
            }
            Action::ViceModsOpen => {
                crate::mods::vice_mods::open_app()?;
                Value::Null
            }
            Action::ViceModsSend { link } => {
                self.send_vicemods_link(&link)?;
                Value::Null
            }
            Action::ViceModsPreset { repo, preset } => {
                self.set_vicemods_preset(&repo, preset)?;
                Value::Null
            }
            Action::ViceModsFolder { repo } => {
                let path = self.vicemods_folder(&repo)?;
                open_folder(&path)?;
                Value::Null
            }
            Action::ExportSave { source, path } => {
                let destination = PathBuf::from(path);
                let destination = if destination.extension().is_none() {
                    destination.with_extension("zip")
                } else {
                    destination
                };
                crate::saves::zip::export(Path::new(&source), &destination)
                    .map_err(|error| msg!("Could not export the save: {error}"))?;
                json!(destination.display().to_string())
            }
            Action::AcceptNotice => {
                self.settings.saved.notice_accepted = NOTICE_VERSION;
                Value::Null
            }
            Action::SetLanguage { language } => {
                if let Some(tag) = &language {
                    let tag = if tag.trim().eq_ignore_ascii_case(crate::core::i18n::ENGLISH) {
                        crate::core::i18n::ENGLISH.to_owned()
                    } else {
                        crate::core::i18n::pack::installed(tag)
                            .ok_or_else(|| msg!("Unknown language: {tag}"))?
                            .tag
                            .clone()
                    };
                    self.settings.saved.language = Some(tag);
                } else {
                    self.settings.saved.language = None;
                }
                self.apply_language();
                Value::Null
            }
            Action::ImportLanguage { path } => {
                let tag = crate::core::i18n::pack::install(Path::new(&path))?;
                self.settings.saved.language = Some(tag.clone());
                self.apply_language();
                json!(tag)
            }
            Action::RemoveLanguage { tag } => {
                crate::core::i18n::pack::remove(&tag)?;
                if self
                    .settings
                    .saved
                    .language
                    .as_deref()
                    .is_some_and(|chosen| chosen.eq_ignore_ascii_case(&tag))
                {
                    self.settings.saved.language = None;
                }
                self.apply_language();
                Value::Null
            }
            Action::ExportLanguageTemplate { path, window } => {
                let mut destination = PathBuf::from(path);
                if destination.extension().is_none() {
                    destination.set_extension("json");
                }
                let file = crate::core::i18n::pack::template(window);
                let bytes = serde_json::to_vec_pretty(&file).expect("a pack serializes");
                std::fs::write(&destination, bytes)
                    .map_err(|error| msg!("Could not save the language template: {error}"))?;
                json!(destination.display().to_string())
            }
            Action::LanguageWindow { tag } => crate::core::i18n::pack::installed(&tag)
                .ok_or_else(|| msg!("Unknown language: {tag}"))?
                .window
                .clone(),
            Action::SetSystemLanguages { languages } => {
                self.settings.system_languages = languages.into_iter().take(16).collect();
                self.apply_language();
                Value::Null
            }
            Action::DeleteSave { path } => {
                saves::delete_save(&workspace(), shared_saves().as_deref(), Path::new(&path))
                    .map_err(|error| msg!("Could not delete the save: {error}"))?;
                Value::Null
            }
        };
        ctx.request_repaint();
        Ok(Outcome::Value(value))
    }

    /// Shows the window in the player's language: their choice, else the system's.
    pub(crate) fn apply_language(&self) {
        crate::core::i18n::set_current(crate::core::i18n::resolve(
            self.settings.saved.language.as_deref(),
            &self.settings.system_languages,
        ));
    }

    /// Deletes `p`'s folder under the workspace's `part` folder (`cache` or `previous`).
    /// Saves (`data`) and sources are never touched.
    fn clear_folder(&self, p: &Project, part: &str) -> Result<(), String> {
        if self.job_running().0 {
            return Err(msg_str!("Wait until the current job finishes.").into());
        }
        // The shader cache can be in a folder of its own (Settings: Shader cache folder).
        let root = if part == "cache" {
            cache_root()
        } else {
            workspace().join(part)
        };
        let dir = root.join(slug(&p.repo));
        let inside = if part == "cache" {
            crate::play::shader_cache::is_inside(&root, &dir)
        } else {
            crate::fix::storage::may_clear(&workspace(), &dir)
        };
        if !inside {
            return Err(msg_str!("That folder is outside the install folder.").into());
        }
        if !dir.exists() {
            return Ok(());
        }
        remove_tree_forcibly(&dir, &|_: String| {})
            .map_err(|error| msg!("Could not clear it: {error}"))
    }

    /// The project with this repo, listed or added.
    /// Text that must not leave the PC in a report: the user's name and folders.
    /// The agent runner may start or go on: Developer mode, agent access and its own switch.
    fn agent_runner_allowed(&self) -> Result<(), String> {
        if self.settings.saved.developer()
            && self.settings.saved.agent_access
            && self.settings.saved.agent_runner_on
        {
            Ok(())
        } else {
            Err(msg_str!(
                "The agent runner needs Developer mode, agent access and its own switch on."
            )
            .into())
        }
    }

    pub(crate) fn private_text(&self) -> Vec<String> {
        crate::fix::report::private_text(&workspace(), self.settings.saved.chosen_dirs())
    }

    /// The problem report for `repo`'s last job, with names and folders removed.
    fn problem_report(&self, repo: &str) -> Result<crate::fix::report::Report, String> {
        let p = self.project(repo)?;
        let (stage, log) = self
            .project_job(repo)
            .map(|job| {
                let job = job.lock().unwrap();
                (job.state.stage.clone(), job.state.log.clone())
            })
            .unwrap_or_default();
        let system = self
            .services
            .system
            .lock()
            .unwrap()
            .clone()
            .unwrap_or_default();
        Ok(crate::fix::report::make(&crate::fix::report::Facts {
            project: &p.name,
            repo: &p.repo,
            stage: &stage,
            log: &log,
            gpus: system.gpus.iter().map(|g| g.name.clone()).collect(),
            cpu: system.cpu.clone(),
            ram_gb: system.ram_gb,
            private: self.private_text(),
        }))
    }

    pub(crate) fn project(&self, repo: &str) -> Result<Project, String> {
        self.all_projects()
            .into_iter()
            .find(|p| p.repo == repo)
            .ok_or_else(|| msg_str!("That project is no longer in the list.").to_owned())
    }

    /// Where larp keeps its game settings for a project: for a channel build, in its package
    /// (`<package>\preferences`, which its launch.ps1 gives the game); else in the data folder
    /// it is given (`LARP_DATA_DIR`, the active save profile), as `profile_command` gives it.
    fn larp_settings_file(&self, repo: &str) -> Result<PathBuf, String> {
        let p = self.project(repo)?;
        if p.is_channel() {
            return channel_package(&p.repo)
                .map(|package| crate::game_settings::larp::package_file(&package))
                .ok_or_else(|| {
                    msg_str!("Install this build first: its game settings are in its folder.")
                        .to_owned()
                });
        }
        saves::active_data(&project_data(&p.repo))
            .map(|data| data.join(crate::game_settings::larp::FILE))
            .map_err(|error| msg!("Could not find the game's settings: {error}"))
    }

    /// The PC the recommendation goes by: as detected, with the player's own RAM and video
    /// memory where they gave them.
    fn pc_for_settings(&self) -> crate::game_settings::pc::Pc {
        let system = self.services.system.lock().unwrap().clone();
        crate::game_settings::pc::Pc::of(
            system.as_ref(),
            self.settings.saved.spec_ram_gb,
            self.settings.saved.spec_vram_gb,
        )
    }

    /// "Configure for my PC" for a project: what would change, and why.
    fn larp_recommendation(&self, repo: &str) -> Result<RecommendationView, String> {
        let path = self.larp_settings_file(repo)?;
        let text = std::fs::read_to_string(&path).ok();
        let rec = crate::game_settings::pc::recommend(
            &self.pc_for_settings(),
            text.as_deref().unwrap_or(""),
        );
        let series_s_now = self.settings.saved.graphics_for(repo).series_s;
        Ok(RecommendationView {
            exists: text.is_some(),
            console_change: rec.series_s.is_some_and(|s| s != series_s_now),
            series_s_now,
            rec,
        })
    }

    /// What a channel build's package says its runtime can do (package_features.rs); None for
    /// another build, one not installed, or a package made before the file.
    pub(crate) fn package_features(
        &self,
        repo: &str,
    ) -> Option<crate::game_settings::package_features::Features> {
        let p = self.project(repo).ok()?;
        if !p.is_channel() {
            return None;
        }
        crate::game_settings::package_features::read(&channel_package(&p.repo)?)
    }

    /// Developer mode's "Launch single-player" for `repo`: an installed channel build whose
    /// package starts the plain game (features.json `single_player`).
    pub(crate) fn single_player_offered(&self, repo: &str) -> bool {
        self.settings.saved.developer()
            && self
                .package_features(repo)
                .is_some_and(|features| features.single_player)
    }

    /// Whether the project's runtime applies a change of its settings file while it runs.
    fn settings_live(&self, repo: &str) -> bool {
        self.package_features(repo)
            .is_some_and(|features| features.settings_live)
    }

    /// Makes the recommendation's changes to the project's settings file and console.
    fn apply_larp_recommendation(
        &mut self,
        repo: &str,
    ) -> Result<crate::game_settings::larp::View, String> {
        let live = self.settings_live(repo);
        let running = self.larp_game_running(repo);
        refuse_while_playing(running, live)?;

        let path = self.larp_settings_file(repo)?;
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Err(msg_str!(
                    "The game's settings appear after its first start. Play once, then change them here."
                )
                .into())
            }
            Err(error) => return Err(msg!("Could not read the game's settings: {error}")),
        };
        let rec = crate::game_settings::pc::recommend(&self.pc_for_settings(), &text);
        let changed = crate::game_settings::pc::apply(&text, &rec);
        if changed != text {
            crate::game_settings::larp::write(&path, &changed)
                .map_err(|error| msg!("Could not save the game's settings: {error}"))?;
        }
        if let Some(series_s) = rec.series_s {
            let mut graphics = self.settings.saved.graphics_for(repo);
            if graphics.series_s != series_s {
                graphics.series_s = series_s;
                self.launch_mut(repo).graphics = Some(graphics);
                self.tidy_launch(repo);
            }
        }
        let marker = pc_settings_marker(repo);
        if let Some(dir) = marker.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(marker, "");
        Ok(settings_view(&path, Some(&changed), running, live))
    }

    /// Before a channel build's Play: when its game settings file exists with every option still
    /// at `default` and the launcher has not set it up before, sets it up for this PC, as
    /// "Configure for my PC" does. The line for the job's log, when it did something.
    pub(crate) fn auto_configure(&mut self, p: &Project) -> Option<String> {
        if !p.is_channel() {
            return None;
        }
        let path = crate::game_settings::larp::package_file(&channel_package(&p.repo)?);
        if pc_settings_marker(&p.repo).exists() {
            return None;
        }
        let text = std::fs::read_to_string(path).ok()?;
        if !crate::game_settings::pc::untouched(&text) {
            return None;
        }
        Some(match self.apply_larp_recommendation(&p.repo) {
            Ok(_) => "Set the game's settings up for this PC (Graphics, Game settings shows them)."
                .to_owned(),
            Err(error) => format!("Could not set the game's settings up for this PC: {error}"),
        })
    }

    /// Whether a project's game runs: its job plays, or a program runs from its folders.
    fn larp_game_running(&self, repo: &str) -> bool {
        self.project_job(repo).is_some_and(|job| {
            let job = job.lock().unwrap();
            job.state.running && job.state.stage == "Playing"
        }) || game_running_from(&slug(repo))
    }

    /// larp's game settings for a project, as the Graphics tab shows them.
    fn larp_settings(&self, repo: &str) -> Result<crate::game_settings::larp::View, String> {
        let path = self.larp_settings_file(repo)?;
        let live = self.package_features(repo).is_some_and(|f| f.settings_live);
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => Some(text),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => return Err(msg!("Could not read the game's settings: {error}")),
        };
        Ok(settings_view(
            &path,
            text.as_deref(),
            self.larp_game_running(repo),
            live,
        ))
    }

    /// Sets one of larp's game settings for a project, keeping the rest of its file as it is.
    /// Refused while the game runs, unless its runtime applies changes live: larp's own menu
    /// saves the file as it read it at start.
    fn set_larp_setting(
        &self,
        repo: &str,
        key: &str,
        value: &str,
    ) -> Result<crate::game_settings::larp::View, String> {
        let live = self.settings_live(repo);
        let running = self.larp_game_running(repo);
        refuse_while_playing(running, live)?;

        let path = self.larp_settings_file(repo)?;
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Err(msg_str!(
                    "The game's settings appear after its first start. Play once, then change them here."
                )
                .into())
            }
            Err(error) => return Err(msg!("Could not read the game's settings: {error}")),
        };
        let changed =
            crate::game_settings::larp::change(&text, key, value, live).map_err(|_| {
                msg_str!("That is not a value larp offers for this setting.").to_owned()
            })?;
        crate::game_settings::larp::write(&path, &changed)
            .map_err(|error| msg!("Could not save the game's settings: {error}"))?;
        Ok(settings_view(&path, Some(&changed), running, live))
    }

    /// A ROME VI build's runtimes, as the System page shows them: each component of its
    /// package's `runtimes.json`, its files checked against their pinned SHA-256. `listed` is
    /// false for a package without the list (an older build).
    fn runtimes_view(&self, repo: &str) -> Result<RuntimesView, String> {
        let p = self.project(repo)?;
        let running = self.larp_game_running(repo);
        let listed = p
            .is_channel()
            .then(|| channel_package(&p.repo))
            .flatten()
            .and_then(|package| crate::play::channel::channel_runtimes(&package));
        Ok(match listed {
            Some((bin, manifest)) => RuntimesView {
                listed: true,
                running,
                components: crate::online::client_runtimes::check(&bin, &manifest.runtimes),
            },
            None => RuntimesView {
                listed: false,
                running,
                components: Vec::new(),
            },
        })
    }

    /// A channel build's launch options, as its Game settings show them: none for another build
    /// or a package that lists none (one made before `features.json`).
    fn launch_options(&self, repo: &str) -> Result<LaunchOptionsView, String> {
        let p = self.project(repo)?;
        let running = self.larp_game_running(repo);
        let Some(package) = p.is_channel().then(|| channel_package(&p.repo)).flatten() else {
            return Ok(LaunchOptionsView {
                running,
                prepare_shaders: false,
                ray_reconstruction: None,
                options: Vec::new(),
            });
        };
        let features = crate::game_settings::package_features::read(&package);
        let text =
            std::fs::read_to_string(crate::play::options::path(&package)).unwrap_or_default();
        let started = running
            .then(|| {
                std::fs::read_to_string(crate::play::options::started_file(&project_state(&p.repo)))
                    .ok()
            })
            .flatten();
        // DLSS Ray Reconstruction, an optional runtime: whether its files are there (the System
        // page checks them; here only the Upscaling row's line).
        let ray_reconstruction =
            crate::play::channel::channel_runtimes(&package).and_then(|(bin, manifest)| {
                let files: Vec<_> = manifest
                    .runtimes
                    .iter()
                    .filter(|r| r.name == "DLSSRR")
                    .collect();
                (!files.is_empty()).then(|| files.iter().all(|r| bin.join(&r.path).is_file()))
            });
        Ok(LaunchOptionsView {
            running,
            prepare_shaders: features.as_ref().is_some_and(|f| f.prepare_shaders),
            ray_reconstruction,
            options: crate::play::options::view(&text, features.as_ref(), started.as_deref()),
        })
    }

    /// Sets one launch option of a channel build (its package's `options.ini`), keeping the
    /// rest of the file as it is. Allowed while the game runs: the file is read at each start.
    fn set_launch_option(
        &self,
        repo: &str,
        key: &str,
        value: &str,
    ) -> Result<LaunchOptionsView, String> {
        let p = self.project(repo)?;
        let package = p
            .is_channel()
            .then(|| channel_package(&p.repo))
            .flatten()
            .ok_or_else(|| {
                msg_str!("Install this build first: its launch options are in its folder.")
                    .to_owned()
            })?;
        let features = crate::game_settings::package_features::read(&package);
        let path = crate::play::options::path(&package);
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(error) => return Err(msg!("Could not read the build's launch options: {error}")),
        };
        let changed = crate::play::options::change(&text, features.as_ref(), key, value).map_err(
            |refused| match refused {
                crate::play::options::Refused::NotOffered => {
                    msg_str!("This build does not take that option.").to_owned()
                }
                crate::play::options::Refused::UnknownValue => {
                    msg_str!("That is not a value this build takes for this option.").to_owned()
                }
            },
        )?;
        if changed != text {
            crate::game_settings::larp::write(&path, &changed)
                .map_err(|error| msg!("Could not save the build's launch options: {error}"))?;
        }
        self.launch_options(repo)
    }

    /// A channel build's package and its controls file, or why it has none.
    fn bindings_file(&self, repo: &str) -> Result<(PathBuf, bool, bool), String> {
        let p = self.project(repo)?;
        let package = p
            .is_channel()
            .then(|| channel_package(&p.repo))
            .flatten()
            .ok_or_else(|| {
                msg_str!("Install this build first: its controls are in its folder.").to_owned()
            })?;
        let live =
            crate::game_settings::package_features::read(&package).is_some_and(|f| f.bindings_live);
        Ok((
            crate::game_settings::bindings::path(&package),
            self.larp_game_running(repo),
            live,
        ))
    }

    /// A channel build's mouse and keyboard controls, as its Game settings show them.
    fn bindings(&self, repo: &str) -> Result<crate::game_settings::bindings::View, String> {
        let (path, running, live) = self.bindings_file(repo)?;
        let text = std::fs::read_to_string(&path).ok();
        Ok(crate::game_settings::bindings::view(
            text.as_deref(),
            running,
            live,
        ))
    }

    /// Changes a channel build's controls file (the runtime's defaults when it has none yet),
    /// keeping every line the change does not touch. Refused while a runtime that does not
    /// apply changes runs: it would save its own keys over them.
    fn change_bindings(
        &self,
        repo: &str,
        change: impl FnOnce(&str) -> Result<String, crate::game_settings::bindings::Refused>,
    ) -> Result<crate::game_settings::bindings::View, String> {
        let (path, running, live) = self.bindings_file(repo)?;
        if running && !live {
            return Err(msg_str!(
                "Close the game first: it reads its controls when it starts, and may save its own over this change."
            )
            .to_owned());
        }
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => Some(text),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => return Err(msg!("Could not read the build's controls: {error}")),
        };
        let base = text
            .as_deref()
            .unwrap_or(crate::game_settings::bindings::DEFAULT_TEXT);
        let changed = change(base).map_err(|refused| match refused {
            crate::game_settings::bindings::Refused::UnknownName => {
                msg_str!("This build's game has no such control.").to_owned()
            }
            crate::game_settings::bindings::Refused::UnknownValue => {
                msg_str!("The game cannot read that key or value.").to_owned()
            }
        })?;
        if text.as_deref() != Some(changed.as_str()) {
            crate::game_settings::larp::write(&path, &changed)
                .map_err(|error| msg!("Could not save the build's controls: {error}"))?;
        }
        Ok(crate::game_settings::bindings::view(
            Some(&changed),
            running,
            live,
        ))
    }

    /// The add-ons for a project, as the Launch tab lists them. The shipped add-ons' texts
    /// are translated; a player's own manifest shows as its author wrote it.
    fn addons_for(&self, repo: &str) -> Result<Vec<AddonView>, String> {
        let p = self.project(repo)?;
        let dir = repo_dir(&p.repo);
        let launch = self.settings.saved.project_launch.get(&project_key(repo));
        let (catalog, _) = crate::mods::addons::catalog(&workspace().join("add-ons"));
        Ok(catalog
            .into_iter()
            .map(|addon| AddonView {
                on: launch.is_some_and(|launch| launch.addons.contains_key(&addon.id)),
                fits: crate::mods::addons::fits(&dir, &addon),
                name: localize(&addon.name),
                summary: localize(&addon.summary),
                warning: localize(&addon.warning),
                source: addon.source.repo.clone(),
                source_url: crate::mods::addons::source_page(&addon, None),
                guide_url: addon
                    .guide
                    .as_deref()
                    .and_then(|guide| crate::mods::addons::source_page(&addon, Some(guide))),
                base: addon.patches.as_ref().and_then(|p| p.base.clone()),
                switches: addon
                    .switches
                    .iter()
                    .map(|(key, value)| format!("{key}={value}"))
                    .collect(),
                id: addon.id,
            })
            .collect())
    }

    /// Turns an add-on on or off for a project (addons.rs). Turning on runs the add-on's
    /// patches on the project's code, so it needs the player's confirmation.
    fn set_addon(&mut self, repo: &str, id: &str, on: bool, confirmed: bool) -> Result<(), String> {
        if self.job_running().0 {
            return Err(msg_str!("Wait for the current job to finish.").into());
        }
        let p = self.project(repo)?;
        let dir = repo_dir(&p.repo);
        let key = project_key(repo);
        let turned_on = self
            .settings
            .saved
            .project_launch
            .get(&key)
            .is_some_and(|launch| launch.addons.contains_key(id));
        if on {
            if turned_on {
                return Ok(());
            }
            let (catalog, _) = crate::mods::addons::catalog(&workspace().join("add-ons"));
            let addon = catalog
                .into_iter()
                .find(|a| a.id == id)
                .ok_or_else(|| msg!("There is no add-on {id}."))?;
            if !confirmed {
                let warning = &addon.warning;
                return Err(msg!("{warning} Confirm to turn it on."));
            }
            if !dir.join(".git").is_dir() {
                return Err(msg_str!("Install the project first.").into());
            }
            let source = crate::mods::addons::fetch_source(
                &addon,
                &workspace().join("add-on-sources").join(id),
            )?;
            let mut applied = crate::mods::addons::apply(&dir, &addon, &source)?;
            // Remember what the player had, so turning the add-on off gives it back.
            let switches = self.effective_switches(repo);
            let args = self.effective_args(repo);
            let words: Vec<&str> = args.split_whitespace().collect();
            applied.added_args = addon
                .args
                .iter()
                .filter(|arg| !words.contains(&arg.as_str()))
                .cloned()
                .collect();
            applied.prior = addon
                .switches
                .keys()
                .map(|key| {
                    (
                        key.clone(),
                        crate::mods::addons::switch_value(&switches, key),
                    )
                })
                .collect();
            let new_switches = crate::mods::addons::with_switches(&switches, &addon.switches, true);
            let new_args = crate::mods::addons::with_args(&args, &applied.added_args, true);
            let launch = self.launch_mut(repo);
            launch.switches = Some(new_switches);
            if !applied.added_args.is_empty() {
                launch.args = Some(new_args);
            }
            launch.addons.insert(id.to_string(), applied);
        } else {
            if !turned_on {
                return Ok(());
            }
            let applied = self
                .launch_mut(repo)
                .addons
                .get(id)
                .cloned()
                .unwrap_or_default();
            crate::mods::addons::remove(&dir, &applied)?;
            let switches = self.effective_switches(repo);
            let args = self.effective_args(repo);
            let new_switches = crate::mods::addons::restore_switches(&switches, &applied.prior);
            let new_args = crate::mods::addons::with_args(&args, &applied.added_args, false);
            let launch = self.launch_mut(repo);
            launch.switches = Some(new_switches);
            if !applied.added_args.is_empty() {
                launch.args = Some(new_args);
            }
            launch.addons.remove(id);
            self.tidy_launch(repo);
        }
        Ok(())
    }

    /// What the launcher knows about this PC, for advice (unknown when it has not looked yet).
    pub(crate) fn hardware(&self) -> crate::fix::known_problems::Hardware {
        self.services
            .system
            .lock()
            .unwrap()
            .as_ref()
            .map(|system| crate::fix::known_problems::Hardware::from_system(system, cfg!(windows)))
            .unwrap_or_default()
    }

    /// Sets one advice switch on the project. Only that switch changes; the advice must still
    /// apply to this PC and the project, and no job may be running.
    fn apply_advice(&mut self, repo: &str, id: &str) -> Result<(), String> {
        refuse_while_job(self.job_running().0)?;
        self.project(repo)?;
        let manifest = crate::fix::known_problems::shipped()?;
        let effective = self.effective_switches(repo);
        let entry =
            crate::fix::known_problems::advice_for(&manifest, repo, &self.hardware(), &effective)
                .into_iter()
                .find(|entry| entry.id == id)
                .ok_or_else(|| msg!("That setting does not apply to this PC any more."))?;
        let Some(advice) = &entry.advice else {
            return Err(msg!("That setting does not apply to this PC any more."));
        };
        let text = with_advice_switch(&effective, &advice.switch)?;
        self.launch_mut(repo).switches = Some(text);
        Ok(())
    }

    /// The switches a project launches with: its own, else the shared ones.
    fn effective_switches(&self, repo: &str) -> String {
        self.settings
            .saved
            .project_launch
            .get(&project_key(repo))
            .and_then(|launch| launch.switches.clone())
            .unwrap_or_else(|| self.settings.saved.extra_env.clone())
    }

    /// The launch arguments a project uses: its own, else the shared ones.
    fn effective_args(&self, repo: &str) -> String {
        self.settings
            .saved
            .project_launch
            .get(&project_key(repo))
            .and_then(|launch| launch.args.clone())
            .unwrap_or_else(|| self.settings.saved.launch_args.clone())
    }

    fn launch_mut(&mut self, repo: &str) -> &mut ProjectLaunch {
        self.settings
            .saved
            .project_launch
            .entry(project_key(repo))
            .or_default()
    }

    /// A project's settings that hold nothing are dropped, so it follows the global ones.
    fn tidy_launch(&mut self, repo: &str) {
        let key = project_key(repo);
        if self
            .settings
            .saved
            .project_launch
            .get(&key)
            .is_some_and(|launch| {
                launch.args.is_none()
                    && launch.switches.is_none()
                    && launch.graphics.is_none()
                    && launch.notes.is_empty()
                    && launch.addons.is_empty()
                    && !launch.keep_game_settings
                    && !launch.prepare_shaders
                    && !launch.prepare_pipelines
                    && !launch.has_confirmed_preset()
            })
        {
            self.settings.saved.project_launch.remove(&key);
        }
    }

    /// After the preset question: a standalone program starts; a game build asks for a save first.
    fn continue_play(&mut self, p: &Project) -> Value {
        let program_args = self
            .settings
            .saved
            .project_launch
            .get(&project_key(&p.repo))
            .and_then(|launch| launch.args.as_deref())
            .map(split_args)
            .unwrap_or_default();
        if !asks_for_save(p, &program_args) {
            let ctx = self.ctx.clone();
            self.start(&ctx, p.clone(), Kind::Play(saves::LaunchSave::Continue));
            json!({ "next": "started" })
        } else {
            json!({ "next": "saves" })
        }
    }

    fn accept_import(
        &mut self,
        repo: &str,
        imported: Result<LaunchPreset, String>,
    ) -> Result<String, String> {
        let mut preset = imported?;
        preset.projects = vec![project_key(repo)];
        preset.repo_script = None;
        let index = presets::store(&mut self.settings.saved.launch_presets, preset)?;
        Ok(self.settings.saved.launch_presets[index].name.clone())
    }

    /// Whether Install or Update of `p` waits in the queue instead of starting now (#334):
    /// while a queue runs, or while another project compiles. A project that downloads a
    /// ready-made program compiles nothing, so it starts beside the builds when nothing
    /// else (a game, a warm-up) runs.
    pub(crate) fn should_queue(&self, p: &Project) -> bool {
        if !self.jobs.job.lock().unwrap().state.running && !may_compile(p) {
            return false;
        }
        if self
            .jobs
            .bulk
            .as_ref()
            .is_some_and(crate::app::bulk::Bulk::running)
        {
            return true;
        }
        let key = ProjectBuilds::key(&p.repo);
        self.jobs.builds.0.iter().any(|(other, job)| {
            other != &key && {
                let job = job.lock().unwrap();
                job.state.running
                    && job
                        .state
                        .repo
                        .as_deref()
                        .and_then(|repo| self.project(repo).ok())
                        .is_none_or(|other| may_compile(&other))
            }
        })
    }

    /// Starts `p` into `server`: Join's last step, for a listed server and one on this PC.
    fn start_join(&mut self, p: Project, server: crate::play::server::OnlineServer) -> Value {
        self.jobs.join = Some(server);
        self.settings.saved.selected = Some(p.repo.clone());
        let ctx = self.ctx.clone();
        self.start(&ctx, p, Kind::Play(saves::LaunchSave::Continue));
        // A start refused (another job began meanwhile) leaves nothing behind.
        self.jobs.join = None;
        json!({ "next": "started" })
    }

    /// Join for the server on this PC: the first of `ports` that answers now, asked again here
    /// rather than trusted from the window.
    pub(crate) fn join_local(
        &mut self,
        ports: &[u16],
        repo: Option<&str>,
    ) -> Result<Value, String> {
        if self.job_running().0 {
            return Err(msg_str!("Wait for the current job to finish.").into());
        }
        let server = crate::online::local::find(ports).ok_or(msg_str!(
            "No ROME VI server is running on this PC right now. Start it, then press Join again."
        ))?;
        let p = self.join_build(repo)?;
        Ok(self.start_join(p, local_online(server)))
    }

    /// The channel build Join starts: the one asked for, else the one the player is on (see
    /// [`join_channel`]).
    fn join_build(&self, repo: Option<&str>) -> Result<Project, String> {
        if let Some(repo) = repo {
            let p = self.project(repo)?;
            if !p.is_channel() || !project_installed(&p.repo) {
                return Err(msg_str!("Install that build first, on the Builds page.").into());
            }
            return Ok(p);
        }
        let developer = self.settings.saved.developer();
        // Developer mode's own build is one of them, once chosen.
        let installed: Vec<(String, Option<u64>)> = crate::online::channels::listed(developer)
            .into_iter()
            .map(crate::online::channels::repo)
            .chain(self.custom_build().map(|p| p.repo))
            .filter(|repo| project_installed(repo))
            .map(|repo| {
                let ran = crate::app::autoplay::last_run(&repo);
                (repo, ran)
            })
            .collect();
        join_channel(self.settings.saved.selected.as_deref(), &installed).map_or_else(
            || {
                Err(
                    msg_str!("Install ROME VI first: open Builds, pick Release and press Install.")
                        .into(),
                )
            },
            |repo| self.project(&repo),
        )
    }

    pub(crate) fn start_install(&mut self, p: Project) -> Result<(), String> {
        install_allowed(&self.settings.saved, &p)?;
        if self.jobs.job.lock().unwrap().state.running
            || self
                .jobs
                .builds
                .get(&p.repo)
                .is_some_and(|job| job.lock().unwrap().state.running)
        {
            return Err(msg_str!("Wait for the current job to finish.").into());
        }
        let ctx = self.ctx.clone();
        self.start(&ctx, p, Kind::Install);
        Ok(())
    }

    /// Ends the running warm-up (its process and the workers it started).
    fn stop_job(&self) {
        stop_play(&self.jobs.job);
    }

    /// Puts a repo added by link at the top of the list and picks it.
    fn add_custom(&mut self, repo: String, branch: Option<String>) {
        // A link to one folder of a repo is named after that folder.
        let name = repo
            .rsplit_once('#')
            .map_or(repo.as_str(), |(_, folder)| folder)
            .split('/')
            .next_back()
            .unwrap_or(&repo)
            .trim_end_matches(".git")
            .to_string();
        self.settings.saved.custom.retain(|p| p.repo != repo);
        self.settings.saved.custom.insert(
            0,
            Project {
                name,
                repo: repo.clone(),
                branch,
                gpu: Vec::new(),
                fps: None,
                render: None,
                verified: false,
                summary: String::new(),
                custom: true,
                local_exe: None,
                archive_exe: None,
                download: None,
                highlights: Vec::new(),
                blockers: Vec::new(),
                listing: Default::default(),
            },
        );
        self.settings.saved.selected = Some(repo);
    }
}

/// Where the game goes for a server on this PC: its own id and world, never a portal id's.
fn local_online(server: crate::online::local::LocalServer) -> crate::play::server::OnlineServer {
    crate::play::server::OnlineServer {
        address: server.address,
        id: server.id,
        world: server.world,
        name: server.name,
        players: server.players,
        max_players: server.capacity,
        key: None,
    }
}

/// The channel Join starts when the window names none: the build the player is on. That is the
/// one selected in the library when it is an installed channel; else the channel played last;
/// else the safest one installed (Release first). `installed` are the installed channels, safest
/// first, with when each last ran.
fn join_channel(selected: Option<&str>, installed: &[(String, Option<u64>)]) -> Option<String> {
    selected
        .and_then(|repo| installed.iter().find(|(r, _)| r == repo))
        .or_else(|| {
            installed
                .iter()
                .filter(|(_, ran)| ran.is_some())
                .max_by_key(|(_, ran)| *ran)
        })
        .or(installed.first())
        .map(|(repo, _)| repo.clone())
}

#[cfg(test)]
mod join_local_tests {
    use super::*;
    use crate::core::notify::Ctx;

    #[test]
    fn join_local_refuses_when_no_server_answers() {
        let free = std::net::TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let mut app = App::without_background(Ctx::new(|| {}), Saved::default());
        let error = app.join_local(&[free], None).unwrap_err();
        assert!(
            error.starts_with("No ROME VI server is running on this PC"),
            "{error}"
        );
        assert!(app.jobs.join.is_none());
    }

    #[test]
    fn a_local_server_has_its_own_world_and_no_portal_id() {
        let key = "8f3a4c1d2e5b6a7980f1e2d3c4b5a69788f9e0d1c2b3a4958677889900aabbcc";
        let world = crate::online::local::world_of_key(key);
        let server = local_online(crate::online::local::LocalServer {
            id: crate::online::local::local_id(&world),
            address: "127.0.0.1:46060".into(),
            port: 46060,
            name: "Mine".into(),
            mode: "free-roam".into(),
            players: 0,
            capacity: 8,
            page: None,
            world: world.clone(),
            claimed: None,
        });
        assert_eq!(server.address, "127.0.0.1:46060");
        assert_eq!(server.world, world);
        assert_eq!(server.max_players, 8);
        // No telemetry token, Discord party or page link for it.
        assert_eq!(server.portal_id(), "");
        // A listed server keeps its portal id.
        let listed = crate::play::server::OnlineServer {
            id: "0193b3f2-7c1a-7d2e-9f00-1234567890ab".into(),
            ..server
        };
        assert_eq!(listed.portal_id(), "0193b3f2-7c1a-7d2e-9f00-1234567890ab");
    }

    #[test]
    fn a_local_server_with_a_portal_id_joins_as_that_server() {
        let id = "0193b3f2-7c1a-7d2e-9f00-1234567890ab";
        let key = "8f3a4c1d2e5b6a7980f1e2d3c4b5a69788f9e0d1c2b3a4958677889900aabbcc";
        let world = crate::online::local::world_of_key(key);
        let server = local_online(crate::online::local::with_page(
            crate::online::local::LocalServer {
                id: crate::online::local::local_id(&world),
                address: "127.0.0.1:46060".into(),
                port: 46060,
                name: "Mine".into(),
                mode: "free-roam".into(),
                players: 1,
                capacity: 8,
                page: None,
                world,
                claimed: Some(id.into()),
            },
            None,
        ));
        // Its saves, telemetry token and Discord party are the listed server's; the game still
        // goes to this PC.
        assert_eq!(server.portal_id(), id);
        assert_eq!(server.world, crate::online::servers::world_of(id));
        assert_eq!(server.address, "127.0.0.1:46060");
    }
}

#[cfg(test)]
mod join_channel_tests {
    use super::join_channel;

    fn list(items: &[(&str, Option<u64>)]) -> Vec<(String, Option<u64>)> {
        items.iter().map(|(r, t)| (r.to_string(), *t)).collect()
    }

    #[test]
    fn join_uses_the_build_the_player_is_on() {
        let both = list(&[("romevi://release", Some(9)), ("romevi://dev", Some(5))]);
        // Dev picked in the library: Dev, even though Release ran later.
        assert_eq!(
            join_channel(Some("romevi://dev"), &both).as_deref(),
            Some("romevi://dev")
        );
        // Nothing (or not a channel, or one not installed) picked: the one played last.
        let dev_last = list(&[("romevi://release", Some(5)), ("romevi://dev", Some(9))]);
        assert_eq!(
            join_channel(None, &dev_last).as_deref(),
            Some("romevi://dev")
        );
        assert_eq!(
            join_channel(Some("owner/custom"), &dev_last).as_deref(),
            Some("romevi://dev")
        );
        assert_eq!(
            join_channel(Some("romevi://beta"), &dev_last).as_deref(),
            Some("romevi://dev")
        );
        // Nothing known: the safest installed, Release first.
        let never = list(&[("romevi://release", None), ("romevi://dev", None)]);
        assert_eq!(
            join_channel(None, &never).as_deref(),
            Some("romevi://release")
        );
        let only_dev = list(&[("romevi://dev", None)]);
        assert_eq!(
            join_channel(None, &only_dev).as_deref(),
            Some("romevi://dev")
        );
        assert_eq!(join_channel(Some("romevi://dev"), &[]), None);
    }
}

/// The responsibility warnings the player can accept. Anything else is refused.
const RESPONSIBILITY_IDS: [&str; 5] = [
    "import-repo",
    "agent-access",
    "agent-patch",
    "dev-mode",
    "agent-auto-approve",
];

/// The id as the fixed list spells it, or None for an unknown id.
fn known_responsibility(id: &str) -> Option<&'static str> {
    RESPONSIBILITY_IDS
        .iter()
        .copied()
        .find(|known| *known == id)
}

/// Opens an https link in the player's browser. Only plain https links are accepted, and no shell
/// is involved: the link is passed to Explorer as one argument.
fn open_link(url: &str) -> Result<(), String> {
    if !plain_link(url) {
        return Err(msg_str!("Only https links can be opened from the launcher.").into());
    }
    crate::platform::open_url(url)
}

/// A link the launcher opens: https, at most 2048 characters, no spaces or control characters.
fn plain_link(url: &str) -> bool {
    url.len() <= 2048
        && url.starts_with("https://")
        && url.len() > "https://".len()
        && !url.chars().any(|c| c.is_control() || c.is_whitespace())
}

#[cfg(test)]
mod open_link_tests {
    use super::plain_link;

    #[test]
    fn only_plain_https_links_open() {
        assert!(plain_link("https://vicemods6.com/mods/maksim-mods/menyoo"));
        assert!(plain_link("https://github.com/boykopovar/AnyPS5"));
        assert!(!plain_link("http://example.com"));
        assert!(!plain_link("https://"));
        assert!(!plain_link("https://a b"));
        assert!(!plain_link("https://a\tb"));
        assert!(!plain_link("file:///C:/Windows"));
        assert!(!plain_link("vicemods://play"));
        assert!(!plain_link(&format!("https://{}", "a".repeat(2048))));
    }
}

/// VIctory-NVIDIA loads its mods with LoadLibrary: there is a mods folder on Windows only.
const NO_MODS: &str = msg_str!("Mods are loaded on Windows only: this PC has no mods folder.");

fn open_folder(path: &Path) -> Result<(), String> {
    crate::platform::open_folder(path)
}

fn reveal(path: &Path) -> Result<(), String> {
    crate::platform::reveal(path)
}

/// The saves a project can start from: this build's, other builds' and the favourites.
fn saves_list(project: &Project) -> Value {
    let ws = workspace();
    // Builds' own saves stay in `<workspace>\data`; with a shared saves folder this
    // build plays from that one, and the builds' own saves are offered to copy from.
    let data = ws.join("data");
    let project_data = project_data(&project.repo);
    let checkpoint_root = ws.join("checkpoints");
    let current = saves::save_folder(&project_data);
    // The details, and the titles the launcher makes itself, in the player's language.
    // Other builds' and checkpoints' names are shown as they are.
    // Where each choice plays from, said in the dialog: the active save's folder for Continue,
    // the folder new save profiles go in for Start fresh, the copy's own folder for a copy.
    let continue_folder = saves::active_save_folder(&project_data);
    let fresh_folder = project_data.join("profiles");
    let option =
        |title: String, detail: &str, kind: &str, path: Option<&Path>, source: Option<&Path>| {
            let folder = match kind {
                "continue" => continue_folder.clone(),
                "fresh" => Some(fresh_folder.clone()),
                _ => path.or(source).map(Path::to_path_buf),
            };
            json!({
                "title": title,
                "detail": localize(detail),
                "kind": kind,
                "path": path.map(|p| p.display().to_string()),
                "source": source.map(|p| p.display().to_string()),
                "folder": folder.map(|p| p.display().to_string()),
            })
        };
    let mut this_build = vec![
        option(
            localize(msg_str!("Continue")),
            msg_str!("Use this build's active save."),
            "continue",
            None,
            current.as_deref(),
        ),
        option(
            localize(msg_str!("Start fresh")),
            msg_str!("Begin a new game in a separate save profile."),
            "fresh",
            None,
            None,
        ),
    ];
    for (name, path) in saves::previous_saves(&project_data) {
        this_build.push(option(
            localize(&name),
            msg_str!("Starts from a copy of an earlier save."),
            "copy",
            Some(&path),
            Some(&path),
        ));
    }
    let mut other_builds = Vec::new();
    for entry in std::fs::read_dir(&data).into_iter().flatten().flatten() {
        if entry.path() != project_data {
            if let Some(path) = saves::save_folder(&entry.path()) {
                let name = entry.file_name().to_string_lossy().replacen('_', "/", 1);
                other_builds.push((name, path));
            }
        }
    }
    other_builds.sort();
    let mut favorites = Vec::new();
    for entry in std::fs::read_dir(&checkpoint_root)
        .into_iter()
        .flatten()
        .flatten()
    {
        let filename = entry.file_name();
        if let Some(name) = filename
            .to_str()
            .and_then(|name| name.strip_prefix("Checkpoint - "))
        {
            if entry.path().is_dir() {
                favorites.push((name.to_owned(), entry.path()));
            }
        }
    }
    favorites.sort();
    json!({
        "has_current": current.is_some(),
        "this_build": this_build,
        "other_builds": other_builds.iter().map(|(n, p)| option(n.clone(), msg_str!("Copies this build's active save."), "copy", Some(p), Some(p))).collect::<Vec<_>>(),
        "favorites": favorites.iter().map(|(n, p)| option(n.clone(), msg_str!("Starts from a copy of this checkpoint."), "copy", Some(p), None)).collect::<Vec<_>>(),
    })
}

/// Refuses an Apply while a job runs (the window shows the same rule).
fn refuse_while_job(running: bool) -> Result<(), String> {
    if running {
        Err(msg!("Wait for the current job to finish."))
    } else {
        Ok(())
    }
}

/// The project's switch text with the one advice switch set (its line replaced, or added).
/// Every other line is kept as it is.
fn with_advice_switch(current: &str, switch: &str) -> Result<String, String> {
    let (name, value) = switch
        .split_once('=')
        .ok_or_else(|| msg!("The advice switch is not NAME=value."))?;
    let mut pairs = std::collections::BTreeMap::new();
    pairs.insert(name.to_string(), value.to_string());
    Ok(crate::mods::addons::with_switches(current, &pairs, true))
}

/// One add-on for the Launch tab (`addons`).
#[derive(Serialize)]
struct AddonView {
    id: String,
    name: String,
    summary: String,
    /// What turning it on changes, shown before the player confirms.
    warning: String,
    /// The source's clone address, and its page at the pinned commit (GitHub only).
    source: String,
    source_url: Option<String>,
    /// The porting guide at the pinned commit, for a project the patches don't fit.
    guide_url: Option<String>,
    /// The commit the patches were cut against.
    base: Option<String>,
    /// The switches it sets, as `NAME=value` lines.
    switches: Vec<String>,
    on: bool,
    /// Whether the project's history has `base`; null when that can't be told.
    fits: Option<bool>,
}

/// Stop: ends the job's program (the game, a warm-up) and the workers it started, politely
/// first so the game can save. The quit hotkey (quit_hotkey.rs) closes the game through here too.
pub(crate) fn stop_play(job: &Arc<Mutex<Job>>) {
    let (pid, repo) = crate::job::process::stop(job);
    // A git the job runs ends with the programs it started, not left working on its own.
    if let Some(repo) = &repo {
        crate::build::git_locks::stop_for(repo);
    }
    if let Some(pid) = pid {
        // A close first, so the game can save; forced only if it is still running later.
        crate::platform::stop_program(pid);
        // On a Mac the pid is the runner's: the game is a Windows program in its bottle or prefix.
        // Still there after the close and the forced stop: end what runs there.
        let through_runner = job.lock().unwrap().process.through_runner;
        if let (true, Some(runner)) = (through_runner, crate::play::runner::current()) {
            let job = job.clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_secs(10));
                if job.lock().unwrap().process.pid == Some(pid) {
                    runner.end_all();
                }
            });
        }
    }
}

#[cfg(test)]
mod advice_tests {
    use super::{refuse_while_job, with_advice_switch};

    #[test]
    fn apply_writes_only_the_one_switch() {
        let current = "VICTORY_A=0\nVICTORY_B=1";
        assert_eq!(
            with_advice_switch(current, "VICTORY_INPLACE=1").unwrap(),
            "VICTORY_A=0\nVICTORY_B=1\nVICTORY_INPLACE=1"
        );
        // A switch already set is replaced; its line moves to the end (order of switches does not matter).
        assert_eq!(
            with_advice_switch(current, "VICTORY_A=1").unwrap(),
            "VICTORY_B=1\nVICTORY_A=1"
        );
        assert_eq!(
            with_advice_switch("", "VICTORY_X=2").unwrap(),
            "VICTORY_X=2"
        );
        assert!(with_advice_switch(current, "VICTORY_A").is_err());
    }

    #[test]
    fn apply_is_refused_while_a_job_runs() {
        assert!(refuse_while_job(true).is_err());
        assert!(refuse_while_job(false).is_ok());
    }
}

#[cfg(test)]
mod responsibility_tests {
    use super::known_responsibility;

    #[test]
    fn only_the_fixed_warning_ids_are_accepted() {
        assert_eq!(known_responsibility("import-repo"), Some("import-repo"));
        assert_eq!(known_responsibility("agent-access"), Some("agent-access"));
        assert_eq!(known_responsibility("agent-patch"), Some("agent-patch"));
        assert_eq!(known_responsibility(""), None);
        assert_eq!(known_responsibility("Import-Repo"), None);
        assert_eq!(known_responsibility("import-repo "), None);
        assert_eq!(known_responsibility("../settings"), None);
    }
}

/// What stops an install or update of `p` whenever it would start: a taken-down project,
/// or add-ons whose patches the update would drop.
fn install_allowed(saved: &Saved, p: &Project) -> Result<(), String> {
    // A taken-down project is not installed or updated again; its installed copy still plays.
    if p.listing.nuked.is_some() {
        return Err(msg!(
            "This project was taken down, so it cannot be installed or updated. An installed copy can still be played."
        ));
    }
    // An update resets the project's code, which would drop an add-on's patches
    // while its switches stayed on. Turn the add-ons off first.
    let on = saved
        .project_launch
        .get(&project_key(&p.repo))
        .map(|launch| launch.addons.keys().cloned().collect::<Vec<_>>())
        .unwrap_or_default();
    if !on.is_empty() {
        let addons = on.join(", ");
        return Err(msg!(
            "Turn off {addons} before updating this project: an update resets its code, and the add-on's patches would be lost."
        ));
    }
    Ok(())
}

/// A channel build's launch options as the window shows them (launch_options.rs).
#[derive(Serialize)]
pub(crate) struct LaunchOptionsView {
    /// Whether the build's game runs: a change waits for its next start.
    running: bool,
    /// Whether its package prepares its shaders ahead (the Shaders sub-section).
    prepare_shaders: bool,
    /// Whether DLSS Ray Reconstruction, an optional runtime, is installed; None where the
    /// package does not list it.
    ray_reconstruction: Option<bool>,
    options: Vec<crate::play::options::OptionView>,
}

/// A ROME VI build's runtimes as the System page shows them (client_runtimes.rs).
#[derive(Serialize)]
pub(crate) struct RuntimesView {
    /// The package lists them (`bin\runtimes.json`); an older one does not.
    listed: bool,
    /// The build's game runs: its runtimes' files are in use.
    running: bool,
    components: Vec<crate::online::client_runtimes::Component>,
}

/// "Configure for my PC" as the window shows it.
#[derive(Serialize)]
pub(crate) struct RecommendationView {
    /// Whether the settings file exists yet (the game writes it at its first start).
    exists: bool,
    /// The console the project starts as now, and whether the recommendation changes it.
    series_s_now: bool,
    console_change: bool,
    #[serde(flatten)]
    rec: crate::game_settings::pc::Recommendation,
}

/// The settings view of a project's file, with what its running game says it runs with when
/// the runtime applies changes live and wrote its status (larp_settings.rs `Status`).
fn settings_view(
    path: &Path,
    text: Option<&str>,
    running: bool,
    live: bool,
) -> crate::game_settings::larp::View {
    let view = crate::game_settings::larp::view(text, running, live);
    match (running && live)
        .then(|| crate::game_settings::larp::read_status(path))
        .flatten()
    {
        Some(status) => view.with_status(&status),
        None => view,
    }
}

/// A change of a project's game settings while its game runs: refused unless its runtime
/// applies changes live, since another runtime keeps the settings it started with and saves
/// them over the change.
fn refuse_while_playing(running: bool, live: bool) -> Result<(), String> {
    if running && !live {
        return Err(msg_str!(
            "Close the game first: its own menu saves the settings it started with, which would undo this change."
        )
        .into());
    }
    Ok(())
}

#[cfg(test)]
#[test]
fn an_old_package_refuses_changes_while_playing_and_a_live_one_shows_its_status() {
    assert!(refuse_while_playing(true, false).is_err());
    assert!(refuse_while_playing(true, true).is_ok());
    assert!(refuse_while_playing(false, false).is_ok());
    let dir = std::env::temp_dir().join(format!("vil-settings-view-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("settings.ini");
    let text = "[picture]\r\n; HDR10. Output.\r\n; Values: default, off, on. Takes effect at the next start (once).\r\nhdr = on\r\n";
    std::fs::write(&path, text).unwrap();
    std::fs::write(
        crate::game_settings::larp::status_file(&path),
        r#"{"pid": 1, "options": {"hdr": {"running": "off", "when": "start"}}}"#,
    )
    .unwrap();
    let live = settings_view(&path, Some(text), true, true);
    assert!(live.status);
    assert_eq!(live.options[0].running.as_deref(), Some("off"));
    // Not live, or not running: the status file is not the game's now.
    assert!(!settings_view(&path, Some(text), true, false).status);
    assert!(!settings_view(&path, Some(text), false, true).status);
    std::fs::remove_dir_all(&dir).unwrap();
}
