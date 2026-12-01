# VinovimTaskbar: uma alternativa à taskbar para Windows 11 e 10

**O VinovimTaskbar substitui a taskbar do Windows por um dock leve com widgets em tempo real.** As tuas apps e os widgets ficam no fundo (ou no topo) do ecrã: relógio, meteorologia, CPU/RAM, bateria, volume, e uma pesquisa universal a um atalho de distância.

Feito em **Rust + WebView2**: sem Electron, sem serviços em segundo plano, sem telemetria.

![VinovimTaskbar no ambiente de trabalho](assets/dock.png)

## Descarregar

Vai a **[Releases → latest](../../releases/latest)** e descarrega `vinovim-taskbar.exe`. Executa, não precisa de instalação nem de administrador.

## O que é o VinovimTaskbar

Uma app para Windows 11 e Windows 10 que põe uma barra no limite do ecrã com as tuas apps e widgets, para que o que consultas o dia todo esteja à vista. Enquanto está aberto, a taskbar do Windows fica em auto-ocultar; ao sair, volta tudo como estava. **Nunca modifica o Windows.**

- **As tuas apps:** as apps afixadas na taskbar do Windows, com indicador de janelas abertas e magnificação estilo Mac.
- **Widgets:** relógio, meteorologia, CPU e RAM, bateria, volume.
- **Definições (⚙):** posição (topo/baixo), tamanho dos ícones, esconder a taskbar do Windows, iniciar com o Windows e quais widgets mostrar.
- **Sem ficheiros de configuração:** tudo se faz no próprio dock.
- **Fora do caminho:** o dock esconde-se quando um jogo ou vídeo ocupa o ecrã inteiro.

## Pesquisa universal (Alt + Espaço)

![Pesquisa de ficheiros e apps](assets/search.png)

![Respostas na hora](assets/answers.png)

- **Ficheiros e apps** com ícone.
- **Respostas na hora:** contas (`2*(3+4)`) e moedas (`100 usd to eur`).
- **Diz-lhe o que fazer:** `volume 30`, `silenciar`, `bloquear`, `gestor de tarefas`.
- **Widgets dentro da pesquisa:** escreve `tempo`, `cpu`, `relógio` para adicionar ou remover do dock; `tempo Porto` muda a cidade.
- `Ctrl+Enter` pesquisa na web, `Ctrl+P` fixa a app selecionada, `Esc` fecha.

## Leveza

- Um único processo Rust (ficheiro pequeno, CRT estático) + o WebView2 que já vem no Windows 11.
- 0% de CPU em repouso; uma thread acorda a cada 2 s para as estatísticas.
- Pesquisa sem índice nem serviço: só percorre as pastas quando escreves.
- WebView2 com flags para desativar sync, atualizações e rede em segundo plano.

## Privacidade

Sem conta, sem servidor, sem telemetria. A tua configuração fica em `%APPDATA%\VinovimTaskbar`. Só os widgets que ligas vão à rede (meteorologia: Open-Meteo; moedas: open.er-api.com).

## Requisitos

- Windows 11 ou Windows 10, 64 bits
- WebView2 Runtime (já incluído no Windows 11)
- Não precisa de administrador

## Instalar e arrancar com o Windows

Copia o `.exe` para onde quiseres e cria um atalho em `shell:startup` (Win+R) para arrancar com o Windows. Para sair: botão direito no dock → *Sair do VinovimTaskbar* (a taskbar do Windows volta ao normal).

## Compilar

```powershell
.\build.ps1
```
Precisa de Rust (MSVC). O GitHub Actions já compila e publica o `.exe` a cada push para `main`.

## Limitações conhecidas

- `volume N` usa teclas multimédia (passos de 2%); não lê o volume atual.
- O dock flutua por cima das janelas (não reserva espaço).
- Se o processo for morto à força, a taskbar do Windows fica em auto-ocultar: sai pelo menu do dock.

## Estrutura

- `src/` Rust: janela, atalhos, estatísticas, ícones, pesquisa
- `ui/index.html` interface (dock, painel, widgets)
