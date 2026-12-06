# Anterioridade: projetos Rust relacionados

**Data da busca:** 30/11/2026.  
**Pergunta:** existe um projeto público conhecido que esteja reimplementando BananaBread, Sour ou Cube 2: Sauerbraten como jogo/engine em Rust?

## Conclusão com escopo

A busca pública realizada não encontrou uma reimplementação completa identificável de BananaBread, Sour ou Sauerbraten em Rust. Foram encontrados utilitários, uma biblioteca de leitura de mapa, um cheat/trainer, uma ferramenta de telemetria e um jogo voxel inspirado. Nenhum dos repositórios inspecionados se apresenta e possui árvore de fontes compatível com uma engine/jogo Rust equivalente ao escopo proposto por BananaBreadRust.

Isso é uma conclusão de pesquisa, **não uma prova de inexistência**. Repositórios privados, forks não indexados, projetos com nomes inesperados, branches não padrão e código não publicado podem escapar à busca. Repetir a pesquisa antes de congelar decisões arquiteturais ou anunciar exclusividade.

## Projetos encontrados

| Projeto | Conteúdo inspecionado | Classificação |
| --- | --- | --- |
| [rrika/cube2-rs](https://github.com/rrika/cube2-rs) | Crate Rust pequeno com src/ogz.rs, byteorder e flate2; parser parcial de arquivos OGZ/OCTA/TMAP e exemplo de dump. A árvore é limitada a src/lib.rs, src/ogz.rs e examples/dump_ogz.rs; o parser tem campos TODO e caminhos com unwrap/panic. | Peça de formato potencialmente útil, não renderer, engine ou jogo. |
| [syed67405/sauerbraten-rust-core](https://github.com/syed67405/sauerbraten-rust-core) | README descreve um “Sauerbraten Telemetry Suite” para métricas de movimento, mira e sessões. A árvore inspecionada expõe README e um workflow agendado, sem fontes de runtime de jogo. | Ferramenta de telemetria/overlay anunciada, não port. |
| [Justfr33z/sauerbraten](https://github.com/Justfr33z/sauerbraten) | README/descrição dizem ser um cheat para Sauerbraten; a árvore contém módulos como aimbot.rs e nodelay.rs. | Cheat/trainer em Rust, não port. |
| [vertexcubed/CubeGameClone](https://github.com/vertexcubed/CubeGameClone) | README descreve um voxel game simples em Rust/Bevy com chunks e colocar/quebrar blocos, inspirado em Factorio/GregTech. | Jogo voxel independente, não implementação de Cube 2. |
| [Inexor](https://github.com/inexorgame) | Projeto inspirado em Cube 2 e Quake. A documentação/repositórios descrevem uma engine octree própria com núcleo/renderizador em C++ e Vulkan, além de plugins/componentes em Rust. | Projeto relacionado por inspiração/tecnologia, não um port Rust de Sauerbraten. |
| [dimpolo/cube2rust](https://github.com/dimpolo/cube2rust) | README descreve geração de projetos STM32 a partir de arquivos STM32CubeMX .ioc. | Falso positivo de nome. |

A biblioteca cube2-rs é o achado mais diretamente relacionado ao conteúdo do jogo. Ela pode ser avaliada futuramente como referência ou dependência para leitura de OGZ, após revisão de licença, formato suportado, robustez e cobertura. Não presumir que ela já carrega todos os mapas, VSlots, lightmaps, entidades ou variantes de Tesseract.

## Método e limites

Foram usados GitHub repository search e code/file search com termos como Sauerbraten Rust, Cube 2 Rust, BananaBread Rust, Sour Rust, Cube 2 FPS Rust port, além da inspeção de README, metadados e árvores dos resultados relevantes. Também foram procurados resultados indexados de crates.io por nomes/termos relacionados.

A busca é orientada a nomes/descrições e índices públicos. Não equivale a baixar todos os repositórios GitHub, enumerar todos os forks, procurar código privado, inspecionar cada branch ou fazer uma auditoria exaustiva do registry crates.io.

## Como isso afeta BananaBreadRust

- Não tratar os utilitários citados como concorrentes diretos.
- Não duplicar por impulso um parser OGZ: avaliar cube2-rs primeiro, sem assumir cobertura suficiente ou compatibilidade de licença.
- Não copiar código/asset de outra implementação sem auditoria de proveniência e licença.
- Manter o escopo próprio explícito: recuperar comportamento de BananaBread/Cube 2/Sour e construir uma implementação independente em Rust, com core compartilhável entre nativo e WASM.
- Repetir esta pesquisa antes do primeiro anúncio público de port completo ou da escolha definitiva de uma arquitetura de mapas/renderização.
