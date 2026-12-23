//! Import d'une image comme logo.
//!
//! L'image est lue (PNG, JPEG, ICO, BMP, GIF ou WebP, reconnus à leur
//! contenu), réduite à [`STORED_SIZE`] pixels de côté au plus sans être
//! déformée, centrée sur un carré transparent, puis enregistrée en PNG dans le
//! dossier de données : le logo reste disponible même si le fichier d'origine
//! disparaît.

use std::collections::VecDeque;
use std::fmt;
use std::fs;
use std::io::{self, Cursor};
use std::path::Path;

use image::imageops::{self, FilterType};
use image::{DynamicImage, ImageError, ImageFormat, ImageReader, Limits, Rgba, RgbaImage};

/// Extensions proposées par la fenêtre d'ouverture de fichier.
pub const EXTENSIONS: [&str; 7] = ["png", "jpg", "jpeg", "ico", "bmp", "gif", "webp"];

/// Côté maximal de l'image enregistrée, en pixels : celui des plus grandes
/// icônes de Windows.
const STORED_SIZE: u32 = 256;

/// Côté maximal de l'image d'origine, pour ne pas saturer la mémoire.
const MAX_SOURCE_SIDE: u32 = 8192;

/// Fichier de l'image importée, dans le dossier de données.
const FILE_NAME: &str = "logo-importe.png";

/// Raison pour laquelle une image n'a pas pu être importée.
#[derive(Debug)]
pub enum ImportError {
    /// Le fichier n'a pas pu être ouvert.
    Read(io::Error),
    /// Le fichier n'est pas une image d'un format pris en charge.
    Unsupported,
    /// L'image est endommagée ou tronquée.
    Damaged,
    /// L'image dépasse [`MAX_SOURCE_SIDE`] pixels de côté.
    TooLarge,
    /// L'image n'a pas pu être enregistrée dans le dossier de données.
    Save(io::Error),
}

impl fmt::Display for ImportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read(err) => write!(f, "fichier illisible ({err})"),
            Self::Unsupported => {
                f.write_str("ce n'est pas une image PNG, JPEG, ICO, BMP, GIF ou WebP")
            }
            Self::Damaged => f.write_str("image endommagée"),
            Self::TooLarge => write!(
                f,
                "image trop grande ({MAX_SOURCE_SIDE} pixels de côté au plus)"
            ),
            Self::Save(err) => write!(f, "enregistrement impossible ({err})"),
        }
    }
}

impl std::error::Error for ImportError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Read(err) | Self::Save(err) => Some(err),
            Self::Unsupported | Self::Damaged | Self::TooLarge => None,
        }
    }
}

impl From<ImageError> for ImportError {
    fn from(err: ImageError) -> Self {
        match err {
            ImageError::Unsupported(_) => Self::Unsupported,
            ImageError::Limits(_) => Self::TooLarge,
            // Une lecture qui échoue en plein décodage vient d'un fichier tronqué.
            ImageError::Decoding(_)
            | ImageError::IoError(_)
            | ImageError::Parameter(_)
            | ImageError::Encoding(_) => Self::Damaged,
        }
    }
}

/// Importe l'image `source` comme logo : la met au format du logo, puis
/// l'enregistre dans `data_dir` à la place de l'image importée précédente.
pub fn import(source: &Path, data_dir: &Path) -> Result<RgbaImage, ImportError> {
    let image = prepare(read(source)?);
    save(&image, data_dir).map_err(ImportError::Save)?;
    Ok(image)
}

/// Image importée lors d'un lancement précédent, si elle existe et se lit encore.
pub fn load_imported(data_dir: &Path) -> Option<RgbaImage> {
    image::open(data_dir.join(FILE_NAME))
        .ok()
        .map(DynamicImage::into_rgba8)
}

/// Lit l'image `source`, dont le format est reconnu à son contenu.
fn read(source: &Path) -> Result<RgbaImage, ImportError> {
    let mut reader = ImageReader::open(source)
        .and_then(ImageReader::with_guessed_format)
        .map_err(ImportError::Read)?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_SOURCE_SIDE);
    limits.max_image_height = Some(MAX_SOURCE_SIDE);
    reader.limits(limits);
    Ok(reader.decode()?.into_rgba8())
}

/// Met l'image au format du logo : [`STORED_SIZE`] pixels de côté au plus,
/// sans déformation, centrée sur un carré transparent.
fn prepare(image: RgbaImage) -> RgbaImage {
    let (width, height) = image.dimensions();
    let longest = width.max(height);
    let image = if longest > STORED_SIZE {
        // Côté réduit dans la même proportion que le plus grand, arrondi.
        let scaled = |side: u32| {
            let side = (u64::from(side) * u64::from(STORED_SIZE) + u64::from(longest) / 2)
                / u64::from(longest);
            (side as u32).max(1)
        };
        resize_premultiplied(image, scaled(width), scaled(height))
    } else {
        image
    };

    let side = image.width().max(image.height());
    let mut square = RgbaImage::new(side, side);
    let x = (side - image.width()) / 2;
    let y = (side - image.height()) / 2;
    imageops::replace(&mut square, &image, i64::from(x), i64::from(y));
    bleed(&mut square);
    square
}

/// Redimensionne sans assombrir les bords des zones transparentes : le calcul
/// se fait sur des couleurs prémultipliées par l'opacité, pour que la couleur
/// des pixels transparents (souvent du noir) ne déteigne pas sur leurs voisins.
fn resize_premultiplied(mut image: RgbaImage, width: u32, height: u32) -> RgbaImage {
    for pixel in image.pixels_mut() {
        let alpha = u32::from(pixel[3]);
        for channel in &mut pixel.0[..3] {
            *channel = ((u32::from(*channel) * alpha + 127) / 255) as u8;
        }
    }
    let mut resized = imageops::resize(&image, width, height, FilterType::Lanczos3);
    for pixel in resized.pixels_mut() {
        let alpha = u32::from(pixel[3]);
        for channel in &mut pixel.0[..3] {
            // Un pixel entièrement transparent n'a pas de couleur à retrouver.
            if let Some(value) = (u32::from(*channel) * 255 + alpha / 2).checked_div(alpha) {
                *channel = value.min(255) as u8;
            }
        }
    }
    resized
}

/// Donne à chaque pixel entièrement transparent la couleur du pixel visible le
/// plus proche, sans le rendre visible. Les outils qui réduisent l'image sans
/// prémultiplier l'opacité (eframe au démarrage, Windows) n'en assombrissent
/// ainsi pas les bords.
fn bleed(image: &mut RgbaImage) {
    let (width, height) = image.dimensions();
    let index = |x: u32, y: u32| (y * width + x) as usize;

    // Parcours en largeur depuis les pixels visibles : chaque pixel transparent
    // prend la couleur du premier voisin coloré qui l'atteint.
    let mut colored = vec![false; (width * height) as usize];
    let mut queue = VecDeque::new();
    for (x, y, pixel) in image.enumerate_pixels() {
        if pixel[3] > 0 {
            colored[index(x, y)] = true;
            queue.push_back((x, y));
        }
    }
    while let Some((x, y)) = queue.pop_front() {
        let [red, green, blue, _] = image.get_pixel(x, y).0;
        // Au bord, `wrapping_sub` donne un voisin hors de l'image, ignoré.
        let neighbours = [
            (x.wrapping_sub(1), y),
            (x + 1, y),
            (x, y.wrapping_sub(1)),
            (x, y + 1),
        ];
        for (nx, ny) in neighbours {
            if nx < width && ny < height && !colored[index(nx, ny)] {
                colored[index(nx, ny)] = true;
                *image.get_pixel_mut(nx, ny) = Rgba([red, green, blue, 0]);
                queue.push_back((nx, ny));
            }
        }
    }
}

/// Enregistre l'image en PNG dans `data_dir`, créé au besoin.
fn save(image: &RgbaImage, data_dir: &Path) -> io::Result<()> {
    let mut png = Vec::new();
    image
        .write_to(&mut Cursor::new(&mut png), ImageFormat::Png)
        .map_err(io::Error::other)?;
    fs::create_dir_all(data_dir)?;
    fs::write(data_dir.join(FILE_NAME), png)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::test_support::TempDir;

    const RED: Rgba<u8> = Rgba([220, 20, 20, 255]);
    const TRANSPARENT: Rgba<u8> = Rgba([0, 0, 0, 0]);

    /// Enregistre `image` dans `dir` sous le nom `name`, au format `format`.
    fn write_source(dir: &Path, name: &str, image: &RgbaImage, format: ImageFormat) -> PathBuf {
        let path = dir.join(name);
        let image = DynamicImage::ImageRgba8(image.clone());
        // JPEG n'a pas de transparence.
        let image = if format == ImageFormat::Jpeg {
            DynamicImage::ImageRgb8(image.into_rgb8())
        } else {
            image
        };
        image.save_with_format(&path, format).unwrap();
        path
    }

    #[test]
    fn imports_every_supported_format() {
        let dir = TempDir::new();
        let source = RgbaImage::from_pixel(40, 20, RED);
        let formats = [
            ImageFormat::Png,
            ImageFormat::Jpeg,
            ImageFormat::Ico,
            ImageFormat::Bmp,
            ImageFormat::Gif,
            ImageFormat::WebP,
        ];
        for format in formats {
            // Fichier sans extension : le format se reconnaît au contenu.
            let path = write_source(dir.path(), &format!("{format:?}"), &source, format);
            let image =
                import(&path, dir.path()).unwrap_or_else(|err| panic!("{format:?} : {err}"));
            assert_eq!(image.dimensions(), (40, 40), "{format:?} : mise au carré");
            assert_eq!(
                image.get_pixel(20, 4)[3],
                0,
                "{format:?} : bande transparente"
            );
            let center = image.get_pixel(20, 20);
            assert!(
                center[0] > 200 && center[1] < 60 && center[3] == 255,
                "{format:?} : {center:?}"
            );
        }
    }

    #[test]
    fn large_images_are_reduced_without_distortion() {
        let dir = TempDir::new();
        let source = RgbaImage::from_pixel(600, 300, RED);
        let path = write_source(dir.path(), "large.png", &source, ImageFormat::Png);
        let image = import(&path, dir.path()).unwrap();
        assert_eq!(image.dimensions(), (STORED_SIZE, STORED_SIZE));
        // 600 × 300 devient 256 × 128, centré entre deux bandes transparentes de 64 pixels.
        assert_eq!(image.get_pixel(128, 60)[3], 0);
        assert_eq!(image.get_pixel(128, 70)[3], 255);
        assert_eq!(image.get_pixel(128, 190)[3], 255);
        assert_eq!(image.get_pixel(128, 196)[3], 0);
    }

    #[test]
    fn small_images_are_not_enlarged() {
        let image = prepare(RgbaImage::from_pixel(20, 10, RED));
        assert_eq!(image.dimensions(), (20, 20));
    }

    #[test]
    fn transparent_edges_keep_the_color_of_the_logo() {
        // Moitié gauche rouge, moitié droite transparente et noire, comme souvent.
        let source = RgbaImage::from_fn(512, 512, |x, _| if x < 256 { RED } else { TRANSPARENT });
        let image = prepare(source);
        assert_eq!(image.dimensions(), (256, 256));
        for x in 112..144 {
            let pixel = image.get_pixel(x, 128);
            // Les pixels presque transparents n'ont pas de couleur précise : invisibles.
            if pixel[3] == 0 || pixel[3] >= 32 {
                assert!(pixel[0] > 200 && pixel[1] < 40, "colonne {x} : {pixel:?}");
            }
        }
        let far = image.get_pixel(250, 128);
        assert_eq!(far[3], 0, "toujours invisible");
        assert!(far[0] > 200, "couleur du logo : {far:?}");
    }

    #[test]
    fn bleeding_colors_transparent_pixels_without_showing_them() {
        let mut image = RgbaImage::from_fn(5, 1, |x, _| if x == 0 { RED } else { TRANSPARENT });
        bleed(&mut image);
        for x in 1..5 {
            assert_eq!(*image.get_pixel(x, 0), Rgba([220, 20, 20, 0]));
        }

        let mut empty = RgbaImage::new(3, 3);
        bleed(&mut empty);
        assert_eq!(
            empty,
            RgbaImage::new(3, 3),
            "rien de visible, rien à étendre"
        );
    }

    #[test]
    fn rejects_what_cannot_be_used() {
        let dir = TempDir::new();

        let text = dir.path().join("notes.txt");
        fs::write(&text, "pas une image").unwrap();
        assert!(matches!(
            import(&text, dir.path()),
            Err(ImportError::Unsupported)
        ));

        let source = RgbaImage::from_pixel(64, 64, RED);
        let truncated = write_source(dir.path(), "tronquee.png", &source, ImageFormat::Png);
        let bytes = fs::read(&truncated).unwrap();
        fs::write(&truncated, &bytes[..bytes.len() / 2]).unwrap();
        assert!(matches!(
            import(&truncated, dir.path()),
            Err(ImportError::Damaged)
        ));

        let huge = RgbaImage::new(MAX_SOURCE_SIDE + 1, 1);
        let huge = write_source(dir.path(), "immense.png", &huge, ImageFormat::Png);
        assert!(matches!(
            import(&huge, dir.path()),
            Err(ImportError::TooLarge)
        ));

        let missing = dir.path().join("absente.png");
        assert!(matches!(
            import(&missing, dir.path()),
            Err(ImportError::Read(_))
        ));

        assert!(
            load_imported(dir.path()).is_none(),
            "rien n'a été enregistré"
        );
    }

    #[test]
    fn imported_image_is_found_at_next_launch() {
        let dir = TempDir::new();
        let source = RgbaImage::from_pixel(30, 30, RED);
        let path = write_source(dir.path(), "logo.png", &source, ImageFormat::Png);
        let imported = import(&path, dir.path()).unwrap();
        // Le fichier d'origine peut disparaître : le logo en garde une copie.
        fs::remove_file(&path).unwrap();
        assert_eq!(load_imported(dir.path()), Some(imported));
    }
}
