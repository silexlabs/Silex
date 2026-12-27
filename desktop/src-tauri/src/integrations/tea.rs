/*
 * Silex website builder - desktop app.
 * Copyright (c) 2023 lexoyo and Silex Labs foundation
 *
 * This program is free software: you can redistribute it and/or modify
 * it under the terms of the GNU Affero General Public License as published by
 * the Free Software Foundation, version 3 of the License.
 */

//! The Forgejo command line

use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use silex_server::said::Said;
use silex_server::{OptionsField, OptionsForm, PublicationOptions, WEBSITE_URL};

use super::common::address::host_of;
use super::common::git;
use super::common::install::{Archive, Release};
use super::common::pipeline::{ensure_pipeline_file, rebase_lines, write_build_files};
use super::common::remote::Remote;
use super::common::run::{run, run_change, run_fetch, run_waiting, Waiting};
use super::integration::{
    silex_tag, Account, AntiFeature, Build, Capacity, Integration, Openness, Prepared,
    RemoteWebsite, SignIn, Step, SyncError, Synced, Tag, Urls, SAAS_PREFIX,
};
use super::IntegrationState;
use crate::held::held;
use crate::locales::key;

const CODEBERG: &str = "codeberg.org";

const CODEBERG_PAGES: &str = "codeberg.page";
const PAGES_DOMAIN: &str = "pagesDomain";
const RUNNER_LABEL: &str = "runnerLabel";

/// A job asking for a label no runner has waits forever
const CODEBERG_RUNNER: &str = "codeberg-tiny";

/// Served at the root of the subdomain of its owner, not under a path
const PAGES_REPO: &str = "pages";

const PIPELINE: &str = ".forgejo/workflows/pages.yml";

/// The tea Silex installs, with the checksums its project published for it
///
/// The last there will be: tea was archived in October 2026.
const RELEASE: Release = Release {
    version: "0.16.0",
    archives: &[
        Archive {
            os: "linux",
            arch: "x86_64",
            url: "https://gitea.com/gitea/tea/releases/download/v0.16.0/tea-0.16.0-linux-amd64",
            sha256: "9c142c8a0b31485eea2387031c1c404f12b7141075eb4ffbd7ced49441590636",
            inside: None,
        },
        Archive {
            os: "macos",
            arch: "x86_64",
            url: "https://gitea.com/gitea/tea/releases/download/v0.16.0/tea-0.16.0-darwin-amd64",
            sha256: "792fd7866a79ebb74d6cdbc01af0d8263e1814a0354911cf1e210fbec16f5bfb",
            inside: None,
        },
        Archive {
            os: "macos",
            arch: "aarch64",
            url: "https://gitea.com/gitea/tea/releases/download/v0.16.0/tea-0.16.0-darwin-arm64",
            sha256: "f7f70f57dac1616d17edc0d010469648222642bf3462e09c05bca26b38f3dfdb",
            inside: None,
        },
        Archive {
            os: "windows",
            arch: "x86_64",
            url:
                "https://gitea.com/gitea/tea/releases/download/v0.16.0/tea-0.16.0-windows-amd64.exe",
            sha256: "3f42442c77ed8fee218186376cb2bfdfc52a4d2d5ecbf08c5552a290d3d08fdd",
            inside: None,
        },
    ],
    max_bytes: 100 * 1024 * 1024,
};

/// What tea says when nobody signed in within the minute it waits
const TIMED_OUT: &str = "authentication timed out";

/// The Forgejo logo by Caesar Schinas, CC BY-SA 4.0, without the holes that
/// vanish at the size of text
const FORGEJO_LOGO: &str = r#"<svg viewBox="0 0 24 24" fill="currentColor"><path d="M16.7773 0c1.6018 0 2.9004 1.2986 2.9004 2.9005s-1.2986 2.9004-2.9004 2.9004c-1.0854 0-2.0315-.596-2.5288-1.4787H12.91c-2.3322 0-4.2272 1.8718-4.2649 4.195l-.0007 2.1175a7.0759 7.0759 0 0 1 4.148-1.4205l.1176-.001 1.3385.0002c.4973-.8827 1.4434-1.4788 2.5288-1.4788 1.6018 0 2.9004 1.2986 2.9004 2.9005s-1.2986 2.9004-2.9004 2.9004c-1.0854 0-2.0315-.596-2.5288-1.4787H12.91c-2.3322 0-4.2272 1.8718-4.2649 4.195l-.0007 2.319c.8827.4973 1.4788 1.4434 1.4788 2.5287 0 1.602-1.2986 2.9005-2.9005 2.9005-1.6018 0-2.9004-1.2986-2.9004-2.9005 0-1.0853.596-2.0314 1.4788-2.5287l-.0002-9.9831c0-3.887 3.1195-7.0453 6.9915-7.108l.1176-.001h1.3385C14.7458.5962 15.692 0 16.7773 0Z"/></svg>"#;

pub struct Tea;

impl Integration for Tea {
    fn program(&self) -> &'static str {
        "tea"
    }

    fn name(&self) -> &'static str {
        "Forgejo"
    }

    fn summary(&self) -> &'static str {
        key!("Back up your websites in a repository on Codeberg or another Forgejo server, with the history of every change. Publish them online with Codeberg Pages: free hosting in Germany by a non-profit, and your own domain name if you have one.\n\nSilex creates a private repository by default.\n\nCodeberg relies on volunteers and donations, and it has rules. To publish a website there, its repository must be public and its content under a free license. A private repository is only allowed for small personal things, or for what a free software project needs to keep private. Projects mostly written by AI are not accepted.")
    }

    fn rules_url(&self) -> Option<&'static str> {
        Some("https://codeberg.org/Codeberg/org/src/branch/main/TermsOfUse.md")
    }

    fn tagline(&self) -> &'static str {
        key!("Back up and publish at no cost on Codeberg, or on your own server.")
    }

    fn tags(&self) -> &'static [Tag] {
        &[Tag::Hosting, Tag::Storage, Tag::Team]
    }

    fn openness(&self) -> Openness {
        Openness::DigitalCommons
    }

    fn anti_features(&self) -> &'static [AntiFeature] {
        &[AntiFeature::FreeLicenseRequired, AntiFeature::AntiAi]
    }

    fn steps(&self, state: &IntegrationState) -> Vec<Step> {
        git::steps_with_cli(
            self,
            state,
            key!("Tea is an open source command line tool for Gitea and Forgejo."),
            Some("https://gitea.com/gitea/tea"),
        )
    }

    fn check_cli(&self, data_dir: &Path, state: &mut IntegrationState, look_again: bool) -> bool {
        git::check_cli_after_git(self, data_dir, state, look_again)
    }

    fn run_step(&self, data_dir: &Path, id: &str) -> Result<(), Said> {
        git::run_step_with_cli(self, data_dir, id)
    }

    fn install_url(&self) -> &'static str {
        "https://gitea.com/gitea/tea#installation"
    }

    fn release(&self) -> Option<&'static Release> {
        Some(&RELEASE)
    }

    // The only one Silex was tried with, and the last
    fn minimum_version(&self) -> Option<&'static str> {
        Some("0.16")
    }

    fn capacities(&self) -> &'static [Capacity] {
        &[Capacity::Sync, Capacity::Deploy]
    }

    fn accounts(&self, cli: &Path) -> Result<Vec<Account>, Said> {
        let mut accounts: Vec<Account> = Vec::new();
        // The one Silex uses on each server, the last signed in to
        for login in logins(cli)?.into_iter().rev() {
            if accounts.iter().all(|account| account.id != login.host) {
                accounts.push(Account {
                    name: format!("@{}", login.user),
                    summary: Some(login.host.clone()),
                    id: login.host,
                });
            }
        }
        accounts.reverse();
        Ok(accounts)
    }

    fn servers(&self) -> Vec<&'static str> {
        vec![CODEBERG]
    }

    // The limit is the one of tea
    fn sign_in_hint(&self) -> &'static str {
        key!("Finish in your browser. You have one minute.")
    }

    /// Every Forgejo knows the OAuth application of tea
    fn connect(
        &self,
        cli: &Path,
        server: &str,
        _client_id: Option<&str>,
        given_up: &AtomicBool,
        on_page: &dyn Fn(String),
    ) -> Result<String, Said> {
        let host = host_of(server, &["https://", "http://"])?;
        let before = login_on(cli, &host)?;
        // tea does not always see that no browser opened
        let heard = |line: &str| {
            if line.starts_with("https://") {
                on_page(line.trim().to_string());
            }
        };
        run_waiting(
            cli,
            &std::env::temp_dir(),
            &[
                "login",
                "add",
                "--oauth",
                "--name",
                &free_name(cli, &host)?,
                "--url",
                &format!("https://{host}"),
            ],
            &Waiting {
                given_up,
                heard: &heard,
            },
        )
        .map_err(|why| {
            if why.contains(TIMED_OUT) {
                Said::new(key!(
                    "Signing in took more than one minute. If the page did not open, check the server address. Otherwise, try again."
                ))
            } else {
                Said::raw(why)
            }
        })?;
        // One account per server, as with glab
        if let Some(before) = before {
            if let Err(e) = run(cli, &std::env::temp_dir(), &["logout", &before.name]) {
                tracing::warn!("Could not remove the login before this one: {e}");
            }
        }
        held(&LOGINS).take();
        Ok(host)
    }

    fn disconnect(&self, cli: &Path, id: &str) -> Result<(), Said> {
        let login = signed_in(cli, id)?;
        let signed_out = run(cli, &std::env::temp_dir(), &["logout", &login.name]);
        held(&LOGINS).take();
        signed_out.map(|_| ()).map_err(Said::raw)
    }

    fn check_account(&self, cli: &Path, id: &str) -> Result<SignIn, Said> {
        let user = api(cli, id, &["user"])?;
        if user["login"].is_string() {
            return Ok(SignIn::Accepted);
        }
        // A server in trouble says nothing in its message
        match user["message"].as_str() {
            Some(why) if !why.is_empty() => Ok(SignIn::Refused),
            _ => Err(Said::raw(format!("{id} answered {user}"))),
        }
    }

    fn remote_websites(&self, cli: &Path, account: &str) -> Result<Vec<RemoteWebsite>, String> {
        Ok(repositories(cli, account)?
            .into_iter()
            .map(|(website, _)| website)
            .collect())
    }

    fn fetch_website(
        &self,
        cli: &Path,
        account: &str,
        id: &str,
        into: &Path,
    ) -> Result<String, String> {
        git::clone(
            repositories(cli, account)?,
            id,
            account,
            into,
            &credentials(cli, account),
        )
    }

    fn has_destination(&self, site: &Path) -> bool {
        git::remote_name(site).is_some()
    }

    fn link_website(&self, cli: &Path, account: &str, name: &str, site: &Path) -> Result<(), Said> {
        let login = signed_in(cli, account)?;
        git::link(site, || {
            // Forgejo takes no space in the name of a repository
            let repo = name.split_whitespace().collect::<Vec<_>>().join("-");
            let said = run_change(
                cli,
                &std::env::temp_dir(),
                &[
                    "api",
                    "--login",
                    &login.name,
                    "-X",
                    "POST",
                    "user/repos",
                    "-f",
                    &format!("name={SAAS_PREFIX}{repo}"),
                    "-F",
                    "private=true",
                ],
            )?;
            let created = answer(account, &said)?;
            if let Some(repository) = created["full_name"].as_str() {
                // Codeberg turns them off on a new repository
                let repo = format!("repos/{repository}");
                let on = api(
                    cli,
                    account,
                    &["-X", "PATCH", &repo, "-F", "has_actions=true"],
                );
                if !on.is_ok_and(|repo| repo["has_actions"] == true) {
                    tracing::warn!("Could not turn on the Actions of the new repository");
                }
                return Ok(copied_from(account, repository));
            }
            let why = created["message"].as_str().unwrap_or_default();
            Err(if why.contains("already exists") {
                git::name_taken(name, account)
            } else if why.contains("AlphaDashDot") {
                Said::new(key!(
                    "{server} does not accept the name “{name}”. Use a name without accents or special characters, then try again."
                ))
                .with("name", name)
                .with("server", account)
            } else {
                Said::raw(format!("{account} did not make a repository: {created}"))
            })
        })?;
        self.push(cli, site, None)
            .map_err(|error| Said::raw(error.to_string()))
    }

    fn push(&self, cli: &Path, site: &Path, tag: Option<&str>) -> Result<(), SyncError> {
        let config = over_https(cli, site);
        git::push(site, tag, &config).map_err(|error| git::signed_out(error, site, &config))
    }

    fn sync(&self, cli: &Path, site: &Path) -> Result<bool, SyncError> {
        let config = over_https(cli, site);
        git::sync(site, &config).map_err(|error| git::signed_out(error, site, &config))
    }

    fn synced(&self, cli: &Path, site: &Path) -> Option<Synced> {
        git::synced(site, self.repo(cli, site))
    }

    fn place(&self, site: &Path) -> Option<String> {
        git::host(site)
    }

    fn icon(&self) -> Option<&'static str> {
        Some(FORGEJO_LOGO)
    }

    fn options_form(&self, site: &Path) -> Option<OptionsForm> {
        let host = Remote::of(site).map(|remote| remote.host);
        let on_codeberg =
            |value: &str| (host.as_deref() == Some(CODEBERG)).then(|| value.to_string());
        Some(OptionsForm {
            title: format!("{} Pages", host.as_deref().unwrap_or("Forgejo")),
            fields: vec![
                OptionsField {
                    name: PAGES_DOMAIN.to_string(),
                    r#type: "text".to_string(),
                    label: key!("Pages server domain").to_string(),
                    value: on_codeberg(CODEBERG_PAGES),
                    help: Some(
                        key!("This is the domain that serves your pages. Codeberg serves them at codeberg.page. Another Forgejo serves them at a domain of its own.")
                            .to_string(),
                    ),
                    placeholder: None,
                    required: true,
                    choices: Vec::new(),
                },
                OptionsField {
                    name: RUNNER_LABEL.to_string(),
                    r#type: "text".to_string(),
                    label: key!("Build machine name").to_string(),
                    value: on_codeberg(CODEBERG_RUNNER),
                    help: Some(
                        key!("Silex asks a machine on this server to build your website. Codeberg calls its machines codeberg-tiny. On another server the name is different: ask the person who runs it. A wrong name here means your website is never built.")
                            .to_string(),
                    ),
                    placeholder: None,
                    required: true,
                    choices: Vec::new(),
                },
                OptionsField {
                    name: WEBSITE_URL.to_string(),
                    r#type: "url".to_string(),
                    label: key!("Your own domain").to_string(),
                    value: None,
                    help: Some(
                        key!("Leave this empty unless you point a domain of your own at your pages. Silex works out the address of your website from the domain above.")
                            .to_string(),
                    ),
                    placeholder: Some("https://www.example.com/".to_string()),
                    required: false,
                    choices: Vec::new(),
                },
            ],
        })
    }

    fn answers_for(&self, cli: &Path, site: &Path) -> bool {
        login_of(cli, site).is_some()
    }

    fn account_of(&self, cli: &Path, site: &Path) -> Option<String> {
        login_of(cli, site)
            .map(|login| login.host)
            .or_else(|| Remote::of(site).map(|remote| remote.host))
    }

    fn missing_account(&self, site: &Path) -> Option<String> {
        let host = Remote::of(site)?.host;
        (host == CODEBERG).then(|| {
            format!(
                "No Forgejo account for {host} on this computer. Sign in to {host} in Integrations."
            )
        })
    }

    // An ssh remote names neither the port of the pages nor, on some servers,
    // their host
    fn repo(&self, cli: &Path, site: &Path) -> Option<String> {
        let host = self.account_of(cli, site)?;
        let remote = Remote::of(site)?;
        Some(format!("https://{host}/{}/{}", remote.owner, remote.repo))
    }

    fn urls(
        &self,
        cli: &Path,
        site: &Path,
        _options: &PublicationOptions,
    ) -> Result<Option<Urls>, String> {
        let Some(repo) = login_of(cli, site).and_then(|_| self.repo(cli, site)) else {
            return Ok(None);
        };

        Ok(Some(Urls {
            ci: Some(format!("{repo}/actions")),
            // Actions are off by default and turned on there
            settings: Some(format!("{repo}/settings/units")),
            warning: None,
        }))
    }

    fn address(&self, _cli: &Path, site: &Path, options: &PublicationOptions) -> Option<String> {
        Remote::of(site).map(|remote| website_url(&remote, options))
    }

    fn deploy(
        &self,
        _cli: &Path,
        site: &Path,
        _account: &str,
        _files: &Path,
        options: &PublicationOptions,
        _told: &dyn Fn(Said),
    ) -> Result<Prepared, Said> {
        // Only in the CI, so that a local build stays at the root
        let after_build = match base_path(Remote::of(site).as_ref(), options) {
            Some(path) if path == "/" => vec![],
            Some(path) => rebase_lines(&format!("${{FORGEJO_REPOSITORY:+{path}}}")),
            None => rebase_lines("${FORGEJO_REPOSITORY:+/${FORGEJO_REPOSITORY#*/}/}"),
        };
        write_build_files(site, options.ssg, &after_build)?;
        ensure_pipeline_file(
            site,
            Path::new(PIPELINE),
            &include_str!("pipelines/forgejo-pages.yml")
                .replace("{site_url}", &site_url(options))
                .replace("{pages_domain}", pages_domain(options))
                .replace("{runner}", runner_label(options)),
        )?;
        silex_server::version(site, "Publish website")?;

        // The workflow runs on a tag
        let tag = silex_tag();
        silex_server::tag(site, &tag)?;
        Ok(Prepared {
            tag: Some(tag),
            ..Prepared::default()
        })
    }

    fn build(&self, cli: &Path, site: &Path, prepared: &Prepared) -> Result<Build, String> {
        // Nothing was tagged, so there is nothing to recognise a run by
        let (Some(tag), Some(remote)) = (prepared.tag.as_deref(), Remote::of(site)) else {
            return Ok(Build::Unknown);
        };
        let repo = format!("repos/{}/{}", remote.owner, remote.repo);
        let account = self.account_of(cli, site).unwrap_or_default();
        let repository = api(cli, &account, &[&repo])?;
        if repository["has_actions"] == serde_json::Value::Bool(false) {
            return Ok(Build::Refused(
                "Actions are turned off for this repository, so nothing built your website. Turn them on in the repository settings, then publish again."
                    .to_string(),
            ));
        }

        // Not `tea actions runs list`, which leaves out the address of each
        // run and the tag it ran on
        let listed = api(cli, &account, &[&format!("{repo}/actions/runs?limit=20")])?;
        let Some(runs) = listed["workflow_runs"].as_array() else {
            return Err(format!("{account} did not list the builds: {listed}"));
        };
        Ok(build_of(runs, tag))
    }
}

/// The run of this publication, recognised by the tag it ran on
fn build_of(runs: &[serde_json::Value], tag: &str) -> Build {
    let Some(ours) = runs
        .iter()
        .find(|run| run["prettyref"].as_str() == Some(tag))
    else {
        return Build::NotStarted;
    };
    let url = ours["html_url"].as_str().map(String::from);
    match ours["status"].as_str().unwrap_or_default() {
        "waiting" => Build::Queued,
        "success" => Build::Built,
        "failure" | "cancelled" | "canceled" | "skipped" | "blocked" => {
            Build::Failed { url, reason: None }
        }
        // running, and whatever Forgejo adds next
        _ => Build::Running(url),
    }
}

fn pages_domain(options: &PublicationOptions) -> &str {
    options.named(PAGES_DOMAIN).unwrap_or(CODEBERG_PAGES)
}

fn runner_label(options: &PublicationOptions) -> &str {
    options.named(RUNNER_LABEL).unwrap_or(CODEBERG_RUNNER)
}

/// Where the workflow publishes to
///
/// Left to the forge when the user named no address, so that renaming the
/// repository does not stop it from publishing.
fn site_url(options: &PublicationOptions) -> String {
    match options.named(WEBSITE_URL) {
        // Without the trailing slash the pages server is told about a file
        Some(url) if url.ends_with('/') => url.to_string(),
        Some(url) => format!("{}/", url),
        None => format!(
            "https://${{{{ forge.repository_owner }}}}.{}/${{{{ forge.event.repository.name }}}}/",
            pages_domain(options)
        ),
    }
}

/// The folder the site is served from, when Silex knows it
///
/// Otherwise it is the name of the repository, which the build reads from the
/// CI so that it still holds after a rename.
fn base_path(remote: Option<&Remote>, options: &PublicationOptions) -> Option<String> {
    if let Some(named) = options.named(WEBSITE_URL) {
        return Some(named_base_path(named));
    }
    match remote {
        Some(remote) if remote.repo == PAGES_REPO => Some("/".to_string()),
        _ => None,
    }
}

/// The folder part of an address the user typed
///
/// It ends up in build.sh, so anything but plain path characters gives the root
/// rather than a line of shell.
fn named_base_path(url: &str) -> String {
    let path = tauri::Url::parse(url)
        .map(|url| url.path().to_string())
        .unwrap_or_default();
    let folder = match path.rsplit_once('/') {
        Some((folder, file)) if file.contains('.') => format!("{folder}/"),
        _ => path,
    };
    let plain = folder
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || "._~%/-".contains(c));
    if plain && folder.starts_with('/') {
        folder
    } else {
        "/".to_string()
    }
}

/// git-pages serves a repository under the subdomain of its owner, except the
/// one named `pages`, which sits at the root of that subdomain.
fn website_url(remote: &Remote, options: &PublicationOptions) -> String {
    if let Some(named) = options.named(WEBSITE_URL) {
        return named.to_string();
    }
    let domain = pages_domain(options);
    if remote.repo == PAGES_REPO {
        return format!("https://{}.{}/", remote.owner, domain);
    }
    format!("https://{}.{}/{}/", remote.owner, domain, remote.repo)
}

static LOGINS: Mutex<Option<(Instant, Vec<Login>)>> = Mutex::new(None);

/// An account tea is signed in to
#[derive(Clone)]
struct Login {
    /// What tea knows it by
    name: String,
    /// With its port when it has one
    host: String,
    /// Another host than `host` on some servers
    ssh_host: String,
    user: String,
}

/// Held for a moment, because a dashboard asks for every website it lists at
/// once. No longer than that: signing in in a terminal has to show.
fn logins(cli: &Path) -> Result<Vec<Login>, String> {
    if let Some((asked, logins)) = &*held(&LOGINS) {
        if asked.elapsed() < Duration::from_secs(2) {
            return Ok(logins.clone());
        }
    }
    let said = run(
        cli,
        &std::env::temp_dir(),
        &["logins", "list", "-o", "json"],
    )?;
    let logins = logins_in(&said)?;
    held(&LOGINS).replace((Instant::now(), logins.clone()));
    Ok(logins)
}

fn logins_in(said: &str) -> Result<Vec<Login>, String> {
    let listed: Vec<serde_json::Value> =
        serde_json::from_str(said).map_err(|e| format!("Could not read the logins of tea: {e}"))?;
    Ok(listed
        .iter()
        .filter_map(|login| {
            Some(Login {
                name: login["name"].as_str()?.to_string(),
                host: host_of(login["url"].as_str()?, &["https://", "http://"]).ok()?,
                ssh_host: Remote::without_port(login["ssh_host"].as_str()?).to_string(),
                user: login["user"].as_str()?.to_string(),
            })
        })
        .collect())
}

/// The last signed in to, when there are several on this server
fn login_on(cli: &Path, host: &str) -> Result<Option<Login>, String> {
    Ok(logins(cli)?
        .into_iter()
        .rev()
        .find(|login| login.host == host))
}

fn signed_in(cli: &Path, host: &str) -> Result<Login, String> {
    login_on(cli, host)?.ok_or_else(|| format!("tea is not signed in to {host}"))
}

/// The login a website goes through
fn login_of(cli: &Path, site: &Path) -> Option<Login> {
    let host = Remote::of(site)?.host;
    logins(cli)
        .inspect_err(|e| tracing::warn!("Could not ask tea for its logins: {e}"))
        .ok()?
        .into_iter()
        .rev()
        .find(|login| login.host == host || login.ssh_host == host)
}

/// tea takes no name twice, and checks a new login with the token of the one
/// that has its name
fn free_name(cli: &Path, host: &str) -> Result<String, String> {
    let taken = logins(cli)?;
    let free = |name: &String| {
        taken
            .iter()
            .all(|login| !login.name.eq_ignore_ascii_case(name))
    };
    Ok(std::iter::once(host.to_string())
        .chain((2..).map(|n| format!("{host}-{n}")))
        .find(free)
        .unwrap_or_default())
}

/// What the API of a server answers, an error of its own included: tea does
/// not fail on those
fn api(cli: &Path, account: &str, args: &[&str]) -> Result<serde_json::Value, String> {
    let login = signed_in(cli, account)?;
    let said = run_fetch(
        cli,
        &std::env::temp_dir(),
        &[&["api", "--login", &login.name], args].concat(),
    )?;
    answer(account, &said)
}

fn answer(account: &str, said: &str) -> Result<serde_json::Value, String> {
    serde_json::from_str(said).map_err(|e| format!("Could not read what {account} said: {e}"))
}

fn copied_from(account: &str, repository: &str) -> String {
    format!("https://{account}/{repository}.git")
}

/// The websites of the user on a server, with the address each is copied from
fn repositories(cli: &Path, account: &str) -> Result<Vec<(RemoteWebsite, String)>, String> {
    let user = signed_in(cli, account)?.user;
    let mut websites = Vec::new();
    // 50 at a time or fewer, as the server allows
    for page in 1..=20 {
        let listed = api(cli, account, &[&format!("user/repos?limit=50&page={page}")])?;
        let Some(repositories) = listed.as_array() else {
            return Err(format!("{account} did not list the repositories: {listed}"));
        };
        websites.extend(repositories.iter().filter_map(|repository| {
            // Those of others the user works on are listed too
            let theirs = repository["owner"]["login"].as_str() == Some(user.as_str());
            let name = repository["name"].as_str()?.strip_prefix(SAAS_PREFIX)?;
            theirs.then_some(())?;
            let place = repository["full_name"].as_str()?.to_string();
            let url = copied_from(account, &place);
            Some((
                RemoteWebsite {
                    id: repository["id"].as_u64()?.to_string(),
                    name: name.to_string(),
                    place,
                    changed_at: repository["updated_at"].as_str().map(String::from),
                    private: repository["private"].as_bool().unwrap_or_default(),
                },
                url,
            ))
        }));
        if repositories.is_empty() {
            break;
        }
    }
    websites.sort_by(|(a, _), (b, _)| b.changed_at.cmp(&a.changed_at));
    Ok(websites)
}

/// So that a user without an ssh key can send their website. A remote over
/// ssh was set by its user, and stays as it is.
fn over_https(cli: &Path, site: &Path) -> Vec<String> {
    Remote::of(site)
        .map(|remote| credentials(cli, &remote.host))
        .unwrap_or_default()
}

/// Named, or tea answers with the first login it has on this server
fn credentials(cli: &Path, host: &str) -> Vec<String> {
    signed_in(cli, host)
        .map(|login| {
            git::signed_in_by(
                host,
                cli,
                &["login", "helper", "get", "--login", &login.name],
            )
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_run_of_a_publication_is_the_one_on_its_tag() {
        let runs = serde_json::json!([
            {"prettyref": "_silex_2", "status": "failure", "html_url": "https://codeberg.org/a/b/actions/runs/7"},
            {"prettyref": "_silex_1", "status": "success", "html_url": "https://codeberg.org/a/b/actions/runs/6"}
        ]);
        let runs = runs.as_array().unwrap();
        assert!(matches!(build_of(runs, "_silex_1"), Build::Built));
        assert!(matches!(
            build_of(runs, "_silex_2"),
            Build::Failed { url: Some(url), .. } if url.ends_with("/runs/7")
        ));
        assert!(matches!(build_of(runs, "_silex_3"), Build::NotStarted));
    }

    #[test]
    fn the_logins_of_tea() {
        let said = r#"[
            {"name": "codeberg.org", "url": "https://codeberg.org", "ssh_host": "codeberg.org", "user": "ada", "default": "false"},
            {"name": "work", "url": "https://git.example.org:3000/", "ssh_host": "ssh.example.org:2222", "user": "1234", "default": "true"}
        ]"#;
        let logins: Vec<_> = logins_in(said)
            .unwrap()
            .into_iter()
            .map(|login| [login.name, login.host, login.ssh_host, login.user])
            .collect();
        assert_eq!(
            logins,
            [
                ["codeberg.org", "codeberg.org", "codeberg.org", "ada"],
                ["work", "git.example.org:3000", "ssh.example.org", "1234"],
            ]
        );
    }

    #[test]
    fn the_base_path_of_a_typed_address() {
        assert_eq!(named_base_path("https://example.com/blog/"), "/blog/");
        assert_eq!(named_base_path("https://example.com/blog"), "/blog");
        assert_eq!(
            named_base_path("https://example.com/blog/index.html"),
            "/blog/"
        );
        assert_eq!(named_base_path("https://example.com"), "/");
        assert_eq!(named_base_path("https://example.com/$(id)/"), "/");
        assert_eq!(named_base_path("not an address"), "/");
    }
}
