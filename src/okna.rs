//! Wygląd zwykłych okien: rogi, kolor ramki, kolor paska tytułu i tekstu, ciemny pasek.
//!
//! Wszystko przez oficjalne `DwmSetWindowAttribute` (Windows 11, build 22000+).

use crate::config::{Ciemny, Konfig, Kolor, Rogi};
use crate::ffi::*;
use std::ffi::c_void;

/// Czy to normalne okno aplikacji z paskiem tytułu (a nie menu, dymek, pulpit itp.)?
pub fn czy_zwykle_okno(hwnd: HWND) -> bool {
    if hwnd.is_null() {
        return false;
    }
    // SAFETY: odczyt właściwości okna; dla nieistniejącego okna funkcje zwracają 0.
    unsafe {
        if IsWindowVisible(hwnd) == 0 {
            return false;
        }
        let styl = GetWindowLongPtrW(hwnd, GWL_STYLE);
        let styl_ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        if styl & WS_CAPTION != WS_CAPTION || styl_ex & WS_EX_TOOLWINDOW != 0 {
            return false;
        }
        let mut bufor = [0u16; 64];
        let n = GetClassNameW(hwnd, bufor.as_mut_ptr(), bufor.len() as i32);
        let klasa = String::from_utf16_lossy(&bufor[..n.max(0) as usize]);
        !matches!(
            klasa.as_str(),
            "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "Progman" | "WorkerW"
        )
    }
}

/// Lista wszystkich okien najwyższego poziomu.
pub fn wszystkie_okna() -> Vec<HWND> {
    unsafe extern "system" fn zbierz(hwnd: HWND, lparam: LPARAM) -> BOOL {
        // SAFETY: lparam to wskaźnik na Vec przekazany niżej, żyje przez całe EnumWindows.
        let lista = &mut *(lparam as *mut Vec<HWND>);
        lista.push(hwnd);
        1
    }
    let mut lista: Vec<HWND> = Vec::new();
    // SAFETY: callback używa lparam zgodnie z powyższym.
    unsafe {
        EnumWindows(zbierz, &mut lista as *mut Vec<HWND> as LPARAM);
    }
    lista
}

/// Nakłada styl na jedno okno. `aktywne` decyduje o kolorze ramki.
pub fn zastosuj_do_okna(hwnd: HWND, k: &Konfig, aktywne: bool) {
    if !czy_zwykle_okno(hwnd) {
        return;
    }
    let rogi = match k.okna_rogi {
        Rogi::NieZmieniaj => None,
        Rogi::Domyslne => Some(0),
        Rogi::Proste => Some(1),
        Rogi::Zaokraglone => Some(2),
        Rogi::Male => Some(3),
    };
    if let Some(v) = rogi {
        ustaw(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, v);
    }

    let ramka = if aktywne { k.ramka_aktywna } else { k.ramka_nieaktywna };
    if let Some(v) = colorref(ramka) {
        ustaw(hwnd, DWMWA_BORDER_COLOR, v);
    }
    if let Some(v) = colorref(k.pasek_tytulu) {
        ustaw(hwnd, DWMWA_CAPTION_COLOR, v);
    }
    if let Some(v) = colorref(k.tekst_tytulu) {
        ustaw(hwnd, DWMWA_TEXT_COLOR, v);
    }
    match k.ciemny_pasek_tytulu {
        Ciemny::NieZmieniaj => {}
        Ciemny::Tak => ustaw(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, 1),
        Ciemny::Nie => ustaw(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, 0),
    }
}

pub fn zastosuj_do_wszystkich(k: &Konfig) {
    // SAFETY: tylko odczyt uchwytu.
    let aktywne = unsafe { GetForegroundWindow() };
    for hwnd in wszystkie_okna() {
        zastosuj_do_okna(hwnd, k, hwnd == aktywne);
    }
}

/// Przywraca systemowe rogi i kolory we wszystkich oknach.
/// (Ciemnego trybu nie ruszamy, bo nie wiemy, jaki był wcześniej.)
pub fn przywroc_wszystkie() {
    for hwnd in wszystkie_okna() {
        if !czy_zwykle_okno(hwnd) {
            continue;
        }
        ustaw(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, 0);
        ustaw(hwnd, DWMWA_BORDER_COLOR, DWMWA_COLOR_DEFAULT);
        ustaw(hwnd, DWMWA_CAPTION_COLOR, DWMWA_COLOR_DEFAULT);
        ustaw(hwnd, DWMWA_TEXT_COLOR, DWMWA_COLOR_DEFAULT);
    }
}

/// Zamienia kolor z konfiguracji na COLORREF (0x00BBGGRR). `None` = nie ruszaj.
fn colorref(k: Kolor) -> Option<u32> {
    match k {
        Kolor::NieZmieniaj => None,
        Kolor::Domyslny => Some(DWMWA_COLOR_DEFAULT),
        Kolor::Brak => Some(DWMWA_COLOR_NONE),
        Kolor::Rgb(r, g, b) => Some(u32::from(r) | u32::from(g) << 8 | u32::from(b) << 16),
    }
}

fn ustaw(hwnd: HWND, atrybut: u32, wartosc: u32) {
    // SAFETY: wszystkie używane atrybuty przyjmują 4-bajtową wartość.
    unsafe {
        DwmSetWindowAttribute(
            hwnd,
            atrybut,
            (&wartosc as *const u32).cast::<c_void>(),
            std::mem::size_of::<u32>() as u32,
        );
    }
}
