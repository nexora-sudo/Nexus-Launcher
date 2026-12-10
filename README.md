# Nexus Launcher

**Modern Windows Game Launcher built with Rust and Tauri.**

O **Nexus Launcher** (*Nexus Game Hub*) é um launcher e centralizador local de jogos para Windows desenvolvido em **Rust + Tauri v2** com interface **Liquid Glass** em React e TypeScript. Ele detecta automaticamente jogos instalados em múltiplas bibliotecas do PC, permite adicionar executáveis manualmente, monitora o tempo de jogo em segundo plano (inclusive ao abrir jogos diretamente fora do launcher) e exibe o uso real dos discos locais (SSD/HD).

---

## Funcionalidades Implementadas

- **Scanner multi-plataforma de jogos locais:** detecta jogos instalados a partir do **Steam** (`libraryfolders.vdf`, manifestos `.acf` e `librarycache`), **Xbox / PC** (`XboxGames` / `MicrosoftGame.config`), **Epic Games**, **GOG Galaxy**, **Ubisoft Connect**, **Rockstar Games** e pastas locais/personalizadas, ignorando instaladores, redistribuíveis e ferramentas auxiliares.
- **Adição manual de executáveis:** cadastro de qualquer `.exe` via seletor nativo do Windows, com suporte a título customizado, categoria, argumentos de inicialização e capa personalizada.
- **Contador de horas sempre ativo:** thread de monitoramento em Rust (`sysinfo`) que contabiliza segundos em tempo real sempre que um executável cadastrado está em execução — funcionando mesmo quando o jogo é aberto diretamente pelo Windows, sem passar pelo launcher — com persistência atômica local em `%APPDATA%\NexusGameHub\library.json`.
- **Telemetria real de armazenamento (SSD / HD):** leitura direta via APIs nativas Win32 (`GetLogicalDrives`, `GetDiskFreeSpaceExW`, `DeviceIoControl`) exibindo espaço usado, livre e total de cada unidade na barra lateral.
- **Capas em alta resolução e cache em disco:** busca assíncrona no backend Rust via Microsoft Store DisplayCatalog API e Steam Store/CDN (além de suporte opcional à chave pessoal do SteamGridDB mantida apenas no backend), com validação de dimensões/integridade, cache local em disco, fallback visual e substituição manual protegida contra sobrescrita automática.
- **Painel de personalização (`Configurações > Interface`):** modos **Escuro**, **Claro** e **Automático** (segue o tema do Windows), paletas de superfície Liquid Glass, cor de destaque com cálculo automático de contraste, controle de transparência, desfoque (*blur*), arredondamento, escala das fontes, tamanho dos cartões e proporção das capas (`2:3`, `3:4`, `16:9`, `1:1`), com pré-visualização ao vivo, reversão e restauração de padrões.
- **Recursos nativos de desktop Windows:** 5 abas dedicadas (`Início`, `Biblioteca`, `Instalados`, `Favoritos`, `Configurações`), busca rápida (`Ctrl+K`), atalhos entre abas (`Ctrl+1` a `Ctrl+5`), guarda de instância única (`CreateMutexW`), bandeja do sistema (*System Tray*) e opção de iniciar com o Windows.

---

## Tecnologias Utilizadas

- **Core / Backend:** [Rust](https://www.rust-lang.org/) (Edition 2021) + [Tauri v2](https://v2.tauri.app/)
  - `windows-sys` (Win32 APIs de disco, registro, GDI e mutex de instância única)
  - `sysinfo` (monitoramento de processos ativos em segundo plano)
  - `reqwest` (`native-tls` / Windows SChannel) + `image` (busca e validação de capas no backend)
  - `serde`, `serde_json`, `walkdir`, `chrono`, `uuid`
- **Frontend:** [React 19](https://react.dev/), [TypeScript 5](https://www.typescriptlang.org/), [Vite 6](https://vite.dev/)
  - `@tauri-apps/api` v2, `@tauri-apps/plugin-dialog`, `@tauri-apps/plugin-opener`
  - `lucide-react`, `@fontsource-variable/sora`, `@fontsource-variable/figtree`

---

## Estrutura do Projeto

```text
nexus-game-hub/
├── src/                        # Frontend React + TypeScript (Liquid Glass UI)
│   ├── components/             # Telas (Início, Biblioteca, Instalados, Favoritos, Configurações) e modais
│   ├── styles/                 # Tokens e tema Liquid Glass
│   ├── api.ts                  # Camada IPC com comandos Tauri
│   ├── themeEngine.ts          # Motor dinâmico de temas e personalização em tempo real
│   ├── types.ts                # Contratos TypeScript espelhados do backend
│   └── App.tsx                 # Orquestração principal da interface
├── src-tauri/                  # Backend nativo Rust + Tauri v2
│   ├── src/
│   │   ├── covers.rs           # Busca online, validação de resolução, cache local e capas manuais
│   │   ├── disks.rs            # Detecção nativa de SSDs/HDs via Win32
│   │   ├── icon_extract.rs     # Extração de ícones de .exe e inspeção de imagens
│   │   ├── launcher.rs         # Lançamento de jogos, Explorer e inicialização com o Windows
│   │   ├── lib.rs              # Comandos IPC, System Tray, instância única e testes
│   │   ├── models.rs           # Estruturas de dados, sanitização de configurações e estado
│   │   ├── scanner.rs          # Scanner multi-plataforma de jogos instalados
│   │   ├── storage.rs          # Persistência atômica em %APPDATA%\NexusGameHub
│   │   └── tracker.rs          # Contador contínuo de tempo de jogo em segundo plano
│   ├── capabilities/           # Permissões Tauri v2
│   ├── icons/                  # Ícones do aplicativo Windows
│   ├── Cargo.toml              # Dependências e perfil de release Rust
│   └── tauri.conf.json         # Configuração da janela e bundle Tauri
├── scripts/                    # Scripts auxiliares de build, auditoria e testes
├── package.json
└── vite.config.ts
```

---

## Instalação e Desenvolvimento (Windows)

### Pré-requisitos

- **Windows 10 / 11** (x64) com **Microsoft Edge WebView2 Runtime** (nativo no Windows 11 e atualizado no Windows 10)
- **Node.js** 18+ e **npm**
- **Rust toolchain** (`rustup`, `cargo`, target `x86_64-pc-windows-msvc`) + **Microsoft C++ Build Tools** (ou SDK equivalente configurado via Cargo)

### Executando em modo de desenvolvimento

```bash
# 1. Instalar dependências do frontend
npm install

# 2. Rodar o aplicativo em modo dev (Vite + Tauri)
npx tauri dev
```

### Build de produção

```bash
# Compilar frontend (TypeScript + Vite)
npm run build

# Gerar executável e instalador Tauri de produção
npx tauri build
```

### Testes automatizados do backend

```bash
cd src-tauri
cargo test -- --test-threads=1
```

> **Privacidade e dados locais:** o estado da biblioteca, preferências de interface, cache de capas e eventual chave pessoal opcional do SteamGridDB são armazenados apenas localmente na máquina do usuário em `%APPDATA%\NexusGameHub\` e nunca são versionados no repositório.

---

## Licença

Distribuído sob a licença **MIT**. Consulte o arquivo [LICENSE](LICENSE) para mais detalhes.
