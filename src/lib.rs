//! Subspace Flow: a Subspace desktop demo application recreating React Flow
//! examples as native Subspace Spaces using `gpui-flow`.

mod flow_space;
mod fonts;
mod inspector;
mod sketch;
mod spaces;

use std::process::ExitCode;

use subspace_framework::product::{
    BoardDescriptor, BuildInfo, DEFAULT_THEME_DOCUMENT, ProductDescriptor,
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
    let mut build = ProductBuild::new(product, env!("CARGO_PKG_VERSION"), BuildInfo::UNSTAMPED);
    build.fonts = fonts::bundled();
    launch(build, boards, &[], subspace_framework::board_command::run)
}
