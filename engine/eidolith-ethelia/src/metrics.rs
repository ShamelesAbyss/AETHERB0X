//! Biodiversity mathematics, perceptual silhouette hashing (`dHash`),
//! radial silhouette signature vectors, pairwise IoU diversity, duplicate
//! detection, and trait distribution metrics (Section XVI).

use eidolith_prometheus::math::{luminance_u8, TAU};
use eidolith_prometheus::png::ImageRgba;

/// Compact quantitative fingerprint for one rendered specimen sprite.
#[derive(Clone, Debug)]
pub struct SilhouetteSignature {
    pub dhash: u64,
    pub radial_sectors: [f32; 16],
    pub fill_ratio: f32,
    pub aspect_ratio: f32,
}

/// Extract a 64-bit grayscale difference hash + 16-sector normalized silhouette profile.
pub fn compute_silhouette_signature(img: &ImageRgba) -> SilhouetteSignature {
    // 1. 9x8 luminance dHash
    let mut grid = [0.0f32; 72];
    for gy in 0..8 {
        for gx in 0..9 {
            let sx = (gx * img.width) / 9;
            let sy = (gy * img.height) / 8;
            let p = img.get(sx.min(img.width - 1), sy.min(img.height - 1));
            grid[gy * 9 + gx] = if p[3] == 0 { 0.0 } else { luminance_u8([p[0], p[1], p[2]]) + 0.05 };
        }
    }
    let mut dhash = 0u64;
    for gy in 0..8 {
        for gx in 0..8 {
            if grid[gy * 9 + gx] > grid[gy * 9 + gx + 1] {
                dhash |= 1u64 << (gy * 8 + gx);
            }
        }
    }

    // 2. Bounding box + center-of-mass + 16 radial extent sectors
    let mut opaque = 0usize;
    let mut min_x = img.width;
    let mut min_y = img.height;
    let mut max_x = 0usize;
    let mut max_y = 0usize;
    let mut cx_acc = 0.0f32;
    let mut cy_acc = 0.0f32;
    for y in 0..img.height {
        for x in 0..img.width {
            if img.get(x, y)[3] > 0 {
                opaque += 1;
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x);
                max_y = max_y.max(y);
                cx_acc += x as f32;
                cy_acc += y as f32;
            }
        }
    }
    let mut sectors = [0.0f32; 16];
    let mut max_r = 1.0f32;
    let (aspect, fill) = if opaque > 0 {
        let cx = cx_acc / opaque as f32;
        let cy = cy_acc / opaque as f32;
        for y in 0..img.height {
            for x in 0..img.width {
                if img.get(x, y)[3] > 0 {
                    let dx = x as f32 - cx;
                    let dy = y as f32 - cy;
                    let r = (dx * dx + dy * dy).sqrt();
                    let ang = dy.atan2(dx).rem_euclid(TAU);
                    let si = ((ang / TAU) * 16.0).floor() as usize % 16;
                    if r > sectors[si] {
                        sectors[si] = r;
                    }
                    if r > max_r {
                        max_r = r;
                    }
                }
            }
        }
        for s in &mut sectors {
            *s /= max_r;
        }
        let bw = (max_x - min_x + 1) as f32;
        let bh = (max_y - min_y + 1).max(1) as f32;
        (bw / bh, opaque as f32 / (img.width * img.height).max(1) as f32)
    } else {
        (1.0, 0.0)
    };

    SilhouetteSignature { dhash, radial_sectors: sectors, fill_ratio: fill, aspect_ratio: aspect }
}

/// Pairwise binary alpha silhouette IoU distance (`0.0 = identical`, `1.0 = disjoint`).
pub fn silhouette_iou_distance(a: &ImageRgba, b: &ImageRgba) -> f32 {
    if a.width != b.width || a.height != b.height {
        return 1.0;
    }
    let mut inter = 0usize;
    let mut union = 0usize;
    for y in 0..a.height {
        for x in 0..a.width {
            let oa = a.get(x, y)[3] > 0;
            let ob = b.get(x, y)[3] > 0;
            if oa && ob {
                inter += 1;
            }
            if oa || ob {
                union += 1;
            }
        }
    }
    if union == 0 {
        0.0
    } else {
        1.0 - (inter as f32 / union as f32)
    }
}

/// Hamming distance between two 64-bit `dHash` signatures.
#[inline]
pub fn dhash_distance(a: u64, b: u64) -> u32 {
    (a ^ b).count_ones()
}

/// Summary diversity metrics over a sample of rendered sprites.
#[derive(Clone, Copy, Debug)]
pub struct GalleryDiversityStats {
    pub count: usize,
    pub mean_iou_distance: f32,
    pub mean_dhash_distance: f32,
    pub near_duplicate_pairs: usize,
    pub total_pairs: usize,
}

pub fn measure_gallery_diversity(images: &[ImageRgba]) -> GalleryDiversityStats {
    let sigs: Vec<SilhouetteSignature> = images.iter().map(compute_silhouette_signature).collect();
    let mut sum_iou = 0.0f32;
    let mut sum_dh = 0.0f32;
    let mut near_dups = 0usize;
    let mut pairs = 0usize;

    for i in 0..images.len() {
        for j in (i + 1)..images.len() {
            let iou_d = silhouette_iou_distance(&images[i], &images[j]);
            let dh_d = dhash_distance(sigs[i].dhash, sigs[j].dhash);
            sum_iou += iou_d;
            sum_dh += dh_d as f32;
            if iou_d < 0.08 && dh_d < 4 {
                near_dups += 1;
            }
            pairs += 1;
        }
    }
    GalleryDiversityStats {
        count: images.len(),
        mean_iou_distance: if pairs > 0 { sum_iou / pairs as f32 } else { 0.0 },
        mean_dhash_distance: if pairs > 0 { sum_dh / pairs as f32 } else { 0.0 },
        near_duplicate_pairs: near_dups,
        total_pairs: pairs,
    }
}
