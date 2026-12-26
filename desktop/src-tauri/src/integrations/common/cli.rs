/*
 * Silex website builder - desktop app.
 * Copyright (c) 2023 lexoyo and Silex Labs foundation
 *
 * This program is free software: you can redistribute it and/or modify
 * it under the terms of the GNU Affero General Public License as published by
 * the Free Software Foundation, version 3 of the License.
 */

//! The CLI an integration runs: where it is, whether it runs, in what version

use std::path::{Path, PathBuf};

use silex_server::said::Said;

use super::{install, programs, run};
use crate::integrations::integration::{Integration, Step, StepAction, StepState};
use crate::integrations::IntegrationState;
use crate::locales::key;

/// The id of the step of the CLI, among the steps of an integration
pub const STEP: &str = "cli";

/// What is known of the CLI, written in `state`, and whether that changed
///
/// The path remembered is kept unless `look_again`: a program looked for once
/// is never looked for again, so that an app started from a launcher does not
/// ask the login shell at every start.
pub(crate) fn check<I: Integration + ?Sized>(
    integration: &I,
    data_dir: &Path,
    state: &mut IntegrationState,
    look_again: bool,
) -> bool {
    let remembered = (!look_again).then(|| state.path.clone());
    let path = match remembered {
        Some(path) => path,
        None => located(integration, data_dir),
    };
    checked(integration, state, path)
}

/// Where the CLI is, written in `state`, without running it, and whether
/// that changed
#[cfg(target_os = "macos")]
pub(crate) fn locate<I: Integration + ?Sized>(
    integration: &I,
    data_dir: &Path,
    state: &mut IntegrationState,
    look_again: bool,
) -> bool {
    let id = integration.program();
    let found = (if look_again {
        programs::users_own(id).or_else(|| {
            integration
                .release()
                .and_then(|release| install::silex_copy(data_dir, id, release))
        })
    } else {
        state.path.clone()
    })
    .filter(|path| path.is_file());
    let changed = state.path != found || state.version.is_some() || state.broken;
    state.path = found;
    state.version = None;
    state.broken = false;
    changed
}

/// The CLI as a step of setting up its integration
pub(crate) fn step<I: Integration + ?Sized>(
    integration: &I,
    state: &IntegrationState,
    text: &'static str,
    about: Option<&'static str>,
) -> Step {
    let program = integration.program();
    let found = state.path.as_ref().is_some_and(|path| path.is_file());
    let too_old_version = state
        .version
        .as_deref()
        .zip(integration.minimum_version())
        .filter(|(version, _)| too_old(integration, version));
    let (step_state, detail) = match too_old_version {
        _ if !found => (
            StepState::Missing,
            Some(Said::new(key!("{program} is not on this computer.")).with("program", program)),
        ),
        _ if state.broken => (
            StepState::Broken,
            Some(
                Said::new(key!("{program} is on this computer but does not start."))
                    .with("program", program),
            ),
        ),
        Some((version, needed)) => (
            StepState::TooOld,
            Some(
                Said::new(key!(
                    "Silex requires {program} {needed} or later. Installed version: {version}."
                ))
                .with("program", program)
                .with("needed", needed)
                .with("version", version),
            ),
        ),
        None => (StepState::Done, None),
    };
    let installable = integration.release().is_some_and(install::has_archive_here);
    Step {
        id: STEP,
        name: program,
        text,
        about,
        manual: integration.install_url(),
        state: step_state,
        detail,
        action: if installable {
            StepAction::Install {
                opens_installer: false,
            }
        } else {
            StepAction::OpenUrl {
                url: integration.install_url(),
            }
        },
    }
}

/// Downloads the CLI into the folder of Silex
pub(crate) fn install<I: Integration + ?Sized>(
    integration: &I,
    data_dir: &Path,
) -> Result<(), Said> {
    let release = integration
        .release()
        .ok_or_else(|| Said::raw(format!("Silex cannot install {}", integration.program())))?;
    install::install(data_dir, integration.program(), release).map(|_| ())
}

/// The program of the user, else the copy of Silex
fn located<I: Integration + ?Sized>(integration: &I, data_dir: &Path) -> Option<PathBuf> {
    let id = integration.program();
    let ours = integration
        .release()
        .and_then(|release| install::silex_copy(data_dir, id, release));
    match (programs::users_own(id), ours) {
        (Some(theirs), Some(ours)) if !fits(integration, &theirs) => Some(ours),
        (theirs, ours) => theirs.or(ours),
    }
}

/// Whether the program runs, in a version Silex works with
pub(crate) fn fits<I: Integration + ?Sized>(integration: &I, path: &Path) -> bool {
    run::run(path, &std::env::temp_dir(), integration.version_args())
        .is_ok_and(|said| !too_old(integration, &run::readable(&said)))
}

/// Whether what the program answered when asked its version is older than
/// the version the integration needs
pub(crate) fn too_old<I: Integration + ?Sized>(integration: &I, version: &str) -> bool {
    integration.minimum_version().is_some_and(|needed| {
        let found = numbers(version);
        !found.is_empty() && found < numbers(needed)
    })
}

/// The numbers of the first word that starts with one, like 1, 89 and 0 in
/// `glab 1.89.0 (c6fca530)` or `rclone v1.76.0`
fn numbers(version: &str) -> Vec<u32> {
    version
        .split_whitespace()
        .map(|word| word.trim_start_matches('v'))
        .find(|word| word.starts_with(|c: char| c.is_ascii_digit()))
        .map(|word| word.split('.').map_while(|n| n.parse().ok()).collect())
        .unwrap_or_default()
}

/// What is known of a program, from where it is now and from what it answers
/// when asked its version, and whether that changed
fn checked<I: Integration + ?Sized>(
    integration: &I,
    state: &mut IntegrationState,
    path: Option<PathBuf>,
) -> bool {
    let id = integration.program();
    let Some(path) = path.filter(|path| path.is_file()) else {
        // Gone from the disk since it was found: keeping the path would fail
        // every publication
        if let Some(was) = &state.path {
            tracing::info!("{} is no longer at {}", id, was.display());
        }
        let changed = state.path.is_some() || state.version.is_some() || state.broken;
        state.path = None;
        state.version = None;
        state.broken = false;
        return changed;
    };
    let mut changed = state.path.as_ref() != Some(&path);
    state.path = Some(path.clone());

    // Asking for a version tells a program that is there but does not run
    // from one Silex can use
    match run::run(&path, &std::env::temp_dir(), integration.version_args()) {
        Ok(said) => {
            let version = run::readable(said.lines().next().unwrap_or_default())
                .trim()
                .to_string();
            if state.broken {
                tracing::info!("{} runs again", id);
            }
            if state.version.as_deref() != Some(version.as_str()) || state.broken {
                state.version = Some(version);
                state.broken = false;
                changed = true;
            }
        }
        Err(e) => {
            if !state.broken {
                tracing::warn!("{} is at {} but does not run: {}", id, path.display(), e);
                state.broken = true;
                changed = true;
            }
        }
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::integrations::{ftp, glab};

    #[test]
    fn tells_a_version_too_old() {
        assert!(too_old(&glab::Glab, "glab 1.89.0 (c6fca530)"));
        assert!(!too_old(&glab::Glab, "glab 1.130.0 (c6fca530)"));
        assert!(too_old(&ftp::Ftp, "rclone v1.74.3"));
        assert!(!too_old(&ftp::Ftp, "rclone v1.75.0"));
    }
}
