//! Logo de la fenêtre : barre de titre, barre des tâches et Alt+Tab.
//!
//! Au démarrage, eframe pose ces icônes à partir de `ViewportBuilder::with_icon`.
//! Pour en changer ensuite, egui ne remplace que la petite icône, celle de la
//! barre de titre : sous Windows, la barre des tâches et Alt+Tab garderaient
//! l'ancien logo. [`WindowIcon`] remplace donc les deux, comme eframe au
//! démarrage.

pub use platform::WindowIcon;
#[cfg(windows)]
pub use platform::small_icon_size;

#[cfg(windows)]
mod platform {
    use std::io::Cursor;

    use eframe::egui;
    use image::ImageFormat;
    use raw_window_handle::{HasWindowHandle as _, RawWindowHandle};
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateIconFromResourceEx, DestroyIcon, GetSystemMetrics, HICON, ICON_BIG, ICON_SMALL,
        LR_DEFAULTCOLOR, SM_CXICON, SM_CXSMICON, SYSTEM_METRICS_INDEX, SendMessageW, WM_SETICON,
    };

    use crate::logo::Logo;

    /// Icônes posées sur la fenêtre par [`WindowIcon::set`].
    #[derive(Default)]
    pub struct WindowIcon {
        /// Grande et petite icône en place, détruites quand d'autres les remplacent.
        current: Option<[HICON; 2]>,
    }

    impl WindowIcon {
        /// Pose `logo` sur la fenêtre de `frame`.
        pub fn set(
            &mut self,
            frame: &eframe::Frame,
            _ctx: &egui::Context,
            logo: &Logo,
        ) -> Result<(), String> {
            let window = window(frame).ok_or("fenêtre introuvable")?;
            let big = create_icon(logo, system_size(SM_CXICON))?;
            let small =
                create_icon(logo, system_size(SM_CXSMICON)).inspect_err(|_| destroy(big))?;

            // La grande d'abord : posée après, elle remplacerait la petite par une
            // réduction de piètre qualité (constat d'eframe).
            // SAFETY: `window` est la fenêtre ouverte de l'application et les deux
            // icônes sont valides. La fenêtre s'en sert sans en devenir propriétaire.
            unsafe {
                SendMessageW(window, WM_SETICON, ICON_BIG as usize, big as isize);
                SendMessageW(window, WM_SETICON, ICON_SMALL as usize, small as isize);
            }
            if let Some(previous) = self.current.replace([big, small]) {
                previous.into_iter().for_each(destroy);
            }
            Ok(())
        }
    }

    /// Taille des petites icônes (barre de titre, zone de notification), en pixels.
    pub fn small_icon_size() -> u32 {
        system_size(SM_CXSMICON)
    }

    /// Taille d'icône réglée dans Windows, qui suit la mise à l'échelle de l'écran.
    fn system_size(metric: SYSTEM_METRICS_INDEX) -> u32 {
        // SAFETY: simple lecture d'un réglage du système.
        let size = unsafe { GetSystemMetrics(metric) };
        u32::try_from(size)
            .ok()
            .filter(|&size| size > 0)
            .unwrap_or(32)
    }

    /// Fenêtre Windows de `frame`.
    fn window(frame: &eframe::Frame) -> Option<HWND> {
        match frame.window_handle().ok()?.as_raw() {
            RawWindowHandle::Win32(handle) => Some(handle.hwnd.get() as HWND),
            _ => None,
        }
    }

    /// Icône Windows de `logo`, en `size` × `size` pixels.
    fn create_icon(logo: &Logo, size: u32) -> Result<HICON, String> {
        // Windows sait créer une icône à partir d'un PNG, transparence comprise.
        let mut png = Vec::new();
        logo.image(size)
            .write_to(&mut Cursor::new(&mut png), ImageFormat::Png)
            .map_err(|err| err.to_string())?;
        let side = i32::try_from(size).map_err(|err| err.to_string())?;
        // SAFETY: `png` reste en vie pendant l'appel, qui en copie les pixels.
        let icon = unsafe {
            CreateIconFromResourceEx(
                png.as_ptr(),
                png.len() as u32,
                1,           // une icône, pas un curseur
                0x0003_0000, // version du format, imposée
                side,
                side,
                LR_DEFAULTCOLOR,
            )
        };
        if icon.is_null() {
            Err("création de l'icône impossible".to_owned())
        } else {
            Ok(icon)
        }
    }

    /// Détruit une icône créée par [`create_icon`] que la fenêtre n'utilise plus.
    fn destroy(icon: HICON) {
        // SAFETY: `icon` vient de `create_icon` et n'est plus posée sur la fenêtre.
        unsafe { DestroyIcon(icon) };
    }
}

#[cfg(not(windows))]
mod platform {
    use std::sync::Arc;

    use eframe::egui;

    use crate::logo::Logo;

    /// Hors de Windows, egui sait changer à lui seul l'icône de la fenêtre.
    #[derive(Default)]
    pub struct WindowIcon;

    impl WindowIcon {
        /// Pose `logo` sur la fenêtre.
        pub fn set(
            &mut self,
            _frame: &eframe::Frame,
            ctx: &egui::Context,
            logo: &Logo,
        ) -> Result<(), String> {
            const SIZE: u32 = 64;
            let icon = egui::IconData {
                rgba: logo.rgba(SIZE),
                width: SIZE,
                height: SIZE,
            };
            ctx.send_viewport_cmd(egui::ViewportCommand::Icon(Some(Arc::new(icon))));
            Ok(())
        }
    }
}
