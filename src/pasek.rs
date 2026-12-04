//! Pasek zadań: efekt szkła (przezroczystość / rozmycie / akryl) i kształt
//! (zaokrąglone rogi + odstęp od krawędzi = "pływający" pasek).
//!
//! * efekt: nieudokumentowana funkcja `SetWindowCompositionAttribute` z user32.dll
//!   (tego samego używa TranslucentTB),
//! * kształt: `SetWindowRgn` z zaokrąglonym prostokątem (tak działa RoundedTB).
//!
//! Okna paska to `Shell_TrayWnd` (główny monitor) i `Shell_SecondaryTrayWnd` (pozostałe).

use crate::config::{Konfig, TrybPaska};
use crate::ffi::*;
use std::collections::HashMap;
use std::ffi::c_void;
use std::ptr::null_mut;

pub struct Pasek {
    swca: Option<SetWindowCompositionAttributeFn>,
    /// Jaki kształt (szer., wys., promień, margines) nałożyliśmy na które okno paska.
    ksztalty: HashMap<usize, (i32, i32, i32, i32)>,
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
        Pasek {
            swca,
            ksztalty: HashMap::new(),
        }
    }

    pub fn dostepny(&self) -> bool {
        self.swca.is_some()
    }

    /// Nakłada efekt i kształt z konfiguracji na wszystkie paski zadań.
    pub fn zastosuj(&mut self, k: &Konfig) {
        let akcent = match k.pasek_tryb {
            TrybPaska::NieZmieniaj => None,
            TrybPaska::Kolor => Some(ACCENT_ENABLE_GRADIENT),
            TrybPaska::Przezroczysty => Some(ACCENT_ENABLE_TRANSPARENTGRADIENT),
            TrybPaska::Rozmycie => Some(ACCENT_ENABLE_BLURBEHIND),
            TrybPaska::Akryl => Some(ACCENT_ENABLE_ACRYLICBLURBEHIND),
        };
        let (r, g, b, mut a) = k.pasek_kolor;
        if akcent == Some(ACCENT_ENABLE_ACRYLICBLURBEHIND) && a == 0 {
            a = 1; // akryl z zerowym kryciem wygląda na zepsuty
        }
        let kolor = u32::from(r) | u32::from(g) << 8 | u32::from(b) << 16 | u32::from(a) << 24;
        for hwnd in paski_zadan() {
            if let Some(stan) = akcent {
                self.ustaw_akcent(hwnd, stan, kolor);
            }
            self.ustaw_ksztalt(hwnd, k.pasek_zaokraglenie, k.pasek_margines);
        }
    }

    /// Przywraca systemowy wygląd i kształt paska.
    pub fn przywroc(&mut self) {
        for hwnd in paski_zadan() {
            self.ustaw_akcent(hwnd, ACCENT_DISABLED, 0);
            // SAFETY: hwnd pochodzi z FindWindow; NULL zdejmuje region, komunikat nie niesie wskaźników.
            unsafe {
                SetWindowRgn(hwnd, null_mut(), 1);
                // Prosi Explorera, żeby sam odświeżył i nałożył swój efekt.
                SendNotifyMessageW(hwnd, WM_DWMCOMPOSITIONCHANGED, 1, 0);
            }
        }
        self.ksztalty.clear();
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

    /// Przycina pasek do zaokrąglonego prostokąta. Robi to tylko, gdy coś się zmieniło
    /// (rozmiar paska, ustawienia albo Explorer zdjął region), żeby pasek nie migał.
    fn ustaw_ksztalt(&mut self, hwnd: HWND, promien: u32, margines: u32) {
        // SAFETY: odczyt i ustawienie regionu okna paska; region przechodzi na własność
        // systemu po udanym SetWindowRgn, a po nieudanym sami go usuwamy.
        unsafe {
            let mut r = RECT::default();
            if GetWindowRect(hwnd, &mut r) == 0 {
                return;
            }
            let (w, h) = (r.right - r.left, r.bottom - r.top);
            if w <= 0 || h <= 0 {
                return;
            }
            // Przeliczenie pikseli na skalę ekranu (125%, 150%...).
            let dpi = match GetDpiForWindow(hwnd) {
                0 => 96,
                d => d as i32,
            };
            let skaluj = |v: u32| (v as i32 * dpi + 48) / 96;
            let (p, m) = (skaluj(promien), skaluj(margines).min(h / 3));

            let klucz = (w, h, p, m);
            let mut pudlo = RECT::default();
            let ma_region = GetWindowRgnBox(hwnd, &mut pudlo) != 0;
            let bez_ksztaltu = p == 0 && m == 0;
            if self.ksztalty.get(&(hwnd as usize)) == Some(&klucz) && (ma_region || bez_ksztaltu) {
                return;
            }
            if bez_ksztaltu {
                if ma_region {
                    SetWindowRgn(hwnd, null_mut(), 1);
                }
            } else {
                let region = CreateRoundRectRgn(m, m, w - m + 1, h - m + 1, p * 2, p * 2);
                if region.is_null() {
                    return;
                }
                if SetWindowRgn(hwnd, region, 1) == 0 {
                    DeleteObject(region);
                    return;
                }
            }
            self.ksztalty.insert(hwnd as usize, klucz);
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
