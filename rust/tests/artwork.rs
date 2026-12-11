pub use mp3tag_core::model;

#[path = "../src/artwork.rs"]
mod artwork;

use artwork::{CoverSettings, plan_artwork_save};
use mp3tag_core::{Artwork, ArtworkType};

fn image(kind: ArtworkType, byte: u8, size: usize) -> Artwork {
    Artwork {
        mime_type: "image/jpeg".into(),
        picture_type: kind,
        description: String::new(),
        data: vec![byte; size],
    }
}

#[test]
fn embeds_front_and_back_in_stable_order() {
    let front = image(ArtworkType::FrontCover, 1, 10);
    let back = image(ArtworkType::BackCover, 2, 8);
    let plan = plan_artwork_save(
        &[],
        &[front.clone(), back.clone()],
        &CoverSettings::default(),
    );
    assert_eq!(plan.embed, vec![front, back]);
    assert!(plan.export.is_empty());
    assert!(plan.remove.is_empty());
}

#[test]
fn only_one_front_is_selected_but_back_images_are_kept() {
    let first = image(ArtworkType::FrontCover, 1, 10);
    let second = image(ArtworkType::FrontCover, 2, 20);
    let back = image(ArtworkType::BackCover, 3, 5);
    let plan = plan_artwork_save(
        &[],
        &[first.clone(), second, back.clone()],
        &CoverSettings::default(),
    );
    assert_eq!(plan.embed, vec![first, back]);
}

#[test]
fn remove_exports_existing_cover_before_removing_it() {
    let old = image(ArtworkType::FrontCover, 1, 10);
    let settings = CoverSettings {
        save_images_to_tags: false,
        save_images_to_files: true,
        remove_images_from_tags: true,
        ..CoverSettings::default()
    };
    let plan = plan_artwork_save(std::slice::from_ref(&old), &[], &settings);
    assert!(plan.embed.is_empty());
    assert_eq!(plan.export, vec![old.clone()]);
    assert_eq!(plan.remove, vec![old]);
}

#[test]
fn smaller_and_selected_types_are_not_replaced() {
    let old_front = image(ArtworkType::FrontCover, 1, 20);
    let old_back = image(ArtworkType::BackCover, 2, 10);
    let new_front = image(ArtworkType::FrontCover, 3, 5);
    let new_back = image(ArtworkType::BackCover, 4, 30);
    let settings = CoverSettings {
        dont_replace_with_smaller_cover: true,
        dont_replace_cover_of_types: true,
        dont_replace_included_types: vec![ArtworkType::BackCover],
        ..CoverSettings::default()
    };
    let plan = plan_artwork_save(
        &[old_front.clone(), old_back.clone()],
        &[new_front, new_back],
        &settings,
    );
    assert_eq!(plan.embed, vec![old_front, old_back]);
}

#[test]
fn replacement_removes_old_image_and_preserves_unrelated_art() {
    let old_front = image(ArtworkType::FrontCover, 1, 5);
    let old_back = image(ArtworkType::BackCover, 2, 5);
    let new_front = image(ArtworkType::FrontCover, 3, 8);
    let plan = plan_artwork_save(
        &[old_front.clone(), old_back.clone()],
        std::slice::from_ref(&new_front),
        &CoverSettings::default(),
    );
    assert_eq!(plan.embed, vec![old_back, new_front]);
    assert!(plan.remove.is_empty());
}
