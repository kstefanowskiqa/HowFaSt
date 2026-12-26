# DEVLOG — HowFaSt (How Fast and Steady)

* **Licencja:** MIT
* **Repozytorium:** `github.com/kstefanowskiqa/HowFaSt`
* **Aktualna faza:** Faza 5 — Wydanie `v0.2.0`
* **Wersja:** `v0.2.0`

| Data | Wpis | Faza | Status / Decyzja |
| :--- | :--- | :--- | :--- |
| 2026-12-15 | **#001** | Faza 0: Inicjalizacja | Uruchomienie projektu i rozpoczęcie konsultacji architektonicznych. |
| 2026-12-15 | **#002** | Faza 0: Zakres MVP | Zatwierdzono nazwę `HowFaSt`, licencję MIT, lekki standard repozytorium, desktop Tauri + React/TS oraz zakres MVP (prędkość, Bufferbloat, mikro-telemetria). |
| 2026-12-15 | **#003** | Faza 1: Silnik i Styl UI | Zatwierdzono natywny silnik w Ruście (Tauri v2), oba protokoły w MVP (LibreSpeed + M-Lab NDT7) oraz estetykę *Precision Instrument* (bez efektów AI slop i neonów). |
| 2026-12-15 | **#004** | Faza 2: Start Środowiska | Zatwierdzono dwa motywy (OLED Dark i White-Beige Light) oraz inicjalizację szkieletu Tauri v2 i zależności silnika. |
| 2026-12-15 | **#005** | Faza 2: PoC Silnika | Utworzenie modułów silnika (`mod`, `grading`, `bufferbloat`, `ndt7`, `librespeed`) oraz runnera CLI. |
| 2026-12-15 | **#006** | Faza 2: Weryfikacja PoC | Zaliczone: `cargo test` (2/2 OK). NDT7: 900.29 / 453.44 Mbps (+10.8 / +2.2 ms bloat, Grade A). LibreSpeed: 771.61 / 176.85 Mbps (+11.6 / +2.5 ms bloat, Grade A). |
| 2026-12-15 | **#007** | Faza 3: Mostek Tauri i UI | Wdrożenie czystego CSS (OLED / BEIGE), korekt silnika (4 MiB UL, wybór serwerów, `ABORT`), mostka Tauri, dwóch wykresów Canvas HiDPI i eksportu raportu (Tekst/JSON). |
| 2026-12-15 | **#008** | Faza 3: Optymalizacja płynności | Podbicie samplera throughputu w Ruście do 20 Hz (50 ms), przejście na bufor `useRef` (zero przerenderowań Reacta), pętla `requestAnimationFrame` 60-144 Hz z cache Canvas/CSS, krzywymi Bézier i płynnym skalowaniem osi Y. |
| 2026-12-15 | **#009** | Faza 4: Release v0.1.0 | Finalizacja `README.md`, `.gitignore`, inicjalizacja historii Git (tag `v0.1.0`) oraz budowa wydania release (`npm run tauri build`). |
| 2026-12-15 | **#010** | Faza 4: Weryfikacja Buildu | Zaliczone: `cargo test` (2/2), `tsc` i `tauri build` bez błędów. Wygenerowano instalatory NSIS (2.00 MB) oraz MSI (3.51 MB). |
| 2026-12-15 | **#011** | Faza 4: Publikacja GitHub | Zakończono: Wypchnięto `main` i tag `v0.1.0` do `kstefanowskiqa/HowFaSt`; opublikowano Release `v0.1.0`. |
| 2026-12-15 | **#012** | Faza 5: Planowanie v0.2.0 | Konsultacja zakresu `v0.2.0` (SQLite, diagnostyka połączenia, Custom URL, oprawa GitHub). |
| 2026-12-15 | **#013** | Faza 5: Roadmapa v0.2.0 | Zatwierdzono kolejność prac `v0.2.0`: Porządki + Custom URL + CI -> Diagnostyka sieci -> SQLite + Historia + trend Canvas -> Ikona, screeny i Release. |
| 2026-12-26 | **#014** | Faza 5 (Etap 5.1) | Zaliczone: Zmiana `identifier` na `dev.howfast.client`, dodanie Custom LibreSpeed URL w UI oraz konfiguracja GitHub Actions CI. |
| 2026-12-26 | **#015** | Faza 5 (Etap 5.2) | Zaliczone: Moduł `netinfo.rs` (aktywny interfejs Windows, prędkość linku, DNS lookup, ISP/ASN), pasek `NetworkStrip` z Privacy Mode oraz kontekst sieci w raportach Tekst/JSON. |
| 2026-12-26 | **#016** | Faza 5 (Etap 5.3) | Zaliczone: SQLite (`rusqlite` bundled, 7/7 testów), automatyczny zapis wyników, widok `LIVE | HISTORY`, dwuosiowy wykres trendu Canvas oraz eksport/kopiowanie CSV. |
| 2026-12-26 | **#017** | Faza 5 (Etap 5.4) | Zaliczone: Minimalistyczna ikona *Precision Instrument*, naprawa synchronizacji motywów `OLED` / `BEIGE` z Canvasem (`useLayoutEffect`) oraz pełny przegląd QA. |
| 2026-12-26 | **#018** | Faza 5 (Etap 5.5) | Finalizacja `README.md` (badge CI + screeny), podbicie wersji na `0.2.0`, budowa wydania release (`npm run tauri build`), sumy SHA-256 i tag `v0.2.0`. |
| 2026-12-26 | **#021** | Faza 6 (Etap 6.0) | Przebudowa `README.md` do standardu inżynierskiego: Hero z ikoną, badge `flat-square` w palecie UI, tabela silników, metodologia pomiarów, transparentna sekcja prywatności oraz roadmapa `v0.3.0`. |
