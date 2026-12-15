//! Icône de l'application, dessinée par le code : aucun fichier image à fournir.

/// Vert de l'application, celui du bouton « Démarrer ».
const GREEN: [u8; 3] = [39, 174, 96];

/// Pixels RGBA (`size` × `size`) d'une cible verte : un anneau et un point central.
pub fn rgba(size: u32) -> Vec<u8> {
    let radius = size as f32 / 2.0;
    // Part d'un pixel couverte par une forme, selon sa distance au bord de la forme
    // (en fraction du rayon, positive à l'intérieur), avec un bord adouci sur un pixel.
    let coverage = |inside: f32| (inside * radius + 0.5).clamp(0.0, 1.0);

    let mut pixels = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let dx = x as f32 + 0.5 - radius;
            let dy = y as f32 + 0.5 - radius;
            // Distance au centre, en fraction du rayon.
            let distance = dx.hypot(dy) / radius;
            let ring = coverage(distance - 0.62).min(coverage(0.95 - distance));
            let dot = coverage(0.32 - distance);
            pixels.extend_from_slice(&GREEN);
            pixels.push((ring.max(dot) * 255.0).round() as u8);
        }
    }
    pixels
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alpha(pixels: &[u8], size: u32, x: u32, y: u32) -> u8 {
        pixels[((y * size + x) * 4 + 3) as usize]
    }

    #[test]
    fn draws_a_target_on_a_transparent_background() {
        let size = 32;
        let pixels = rgba(size);
        assert_eq!(pixels.len(), (size * size * 4) as usize);
        assert_eq!(alpha(&pixels, size, 0, 0), 0, "coin transparent");
        assert_eq!(alpha(&pixels, size, 16, 16), 255, "point central plein");
        assert_eq!(
            alpha(&pixels, size, 16, 8),
            0,
            "vide entre le point et l'anneau"
        );
        assert_eq!(alpha(&pixels, size, 16, 2), 255, "anneau plein");
    }
}
