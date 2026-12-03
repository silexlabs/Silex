/*
 * Silex website builder - desktop app.
 * Copyright (c) 2023 lexoyo and Silex Labs foundation
 *
 * This program is free software: you can redistribute it and/or modify
 * it under the terms of the GNU Affero General Public License as published by
 * the Free Software Foundation, version 3 of the License.
 */

//! What the integrations share, none of it an integration

pub mod address;
pub mod cli;
pub mod git;
pub mod install;
pub mod pipeline;
pub mod programs;
pub mod remote;
pub(crate) mod run;
