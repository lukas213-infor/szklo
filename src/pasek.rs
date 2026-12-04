//! Efekty paska zadań (przezroczystość, rozmycie, akryl).
//!
//! Używa nieudokumentowanej funkcji `SetWindowCompositionAttribute` z user32.dll
//! na oknach paska: `Shell_TrayWnd` (główny monitor) i `Shell_SecondaryTrayWnd` (pozostałe).

use crate::config::{Konfig, TrybPaska};
use crate::ffi::*;
use std::ffi::c_void;
use std::ptr::null_mut;

pub struct Pasek {
    swca: Option<SetWindowCompositionAttributeFn>,
}

impl Pasek {
    pub fn nowy() -> Self {
        // SAFETY: wywołania Win32 z poprawnymi, zakończonymi zerem napisami.
        let swca = unsafe {
            let user32 = LoadLibraryW(wide("user32.dll").as_ptr());
            if user32.is_null() {
                None
            } else {
                let p = GetProcAddress(user32, c"SetWindowCompositionAttribute".as_ptr().cast());
                if p.is_null() {
                    None
                } else {
                    Some(std::mem::transmute::<*const c_void, SetWindowCompositionAttributeFn>(p))
                }
            }
        };
        Pasek { swca }
    }

    pub fn dostepny(&self) -> bool {
        self.swca.is_some()
    }

    /// Nakłada efekt z konfiguracji na wszystkie paski zadań.
    pub fn zastosuj(&self, k: &Konfig) {
        let stan = match k.pasek_tryb {
            TrybPaska::NieZmieniaj => return,
            TrybPaska::Kolor => ACCENT_ENABLE_GRADIENT,
            TrybPaska::Przezroczysty => ACCENT_ENABLE_TRANSPARENTGRADIENT,
            TrybPaska::Rozmycie => ACCENT_ENABLE_BLURBEHIND,
            TrybPaska::Akryl => ACCENT_ENABLE_ACRYLICBLURBEHIND,
        };
        let (r, g, b, mut a) = k.pasek_kolor;
        if stan == ACCENT_ENABLE_ACRYLICBLURBEHIND && a == 0 {
            a = 1; // akryl z zerowym kryciem wygląda na zepsuty
        }
        let kolor = u32::from(r) | u32::from(g) << 8 | u32::from(b) << 16 | u32::from(a) << 24;
        for hwnd in paski_zadan() {
            self.ustaw_akcent(hwnd, stan, kolor);
        }
    }

    /// Przywraca systemowy wygląd paska.
    pub fn przywroc(&self) {
        for hwnd in paski_zadan() {
            self.ustaw_akcent(hwnd, ACCENT_DISABLED, 0);
            // Prosi Explorera, żeby sam odświeżył i nałożył swój efekt.
            // SAFETY: hwnd pochodzi z FindWindow, komunikat nie niesie wskaźników.
            unsafe {
                SendNotifyMessageW(hwnd, WM_DWMCOMPOSITIONCHANGED, 1, 0);
            }
        }
    }

    fn ustaw_akcent(&self, hwnd: HWND, stan: u32, kolor: u32) {
        let Some(swca) = self.swca else { return };
        let mut akcent = AccentPolicy {
            accent_state: stan,
            accent_flags: 2,
            gradient_color: kolor,
            animation_id: 0,
        };
        let mut dane = WindowCompositionAttribData {
            attrib: WCA_ACCENT_POLICY,
            data: (&mut akcent as *mut AccentPolicy).cast(),
            size: std::mem::size_of::<AccentPolicy>(),
        };
        // SAFETY: struktury żyją do końca wywołania, układ zgodny z oczekiwanym przez user32.
        unsafe {
            swca(hwnd, &mut dane);
        }
    }
}

/// Znajduje okna wszystkich pasków zadań (po jednym na monitor).
fn paski_zadan() -> Vec<HWND> {
    let mut wynik = Vec::new();
    let glowny = wide("Shell_TrayWnd");
    let dodatkowy = wide("Shell_SecondaryTrayWnd");
    // SAFETY: zwykłe wyszukiwanie okien po nazwie klasy.
    unsafe {
        let h = FindWindowW(glowny.as_ptr(), std::ptr::null());
        if !h.is_null() {
            wynik.push(h);
        }
        let mut poprzedni: HWND = null_mut();
        loop {
            let h = FindWindowExW(null_mut(), poprzedni, dodatkowy.as_ptr(), std::ptr::null());
            if h.is_null() {
                break;
            }
            wynik.push(h);
            poprzedni = h;
        }
    }
    wynik
}
