<a href="https://www.buymeacoffee.com/michalsara" target="_blank"><img src="https://cdn.buymeacoffee.com/buttons/v2/default-red.png" alt="Buy Me A Coffee" width="217" height="60"></a>

<p align="center">
  <img src="assets/logo.png" alt="Logo Term Hold'em" width="608">
</p>

[English](README.md) | **Česky**

# Term Hold'em

No-limit Texas Hold'em v terminálu: ty proti pěti počítačovým soupeřům, každý s vlastní povahou. Hra je napsaná v Rustu nad knihovnou [Ratatui](https://ratatui.rs).

## Ukázky

Kliknutím se obrázek zvětší.

<table>
  <tr>
    <td width="50%" align="center">
      <a href="assets/screen-01.webp"><img src="assets/screen-01.webp" alt="Úvodní obrazovka s královskou postupkou a seznamem soupeřů"></a><br>
      Úvodní obrazovka se soupeři
    </td>
    <td width="50%" align="center">
      <a href="assets/screen-02.webp"><img src="assets/screen-02.webp" alt="Pokerový stůl, hráč je na tahu a vidí svou šanci na výhru"></a><br>
      Tvůj tah i s šancí na výhru
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <a href="assets/screen-03.webp"><img src="assets/screen-03.webp" alt="Vyložení karet, které vyhrál hráč, v průběhu hry jsou kombinace všech"></a><br>
      Vyložení karet
    </td>
    <td width="50%" align="center">
      <a href="assets/screen-04.webp"><img src="assets/screen-04.webp" alt="Okno nápovědy s kombinacemi a ovládáním"></a><br>
      Nápověda s kombinacemi a ovládáním
    </td>
  </tr>
</table>

## Funkce

- turnaj pro dva až šest hráčů: každý začíná se stejným počtem žetonů, blindy postupně rostou a vyhrává poslední, komu nějaké zbydou
- kompletní pravidla no-limit včetně vedlejších potů, dělení potu a vracení nedorovnaných sázek
- pět soupeřů, kteří se liší sázením, blafováním i hláškami a nikdy nevidí tvoje karty
- animované karty a žetony
- zvukové efekty, které jdou vypnout
- volitelný odhad šance na výhru
- průběh hry, který vypíše kombinace všech, kdo zůstali do konce, a vysokou kartu, když rozhodla
- tři rychlosti hry
- rozhraní v češtině a angličtině, jde kdykoliv přepnout

## Podporované systémy

| Systém | Stav |
| --- | --- |
| macOS | podporovaný |
| Linux | podporovaný |
| Windows | podporovaný |

## Instalace

### Homebrew (doporučeno pro macOS a Linux)

Na macOS i Linuxu (x86_64 i ARM) nainstaluješ hru přes [Homebrew](https://brew.sh) z [vlastního tapu](https://github.com/MikeshCZ/homebrew-tap):

```sh
brew tap MikeshCZ/tap
brew install term-holdem
```

Když Homebrew odmítne instalovat z neověřeného tapu, povol ho příkazem `brew trust MikeshCZ/tap` a instalaci zopakuj.

Novou verzi nainstaluješ přes `brew update` a `brew upgrade term-holdem`. Na Linuxu je potřeba glibc 2.34 nebo novější.

### Windows

Z [posledního vydání](https://github.com/MikeshCZ/Term-Holdem/releases/latest) si stáhni archiv pro svůj procesor:

- `term-holdem-…-windows-x86_64.zip` pro Intel a AMD
- `term-holdem-…-windows-arm64.zip` pro ARM

Rozbal ho, otevři složku ve [Windows Terminalu](https://aka.ms/terminal) a spusť:

```powershell
.\term-holdem.exe
```

Program není podepsaný, takže Windows můžou při prvním spuštění zobrazit varování. V tom případě zvol **Další informace** a **Přesto spustit**.

### Ze zdrojového kódu

Potřebuješ [Rust](https://www.rust-lang.org/tools/install) 1.89 nebo novější. V adresáři projektu spusť:

```sh
cargo install --path . --locked
```

Tím se nainstaluje program `term-holdem`. Jen na vyzkoušení bez instalace stačí `cargo run --release`.

### Terminál

Okno musí mít aspoň 80×24 znaků. Od 116 sloupců se vedle stolu ukáže i průběh hry.

Nejlíp hra vypadá v terminálu s 24bitovými barvami, které pozná podle proměnné `COLORTERM`. Pozná i Windows Terminal. Jinde použije paletu 256 barev.

## Použití

```sh
term-holdem
term-holdem --chips 20000 --players 3
```

| Argument | Význam |
| --- | --- |
| `--chips N` | žetony každého hráče na začátku, 1000 až 100000, výchozí je 5000 |
| `--players N` | počet soupeřů, 1 až 5, výchozí je 5 |
| `--version` | vypíše verzi a skončí |

Když je soupeřů méně než pět, vylosují se pro každou novou hru znovu. Blindy na počtu žetonů nezávisí, takže s více žetony trvá turnaj déle.

### Ovládání

Stejný přehled i s pořadím kombinací zobrazí přímo ve hře klávesa `H`. Mezerník funguje jako `Enter`, jen ve jménu píše mezeru a odchod od stolu nepotvrdí.

Celá hra jde ovládat i myší. Klikat se dá na všechna tlačítka i na nabídku pod nimi, částka se nastavuje tlačítky `−` a `+` nebo kliknutím a tažením na posuvníku. Jméno se zadává jen klávesnicí, bez něj budeš u stolu jako Hráč. Text v okně půjde označit, když při tažení podržíš `Shift`, v některých terminálech `Option` nebo `Fn`. V tmuxu musí být myš zapnutá (`set -g mouse on`).

**U stolu**

| Klávesa | Akce |
| --- | --- |
| `F` | složit |
| `C` | check nebo dorovnat |
| `R` | vsadit nebo navýšit, pak se vybírá částka |
| `I` | all-in, potvrzuje se klávesou `Enter` |
| `Enter` | další hra |

**Výběr částky**

| Klávesa | Akce |
| --- | --- |
| `←` / `→` nebo `A` / `D` | o jeden velký blind míň / víc |
| `↓` / `↑` nebo `S` / `W` | o dvacetinu tvých žetonů míň / víc |
| `1`, `2`, `3` | polovina, tři čtvrtiny, celý pot |
| `4`, `I` | all-in |
| `Enter` / `Esc` | potvrdit / zrušit |

Číselné klávesy nad písmeny fungují i bez `Shiftu` na české, slovenské a francouzské klávesnici, kde píšou `+ěšč`, `+ľšč` a `&é"'`.

**Ostatní**

| Klávesa | Akce |
| --- | --- |
| `T` | zapnout nebo vypnout šanci na výhru |
| `P` | rychlost hry: 1×, 2×, 4× |
| `M` | zapnout nebo vypnout zvuk |
| `L` | přepnout češtinu a angličtinu |
| `H`, `?` | nápověda |
| `Q` | konec, u stolu až po potvrzení |
| `Ctrl+C` | konec bez dotazu |

### Zvuk

Zvuky přehrává systém: na macOS `afplay`, na Linuxu první dostupný z programů `paplay`, `pw-play` a `aplay`, na Windows vestavěné rozhraní waveOut. Když nic z toho není k dispozici, hra je potichu. Přes SSH je zvuk na začátku vypnutý, protože by hrál na vzdáleném počítači.

### Soupeři

| Jméno | Styl |
| --- | --- |
| Marie | opatrná babička, sází jen s trumfy |
| Karel | notorický blafař |
| Docent | řídí se pravděpodobností |
| Joe | kovboj, chce vidět každý flop |
| R-7 | robot s vyváženou strategií |

Soupeři se rozhodují podle odhadu šancí metodou Monte Carlo a podle své povahy. Znají jen vlastní karty a to, co je vidět na stole. Po prohře velkého potu hrají chvíli zbrkleji.

### Jazyk

Při spuštění se jazyk řídí proměnnými `LC_ALL`, `LC_MESSAGES` a `LANG`, a když v nich žádný jazyk není, nastavením systému. V českém systému to znamená češtinu, v každém jiném angličtinu.

Klávesa `L` ho přepne kdykoliv kromě psaní jména. Volba platí do ukončení programu.

## Omezení

- Rozehraná hra se neukládá, ukončením programu končí.
- Hrát jde jen proti počítači, hra pro víc lidí chybí.

## Vývoj

```sh
cargo run
cargo test
cargo clippy --all-targets
```

Ve složce `.vscode` je připravené ladění (F5) a úlohy pro debug i release. Vyžadují rozšíření rust-analyzer a CodeLLDB.

| Soubor | Obsah |
| --- | --- |
| `src/main.rs` | spuštění a hlavní smyčka |
| `src/args.rs` | argumenty příkazové řádky |
| `src/app.rs` | průběh hry v čase, ovládání a záznam hry |
| `src/game.rs` | pravidla: blindy, sázky, vedlejší poty, rozdělení výhry |
| `src/eval.rs` | vyhodnocení a popis kombinací |
| `src/ai.rs` | soupeři a jejich rozhodování |
| `src/cards.rs` | karty a balíček |
| `src/ui.rs` | kreslení na obrazovku |
| `src/sound.rs` | zvukové efekty |
| `src/sound/` | přehrávání zvuku na jednotlivých systémech |
| `src/lang.rs` | rozpoznání jazyka a pomůcky pro překlady |
| `README.md` | anglická verze tohoto README |

## 🧑‍💻 Autor

- [Více o autorovi](https://www.michalsara.cz)

## ☕ Pokud se ti tento repozitář líbí, můžeš **[mi koupit kafe](https://www.buymeacoffee.com/michalsara)**. Díky!
