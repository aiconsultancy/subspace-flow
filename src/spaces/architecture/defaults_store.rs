use gpui_flow::ToolDefaults;
use std::path::{Path, PathBuf};

pub(crate) fn default_path() -> Option<PathBuf> {
    if let Some(value) = std::env::var_os("SUBSPACE_DEFAULTS_PATH")
        && !value.is_empty()
    {
        return Some(PathBuf::from(value));
    }
    super::canvas_file::data_directory().map(|dir| dir.join("defaults.json"))
}

pub(crate) fn load(path: &Path) -> ToolDefaults {
    let Ok(Some(bytes)) = crate::diagram::read(path) else {
        return ToolDefaults::default();
    };
    serde_json::from_slice::<ToolDefaults>(&bytes)
        .ok()
        .filter(ToolDefaults::is_valid)
        .unwrap_or_default()
}

pub(crate) fn save(path: &Path, defaults: &ToolDefaults) -> Result<(), String> {
    if !defaults.is_valid() {
        return Err("Invalid tool defaults".into());
    }
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let _guard = crate::diagram::lock(path)?;
    let bytes = serde_json::to_vec_pretty(defaults).map_err(|error| error.to_string())?;
    crate::spaces::builder::document::write_file(path, &bytes)
}

#[cfg(test)]
mod tests {
    use super::{load, save};
    use gpui_flow::{
        ConnectorRoute, ConnectorToolDefaults, NoteToolDefaults, PencilToolDefaults,
        ShapeToolDefaults, TextFont, TextSize, ToolDefaults,
    };

    fn sample() -> ToolDefaults {
        ToolDefaults {
            rectangle: ShapeToolDefaults {
                fill: Some(0xdceaff),
                stroke: Some(0x147565),
                stroke_width: Some(3),
            },
            arrow: ConnectorToolDefaults {
                route: Some(ConnectorRoute::Elbow),
                dashed: Some(true),
                start_marker: None,
                end_marker: Some(gpui_flow::MarkerType::ArrowOpen),
            },
            pencil: PencilToolDefaults {
                color: Some(0x147565),
                width: Some(5),
                recognize: Some(false),
                taper: Some(false),
                smoothing: Some(false),
                gestures: Some(true),
            },
            note: NoteToolDefaults {
                font: Some(TextFont::Hand),
                size: Some(TextSize::Large),
            },
            sticky: Some(true),
            ..Default::default()
        }
    }

    #[test]
    fn save_and_load_round_trip_tool_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested").join("defaults.json");
        let defaults = sample();
        save(&path, &defaults).unwrap();
        assert_eq!(load(&path), defaults);
    }

    #[test]
    fn load_falls_back_for_missing_corrupt_and_invalid_files() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("defaults.json");
        assert_eq!(load(&missing), ToolDefaults::default());

        let corrupt = dir.path().join("corrupt.json");
        std::fs::write(&corrupt, b"{not json").unwrap();
        assert_eq!(load(&corrupt), ToolDefaults::default());

        let invalid = dir.path().join("invalid.json");
        std::fs::write(
            &invalid,
            br#"{"rectangle":{"stroke_width":200},"pencil":{"color":16777216}}"#,
        )
        .unwrap();
        assert_eq!(load(&invalid), ToolDefaults::default());
    }

    #[test]
    fn save_rejects_invalid_defaults_without_writing() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("defaults.json");
        let invalid_width = ToolDefaults {
            rectangle: ShapeToolDefaults {
                stroke_width: Some(0),
                ..Default::default()
            },
            ..Default::default()
        };
        assert!(save(&path, &invalid_width).is_err());
        assert!(!path.exists());

        let invalid_color = ToolDefaults {
            pencil: PencilToolDefaults {
                color: Some(0x1ff_ffff),
                ..Default::default()
            },
            ..Default::default()
        };
        assert!(save(&path, &invalid_color).is_err());
        assert!(!path.exists());
    }
}
