// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The bulk queue with real Git and Cargo, in its own process and workspace.

use crate::app::bulk::BulkKind;
use crate::app::parallel_install_tests::{git, in_own_process, make_project, test_install};
use crate::app::App;
use crate::core::dirs::set_install_dir;
use crate::core::notify::Ctx;
use crate::projects::installed::built_file;
use crate::projects::installed::project_installed;
use crate::projects::installed::repo_state;
use crate::settings::Saved;
use std::fs;
use std::time::Instant;

const FIXTURE_ROOT: &str = "ROMEVI_TEST_BULK_ROOT";
/// The longest the test's queue may take.
const QUEUE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(120);
/// How often the test moves the queue on.
const QUEUE_POLL: std::time::Duration = std::time::Duration::from_millis(50);

const TEST_NAME: &str = "app::bulk_tests::updates_uninstalls_and_installs_run_one_after_another";

fn finish(app: &mut App) {
    let end = Instant::now() + QUEUE_TIMEOUT;
    while app.jobs.bulk.as_ref().unwrap().running() {
        assert!(Instant::now() < end, "the queue did not finish");
        // Never two at a time.
        assert!(app.jobs.builds.running() <= 1);
        app.advance_bulk();
        std::thread::sleep(QUEUE_POLL);
    }
}

#[cfg(feature = "updater")]
#[test]
fn updates_uninstalls_and_installs_run_one_after_another() {
    let Some(root) = in_own_process(FIXTURE_ROOT, TEST_NAME) else {
        return;
    };
    set_install_dir(root.join("workspace").to_str().unwrap());
    let ctx = Ctx::new(|| {});
    let names = ["bulk_good", "bulk_broken", "bulk_current", "bulk_other"];
    let projects = names.map(|name| make_project(&root, name));
    for project in &projects {
        test_install(&ctx, project, &root);
    }
    // Two have a new commit that builds, one a new commit that does not, one none.
    for (name, code) in [
        ("bulk_good", "fn main() { println!(\"new\"); }\n"),
        ("bulk_broken", "fn main() { this does not build }\n"),
        ("bulk_other", "fn main() { println!(\"new too\"); }\n"),
    ] {
        fs::write(root.join(name).join("src/main.rs"), code).unwrap();
        git(&root.join(name), &["commit", "-qam", "New version"]);
    }
    let mut app = App::without_background(
        ctx,
        Saved {
            custom: projects.to_vec(),
            ..Saved::default()
        },
    );
    // The library lists only what its list holds (the channels): the test projects go there.
    *app.library.projects.lock().unwrap() = Some(Ok(projects.to_vec()));
    for project in &projects {
        let state = repo_state(project);
        app.library
            .repos
            .lock()
            .unwrap()
            .insert(project.repo.clone(), state);
    }
    let repos: Vec<String> = projects.iter().map(|p| p.repo.clone()).collect();
    let built = |repo: &str| fs::read_to_string(built_file(repo)).unwrap();
    let before: Vec<String> = repos.iter().map(|repo| built(repo)).collect();

    app.start_bulk(BulkKind::Update, repos.clone()).unwrap();
    // Pressed again while it runs: the same projects join the queue once (#334); a warm-up waits.
    app.start_bulk(BulkKind::Update, repos.clone()).unwrap();
    assert_eq!(app.jobs.bulk.as_ref().unwrap().total, 4);
    assert!(app.start_bulk(BulkKind::Warm, repos.clone()).is_err());
    finish(&mut app);
    let bulk = app.jobs.bulk.as_ref().unwrap();
    assert_eq!((bulk.total, bulk.done), (4, 2));
    let failed: Vec<(&str, bool)> = bulk
        .failed
        .iter()
        .map(|f| (f.repo.as_str(), f.reason.is_some()))
        .collect();
    // The broken one failed in its build; the current one had nothing to do. Neither stopped the rest.
    assert_eq!(
        failed,
        [(repos[1].as_str(), false), (repos[2].as_str(), true)]
    );
    for (i, repo) in repos.iter().enumerate() {
        assert_eq!(built(repo) != before[i], i == 0 || i == 3, "{repo}");
        assert!(project_installed(repo), "{repo} is no longer installed");
    }

    app.start_bulk(
        BulkKind::Uninstall,
        vec![repos[0].clone(), repos[2].clone()],
    )
    .unwrap();
    finish(&mut app);
    assert_eq!(app.jobs.bulk.as_ref().unwrap().done, 2);
    assert_eq!(
        repos
            .iter()
            .map(|r| project_installed(r))
            .collect::<Vec<_>>(),
        [false, true, false, true]
    );

    // Installed again, together; one already installed is noted and skipped.
    app.start_bulk(
        BulkKind::Install,
        vec![repos[0].clone(), repos[1].clone(), repos[2].clone()],
    )
    .unwrap();
    finish(&mut app);
    let bulk = app.jobs.bulk.as_ref().unwrap();
    assert_eq!((bulk.done, bulk.failed.len()), (2, 1));
    assert_eq!(bulk.failed[0].repo, repos[1]);
    assert!(repos.iter().all(|r| project_installed(r)));
}
