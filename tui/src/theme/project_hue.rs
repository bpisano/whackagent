//! The hues a project can take, readable on the dark background and apart from state colors.

use ratatui::style::Color;

/// A project's hue, picked by the user or derived from its name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectHue {
    /// `#6cc5d9`.
    Cyan,
    /// `#4fd1b5`.
    Turquoise,
    /// `#c3db6e`.
    Lime,
    /// `#ecd56a`.
    Citron,
    /// `#d9b38c`.
    Sable,
    /// `#f4b08c`.
    Peche,
    /// `#e48fc0`.
    Rose,
    /// `#a99bd0`.
    Mauve,
    /// `#97a6ee`.
    Pervenche,
    /// `#8ea7c2`.
    Acier,
    /// `#a9ab6c`.
    Olive,
    /// `#b8b2a7`.
    Pierre,
}

impl ProjectHue {
    /// Every hue, in picker order.
    pub const ALL: [Self; 12] = [
        Self::Cyan,
        Self::Turquoise,
        Self::Lime,
        Self::Citron,
        Self::Sable,
        Self::Peche,
        Self::Rose,
        Self::Mauve,
        Self::Pervenche,
        Self::Acier,
        Self::Olive,
        Self::Pierre,
    ];

    /// The hue of a project named `name` that has no chosen one, stable wherever its tab moves.
    #[must_use]
    pub fn for_name(name: &str) -> Self {
        let hash = name.bytes().fold(5381_u32, |hash, byte| {
            hash.wrapping_mul(33) ^ u32::from(byte)
        });
        Self::ALL[usize::try_from(hash).unwrap_or_default() % Self::ALL.len()]
    }

    /// The hue called `name`, as [`Self::name`] gives it; none for a name no hue has.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|hue| hue.name() == name)
    }

    /// Its name, shown to the user and saved.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Cyan => "Cyan",
            Self::Turquoise => "Turquoise",
            Self::Lime => "Lime",
            Self::Citron => "Citron",
            Self::Sable => "Sable",
            Self::Peche => "Pêche",
            Self::Rose => "Rose",
            Self::Mauve => "Mauve",
            Self::Pervenche => "Pervenche",
            Self::Acier => "Acier",
            Self::Olive => "Olive",
            Self::Pierre => "Pierre",
        }
    }

    /// The color it draws with.
    #[must_use]
    pub const fn color(self) -> Color {
        match self {
            Self::Cyan => Color::Rgb(108, 197, 217),
            Self::Turquoise => Color::Rgb(79, 209, 181),
            Self::Lime => Color::Rgb(195, 219, 110),
            Self::Citron => Color::Rgb(236, 213, 106),
            Self::Sable => Color::Rgb(217, 179, 140),
            Self::Peche => Color::Rgb(244, 176, 140),
            Self::Rose => Color::Rgb(228, 143, 192),
            Self::Mauve => Color::Rgb(169, 155, 208),
            Self::Pervenche => Color::Rgb(151, 166, 238),
            Self::Acier => Color::Rgb(142, 167, 194),
            Self::Olive => Color::Rgb(169, 171, 108),
            Self::Pierre => Color::Rgb(184, 178, 167),
        }
    }

    /// The hue `steps` places further in picker order, back for a negative count, wrapping
    /// around.
    #[must_use]
    pub fn shifted(self, steps: isize) -> Self {
        let count = Self::ALL.len().cast_signed();
        let index = self as isize;
        Self::ALL[(index + steps).rem_euclid(count).cast_unsigned()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_project_keeps_its_hue() {
        assert_eq!(
            ProjectHue::for_name("weathr"),
            ProjectHue::for_name("weathr")
        );
    }

    #[test]
    fn projects_spread_over_the_palette() {
        assert_ne!(
            ProjectHue::for_name("weathr"),
            ProjectHue::for_name("whackagent")
        );
    }

    #[test]
    fn every_hue_comes_back_from_its_name() {
        for hue in ProjectHue::ALL {
            assert_eq!(ProjectHue::named(hue.name()), Some(hue));
        }
        assert_eq!(ProjectHue::named("Fuchsia"), None);
    }

    #[test]
    fn shifting_wraps_around_both_ends() {
        assert_eq!(ProjectHue::Pierre.shifted(1), ProjectHue::Cyan);
        assert_eq!(ProjectHue::Cyan.shifted(-1), ProjectHue::Pierre);
        assert_eq!(ProjectHue::Cyan.shifted(1), ProjectHue::Turquoise);
    }
}
