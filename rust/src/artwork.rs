use crate::model::{Artwork, ArtworkType};

/// Options controlling the handling of cover art.
///
/// The names intentionally match the existing cover-art preferences.  The
/// planner does not perform any I/O; it only decides which pictures belong in
/// each of the three operations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoverSettings {
    pub save_images_to_tags: bool,
    pub save_images_to_files: bool,
    pub remove_images_from_tags: bool,
    pub embed_only_one_front_image: bool,
    pub save_only_one_front_image: bool,
    pub dont_replace_with_smaller_cover: bool,
    pub dont_replace_cover_of_types: bool,
    pub dont_replace_included_types: Vec<ArtworkType>,
}

impl Default for CoverSettings {
    fn default() -> Self {
        Self {
            save_images_to_tags: true,
            save_images_to_files: false,
            remove_images_from_tags: false,
            embed_only_one_front_image: true,
            save_only_one_front_image: false,
            dont_replace_with_smaller_cover: false,
            dont_replace_cover_of_types: false,
            dont_replace_included_types: Vec::new(),
        }
    }
}

/// The deterministic, side-effect-free result of planning an artwork save.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ArtworkSavePlan {
    /// Pictures to write to the tag, in their resulting stable order.
    pub embed: Vec<Artwork>,
    /// Pictures to write as separate files, in source order.
    pub export: Vec<Artwork>,
    /// Existing pictures to remove from the tag.
    pub remove: Vec<Artwork>,
}

/// Plans an artwork update without reading files or touching the filesystem.
///
/// Incoming artwork replaces existing artwork of the same semantic type.
/// Replacement can be disabled for selected types or when the incoming image
/// is smaller (byte length is the only size available at this domain layer).
/// Existing artwork is retained when it is not replaced.  Thus disabling
/// embedding or supplying no replacement cannot accidentally lose a cover.
pub fn plan_artwork_save(
    existing: &[Artwork],
    incoming: &[Artwork],
    settings: &CoverSettings,
) -> ArtworkSavePlan {
    let incoming = incoming.to_vec();
    let mut accepted = Vec::new();
    let mut replaced = vec![false; existing.len()];

    for candidate in incoming {
        let matching: Vec<usize> = existing
            .iter()
            .enumerate()
            .filter_map(|(index, artwork)| {
                (artwork.picture_type == candidate.picture_type).then_some(index)
            })
            .collect();

        let blocked = settings.dont_replace_cover_of_types
            && settings
                .dont_replace_included_types
                .iter()
                .any(|kind| kind == &candidate.picture_type);
        let smaller = settings.dont_replace_with_smaller_cover
            && matching
                .iter()
                .any(|&index| candidate.data.len() < existing[index].data.len());

        if !blocked && !smaller {
            for index in matching {
                replaced[index] = true;
            }
            accepted.push(candidate);
        }
    }

    let retained: Vec<Artwork> = existing
        .iter()
        .enumerate()
        .filter_map(|(index, artwork)| (!replaced[index]).then_some(artwork.clone()))
        .collect();

    let mut resulting = retained.clone();
    resulting.extend(accepted.iter().cloned());

    let export = if settings.save_images_to_files {
        let mut pictures = accepted.clone();
        if settings.remove_images_from_tags {
            // Removing an existing cover must never remove its only copy.
            let retained_for_export: Vec<Artwork> = retained
                .iter()
                .filter(|artwork| !pictures.iter().any(|item| item == *artwork))
                .cloned()
                .collect();
            pictures.extend(retained_for_export);
        }
        limit_front(pictures, settings.save_only_one_front_image)
    } else {
        Vec::new()
    };

    let embed = if settings.save_images_to_tags {
        resulting
    } else {
        Vec::new()
    };

    let remove = if settings.remove_images_from_tags {
        existing.to_vec()
    } else {
        Vec::new()
    };

    ArtworkSavePlan {
        embed: limit_front(embed, settings.embed_only_one_front_image),
        export,
        remove,
    }
}

fn limit_front(mut artwork: Vec<Artwork>, one_front: bool) -> Vec<Artwork> {
    if one_front {
        let mut found = false;
        artwork.retain(|item| {
            if item.picture_type != ArtworkType::FrontCover {
                true
            } else if found {
                false
            } else {
                found = true;
                true
            }
        });
    }
    artwork
}
