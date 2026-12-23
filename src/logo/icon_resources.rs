//! Icône rangée dans un fichier .exe, celle que montre l'Explorateur : une
//! ressource RT_GROUP_ICON, le répertoire des images, et une ressource RT_ICON
//! par taille.
//!
//! Partagé avec `build.rs`, qui inscrit le logo par défaut dans l'exe : ce
//! module ne dépend que de la bibliothèque `image`.

use std::io::Cursor;

use image::{ImageFormat, RgbaImage};

/// Tailles des images de l'icône, en pixels : celles dont l'Explorateur se sert
/// selon l'affichage choisi et la mise à l'échelle de l'écran.
pub const SIZES: [u32; 8] = [16, 20, 24, 32, 40, 48, 64, 256];

/// Type des ressources d'une image de l'icône.
pub const RT_ICON: u16 = 3;
/// Type de la ressource du répertoire des images.
pub const RT_GROUP_ICON: u16 = 14;
/// Numéro du répertoire. Les images portent les numéros 1, 2… dans l'ordre de
/// [`SIZES`].
pub const GROUP_ID: u16 = 1;
/// Langue des ressources : neutre.
pub const LANGUAGE: u16 = 0;

/// Contenu des ressources de l'icône.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IconResources {
    /// Répertoire des images (ressource RT_GROUP_ICON n° [`GROUP_ID`]).
    pub group: Vec<u8>,
    /// Images (ressources RT_ICON n° 1, 2…), dans l'ordre de [`SIZES`].
    pub images: Vec<Vec<u8>>,
}

impl IconResources {
    /// Icône dont `draw(size)` donne l'image en `size` × `size` pixels.
    pub fn new(draw: impl Fn(u32) -> RgbaImage) -> Result<Self, String> {
        let images = SIZES
            .iter()
            .map(|&size| encode(&draw(size)))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self {
            group: group(&images),
            images,
        })
    }

    /// Numéros des images, tels que les donne le répertoire `group`.
    pub fn image_ids(group: &[u8]) -> Option<Vec<u16>> {
        let count = usize::from(u16::from_le_bytes([*group.get(4)?, *group.get(5)?]));
        (0..count)
            .map(|index| {
                let id = group.get(6 + ENTRY_SIZE * index + 12..6 + ENTRY_SIZE * (index + 1))?;
                Some(u16::from_le_bytes([id[0], id[1]]))
            })
            .collect()
    }
}

/// Taille d'une entrée du répertoire, en octets.
const ENTRY_SIZE: usize = 14;

/// Image telle que la range une ressource RT_ICON : un PNG pour la plus grande
/// taille, comme le fait Windows lui-même ; un bitmap pour les autres, que
/// toutes les parties de Windows savent lire.
fn encode(image: &RgbaImage) -> Result<Vec<u8>, String> {
    if image.width() >= 256 {
        let mut png = Vec::new();
        image
            .write_to(&mut Cursor::new(&mut png), ImageFormat::Png)
            .map_err(|err| err.to_string())?;
        Ok(png)
    } else {
        Ok(bitmap(image))
    }
}

/// Bitmap d'une icône : un en-tête BITMAPINFOHEADER, les pixels en BGRA
/// (transparence non prémultipliée), puis le masque de transparence d'un bit
/// par pixel. Les lignes vont du bas vers le haut ; l'en-tête compte les deux
/// parties dans la hauteur.
fn bitmap(image: &RgbaImage) -> Vec<u8> {
    let (width, height) = image.dimensions();
    let mask_stride = width.div_ceil(32) * 4; // lignes du masque alignées sur 4 octets
    let pixels_size = width * height * 4;
    let mask_size = mask_stride * height;

    let mut data = Vec::with_capacity((40 + pixels_size + mask_size) as usize);
    data.extend(40u32.to_le_bytes()); // taille de l'en-tête
    data.extend(width.to_le_bytes());
    data.extend((2 * height).to_le_bytes());
    data.extend(1u16.to_le_bytes()); // plans
    data.extend(32u16.to_le_bytes()); // bits par pixel
    data.extend(0u32.to_le_bytes()); // sans compression
    data.extend((pixels_size + mask_size).to_le_bytes());
    data.extend([0; 16]); // résolution et palette : inutilisées

    for row in image.rows().rev() {
        for pixel in row {
            let [red, green, blue, alpha] = pixel.0;
            data.extend([blue, green, red, alpha]);
        }
    }
    // Masque : 1 pour un pixel transparent. Windows s'en passe quand l'image a
    // une transparence, mais des programmes plus anciens le lisent.
    for row in image.rows().rev() {
        let mut mask = vec![0u8; mask_stride as usize];
        for (x, pixel) in row.enumerate() {
            if pixel[3] == 0 {
                mask[x / 8] |= 0x80 >> (x % 8);
            }
        }
        data.extend(mask);
    }
    data
}

/// Répertoire des images : un en-tête GRPICONDIR, puis une entrée par image,
/// qui renvoie à la ressource RT_ICON de même rang.
fn group(images: &[Vec<u8>]) -> Vec<u8> {
    let mut group = Vec::with_capacity(6 + ENTRY_SIZE * images.len());
    group.extend(0u16.to_le_bytes()); // réservé
    group.extend(1u16.to_le_bytes()); // icône, pas curseur
    group.extend((images.len() as u16).to_le_bytes());
    for (index, (size, image)) in SIZES.iter().zip(images).enumerate() {
        // 0 signifie 256 pixels.
        let side = u8::try_from(*size).unwrap_or(0);
        group.extend([side, side, 0, 0]); // largeur, hauteur, palette, réservé
        group.extend(1u16.to_le_bytes()); // plans
        group.extend(32u16.to_le_bytes()); // bits par pixel
        group.extend((image.len() as u32).to_le_bytes());
        group.extend((index as u16 + 1).to_le_bytes()); // numéro de la ressource RT_ICON
    }
    group
}

#[cfg(test)]
mod tests {
    use image::Rgba;

    use super::*;

    fn u16_at(data: &[u8], offset: usize) -> u16 {
        u16::from_le_bytes([data[offset], data[offset + 1]])
    }

    fn u32_at(data: &[u8], offset: usize) -> u32 {
        u32::from_le_bytes(data[offset..offset + 4].try_into().unwrap())
    }

    #[test]
    fn one_image_per_size_listed_in_the_group() {
        let icon =
            IconResources::new(|size| RgbaImage::from_pixel(size, size, Rgba([10, 20, 30, 255])))
                .unwrap();
        assert_eq!(icon.images.len(), SIZES.len());
        assert_eq!(&icon.group[..6], &[0, 0, 1, 0, SIZES.len() as u8, 0]);
        assert_eq!(
            IconResources::image_ids(&icon.group).unwrap(),
            (1..=SIZES.len() as u16).collect::<Vec<_>>()
        );

        for (index, (size, image)) in SIZES.iter().zip(&icon.images).enumerate() {
            let entry = &icon.group[6 + ENTRY_SIZE * index..6 + ENTRY_SIZE * (index + 1)];
            let side = if *size == 256 { 0 } else { *size as u8 };
            assert_eq!(&entry[..4], &[side, side, 0, 0], "{size} px");
            assert_eq!(u16_at(entry, 6), 32, "{size} px : bits par pixel");
            assert_eq!(u32_at(entry, 8) as usize, image.len(), "{size} px : taille");
            if *size == 256 {
                assert!(image.starts_with(b"\x89PNG"), "256 px : PNG");
            } else {
                assert_eq!(u32_at(image, 0), 40, "{size} px : en-tête");
                assert_eq!(u32_at(image, 4), *size);
                assert_eq!(u32_at(image, 8), 2 * size, "{size} px : image et masque");
                assert_eq!(u16_at(image, 14), 32);
                let mask = size.div_ceil(32) * 4 * size;
                assert_eq!(image.len() as u32, 40 + size * size * 4 + mask);
            }
        }
    }

    #[test]
    fn bitmap_rows_go_upwards_with_a_transparency_mask() {
        // 16 × 16, transparente sauf le pixel en haut à gauche.
        let mut image = RgbaImage::from_pixel(16, 16, Rgba([1, 2, 3, 0]));
        image.put_pixel(0, 0, Rgba([200, 100, 50, 255]));
        let data = bitmap(&image);

        let pixels = 40;
        let top_row = pixels + 15 * 16 * 4; // dernière ligne enregistrée
        assert_eq!(
            &data[top_row..top_row + 8],
            &[50, 100, 200, 255, 3, 2, 1, 0]
        );
        assert_eq!(&data[pixels..pixels + 4], &[3, 2, 1, 0], "bas à gauche");

        let mask = pixels + 16 * 16 * 4;
        let mask_top_row = mask + 15 * 4;
        assert_eq!(&data[mask_top_row..mask_top_row + 4], &[0x7F, 0xFF, 0, 0]);
        assert_eq!(
            &data[mask..mask + 4],
            &[0xFF, 0xFF, 0, 0],
            "bas : transparent"
        );
    }

    #[test]
    fn the_same_logo_always_gives_the_same_bytes() {
        let draw = |size| super::super::target::image([41, 128, 185], size);
        assert_eq!(
            IconResources::new(draw).unwrap(),
            IconResources::new(draw).unwrap()
        );
    }

    #[test]
    fn truncated_groups_are_rejected() {
        assert_eq!(IconResources::image_ids(&[0, 0, 1, 0]), None);
        assert_eq!(IconResources::image_ids(&[0, 0, 1, 0, 1, 0, 16]), None);
    }
}
