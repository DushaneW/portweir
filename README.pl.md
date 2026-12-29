# Portweir

[English](README.md) · [Profile](#wybierz-profil) · [Instalacja](#instalacja) · [Dobór limitów](#dobór-limitów) · [Blokowanie](#włącz-blokowanie) · [Wycofanie zmian](#wycofanie-zmian) · [Wyniki testów](TESTING.md)

**Limity ruchu dla serwerów gier, sklepów i API na Linuksie.** Portweir zamienia plik TOML w reguły nftables. Jądro filtruje ruch także po zakończeniu pracy programu. Zacznij od obserwacji, żeby zobaczyć, które limity objęłyby Twoich użytkowników.

![Portweir · UDP 27015, TCP 443, FiveM, Minecraft](docs/dashboard.png)

*Dane przykładowe · [Widok mobilny](docs/mobile.png) · [Lokalny podgląd interaktywny](monitor/index.html)*

Po pobraniu projektu otwórz plik `monitor/index.html` w przeglądarce. Kliknij **UDP 27015**, żeby wyświetlić historię tego portu. Wskaż czerwony słupek, żeby odczytać tempo przekroczeń. Panel zainstalowany na serwerze korzysta z rzeczywistych liczników nftables.

## Wybierz profil

| Usługa | Przykładowe porty | Plik startowy | Co zmierzyć |
| --- | --- | --- | --- |
| [Sklep](#sklep) | TCP 80, 443 | [web.toml](examples/web.toml) + NGINX | Zakupy, logowanie i powiadomienia z bramki płatniczej |
| [Strona lub WordPress](#strony-www) | TCP 80, 443 | [web.toml](examples/web.toml) | Pierwsze otwarcie strony, multimedia i przesyłanie plików |
| [API HTTPS](#api) | TCP 443 | [api.toml](examples/api.toml) | Serie zapytań, ponowienia i długie operacje |
| [FiveM](#fivem) | TCP + UDP 30120 | [fivem.toml](examples/fivem.toml) | Wejścia, ponowne połączenia i pełny serwer |
| [CS2](#cs2) | UDP 27015 | [cs2.toml](examples/cs2.toml) | Pełny mecz i zmiana mapy |
| [Minecraft Java](#minecraft) | TCP 25565 | [minecraft-java.toml](examples/minecraft-java.toml) | Logowania i gracze za wspólnym adresem IP |
| [Minecraft Bedrock](#minecraft) | UDP 19132, 19133 | [minecraft-bedrock.toml](examples/minecraft-bedrock.toml) | Sesje IPv4 i IPv6 |
| [VPS z kilkoma usługami](#wiele-usług) | Ruch do hosta | [host.toml](examples/host.toml) lub [all.toml](examples/all.toml) | SSH, odpowiedzi DNS i każda usługa publiczna |

> [!IMPORTANT]
> Sprawdź porty swojego serwera. Profile ograniczają ruch do lokalnych usług. Nie otwierają portów, nie uwierzytelniają graczy i nie zastępują zapory. Liczby są przykładowe. Przy wysyceniu łącza potrzebna jest filtracja u operatora.

## Instalacja

**Wymagania** — Linux z nftables w `/usr/sbin/nft`, aktualny stabilny Rust i uprawnienia do zarządzania siecią hosta. Instalator usług wymaga też systemd oraz Pythona 3.10+ z SQLite. Potrzebujesz dostępu do konfiguracji zapory hosta. Panel, NGINX i XDP są opcjonalne.

### 1. Sprawdź host

Uruchom polecenia w głównym katalogu projektu. W Debianie lub Ubuntu brakujące pakiety systemowe zainstalujesz przez `sudo apt install nftables iproute2 python3`. Rust zainstaluj osobno przez [rustup](https://rustup.rs/). Kompiluj jako zwykły użytkownik.

```sh
sudo ss -lntup
sudo /usr/sbin/nft --version
cargo build --release --locked
```

Sprawdź adres, port i protokół każdej usługi. Ruch do kontenera może przechodzić przez łańcuch przekazywania. Zanim uznasz konfigurację za skuteczną, wykonaj zwykłe połączenie z zewnątrz i zobacz, czy rosną właściwe liczniki.

### 2. Wybierz jeden plik

Przykład dotyczy FiveM. Dla innej usługi zmień pierwszą linię. Edytuj kopię, obejrzyj wygenerowane reguły i sprawdź je w jądrze. Te polecenia nie instalują reguł.

```sh
profile=examples/fivem.toml
cp -i "$profile" host.toml
nano host.toml
./target/release/portweir summary host.toml
./target/release/portweir render host.toml
sudo ./target/release/portweir check host.toml
```

Polecenie \`summary\` działa lokalnie bez uprawnień administratora. Pokazuje kolejność reguł, limity pakietów i bajtów oraz ostrzega o regułach ogólnych. Z list adresów podaje tylko ich liczebność. Do sprawdzenia reguł w jądrze użyj \`check\`.

Przed instalacją sprawdź wszystkie profile i porównaj swoją konfigurację z przykładem FiveM. Ostatnie polecenie pokazuje regułę dla portu gry. Te trzy operacje działają bez uprawnień administratora i nie zmieniają zapory.

```sh
./target/release/portweir validate examples/*.toml
./target/release/portweir diff examples/fivem.toml host.toml
./target/release/portweir lookup host.toml udp 30120
```

Przy pierwszej instalacji możesz wybrać profil poleceniem `sudo sh deploy/install.sh target/release/portweir host.toml`. Instalator zachowuje istniejący plik `/etc/portweir/host.toml`.

### 3. Uruchom obserwację

Poniższe kroki dotyczą pierwszej instalacji. Instalator zapisze profil zbiorczy, jeśli nie ma jeszcze konfiguracji. **Przed uruchomieniem usługi** podmień go na sprawdzony plik. Jeśli Portweir już działa, wykonaj kopię ustawień i skorzystaj z procedury przeładowania poniżej.

```sh
sudo sh deploy/install.sh
sudo install -m 0640 host.toml /etc/portweir/host.toml
printf 'FLAGS=\n' | sudo tee /etc/portweir/mode
sudo systemctl enable --now portweir portweir-collect portweir-panel
sudo /usr/local/bin/portweir status
```

Otwórz [panel](http://127.0.0.1:9187) lokalnie. Jeśli używasz VPS-a, uruchom poniższe polecenie na swoim komputerze, wpisz własny login i adres serwera, a następnie zostaw terminal otwarty. Nie wystawiaj portu 9187 publicznie.

```sh
ssh -N -L 9187:127.0.0.1:9187 user@server
```

**Observe** liczy przekroczenia. **Enforce** odrzuca nadmiarowy ruch. Tryb hosta steruje wyłącznie nftables. NGINX i XDP skonfiguruj osobno. Jeśli potrzebujesz tylko CLI, zobacz [tryb samodzielny](docs/operations.md#standalone-cli).

## HTTP i HTTPS

Profil WWW liczy pakiety TCP SYN, także ponowienia. Jedno połączenie może obsłużyć wiele żądań HTTP. Do ograniczania żądań użyj [szablonu NGINX](nginx/portweir.conf). Przykładowa aplikacja działa pod adresem `127.0.0.1:8080`.

1. Zmień wszystkie wystąpienia `example.org`, obie ścieżki certyfikatu i adresy aplikacji. Port aplikacji pozostaw prywatny. Jeśli masz już konfigurację witryny, przenieś do niej potrzebne dyrektywy. Zachowaj istniejące reguły PHP-FPM, plików statycznych i tras aplikacji.
2. Zdefiniuj strefy współdzielone raz w bloku `http {}`. Limity żądań wstaw do właściwych bloków `location`. Szablon przekierowuje HTTP na HTTPS. Limity żądań działają w bloku serwera TLS.
3. **Szablon od razu blokuje nadmiarowy ruch.** Na czas obserwacji wstaw dwie poniższe linie do bloku `server {}` z TLS przed przeładowaniem. Limity żądań i połączeń zaczną działać próbnie. Ograniczenie rozmiaru danych i czasy oczekiwania pozostaną aktywne.

```nginx
limit_req_dry_run on;
limit_conn_dry_run on;
```

4. Sprawdź konfigurację i przeładuj ją. Przejrzyj dziennik błędów podczas normalnego użytkowania. Dopiero po sprawdzeniu najważniejszych operacji usuń dyrektywy trybu próbnego i powtórz kontrolę.

```sh
sudo nginx -t && sudo systemctl reload nginx
sudo tail -n 60 /var/log/nginx/error.log
```

| Trasa w szablonie | Na adres IP | Zapas na serię | Limit wspólny |
| --- | ---: | ---: | ---: |
| `/login`, `/signin`, `/password-reset` i warianty z `/api/` | 10/min | 4 | 1 500/s |
| Pozostałe trasy `/api/` | 12/s | 24 | 1 500/s |
| Pozostałe żądania pod `/` | 30/s | 60 | 1 500/s |

Strefa `pw_origin` obejmuje wszystkie te trasy. Za CDN skonfiguruj [zaufane adresy proxy](https://nginx.org/en/docs/http/ngx_http_realip_module.html) według danych dostawcy przed użyciem limitów IP. Zapora hosta nadal widzi adres łączącego się proxy. Osobno sprawdź [tempo żądań](https://nginx.org/en/docs/http/ngx_http_limit_req_module.html) oraz [równoczesne żądania](https://nginx.org/en/docs/http/ngx_http_limit_conn_module.html).

### Sklep

Użyj `examples/web.toml`. Galeria produktu, kasa i powiadomienia z bramki płatniczej generują różny ruch. Poniższe rozszerzenie szablonu przydziela koszykowi i kasie wspólny, osobny limit na adres IP. Zakłada lokalną aplikację za reverse proxy z trasami `/cart` i `/checkout`. Dopasuj je do faktycznych adresów, wersji językowych i tras API.

**W bloku `http {}`**, obok istniejących stref

```nginx
limit_req_zone $binary_remote_addr zone=pw_cart:5m rate=8r/s;
```

**W bloku TLS `server {}`**, przed ogólną regułą dla strony

```nginx
location ~* ^/(cart|checkout)/?$ {
    limit_req zone=pw_origin burst=500 nodelay;
    limit_req zone=pw_cart burst=16 nodelay;
    proxy_pass http://127.0.0.1:8080;
}
```

- **WooCommerce lub inny CMS** — Sprawdź rzeczywiste ścieżki w logach dostępu. Przy PHP-FPM zachowaj istniejący mechanizm obsługi PHP. Ten przykład zakłada serwer aplikacji HTTP. Podstawowy szablon nie obejmuje automatycznie `/wp-login.php` limitem logowania.
- **Płatności** — Oddziel powiadomienia operatora od limitu logowania klientów. W aplikacji weryfikuj podpis operatora i obsługuj powtarzające się powiadomienia. W środowisku testowym operatora sprawdź, czy jedna wpłata zmienia stan zamówienia dokładnie raz.
- **Test zakupów** — Otwórz produkt, dodaj dwa artykuły, zmień ilości, zaloguj się, użyj kuponu i złóż testowe zamówienie. Przed włączeniem blokowania porównaj odpowiedzi HTTP 429 oraz błędy finalizacji z normalnym szczytem sprzedaży.

### Strony WWW

Zacznij od `examples/web.toml`. Dla strony statycznej zachowaj `root` i `try_files` w obecnej konfiguracji NGINX. Dla WordPressa sprawdź stronę bez pamięci podręcznej, logowanie, automatyczny zapis edytora i typowe przesłanie zdjęcia. Przykładowe `client_max_body_size 4m` dotyczy całego żądania. HTTP 413 wskazuje na limit rozmiaru. Ustaw go osobno dla trasy przesyłania plików i w samej aplikacji. Jeśli witryna używa HTTP/3, jej port UDP wymaga oddzielnej reguły.

### API

Użyj `examples/api.toml` dla publicznego HTTPS na 443. Jeśli API jest pod `/v1/` zamiast `/api/`, dopasuj blok NGINX. Zachowaj w nim wspólny limit serwera aplikacji. Limity kont i kluczy API ustawiaj w aplikacji. Wielu klientów za wspólną bramą może mieć jeden widoczny adres. Sprawdź synchronizację, żądanie zbiorcze, odświeżenie tokenu i najdłuższą obsługiwaną operację. Szablon przewiduje 30 sekund oczekiwania między odczytami z aplikacji. Streaming i WebSocket wymagają osobnej konfiguracji proxy.

## Serwery gier

Profile dopasowują port docelowy i protokół. Nie analizują treści komunikatów gry. Liczby potraktuj jako punkt wyjścia do obserwacji. Decydują ustawienia Twojego serwera.

| Profil | Port | Na IP / s | Zapas IP | Łącznie / s | Zapas łączny | Dodatkowe limity |
| --- | --- | ---: | ---: | ---: | ---: | --- |
| FiveM | TCP 30120 | 25 | 50 | 1 000 | 2 000 | 120 połączeń / IP |
| FiveM | UDP 30120 | 500 | 1 000 | 30 000 | 60 000 | 20 MB/s |
| CS2 | UDP 27015 | 300 | 600 | 25 000 | 50 000 | 16 MB/s |
| Java | TCP 25565 | 8 | 16 | 500 | 1 000 | 40 połączeń / IP |
| Bedrock | UDP 19132 / 19133 | 300 | 600 | 20 000 | 40 000 | 12 MB/s na port |

### FiveM

1. Otwórz `server.cfg` i porównaj `endpoint_add_tcp` oraz `endpoint_add_udp` z plikiem [fivem.toml](examples/fivem.toml). Jeżeli oba nasłuchują na 30125, zmień **obie** wartości portu na 30125. Jeśli się różnią, ustaw każdą osobno. [Dokumentacja Cfx.re](https://docs.fivem.net/docs/server-manual/server-commands/)
2. Sprawdź pierwsze wejście, pobranie zasobów, ponowne połączenie i aktywną sesję. Obserwuj oba wiersze. Gdy przy zwykłym powrocie rośnie `connections_ip`, sprawdź liczbę jednoczesnych połączeń TCP. Dla UDP podczas gry porównaj osobno `ip`, `total` i `bandwidth`.
3. Jeżeli używasz proxy lub osobnego hosta plików, sprawdź porty na każdej maszynie. Dostęp do txAdmin ogranicz do sieci administracyjnej. Profil gry obejmuje tylko wpisane porty.

### CS2

Użyj [cs2.toml](examples/cs2.toml) dla instancji na UDP 27015. Porównaj port startowy z wynikiem `ss`. Dla drugiej instancji na 27016 skopiuj cały blok `[[service]]` w tym samym pliku i zmień port kopii. Oddzielnie sprawdź pozostałe porty. [Dokumentacja portów Steam](https://help.steampowered.com/en/faqs/view/2EA8-4D75-DA21-31EB)

```toml
[[service]]
protocol = "udp"
port = 27015
per_ip = 300
burst = 600
total = 25000
total_burst = 50000
bandwidth = { bytes_per_second = 16000000, burst_bytes = 4000000 }
adaptive = true
```

Porównaj rozgrzewkę, pełny mecz i załadowanie następnej mapy. Jeżeli tylko przy zmianie mapy pojawia się krótkie przekroczenie na adres, sprawdź większy `burst` w obserwacji. Jeśli `bandwidth` rośnie przez cały mecz, zmierz liczbę bajtów przychodzących i skoryguj limit bajtów. Dwa porty mają dwa oddzielne limity. Uwzględnij oba przy planowaniu wydajności hosta.

### Minecraft

- **Java** — Dopasuj [profil TCP](examples/minecraft-java.toml) do `server-port` w [server.properties](https://docs.papermc.io/paper/reference/server-properties/). Sprawdź zwykłe logowanie i grupę graczy z jednej sieci. Dla Velocity lub innego proxy ustaw limity klientów na porcie publicznym. Sprawdź, jaki adres widzi serwer gry.
- **Bedrock** — Dopasuj [profil UDP](examples/minecraft-bedrock.toml) do `server-port` i `server-portv6` w [ustawieniach Bedrock](https://learn.microsoft.com/en-us/minecraft/creator/documents/bedrockserver/server-properties?view=minecraft-bedrock-stable). Każda reguła obejmuje obie rodziny adresów. Zostaw jeden blok na każdy odrębny port. Zbiorczy profil gier zawiera tylko 19132. Dodaj 19133, jeśli jest używany.

## Wiele usług

**Przykład — sklep, FiveM i CS2 na jednym VPS-ie.** Złóż jedną konfigurację. Te trzy pliki zawierają wyłącznie bloki usług. Zachowaj odstęp między plikami. Każde zastosowanie profilu zastępuje wcześniejszą tabelę Portweir, więc oddzielne wywołania nie sumują reguł.

```sh
(
  for file in examples/web.toml examples/fivem.toml examples/cs2.toml; do
    cat "$file" || exit 1
    printf '\n'
  done
) > combined.toml && sudo ./target/release/portweir check combined.toml
```

Podczas instalacji użyj sprawdzonego `combined.toml` zamiast `host.toml`. Sklep i API na tym samym TCP 443 potrzebują tylko jednego bloku TCP. Rozdziel trasy HTTP w NGINX. Nie łącz bez zmian `web.toml` z `api.toml`.

Dla reguł całego hosta zacznij od [host.toml](examples/host.toml) lub [all.toml](examples/all.toml). Umieść `trusted` i `blocked` przed pierwszym `[[service]]`. Podawaj dokładne adresy IP. Adres zaufany omija wszystkie reguły Portweir na hoście. Blokada adresu obejmuje cały ruch od tego źródła do hosta poza interfejsem zwrotnym. Przed włączeniem blokowania sprawdź dostęp administracyjny.

Port wpisany wprost ma pierwszeństwo przed `all = true`. Reguła ogólna obejmuje pozostałe porty, w tym SSH dla TCP i odpowiedzi na zapytania lokalnych klientów UDP. Nie wyznacza łącznego limitu dla wszystkich usług.

## Dobór limitów

Zacznij od najbardziej ruchliwego okresu typowej pracy. Dla sklepu uwzględnij rozpoczęcie promocji, dla gry pełny serwer. Razem z licznikami zapisuj jakość działania usługi. Zmień jeden parametr, przeładuj w obserwacji i porównaj podobny okres. Ponowne zastosowanie reguł zeruje liczniki.

| Parametr | Znaczenie | Licznik |
| --- | --- | --- |
| `per_ip` / `burst` | Pakiety na sekundę i zapas na krótką serię dla jednego adresu | `ip`, `ip6` |
| `total` / `total_burst` | Wspólne tempo i zapas dla jednej reguły, łącznie IPv4 i IPv6 | `total` |
| `connections` | Jednoczesne połączenia TCP na adres | `connections_ip`, `connections_ip6` |
| `bandwidth` | Bajty UDP na sekundę i zapas w bajtach dla całej usługi | `bandwidth` |
| `bandwidth_per_ip` | Bajty UDP na sekundę i zapas dla jednego adresu | `source_bytes_ip`, `source_bytes_ip6` |
| `adaptive` | Dodatkowy limit na adres przy długotrwałym obciążeniu | `pressure_ip`, `pressure_ip6` |

**Przykład obliczeń.** Jeśli normalny szczyt wynosi 8 000 pakietów UDP/s i wybierasz 25% marginesu, w obserwacji sprawdź `total = 10000`. Zapas równy dwóm sekundom tego ruchu daje `total_burst = 20000`. Sprawdź, czy aplikacja rzeczywiście obsłuży takie tempo. Dla limitu bajtów 80 Mbit/s podzielone przez osiem daje 10 000 000 bajtów/s. Pozostaw miejsce dla innych usług. Sam licznik pakietów nie mierzy przepustowości łącza.

Gdy `adaptive` jest włączone, dodatkowy licznik uzupełnia się w tempie około 80% wspólnego limitu przy tym samym zapasie. Po jego wyczerpaniu przez dziesięć sekund od ostatniego wyzwolenia działa dodatkowy limit na adres z połową tempa i zapasu. Zobacz [kolejność reguł](docs/operations.md#rule-selection) i [ograniczenia pamięci](docs/operations.md#budgeting).

## Włącz blokowanie

Zostaw otwartą drugą sesję administracyjną i dostęp do konsoli operatora. Sprawdź faktycznie zainstalowany plik, następnie zapisz kopię konfiguracji z obserwacji. Nie publikuj kopii.

```sh
sudo /usr/local/bin/portweir check /etc/portweir/host.toml --enforce &&
sudo cp -i /etc/portweir/host.toml /etc/portweir/host.toml.observed &&
printf 'FLAGS=--enforce\n' | sudo tee /etc/portweir/mode &&
sudo systemctl reload portweir
sudo /usr/local/bin/portweir status
```

Potwierdź tryb i powtórz normalne operacje w aplikacji. Przy kolejnych zmianach użyj `sudoedit /etc/portweir/host.toml`, sprawdź plik i przeładuj usługę. Jeśli przeładowanie się nie uda, sprawdź aktywne reguły, zanim uznasz zmianę za wdrożoną.

## Wycofanie zmian

**Powrót do obserwacji** z dalszym pomiarem nowego ruchu.

```sh
printf 'FLAGS=\n' | sudo tee /etc/portweir/mode &&
sudo systemctl reload portweir
```

**Przywrócenie zapisanego profilu**, jeśli późniejsza edycja sprawiła problemy. Najpierw sprawdź kopię.

```sh
sudo /usr/local/bin/portweir check /etc/portweir/host.toml.observed &&
sudo cp /etc/portweir/host.toml.observed /etc/portweir/host.toml &&
printf 'FLAGS=\n' | sudo tee /etc/portweir/mode &&
sudo systemctl reload portweir
```

**Usunięcie reguł hosta** następuje po zatrzymaniu usługi. Przy instalacji wyłącznie CLI użyj `sudo /usr/local/bin/portweir remove`. NGINX i XDP działają niezależnie. Przywróć poprzednią konfigurację NGINX i sprawdź ją przed przeładowaniem. Zatrzymaj działający na pierwszym planie program XDP, aby odpiąć filtr.

```sh
sudo systemctl disable --now portweir-panel portweir-collect portweir
```

## Rozwiązywanie problemów

| Objaw | Co sprawdzić |
| --- | --- |
| Port działa, liczniki stoją | Porównaj TCP i UDP, ruch lokalny i przekazywany, rzeczywisty port i listę zaufanych. Interfejs zwrotny jest wyłączony z pomiaru. |
| Dużo przekroczeń, zero odrzuceń | Sprawdź tryb obserwacji. Porównaj liczniki hosta z osobnymi logami NGINX i XDP. |
| Panel offline albo HTTP 503 | Sprawdź kolektor i ostatni pomiar. Panel oznacza dane starsze niż 20 sekund jako niedostępne. |
| Kilka osób trafia na ten sam limit | Sprawdź wspólny NAT, adresy proxy i konkretną usługę przed podniesieniem limitu całego serwera. |
| Program odrzuca profil | Sprawdź powtórzone pary protokół–port, dodatnie wartości i limity wspólne co najmniej równe limitom na IP. Maksymalnie 64 bloki usług. |

```sh
sudo systemctl status portweir portweir-collect portweir-panel --no-pager
sudo journalctl -u portweir -u portweir-collect -u portweir-panel -n 60 --no-pager
curl -fsS http://127.0.0.1:9187/api/status
curl -fsS http://127.0.0.1:9187/metrics
```

## Historia przekroczeń

Przełącz wykres między pkt/s i Mbit/s, żeby porównać liczbę pakietów z ich rozmiarem. Jeśli wielu graczy łączy się z jednego adresu, uwzględnij ich łączny ruch. Opcjonalny limit w bloku UDP `[[service]]` może wyglądać tak: `bandwidth_per_ip = { bytes_per_second = 250000, burst_bytes = 125000 }`. To przykład do obserwacji. Dobierz wartości na podstawie pomiarów.

Aby zapisać ostatnie dwie godziny dla CS2, uruchom na serwerze

```sh
sudo -u portweir python3 /usr/local/lib/portweir/export.py --hours 2 --service udp_27015 > cs2.csv
```

Domyślnie historia obejmuje 24 godziny. W usłudze `portweir-collect` ustaw `RETENTION_HOURS` od 1 do 168. Zwiększenie okresu nie przywróci usuniętych próbek.

Kliknij port lub wybierz protokół. **Limit history** grupuje kolejne pomiary z przekroczeniami dla danej usługi. Pokazuje przedziały czasu UTC, szczytowe tempo przekroczeń i liczbę odrzuconych pakietów. Kliknij **Export CSV**, aby porównać widoczne 5 lub 15 minut z logami aplikacji. W trybie obserwacji przekroczenia są rejestrowane bez odrzucania pakietów. Plik powstaje w przeglądarce.

## Alerty i metryki

Panel udostępnia liczniki Prometheusa pod `127.0.0.1:9187/metrics`. Użyj kolektora na tej samej maszynie. Porównuj przyrosty `portweir_limit_packets_total` według usługi i przyczyny. Przeładowanie reguł zeruje liczniki.

Alerty Discord są opcjonalne. W pliku `/etc/portweir/discord` umieść wyłącznie adres webhooka. Nie zapisuj go w Git, logach ani na zrzutach ekranu. Po uruchomieniu usługa może wysyłać na wybrany kanał tryb pracy i łączne tempo przekroczeń. Domyślny próg wynosi 100 pakietów/s, a odstęp między powiadomieniami to minimum pięć minut.

```sh
sudoedit /etc/portweir/discord
sudo chmod 0600 /etc/portweir/discord
sudo systemctl enable --now portweir-alerts
```

Aby wyłączyć wysyłkę, użyj `sudo systemctl disable --now portweir-alerts`. Jeśli alerty są aktywne, zrób to przed zatrzymaniem panelu.

## Opcjonalne XDP

Ta warstwa wymaga zgodnego interfejsu sieciowego Linuksa. Zainstaluj Clang, make, kompilator C, nagłówki Linuksa, libbpf-dev i libelf-dev. Ustal, na który interfejs trafia ruch publiczny. Przed uruchomieniem zmień `eth0` i przykładowe limity.

```sh
ip -br link
make -C xdp
sudo xdp/portweir-xdp xdp/filter.bpf.o eth0 observe tcp 30120 3000 udp 30120 60000
```

Przykład obserwuje oba porty logiczne FiveM. Każda trójka to protokół, port docelowy i liczba pakietów na stały przedział jednej sekundy. Zachowaj margines ponad limitem hosta. XDP działa przed NAT, widzi też ruch przekazywany i nie czyta zaufanych adresów z TOML. Porównaj liczniki w terminalu ze zwykłym ruchem, a następnie zatrzymaj program przez Ctrl+C. Aby włączyć odrzucanie, uruchom ponownie z `enforce` zamiast `observe`. Gdy natywne XDP nie jest dostępne, nftables może pracować samodzielnie.

## Dalsza dokumentacja

- [Panel, Prometheus i opcjonalne alerty Discord](docs/operations.md#local-dashboard)
- [Instalacja XDP i wybór interfejsu](docs/operations.md#xdp)
- [Wyniki testów i sposób ich powtórzenia](TESTING.md)
- [Apache 2.0](LICENSE) · [BPF program GPL-2.0-only](xdp/COPYING)
