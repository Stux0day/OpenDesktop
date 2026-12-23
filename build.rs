//! Inscrit le logo d'origine, la cible verte, dans l'exe : l'Explorateur le
//! montre dès le téléchargement. L'application le remplace ensuite par le logo
//! choisi (`src/logo/exe_icon.rs`), avec le même code de dessin.

use std::path::PathBuf;
use std::{env, fs};

#[allow(dead_code)]
#[path = "src/logo/icon_resources.rs"]
mod icon_resources;
#[allow(dead_code)]
#[path = "src/logo/target.rs"]
mod target;

use icon_resources::{GROUP_ID, IconResources, LANGUAGE, RT_GROUP_ICON, RT_ICON};

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed=src/logo/icon_resources.rs");
    println!("cargo::rerun-if-changed=src/logo/target.rs");

    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if target_os != "windows" {
        return;
    }
    if target_env != "msvc" {
        println!(
            "cargo::warning=icône de l'exe ignorée : seul l'éditeur de liens de MSVC est géré"
        );
        return;
    }

    let icon = IconResources::new(|size| target::image(target::DEFAULT_COLOR, size))
        .expect("images de l'icône");
    let res = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR")).join("logo.res");
    fs::write(&res, res_file(&icon)).expect("écriture de logo.res");
    // L'éditeur de liens de MSVC prend un fichier .res comme une entrée ordinaire.
    println!("cargo::rustc-link-arg-bins={}", res.display());
}

/// Ressources compilées au format .res, celui que produit `rc.exe`.
fn res_file(icon: &IconResources) -> Vec<u8> {
    let mut res = Vec::new();
    // Tout fichier .res commence par une ressource vide.
    push_resource(&mut res, 0, 0, 0, &[]);
    for (id, image) in (1u16..).zip(&icon.images) {
        push_resource(&mut res, RT_ICON, id, 0x1010, image); // MOVEABLE | DISCARDABLE
    }
    push_resource(&mut res, RT_GROUP_ICON, GROUP_ID, 0x1030, &icon.group); // + PURE
    res
}

/// Ajoute une ressource de type `kind` et de numéro `id` : un en-tête
/// RESOURCEHEADER de 32 octets (type et nom donnés par numéro), puis les
/// données, complétées jusqu'à un multiple de 4 octets.
fn push_resource(res: &mut Vec<u8>, kind: u16, id: u16, memory_flags: u16, data: &[u8]) {
    let size = u32::try_from(data.len()).expect("ressource trop grande");
    res.extend(size.to_le_bytes());
    res.extend(32u32.to_le_bytes()); // taille de l'en-tête
    res.extend([0xFF, 0xFF]);
    res.extend(kind.to_le_bytes());
    res.extend([0xFF, 0xFF]);
    res.extend(id.to_le_bytes());
    res.extend(0u32.to_le_bytes()); // version des données
    res.extend(memory_flags.to_le_bytes());
    res.extend(LANGUAGE.to_le_bytes());
    res.extend(0u32.to_le_bytes()); // version
    res.extend(0u32.to_le_bytes()); // caractéristiques
    res.extend(data);
    res.resize(res.len().next_multiple_of(4), 0);
}
