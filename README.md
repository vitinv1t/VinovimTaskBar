# VinovimTaskbar

Dock/taskbar minimalista para Windows 10/11, em **Rust + WebView2**, inspirada no lumabar.
Sem Electron, sem serviços em segundo plano, sem telemetria. Tudo local.

## Funcionalidades
- **Dock flutuante** em baixo (ou em cima) com **magnificação estilo Mac**, apps afixados (lidos da taskbar do Windows) e indicador de apps abertas.
- **Alt + Espaço** abre a pesquisa de qualquer app:
  - ficheiros, pastas e apps (Menu Iniciar) com ícones;
  - contas (`2*(3+4)`), moedas (`100 usd to eur`);
  - ações: `volume 30`, `bloquear`, `gestor de tarefas`, `silenciar`…;
  - widgets: escreve `tempo`, `cpu`, `relógio`… e adiciona/remove do dock; `tempo Porto` muda a cidade;
  - `Ctrl+Enter` pesquisa na web; `Ctrl+P` fixa a app/ficheiro selecionado.
- **Widgets**: relógio, meteorologia (Open-Meteo), CPU/RAM, bateria, volume.
- **Botão direito**: desafixar apps, remover widgets, mover o dock para cima/baixo, auto-ocultar a taskbar do Windows, sair.
- Esconde-se sozinho quando há jogo/vídeo em ecrã inteiro.
- A taskbar do Windows é só **auto-ocultada** enquanto o Vinovim corre, e restaurada ao sair (o Windows não é modificado de forma permanente).

## Leveza
- Um único processo Rust (~1–2 MB) + o runtime WebView2 já instalado no Windows.
- `Wait` no event loop: 0% CPU em repouso. Uma thread de estatísticas acorda a cada 2 s.
- Perfil `release`: `opt-level="z"`, LTO, `panic=abort`, `strip`, CRT estático (via `build.ps1`).
- WebView2 com flags para desativar sync/atualizações/rede em segundo plano e 1 processo de renderização.
- Pesquisa sem índice: percorre pastas só quando escreves.
- Ícones extraídos pelo shell e codificados em PNG sem dependências extra.

## Compilar (no Windows)
Requisitos: [Rust](https://rustup.rs) (toolchain MSVC) e o WebView2 Runtime (já vem no Windows 11).

```powershell
cd VinovimTaskBar
$env:RUSTFLAGS="-C target-feature=+crt-static"; cargo build --release
.\target\release\vinovim-taskbar.exe
```
Ou executa `build.ps1`. Para arrancar com o Windows, cria um atalho do `.exe` em `shell:startup`.

Dados: `%APPDATA%\VinovimTaskbar\config.json`. Se algo falhar ao arrancar: `error.log` na mesma pasta.

## Limitações conhecidas
- Volume absoluto (`volume 30`) usa teclas multimédia (passos de 2%); não lê o volume atual.
- Ícones com 32 px (ficam um pouco suaves quando ampliados).
- O dock flutua por cima das janelas (não reserva espaço no ecrã).
- Se o processo for morto à força, a taskbar do Windows fica em auto-ocultar: sai pelo menu do dock ou desativa em Definições → Personalização → Barra de tarefas.
- Sem widgets de IA/calendário/notas do lumabar original — arquitetura pronta: cada widget é um objeto em `ui/index.html` (`WG`).
