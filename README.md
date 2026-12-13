# Nexus Launcher

**Modern Windows Game Launcher built 100% in Rust (Dioxus Desktop).**

O **Nexus Launcher** (*Nexus Game Hub*) é um launcher e centralizador local de jogos para Windows escrito **100% em Rust** usando **Dioxus Desktop (`0.7.10`)** — sem React, sem TypeScript, sem Node.js e sem Vite. Ele detecta automaticamente jogos instalados em múltiplas bibliotecas do PC, permite adicionar executáveis manualmente, monitora o tempo de jogo em segundo plano (mesmo quando o jogo é aberto diretamente fora do launcher) e exibe o uso real dos discos locais (SSD/HD).

> A versão anterior (v1.1.0, baseada em Rust + Tauri v2 + React) permanece preservada no histórico Git do repositório.

---

## Funcionalidades Implementadas

- **Arquitetura 100% Rust em processo único:** todas as telas, modais, estado reativo, motor de temas, ícones SVG e lógica de sistema rodam diretamente em Rust nativo (`src/`), sem ponte IPC JSON/JS.
- **Scanner multi-plataforma de jogos locais:** detecta jogos instalados via **Steam** (`libraryfolders.vdf`, manifestos `.acf` e `librarycache`), **Xbox / PC** (`XboxGames` / `MicrosoftGame.config`), **Epic Games**, **GOG Galaxy**, **Ubisoft Connect**, **Rockstar Games** e pastas locais/personalizadas, ignorando instaladores, redistribuíveis e ferramentas auxiliares.
- **Adição manual de executáveis:** cadastro de qualquer `.exe` via seletor nativo do Windows (`rfd`), com suporte a título customizado, categoria, argumentos de inicialização e capa personalizada.
- **Contador de horas sempre ativo:** thread nativa em Rust (`sysinfo`) que contabiliza segundos em tempo real sempre que um executável cadastrado está em execução — funcionando mesmo quando o jogo é aberto diretamente pelo Windows, sem passar pelo launcher — com persistência atômica em `%APPDATA%\NexusGameHub\library.json`.
- **Telemetria real de armazenamento (SSD / HD):** leitura direta via APIs nativas Win32 (`GetLogicalDrives`, `GetDiskFreeSpaceExW`, `DeviceIoControl`) exibindo espaço usado, livre e total de cada unidade na barra lateral.
- **Capas em alta resolução e cache em disco:** busca assíncrona no backend Rust via Microsoft Store DisplayCatalog API e Steam Store/CDN (além de suporte opcional à chave pessoal do SteamGridDB mantida apenas localmente), com validação de dimensões/integridade, cache local em disco, fallback visual e substituição manual protegida contra sobrescrita automática.
- **Protocolo nativo de ativos (`http://nexus.localhost`):** streaming direto do disco para capas HD e fontes offline embutidas no binário (`Sora Variable` e `Figtree Variable`), sem base64.
- **Painel de personalização (`Configurações > Interface`):** modos **Escuro**, **Claro** e **Automático** (lido diretamente do Registro do Windows via `AppsUseLightTheme`), paletas Liquid Glass, cor de destaque com contraste automático, transparência, desfoque (*blur*), arredondamento, escala das fontes, tamanho dos cartões e proporção das capas (`2:3`, `3:4`, `16:9`, `1:1`), com pré-visualização ao vivo, reversão e restauração de padrões.
- **Recursos nativos de desktop Windows:** 5 abas (`Início`, `Biblioteca`, `Instalados`, `Favoritos`, `Configurações`), atalhos (`Ctrl+1` a `Ctrl+5`, `Esc`), guarda de instância única (`CreateMutexW`), bandeja do sistema (`tray-icon`) e opção de iniciar com o Windows.

---

## Tecnologias Utilizadas

- **Linguagem & UI:** [Rust](https://www.rust-lang.org/) (Edition 2021) + [Dioxus Desktop `0.7.10`](https://dioxuslabs.com/)
- **Sistema & Windows:** `windows-sys`, `sysinfo`, `rfd`, `tray-icon` / `muda` (via Dioxus Desktop)
- **Rede, Imagens & Dados:** `reqwest` (`native-tls` / Windows SChannel), `image`, `serde` / `serde_json`, `tokio`, `walkdir`, `chrono`, `uuid`, `urlencoding`
- **Estilo & Fontes Offline:** CSS Liquid Glass (`assets/styles/liquid-glass.css`) + fontes `Sora Variable` e `Figtree Variable` embutidas no executável

---

## Estrutura do Projeto

```text
nexus-game-hub-rust/
├── src/
│   ├── main.rs                 # Janela Dioxus Desktop, protocolo nexus.localhost, System Tray, instância única e testes
│   ├── backend.rs              # Operações da biblioteca, capas e configurações em processo único
│   ├── covers.rs               # Busca online (MS Store / Steam / SteamGridDB opcional), cache e capas manuais
│   ├── disks.rs                # Detecção nativa de SSDs/HDs via Win32
│   ├── events.rs               # Barramento de eventos entre threads e UI reativa
│   ├── format.rs               # Formatação de tempo, bytes, datas e URLs locais
│   ├── icon_extract.rs         # Extração de ícones de .exe e inspeção de imagens
│   ├── launcher.rs             # Lançamento de jogos, Explorer e inicialização com o Windows
│   ├── models.rs               # Estruturas de dados e sanitização de configurações
│   ├── scanner.rs              # Scanner multi-plataforma de jogos instalados
│   ├── storage.rs              # Persistência JSON atômica em %APPDATA%\NexusGameHub
│   ├── theme_engine.rs         # Motor dinâmico de temas em Rust + leitura AppsUseLightTheme
│   ├── tracker.rs              # Contador contínuo de tempo de jogo em segundo plano
│   └── ui/                     # Componentes e telas 100% Rust (RSX)
│       ├── app.rs
│       ├── sidebar.rs
│       ├── topbar.rs
│       ├── home_view.rs
│       ├── library_view.rs
│       ├── installed_view.rs
│       ├── favorites_view.rs
│       ├── settings_view.rs
│       ├── add_game_modal.rs
│       ├── game_detail_drawer.rs
│       ├── game_artwork.rs
│       ├── nexus_logo.rs
│       └── icons.rs
├── assets/
│   ├── fonts/                  # Fontes variáveis offline (.woff2)
│   ├── icons/                  # Ícones Windows (.ico / .png)
│   └── styles/                 # Design system Liquid Glass (liquid-glass.css)
├── scripts/                    # Scripts auxiliares de build, auditoria e testes
├── build.rs                    # Embutimento do ícone Windows no executável
├── Cargo.toml
└── Cargo.lock
```

---

## Build e Desenvolvimento (Windows)

### Pré-requisitos

- **Windows 10 / 11** (x64) com **Microsoft Edge WebView2 Runtime**
- **Rust toolchain** (`rustup`, `cargo`, target `x86_64-pc-windows-msvc`) + **Microsoft C++ Build Tools** (ou SDK equivalente configurado via Cargo)

### Executar em modo desenvolvimento

```bash
cargo run
```

### Build de produção

```bash
cargo build --release
```

O executável final será gerado em `target/release/nexus-game-hub-rust.exe`.

### Testes automatizados

```bash
cargo test -- --test-threads=1
```

> **Privacidade e dados locais:** a biblioteca, preferências de interface, cache de capas e eventual chave pessoal opcional do SteamGridDB ficam armazenados apenas localmente em `%APPDATA%\NexusGameHub\` e nunca são versionados no repositório.

---

## Licença

Distribuído sob a licença **MIT**. Consulte o arquivo [LICENSE](LICENSE) para mais detalhes.
