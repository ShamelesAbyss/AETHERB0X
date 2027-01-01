//! Offline check of AETHERB0X's actual representative field texture.
//! Output is measured CPU asset QA, not native translocated organism art,
//! Android rendering, or a qualification of every live animation.
use aetherbox::{
    specimen_studio::catalogue,
    studio_species_page::{
        FrameRef, SpeciesPage, SpeciesPose, CONTENT, GUTTER, PACKED_FRAME_COUNT,
    },
};
use eidolith_prometheus::{
    argus::{measure_silhouette_quality, measure_temporal_stability},
    png::ImageRgba,
};
use std::collections::BTreeSet;

fn crop(page: &SpeciesPage, frame: FrameRef, slots: &mut BTreeSet<[usize; 4]>) -> ImageRgba {
    let [x, y, w, h] = frame.rect;
    assert_eq!([w, h], [CONTENT; 2]);
    assert!(slots.insert(frame.rect), "two frames claim the same slot");
    assert!((x - GUTTER) % (CONTENT + 2 * GUTTER) == 0);
    assert!((y - GUTTER) % (CONTENT + 2 * GUTTER) == 0);
    assert!(x + w + GUTTER <= page.image.width && y + h + GUTTER <= page.image.height);
    assert!(frame
        .pivot_px
        .into_iter()
        .all(|v| (0.0..=CONTENT as f32).contains(&v)));
    let mut inner = ImageRgba::new(w, h, [0; 4]);
    for iy in y - GUTTER..y + h + GUTTER {
        for ix in x - GUTTER..x + w + GUTTER {
            let px = page.image.get(ix, iy);
            if (x..x + w).contains(&ix) && (y..y + h).contains(&iy) {
                inner.set(ix - x, iy - y, px);
            } else {
                assert_eq!(px[3], 0, "nontransparent gutter at {ix},{iy}");
            }
        }
    }
    inner
}

fn main() {
    let page = SpeciesPage::bake().expect("actual selector-4 texture");
    let mut slots = BTreeSet::new();
    let mut passed = 0usize;
    let mut with_orphans = 0usize;
    let mut low_contrast = 0usize;
    let mut weak_coverage = 0usize;
    let mut min_walk_churn = 1.0f32;
    let mut max_walk_churn = 0.0f32;
    let mut sample = |name: &str, image: &ImageRgba| {
        let r = measure_silhouette_quality(image);
        assert!(r.opaque_pixels >= 8 && r.contrast_ratio.is_finite());
        let [min_x, min_y, max_x, max_y] = r.bounding_box;
        assert!(0 < min_x && 0 < min_y && min_x <= max_x && min_y <= max_y);
        assert!(max_x < CONTENT - 1 && max_y < CONTENT - 1);
        passed += usize::from(r.pass);
        with_orphans += usize::from(r.orphan_pixels != 0);
        low_contrast += usize::from(r.contrast_ratio < 2.5);
        weak_coverage += usize::from(r.opaque_pixels <= 20);
        println!(
            "{name}\t{}\t{}\t{:.3}\t{:?}\t{}",
            r.opaque_pixels, r.orphan_pixels, r.contrast_ratio, r.bounding_box, r.pass
        );
    };
    println!("frame\topaque_pixels\torphans\tcontrast\tbounds\targus_pass");
    for entry in catalogue() {
        let frames = SpeciesPose::ALL.map(|pose| {
            let f = page.frame(entry, pose).expect("preferred archetype frame");
            let image = crop(&page, f, &mut slots);
            sample(
                &format!("{:?}/{:?}/{pose:?}", entry.kingdom, entry.plan),
                &image,
            );
            image
        });
        let churn = measure_temporal_stability(&frames[2..]);
        assert!((0.0..=1.0).contains(&churn));
        min_walk_churn = min_walk_churn.min(churn);
        max_walk_churn = max_walk_churn.max(churn);
    }
    let rooted = page.rooted_botanical_frame().expect("native Dormant frame");
    sample(
        "VerdantWoodlands/BotanicalAmbulatory/DormantRest",
        &crop(&page, rooted, &mut slots),
    );
    assert_eq!(slots.len(), PACKED_FRAME_COUNT);
    assert_eq!(
        passed,
        slots.len(),
        "stock silhouette gate must pass every packed frame"
    );
    eprintln!(
        "Selector4 total={} native_ARGUS_pass={} orphan_frames={} low_contrast_frames={} sparse_frames={} walk_pair_churn=[{:.3},{:.3}]; counts can overlap",
        slots.len(), passed, with_orphans, low_contrast, weak_coverage, min_walk_churn, max_walk_churn
    );
}
