//! Bundled fonts matching Subspace Desktop (Inter & JetBrains Mono).

use subspace_framework::shell::BundledFont;

const INTER: &str = "Inter";
const JETBRAINS_MONO: &str = "JetBrains Mono";

pub fn bundled() -> &'static [BundledFont] {
    const FONTS: &[BundledFont] = &[
        BundledFont::new(
            "Kalam",
            include_bytes!("../assets/fonts/kalam/Kalam-Regular.ttf"),
        ),
        BundledFont::new(
            INTER,
            include_bytes!(
                "../../subspace/main/subspace-desktop/products/subspace/assets/fonts/Inter-Regular.ttf"
            ),
        ),
        BundledFont::new(
            INTER,
            include_bytes!(
                "../../subspace/main/subspace-desktop/products/subspace/assets/fonts/Inter-Italic.ttf"
            ),
        ),
        BundledFont::new(
            INTER,
            include_bytes!(
                "../../subspace/main/subspace-desktop/products/subspace/assets/fonts/Inter-Medium.ttf"
            ),
        ),
        BundledFont::new(
            INTER,
            include_bytes!(
                "../../subspace/main/subspace-desktop/products/subspace/assets/fonts/Inter-SemiBold.ttf"
            ),
        ),
        BundledFont::new(
            INTER,
            include_bytes!(
                "../../subspace/main/subspace-desktop/products/subspace/assets/fonts/Inter-Bold.ttf"
            ),
        ),
        BundledFont::new(
            INTER,
            include_bytes!(
                "../../subspace/main/subspace-desktop/products/subspace/assets/fonts/Inter-BoldItalic.ttf"
            ),
        ),
        BundledFont::new(
            JETBRAINS_MONO,
            include_bytes!(
                "../../subspace/main/subspace-desktop/products/subspace/assets/fonts/JetBrainsMono-Regular.ttf"
            ),
        ),
        BundledFont::new(
            JETBRAINS_MONO,
            include_bytes!(
                "../../subspace/main/subspace-desktop/products/subspace/assets/fonts/JetBrainsMono-Italic.ttf"
            ),
        ),
        BundledFont::new(
            JETBRAINS_MONO,
            include_bytes!(
                "../../subspace/main/subspace-desktop/products/subspace/assets/fonts/JetBrainsMono-Medium.ttf"
            ),
        ),
        BundledFont::new(
            JETBRAINS_MONO,
            include_bytes!(
                "../../subspace/main/subspace-desktop/products/subspace/assets/fonts/JetBrainsMono-SemiBold.ttf"
            ),
        ),
        BundledFont::new(
            JETBRAINS_MONO,
            include_bytes!(
                "../../subspace/main/subspace-desktop/products/subspace/assets/fonts/JetBrainsMono-Bold.ttf"
            ),
        ),
        BundledFont::new(
            JETBRAINS_MONO,
            include_bytes!(
                "../../subspace/main/subspace-desktop/products/subspace/assets/fonts/JetBrainsMono-BoldItalic.ttf"
            ),
        ),
    ];
    FONTS
}
