//! Ukrywanie nieprzezroczystego tła paska Windows 11 (żeby szkło było widać).
//!
//! szklo.exe ma w sobie bibliotekę szklo_tap.dll (zob. build.rs i tap/). Zapisujemy ją
//! do %LOCALAPPDATA%\Szklo i prosimy Windows (`InitializeXamlDiagnosticsEx` z
//! Windows.UI.Xaml.dll) o załadowanie jej do explorer.exe – to oficjalny mechanizm
//! narzędzi deweloperskich XAML, z którego korzystają TranslucentTB i Windhawk.

use crate::ffi::*;
use std::ffi::c_void;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

#[cfg(ma_tap)]
const BIBLIOTEKA: &[u8] = include_bytes!(env!("SZKLO_TAP_DLL"));
#[cfg(not(ma_tap))]
const BIBLIOTEKA: &[u8] = &[];

/// Musi być taki sam jak CLSID_SZKLO_TAP w tap/src/lib.rs.
const CLSID_SZKLO_TAP: GUID = GUID {
    data1: 0x5a1c_7b3e,
    data2: 0x2d4f,
    data3: 0x4e8a,
    data4: [0x9b, 0x61, 0xc0, 0xd2, 0xe3, 0xf4, 0xa5, 0xb6],
};

type InitializeXamlDiagnosticsExFn = unsafe extern "system" fn(
    endpoint: *const u16,
    pid: u32,
    dll_diagnostyki: *const u16,
    dll_tap: *const u16,
    clsid: GUID,
    dane: *const u16,
) -> HRESULT;

pub fn dostepne() -> bool {
    !BIBLIOTEKA.is_empty()
}

/// Identyfikator procesu Explorera, który ma pasek zadań (0 = nie znaleziono).
pub fn pid_explorera() -> u32 {
    let klasa = wide("Shell_TrayWnd");
    let mut pid = 0u32;
    // SAFETY: zwykłe wyszukanie okna i odczyt jego procesu.
    unsafe {
        let h = FindWindowW(klasa.as_ptr(), std::ptr::null());
        if !h.is_null() {
            GetWindowThreadProcessId(h, &mut pid);
        }
    }
    pid
}

/// Zapisuje bibliotekę na dysk (nazwa zależy od zawartości, więc nowa wersja
/// nie koliduje ze starą, którą Explorer może mieć jeszcze załadowaną).
fn przygotuj_biblioteke() -> Result<PathBuf, String> {
    let mut skrot: u64 = 0xcbf2_9ce4_8422_2325; // FNV-1a
    for b in BIBLIOTEKA {
        skrot ^= u64::from(*b);
        skrot = skrot.wrapping_mul(0x0100_0000_01b3);
    }
    let baza = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let katalog = baza.join("Szklo");
    std::fs::create_dir_all(&katalog).map_err(|e| format!("nie można utworzyć {}: {e}", katalog.display()))?;
    let plik = katalog.join(format!("szklo_tap_{skrot:016x}.dll"));
    if !plik.exists() {
        std::fs::write(&plik, BIBLIOTEKA).map_err(|e| format!("nie można zapisać {}: {e}", plik.display()))?;
    }
    Ok(plik)
}

/// Ukrywa (`ukryj = true`) albo przywraca tło paska w Explorerze o podanym pid.
pub fn ustaw(pid: u32, ukryj: bool) -> Result<(), String> {
    if !dostepne() {
        return Err("ta wersja szklo.exe została zbudowana bez szklo_tap.dll".into());
    }
    if pid == 0 {
        return Err("nie znaleziono paska zadań".into());
    }
    let plik = przygotuj_biblioteke()?;

    static LICZNIK: AtomicU32 = AtomicU32::new(0);
    // SAFETY: GetCurrentProcessId nie ma warunków wstępnych.
    let moj_pid = unsafe { GetCurrentProcessId() };
    let nr = LICZNIK.fetch_add(1, Ordering::SeqCst);
    let endpoint = wide(&format!("SzkloTAP_{moj_pid}_{nr}"));
    let dll_tap = wide(&plik.to_string_lossy());
    let pusty = wide("");
    let dane = wide(if ukryj { "ukryj" } else { "przywroc" });

    // SAFETY: funkcję pobieramy z systemowej biblioteki i wołamy z poprawnymi napisami UTF-16.
    unsafe {
        let xaml = LoadLibraryW(wide("Windows.UI.Xaml.dll").as_ptr());
        if xaml.is_null() {
            return Err("brak Windows.UI.Xaml.dll".into());
        }
        let p = GetProcAddress(xaml, c"InitializeXamlDiagnosticsEx".as_ptr().cast());
        if p.is_null() {
            return Err("brak funkcji InitializeXamlDiagnosticsEx".into());
        }
        let ixde = std::mem::transmute::<*const c_void, InitializeXamlDiagnosticsExFn>(p);
        let hr = ixde(
            endpoint.as_ptr(),
            pid,
            pusty.as_ptr(),
            dll_tap.as_ptr(),
            CLSID_SZKLO_TAP,
            dane.as_ptr(),
        );
        if hr < 0 {
            return Err(format!("InitializeXamlDiagnosticsEx zwróciło błąd 0x{:08X}", hr as u32));
        }
    }
    Ok(())
}
