// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Installing from a project's GitHub release: finding the download for this PC and installing
//! its file.

use crate::app::run::stage;
use crate::app::Job;
use crate::build::uninstall::remove_tree_forcibly;
use crate::core::dirs::target_dir;
use crate::core::notify::Ctx;
use crate::play::plan::Launch;
use crate::projects::installed::built_file;
use crate::projects::installed::record_rust_install;
use crate::projects::installed::RustInstall;
use crate::projects::links::repo_link_parts;
use crate::projects::Project;
use std::path::Path;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::Mutex;
/// A release download for this PC: the release and the file to install. None when the project
/// is not on GitHub, has no release, or its release has nothing for this PC (the log says why).
pub(crate) fn release_for(
    job: &Arc<Mutex<Job>>,
    project: &Project,
    launch: &Launch,
) -> Result<
    Option<(
        crate::build::release::Release,
        crate::build::release::Asset,
        crate::build::release::Kind,
    )>,
    String,
> {
    let Some(repo) = crate::build::release::github_repo(&project.repo) else {
        return Ok(None);
    };
    let say = |line: String| job.lock().unwrap().state.log.push(line);
    let latest = crate::projects::versions::release_wanted(&project.repo, &repo);
    if latest
        .as_ref()
        .is_err_and(|error| error == crate::build::release::TAKEN_DOWN)
    {
        let mut j = job.lock().unwrap();
        let repo = j.state.repo.clone();
        j.set_taken_down(repo);
    }
    let Some(found) = latest? else {
        say(format!("{repo} has no GitHub release."));
        return Ok(None);
    };
    let pc = crate::build::release::Pc::this(launch.hardware.os_build);
    // A release with nothing for this PC can have a twin of the same version that does
    // (#422: larp's Linux/Proton ZIP is in the pre-release `v1.2.4-linux`).
    let found = match crate::build::release::choose(&found.assets, &pc) {
        Some(_) => found,
        None => match crate::build::release::companion(&repo, &found.tag, &pc) {
            Some(companion) => {
                say(format!(
                    "Its release {} has no download for this PC; taking {}, made for it.",
                    found.tag, companion.tag
                ));
                companion
            }
            None => found,
        },
    };
    let Some((asset, kind)) = crate::build::release::choose(&found.assets, &pc) else {
        let windows = crate::build::release::Pc {
            os: crate::build::release::Os::Windows,
            arm: false,
            windows10: false,
        };
        if pc.os != crate::build::release::Os::Windows
            && crate::build::release::choose(&found.assets, &windows).is_some()
        {
            say(format!(
                "Its release {} has Windows downloads only: install it on a Windows PC.",
                found.tag
            ));
        } else {
            say(format!(
                "Its release {} has no download for this PC.",
                found.tag
            ));
        }
        return Ok(None);
    };
    let asset = asset.clone();
    Ok(Some((found, asset, kind)))
}

/// The last part of `project`'s repo link: `OpenScarlett` for `californiaAlmonds/OpenScarlett`.
pub(crate) fn repo_name(project: &Project) -> String {
    repo_link_parts(&project.repo)
        .0
        .trim_end_matches('/')
        .trim_end_matches(".git")
        .rsplit('/')
        .next()
        .unwrap_or_default()
        .to_owned()
}

/// Installs `project` from a release download (release.rs): unpacks a ZIP, keeps a lone program, or
/// runs a setup quietly into the project's install folder; then records the program for Play
/// and the release for Update and Uninstall.
pub(crate) fn install_from_release(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    project: &Project,
    updating: bool,
    (found, asset, kind): (
        crate::build::release::Release,
        crate::build::release::Asset,
        crate::build::release::Kind,
    ),
) -> Result<(), String> {
    stage(job, ctx, msg_str!("Installing from the project's release"));
    job.lock().unwrap().state.log.push(format!(
        "Installing {} from its GitHub release {}: {}.",
        project.name, found.tag, asset.name
    ));
    let target = target_dir(&project.repo);
    let root = target.join(crate::build::release::FOLDER);
    let downloads = root.join("download");
    std::fs::create_dir_all(&downloads).map_err(|error| error.to_string())?;
    let file = downloads.join(&asset.name);
    stage(job, ctx, msg_str!("Downloading the project's release"));
    crate::build::release::download(&asset, &file, &|line| {
        job.lock().unwrap().state.log.push(line);
        ctx.request_repaint();
    })?;
    install_file(
        job,
        ctx,
        project,
        updating,
        &file,
        (&asset.name, &asset.url),
        kind,
        &found.tag,
        None,
    )?;
    Ok(())
}

/// Installs a downloaded file (a release's or a download link's, `asset` is its name and link):
/// unpacks a ZIP, keeps a lone program, or runs a setup quietly into the project's install
/// folder; then records the program for Play and the version for Update and Uninstall.
/// False when a download link's ZIP holds source: it is left unpacked in `from-release/app`
/// for the caller to build.
#[allow(clippy::too_many_arguments)]
pub(crate) fn install_file(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    project: &Project,
    updating: bool,
    file: &Path,
    (asset_name, asset_url): (&str, &str),
    kind: crate::build::release::Kind,
    tag: &str,
    source: Option<crate::net::download::Source>,
) -> Result<bool, String> {
    let target = target_dir(&project.repo);
    let app = target.join(crate::build::release::FOLDER).join("app");
    // What runs from the folder now is closed, so its files can be replaced.
    if app.exists() {
        crate::platform::stop_programs_under(&app);
    }
    let program = match kind {
        crate::build::release::Kind::Zip => {
            if app.exists() {
                remove_tree_forcibly(&app, &|line| job.lock().unwrap().state.log.push(line))?;
            }
            let repo_name = repo_name(project);
            let names = [repo_name.as_str(), project.name.as_str(), asset_name];
            match crate::build::zip::extract(file, &app, &names)? {
                crate::build::zip::Extracted::Program(exe) => exe,
                crate::build::zip::Extracted::Source if source.is_some() => return Ok(false),
                crate::build::zip::Extracted::Source => {
                    return Err(format!(
                        "{asset_name} holds source, not a program, so there is nothing ready to install."
                    ))
                }
            }
        }
        crate::build::release::Kind::Program => {
            std::fs::create_dir_all(&app).map_err(|error| error.to_string())?;
            let program = app.join(asset_name);
            std::fs::copy(file, &program).map_err(|error| error.to_string())?;
            crate::platform::make_executable(&program);
            PathBuf::from(asset_name)
        }
        crate::build::release::Kind::Repo | crate::build::release::Kind::Source => {
            return Err("a release download is never the repo's own files".into())
        }
        crate::build::release::Kind::Setup | crate::build::release::Kind::Msi => {
            if !cfg!(windows) {
                return Err(format!(
                    "{asset_name} is a Windows setup: install this project on a Windows PC."
                ));
            }
            stage(job, ctx, msg_str!("Running the project's setup"));
            std::fs::create_dir_all(&app).map_err(|error| error.to_string())?;
            let (program, arguments) = if kind == crate::build::release::Kind::Msi {
                (
                    PathBuf::from("msiexec"),
                    format!(
                        "/i \"{}\" /passive /norestart INSTALLDIR=\"{}\"",
                        file.display(),
                        app.display()
                    ),
                )
            } else {
                let maker = crate::build::release::setup_maker_of(file).ok_or_else(|| {
                    format!(
                        "{asset_name} is not a setup the launcher can run quietly (NSIS or Inno Setup). Download and run it yourself from {asset_url}."
                    )
                })?;
                (
                    file.to_path_buf(),
                    crate::build::release::setup_arguments(maker, &app),
                )
            };
            job.lock().unwrap().state.log.push(format!(
                "Running {asset_name} quietly into {}",
                app.display()
            ));
            ctx.request_repaint();
            let code = crate::platform::run_setup(&program, &arguments)?;
            if code != 0 {
                return Err(format!(
                    "{asset_name} ended with exit code {code}: nothing was installed."
                ));
            }
            crate::build::release::installed_program(&app, asset_name).ok_or_else(|| {
                format!(
                    "{asset_name} finished, but no program is in {}.",
                    app.display()
                )
            })?
        }
    };
    let record = crate::build::release::Record {
        tag: tag.to_owned(),
        asset: asset_name.to_owned(),
        kind,
        source,
    };
    record_install(job, project, updating, &program, &record)?;
    Ok(true)
}

/// Records an installed release for Play (`program`, in the release's folder), Update and
/// Uninstall.
pub(crate) fn record_install(
    job: &Arc<Mutex<Job>>,
    project: &Project,
    updating: bool,
    program: &Path,
    release: &crate::build::release::Record,
) -> Result<(), String> {
    let target = target_dir(&project.repo);
    let program = Path::new(crate::build::release::FOLDER)
        .join("app")
        .join(program);
    job.lock()
        .unwrap()
        .state
        .log
        .push(format!("Installed {}", target.join(&program).display()));
    record_rust_install(
        &project.repo,
        &RustInstall {
            victory: crate::build::zip::is_victory(&program),
            executable: Some(program),
        },
    )?;
    crate::build::release::write(&target, release)?;
    let record = std::fs::write(built_file(&project.repo), &release.tag).and_then(|_| {
        crate::projects::build_activity::BuildActivity::record_build(&target, updating)
    });
    if let Err(error) = record {
        job.lock()
            .unwrap()
            .state
            .log
            .push(format!("Could not record the install: {error}"));
    }
    Ok(())
}

/// The latest release's tag as the installed version is compared with: the installed tag when
/// it is a twin of the same version made for this PC (`v1.2.4-linux` for `v1.2.4`, #422), so
/// no update is offered for the release it was taken in place of.
pub(crate) fn same_version_as(built: Option<&str>, latest: String) -> String {
    match built {
        Some(built) if built.starts_with(&format!("{latest}-")) => built.to_owned(),
        _ => latest,
    }
}
