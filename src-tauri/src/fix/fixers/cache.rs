// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Fixes of the caches: the shader heap, the shader cache, the image cache, and Cargo's run
//! cache.

use crate::app::job::Job;
use crate::app::run::stage;
use crate::build::uninstall::remove_tree_forcibly;
use crate::core::dirs::cache_root;
use crate::core::dirs::default_workspace;
use crate::core::dirs::project_cache;
use crate::core::notify::Ctx;
use crate::core::text::slug;
use crate::fix::diagnose;
use crate::fix::findings::apply_finding;
use crate::fix::start_fixes;
use crate::platform::hide_window;
use crate::play::plan::project_exe;
use crate::play::plan::Launch;
use crate::play::victory::victory_help;
use crate::projects::installed::channel_package;
#[cfg(test)]
use crate::projects::model::test_project;
use crate::projects::Project;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;
use std::sync::Mutex;

/// Bytes in a megabyte, for the cleared size the player reads.
const BYTES_PER_MB: f64 = 1_000_000.0;

/// The cache folder a run of `repo` gets: [`project_cache`], unless that is inside the game
/// folder (a workspace placed in it), which builds refuse to keep the game files untouched (#244);
/// then the default workspace's cache, else one in the system's temporary folder.
pub(crate) fn run_cache(repo: &str, game_dir: &Path) -> PathBuf {
    start_fixes::cache_outside_game(
        project_cache(repo),
        game_dir,
        &[
            default_workspace().join("cache").join(slug(repo)),
            std::env::temp_dir().join("romevi-cache").join(slug(repo)),
        ],
    )
}

/// Sets the NVIDIA driver's shader heap for a launch profile's program, as larp's setup guide
/// and its `2-Fix-NVIDIA-ShaderHeap-RunAsAdmin.bat` do (larpcity/larp, GPL-3.0-or-later): the
/// driver's default 512 MB heap fills right after the loading screen and the device is
/// removed (0x887A0005). Runs `<program> nv-profile --mb <2048 from 12 GB, else 1024>` through
/// Windows' administrator prompt, then reads the setting back without it. Windows and NVIDIA
/// cards only; a build without the subcommand is told apart.
pub(crate) fn shader_heap_job(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    project: &Project,
    launch: &Launch,
) -> Result<(), String> {
    stage(job, ctx, msg_str!("Setting the NVIDIA shader heap"));
    if !cfg!(windows) {
        return Err(msg!("The NVIDIA shader heap is set on Windows only."));
    }
    if !launch
        .hardware
        .gpus
        .iter()
        .any(|(vendor, _)| *vendor == Some("nvidia"))
    {
        return Err(msg!(
            "This PC has no NVIDIA graphics card, so there is no NVIDIA shader heap to set."
        ));
    }
    let exe = project_exe(project)?;
    let Some(subcommand) =
        crate::play::profile::for_program(&exe).and_then(|profile| profile.shader_heap_command)
    else {
        return Err(msg!(
            "This build has no command that sets the NVIDIA shader heap."
        ));
    };
    if victory_help(&exe, subcommand).is_none() {
        return Err(msg!("This build of larp has no nv-profile command, which sets the NVIDIA shader heap. Update it to a newer version, then try again."));
    }
    let heap_mb = crate::play::profile::Profile::shader_heap_mb(launch.vram_gb);
    let dir = exe.parent().map(Path::to_path_buf).unwrap_or_default();
    let mut command = Command::new(&exe);
    command
        .args([subcommand, "--mb", &heap_mb.to_string()])
        .current_dir(&dir);
    job.lock().unwrap().state.log.push(format!(
        "Setting the NVIDIA driver's shader heap for {} to {heap_mb} MB ({} {subcommand} --mb {heap_mb}), through Windows' administrator prompt.",
        exe.display(),
        exe.file_name().unwrap_or_default().to_string_lossy()
    ));
    let status = crate::platform::run_elevated(&command, |_| {})
        .map_err(|error| format!("could not start {} as administrator: {error}", exe.display()))?
        .ok_or_else(|| {
            msg!("Setting the NVIDIA shader heap needs administrator rights, and Windows' prompt was answered No, so nothing was changed.")
        })?;
    if !status.success() {
        return Err(format!("{subcommand} --mb {heap_mb} ended with {status}"));
    }
    // Read back, without administrator rights.
    let mut check = Command::new(&exe);
    check.arg(subcommand).current_dir(&dir);
    hide_window(&mut check);
    match check.output() {
        Ok(out) => {
            let mut locked_job = job.lock().unwrap();
            locked_job.state.log.extend(
                String::from_utf8_lossy(&out.stdout)
                    .lines()
                    .chain(String::from_utf8_lossy(&out.stderr).lines())
                    .map(str::trim_end)
                    .filter(|line| !line.is_empty())
                    .map(str::to_owned),
            );
        }
        Err(error) => job
            .lock()
            .unwrap()
            .state
            .log
            .push(format!("Could not read the setting back: {error}")),
    }
    job.lock().unwrap().state.log.push(format!(
        "The NVIDIA shader heap for {} is set to {heap_mb} MB.",
        exe.display()
    ));
    Ok(())
}

/// The opt-in "Clear shader cache": the one fix the player asked for, run through the
/// same step as Fix and verify (`apply_finding`), so its log and result read the same.
pub(crate) fn clear_shader_cache_job(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    project: &Project,
    launch: &mut Launch,
) -> Result<(), String> {
    stage(job, ctx, msg_str!("Clearing the shader cache"));
    // The fix does not need the program; a missing one is passed as an empty path.
    let exe = project_exe(project).unwrap_or_default();
    let finding = diagnose::Finding {
        title: "The player asked to clear the shader cache.".to_string(),
        detail: "Deletes what is inside the project's cache folder and checks that it is empty; the next Play fills it again.".to_string(),
        fix: Some(diagnose::FIX_CLEAR_SHADER_CACHE),
        heavy: false,
        data: None,
        advice: None,
    };
    apply_finding(job, ctx, project, launch, &exe, &finding).map(|_| ())
}

/// Clears the project's shader cache folder (the one `VICTORY_CACHE_DIR` names, a channel's
/// shared one for a ROME VI build) and checks it. A ROME VI build's package may keep a cache of
/// its own too (one made before the channel's folder, or by a start by hand): it is cleared too.
pub(crate) fn clear_shader_cache(project: &Project) -> Result<String, String> {
    let root = cache_root();
    let dir = project_cache(&project.repo);
    let mut bytes = crate::play::shader_cache::clear(&root, &dir)?;
    let mut cleared = vec![dir.display().to_string()];
    if let Some(package) = channel_package(&project.repo) {
        let own = package.join("cache");
        if own.is_dir() {
            bytes += crate::play::shader_cache::clear(&package, &own)?;
            cleared.push(own.display().to_string());
        }
    }
    Ok(format!(
        "Cleared {:.1} MB from {} and checked it is empty; the next Play fills it again.",
        bytes as f64 / BYTES_PER_MB,
        cleared.join(" and ")
    ))
}

pub(crate) fn fix_cache(
    project: &Project,
    job: &Arc<Mutex<Job>>,
    game_dir: &Path,
) -> Result<String, String> {
    let dir = run_cache(&project.repo, game_dir);
    if !dir.exists() {
        return Ok("The cache folder was already gone.".into());
    }
    remove_tree_forcibly(&dir, &|line| job.lock().unwrap().state.log.push(line))?;
    if dir.exists() && std::fs::read_dir(&dir).is_ok_and(|mut entries| entries.next().is_some()) {
        return Err(format!("{} is still not empty.", dir.display()));
    }
    Ok(format!(
        "Deleted {}; it is rebuilt on the next Play.",
        dir.display()
    ))
}

/// Deletes the program images the build keeps in its cache folder (`images\`, #370) and checks
/// they are gone; the shaders beside them stay. The next Play writes the image again.
pub(crate) fn fix_image_cache(cache: &Path, job: &Arc<Mutex<Job>>) -> Result<String, String> {
    let dir = cache.join("images");
    if !dir.exists() {
        return Ok("The cached program image was already gone.".into());
    }
    remove_tree_forcibly(&dir, &|line| job.lock().unwrap().state.log.push(line))?;
    if dir.exists() && std::fs::read_dir(&dir).is_ok_and(|mut entries| entries.next().is_some()) {
        return Err(format!("{} is still not empty.", dir.display()));
    }
    Ok(format!(
        "Deleted {}; the shader cache stays, and the next Play makes the image again.",
        dir.display()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::dirs::workspace;

    #[test]
    fn a_broken_cache_is_deleted_and_checked() {
        let project = Project {
            repo: format!("test/broken-cache-{}", std::process::id()),
            ..test_project()
        };
        let dir = workspace().join("cache").join(slug(&project.repo));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("pipelines")).unwrap();
        std::fs::write(dir.join("pipelines").join("host-pipelines.bin"), b"bad").unwrap();
        let job = Arc::new(Mutex::new(Job::default()));

        let done = fix_cache(&project, &job, Path::new("")).unwrap();
        assert!(done.contains("Deleted"));
        assert!(!dir.exists());
    }

    #[test]
    fn the_image_cache_fix_keeps_the_shaders() {
        let cache = std::env::temp_dir().join(format!("vil-image-cache-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&cache);
        std::fs::create_dir_all(cache.join("images")).unwrap();
        std::fs::write(cache.join("images").join("victory-image-1.dll"), b"MZ").unwrap();
        std::fs::write(cache.join("pipelines.bin"), b"x").unwrap();
        let job = Arc::new(Mutex::new(Job::default()));
        let done = fix_image_cache(&cache, &job).unwrap();
        assert!(done.contains("Deleted"), "{done}");
        assert!(!cache.join("images").exists());
        assert!(cache.join("pipelines.bin").exists());
        assert!(fix_image_cache(&cache, &job)
            .unwrap()
            .contains("already gone"));
        std::fs::remove_dir_all(&cache).unwrap();
    }
}
