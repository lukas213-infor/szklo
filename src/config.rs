//! Wczytywanie pliku ustawień `szklo.conf` (leży obok pliku .exe).

use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum TrybPaska {
    NieZmieniaj,
    Kolor,
    Przezroczysty,
    Rozmycie,
    Akryl,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Rogi {
    NieZmieniaj,
    Domyslne,
    Proste,
    Zaokraglone,
    Male,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kolor {
    NieZmieniaj,
    Domyslny,
    Brak,
    Rgb(u8, u8, u8),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ciemny {
    NieZmieniaj,
    Tak,
    Nie,
}

#[derive(Clone, Debug)]
pub struct Konfig {
    pub pasek_tryb: TrybPaska,
    /// (R, G, B, A)
    pub pasek_kolor: (u8, u8, u8, u8),
    /// Promień zaokrąglenia paska w pikselach (przy skali 100%), 0 = prosty pasek.
    pub pasek_zaokraglenie: u32,
    /// Odstęp paska od krawędzi ekranu (pływający pasek), 0 = przyklejony.
    pub pasek_margines: u32,
    pub odswiezanie_ms: u32,
    pub okna_rogi: Rogi,
    pub ramka_aktywna: Kolor,
    pub ramka_nieaktywna: Kolor,
    pub pasek_tytulu: Kolor,
    pub tekst_tytulu: Kolor,
    pub ciemny_pasek_tytulu: Ciemny,
}

impl Default for Konfig {
    fn default() -> Self {
        Konfig {
            pasek_tryb: TrybPaska::Akryl,
            pasek_kolor: (0xFF, 0xFF, 0xFF, 0x26),
            pasek_zaokraglenie: 16,
            pasek_margines: 4,
            odswiezanie_ms: 100,
            okna_rogi: Rogi::Zaokraglone,
            ramka_aktywna: Kolor::Rgb(0x4C, 0xC2, 0xFF),
            ramka_nieaktywna: Kolor::Brak,
            pasek_tytulu: Kolor::NieZmieniaj,
            tekst_tytulu: Kolor::NieZmieniaj,
            ciemny_pasek_tytulu: Ciemny::NieZmieniaj,
        }
    }
}

/// Treść pliku tworzonego przy pierwszym uruchomieniu.
pub const DOMYSLNY_PLIK: &str = "\
# Ustawienia moda Szkło (Windows 11)
# Najwygodniej zmieniać je z menu ikony obok zegara – menu samo zapisuje ten plik.
# Linie zaczynające się od # to komentarze.
# Po ręcznej zmianie zapisz plik i wciśnij Ctrl+Alt+Shift+R, żeby przeładować.
# Ctrl+Alt+Shift+Q wyłącza moda i przywraca domyślny wygląd.

# ---------- PASEK ZADAŃ ----------
# akryl = liquid glass | rozmycie | przezroczysty | kolor | nie_zmieniaj
pasek.tryb = akryl

# Kolor szkła jako #RRGGBBAA (AA = krycie: 00 niewidoczny, FF pełny).
# Przykłady: białe szkło #FFFFFF26, ciemne szkło #10101060, niebieskie #0078D440
pasek.kolor = #FFFFFF26

# Zaokrąglone rogi paska (piksele, 0 = proste) i odstęp od krawędzi (0 = przyklejony).
pasek.zaokraglenie = 16
pasek.margines = 4

# Co ile milisekund odnawiać efekt (Explorer czasem go resetuje).
odswiezanie_ms = 100

# ---------- OKNA ----------
# nie_zmieniaj | domyslne | proste | zaokraglone | male
okna.rogi = zaokraglone

# Kolory: nie_zmieniaj | domyslny | brak | #RRGGBB
# \"brak\" działa dla ramek: całkowicie je ukrywa.
okna.ramka_aktywna = #4CC2FF
okna.ramka_nieaktywna = brak
okna.pasek_tytulu = nie_zmieniaj
okna.tekst_tytulu = nie_zmieniaj

# Ciemny pasek tytułu: nie_zmieniaj | tak | nie
okna.ciemny_pasek_tytulu = nie_zmieniaj
";

pub fn sciezka_pliku() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
        .join("szklo.conf")
}

/// Wczytuje ustawienia. Zwraca konfigurację i listę błędów do pokazania użytkownikowi.
pub fn wczytaj() -> (Konfig, Vec<String>) {
    let sciezka = sciezka_pliku();
    let tekst = match std::fs::read_to_string(&sciezka) {
        Ok(t) => t,
        Err(_) => {
            // Pierwsze uruchomienie: zapisz plik z domyślnymi ustawieniami.
            let _ = std::fs::write(&sciezka, DOMYSLNY_PLIK);
            DOMYSLNY_PLIK.to_string()
        }
    };
    parsuj(&tekst)
}

pub fn parsuj(tekst: &str) -> (Konfig, Vec<String>) {
    let mut k = Konfig::default();
    let mut bledy = Vec::new();

    for (nr, linia) in tekst.lines().enumerate() {
        let nr = nr + 1;
        let linia = linia.trim().trim_start_matches('\u{feff}');
        if linia.is_empty() || linia.starts_with('#') || linia.starts_with(';') {
            continue;
        }
        let Some((klucz, wartosc)) = linia.split_once('=') else {
            bledy.push(format!("Linia {nr}: brak znaku '='"));
            continue;
        };
        let klucz = klucz.trim().to_lowercase();
        // Wartości nie mają spacji, więc wszystko po pierwszej spacji to komentarz.
        let wartosc = wartosc.split_whitespace().next().unwrap_or("").to_lowercase();
        let wynik: Result<(), String> = match klucz.as_str() {
            "pasek.tryb" => tryb_paska(&wartosc).map(|v| k.pasek_tryb = v),
            "pasek.kolor" => kolor_rgba(&wartosc).map(|v| k.pasek_kolor = v),
            "pasek.zaokraglenie" => liczba(&wartosc, 64).map(|v| k.pasek_zaokraglenie = v),
            "pasek.margines" => liczba(&wartosc, 32).map(|v| k.pasek_margines = v),
            "odswiezanie_ms" => wartosc
                .parse::<u32>()
                .map_err(|_| "to nie jest liczba".to_string())
                .map(|v| k.odswiezanie_ms = v.clamp(16, 5000)),
            "okna.rogi" => rogi(&wartosc).map(|v| k.okna_rogi = v),
            "okna.ramka_aktywna" => kolor(&wartosc).map(|v| k.ramka_aktywna = v),
            "okna.ramka_nieaktywna" => kolor(&wartosc).map(|v| k.ramka_nieaktywna = v),
            "okna.pasek_tytulu" => kolor(&wartosc).map(|v| k.pasek_tytulu = v),
            "okna.tekst_tytulu" => kolor(&wartosc).map(|v| k.tekst_tytulu = v),
            "okna.ciemny_pasek_tytulu" => ciemny(&wartosc).map(|v| k.ciemny_pasek_tytulu = v),
            _ => Err(format!("nieznane ustawienie \"{klucz}\"")),
        };
        if let Err(e) = wynik {
            bledy.push(format!("Linia {nr} ({klucz}): {e}"));
        }
    }
    (k, bledy)
}

fn liczba(w: &str, max: u32) -> Result<u32, String> {
    w.parse::<u32>()
        .map(|v| v.min(max))
        .map_err(|_| format!("\"{w}\" to nie jest liczba"))
}

/// Zmienia (albo dopisuje) podane ustawienia w pliku, zachowując resztę i komentarze.
pub fn zapisz(zmiany: &[(&str, String)]) -> std::io::Result<()> {
    let sciezka = sciezka_pliku();
    let tekst = std::fs::read_to_string(&sciezka).unwrap_or_else(|_| DOMYSLNY_PLIK.to_string());
    std::fs::write(&sciezka, podmien(&tekst, zmiany))
}

pub fn podmien(tekst: &str, zmiany: &[(&str, String)]) -> String {
    let mut linie: Vec<String> = tekst.lines().map(String::from).collect();
    for (klucz, wartosc) in zmiany {
        let nowa = format!("{klucz} = {wartosc}");
        let pasuje = |l: &String| {
            l.split_once('=')
                .is_some_and(|(k, _)| !l.trim_start().starts_with('#') && k.trim().eq_ignore_ascii_case(klucz))
        };
        match linie.iter_mut().find(|l| pasuje(l)) {
            Some(l) => *l = nowa,
            None => linie.push(nowa),
        }
    }
    let mut wynik = linie.join("\n");
    wynik.push('\n');
    wynik
}

/// "#RRGGBB" / "#RRGGBBAA" w zapisie do pliku.
pub fn hex_rgb(r: u8, g: u8, b: u8) -> String {
    format!("#{r:02X}{g:02X}{b:02X}")
}

pub fn hex_rgba((r, g, b, a): (u8, u8, u8, u8)) -> String {
    format!("#{r:02X}{g:02X}{b:02X}{a:02X}")
}

fn tryb_paska(w: &str) -> Result<TrybPaska, String> {
    Ok(match w {
        "nie_zmieniaj" => TrybPaska::NieZmieniaj,
        "kolor" => TrybPaska::Kolor,
        "przezroczysty" => TrybPaska::Przezroczysty,
        "rozmycie" => TrybPaska::Rozmycie,
        "akryl" => TrybPaska::Akryl,
        _ => return Err(format!("nieznany tryb \"{w}\"")),
    })
}

fn rogi(w: &str) -> Result<Rogi, String> {
    Ok(match w {
        "nie_zmieniaj" => Rogi::NieZmieniaj,
        "domyslne" => Rogi::Domyslne,
        "proste" => Rogi::Proste,
        "zaokraglone" => Rogi::Zaokraglone,
        "male" => Rogi::Male,
        _ => return Err(format!("nieznana wartość \"{w}\"")),
    })
}

fn ciemny(w: &str) -> Result<Ciemny, String> {
    Ok(match w {
        "nie_zmieniaj" => Ciemny::NieZmieniaj,
        "tak" => Ciemny::Tak,
        "nie" => Ciemny::Nie,
        _ => return Err(format!("nieznana wartość \"{w}\"")),
    })
}

fn kolor(w: &str) -> Result<Kolor, String> {
    Ok(match w {
        "nie_zmieniaj" => Kolor::NieZmieniaj,
        "domyslny" => Kolor::Domyslny,
        "brak" => Kolor::Brak,
        _ => {
            let b = hex(w, 3)?;
            Kolor::Rgb(b[0], b[1], b[2])
        }
    })
}

fn kolor_rgba(w: &str) -> Result<(u8, u8, u8, u8), String> {
    let b = hex(w, 4).or_else(|_| hex(w, 3).map(|mut v| {
        v.push(0xFF);
        v
    }))?;
    Ok((b[0], b[1], b[2], b[3]))
}

/// Parsuje "#RRGGBB" / "#RRGGBBAA" na `ile` bajtów.
fn hex(w: &str, ile: usize) -> Result<Vec<u8>, String> {
    let s = w.trim_start_matches('#');
    if s.len() != ile * 2 || !s.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(format!("zły kolor \"{w}\" (oczekiwano #{})", "RRGGBBAA".get(..ile * 2).unwrap_or("")));
    }
    (0..ile)
        .map(|i| u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).map_err(|e| e.to_string()))
        .collect()
}

#[cfg(test)]
mod testy {
    use super::*;

    #[test]
    fn domyslny_plik_parsuje_sie_bez_bledow() {
        let (k, bledy) = parsuj(DOMYSLNY_PLIK);
        assert!(bledy.is_empty(), "{bledy:?}");
        assert_eq!(k.pasek_tryb, TrybPaska::Akryl);
        assert_eq!(k.pasek_kolor, (0xFF, 0xFF, 0xFF, 0x26));
        assert_eq!((k.pasek_zaokraglenie, k.pasek_margines), (16, 4));
        assert_eq!(k.ramka_aktywna, Kolor::Rgb(0x4C, 0xC2, 0xFF));
        assert_eq!(k.ramka_nieaktywna, Kolor::Brak);
    }

    #[test]
    fn bledy_sa_zglaszane() {
        let (k, bledy) = parsuj("pasek.tryb = tęcza\nokna.ramka_aktywna = #12\nfoo = 1\nbez_rownasie");
        assert_eq!(bledy.len(), 4, "{bledy:?}");
        assert_eq!(k.pasek_tryb, TrybPaska::Akryl); // została wartość domyślna
    }

    #[test]
    fn komentarz_po_wartosci() {
        let (k, bledy) = parsuj("okna.rogi = proste   # jak w Win10\npasek.kolor = #00000000 # przezroczysty");
        assert!(bledy.is_empty(), "{bledy:?}");
        assert_eq!(k.okna_rogi, Rogi::Proste);
        assert_eq!(k.pasek_kolor, (0, 0, 0, 0));
    }

    #[test]
    fn zapis_podmienia_i_dopisuje() {
        let wyjscie = podmien(
            DOMYSLNY_PLIK,
            &[("pasek.kolor", hex_rgba((0, 0x78, 0xD4, 0x40))), ("nowy.klucz", "1".into())],
        );
        let (k, _) = parsuj(&wyjscie);
        assert_eq!(k.pasek_kolor, (0, 0x78, 0xD4, 0x40));
        assert_eq!(wyjscie.matches("pasek.kolor =").count(), 1);
        assert!(wyjscie.contains("# Kolor szkła")); // komentarze zostały
        assert!(wyjscie.ends_with("nowy.klucz = 1\n"));
    }

    #[test]
    fn kolor_bez_alfy_dla_paska() {
        let (k, bledy) = parsuj("pasek.kolor = #FF0000");
        assert!(bledy.is_empty());
        assert_eq!(k.pasek_kolor, (0xFF, 0, 0, 0xFF));
    }
}
