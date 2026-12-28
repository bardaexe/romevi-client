// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! What the feed of ROME VI for other launchers takes and what it refuses, with a portal of its own
//! and keys made for each test.

use super::*;
use crate::net::release_manifest::testing::TestKey;
use serde_json::{json, Value};
use std::cell::Cell;
use std::io::Write;

/// A file of a package: its path and what is in it.
type Content = (String, String);

const NUI: &str = "framework/nui/romevi-nui.exe";
const PROGRAM: &str = "launcher/romevi.exe";

fn sha256(bytes: &[u8]) -> String {
    let digest = ring::digest::digest(&ring::digest::SHA256, bytes);
    digest.as_ref().iter().map(|b| format!("{b:02x}")).collect()
}

/// The files of a version, by path.
fn files_of(version: &str) -> Vec<Content> {
    let paths = [mod_home::IN_GAME[0], mod_home::IN_GAME[1], NUI, PROGRAM];
    let file = |path: &str| (path.to_owned(), format!("{path} of {version}"));
    paths.into_iter().map(file).collect()
}

fn zip_of(files: &[Content]) -> Vec<u8> {
    let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    for (path, content) in files {
        writer.start_file(path, options).unwrap();
        writer.write_all(content.as_bytes()).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

/// A portal with one release of the mod.
struct Fake {
    version: String,
    channel: &'static str,
    package: Vec<u8>,
    manifest: Option<String>,
    downloads: Cell<usize>,
}

impl Fake {
    fn payload(version: &str, package: &[u8]) -> Value {
        let files: Vec<Value> = (files_of(version).iter())
            .map(|(path, content)| json!({ "path": path, "sha256": sha256(content.as_bytes()) }))
            .collect();
        json!({ "format": 1, "product": "mod", "channel": "release", "platform": "windows",
            "version": version, "files": files,
            "package": { "name": FILE, "size": package.len(), "sha256": sha256(package) } })
    }

    fn of(version: &str, key: &TestKey) -> Self {
        let mut files = files_of(version);
        files.push((LIST.into(), "the portal reads this".into()));
        let package = zip_of(&files);
        Self {
            version: version.into(),
            channel: "release",
            manifest: Some(key.sign(&Self::payload(version, &package))),
            package,
            downloads: Cell::new(0),
        }
    }

    /// The same release with other bytes, and its manifest signed for them.
    fn with_package(mut self, package: Vec<u8>, key: &TestKey) -> Self {
        self.manifest = Some(key.sign(&Self::payload(&self.version, &package)));
        self.package = package;
        self
    }
}

impl Source for Fake {
    fn listed(&self) -> Result<Vec<u8>, String> {
        let entry = json!([{ "id": "1", "product": "mod", "channel": self.channel,
            "platform": "windows", "version": self.version, "file_name": FILE,
            "size": self.package.len(), "sha256": sha256(&self.package) }]);
        Ok(entry.to_string().into_bytes())
    }

    fn manifest(&self, _: &str) -> Result<Option<String>, String> {
        Ok(self.manifest.clone())
    }

    fn package(&self, _: &Build, to: &Path) -> Result<(), String> {
        self.downloads.set(self.downloads.get() + 1);
        std::fs::write(to, &self.package).map_err(|error| error.to_string())
    }
}

/// A home of its own, removed at the end.
struct Home(PathBuf);

impl Home {
    fn new(name: &str) -> Self {
        let folder =
            std::env::temp_dir().join(format!("romevi-feed-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        Self(folder)
    }

    fn bring(&self, source: &Fake, keys: &[&str]) -> Result<Option<String>, String> {
        bring(&self.0, Channel::Release, keys, source, &|| {})
    }

    fn versions(&self) -> Vec<String> {
        let name = |(_, folder): (Version, PathBuf)| {
            folder.file_name().unwrap().to_string_lossy().into_owned()
        };
        mod_home::installed(&self.0).into_iter().map(name).collect()
    }

    fn file(&self, version: &str, path: &str) -> PathBuf {
        mod_home::at(&self.0.join("versions").join(version), path)
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn brought(version: &str) -> Result<Option<String>, String> {
    Ok(Some(version.into()))
}

#[test]
fn a_newer_signed_version_is_laid_whole_and_an_older_one_never() {
    let home = Home::new("newer");
    let key = TestKey::new();
    let public = key.public();
    let keys = [public.as_str()];
    assert_eq!(
        home.bring(&Fake::of("0.2.0", &key), &keys),
        brought("0.2.0")
    );
    let folder = mod_home::newest(&home.0, &keys).unwrap();
    assert_eq!(folder, home.0.join("versions").join("0.2.0"));
    assert!(!folder.join(LIST).exists() && !home.0.join(MAKING).exists());
    // The same again and an older one: nothing is downloaded.
    for version in ["0.2.0", "0.1.9"] {
        let source = Fake::of(version, &key);
        assert_eq!(home.bring(&source, &keys), Ok(None), "{version}");
        assert_eq!(source.downloads.get(), 0);
    }
    // By its numbers, not its text. Two stay.
    for version in ["0.9.0", "0.10.0"] {
        assert_eq!(
            home.bring(&Fake::of(version, &key), &keys),
            brought(version)
        );
    }
    assert_eq!(home.versions(), ["0.10.0", "0.9.0"]);
}

#[test]
fn a_version_that_is_not_signed_for_this_download_is_refused() {
    let home = Home::new("refused");
    let (key, stranger) = (TestKey::new(), TestKey::new());
    let public = key.public();
    let keys = [public.as_str()];
    let unsigned = Fake {
        manifest: None,
        ..Fake::of("0.2.0", &key)
    };
    let mut cases = vec![
        ("no manifest", unsigned),
        ("a stranger's key", Fake::of("0.2.0", &stranger)),
    ];
    for (field, value) in [
        ("/product", json!("client")),
        ("/channel", json!("dev")),
        ("/platform", json!("linux")),
        ("/version", json!("0.3.0")),
        ("/package/sha256", json!("00".repeat(32))),
        ("/files", Value::Null),
        ("/files/0/path", json!("framework/another.dll")),
        ("/files/2/path", json!("../../outside.exe")),
        ("/files/2/path", json!("C:/outside.exe")),
    ] {
        let mut source = Fake::of("0.2.0", &key);
        let mut payload = Fake::payload("0.2.0", &source.package);
        *payload.pointer_mut(field).unwrap() = value;
        source.manifest = Some(key.sign(&payload));
        cases.push((field, source));
    }
    for (what, source) in cases {
        assert_eq!(home.bring(&source, &keys), Err(not_signed()), "{what}");
        assert_eq!(source.downloads.get(), 0, "{what}: not even downloaded");
    }
    // A launcher without a key takes nothing at all.
    assert_eq!(home.bring(&Fake::of("0.2.0", &key), &[]), Err(no_key()));
    assert_eq!(home.versions(), [""; 0]);
}

#[test]
fn a_package_that_is_not_what_its_manifest_says_leaves_nothing() {
    let home = Home::new("package");
    let key = TestKey::new();
    let public = key.public();
    let keys = [public.as_str()];
    let changed = |change: &dyn Fn(&mut Vec<Content>)| {
        let mut files = files_of("0.2.0");
        change(&mut files);
        zip_of(&files)
    };
    let packages = [
        ("a changed file", changed(&|files| files[0].1.push('x'))),
        ("a missing file", changed(&|files| drop(files.pop()))),
        (
            "one more file",
            changed(&|files| files.push(("extra.dll".into(), "x".into()))),
        ),
        (
            "a file outside",
            changed(&|files| files.push(("../../outside.dll".into(), "x".into()))),
        ),
        ("no ZIP", b"not a zip".to_vec()),
    ];
    for (what, package) in packages {
        let source = Fake::of("0.2.0", &key).with_package(package, &key);
        assert_eq!(home.bring(&source, &keys), Err(not_signed()), "{what}");
        assert_eq!(home.versions(), [""; 0], "{what}");
        assert!(!home.0.join(MAKING).exists(), "{what}");
    }
    assert!(!home.0.join("outside.dll").exists());
}

#[test]
fn a_changed_version_gets_its_files_back_in_place() {
    let home = Home::new("repair");
    let key = TestKey::new();
    let public = key.public();
    let keys = [public.as_str()];
    let source = Fake::of("0.2.0", &key);
    home.bring(&source, &keys).unwrap();
    let nui = home.file("0.2.0", NUI);
    std::fs::write(&nui, "something else").unwrap();
    // The game holds what it loaded: only the wrong file may be touched.
    let held = home.file("0.2.0", mod_home::IN_GAME[0]);
    let before = std::fs::metadata(&held).unwrap().modified().unwrap();
    assert_eq!(home.bring(&source, &keys), brought("0.2.0"));
    let content = |file: &Path| std::fs::read_to_string(file).unwrap();
    assert_eq!(content(&nui), format!("{NUI} of 0.2.0"));
    assert_eq!(
        std::fs::metadata(&held).unwrap().modified().unwrap(),
        before
    );
    // Something beside the launcher that is not ROME VI's goes; elsewhere it is left alone.
    let planted = home.file("0.2.0", "launcher/version.dll");
    let notes = home.file("0.2.0", "notes.txt");
    std::fs::write(&planted, "planted").unwrap();
    std::fs::write(&notes, "the player's").unwrap();
    assert_eq!(home.bring(&source, &keys), brought("0.2.0"));
    assert!(!planted.exists() && notes.exists());
    // Lost files, the manifest among them.
    std::fs::remove_file(&held).unwrap();
    std::fs::remove_file(home.file("0.2.0", mod_home::MANIFEST)).unwrap();
    assert_eq!(mod_home::newest(&home.0, &keys), None);
    assert_eq!(home.bring(&source, &keys), brought("0.2.0"));
    assert!(mod_home::newest(&home.0, &keys).is_some());
    assert_eq!(home.bring(&source, &keys), Ok(None));
}

#[test]
fn only_our_own_first_dll_is_renewed_and_never_by_its_name() {
    let home = Home::new("first-dll");
    let key = TestKey::new();
    let public = key.public();
    let keys = [public.as_str()];
    let mods = |name: &str, content: &str| {
        let folder = home.0.join("runtimes").join(name);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("romevi.dll"), content).unwrap();
        folder
    };
    let folder = home.0.join("versions").join("0.2.0");
    let known = format!(
        "{}\n{}\n",
        sha256(b"first of 0.1.0"),
        sha256(b"first of 0.2.0")
    );
    let files = [
        ("mods/romevi.dll", "first of 0.2.0"),
        ("mods/known.sha256", known.as_str()),
    ];
    let mut listed = Vec::new();
    for (path, content) in files {
        let file = mod_home::at(&folder, path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, content).unwrap();
        listed.push(json!({ "path": path, "sha256": sha256(content.as_bytes()) }));
    }
    let payload = json!({ "format": 1, "product": "mod", "channel": "release",
        "platform": "windows", "version": "0.2.0", "files": listed });
    std::fs::write(folder.join(mod_home::MANIFEST), key.sign(&payload)).unwrap();
    let folders = [
        mods("old", "first of 0.1.0"),
        mods("new", "first of 0.2.0"),
        mods("another's", "a mod that took the name"),
        home.0.join("runtimes").join("never-there"),
    ];
    let content = |folder: &Path| std::fs::read_to_string(folder.join("romevi.dll")).unwrap();
    // Not with a key the version is not signed with.
    let stranger = TestKey::new().public();
    assert_eq!(renew_in(&folders, &folder, &[&stranger]), 0);
    assert_eq!(content(&folders[0]), "first of 0.1.0");
    assert_eq!(renew_in(&folders, &folder, &keys), 1);
    assert_eq!(content(&folders[0]), "first of 0.2.0");
    assert_eq!(content(&folders[2]), "a mod that took the name");
    assert_eq!(
        std::fs::read_dir(&folders[0]).unwrap().count(),
        1,
        "no .new is left"
    );
    // One that cannot be swapped stays as it is: something of the .new's name is in the way.
    std::fs::write(folders[0].join("romevi.dll"), "first of 0.1.0").unwrap();
    std::fs::create_dir(folders[0].join("romevi.dll.new")).unwrap();
    assert_eq!(renew_in(&folders, &folder, &keys), 0);
    assert_eq!(content(&folders[0]), "first of 0.1.0");
    // A version from before has neither file: nothing happens.
    std::fs::remove_file(mod_home::at(&folder, "mods/known.sha256")).unwrap();
    assert_eq!(renew_in(&folders, &folder, &keys), 0);
}

#[test]
fn a_games_start_looks_once_and_a_few_times_more_after_failures() {
    let looks = |answers: &dyn Fn(u32) -> bool, there: bool| {
        let count = std::cell::Cell::new(0);
        let look = || {
            count.set(count.get() + 1);
            answers(count.get())
        };
        tries(&look, &|| there);
        count.get()
    };
    assert_eq!(looks(&|_| true, true), 1);
    assert_eq!(looks(&|look| look == 3, true), 3);
    assert_eq!(looks(&|_| false, true), TRIES);
    // The game ended while it waited.
    assert_eq!(looks(&|_| false, false), 1);
}

#[test]
fn only_the_channel_followed_counts() {
    let home = Home::new("channel");
    let key = TestKey::new();
    let public = key.public();
    let source = Fake {
        channel: "dev",
        ..Fake::of("0.2.0", &key)
    };
    assert_eq!(home.bring(&source, &[&public]), Ok(None));
}

/// Not a test of the code: a package made on this PC, looked at as the launcher looks at it. The home it
/// lies in is `ROMEVI_CHECK_HOME`, and the launcher is built with its key (`ROMEVI_MOD_KEY`).
#[test]
#[ignore]
fn a_package_made_on_this_pc_is_whole() {
    let home = PathBuf::from(std::env::var_os("ROMEVI_CHECK_HOME").expect("ROMEVI_CHECK_HOME"));
    let folder = mod_home::next(&home).expect("a version the game would load");
    let manifest = mod_home::manifest(&folder, &mod_home::keys()).unwrap();
    println!("{}: {} files", folder.display(), manifest.files.len());
    assert_eq!(wrong(&folder, &manifest), [""; 0]);
    assert_eq!(strange(&folder, &manifest).len(), 0);
    for path in ["launcher/romevi.exe", NUI] {
        assert!(mod_home::checked(&folder, path).is_ok(), "{path}");
    }
    let protocol = crate::online::build_protocol::of_package(&folder);
    println!("protocol {protocol:?}");
    assert!(protocol.is_some());
    // The file for the player's mods folder, known as ours by the version after it.
    let (_, first, known) = mod_home::first_dlls(&folder, &mod_home::keys()).expect("romevi.dll");
    println!("romevi.dll {first}, one of {} known", known.len());
    assert!(known.contains(&first));
}
