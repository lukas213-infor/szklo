# Szkło – mod wyglądu Windows 11 w Ruście

Mały program działający w tle (bez okna), który:

- **pasek zadań**: robi go przezroczystym, rozmytym albo akrylowym, z Twoim kolorem i kryciem
  (na wszystkich monitorach),
- **okna**: zmienia kształt rogów (proste / zaokrąglone / małe), kolor ramki aktywnego
  i nieaktywnego okna (albo ją ukrywa), kolor paska tytułu i jego tekstu, ciemny pasek tytułu,
- reaguje na nowe okna i zmianę aktywnego okna,
- po wyłączeniu przywraca systemowy wygląd.

Bez żadnych zewnętrznych bibliotek: funkcje Windows są zadeklarowane ręcznie w `src/ffi.rs`.

## 1. Instalacja Rusta (jednorazowo)

1. Zainstaluj **Visual Studio Build Tools**: https://visualstudio.microsoft.com/visual-cpp-build-tools/
   i w instalatorze zaznacz **„Programowanie aplikacji klasycznych w języku C++”**
   („Desktop development with C++”). Rust potrzebuje z tego linkera.
2. Pobierz i uruchom **rustup-init.exe** z https://rustup.rs, a potem wybierz opcję domyślną (1).
3. Otwórz **nowe** okno terminala i sprawdź: `cargo --version`

## 2. Budowanie

W folderze `szklo` (tam, gdzie jest `Cargo.toml`):

```
cargo build --release
```

Gotowy program pojawi się w `target\release\szklo.exe`.

## 3. Uruchamianie

Kliknij dwukrotnie `szklo.exe`. Pojawi się powiadomienie „Szkło działa”, a obok zegara
ikona moda (czasem schowana pod strzałką **^**). Kliknij ją, żeby otworzyć menu:

- **Styl paska**: Liquid glass (szkło), Rozmycie, Całkiem przezroczysty, Pełny kolor, Systemowy
- **Kolor szkła**: 10 gotowych kolorów albo **Własny kolor…** z pełną paletą.
  Kolor zabarwia też ramkę aktywnego okna.
- **Zabarwienie szkła**: od prawie bezbarwnego do mocno zabarwionego
- **Kształt paska**: prosty, lekko zaokrąglony, pływający albo „pigułka”
- **Wyłącz moda**

Zmiany z menu działają od razu i same zapisują się w pliku **`szklo.conf`** obok `.exe`.
Domyślnie jest białe szkło (liquid glass), pływający pasek z zaokrąglonymi rogami
i zaokrąglone okna.

| Skrót | Działanie |
|---|---|
| **Ctrl + Alt + Shift + R** | przeładuj `szklo.conf` po zmianach |
| **Ctrl + Alt + Shift + Q** | wyłącz moda i przywróć wygląd systemu |

## 4. Ustawienia (`szklo.conf`)

```ini
pasek.tryb = akryl            # akryl (liquid glass) | rozmycie | przezroczysty | kolor | nie_zmieniaj
pasek.kolor = #FFFFFF26       # #RRGGBBAA, AA = krycie zabarwienia
pasek.zaokraglenie = 16       # promień rogów paska w px, 0 = proste
pasek.margines = 4            # odstęp od krawędzi ekranu w px, 0 = przyklejony
odswiezanie_ms = 100

okna.rogi = zaokraglone       # nie_zmieniaj | domyslne | proste | zaokraglone | male
okna.ramka_aktywna = #4CC2FF  # nie_zmieniaj | domyslny | brak | #RRGGBB
okna.ramka_nieaktywna = brak
okna.pasek_tytulu = nie_zmieniaj
okna.tekst_tytulu = nie_zmieniaj
okna.ciemny_pasek_tytulu = nie_zmieniaj   # nie_zmieniaj | tak | nie
```

Przykłady:
- całkowicie przezroczysty pasek: `pasek.tryb = przezroczysty` i `pasek.kolor = #00000000`
- „ostre” okna jak w Windows 10: `okna.rogi = proste`
- różowa ramka aktywnego okna: `okna.ramka_aktywna = #FF4FA3`

## 5. Uruchamianie razem z Windowsem

Wciśnij **Win + R**, wpisz `shell:startup` i wrzuć do otwartego folderu **skrót** do `szklo.exe`.

## Ograniczenia, które warto znać

- **Okna uruchomione jako administrator** (np. Menedżer zadań) nie zmienią wyglądu, dopóki
  `szklo.exe` też nie zostanie uruchomiony jako administrator.
- Aplikacje rysujące własny pasek tytułu (Chrome, Edge, VS Code, Discord, Spotify) ignorują
  `pasek_tytulu` i `tekst_tytulu`. Ramka i rogi zwykle działają.
- Explorer czasem nadpisuje efekt paska (np. przy otwieraniu Startu), dlatego mod odnawia go
  co `odswiezanie_ms`. Krótkie mignięcie jest normalne.
- Na nowszych buildach Windows 11 nad efektem może zostać cienka linia na górze paska albo
  część systemowego tła. Usunięcie jej wymaga wstrzyknięcia kodu do Explorera (patrz niżej).
- Rogi paska są przycinane regionem okna, więc przy dużym powiększeniu widać lekkie „schodki”
  na łukach (to samo ma RoundedTB). Wygładzenie wymagałoby wstrzyknięcia kodu do Explorera.
- Jeśli po wyłączeniu pasek wygląda dziwnie, zrestartuj Eksplorator Windows w Menedżerze zadań.

## Struktura kodu

| Plik | Co robi |
|---|---|
| `src/main.rs` | start, pętla komunikatów, skróty klawiszowe, reakcja na zdarzenia okien |
| `src/pasek.rs` | efekt paska zadań (`SetWindowCompositionAttribute`) |
| `src/okna.rs` | rogi, ramki i paski tytułu okien (`DwmSetWindowAttribute`) |
| `src/config.rs` | wczytywanie i sprawdzanie `szklo.conf` (+ testy: `cargo test`) |
| `src/ffi.rs` | ręczne deklaracje funkcji i stałych Win32 |

## Co dalej (etap 2)

Głębsze zmiany paska i menu Start, takie jak ukrywanie przycisków, przesuwanie elementów,
zmiana wyglądu samego menu Start czy usunięcie linii nad paskiem, wymagają **DLL wstrzykniętej
do `explorer.exe` / `StartMenuExperienceHost.exe`**, która modyfikuje drzewo XAML.
Tak działają Windhawk i TranslucentTB. Da się to napisać w Ruście, ale to osobny, trudniejszy projekt.
