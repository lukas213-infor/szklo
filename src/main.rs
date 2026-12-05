//! Szkło – mod wyglądu Windows 11 napisany w Ruście.
//!
//! Działa w tle, z ikoną w zasobniku (obok zegara):
//!  * robi z paska zadań "liquid glass": szkło z wybranym kolorem, zaokrąglone rogi, pływający pasek,
//!  * zmienia rogi, ramki i paski tytułu okien,
//!  * reaguje na nowe okna i zmianę aktywnego okna.
//!
//! Kliknij ikonę, żeby zmienić styl, kolor i kształt paska albo wyłączyć moda.
//! Skróty: Ctrl+Alt+Shift+R – przeładuj ustawienia, Ctrl+Alt+Shift+Q – wyłącz moda.

#![windows_subsystem = "windows"]

mod config;
mod ffi;
mod okna;
mod pasek;
mod tlo;

use config::{Konfig, TrybPaska};
use ffi::*;
use pasek::Pasek;
use std::cell::{Cell, RefCell};
use std::ptr::{null, null_mut};

const SKROT_WYJSCIE: i32 = 1;
const SKROT_PRZELADUJ: i32 = 2;
const VK_Q: u32 = 0x51;
const VK_R: u32 = 0x52;
/// Co ile ms przechodzić po wszystkich oknach (siatka bezpieczeństwa obok zdarzeń).
const PELNE_ODSWIEZENIE_MS: u32 = 2000;

/// Komunikat, który ikona w zasobniku wysyła do naszego ukrytego okna.
const WM_IKONA: u32 = WM_APP + 1;
const MENU_USTAWIENIA: usize = 1;
const MENU_PRZELADUJ: usize = 2;
const MENU_WYLACZ: usize = 3;
const MENU_STYL: usize = 10;
const MENU_KOLOR: usize = 20;
const MENU_WLASNY_KOLOR: usize = 39;
const MENU_PRZEZROCZYSTOSC: usize = 40;
const MENU_KSZTALT: usize = 50;

/// (nazwa w menu, wartość w pliku, tryb)
const STYLE: [(&str, &str, TrybPaska); 5] = [
    ("Liquid glass (szkło)", "akryl", TrybPaska::Akryl),
    ("Rozmycie", "rozmycie", TrybPaska::Rozmycie),
    ("Całkiem przezroczysty", "przezroczysty", TrybPaska::Przezroczysty),
    ("Pełny kolor", "kolor", TrybPaska::Kolor),
    ("Systemowy (bez zmian)", "nie_zmieniaj", TrybPaska::NieZmieniaj),
];

const KOLORY: [(&str, (u8, u8, u8)); 10] = [
    ("Białe szkło", (0xFF, 0xFF, 0xFF)),
    ("Grafitowe", (0x20, 0x20, 0x20)),
    ("Niebieskie", (0x00, 0x78, 0xD4)),
    ("Błękitne", (0x4C, 0xC2, 0xFF)),
    ("Turkusowe", (0x00, 0xB7, 0xC3)),
    ("Fioletowe", (0x8E, 0x44, 0xEC)),
    ("Różowe", (0xFF, 0x4F, 0xA3)),
    ("Czerwone", (0xE8, 0x11, 0x23)),
    ("Pomarańczowe", (0xFF, 0x8C, 0x00)),
    ("Zielone", (0x10, 0xB9, 0x81)),
];

/// (nazwa, krycie zabarwienia)
const PRZEZROCZYSTOSCI: [(&str, u8); 4] = [
    ("Prawie bezbarwne", 0x10),
    ("Lekko zabarwione", 0x26),
    ("Średnio zabarwione", 0x50),
    ("Mocno zabarwione", 0x90),
];

/// (nazwa, zaokrąglenie, margines)
const KSZTALTY: [(&str, u32, u32); 4] = [
    ("Prosty (systemowy)", 0, 0),
    ("Lekko zaokrąglony", 8, 2),
    ("Pływający, zaokrąglony", 16, 4),
    ("Pływająca pigułka", 24, 6),
];

struct Stan {
    cfg: Konfig,
    pasek: Pasek,
    aktywne: HWND,
    timer: usize,
    odswiezanie: u32,
    /// Pid Explorera, w którym ukryliśmy systemowe tło paska (0 = nie ukryte).
    tlo_pid: u32,
}

/// Ukrywa albo przywraca systemowe tło paska Windows 11, gdy trzeba.
/// Wstrzyknięcie trwa chwilę, więc robimy je w osobnym wątku.
fn synchronizuj_tlo(stan: &mut Stan) {
    if !tlo::dostepne() {
        return;
    }
    let chce_ukryc = stan.cfg.pasek_tryb != TrybPaska::NieZmieniaj;
    let pid = tlo::pid_explorera();
    if pid == 0 {
        return;
    }
    let akcja = if chce_ukryc && stan.tlo_pid != pid {
        stan.tlo_pid = pid;
        Some(true)
    } else if !chce_ukryc && stan.tlo_pid == pid {
        stan.tlo_pid = 0;
        Some(false)
    } else {
        None
    };
    if let Some(ukryj) = akcja {
        std::thread::spawn(move || {
            if let Err(e) = tlo::ustaw(pid, ukryj) {
                komunikat(
                    &format!(
                        "Nie udało się {} systemowego tła paska:\n{e}\n\n\
                         Kształt i kolor działają, ale szkło może być przykryte szarym tłem.",
                        if ukryj { "ukryć" } else { "przywrócić" }
                    ),
                    MB_ICONWARNING,
                );
            }
        });
    }
}

thread_local! {
    static STAN: RefCell<Option<Stan>> = const { RefCell::new(None) };
    /// Komunikat "TaskbarCreated" – Explorer wysyła go po restarcie; trzeba wtedy dodać ikonę ponownie.
    static WM_TASKBAR_CREATED: Cell<u32> = const { Cell::new(0) };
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

// ---------------- Ikona w zasobniku ----------------

fn nowa_ikona(okno: HWND) -> NOTIFYICONDATAW {
    // SAFETY: NOTIFYICONDATAW to struktura C, zera są poprawne; potem wypełniamy pola.
    let mut d: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
    d.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    d.hWnd = okno;
    d.uID = 1;
    d
}

fn dodaj_ikone(okno: HWND, z_powiadomieniem: bool) {
    let mut d = nowa_ikona(okno);
    d.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    d.uCallbackMessage = WM_IKONA;
    // SAFETY: standardowa ikona systemowa, nie trzeba jej zwalniać.
    d.hIcon = unsafe { LoadIconW(null_mut(), IDI_APPLICATION as *const u16) };
    kopiuj_do(&mut d.szTip, "Szkło – mod Windows 11 (kliknij, aby otworzyć menu)");
    // SAFETY: d jest poprawnie wypełnione.
    unsafe {
        Shell_NotifyIconW(NIM_ADD, &mut d);
    }
    if z_powiadomieniem {
        let mut d = nowa_ikona(okno);
        d.uFlags = NIF_INFO;
        d.dwInfoFlags = NIIF_INFO;
        kopiuj_do(&mut d.szInfoTitle, "Szkło działa");
        kopiuj_do(
            &mut d.szInfo,
            "Mod działa w tle. Kliknij ikonę obok zegara, żeby zmienić ustawienia albo go wyłączyć.",
        );
        // SAFETY: jw.
        unsafe {
            Shell_NotifyIconW(NIM_MODIFY, &mut d);
        }
    }
}

fn usun_ikone(okno: HWND) {
    let mut d = nowa_ikona(okno);
    // SAFETY: jw.
    unsafe {
        Shell_NotifyIconW(NIM_DELETE, &mut d);
    }
}

fn dodaj(menu: HMENU, flagi: u32, id: usize, tekst: &str) {
    let t = wide(tekst);
    // SAFETY: AppendMenuW kopiuje tekst, więc tymczasowy napis wystarczy.
    unsafe {
        AppendMenuW(menu, flagi, id, t.as_ptr());
    }
}

fn zaznaczone(tak: bool) -> u32 {
    if tak {
        MF_STRING | MF_CHECKED
    } else {
        MF_STRING
    }
}

fn pokaz_menu(okno: HWND) {
    let mut cfg = None;
    let mut dostepny = false;
    ze_stanem(|s| {
        cfg = Some(s.cfg.clone());
        dostepny = s.pasek.dostepny();
    });
    let Some(cfg) = cfg else { return };
    let (r, g, b, a) = cfg.pasek_kolor;

    // SAFETY: menu tworzymy, pokazujemy i niszczymy w tej funkcji
    // (podmenu są niszczone razem z menu głównym).
    let wybor = unsafe {
        let menu = CreatePopupMenu();
        dodaj(
            menu,
            MF_STRING | MF_GRAYED,
            0,
            if dostepny { "Szkło działa" } else { "Efekt paska niedostępny w tym Windowsie" },
        );
        dodaj(menu, MF_SEPARATOR, 0, "");

        let styl = CreatePopupMenu();
        for (i, (nazwa, _, tryb)) in STYLE.iter().enumerate() {
            dodaj(styl, zaznaczone(cfg.pasek_tryb == *tryb), MENU_STYL + i, nazwa);
        }
        dodaj(menu, MF_POPUP, styl as usize, "Styl paska");

        let kolor = CreatePopupMenu();
        for (i, (nazwa, rgb)) in KOLORY.iter().enumerate() {
            dodaj(kolor, zaznaczone((r, g, b) == *rgb), MENU_KOLOR + i, nazwa);
        }
        dodaj(kolor, MF_SEPARATOR, 0, "");
        dodaj(kolor, MF_STRING, MENU_WLASNY_KOLOR, "Własny kolor…");
        dodaj(menu, MF_POPUP, kolor as usize, "Kolor szkła");

        let przezr = CreatePopupMenu();
        for (i, (nazwa, alfa)) in PRZEZROCZYSTOSCI.iter().enumerate() {
            dodaj(przezr, zaznaczone(a == *alfa), MENU_PRZEZROCZYSTOSC + i, nazwa);
        }
        dodaj(menu, MF_POPUP, przezr as usize, "Zabarwienie szkła");

        let ksztalt = CreatePopupMenu();
        for (i, (nazwa, p, m)) in KSZTALTY.iter().enumerate() {
            let aktualny = cfg.pasek_zaokraglenie == *p && cfg.pasek_margines == *m;
            dodaj(ksztalt, zaznaczone(aktualny), MENU_KSZTALT + i, nazwa);
        }
        dodaj(menu, MF_POPUP, ksztalt as usize, "Kształt paska");

        dodaj(menu, MF_SEPARATOR, 0, "");
        dodaj(menu, MF_STRING, MENU_USTAWIENIA, "Wszystkie ustawienia (szklo.conf)");
        dodaj(menu, MF_STRING, MENU_PRZELADUJ, "Przeładuj ustawienia\tCtrl+Alt+Shift+R");
        dodaj(menu, MF_SEPARATOR, 0, "");
        dodaj(menu, MF_STRING, MENU_WYLACZ, "Wyłącz moda\tCtrl+Alt+Shift+Q");

        let mut p = POINT { x: 0, y: 0 };
        GetCursorPos(&mut p);
        // Bez tego menu nie znika po kliknięciu obok (znany wymóg Windows).
        SetForegroundWindow(okno);
        let wybor = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
            p.x,
            p.y,
            0,
            okno,
            null(),
        );
        PostMessageW(okno, WM_NULL, 0, 0);
        DestroyMenu(menu);
        wybor as usize
    };

    // Krycie, z jakim nakładamy nowy kolor (przy zerowym kolor byłby niewidoczny).
    let alfa = if a == 0 { 0x26 } else { a };
    let zmiany: Vec<(&str, String)> = match wybor {
        0 => return,
        MENU_USTAWIENIA => return otworz_ustawienia(),
        MENU_PRZELADUJ => return przeladuj(),
        // SAFETY: kończy pętlę komunikatów w main().
        MENU_WYLACZ => return unsafe { PostQuitMessage(0) },
        id if (MENU_STYL..MENU_STYL + STYLE.len()).contains(&id) => {
            vec![("pasek.tryb", STYLE[id - MENU_STYL].1.to_string())]
        }
        id if (MENU_KOLOR..MENU_KOLOR + KOLORY.len()).contains(&id) => {
            let (r, g, b) = KOLORY[id - MENU_KOLOR].1;
            zmiany_koloru(r, g, b, alfa)
        }
        MENU_WLASNY_KOLOR => match wybierz_kolor(okno, (r, g, b)) {
            Some((r, g, b)) => zmiany_koloru(r, g, b, alfa),
            None => return,
        },
        id if (MENU_PRZEZROCZYSTOSC..MENU_PRZEZROCZYSTOSC + PRZEZROCZYSTOSCI.len()).contains(&id) => {
            let alfa = PRZEZROCZYSTOSCI[id - MENU_PRZEZROCZYSTOSC].1;
            vec![("pasek.kolor", config::hex_rgba((r, g, b, alfa)))]
        }
        id if (MENU_KSZTALT..MENU_KSZTALT + KSZTALTY.len()).contains(&id) => {
            let (_, p, m) = KSZTALTY[id - MENU_KSZTALT];
            vec![("pasek.zaokraglenie", p.to_string()), ("pasek.margines", m.to_string())]
        }
        _ => return,
    };
    match config::zapisz(&zmiany) {
        Ok(()) => przeladuj(),
        Err(e) => komunikat(&format!("Nie udało się zapisać szklo.conf:\n{e}"), MB_ICONWARNING),
    }
}

/// Nowy kolor zabarwia szkło paska i ramkę aktywnego okna.
fn zmiany_koloru(r: u8, g: u8, b: u8, alfa: u8) -> Vec<(&'static str, String)> {
    vec![
        ("pasek.kolor", config::hex_rgba((r, g, b, alfa))),
        ("okna.ramka_aktywna", config::hex_rgb(r, g, b)),
    ]
}

thread_local! {
    /// "Kolory niestandardowe" zapamiętane w oknie wyboru koloru między otwarciami.
    static WLASNE_KOLORY: RefCell<[u32; 16]> = const { RefCell::new([0x00FF_FFFF; 16]) };
}

/// Systemowe okno wyboru koloru. Zwraca (R, G, B) albo None, gdy anulowano.
fn wybierz_kolor(okno: HWND, (r, g, b): (u8, u8, u8)) -> Option<(u8, u8, u8)> {
    WLASNE_KOLORY.with(|w| {
        let mut wlasne = w.borrow_mut();
        let mut cc = CHOOSECOLORW {
            lStructSize: std::mem::size_of::<CHOOSECOLORW>() as u32,
            hwndOwner: okno,
            hInstance: null_mut(),
            rgbResult: u32::from(r) | u32::from(g) << 8 | u32::from(b) << 16,
            lpCustColors: wlasne.as_mut_ptr(),
            Flags: CC_RGBINIT | CC_FULLOPEN,
            lCustData: 0,
            lpfnHook: null(),
            lpTemplateName: null(),
        };
        // SAFETY: struktura i tablica 16 kolorów żyją przez całe wywołanie.
        if unsafe { ChooseColorW(&mut cc) } == 0 {
            return None;
        }
        let c = cc.rgbResult;
        Some((c as u8, (c >> 8) as u8, (c >> 16) as u8))
    })
}

fn otworz_ustawienia() {
    let sciezka = config::sciezka_pliku();
    if !sciezka.exists() {
        let _ = std::fs::write(&sciezka, config::DOMYSLNY_PLIK);
    }
    let op = wide("open");
    let notatnik = wide("notepad.exe");
    let arg = wide(&format!("\"{}\"", sciezka.display()));
    // SAFETY: poprawne napisy UTF-16.
    unsafe {
        ShellExecuteW(null_mut(), op.as_ptr(), notatnik.as_ptr(), arg.as_ptr(), null(), SW_SHOWNORMAL);
    }
}

/// Obsługa komunikatów ukrytego okna, do którego trafiają kliknięcia ikony.
unsafe extern "system" fn proc_okna(okno: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if msg == WM_IKONA {
        let mysz = (l & 0xFFFF) as u32;
        if mysz == WM_LBUTTONUP || mysz == WM_RBUTTONUP {
            pokaz_menu(okno);
        }
        return 0;
    }
    let taskbar_created = WM_TASKBAR_CREATED.with(|c| c.get());
    if taskbar_created != 0 && msg == taskbar_created {
        // Explorer się zrestartował: dodaj ikonę ponownie i nałóż efekt na nowy pasek.
        dodaj_ikone(okno, false);
        ze_stanem(|s| {
            s.pasek.zastosuj(&s.cfg);
            synchronizuj_tlo(s);
        });
        return 0;
    }
    DefWindowProcW(okno, msg, w, l)
}

fn utworz_ukryte_okno() -> HWND {
    let klasa = wide("SzkloModOkno");
    // SAFETY: rejestrujemy klasę i tworzymy niewidoczne okno; napisy żyją podczas wywołań.
    unsafe {
        let instancja = GetModuleHandleW(null());
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: proc_okna,
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: instancja,
            hIcon: null_mut(),
            hCursor: null_mut(),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: klasa.as_ptr(),
            hIconSm: null_mut(),
        };
        RegisterClassExW(&wc);
        let nazwa = wide("Szkło");
        CreateWindowExW(
            WS_EX_TOOLWINDOW_U32,
            klasa.as_ptr(),
            nazwa.as_ptr(),
            0,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            instancja,
            null(),
        )
    }
}

// ---------------- Logika moda ----------------

fn przeladuj() {
    let (nowy, bledy) = config::wczytaj();
    pokaz_bledy(&bledy);
    // Najpierw cofamy stare zmiany, żeby "nie_zmieniaj" naprawdę oznaczało wygląd systemu.
    okna::przywroc_wszystkie();
    ze_stanem(|stan| {
        stan.pasek.przywroc();
        stan.cfg = nowy;
        synchronizuj_tlo(stan);
        stan.pasek.zastosuj(&stan.cfg);
        okna::zastosuj_do_wszystkich(&stan.cfg);
        if stan.cfg.odswiezanie_ms != stan.odswiezanie {
            stan.odswiezanie = stan.cfg.odswiezanie_ms;
            // SAFETY: timer wątku (bez okna), id pochodzi z SetTimer.
            unsafe {
                KillTimer(null_mut(), stan.timer);
                stan.timer = SetTimer(null_mut(), 0, stan.odswiezanie, null());
            }
        }
    });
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

    // Prawdziwe piksele przy skali 125%/150% – potrzebne do dokładnego kształtu paska.
    // SAFETY: zwykłe ustawienie procesu, wywołane przed utworzeniem okien.
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }

    // Tylko jedna kopia naraz.
    let nazwa_mutexu = wide("Local\\SzkloModWin11");
    // SAFETY: tworzymy nazwany mutex; uchwyt żyje do końca procesu.
    let juz_dziala = unsafe {
        CreateMutexW(null(), 0, nazwa_mutexu.as_ptr());
        GetLastError() == ERROR_ALREADY_EXISTS
    };
    if juz_dziala {
        komunikat(
            "Szkło już działa – jego ikona jest obok zegara (może być ukryta pod strzałką ^).",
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
    let odswiezanie = cfg.odswiezanie_ms;

    // SAFETY: cały blok to rejestracja/obsługa standardowych mechanizmów Win32
    // na jednym wątku; uchwyty są zwalniane na końcu.
    unsafe {
        let tc = wide("TaskbarCreated");
        WM_TASKBAR_CREATED.with(|c| c.set(RegisterWindowMessageW(tc.as_ptr())));
        let okno = utworz_ukryte_okno();
        dodaj_ikone(okno, true);

        let timer = SetTimer(null_mut(), 0, odswiezanie, null());
        STAN.with(|s| {
            *s.borrow_mut() = Some(Stan {
                cfg,
                pasek,
                aktywne: GetForegroundWindow(),
                timer,
                odswiezanie,
                tlo_pid: 0,
            })
        });

        let mods = MOD_CONTROL | MOD_ALT | MOD_SHIFT | MOD_NOREPEAT;
        RegisterHotKey(null_mut(), SKROT_WYJSCIE, mods, VK_Q);
        RegisterHotKey(null_mut(), SKROT_PRZELADUJ, mods, VK_R);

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

        ze_stanem(|stan| {
            synchronizuj_tlo(stan);
            stan.pasek.zastosuj(&stan.cfg);
            okna::zastosuj_do_wszystkich(&stan.cfg);
        });

        let mut msg = MSG::zero();
        let mut tykniecia: u32 = 0;
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            match msg.message {
                WM_HOTKEY if msg.wParam == SKROT_WYJSCIE as usize => break,
                WM_HOTKEY if msg.wParam == SKROT_PRZELADUJ as usize => przeladuj(),
                WM_TIMER if msg.hwnd.is_null() => {
                    tykniecia = tykniecia.wrapping_add(1);
                    ze_stanem(|stan| {
                        if msg.wParam != stan.timer {
                            return;
                        }
                        stan.pasek.zastosuj(&stan.cfg);
                        let co_ile = (PELNE_ODSWIEZENIE_MS / stan.odswiezanie).max(1);
                        if tykniecia % co_ile == 0 {
                            synchronizuj_tlo(stan); // np. po restarcie Explorera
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
        usun_ikone(okno);
        UnhookWinEvent(hook_aktywne);
        UnhookWinEvent(hook_pokaz);
        UnregisterHotKey(null_mut(), SKROT_WYJSCIE);
        UnregisterHotKey(null_mut(), SKROT_PRZELADUJ);
        ze_stanem(|stan| {
            KillTimer(null_mut(), stan.timer);
            // Przywrócenie tła synchronicznie – proces zaraz się kończy.
            if stan.tlo_pid != 0 && stan.tlo_pid == tlo::pid_explorera() {
                let _ = tlo::ustaw(stan.tlo_pid, false);
            }
            stan.pasek.przywroc();
        });
        okna::przywroc_wszystkie();
        DestroyWindow(okno);
    }
}
