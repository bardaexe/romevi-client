// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Links to a project's repository: GitHub ids, clone links, website links with a branch and
//! folder, read into the parts the launcher needs.

use crate::core::text::valid_branch;

/// A link id is the clone URL, then `#folder` when the project is one folder of the repo.
pub(crate) fn repo_link_parts(repo: &str) -> (&str, Option<&str>) {
    match repo.split_once('#') {
        Some((url, folder)) if repo.contains("://") && !folder.is_empty() => (url, Some(folder)),
        _ => (repo, None),
    }
}

/// A repo link the player pasted: the project id, and the branch the link pointed at.
#[derive(Debug, PartialEq)]
pub(crate) struct GitLink {
    pub repo: String,
    pub branch: Option<String>,
}

/// A clone link from a link the player pasted, which may be a page of the repo's website
/// (GitHub `/tree/<branch>/<folder>`, GitLab `/-/tree/...`, Codeberg, Gitea and Forgejo
/// `/src/branch/...`, Bitbucket `/src/...`): the branch and folder are taken from it.
/// A link to one folder keeps it as `#folder`, so only that folder is checked out.
pub(crate) fn parse_git_link(link: &str) -> Option<GitLink> {
    let repo = parse_git_repo(link)?;
    let plain = GitLink { repo, branch: None };
    let link = link.trim();
    let full = if link.contains("://") {
        link.to_owned()
    } else {
        format!("https://{link}")
    };
    let Ok(mut url) = url::Url::parse(&full) else {
        return Some(plain);
    };
    if !matches!(url.scheme(), "https" | "http") {
        return Some(plain);
    }
    let host = url.host_str().unwrap_or_default().to_ascii_lowercase();
    let Some(segments) = url.path_segments() else {
        return Some(plain);
    };
    let segments: Vec<String> = segments
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect();
    let Some((base, branch, folder)) = split_browse_path(&host, &segments) else {
        return Some(plain);
    };
    if branch.as_deref().is_some_and(|b| !valid_branch(b)) {
        return None;
    }
    let folder_ok = |folder: &str| {
        folder.split('/').all(|part| {
            !part.is_empty()
                && part != "."
                && part != ".."
                && part
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
        })
    };
    if folder.as_deref().is_some_and(|f| !folder_ok(f)) {
        return None;
    }
    url.set_path(&segments[..base].join("/"));
    let repo = match folder {
        // GitHub stays `owner/name`; other sites keep the clone link.
        None => parse_git_repo(url.as_str())?,
        Some(folder) => format!("{}#{folder}", url.as_str().trim_end_matches('/')),
    };
    Some(GitLink { repo, branch })
}

/// Where a repo website's page path splits: (segments of the repo itself, branch, folder).
pub(crate) fn split_browse_path(
    host: &str,
    segments: &[String],
) -> Option<(usize, Option<String>, Option<String>)> {
    /// The segments of a repository on most sites: owner and name. The page's kind (`tree`,
    /// `blob`, `src`) follows them.
    const OWNER_AND_NAME: usize = 2;
    let rest = |from: usize| (segments.len() > from).then(|| segments[from..].join("/"));
    // GitLab: <group/.../project>/-/tree|blob/<branch>/<folder>
    if let Some(dash) = segments.iter().position(|s| s == "-") {
        if dash >= OWNER_AND_NAME
            && matches!(
                segments.get(dash + 1).map(String::as_str),
                Some("tree" | "blob")
            )
        {
            return Some((dash, segments.get(dash + 2).cloned(), rest(dash + 3)));
        }
        return None;
    }
    let kind = OWNER_AND_NAME;
    if segments.len() <= kind {
        return None;
    }
    let after_kind = |offset: usize| segments.get(kind + offset);
    match segments[kind].as_str() {
        // SourceHut: ~<owner>/<name>/tree/<branch>/item/<folder>
        "tree" if host == "git.sr.ht" => {
            let folder = (after_kind(2).map(String::as_str) == Some("item"))
                .then(|| rest(kind + 3))
                .flatten();
            Some((OWNER_AND_NAME, after_kind(1).cloned(), folder))
        }
        // GitHub, GitHub Enterprise, Gitee: <owner>/<name>/tree|blob/<branch>/<folder>
        "tree" | "blob" => Some((OWNER_AND_NAME, after_kind(1).cloned(), rest(kind + 2))),
        // Gitea, Forgejo, Codeberg: <owner>/<name>/src/branch|tag|commit/<ref>/<folder>
        "src" if matches!(after_kind(1).map(String::as_str), Some("branch" | "tag")) => {
            Some((OWNER_AND_NAME, after_kind(2).cloned(), rest(kind + 3)))
        }
        "src" if after_kind(1).map(String::as_str) == Some("commit") => {
            Some((OWNER_AND_NAME, None, rest(kind + 3)))
        }
        // Bitbucket: <owner>/<name>/src/<branch>/<folder>
        "src" if host == "bitbucket.org" => {
            Some((OWNER_AND_NAME, after_kind(1).cloned(), rest(kind + 2)))
        }
        _ => None,
    }
}

/// `owner/name` from a GitHub link or `owner/name` itself.
pub(crate) fn parse_git_repo(link: &str) -> Option<String> {
    let link = link.trim();
    let normalized;
    let link = if !link.contains("://")
        && link.split('/').next()?.contains('.')
        && !link.starts_with("github.com/")
    {
        normalized = format!("https://{link}");
        &normalized
    } else {
        link
    };
    if !link.contains("://") {
        return parse_repo(link);
    }
    let mut url = url::Url::parse(link).ok()?;
    if !matches!(url.scheme(), "https" | "http" | "ssh" | "git")
        || url.host_str().is_none()
        || (url.scheme() != "ssh" && !url.username().is_empty())
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return None;
    }
    let path = url.path().trim_end_matches('/').to_owned();
    if path.is_empty() {
        return None;
    }
    if url.host_str() == Some("github.com")
        && matches!(url.scheme(), "https" | "http")
        && url.port().is_none()
    {
        return parse_repo(url.as_str());
    }
    url.set_path(&path);
    Some(url.into())
}

pub(crate) fn parse_repo(link: &str) -> Option<String> {
    let trimmed = link.trim().trim_end_matches('/').trim_end_matches(".git");
    let path = trimmed
        .strip_prefix("https://github.com/")
        .or_else(|| trimmed.strip_prefix("http://github.com/"))
        .or_else(|| trimmed.strip_prefix("github.com/"))
        .unwrap_or(trimmed);
    let mut parts = path.split('/');
    let (owner, name) = (parts.next()?, parts.next()?);
    let ok = |part: &str| {
        part.chars().any(|c| c.is_ascii_alphanumeric())
            && part
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
    };
    (ok(owner) && ok(name)).then(|| format!("{owner}/{name}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(test)]
    use crate::projects::model::test_project;
    use crate::projects::Project;

    #[test]
    fn repo_website_links_become_clone_links_with_branch_and_folder() {
        let link = |s: &str| parse_git_link(s).map(|l| (l.repo, l.branch));
        assert_eq!(
            link("https://codeberg.org/fheiofhoehio/whipcream/src/branch/main/Whiplash-NVIDIA/"),
            Some((
                "https://codeberg.org/fheiofhoehio/whipcream#Whiplash-NVIDIA".into(),
                Some("main".into())
            ))
        );
        assert_eq!(
            link("https://codeberg.org/owner/project"),
            Some(("https://codeberg.org/owner/project".into(), None))
        );
        assert_eq!(
            link("https://codeberg.org/owner/project/src/branch/dev"),
            Some((
                "https://codeberg.org/owner/project".into(),
                Some("dev".into())
            ))
        );
        assert_eq!(
            link("https://github.com/Owner/Project/tree/dev"),
            Some(("Owner/Project".into(), Some("dev".into())))
        );
        assert_eq!(
            link("https://github.com/Owner/Project/tree/main/sub/dir"),
            Some((
                "https://github.com/Owner/Project#sub/dir".into(),
                Some("main".into())
            ))
        );
        assert_eq!(
            link("https://gitlab.com/group/sub/project/-/tree/main/game"),
            Some((
                "https://gitlab.com/group/sub/project#game".into(),
                Some("main".into())
            ))
        );
        assert_eq!(
            link("https://bitbucket.org/owner/project/src/main/"),
            Some((
                "https://bitbucket.org/owner/project".into(),
                Some("main".into())
            ))
        );
        assert_eq!(
            link("https://github.com/Owner/Project.git"),
            Some(("Owner/Project".into(), None))
        );
        assert!(link("https://codeberg.org/o/p/src/branch/main/a%20b").is_none());
        assert_eq!(
            link("https://git.sr.ht/~someone/project/tree/main/item/game"),
            Some((
                "https://git.sr.ht/~someone/project#game".into(),
                Some("main".into())
            ))
        );
        assert_eq!(
            link("https://gitee.com/owner/project/tree/master"),
            Some((
                "https://gitee.com/owner/project".into(),
                Some("master".into())
            ))
        );
        assert_eq!(
            link("https://git.example.org/owner/project.git"),
            Some(("https://git.example.org/owner/project.git".into(), None))
        );
        let project = |repo: &str| Project {
            repo: repo.into(),
            ..test_project()
        };
        let nested = project("https://codeberg.org/o/p#Whiplash-NVIDIA");
        assert_eq!(nested.clone_url(), "https://codeberg.org/o/p");
        assert_eq!(nested.subdir(), Some("Whiplash-NVIDIA"));
        assert_eq!(project("Owner/Project").subdir(), None);
    }

    #[test]
    fn custom_git_links_preserve_non_github_paths_and_old_github_ids() {
        assert_eq!(
            parse_git_repo("https://github.com/Owner/Project.git").as_deref(),
            Some("Owner/Project")
        );
        assert_eq!(
            parse_git_repo("Owner/Project").as_deref(),
            Some("Owner/Project")
        );
        assert_eq!(
            parse_git_repo("gitlab.example.org/group/SubGroup/Project.git").as_deref(),
            Some("https://gitlab.example.org/group/SubGroup/Project.git")
        );
        assert_eq!(
            parse_git_repo("ssh://git@192.0.2.1:2222/group/project.git").as_deref(),
            Some("ssh://git@192.0.2.1:2222/group/project.git")
        );
        for invalid in [
            "file:///C:/",
            "ext::cmd/path",
            "https://user:password@git.example/repo",
            "https://git.example/",
        ] {
            assert!(parse_git_repo(invalid).is_none(), "{invalid}");
        }
    }
}
