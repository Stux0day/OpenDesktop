//! Logos dessinés par le code : une cible, aucun fichier image à fournir.
//!
//! Partagé avec `build.rs`, qui inscrit la cible par défaut dans l'exe : ce
//! module ne dépend que de la bibliothèque `image`.

use image::{Rgba, RgbaImage};

/// Couleur de la cible par défaut, le logo d'origine : celle du bouton « Démarrer ».
pub const DEFAULT_COLOR: [u8; 3] = [39, 174, 96];

/// Cible de couleur `color` (un anneau et un point central) sur fond
/// transparent, en `size` × `size` pixels : nette à toutes les tailles.
///
/// Les pixels transparents gardent la couleur de la cible, pour qu'une
/// réduction de l'image n'en assombrisse pas les bords.
///
/// Le dessin est identique d'une machine à l'autre (pas de `hypot`, dont le
/// résultat dépend de la bibliothèque C) : l'icône inscrite dans l'exe à la
/// compilation doit être celle que l'application calcule ensuite.
pub fn image(color: [u8; 3], size: u32) -> RgbaImage {
    let radius = size as f32 / 2.0;
    // Part d'un pixel couverte par une forme, selon sa distance au bord de la forme
    // (en fraction du rayon, positive à l'intérieur), avec un bord adouci sur un pixel.
    let coverage = |inside: f32| (inside * radius + 0.5).clamp(0.0, 1.0);

    let [red, green, blue] = color;
    RgbaImage::from_fn(size, size, |x, y| {
        let dx = x as f32 + 0.5 - radius;
        let dy = y as f32 + 0.5 - radius;
        // Distance au centre, en fraction du rayon.
        let distance = (dx * dx + dy * dy).sqrt() / radius;
        let ring = coverage(distance - 0.62).min(coverage(0.95 - distance));
        let dot = coverage(0.32 - distance);
        Rgba([red, green, blue, (ring.max(dot) * 255.0).round() as u8])
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draws_a_target_on_a_transparent_background() {
        let color = [41, 128, 185];
        let image = image(color, 32);
        assert_eq!(image.dimensions(), (32, 32));
        let alpha = |x, y| image.get_pixel(x, y)[3];
        assert_eq!(alpha(0, 0), 0, "coin transparent");
        assert_eq!(alpha(16, 16), 255, "point central plein");
        assert_eq!(alpha(16, 8), 0, "vide entre le point et l'anneau");
        assert_eq!(alpha(16, 2), 255, "anneau plein");
        assert_eq!(image.get_pixel(16, 16).0[..3], color, "couleur demandée");
    }
}
