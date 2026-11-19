//! The slice of `cargo metadata` we actually read.

use crate::toolchain::config;
use crate::util;
use anyhow::{Context, Result};
use serde::Deserialize;
use std::path::Path;
use std::process::Command;

#[derive(Deserialize)]
pub struct Metadata {
    pub packages: Vec<Package>,
    /// Package ids of the workspace's own members, as opposed to the full
    /// dependency graph in `packages`.
    pub workspace_members: Vec<String>,
    pub resolve: Resolve,
    pub target_directory: std::path::PathBuf,
}

#[derive(Deserialize)]
pub struct Package {
    pub id: String,
    pub name: String,
    pub targets: Vec<Target>,
    /// `[package.metadata]` from Cargo.toml
    #[serde(default)]
    pub metadata: Option<serde_json::Value>,
}

#[derive(Deserialize)]
pub struct Target {
    pub name: String,
    /// "bin", "lib", "test"
    pub kind: Vec<String>,
    /// The crate root, main.rs for a bin
    pub src_path: std::path::PathBuf,
}

#[derive(Deserialize)]
pub struct Resolve {
    /// None in a virtual workspace, where no single package is the root.
    pub root: Option<String>,
}

pub fn load(project: &Path) -> Result<Metadata> {
    let out = util::capture_with_stderr(
        Command::new("cargo")
            .current_dir(project)
            .env("RUSTUP_TOOLCHAIN", config::rust_channel()?)
            .args(["metadata", "--format-version", "1"]),
    )?;
    serde_json::from_str(&out).context("could not parse cargo metadata")
}
