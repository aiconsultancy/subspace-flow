//! Subspace Flow: a Subspace desktop demo application recreating React Flow
//! examples as native Subspace Spaces using `gpui-flow`.

mod diagram;
mod flow_space;
mod fonts;
mod inspector;
mod mcp;
mod sketch;
mod spaces;
mod web;

use std::process::ExitCode;

use subspace_framework::product::{
    BoardDescriptor, BuildInfo, BuildKind, DEFAULT_THEME_DOCUMENT, ProductDescriptor,
};
use subspace_framework::shell::{BoardRegistration, ProductBuild, launch};

const DEFAULT_THEME_NAME: &str = "Twilight Two";

const THEMES: &[&str] = &[
    "twilight-two",
    "one-dark",
    DEFAULT_THEME_DOCUMENT,
    "catppuccin",
    "tokyonight",
    "gruvbox",
    "everforest",
    "solarized",
    "ayu",
    "flexoki",
    "macos-classic",
    "macos-classic-dark-remix",
];

fn board(id: &str) -> BoardDescriptor {
    BoardDescriptor {
        id: id.into(),
        aliases: Vec::new(),
        former_ids: Vec::new(),
        default_enabled: true,
    }
}

fn descriptor() -> ProductDescriptor {
    ProductDescriptor {
        id: "subspace-flow".into(),
        binary_name: "subspace-flow".into(),
        display_name: "Subspace Flow".into(),
        bundle_id: "ai.consultancy.subspace-flow".into(),
        release_repository: "aiconsultancy/subspace-flow".into(),
        icon_paths: Vec::new(),
        credits: vec![
            "Built on Subspace Framework and GPUI Kit.".into(),
            "Node graph engine powered by gpui-flow (inspired by React Flow / xyflow).".into(),
        ],
        themes: THEMES.iter().map(|id| (*id).into()).collect(),
        default_theme: Some(DEFAULT_THEME_NAME.into()),
        command_mount: Default::default(),
        boards: vec![
            board(spaces::overview::ID),
            board(spaces::custom_nodes::ID),
            board(spaces::edge_types::ID),
            board(spaces::layout::ID),
            board(spaces::force::ID),
            board(spaces::subflows::ID),
            board(spaces::builder::ID),
            board(spaces::mindmap::ID),
            board(spaces::stress::ID),
            board(spaces::workflows::ID),
            board(spaces::computing::ID),
            board(spaces::validation::ID),
            board(spaces::whiteboard::ID),
            board(spaces::max_patcher::ID),
            board(spaces::architecture::ID),
        ],
        update: None,
    }
}

fn registrations() -> Vec<BoardRegistration> {
    vec![
        BoardRegistration::new::<spaces::overview::OverviewSpace>(),
        BoardRegistration::new::<spaces::custom_nodes::CustomNodesSpace>(),
        BoardRegistration::new::<spaces::edge_types::EdgeTypesSpace>(),
        BoardRegistration::new::<spaces::layout::LayoutSpace>(),
        BoardRegistration::new::<spaces::force::ForceSpace>(),
        BoardRegistration::new::<spaces::subflows::SubflowsSpace>(),
        BoardRegistration::new::<spaces::builder::BuilderSpace>(),
        BoardRegistration::new::<spaces::mindmap::MindMapSpace>(),
        BoardRegistration::new::<spaces::stress::StressSpace>(),
        BoardRegistration::new::<spaces::workflows::WorkflowsSpace>(),
        BoardRegistration::new::<spaces::computing::ComputingSpace>(),
        BoardRegistration::new::<spaces::validation::ValidationSpace>(),
        BoardRegistration::new::<spaces::whiteboard::WhiteboardSpace>(),
        BoardRegistration::new::<spaces::max_patcher::MaxPatcherSpace>(),
        BoardRegistration::new::<spaces::architecture::Architecture>(),
    ]
}

pub fn flow() -> ExitCode {
    run(descriptor(), registrations())
}

pub fn diagrams() -> ExitCode {
    let product = ProductDescriptor {
        id: "subspace-diagrams".into(),
        binary_name: "subspace-diagrams".into(),
        display_name: "Subspace Diagrams".into(),
        bundle_id: "ai.consultancy.subspace-diagrams".into(),
        boards: vec![board(spaces::architecture::ID), board(spaces::mindmap::ID)],
        ..descriptor()
    };
    run(
        product,
        vec![
            BoardRegistration::new::<spaces::architecture::Architecture>(),
            BoardRegistration::new::<spaces::mindmap::MindMapSpace>(),
        ],
    )
}

fn run(product: ProductDescriptor, boards: Vec<BoardRegistration>) -> ExitCode {
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("web")) {
        return web::launch();
    }
    let info = match option_env!("DIAGRAMS_RELEASE_COMMIT") {
        Some(commit) => BuildInfo {
            repository: Some("aiconsultancy/subspace-flow"),
            commit,
            branch: option_env!("DIAGRAMS_RELEASE_BRANCH").unwrap_or("detached"),
            timestamp: option_env!("DIAGRAMS_RELEASE_TIME").unwrap_or("unknown"),
            unix_time: option_env!("DIAGRAMS_RELEASE_EPOCH")
                .and_then(|t| t.parse().ok())
                .unwrap_or_default(),
            target: "aarch64-apple-darwin",
            profile: "release",
            kind: BuildKind::Release,
            host: "macos",
            dirty: false,
        },
        None => BuildInfo::UNSTAMPED,
    };
    let mut build = ProductBuild::new(product, env!("CARGO_PKG_VERSION"), info);
    build.fonts = fonts::bundled();
    launch(build, boards, &[], subspace_framework::board_command::run)
}
