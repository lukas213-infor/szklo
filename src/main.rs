//! Szkło – mod wyglądu Windows 11 napisany w Ruście.
//!
//! Działa w tle (bez okna konsoli):
//!  * nakłada efekt na pasek zadań (przezroczystość / rozmycie / akryl),
//!  * zmienia rogi, ramki i paski tytułu okien,
//!  * reaguje na nowe okna i zmianę aktywnego okna.
//!
//! Skróty: Ctrl+Alt+Shift+R – przeładuj ustawienia, Ctrl+Alt+Shift+Q – wyłącz moda.

#![windows_subsystem = "windows"]

mod config;
mod ffi;
mod okna;
mod pasek;

use config::{Konfig, TrybPaska};
use ffi::*;
use pasek::Pasek;
use std::cell::RefCell;
use std::ptr::{null, null_mut};

const SKROT_WYJSCIE: i32 = 1;
const SKROT_PRZELADUJ: i32 = 2;
const VK_Q: u32 = 0x51;
const VK_R: u32 = 0x52;
/// Co ile ms przechodzić po wszystkich oknach (siatka bezpieczeństwa obok zdarzeń).
const PELNE_ODSWIEZENIE_MS: u32 = 2000;

struct Stan {
    cfg: Konfig,
    pasek: Pasek,
    aktywne: HWND,
}

thread_local! {
    static STAN: RefCell<Option<Stan>> = const { RefCell::new(None) };
}

/// Wykonuje `f` na stanie, jeśli nikt inny go akurat nie używa.
fn ze_stanem(f: impl FnOnce(&mut Stan)) {
    STAN.with(|s| {
        if let Ok(mut s) = s.try_borrow_mut() {
            if let Some(stan) = s.as_mut() {
                f(stan);
            }
        }
    });
}

fn komunikat(tekst: &str, ikona: u32) {
    let t = wide(tekst);
    let tytul = wide("Szkło – mod Windows 11");
    // SAFETY: poprawne napisy UTF-16 zakończone zerem.
    unsafe {
        MessageBoxW(null_mut(), t.as_ptr(), tytul.as_ptr(), MB_OK | ikona);
    }
}

fn pokaz_bledy(bledy: &[String]) {
    if !bledy.is_empty() {
        komunikat(
            &format!(
                "Błędy w pliku {}:\n\n{}\n\nTe linie pominięto – użyto wartości domyślnych.",
                config::sciezka_pliku().display(),
                bledy.join("\n")
            ),
            MB_ICONWARNING,
        );
    }
}

/// Wywoływane przez Windows przy zmianie aktywnego okna i pokazaniu nowego okna.
unsafe extern "system" fn na_zdarzenie(
    _hook: HWINEVENTHOOK,
    zdarzenie: u32,
    hwnd: HWND,
    id_obiektu: i32,
    id_dziecka: i32,
    _watek: u32,
    _czas: u32,
) {
    if hwnd.is_null() || id_obiektu != OBJID_WINDOW || id_dziecka != CHILDID_SELF {
        return;
    }
    ze_stanem(|stan| match zdarzenie {
        EVENT_SYSTEM_FOREGROUND => {
            let poprzednie = stan.aktywne;
            // SAFETY: IsWindow bezpiecznie sprawdza dowolny uchwyt.
            if !poprzednie.is_null() && poprzednie != hwnd && unsafe { IsWindow(poprzednie) } != 0 {
                okna::zastosuj_do_okna(poprzednie, &stan.cfg, false);
            }
            okna::zastosuj_do_okna(hwnd, &stan.cfg, true);
            stan.aktywne = hwnd;
            stan.pasek.zastosuj(&stan.cfg);
        }
        EVENT_OBJECT_SHOW => {
            // SAFETY: tylko odczyt uchwytu.
            let aktywne = unsafe { GetForegroundWindow() } == hwnd;
            okna::zastosuj_do_okna(hwnd, &stan.cfg, aktywne);
        }
        _ => {}
    });
}

fn main() {
    std::panic::set_hook(Box::new(|info| {
        komunikat(&format!("Mod się wysypał:\n{info}"), MB_ICONWARNING);
    }));

    // Tylko jedna kopia naraz.
    let nazwa_mutexu = wide("Local\\SzkloModWin11");
    // SAFETY: tworzymy nazwany mutex; uchwyt żyje do końca procesu.
    let juz_dziala = unsafe {
        CreateMutexW(null(), 0, nazwa_mutexu.as_ptr());
        GetLastError() == ERROR_ALREADY_EXISTS
    };
    if juz_dziala {
        komunikat(
            "Szkło już działa.\n\nCtrl+Alt+Shift+R – przeładuj ustawienia\nCtrl+Alt+Shift+Q – wyłącz",
            MB_ICONINFORMATION,
        );
        return;
    }

    let (cfg, bledy) = config::wczytaj();
    pokaz_bledy(&bledy);

    let pasek = Pasek::nowy();
    if !pasek.dostepny() && cfg.pasek_tryb != TrybPaska::NieZmieniaj {
        komunikat(
            "Nie znaleziono SetWindowCompositionAttribute w user32.dll – efekt paska zadań nie zadziała.",
            MB_ICONWARNING,
        );
    }
    let mut odswiezanie = cfg.odswiezanie_ms;
    STAN.with(|s| {
        *s.borrow_mut() = Some(Stan {
            cfg,
            pasek,
            aktywne: null_mut(),
        })
    });

    // SAFETY: cały blok to rejestracja/obsługa standardowych mechanizmów Win32
    // na jednym wątku; uchwyty są zwalniane na końcu.
    unsafe {
        let mods = MOD_CONTROL | MOD_ALT | MOD_SHIFT | MOD_NOREPEAT;
        let ok_q = RegisterHotKey(null_mut(), SKROT_WYJSCIE, mods, VK_Q);
        let ok_r = RegisterHotKey(null_mut(), SKROT_PRZELADUJ, mods, VK_R);
        if ok_q == 0 || ok_r == 0 {
            komunikat(
                "Nie udało się zarejestrować skrótu Ctrl+Alt+Shift+Q lub R (zajęty przez inny program).\n\
                 Moda możesz wtedy zamknąć w Menedżerze zadań (proces szklo.exe).",
                MB_ICONWARNING,
            );
        }

        let flagi = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
        let hook_aktywne = SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_FOREGROUND,
            null_mut(),
            na_zdarzenie,
            0,
            0,
            flagi,
        );
        let hook_pokaz =
            SetWinEventHook(EVENT_OBJECT_SHOW, EVENT_OBJECT_SHOW, null_mut(), na_zdarzenie, 0, 0, flagi);

        let mut timer = SetTimer(null_mut(), 0, odswiezanie, null());

        ze_stanem(|stan| {
            stan.aktywne = GetForegroundWindow();
            stan.pasek.zastosuj(&stan.cfg);
            okna::zastosuj_do_wszystkich(&stan.cfg);
        });

        let mut msg = MSG::zero();
        let mut tykniecia: u32 = 0;
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            match msg.message {
                WM_HOTKEY if msg.wParam == SKROT_WYJSCIE as usize => break,
                WM_HOTKEY if msg.wParam == SKROT_PRZELADUJ as usize => {
                    let (nowy, bledy) = config::wczytaj();
                    pokaz_bledy(&bledy);
                    // Najpierw cofamy stare zmiany, żeby "nie_zmieniaj" naprawdę oznaczało system.
                    okna::przywroc_wszystkie();
                    ze_stanem(|stan| {
                        if nowy.pasek_tryb == TrybPaska::NieZmieniaj {
                            stan.pasek.przywroc();
                        }
                        stan.cfg = nowy;
                        stan.pasek.zastosuj(&stan.cfg);
                        okna::zastosuj_do_wszystkich(&stan.cfg);
                        if stan.cfg.odswiezanie_ms != odswiezanie {
                            odswiezanie = stan.cfg.odswiezanie_ms;
                            KillTimer(null_mut(), timer);
                            timer = SetTimer(null_mut(), 0, odswiezanie, null());
                        }
                    });
                }
                WM_TIMER if msg.wParam == timer => {
                    tykniecia = tykniecia.wrapping_add(1);
                    let co_ile = (PELNE_ODSWIEZENIE_MS / odswiezanie).max(1);
                    ze_stanem(|stan| {
                        stan.pasek.zastosuj(&stan.cfg);
                        if tykniecia % co_ile == 0 {
                            okna::zastosuj_do_wszystkich(&stan.cfg);
                        }
                    });
                }
                _ => {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        }

        // Sprzątanie i przywrócenie wyglądu systemu.
        KillTimer(null_mut(), timer);
        UnhookWinEvent(hook_aktywne);
        UnhookWinEvent(hook_pokaz);
        UnregisterHotKey(null_mut(), SKROT_WYJSCIE);
        UnregisterHotKey(null_mut(), SKROT_PRZELADUJ);
        ze_stanem(|stan| {
            if stan.cfg.pasek_tryb != TrybPaska::NieZmieniaj {
                stan.pasek.przywroc();
            }
        });
        okna::przywroc_wszystkie();
    }
}
