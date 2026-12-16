// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::app::jobs::ProjectBuilds;
use crate::app::Job;
use crate::build::cargo::build_project;
use crate::build::install::install;
use crate::core::dirs::set_install_dir;
use crate::core::dirs::target_dir;
use crate::core::notify::Ctx;
use crate::play::plan::project_exe;
#[cfg(test)]
use crate::play::plan::test_launch;
use crate::projects::installed::installed_exe;
use crate::projects::installed::previous_dir;
use crate::projects::installed::project_installed;
use crate::projects::installed::repo_state;
#[cfg(test)]
use crate::projects::model::test_project;
use crate::projects::Project;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;
use std::sync::Mutex;
use std::{
    fs, thread,
    time::{SystemTime, UNIX_EPOCH},
};

/// How long each test build's script holds its mark, in milliseconds: long enough that two
/// builds at the same time would meet.
const BUILD_HOLD_MS: u64 = 1500;

const FIXTURE_ROOT: &str = "ROMEVI_TEST_PARALLEL_INSTALL_ROOT";
const TEST_NAME: &str =
    "app::parallel_install_tests::two_installs_and_an_update_build_one_at_a_time";

/// The launcher stores its install directory process-wide. Runs `test` again in its own
/// process and workspace, so the rest of the suite stays isolated: the workspace's root
/// there, none (and done) in the suite's process.
pub(crate) fn in_own_process(variable: &str, test: &str) -> Option<PathBuf> {
    if let Some(root) = std::env::var_os(variable) {
        return Some(PathBuf::from(root));
    }
    let temp = std::env::temp_dir();
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = temp.join(format!("romevi-fixture-{}-{stamp}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let result = Command::new(std::env::current_exe().unwrap())
        .env(variable, &root)
        .env("LOCALAPPDATA", &root)
        .env("CARGO_NET_OFFLINE", "true")
        .env("GIT_ALLOW_PROTOCOL", "file")
        .args(["--exact", test, "--nocapture"])
        .output();
    assert_eq!(
        root.canonicalize().unwrap().parent(),
        Some(temp.canonicalize().unwrap().as_path())
    );
    fs::remove_dir_all(&root).unwrap();
    let output = result.unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success() && stdout.contains("1 passed"),
        "{stdout}\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    None
}

/// Installs `project` in the fixture's workspace.
pub(crate) fn test_install(ctx: &Ctx, project: &Project, root: &Path) {
    let job = Arc::new(Mutex::new(Job::default()));
    install(
        &job,
        ctx,
        project,
        false,
        &mut test_launch(root.join("no-game")),
    )
    .unwrap_or_else(|error| panic!("{error}\n{}", job.lock().unwrap().state.log.join("\n")));
}

#[test]
fn two_installs_and_an_update_build_one_at_a_time() {
    let Some(root) = in_own_process(FIXTURE_ROOT, TEST_NAME) else {
        return;
    };

    set_install_dir(root.join("workspace").to_str().unwrap());
    let ctx = Ctx::new(|| {});
    let mut builds = ProjectBuilds::default();
    let names = ["fixture_update", "fixture_install_a", "fixture_install_b"];
    let ready = root.join("ready");
    fs::create_dir(&ready).unwrap();
    let projects = names.map(|name| make_project(&root, name));

    let update = &projects[0];
    let first = builds.start(&update.repo, 1).unwrap();
    install(
        &first,
        &ctx,
        update,
        false,
        &mut test_launch(root.join("no-game")),
    )
    .unwrap_or_else(|error| panic!("{error}\n{}", first.lock().unwrap().state.log.join("\n")));
    first.lock().unwrap().state.running = false;
    let prior = repo_state(update).built.unwrap();
    assert!(installed_exe(&update.repo).is_file());
    // The program is not called `victory`: Play and Fix and verify must still find it, and a
    // program that does not load the Agility SDK gets no D3D12 folder (#69, #88).
    let program = project_exe(update).unwrap();
    assert_eq!(program, installed_exe(&update.repo));
    assert_eq!(
        program.file_name().unwrap(),
        std::ffi::OsStr::new(&crate::platform::exe_name("fixture_update"))
    );
    assert!(!program.with_file_name("D3D12").exists());
    assert!(update.runs_standalone());
    renamed_victory_is_installed(&root, &ctx);

    for name in names {
        let source = root.join(name);
        fs::write(source.join("build.rs"), alone(&ready, name)).unwrap();
        git(&source, &["add", "build.rs"]);
        git(&source, &["commit", "-qm", "Refuse a concurrent build"]);
    }

    thread::scope(|scope| {
        let mut workers = Vec::new();
        for (index, project) in projects.iter().enumerate() {
            let job = builds.start(&project.repo, index as u64 + 2).unwrap();
            let ctx = ctx.clone();
            let game_dir = root.join("no-game");
            workers.push(scope.spawn(move || {
                install(&job, &ctx, project, index == 0, &mut test_launch(game_dir))
                    .unwrap_or_else(|error| {
                        panic!("{error}\n{}", job.lock().unwrap().state.log.join("\n"))
                    });
                job.lock().unwrap().state.running = false;
            }));
        }
        for worker in workers {
            worker.join().unwrap();
        }
    });

    for project in &projects {
        let state = repo_state(project);
        assert!(state.installed);
        assert_eq!(state.built, state.remote);
        assert!(installed_exe(&project.repo).is_file());
        let log = builds
            .get(&project.repo)
            .unwrap()
            .lock()
            .unwrap()
            .state
            .log
            .join("\n");
        assert!(
            log.contains(&format!("built alone: {}", project.name)),
            "{log}"
        );
        for other in projects.iter().filter(|other| other.repo != project.repo) {
            assert!(
                !log.contains(&format!("built alone: {}", other.name)),
                "{log}"
            );
        }
    }
    assert_eq!(
        crate::build::previous::previous_commit(&previous_dir(&update.repo)).as_deref(),
        Some(prior.as_str())
    );
}

/// A fork that renamed the `victory` package's program, beside a helper program named as its
/// package (SlaktarnVI's `valhalla` and `xtask`): the renamed one is recorded and played as a
/// VIctory build.
fn renamed_victory_is_installed(root: &Path, ctx: &Ctx) {
    let dir = root.join("renamed_victory");
    let write = |path: &str, text: &str| {
        let path = dir.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    };
    let package =
        |name: &str| format!("[package]\nname = '{name}'\nversion = '0.1.0'\nedition = '2021'\n");
    write(
        "Cargo.toml",
        "[workspace]\nresolver = '2'\nmembers = ['apps/victory', 'victory-hle', 'xtask']\n",
    );
    write(
        "apps/victory/Cargo.toml",
        &format!(
            "{}[[bin]]\nname = 'valhalla'\npath = 'src/main.rs'\n",
            package("victory")
        ),
    );
    write("apps/victory/src/main.rs", "fn main() {}\n");
    write("victory-hle/Cargo.toml", &package("victory-hle"));
    write("victory-hle/src/lib.rs", "");
    write("xtask/Cargo.toml", &package("xtask"));
    write("xtask/src/main.rs", "fn main() {}\n");
    git(&dir, &["init", "-q"]);
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-qm", "Initial fixture"]);
    for custom in [true, false] {
        let project = Project {
            name: "renamed".into(),
            custom,
            repo: url::Url::from_directory_path(&dir).unwrap().to_string(),
            ..test_project()
        };
        let job = Arc::new(Mutex::new(Job::default()));
        let target = target_dir(&project.repo);
        build_project(&job, ctx, &project, &dir, &target, false, false).unwrap_or_else(|error| {
            panic!("{error}\n{}", job.lock().unwrap().state.log.join("\n"))
        });
        assert_eq!(
            project_exe(&project).unwrap(),
            target
                .join("release")
                .join(crate::platform::exe_name("valhalla"))
        );
        assert!(!project.runs_standalone());
        assert!(project_installed(&project.repo));
    }
}

pub(crate) fn make_project(root: &Path, name: &str) -> Project {
    let dir = root.join(name);
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::write(
        dir.join("Cargo.toml"),
        format!("[package]\nname = '{name}'\nversion = '0.1.0'\nedition = '2021'\n"),
    )
    .unwrap();
    fs::write(dir.join("src/main.rs"), "fn main() {}\n").unwrap();
    git(&dir, &["init", "-q"]);
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-qm", "Initial fixture"]);
    Project {
        name: name.into(),
        repo: url::Url::from_directory_path(dir).unwrap().to_string(),
        ..test_project()
    }
}

pub(crate) fn git(dir: &Path, args: &[&str]) {
    let output = crate::build::tools::git()
        .current_dir(dir)
        .args([
            "-c",
            "user.name=Fixture",
            "-c",
            "user.email=fixture@example.invalid",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.hooksPath=.git/no-hooks",
        ])
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn alone(ready: &Path, name: &str) -> String {
    // The three jobs start together (their downloads run side by side), but their builds
    // must not (#334): a build script that finds another one's mark fails the build.
    format!(
        r#"
fn main() {{
    let mark = std::path::Path::new({path:?}).join("building");
    let name = {name:?};
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&mark)
        .expect("another build is compiling at the same time");
    std::thread::sleep(std::time::Duration::from_millis({BUILD_HOLD_MS}));
    std::fs::remove_file(&mark).unwrap();
    println!("cargo:warning=built alone: {{name}}");
}}
"#,
        path = ready.to_str().unwrap(),
    )
}
