# Scratch2Rust

Converte SB2, SB3 e PMP em um player nativo escrito em Rust (sem WebView).

## Uso
    cargo run --release                                  # janela
    cargo run --release -- projeto.sb2 pasta-de-saida    # sem janela

Na pasta gerada: `cargo run --release`. F11 alterna tela cheia.
A pasta `runtime/` é o modelo copiado na exportação (não compila sozinha: falta `project.sb`).

Linux: `libasound2-dev libgl1-mesa-dev libx11-dev libxi-dev` (e `libgtk-3-dev` para o conversor).
Projetos com extensões precisam de um compilador C (motor QuickJS).

## Fidelidade
- SB2: gradientes e `viewBox` como no scratch-flash; monitores como `Watcher.as`.
- SB3/PMP: monitores como o `monitor.css` do scratch-gui.
- Fontes do text2svg escolhidas pelo formato; só as usadas são embutidas.

## Ainda falta
- Importar HTML do TurboWarp Packager; Android; ícone, empresa, DEB e AppImage; baixar o Rust pelo app.
- Blocos de música (notas/tambores), vídeo, microfone, texto para fala, tradução e variáveis na nuvem.
- Extensões que usam DOM, rede, Promises ou a VM do Scratch; a maioria dos blocos exclusivos do PenguinMod.
- Colisão não considera efeitos que deformam (olho de peixe, redemoinho etc.).

## Referências
Comportamento reimplementado a partir da leitura do scratch-flash (GPLv2), scratch-gui e scratch-vm.
Confira essas licenças antes de distribuir.
