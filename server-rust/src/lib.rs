/*
 * Silex website builder, free/libre no-code tool for makers.
 * Copyright (c) 2023 lexoyo and Silex Labs foundation
 *
 * This program is free software: you can redistribute it and/or modify
 * it under the terms of the GNU Affero General Public License as published by
 * the Free Software Foundation, version 3 of the License.
 */

//! Silex server
//!
//! Serves the Silex editor and the API it needs, on top of a directory of
//! websites. It knows nothing about the machine it runs on: it starts no
//! process and never leaves its data path.

mod actions;
mod config;
mod error;
pub mod frontend;
mod held;
mod history;
mod jobs;
pub mod message;
mod models;
mod publish;
mod routes;
pub mod said;
mod storage;

use axum::Router;
use tower_http::trace::TraceLayer;

pub use actions::{
    Actions, Hosting, OptionsChoice, OptionsField, OptionsForm, PublicationOptions, WEBSITE_URL,
};
pub use config::{Config, PORT};
pub use history::{repository, tag, untag, version, Versioned, TEMPLATE_REMOTE};
pub use jobs::{Job, JobData, JobStatus, Jobs};
pub use models::{Ssg, WebsiteId, PUBLIC_FOLDER, WEBSITE_DATA_FILE};
pub use storage::{create_website_from_copy, create_website_from_template, forget_hosting};

/// Build the application router, ready to be served
pub async fn build_app(config: Config) -> (Router, u16) {
    if let Err(e) = storage::init(&config.data_path).await {
        tracing::warn!("Failed to create the data directory: {}", e);
    }

    let app = Router::new()
        .nest("/api", routes::api_routes(config.body_limit))
        .with_state(routes::AppState::new(&config));

    // `Error` already logs what failed, with the reason this layer does not know
    let app = frontend::configure(app).layer(TraceLayer::new_for_http().on_failure(()));

    (app, PORT)
}
