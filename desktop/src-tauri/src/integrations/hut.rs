/*
 * Silex website builder - desktop app.
 * Copyright (c) 2023 lexoyo and Silex Labs foundation
 *
 * This program is free software: you can redistribute it and/or modify
 * it under the terms of the GNU Affero General Public License as published by
 * the Free Software Foundation, version 3 of the License.
 */

//! The SourceHut command line

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use silex_server::said::Said;
use silex_server::{OptionsField, OptionsForm, PublicationOptions, WEBSITE_URL};

use super::common::git;
use super::common::pipeline::{rebase_lines, write_build_files};
use super::common::remote::Remote;
use super::common::run::{run, run_with_input};
use super::integration::{
    silex_tag, Account, AntiFeature, Build, Capacity, Integration, Openness, Prepared, Refusal,
    RemoteWebsite, SignIn, Step, SyncError, Synced, Tag, Urls, SAAS_PREFIX,
};
use super::IntegrationState;
use crate::locales::key;

/// The SourceHut logo, CC0, with a thicker ring that reads at the size of text
const SOURCEHUT_LOGO: &str = r#"<svg viewBox="0 0 24 24" fill="currentColor"><path d="M12 0C5.371 0 0 5.371 0 12s5.371 12 12 12 12-5.371 12-12S18.629 0 12 0Zm0 20a8 8 0 1 1 0-16 8 8 0 1 1 0 16Z"/></svg>"#;

const TOKEN: &str = "token";

/// With the permissions Silex needs already chosen
const TOKEN_URL: &str = "https://meta.sr.ht/oauth2/personal-token?grants=meta.sr.ht/PROFILE:RO+meta.sr.ht/SSH_KEYS:RW+git.sr.ht/PROFILE:RO+git.sr.ht/REPOSITORIES:RW+git.sr.ht/ACLS:RW+builds.sr.ht/PROFILE:RO+builds.sr.ht/JOBS:RW+builds.sr.ht/SECRETS:RO+pages.sr.ht/PAGES:RW";

pub struct Hut;

impl Integration for Hut {
    fn program(&self) -> &'static str {
        "hut"
    }

    fn name(&self) -> &'static str {
        "SourceHut"
    }

    fn summary(&self) -> &'static str {
        key!("Back up your websites in a repository on SourceHut, with the history of every change. Publish them online with SourceHut Pages (paid accounts only): hosting in the Netherlands, and your own domain name if you have one.")
    }

    fn rules_url(&self) -> Option<&'static str> {
        Some("https://man.sr.ht/terms.md")
    }

    fn token_url(&self) -> Option<&'static str> {
        Some(TOKEN_URL)
    }

    fn tagline(&self) -> &'static str {
        key!("Back up your websites, and publish them with a paid account.")
    }

    fn tags(&self) -> &'static [Tag] {
        &[Tag::Hosting, Tag::Storage, Tag::Team]
    }

    fn openness(&self) -> Openness {
        Openness::FreeSoftware
    }

    fn anti_features(&self) -> &'static [AntiFeature] {
        &[AntiFeature::AntiAi]
    }

    fn steps(&self, state: &IntegrationState) -> Vec<Step> {
        git::steps_with_cli(
            self,
            state,
            key!("Silex works with this service through this program."),
            None,
        )
    }

    fn check_cli(&self, data_dir: &Path, state: &mut IntegrationState, look_again: bool) -> bool {
        git::check_cli_after_git(self, data_dir, state, look_again)
    }

    fn run_step(&self, data_dir: &Path, id: &str) -> Result<(), Said> {
        git::run_step_with_cli(self, data_dir, id)
    }

    fn install_url(&self) -> &'static str {
        "https://sr.ht/~xenrox/hut/"
    }

    /// hut has no package for Windows
    fn runs_here(&self) -> bool {
        !cfg!(windows)
    }

    fn capacities(&self) -> &'static [Capacity] {
        &[Capacity::Sync, Capacity::Deploy]
    }

    fn accounts(&self, _cli: &Path) -> Result<Vec<Account>, Said> {
        Ok(users()
            .into_iter()
            .map(|user| Account {
                id: id_of(&user),
                name: format!("~{user}"),
                summary: Some("sr.ht".to_string()),
            })
            .collect())
    }

    fn account_form(&self) -> Option<OptionsForm> {
        Some(OptionsForm {
            title: key!("Add a SourceHut account").to_string(),
            fields: vec![OptionsField {
                name: TOKEN.to_string(),
                r#type: "password".to_string(),
                label: key!("Access token").to_string(),
                value: None,
                help: Some(
                    key!("Paste the token here. Silex also adds an SSH key to your account, to send your websites.").to_string(),
                ),
                placeholder: None,
                required: true,
                choices: Vec::new(),
            }],
        })
    }

    fn add_account(&self, cli: &Path, values: &BTreeMap<String, String>) -> Result<String, Said> {
        let token = values.get(TOKEN).map(|token| token.trim());
        let new = accounts_folder().join(NEW);
        let _ = std::fs::remove_dir_all(&new);
        let added = add(cli, &new, token.unwrap_or_default());
        let _ = std::fs::remove_dir_all(&new);
        added.map(|user| id_of(&user))
    }

    fn disconnect(&self, cli: &Path, id: &str) -> Result<(), Said> {
        let folder = folder_of(id)?;
        // Without the network the key stays there, and nobody has its private half
        if let Ok(key) = std::fs::read_to_string(folder.join(KEY_ID)) {
            let delete = format!("mutation {{ deleteSSHKey(id: {key}) {{ id }} }}");
            let _ = ask(cli, &folder, "meta", &delete);
        }
        std::fs::remove_dir_all(folder).map_err(Said::raw)
    }

    fn check_account(&self, cli: &Path, id: &str) -> Result<SignIn, Said> {
        match ask(cli, &folder_of(id)?, "meta", "query { me { username } }") {
            Ok(_) => Ok(SignIn::Accepted),
            Err(why) if refused(&why) => Ok(SignIn::Refused),
            Err(why) => Err(Said::raw(why)),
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
        let key = with_key(&folder_of(account)?);
        git::clone(repositories(cli, account)?, id, account, into, &[key])
    }

    fn has_destination(&self, site: &Path) -> bool {
        git::remote_name(site).is_some()
    }

    fn link_website(&self, cli: &Path, account: &str, name: &str, site: &Path) -> Result<(), Said> {
        let folder = folder_of(account)?;
        git::link(site, || {
            // SourceHut takes no space in the name of a repository
            let repo = name.split_whitespace().collect::<Vec<_>>().join("-");
            let repo = format!("{SAAS_PREFIX}{repo}");
            let create = format!(
                "mutation {{ createRepository(name: {}, visibility: PRIVATE) {{ name }} }}",
                serde_json::Value::from(repo.as_str())
            );
            match ask(cli, &folder, "git", &create) {
                Ok(_) => Ok(sent_to(account, &repo)),
                Err(why) if why.contains("already exists") => Err(git::name_taken(name, account)),
                Err(why) if why.contains("Invalid repository name") => Err(Said::new(key!(
                    "{server} does not accept the name “{name}”. Use a name without accents or special characters, then try again."
                ))
                .with("name", name)
                .with("server", account)),
                Err(why) => Err(Said::raw(why)),
            }
        })?;
        self.push(cli, site, None)
            .map_err(|error| Said::raw(error.to_string()))
    }

    fn push(&self, _cli: &Path, site: &Path, tag: Option<&str>) -> Result<(), SyncError> {
        let config = key_for(site);
        git::push(site, tag, &config).map_err(|error| signed_out(error, site))
    }

    fn sync(&self, _cli: &Path, site: &Path) -> Result<bool, SyncError> {
        let config = key_for(site);
        git::sync(site, &config).map_err(|error| signed_out(error, site))
    }

    fn synced(&self, cli: &Path, site: &Path) -> Option<Synced> {
        git::synced(site, self.repo(cli, site))
    }

    fn place(&self, site: &Path) -> Option<String> {
        git::host(site)
    }

    fn icon(&self) -> Option<&'static str> {
        Some(SOURCEHUT_LOGO)
    }

    /// Nothing ties a site of pages.sr.ht to a repository, so the address is
    /// asked rather than guessed: a wrong guess overwrites another website
    fn options_form(&self, site: &Path) -> Option<OptionsForm> {
        Some(OptionsForm {
            title: "SourceHut Pages".to_string(),
            fields: vec![OptionsField {
                name: WEBSITE_URL.to_string(),
                r#type: "url".to_string(),
                label: key!("Website address").to_string(),
                value: Remote::of(site).map(|remote| default_address(&remote)),
                help: Some(
                    key!("The address of your website on SourceHut Pages: the one suggested here, on srht.site, or your own domain. SourceHut builds websites only for paid accounts.")
                        .to_string(),
                ),
                placeholder: None,
                required: true,
                choices: Vec::new(),
            }],
        })
    }

    /// hut has a command for it, and refuses the flag the others take
    fn version_args(&self) -> &'static [&'static str] {
        &["version"]
    }

    fn answers_for(&self, _cli: &Path, site: &Path) -> bool {
        user_of(site).is_some()
    }

    fn account_of(&self, _cli: &Path, site: &Path) -> Option<String> {
        let remote = Remote::of(site).filter(|remote| is_sourcehut(&remote.host))?;
        Some(id_of(&user_of(site).unwrap_or(remote.owner)))
    }

    fn missing_account(&self, site: &Path) -> Option<String> {
        is_sourcehut(&Remote::of(site)?.host).then(|| {
            "No SourceHut account on this computer. Add your SourceHut account in Integrations."
                .to_string()
        })
    }

    /// sourcehut writes the owner with a leading `~`, which `Remote` drops
    fn repo(&self, _cli: &Path, site: &Path) -> Option<String> {
        let remote = Remote::of(site)?;
        Some(format!(
            "https://{}/~{}/{}",
            remote.host, remote.owner, remote.repo
        ))
    }

    fn urls(
        &self,
        _cli: &Path,
        site: &Path,
        _options: &PublicationOptions,
    ) -> Result<Option<Urls>, String> {
        if user_of(site).is_none() {
            return Ok(None);
        }

        let remote = Remote::of(site).ok_or(super::common::git::NOWHERE_TO_SEND_IT)?;

        Ok(Some(Urls {
            ci: Some(format!("https://builds.sr.ht/~{}", remote.owner)),
            warning: None,
            settings: Some("https://pages.sr.ht".to_string()),
        }))
    }

    /// Where `deploy` sent it rather than a site hut lists: those are the
    /// account's, not this website's
    fn address(&self, _cli: &Path, site: &Path, options: &PublicationOptions) -> Option<String> {
        Remote::of(site).map(|remote| address_of(&remote, options))
    }

    /// builds.sr.ht takes no job from an unpaid account, and git.sr.ht says
    /// nothing of it: the push works and no build ever comes
    fn refuses(&self, cli: &Path, site: &Path, say: &dyn Fn(String)) -> Option<Refusal> {
        let remote = Remote::of(site)?;
        say(format!("Checking your account on {}", remote.host));
        let user = user_of(site)?;
        if user != remote.owner {
            return Some(Refusal {
                sentence: "Only the owner of the repository can publish this website.",
                why: "The repository belongs to another account on sr.ht, so nothing was sent.",
                button: ("Repositories on SourceHut", "https://git.sr.ht"),
            });
        }
        let me = ask(
            cli,
            &accounts_folder().join(&user),
            "meta",
            "query { me { receivesPaidServices } }",
        )
        .ok()?;
        if !me["me"]["receivesPaidServices"].as_bool()? {
            return Some(Refusal {
                sentence: "SourceHut builds websites only for paid accounts.",
                why: "Your account on sr.ht is not paid, so nothing was sent.",
                button: ("Billing on SourceHut", "https://meta.sr.ht/billing"),
            });
        }
        None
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
        // The path comes with the request for a build, so that a local build
        // stays at the root
        write_build_files(site, options.ssg, &rebase_lines(""))?;
        silex_server::version(site, "Publish website")?;

        // The build checks out the last of them
        let tag = silex_tag();
        silex_server::tag(site, &tag)?;
        Ok(Prepared {
            tag: Some(tag),
            ..Prepared::default()
        })
    }

    fn start_build(
        &self,
        cli: &Path,
        site: &Path,
        options: &PublicationOptions,
    ) -> Result<Option<String>, Said> {
        let remote = Remote::of(site).ok_or(git::NOWHERE_TO_SEND_IT)?;
        let folder = accounts_folder().join(user_of(site).unwrap_or_default());
        submit(cli, &folder, &remote, options)
            .map(Some)
            .map_err(|why| {
                // The key still sends the website once the token has expired
                if refused(&why) {
                    return Said::new(key!(
                        "{server} did not accept your account: the sign-in may have expired or been revoked. Sign in to {server} again in Integrations."
                    ))
                    .with("server", "SourceHut");
                }
                Said::new(key!(
                    "Your website was sent to SourceHut, but its build did not start. Publish again in a moment."
                ))
                .because(why)
            })
    }

    fn build(&self, cli: &Path, site: &Path, prepared: &Prepared) -> Result<Build, String> {
        let Some(job) = prepared.job.as_deref() else {
            return Ok(Build::Unknown);
        };
        let user = user_of(site).unwrap_or_default();
        let query = format!("query {{ job(id: {job}) {{ status }} }}");
        let said = ask(cli, &accounts_folder().join(&user), "builds", &query)?;
        let url = Some(format!("https://builds.sr.ht/~{user}/job/{job}"));
        Ok(match said["job"]["status"].as_str().unwrap_or_default() {
            "PENDING" | "QUEUED" => Build::Queued,
            "SUCCESS" => Build::Built,
            "FAILED" | "TIMEOUT" | "CANCELLED" => Build::Failed { url, reason: None },
            // RUNNING, and whatever builds.sr.ht adds next
            _ => Build::Running(url),
        })
    }

    fn watch(&self, urls: &Urls, prepared: &Prepared) -> Option<String> {
        let builds = urls.ci.as_deref()?;
        Some(match &prepared.job {
            Some(job) => format!("{builds}/job/{job}"),
            None => builds.to_string(),
        })
    }
}

/// What SourceHut calls the key it was given, to take it back
const KEY_ID: &str = "key.id";

const NEW: &str = ".new";

/// One folder for each account, named after its user, with the configuration
/// of hut and the SSH key of Silex
///
/// Not the configuration hut has in a terminal: its token may lack the rights
/// Silex needs, and hut cannot sign out.
fn accounts_folder() -> PathBuf {
    dirs::data_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("org.silex.desktop")
        .join("sourcehut")
}

fn users() -> Vec<String> {
    let mut users: Vec<String> = std::fs::read_dir(accounts_folder())
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.path().join("config").is_file())
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|user| user != NEW)
        .collect();
    users.sort();
    users
}

fn id_of(user: &str) -> String {
    format!("sr.ht/~{user}")
}

fn folder_of(id: &str) -> Result<PathBuf, String> {
    users()
        .into_iter()
        .find(|user| id_of(user) == id)
        .map(|user| accounts_folder().join(user))
        .ok_or_else(|| format!("Silex is not signed in to {id}"))
}

/// The owner of the repository, or the first one here when it is somebody
/// else's
fn user_of(site: &Path) -> Option<String> {
    let remote = Remote::of(site).filter(|remote| is_sourcehut(&remote.host))?;
    let users = users();
    users
        .iter()
        .find(|user| **user == remote.owner)
        .or(users.first())
        .cloned()
}

fn add(cli: &Path, new: &Path, token: &str) -> Result<String, Said> {
    let config = new.join("config");
    run_with_input(
        cli,
        &std::env::temp_dir(),
        &["--config", &config.to_string_lossy(), "init"],
        token,
    )
    .map_err(not_accepted)?;
    let me = ask(cli, new, "meta", "query { me { username } }").map_err(Said::raw)?;
    let user = me["me"]["username"].as_str().unwrap_or_default();
    // It names a folder
    if user.is_empty() || user.contains(['/', '\\', '.']) {
        return Err(Said::raw(format!("sr.ht answered {me}")));
    }
    let folder = accounts_folder().join(user);
    std::fs::create_dir_all(&folder).map_err(Said::raw)?;
    let create = format!(
        "mutation {{ createSSHKey(key: {}) {{ id }} }}",
        public_key(&folder, "key").map_err(Said::raw)?
    );
    match ask(cli, new, "meta", &create) {
        // Signing in again
        Err(why) if why.contains("already have this SSH key") => {}
        created => {
            let id = created.map_err(not_accepted)?["createSSHKey"]["id"].to_string();
            std::fs::write(folder.join(KEY_ID), id).map_err(Said::raw)?;
        }
    }
    std::fs::rename(config, folder.join("config")).map_err(Said::raw)?;
    Ok(user.to_string())
}

fn not_accepted(why: String) -> Said {
    if refused(&why) {
        Said::new(key!(
            "SourceHut did not accept this token. Create a new one with the link above, and leave its permissions as they are."
        ))
    } else {
        Said::raw(why)
    }
}

/// The key of this account is no longer on SourceHut
fn signed_out(error: SyncError, site: &Path) -> SyncError {
    match error {
        SyncError::Other(why) if why.contains("Permission denied (publickey") => {
            SyncError::Other(git::not_accepted(site))
        }
        error => error,
    }
}

/// Whether SourceHut turned a token down, or one without the rights needed
fn refused(why: &str) -> bool {
    why.contains("OAuth") && why.contains("bearer token") || why.contains("Access denied, missing")
}

/// The public half of a key of this account, created the first time, quoted
/// for a query
fn public_key(folder: &Path, name: &str) -> Result<serde_json::Value, String> {
    let key = folder.join(name);
    if !key.is_file() {
        let path = key.to_string_lossy();
        let args = [
            "-q",
            "-t",
            "ed25519",
            "-N",
            "",
            "-C",
            "Silex Desktop",
            "-f",
            &path,
        ];
        run(Path::new("ssh-keygen"), folder, &args)?;
    }
    let public = std::fs::read_to_string(folder.join(format!("{name}.pub")));
    Ok(public.map_err(|e| e.to_string())?.trim().into())
}

/// Ask builds.sr.ht to build the website, and answer the number of the job
///
/// Not a `.build.yml` in the repository: a push starts it without a key, and
/// builds.sr.ht cannot clone a private repository on its own. The key sent
/// here only reads this repository.
fn submit(
    cli: &Path,
    folder: &Path,
    remote: &Remote,
    options: &PublicationOptions,
) -> Result<String, String> {
    let query = format!(
        "query {{ me {{ repository(name: {}) {{ rid }} }} }}",
        serde_json::Value::from(remote.repo.as_str())
    );
    let found = ask(cli, folder, "git", &query)?;
    let rid = found["me"]["repository"]["rid"]
        .as_str()
        .ok_or_else(|| format!("git.sr.ht answered {found}"))?;
    let create = format!(
        "mutation {{ createDeployKey(repo: {}, mode: RO, key: {}) {{ rid }} }}",
        serde_json::Value::from(rid),
        public_key(folder, rid)?
    );
    match ask(cli, folder, "git", &create) {
        Err(why) if why.contains("already in use for this repository") => {}
        created => {
            created?;
        }
    }
    let key = std::fs::read_to_string(folder.join(rid)).map_err(|e| e.to_string())?;
    let address = address_of(remote, options);
    let website = tauri::Url::parse(&address)
        .map_err(|_| format!("{address} is not the address of a website"))?;
    let manifest = include_str!("pipelines/sourcehut.build.yml")
        .replace("{clone_url}", &clone_url(remote))
        .replace("{site_host}", website.host_str().unwrap_or_default())
        .replace("{base_path}", &folder_at(&website))
        .replace("{repo_key}", &key.trim().replace('\n', "\n    "));
    // Anybody with its address can read a build that is not private
    let submit = format!(
        "mutation {{ submit(manifest: {}, note: {}, secrets: true, visibility: PRIVATE) {{ id }} }}",
        serde_json::Value::from(manifest),
        serde_json::Value::from(remote.repo.as_str())
    );
    let submitted = ask(cli, folder, "builds", &submit)?;
    let job = submitted["submit"]["id"].as_u64();
    job.map(|job| job.to_string())
        .ok_or_else(|| format!("builds.sr.ht answered {submitted}"))
}

fn ask(cli: &Path, folder: &Path, service: &str, query: &str) -> Result<serde_json::Value, String> {
    let config = folder.join("config");
    let said = run_with_input(
        cli,
        &std::env::temp_dir(),
        &["--config", &config.to_string_lossy(), "graphql", service],
        query,
    )?;
    serde_json::from_str(&said).map_err(|e| format!("{service}.sr.ht: {e}"))
}

fn repositories(cli: &Path, account: &str) -> Result<Vec<(RemoteWebsite, String)>, String> {
    let folder = folder_of(account)?;
    let mut websites = Vec::new();
    let mut cursor = serde_json::Value::Null;
    for _ in 0..20 {
        let query = format!(
            "query {{ me {{ repositories(cursor: {cursor}) {{ results {{ rid name updated visibility }} cursor }} }} }}"
        );
        let mut listed = ask(cli, &folder, "git", &query)?;
        let page = listed["me"]["repositories"].take();
        let Some(repositories) = page["results"].as_array() else {
            return Err(format!("{account} did not list the repositories: {page}"));
        };
        websites.extend(repositories.iter().filter_map(|repository| {
            let repo = repository["name"].as_str()?;
            Some((
                RemoteWebsite {
                    id: repository["rid"].as_str()?.to_string(),
                    name: repo.strip_prefix(SAAS_PREFIX)?.to_string(),
                    place: format!("{account}/{repo}"),
                    changed_at: repository["updated"].as_str().map(String::from),
                    private: repository["visibility"].as_str() == Some("PRIVATE"),
                },
                sent_to(account, repo),
            ))
        }));
        cursor = page["cursor"].clone();
        if cursor.is_null() {
            break;
        }
    }
    websites.sort_by(|(a, _), (b, _)| b.changed_at.cmp(&a.changed_at));
    Ok(websites)
}

fn sent_to(account: &str, repo: &str) -> String {
    format!(
        "git@git.sr.ht:{}/{repo}",
        account.trim_start_matches("sr.ht/")
    )
}

/// None when no account is here: the ssh of the user then does as it can
fn key_for(site: &Path) -> Vec<String> {
    user_of(site)
        .map(|user| with_key(&accounts_folder().join(user)))
        .into_iter()
        .collect()
}

fn with_key(folder: &Path) -> String {
    // git hands it to a shell
    let key = folder.join("key").to_string_lossy().replace('\'', r"'\''");
    // Nobody is there to say yes to a server ssh sees for the first time
    format!(
        "core.sshCommand=ssh -i '{key}' -o IdentitiesOnly=yes -o StrictHostKeyChecking=accept-new"
    )
}

fn is_sourcehut(host: &str) -> bool {
    host == "sr.ht" || host.ends_with(".sr.ht")
}

/// Where the build clones the website from
///
/// Built from the parts of the remote rather than passed along: a remote can
/// carry a token.
fn clone_url(remote: &Remote) -> String {
    format!("git@{}:~{}/{}", remote.host, remote.owner, remote.repo)
}

fn address_of(remote: &Remote, options: &PublicationOptions) -> String {
    match options.named(WEBSITE_URL) {
        Some(named) => named.to_string(),
        None => default_address(remote),
    }
}

/// Where the files of a website go, on its domain
fn folder_at(website: &tauri::Url) -> String {
    format!("{}/", website.path().trim_end_matches('/'))
}

/// A folder for each website: pages.sr.ht gives a user a single domain, and
/// what goes to its root replaces everything there
fn default_address(remote: &Remote) -> String {
    let name = remote
        .repo
        .strip_prefix(SAAS_PREFIX)
        .unwrap_or(&remote.repo);
    format!("https://{}.srht.site/{name}/", remote.owner)
}
