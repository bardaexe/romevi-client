//! The window's VISE actions (vise.rs, vise_mods.rs) in the Mods page's VISE section.
//! Downloads run on their own thread, one at a time; the section asks for its view while one
//! runs. Nothing changes while the game runs from the build's folder or a job runs for it.

use super::*;
use crate::vise::{self, BuildChoice, Choice};

fn now() -> u64 {
    crate::github::now()
}

/// The words for a mod or VISE download while it runs.
fn downloading(name: &str, bytes: u64) -> String {
    let megabytes = format!("{:.1}", bytes as f64 / 1_048_576.0);
    msg!("Downloading {name}: {megabytes} MB")
}

impl App {
    /// The folders besides the program's where Vice Mods VI may have put its VISE package: the
    /// game folder.
    fn vise_others(&self) -> Vec<PathBuf> {
        (!self.saved.game_dir.is_empty())
            .then(|| PathBuf::from(&self.saved.game_dir))
            .into_iter()
            .collect()
    }

    /// The section for `repo` (or the selected build, or the first one VISE can go beside).
    /// Asks GitHub for the newest VISE and the mods' updates in the background, at most hourly
    /// or when `refresh`.
    pub(super) fn vise_view(&mut self, repo: Option<String>, refresh: bool) -> vise::View {
        if !cfg!(windows) {
            return vise::View::default();
        }
        let projects: Vec<Project> = self
            .all_projects()
            .into_iter()
            .filter(|p| vise_dir(p).is_some())
            .collect();
        let has = |repo: &String| projects.iter().any(|p| &p.repo == repo);
        let chosen = repo
            .filter(has)
            .or_else(|| self.saved.selected.clone().filter(has))
            .or_else(|| projects.first().map(|p| p.repo.clone()));
        let mut view = vise::View {
            available: true,
            builds: projects
                .iter()
                .map(|p| BuildChoice {
                    repo: p.repo.clone(),
                    name: p.name.clone(),
                })
                .collect(),
            build: chosen.clone(),
            ..vise::View::default()
        };
        self.vise_check(refresh);
        let Some(p) = chosen.and_then(|r| projects.into_iter().find(|p| p.repo == r)) else {
            return view;
        };
        let Some(dir) = vise_dir(&p) else {
            return view;
        };
        let store = vise_store(&p.repo);
        let others = self.vise_others();
        let others: Vec<&Path> = others.iter().map(PathBuf::as_path).collect();
        view.state = vise::state(&dir, &store, &others, now());
        view.managed = super::vicemods_manages_vise(&p, &dir, &others);
        if !view.state.on && view.state.blocker.is_none() && self.saved.ps_pads_on {
            view.state.blocker = Some(vise::Blocker::Pads);
        }
        view.blocked = view
            .state
            .blocker
            .map(|blocker| vise::blocker_text(blocker).to_owned());
        view.latest = vise::latest_known()
            .map(|latest| latest.version)
            .filter(|latest| {
                view.state
                    .version
                    .as_deref()
                    .is_none_or(|installed| vise::is_newer(latest, installed))
            });
        view.mods = vise::mod_views(&store);
        if view.state.installed && !view.mods.is_empty() {
            self.vise_check_mods(&p.repo, &store, refresh);
        }
        let work = vise::work();
        view.busy = work
            .busy
            .as_ref()
            .filter(|(r, _)| *r == p.repo)
            .map(|(_, text)| text.clone());
        if let Some((r, text, bad)) = &work.said {
            if *r == p.repo {
                if *bad {
                    view.error = Some(text.clone());
                } else {
                    view.notice = Some(text.clone());
                }
            }
        }
        view.choose = work.choose.clone().filter(|c| c.build == p.repo);
        view.checking = work.checking.contains(&p.repo) || work.checking_latest;
        view
    }

    /// Asks GitHub for the newest VISE in the background, at most hourly or when `again`.
    fn vise_check(&self, again: bool) {
        if cfg!(test) || !(again || vise::latest_stale(now())) {
            return;
        }
        {
            let mut work = vise::work();
            if work.checking_latest {
                return;
            }
            work.checking_latest = true;
        }
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let _ = vise::check_latest(now());
            vise::work().checking_latest = false;
            ctx.request_repaint();
        });
    }

    /// Asks the mods' sources for updates in the background, at most hourly or when `again`.
    fn vise_check_mods(&self, repo: &str, store: &Path, again: bool) {
        if cfg!(test) {
            return;
        }
        {
            let mut work = vise::work();
            let last = work.checked.get(repo).copied().unwrap_or(0);
            let due = again || now().saturating_sub(last) >= vise::CHECK_EVERY;
            if !due || work.checking.contains(repo) || work.busy.is_some() {
                return;
            }
            work.checking.insert(repo.to_owned());
            work.checked.insert(repo.to_owned(), now());
        }
        let (ctx, repo, store) = (self.ctx.clone(), repo.to_owned(), store.to_path_buf());
        std::thread::spawn(move || {
            crate::vise_mods::check(&store);
            vise::work().checking.remove(&repo);
            ctx.request_repaint();
        });
    }

    /// The build's program folder and VISE's store, once nothing stands in the way.
    fn vise_ready(&self, repo: &str) -> Result<(Project, PathBuf, PathBuf), String> {
        let p = self.project(repo)?;
        let dir = vise_dir(&p).ok_or_else(|| {
            msg_str!("VISE is offered for installed builds, on Windows.").to_owned()
        })?;
        if self
            .project_job_state(repo)
            .is_some_and(|(running, _, _)| running)
        {
            return Err(msg_str!("Wait for the current job to finish.").into());
        }
        if crate::platform::programs_running_under(&dir) {
            return Err(msg_str!(
                "Close the game first: VISE and its mods load when the game starts."
            )
            .into());
        }
        let mut work = vise::work();
        if work.busy.is_some() {
            return Err(msg_str!("Wait for the VISE download to finish.").into());
        }
        if work.checking.contains(repo) {
            return Err(msg_str!("Wait for the update check to finish.").into());
        }
        work.said = None;
        let store = vise_store(&p.repo);
        Ok((p, dir, store))
    }

    /// The reason VISE cannot be on for this build, if one stands: Vice Mods VI's own VISE, or
    /// the pad bridge (its setting, or its file in the folder).
    fn vise_blocked(&self, p: &Project, dir: &Path) -> Option<String> {
        let others = self.vise_others();
        let mut dirs: Vec<&Path> = vec![dir];
        dirs.extend(others.iter().map(PathBuf::as_path));
        let blocker = if super::vicemods_manages_vise(p, dir, &dirs[1..]) {
            vise::Blocker::ViceMods
        } else if self.saved.ps_pads_on || crate::pad_bridge::in_folder(dir) {
            vise::Blocker::Pads
        } else {
            return None;
        };
        Some(vise::blocker_text(blocker).to_owned())
    }

    /// Runs a change for `repo` on its own thread; what it says shows in the section. The
    /// build's job log gets the lines it gives too.
    fn vise_background(
        &self,
        repo: &str,
        start: String,
        task: impl FnOnce(&dyn Fn(String)) -> Result<Option<String>, String> + Send + 'static,
    ) {
        vise::work().busy = Some((repo.to_owned(), start));
        let (ctx, repo) = (self.ctx.clone(), repo.to_owned());
        std::thread::spawn(move || {
            let say = |text: String| {
                if let Some(busy) = vise::work().busy.as_mut() {
                    busy.1 = text;
                }
                ctx.request_repaint();
            };
            let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| task(&say)))
                .unwrap_or_else(|_| {
                    Err(
                        msg_str!("The VISE download stopped unexpectedly: nothing was kept.")
                            .into(),
                    )
                });
            {
                let mut work = vise::work();
                work.busy = None;
                work.said = match outcome {
                    Ok(Some(text)) => Some((repo.clone(), text, false)),
                    Ok(None) => None,
                    Err(error) => Some((repo.clone(), error, true)),
                };
            }
            ctx.request_repaint();
        });
    }

    /// A line for the build's job log (the Play log), when the build has had a job.
    fn vise_log(&self, repo: &str) -> Option<Arc<Mutex<Job>>> {
        self.project_job(repo).cloned()
    }

    /// Install VISE from its newest release.
    pub(super) fn vise_install(&mut self, repo: &str) -> Result<(), String> {
        let (p, dir, store) = self.vise_ready(repo)?;
        if let Some(why) = self.vise_blocked(&p, &dir) {
            return Err(why);
        }
        let larp = is_larp(&p);
        let log = self.vise_log(repo);
        self.vise_background(
            repo,
            msg_str!("Asking GitHub for the newest VISE…").to_owned(),
            move |say| {
                let latest = match vise::latest_known() {
                    Some(latest) => latest,
                    None => vise::check_latest(now())?,
                };
                let folder = store.join("download");
                let name = latest.bundle.name.clone();
                let zip = vise::download(&latest, &folder, &|bytes| {
                    say(downloading("VISE", bytes))
                })?;
                let done = vise::install(&dir, &store, &zip, &latest.version, &name, larp, now());
                let _ = std::fs::remove_dir_all(&folder);
                let done = done?;
                let mut lines = vec![format!(
                    "VISE: installed VISE {} beside the program ({name} from github.com/{}, SHA-256 checked).",
                    done.version,
                    vise::REPO
                )];
                if done.backed_up {
                    lines.push(format!(
                        "VISE: the build's own {} was kept as xinput1_4.dll.pre-vise.bak; Remove puts it back.",
                        vise::PROXY
                    ));
                }
                if done.mnk_off {
                    lines.push(vise::MNK_OFF_LINE.to_owned());
                }
                if let Some(log) = log {
                    log.lock().unwrap().log.extend(lines);
                }
                Ok(done.mnk_off.then(|| {
                    msg_str!("VISE's own mouse and keyboard plugin is off for this larp build: larp reads mouse and keyboard itself, and with both the camera jitters.").to_owned()
                }))
            },
        );
        Ok(())
    }

    pub(super) fn vise_set_on(&mut self, repo: &str, on: bool) -> Result<(), String> {
        let (p, dir, store) = self.vise_ready(repo)?;
        if on {
            if let Some(why) = self.vise_blocked(&p, &dir) {
                return Err(why);
            }
        }
        vise::set_on(&dir, &store, on)
    }

    pub(super) fn vise_remove(&mut self, repo: &str) -> Result<(), String> {
        let (_, dir, store) = self.vise_ready(repo)?;
        vise::remove(&dir, &store)
    }

    /// Adds a mod from a GitHub repository; `asset` is the file the player picked when several fit.
    pub(super) fn vise_mod_add(
        &mut self,
        repo: &str,
        source: &str,
        asset: Option<String>,
    ) -> Result<(), String> {
        let (_, dir, store) = self.vise_ready(repo)?;
        if vise::read_record(&store).is_none() {
            return Err(msg_str!("Install VISE first.").into());
        }
        let github = crate::vise_mods::parse_repo(source).ok_or_else(|| {
            msg_str!("Enter a GitHub repository: owner/name, or its github.com address.").to_owned()
        })?;
        vise::work().choose = None;
        let build = repo.to_owned();
        self.vise_background(repo, msg!("Asking GitHub about {github}…"), move |say| {
            let added = crate::vise_mods::add(&dir, &store, &github, asset.as_deref(), &|bytes| {
                say(downloading(&github, bytes))
            })?;
            Ok(match added {
                crate::vise_mods::Added::Installed { name, left_out } => Some(match left_out {
                    Some(left_out) => msg!("Added {name}. {left_out}"),
                    None => msg!("Added {name}."),
                }),
                crate::vise_mods::Added::Choose { version, names } => {
                    vise::work().choose = Some(Choice {
                        build,
                        source: github,
                        version,
                        names,
                    });
                    None
                }
            })
        });
        Ok(())
    }

    pub(super) fn vise_mod_set_on(&mut self, repo: &str, id: &str, on: bool) -> Result<(), String> {
        let (_, dir, store) = self.vise_ready(repo)?;
        crate::vise_mods::set_on(&dir, &store, id, on)
    }

    pub(super) fn vise_mod_remove(&mut self, repo: &str, id: &str) -> Result<(), String> {
        let (_, dir, store) = self.vise_ready(repo)?;
        crate::vise_mods::remove(&dir, &store, id)
    }

    /// Updates a mod, after the player confirmed it.
    pub(super) fn vise_mod_update(&mut self, repo: &str, id: &str) -> Result<(), String> {
        let (_, dir, store) = self.vise_ready(repo)?;
        let id = id.to_owned();
        self.vise_background(
            repo,
            msg_str!("Asking GitHub for the newest version…").to_owned(),
            move |say| {
                let left_out = crate::vise_mods::update(&dir, &store, &id, &|bytes| {
                    say(downloading(&id, bytes))
                })?;
                let mods = crate::vise_mods::read(&store);
                let Some(record) = mods.iter().find(|m| m.id == id) else {
                    return Ok(None);
                };
                let (name, version) = (&record.name, &record.version);
                Ok(Some(match left_out {
                    Some(left_out) => msg!("Updated {name} to {version}. {left_out}"),
                    None => msg!("Updated {name} to {version}."),
                }))
            },
        );
        Ok(())
    }

    /// Clears what the section said for `repo`, and a pending choice of file.
    pub(super) fn vise_dismiss(&mut self, repo: &str) {
        let mut work = vise::work();
        if work.said.as_ref().is_some_and(|(r, _, _)| r == repo) {
            work.said = None;
        }
        if work.choose.as_ref().is_some_and(|c| c.build == repo) {
            work.choose = None;
        }
    }

    /// The builds VISE is on for, by name (the pad bridge needs the same file name).
    pub(super) fn vise_on_builds(&self) -> Vec<String> {
        self.all_projects()
            .into_iter()
            .filter(|p| {
                vise_dir(p).is_some_and(|dir| vise::state(&dir, &vise_store(&p.repo), &[], 0).on)
            })
            .map(|p| p.name)
            .collect()
    }
}
