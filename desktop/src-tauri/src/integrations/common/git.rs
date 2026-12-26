/*
 * Silex website builder - desktop app.
 * Copyright (c) 2023 lexoyo and Silex Labs foundation
 *
 * This program is free software: you can redistribute it and/or modify
 * it under the terms of the GNU Affero General Public License as published by
 * the Free Software Foundation, version 3 of the License.
 */

//! The git of the user, and what it knows about a website
//!
//! Sending a website somewhere is somebody else's network, keys and passwords,
//! and the git of the user already knows all three: only sending and taking in
//! start it. What the repository says is read without starting a program, a
//! save asks it every time. Making versions of a website is
//! the server's, not this.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use git2::{ConfigLevel, ErrorCode, Oid};
use silex_server::{repository, TEMPLATE_REMOTE};

use super::address::is_plain_host;
use super::cli;
use super::remote::{redact, Remote};
use super::run::{failure, run, run_fetch, run_transfer_verbatim};
use crate::held::held;
use crate::integrations::integration::{
    Integration, RemoteWebsite, Step, StepAction, StepState, SyncError, Synced,
};
use crate::integrations::IntegrationState;
use crate::locales::{key, AHEAD, BEHIND, DIVERGED, NOT_PUSHED, PUSHED, SYNC};
use silex_server::said::Said;

/// Every remote of the repository, with the URL it was given
///
/// Read from the config rather than with `Repository::find_remote`, which
/// applies insteadOf rewrites: the host is told from what the user wrote.
fn remotes(site: &Path) -> Vec<(String, String)> {
    let Some(config) = repository(site)
        .ok()
        .and_then(|repo| repo.config().ok())
        .and_then(|config| config.open_level(ConfigLevel::Local).ok())
    else {
        return Vec::new();
    };
    let Ok(configured) = config.entries(Some(r"^remote\..*\.url$")) else {
        return Vec::new();
    };

    let mut found: Vec<(String, String)> = Vec::new();
    let _ = configured.for_each(|entry| {
        let (Ok(setting), Ok(url)) = (entry.name(), entry.value()) else {
            return;
        };
        let name = setting
            .strip_prefix("remote.")
            .and_then(|rest| rest.strip_suffix(".url"));
        let Some(name) = name else {
            return;
        };
        let url = url.trim();
        // A remote can be given several URLs, and git sends to the first
        if name.is_empty() || url.is_empty() || found.iter().any(|(known, _)| known == name) {
            return;
        }
        found.push((name.to_string(), url.to_string()));
    });
    found
}

/// The remote a website is published to: `origin` when there is one, the first
/// the user configured otherwise, never `upstream`
///
/// A repository set up by hand does not always call it `origin`, and reading
/// that name alone leaves those websites publishing nothing at all. `upstream`
/// is the template a website was made from, which publishing must not replace.
fn published_to(site: &Path) -> Option<(String, String)> {
    let remotes = remotes(site);
    remotes
        .iter()
        .find(|(name, _)| name == "origin")
        .or_else(|| remotes.iter().find(|(name, _)| name != TEMPLATE_REMOTE))
        .cloned()
}

pub fn remote_name(site: &Path) -> Option<String> {
    published_to(site).map(|(name, _)| name)
}

/// As the user wrote it
pub fn remote_url(site: &Path) -> Option<String> {
    published_to(site).map(|(_, url)| url)
}

/// The git of this machine, looked for until it is found and kept
///
/// Not an integration: nothing to turn on, nothing to remember. Asked its
/// version rather than taken on sight, because a file being there does not
/// mean it runs.
fn git_path() -> Option<PathBuf> {
    let mut kept = held(&GIT);
    if kept.is_none() {
        let found = super::programs::users_own("git");
        // One that is there but does not run is not asked again: on macOS it
        // is the stub offering the developer tools, in a dialog at every save
        *kept = found.map(|program| {
            run(&program, &std::env::temp_dir(), &["--version"])
                .is_ok()
                .then_some(program)
        });
    }
    kept.clone().flatten()
}

/// Not looked for yet, there but not running, or found
static GIT: Mutex<Option<Option<PathBuf>>> = Mutex::new(None);

/// So that a git installed while Silex runs is found
pub(crate) fn forget() {
    *held(&GIT) = None;
}

/// The id of the step of git, among the steps of an integration that sends
/// with it
pub const STEP: &str = "git";

/// Git, as a step of setting up an integration that sends with it
pub(crate) fn step() -> Step {
    #[cfg(target_os = "macos")]
    let (manual, action) = (
        "https://git-scm.com/downloads/mac",
        StepAction::Install {
            opens_installer: true,
        },
    );
    #[cfg(target_os = "windows")]
    let manual = "https://git-scm.com/downloads/win";
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let manual = "https://git-scm.com/downloads/linux";
    #[cfg(not(target_os = "macos"))]
    let action = StepAction::OpenUrl { url: manual };
    let state = state();
    let detail = match state {
        StepState::Missing => Some(key!("{program} is not on this computer.")),
        StepState::Broken => Some(key!("{program} is on this computer but does not start.")),
        _ => None,
    };
    Step {
        id: STEP,
        name: "git",
        text: key!("Git is a free and open source distributed version control system."),
        about: Some("https://git-scm.com"),
        manual,
        state,
        detail: detail.map(|sentence| Said::new(sentence).with("program", "git")),
        action,
    }
}

#[cfg(not(target_os = "macos"))]
fn state() -> StepState {
    match super::programs::users_own("git") {
        None => StepState::Missing,
        Some(_) if git_path().is_none() => StepState::Broken,
        Some(_) => StepState::Done,
    }
}

/// Without running the git of /usr/bin when the developer tools of Apple are
/// not there: it is a stub, and running it opens the dialog of Apple that
/// installs them
#[cfg(target_os = "macos")]
fn state() -> StepState {
    match super::programs::users_own("git") {
        None => StepState::Missing,
        Some(_) if only_the_stub_of_apple() => StepState::Missing,
        Some(_) if git_path().is_none() => StepState::Broken,
        Some(_) => StepState::Done,
    }
}

/// The steps of an integration that sends with git: git first, as its CLI
/// may run git
pub(crate) fn steps_with_cli<I: Integration + ?Sized>(
    integration: &I,
    state: &IntegrationState,
    text: &'static str,
    about: Option<&'static str>,
) -> Vec<Step> {
    vec![step(), cli::step(integration, state, text, about)]
}

/// The CLI of an integration that sends with git, checked only once git is
/// there: a CLI that runs git, even to tell its version, opens the
/// installer of Apple on a Mac without the developer tools
pub(crate) fn check_cli_after_git<I: Integration + ?Sized>(
    integration: &I,
    data_dir: &Path,
    state: &mut IntegrationState,
    look_again: bool,
) -> bool {
    #[cfg(target_os = "macos")]
    if only_the_stub_of_apple() {
        return cli::locate(integration, data_dir, state, look_again);
    }
    cli::check(integration, data_dir, state, look_again)
}

/// What the steps of `steps_with_cli` offer
pub(crate) fn run_step_with_cli<I: Integration + ?Sized>(
    integration: &I,
    data_dir: &Path,
    id: &str,
) -> Result<(), Said> {
    match id {
        cli::STEP => cli::install(integration, data_dir),
        #[cfg(target_os = "macos")]
        STEP => install(),
        _ => Err(Said::raw(format!(
            "{} has no step {}",
            integration.name(),
            id
        ))),
    }
}

/// The only git here is the stub of Apple, which opens its installer when run
#[cfg(target_os = "macos")]
pub(crate) fn only_the_stub_of_apple() -> bool {
    super::programs::users_own("git").is_some_and(|git| git == Path::new("/usr/bin/git"))
        && !developer_tools_have_git()
}

/// `xcode-select -p` still answers once the folder it names is gone
#[cfg(target_os = "macos")]
fn developer_tools_have_git() -> bool {
    run(
        Path::new("/usr/bin/xcode-select"),
        &std::env::temp_dir(),
        &["-p"],
    )
    .is_ok_and(|folder| Path::new(folder.trim()).join("usr/bin/git").is_file())
}

/// Opens the dialog of Apple that installs the developer tools, without
/// waiting for it
#[cfg(target_os = "macos")]
pub(crate) fn install() -> Result<(), Said> {
    tracing::info!("Asking macOS to install the developer tools of Apple");
    forget();
    std::process::Command::new("/usr/bin/xcode-select")
        .arg("--install")
        .spawn()
        .map(|_| ())
        .map_err(Said::raw)
}

/// Push the branch, and the tag when there is one
///
/// A tag nothing was pushed with would be left behind at every failed
/// attempt, so it goes with the failure.
///
/// `config` is set for this command only, as `name=value`.
pub fn push(site: &Path, tag: Option<&str>, config: &[String]) -> Result<(), SyncError> {
    let (git, remote) = git_and_remote(site)?;
    let pushed = push_branch(&git, site, &remote, tag, config);
    if pushed.is_err() {
        if let Some(tag) = tag {
            silex_server::untag(site, tag);
        }
    }
    pushed
}

/// Copy one of the websites a server listed into a folder that does not exist yet, and answer its name
///
/// `listed` gives each website with its address.
/// The address never comes from the dashboard: any page on localhost could name another.
///
/// `config` is set for this command only, as `name=value`.
pub fn clone(
    listed: Vec<(RemoteWebsite, String)>,
    id: &str,
    account: &str,
    into: &Path,
    config: &[String],
) -> Result<String, String> {
    let (website, url) = listed
        .into_iter()
        .find(|(website, _)| website.id == id)
        .ok_or_else(|| format!("No Silex website {} on {}", id, account))?;
    let git = git_path().ok_or_else(|| {
        "Silex could not find git on this computer, and it is git that copies a website from its host."
            .to_string()
    })?;
    let into = into.to_string_lossy();
    let args = with_config(config, &["clone", "--end-of-options", &url, &into]);
    let ran = run_transfer_verbatim(&git, &std::env::temp_dir(), &args)?;
    if ran.failed {
        return Err(failure(&git, &ran));
    }
    Ok(website.name)
}

/// git signed in to a host by a program, called with `get` for the account it
/// keeps there
///
/// For one command, as its `config`: the terminal of the user keeps working
/// as it did.
pub fn signed_in_by(host: &str, program: &Path, get: &[&str]) -> Vec<String> {
    // Written into a `-c name=value` of git, where it could move the `=`
    if !is_plain_host(host) {
        return Vec::new();
    }
    // git hands the helper to a shell
    let quoted = |word: &str| format!("'{}'", word.replace('\'', r"'\''"));
    let command: Vec<String> = std::iter::once(program.display().to_string().as_str())
        .chain(get.iter().copied())
        .map(quoted)
        .collect();
    vec![
        // The helpers of the user would answer first, with a token of their
        // own, and keep the one of the program once it worked
        format!("credential.https://{host}.helper="),
        // git also asks its helpers to store and to erase
        format!(
            "credential.https://{host}.helper=!f() {{ test \"$1\" != get || {}; }}; f",
            command.join(" ")
        ),
    ]
}

/// What git says of a token that expired or was revoked, in words a user can act on
///
/// `config` is the one git ran with.
pub fn signed_out(error: SyncError, site: &Path, config: &[String]) -> SyncError {
    match error {
        SyncError::Other(why) if !config.is_empty() && refused_credentials(&why) => {
            SyncError::Other(not_accepted(site))
        }
        error => error,
    }
}

pub fn not_accepted(site: &Path) -> String {
    let host = host(site).unwrap_or_default();
    format!(
        "{host} did not accept your account: the sign-in may have expired or been revoked. Sign in to {host} again in Integrations."
    )
}

fn refused_credentials(why: &str) -> bool {
    [
        "Authentication failed",
        "could not read Username",
        "could not read Password",
        "Permission denied (publickey",
    ]
    .iter()
    .any(|said| why.contains(said))
}

/// Link a website that is sent nowhere yet to the repository `make` creates
///
/// `make` answers the address of that repository.
pub fn link(site: &Path, make: impl FnOnce() -> Result<String, Said>) -> Result<(), Said> {
    // Before anything is made on the server, where it would stay
    if let Some(sent_to) = remote_url(site) {
        return Err(Said::raw(format!(
            "This website is already sent to {}",
            redact(&sent_to)
        )));
    }
    // git sends commits, and a new website has none until its first save
    silex_server::version(site, "Create website").map_err(Said::raw)?;
    let url = make()?;
    repository(site)
        .and_then(|repo| repo.remote("origin", &url).map(|_| ()))
        .map_err(|e| Said::raw(e.message()))
}

pub fn name_taken(name: &str, server: &str) -> Said {
    Said::new(key!(
        "A project for a website named “{name}” already exists on {server}. Change the name of the website, then try again."
    ))
    .with("name", name)
    .with("server", server)
}

/// Fast-forward only: a website that moved on both here and there is left
/// to its user and the git client they already have.
///
/// False only once it is known that nothing is left to push: what could not be
/// compared is an error.
pub fn sync(site: &Path, config: &[String]) -> Result<bool, SyncError> {
    let (git, remote) = git_and_remote(site)?;
    // Fetched then merged rather than pulled: only the fetch reaches a
    // network, and `pull` reads settings of the user that are not Silex's
    // business to inherit.
    let args = with_config(config, &["fetch", "--end-of-options", &remote]);
    run_fetch(&git, site, &args).map_err(SyncError::Other)?;
    let Some((ahead, behind, upstream)) = compared(site, &remote)? else {
        // Never sent: all of it is left to push
        return Ok(true);
    };
    if behind == 0 {
        return Ok(ahead > 0);
    }
    run(&git, site, &["merge", "--ff-only", &upstream.to_string()]).map_err(|why| {
        if ahead > 0 {
            SyncError::ChangedElsewhere(why)
        } else {
            SyncError::Other(why)
        }
    })?;
    Ok(false)
}

/// The host of the remote the website is sent to
pub fn host(site: &Path) -> Option<String> {
    Remote::of(site).map(|remote| remote.host)
}

pub fn synced(site: &Path, repo: Option<String>) -> Option<Synced> {
    let sync = || Some(Said::new(SYNC));
    let (label, action, changes_url) = match compared(site, &remote_name(site)?).ok()? {
        None => (Said::new(NOT_PUSHED), sync(), None),
        Some((0, 0, _)) => (Said::new(PUSHED), None, None),
        Some((ahead, 0, _)) => (
            Said::new(AHEAD).with_number("count", ahead as u64),
            sync(),
            None,
        ),
        Some((0, behind, _)) => (
            Said::new(BEHIND).with_number("count", behind as u64),
            sync(),
            None,
        ),
        // Fast-forward only: syncing could only be refused
        Some(_) => (Said::new(DIVERGED), None, repo),
    };
    Some(Synced {
        label,
        action,
        changes_url,
    })
}

/// HEAD against `refs/remotes`, git's own record of where the remote branch
/// was at the last push or fetch, so nothing here needs a network: ahead,
/// behind and the remote commit, or None when it was never sent
fn compared(site: &Path, remote: &str) -> Result<Option<(usize, usize, Oid)>, SyncError> {
    let other = |e: git2::Error| SyncError::Other(e.message().to_string());
    let repo = repository(site).map_err(other)?;
    let head = match repo.head() {
        Ok(head) => head,
        // No commit yet: nothing here to send, nothing to take in on top of
        Err(e) if e.code() == ErrorCode::UnbornBranch => return Ok(Some((0, 0, Oid::ZERO_SHA1))),
        Err(e) => return Err(other(e)),
    };
    let (true, Some(local), Ok(branch)) = (head.is_branch(), head.target(), head.shorthand())
    else {
        return Err(SyncError::Other(format!(
            "{} is not on a branch",
            site.display()
        )));
    };
    // Rather than `@{u}`, which a website published before Silex set it, or
    // whose first push failed, does not have
    let Ok(upstream) = repo.revparse_single(&format!("refs/remotes/{}/{}", remote, branch)) else {
        return Ok(None);
    };
    let (ahead, behind) = repo
        .graph_ahead_behind(local, upstream.id())
        .map_err(other)?;
    Ok(Some((ahead, behind, upstream.id())))
}

fn git_and_remote(site: &Path) -> Result<(PathBuf, String), SyncError> {
    let git = git_path().ok_or_else(|| {
        SyncError::Other(
            "Silex could not find git on this computer, and it is git that sends a website to its host."
                .to_string(),
        )
    })?;
    let remote =
        remote_name(site).ok_or_else(|| SyncError::Other(NOWHERE_TO_SEND_IT.to_string()))?;
    Ok((git, remote))
}

/// Send the branch, saying so plainly when the remote moved on
///
/// Nothing is merged or rebased here: a merge Silex started would leave the
/// folder in a state its user has no terminal to get out of.
fn push_branch(
    git: &Path,
    site: &Path,
    remote: &str,
    tag: Option<&str>,
    config: &[String],
) -> Result<(), SyncError> {
    let mut args = vec!["push", "--porcelain", "--set-upstream"];
    // A tag that leaves without its branch starts a build of a commit the
    // branch does not have
    if tag.is_some() {
        args.push("--atomic");
    }
    // The remote's name comes from .git/config: never read as an option
    args.extend(["--end-of-options", remote, "HEAD"]);
    // Together, because two pushes mean two handshakes with the host. In
    // full, or a branch of the same name makes git refuse to choose
    let tag = tag.map(|tag| format!("refs/tags/{tag}"));
    args.extend(tag.as_deref());
    let args = with_config(config, &args);
    let ran = run_transfer_verbatim(git, site, &args).map_err(SyncError::Other)?;
    if !ran.failed {
        return Ok(());
    }
    Err(refusal(&ran.stdout, failure(git, &ran)))
}

fn with_config<'a>(config: &'a [String], command: &[&'a str]) -> Vec<&'a str> {
    config
        .iter()
        .flat_map(|set| ["-c", set.as_str()])
        .chain(command.iter().copied())
        .collect()
}

/// Why git refused, read from `--porcelain`, which writes one line per ref as
/// `<flag> \t <from>:<to> \t <summary> (<reason>)`
///
/// The reason is the host's own words after `[remote rejected]`, and git's
/// after `[rejected]`.
fn refusal(porcelain: &str, why: String) -> SyncError {
    for summary in porcelain.lines().filter_map(|line| line.split('\t').nth(2)) {
        match summary.split_once(" (") {
            Some(("[remote rejected]", _)) => return SyncError::RefusedByHost(why),
            Some(("[rejected]", "fetch first)" | "non-fast-forward)")) => {
                return SyncError::ChangedElsewhere(why)
            }
            _ => {}
        }
    }
    SyncError::Other(why)
}

/// Said when a website has no repository to go to
///
/// One sentence for one situation, and none of the words the user cannot see
/// in Silex. "Remote" least of all.
pub const NOWHERE_TO_SEND_IT: &str =
    "Silex does not know where to send this website. Open it again from the list of websites, or check where it is kept.";
