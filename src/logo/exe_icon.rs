//! Icône du fichier .exe de l'application, celle que montre l'Explorateur.
//!
//! L'Explorateur lit l'icône dans les ressources de l'exe (voir
//! [`super::icon_resources`]). Pour la changer pendant que l'application tourne :
//!
//! 1. une copie de l'exe reçoit les nouvelles ressources ;
//! 2. l'exe est renommé, ce que Windows permet même pendant qu'il tourne (le
//!    modifier, non), et la copie prend sa place ;
//! 3. l'Explorateur est prévenu que l'icône a changé ; une fenêtre déjà
//!    ouverte sur le dossier peut toutefois garder l'ancienne.
//!
//! L'ancien exe, que l'application utilise encore, reste caché à côté du
//! nouveau : le lancement suivant le supprime.
//!
//! La copie garde les attributs de l'original et la marque d'un fichier
//! téléchargé : Windows la traite comme l'original.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};
use std::{fmt, io};

use super::Logo;

/// Échec d'un changement de l'icône de l'exe.
#[derive(Debug)]
pub enum ExeIconError {
    /// Images de l'icône impossibles à produire.
    Encode(String),
    /// Échec d'une étape sur les fichiers.
    Io(&'static str, io::Error),
    /// La copie modifiée ne porte pas l'icône attendue.
    Check,
}

impl fmt::Display for ExeIconError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Encode(err) => write!(f, "images de l'icône impossibles : {err}"),
            Self::Io(_, err) if err.kind() == io::ErrorKind::PermissionDenied => {
                f.write_str("écriture refusée dans le dossier de l'exe")
            }
            Self::Io(step, err) => write!(f, "{step} : {err}"),
            Self::Check => f.write_str("la copie modifiée de l'exe est illisible"),
        }
    }
}

impl std::error::Error for ExeIconError {}

/// Donne `logo` comme icône au fichier `exe`. Renvoie `false` si l'exe
/// l'avait déjà : il n'est alors pas touché.
pub fn apply(exe: &Path, logo: &Logo) -> Result<bool, ExeIconError> {
    platform::apply(exe, logo)
}

/// Supprime les fichiers laissés à côté de `exe` par un changement d'icône
/// précédent : anciens exe et copies inachevées.
pub fn clean_up(exe: &Path) {
    platform::clean_up(exe);
}

/// Demande de changement, traitée par le thread de [`ExeIconUpdater`].
struct Request {
    logo: Logo,
    /// L'utilisateur attend de savoir si le changement échoue.
    report: bool,
}

/// Met l'icône de l'exe à jour en arrière-plan : copier et réécrire l'exe prend
/// un moment, que l'interface n'a pas à attendre.
pub struct ExeIconUpdater {
    /// `None` une fois l'application fermée : le thread s'arrête.
    requests: Option<Sender<Request>>,
    failures: Receiver<String>,
    worker: Option<JoinHandle<()>>,
}

impl ExeIconUpdater {
    /// Lance le thread qui tient l'icône de `exe` à jour. Il supprime d'abord
    /// les restes d'un changement précédent ([`clean_up`]). `on_failure` est
    /// appelé quand un échec est à montrer ([`Self::failure`]).
    pub fn spawn(exe: PathBuf, on_failure: impl Fn() + Send + 'static) -> io::Result<Self> {
        let (requests, pending) = mpsc::channel::<Request>();
        let (failed, failures) = mpsc::channel();
        let worker = thread::Builder::new()
            .name("icône de l'exe".to_owned())
            .spawn(move || {
                clean_up(&exe);
                while let Ok(mut request) = pending.recv() {
                    // Seule la dernière demande compte : les précédentes sont dépassées.
                    for newer in pending.try_iter() {
                        request = Request {
                            report: request.report || newer.report,
                            logo: newer.logo,
                        };
                    }
                    if let Err(err) = apply(&exe, &request.logo) {
                        eprintln!("icône de l'exe non changée : {err}");
                        if request.report && failed.send(err.to_string()).is_ok() {
                            on_failure();
                        }
                    }
                }
            })?;
        Ok(Self {
            requests: Some(requests),
            failures,
            worker: Some(worker),
        })
    }

    /// Demande que l'exe porte `logo`. Avec `report`, un échec sera rendu par
    /// [`Self::failure`] ; sans, il est seulement écrit dans la console.
    pub fn request(&self, logo: Logo, report: bool) {
        if let Some(requests) = &self.requests {
            let _ = requests.send(Request { logo, report });
        }
    }

    /// Message du dernier échec à montrer à l'utilisateur, s'il y en a un.
    pub fn failure(&self) -> Option<String> {
        self.failures.try_iter().last()
    }
}

impl Drop for ExeIconUpdater {
    /// Attend la fin du changement en cours : quitter au milieu de l'échange
    /// des fichiers laisserait l'exe sous un autre nom.
    fn drop(&mut self) {
        self.requests = None;
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

#[cfg(windows)]
mod platform {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt as _;
    use std::path::{Path, PathBuf};
    use std::time::Duration;
    use std::{fs, io, iter, ptr, slice, thread};

    use windows_sys::Win32::Foundation::{FreeLibrary, HMODULE};
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_NORMAL, FILE_ATTRIBUTE_READONLY, GetFileAttributesW,
        INVALID_FILE_ATTRIBUTES, SetFileAttributesW,
    };
    use windows_sys::Win32::System::LibraryLoader::{
        BeginUpdateResourceW, EndUpdateResourceW, FindResourceW, LOAD_LIBRARY_AS_DATAFILE,
        LOAD_LIBRARY_AS_IMAGE_RESOURCE, LoadLibraryExW, LoadResource, LockResource, SizeofResource,
        UpdateResourceW,
    };
    use windows_sys::Win32::UI::Shell::{
        SHCNE_ASSOCCHANGED, SHCNE_UPDATEITEM, SHCNF_FLUSHNOWAIT, SHCNF_IDLIST, SHCNF_PATHW,
        SHChangeNotify,
    };
    use windows_sys::core::PCWSTR;

    use super::ExeIconError;
    use crate::logo::Logo;
    use crate::logo::icon_resources::{GROUP_ID, IconResources, LANGUAGE, RT_GROUP_ICON, RT_ICON};

    /// Suffixe d'une copie de l'exe en préparation.
    const NEW: &str = "new";
    /// Suffixe d'un exe remplacé.
    const OLD: &str = "old";

    pub fn apply(exe: &Path, logo: &Logo) -> Result<bool, ExeIconError> {
        let icon = IconResources::new(|size| logo.image(size)).map_err(ExeIconError::Encode)?;
        if read(exe).as_ref() == Some(&icon) {
            return Ok(false);
        }
        let copy = free_name(exe, NEW)?;
        let replaced = prepare(exe, &copy, &icon).and_then(|()| swap(exe, &copy));
        if replaced.is_err() {
            let _ = fs::remove_file(&copy);
        }
        replaced?;
        notify_shell(exe);
        Ok(true)
    }

    /// Écrit dans `copy` une copie de `exe` qui porte `icon`.
    fn prepare(exe: &Path, copy: &Path, icon: &IconResources) -> Result<(), ExeIconError> {
        fs::copy(exe, copy).map_err(|err| ExeIconError::Io("copie de l'exe", err))?;
        // BeginUpdateResourceW refuse un fichier caché (erreur 19, « média protégé
        // en écriture ») ou en lecture seule : attributs ordinaires le temps
        // d'écrire, ceux de l'original ensuite.
        let attributes = attributes(copy);
        set_attributes(copy, FILE_ATTRIBUTE_NORMAL);
        write(copy, icon).map_err(|err| ExeIconError::Io("écriture de l'icône", err))?;
        if read(copy).as_ref() != Some(icon) {
            return Err(ExeIconError::Check);
        }
        // EndUpdateResourceW réécrit le fichier sans ses flux secondaires : la
        // marque d'un fichier téléchargé est remise, pour que Windows traite le
        // nouvel exe comme l'original.
        copy_stream(exe, copy, "Zone.Identifier")
            .map_err(|err| ExeIconError::Io("marque de fichier téléchargé", err))?;
        set_attributes(copy, attributes);
        Ok(())
    }

    /// Recopie le flux secondaire `stream` de `from` dans `to`, s'il existe.
    fn copy_stream(from: &Path, to: &Path, stream: &str) -> io::Result<()> {
        let with_stream = |path: &Path| {
            let mut name = path.as_os_str().to_owned();
            name.push(format!(":{stream}"));
            PathBuf::from(name)
        };
        match fs::read(with_stream(from)) {
            Ok(content) => fs::write(with_stream(to), content),
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(err) => Err(err),
        }
    }

    /// Met `copy` à la place de `exe`, qui peut être en cours d'exécution.
    fn swap(exe: &Path, copy: &Path) -> Result<(), ExeIconError> {
        let failed = |err| ExeIconError::Io("remplacement de l'exe", err);
        let old = free_name(exe, OLD)?;
        let attributes = attributes(exe);
        retry(|| fs::rename(exe, &old)).map_err(failed)?;
        // Caché, et supprimable même si l'exe était en lecture seule.
        set_attributes(
            &old,
            (attributes & !FILE_ATTRIBUTE_READONLY) | FILE_ATTRIBUTE_HIDDEN,
        );
        if let Err(err) = retry(|| fs::rename(copy, exe)) {
            // L'exe d'origine reprend sa place.
            set_attributes(&old, attributes);
            let _ = retry(|| fs::rename(&old, exe));
            return Err(failed(err));
        }
        // Impossible tant que l'ancien exe tourne : le prochain lancement s'en charge.
        let _ = fs::remove_file(&old);
        Ok(())
    }

    /// Chemin libre à côté de `exe`, terminé par `suffix` :
    /// `OpenDesktop.exe.1.old`, `OpenDesktop.exe.2.old`…
    fn free_name(exe: &Path, suffix: &str) -> Result<PathBuf, ExeIconError> {
        let invalid = || ExeIconError::Io("nom de l'exe", io::ErrorKind::InvalidInput.into());
        let name = exe
            .file_name()
            .and_then(OsStr::to_str)
            .ok_or_else(invalid)?;
        (1..1000)
            .map(|number| exe.with_file_name(format!("{name}.{number}.{suffix}")))
            .find(|path| fs::symlink_metadata(path).is_err())
            .ok_or_else(invalid)
    }

    pub fn clean_up(exe: &Path) {
        let (Some(dir), Some(name)) = (exe.parent(), exe.file_name().and_then(OsStr::to_str))
        else {
            return;
        };
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            if entry
                .file_name()
                .to_str()
                .is_some_and(|candidate| is_leftover(name, candidate))
            {
                // Échoue si cet ancien exe tourne encore : ce sera pour une autre fois.
                let _ = fs::remove_file(entry.path());
            }
        }
    }

    /// `candidate` est-il un fichier laissé par un changement d'icône de l'exe
    /// `exe_name` : `OpenDesktop.exe.1.old`, `OpenDesktop.exe.2.new`… ?
    fn is_leftover(exe_name: &str, candidate: &str) -> bool {
        candidate
            .strip_prefix(exe_name)
            .and_then(|rest| rest.strip_prefix('.'))
            .and_then(|rest| {
                rest.strip_suffix(&format!(".{OLD}"))
                    .or_else(|| rest.strip_suffix(&format!(".{NEW}")))
            })
            .is_some_and(|number| !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit()))
    }

    /// Icône que porte l'exe `path`, s'il en a une.
    fn read(path: &Path) -> Option<IconResources> {
        let path = wide(path);
        // SAFETY: `path` est terminé par un zéro. L'exe est ouvert comme simple
        // fichier de ressources : aucun code n'en est chargé.
        let module = unsafe {
            LoadLibraryExW(
                path.as_ptr(),
                ptr::null_mut(),
                LOAD_LIBRARY_AS_DATAFILE | LOAD_LIBRARY_AS_IMAGE_RESOURCE,
            )
        };
        if module.is_null() {
            return None;
        }
        let icon = resource(module, RT_GROUP_ICON, GROUP_ID).and_then(|group| {
            let images = IconResources::image_ids(&group)?
                .into_iter()
                .map(|id| resource(module, RT_ICON, id))
                .collect::<Option<Vec<_>>>()?;
            Some(IconResources { group, images })
        });
        // SAFETY: `module` vient de LoadLibraryExW et ne sert plus.
        unsafe { FreeLibrary(module) };
        icon
    }

    /// Contenu de la ressource de type `kind` et de numéro `id` de `module`.
    fn resource(module: HMODULE, kind: u16, id: u16) -> Option<Vec<u8>> {
        // SAFETY: `module` est ouvert ; les données d'une ressource trouvée
        // restent en place tant qu'il l'est, et `size` en donne la longueur.
        unsafe {
            let info = FindResourceW(module, int_resource(id), int_resource(kind));
            if info.is_null() {
                return None;
            }
            let size = SizeofResource(module, info) as usize;
            let data = LockResource(LoadResource(module, info));
            if data.is_null() {
                return None;
            }
            Some(slice::from_raw_parts(data.cast::<u8>(), size).to_vec())
        }
    }

    /// Remplace l'icône de l'exe `path`, qui ne doit pas être en cours d'exécution.
    fn write(path: &Path, icon: &IconResources) -> io::Result<()> {
        let path = wide(path);
        // SAFETY: `path` est terminé par un zéro.
        let update = unsafe { BeginUpdateResourceW(path.as_ptr(), 0) };
        if update.is_null() {
            return Err(io::Error::last_os_error());
        }
        let resources = (1u16..)
            .zip(&icon.images)
            .map(|(id, image)| (RT_ICON, id, image))
            .chain(iter::once((RT_GROUP_ICON, GROUP_ID, &icon.group)));
        for (kind, id, data) in resources {
            // SAFETY: `update` est ouvert et `data` reste en vie jusqu'à la fin de
            // la fonction, après EndUpdateResourceW.
            let done = unsafe {
                UpdateResourceW(
                    update,
                    int_resource(kind),
                    int_resource(id),
                    LANGUAGE,
                    data.as_ptr().cast(),
                    data.len() as u32,
                )
            };
            if done == 0 {
                let err = io::Error::last_os_error();
                // SAFETY: `update` est ouvert ; il est refermé sans rien écrire.
                unsafe { EndUpdateResourceW(update, 1) };
                return Err(err);
            }
        }
        // SAFETY: `update` est ouvert ; il est refermé en écrivant le fichier.
        if unsafe { EndUpdateResourceW(update, 0) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    /// Prévient l'Explorateur que l'exe a changé.
    ///
    /// L'Explorateur garde les icônes des exe en cache, même quand le fichier
    /// change. SHCNE_ASSOCCHANGED, la notification prévue pour cela, vide ce
    /// cache : les fenêtres ouvertes ensuite montrent la nouvelle icône. Une
    /// fenêtre déjà ouverte sur le dossier a son propre cache, que ni cette
    /// notification ni aucune autre ne vide à coup sûr (constaté sous
    /// Windows 11) : elle peut garder l'ancienne icône jusqu'à sa fermeture.
    fn notify_shell(exe: &Path) {
        let path = wide(exe);
        // SAFETY: `path` est terminé par un zéro et reste en vie pendant l'appel ;
        // SHCNE_ASSOCCHANGED ne prend pas d'élément.
        unsafe {
            SHChangeNotify(
                SHCNE_UPDATEITEM as i32,
                SHCNF_PATHW | SHCNF_FLUSHNOWAIT,
                path.as_ptr().cast(),
                ptr::null(),
            );
            SHChangeNotify(
                SHCNE_ASSOCCHANGED as i32,
                SHCNF_IDLIST | SHCNF_FLUSHNOWAIT,
                ptr::null(),
                ptr::null(),
            );
        }
    }

    /// Réessaie `action` quelques instants : un antivirus ou l'Explorateur
    /// peuvent garder un fichier ouvert le temps de le lire.
    fn retry<T>(mut action: impl FnMut() -> io::Result<T>) -> io::Result<T> {
        const ACCESS_DENIED: i32 = 5;
        const SHARING_VIOLATION: i32 = 32;
        let mut attempts = 1;
        loop {
            match action() {
                Err(err)
                    if attempts < 10
                        && matches!(
                            err.raw_os_error(),
                            Some(ACCESS_DENIED | SHARING_VIOLATION)
                        ) =>
                {
                    attempts += 1;
                    thread::sleep(Duration::from_millis(50));
                }
                result => return result,
            }
        }
    }

    /// Attributs du fichier `path` (caché, lecture seule…).
    fn attributes(path: &Path) -> u32 {
        // SAFETY: le chemin est terminé par un zéro.
        unsafe { GetFileAttributesW(wide(path).as_ptr()) }
    }

    fn set_attributes(path: &Path, attributes: u32) {
        if attributes != INVALID_FILE_ATTRIBUTES {
            // SAFETY: le chemin est terminé par un zéro.
            unsafe { SetFileAttributesW(wide(path).as_ptr(), attributes) };
        }
    }

    /// Numéro de ressource au format attendu par Windows (MAKEINTRESOURCE).
    fn int_resource(id: u16) -> PCWSTR {
        usize::from(id) as PCWSTR
    }

    /// Chemin au format de Windows, terminé par un zéro.
    fn wide(path: &Path) -> Vec<u16> {
        path.as_os_str()
            .encode_wide()
            .chain(iter::once(0))
            .collect()
    }

    #[cfg(test)]
    mod tests {
        use std::env;
        use std::process::{Command, Stdio};

        use super::*;
        use crate::logo::LogoChoice;
        use crate::test_support::TempDir;

        /// Variable d'environnement qui fait durer [`keeps_running`].
        const HOLD: &str = "OPENDESKTOP_TEST_HOLD";

        fn logo(choice: LogoChoice) -> Logo {
            Logo::new(choice, None)
        }

        fn expected(choice: LogoChoice) -> IconResources {
            let logo = logo(choice);
            IconResources::new(|size| logo.image(size)).unwrap()
        }

        /// Copie dans `dir` de l'exe de ces tests, un vrai exe à modifier.
        fn copy_of_an_exe(dir: &TempDir) -> PathBuf {
            let exe = dir.path().join("app.exe");
            fs::copy(env::current_exe().unwrap(), &exe).unwrap();
            exe
        }

        fn file_names(dir: &TempDir) -> Vec<String> {
            let mut names: Vec<_> = fs::read_dir(dir.path())
                .unwrap()
                .map(|entry| entry.unwrap().file_name().into_string().unwrap())
                .collect();
            names.sort();
            names
        }

        fn is_hidden(path: &Path) -> bool {
            attributes(path) & FILE_ATTRIBUTE_HIDDEN != 0
        }

        #[test]
        fn gives_the_logo_to_an_exe_then_leaves_it_alone() {
            let dir = TempDir::new();
            let exe = copy_of_an_exe(&dir);
            // Marque d'un fichier téléchargé, à garder.
            let mark = dir.path().join("app.exe:Zone.Identifier");
            fs::write(&mark, "[ZoneTransfer]\r\nZoneId=3\r\n").unwrap();

            assert!(apply(&exe, &logo(LogoChoice::Blue)).unwrap(), "changé");
            assert_eq!(read(&exe), Some(expected(LogoChoice::Blue)));
            let modified = fs::metadata(&exe).unwrap().modified().unwrap();
            assert!(!apply(&exe, &logo(LogoChoice::Blue)).unwrap(), "déjà là");
            assert_eq!(fs::metadata(&exe).unwrap().modified().unwrap(), modified);

            assert!(apply(&exe, &logo(LogoChoice::Red)).unwrap());
            assert_eq!(read(&exe), Some(expected(LogoChoice::Red)));
            assert!(!is_hidden(&exe));
            assert_eq!(
                fs::read_to_string(&mark).unwrap(),
                "[ZoneTransfer]\r\nZoneId=3\r\n"
            );
            // L'ancien exe ne tournait pas : rien ne reste à côté.
            assert_eq!(file_names(&dir), ["app.exe"]);
        }

        #[test]
        fn replaces_a_running_exe_whose_old_file_goes_at_next_launch() {
            let dir = TempDir::new();
            let exe = copy_of_an_exe(&dir);
            // L'exe copié lance le test `keeps_running`, qui le garde en cours d'exécution.
            let test = module_path!().split_once("::").unwrap().1;
            let mut running = Command::new(&exe)
                .args(["--ignored", "--exact", &format!("{test}::keeps_running")])
                .env(HOLD, "1")
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .unwrap();
            assert!(fs::remove_file(&exe).is_err(), "l'exe tourne");

            let result = apply(&exe, &logo(LogoChoice::Purple));
            let _ = running.kill();
            let _ = running.wait();
            assert!(result.unwrap());
            assert_eq!(read(&exe), Some(expected(LogoChoice::Purple)));
            let old = dir.path().join("app.exe.1.old");
            assert_eq!(file_names(&dir), ["app.exe", "app.exe.1.old"]);
            assert!(is_hidden(&old), "ancien exe caché");
            assert!(!is_hidden(&exe));

            clean_up(&exe);
            assert_eq!(file_names(&dir), ["app.exe"]);
        }

        /// Lancé par `replaces_a_running_exe_whose_old_file_goes_at_next_launch`
        /// depuis une copie de l'exe des tests ; rend la main aussitôt sinon.
        #[test]
        #[ignore = "lancé par un autre test"]
        fn keeps_running() {
            if env::var_os(HOLD).is_some() {
                thread::sleep(Duration::from_secs(60));
            }
        }

        #[test]
        fn a_read_only_exe_stays_read_only() {
            let dir = TempDir::new();
            let exe = copy_of_an_exe(&dir);
            let read_only = attributes(&exe) | FILE_ATTRIBUTE_READONLY;
            set_attributes(&exe, read_only);

            let result = apply(&exe, &logo(LogoChoice::Orange));
            let after = attributes(&exe);
            set_attributes(&exe, FILE_ATTRIBUTE_NORMAL); // pour pouvoir le supprimer
            assert!(result.unwrap());
            assert_eq!(after, read_only);
            assert_eq!(read(&exe), Some(expected(LogoChoice::Orange)));
            assert_eq!(file_names(&dir), ["app.exe"]);
        }

        #[test]
        fn clean_up_only_removes_files_left_by_a_change() {
            let dir = TempDir::new();
            let names = [
                "app.exe",
                "app.exe.1.old",
                "app.exe.12.new",
                "app.exe.old",
                "app.exe.x.old",
                "app.exe.1.old.txt",
                "autre.exe.1.old",
            ];
            for name in names {
                fs::write(dir.path().join(name), "").unwrap();
            }
            clean_up(&dir.path().join("app.exe"));
            assert_eq!(
                file_names(&dir),
                [
                    "app.exe",
                    "app.exe.1.old.txt",
                    "app.exe.old",
                    "app.exe.x.old",
                    "autre.exe.1.old"
                ]
            );
        }

        #[test]
        fn a_missing_exe_is_reported() {
            let dir = TempDir::new();
            let err = apply(&dir.path().join("absent.exe"), &logo(LogoChoice::Blue)).unwrap_err();
            assert!(
                matches!(err, ExeIconError::Io("copie de l'exe", _)),
                "{err:?}"
            );
            assert_eq!(file_names(&dir), Vec::<String>::new());
        }
    }
}

#[cfg(not(windows))]
mod platform {
    use std::path::Path;

    use super::ExeIconError;
    use crate::logo::Logo;

    /// Hors de Windows, le fichier de l'application n'a pas d'icône à changer.
    pub fn apply(_exe: &Path, _logo: &Logo) -> Result<bool, ExeIconError> {
        Ok(false)
    }

    pub fn clean_up(_exe: &Path) {}
}
