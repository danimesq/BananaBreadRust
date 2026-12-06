# BananaBreadRust: plano e estado

**Status em 06/12/2026:** P1/P2 seguem como contrato headless integer-only; P3 documentou o caminho de movimento de referência; P4 foi mergeado com Bevy 0.20.1. P5-performance já possui protótipos, cache adaptativo, testes diferenciais e benchmark do caminho real de runtime. O PR #7 adiciona uma entidade física core-owned e o adaptador Bevy com acumulador de 5 ms. A CI headless desse slice passou; a validação final do renderer native/WASM ainda está em andamento. O slice usa um chão plano e não declara paridade completa, física de produção nem suporte a mapas.

BananaBreadRust pretende construir uma reimplementação independente em **Rust**, preservando uma codebase de gameplay compartilhada entre builds nativos e WebAssembly. O objetivo não é traduzir mecanicamente cada arquivo C++, mas recuperar comportamentos e contratos verificáveis das referências e implementá-los em Rust.

## Referências e papéis

- [BananaBread original](https://github.com/kripken/BananaBread) — referência histórica primária para o port web original de Cube 2/Sauerbraten, sua integração Emscripten/WebGL e as adaptações feitas para o navegador.
- [Sour](https://github.com/cfoust/sour) — continuação moderna do esforço web: atualiza o código de jogo baseado em Cube 2, usa WebGL2 e acrescenta servidor, cliente web, transporte WebSocket e pipeline de assets. É referência comparativa e de engenharia web, não uma implementação Rust nem uma especificação normativa automática.
- [Cube 2: Sauerbraten](https://github.com/kripken/BananaBread/tree/master/cube2) — código-base e comportamento do jogo/engine herdados pelo BananaBread; mapear a revisão exata e a proveniência antes de atribuir qualquer comportamento ao upstream.
- [Projetos Rust relacionados](prior-art.md) — busca pública de anterioridade, com distinção entre engine/port, parser de mapas, telemetria, cheats e jogos voxel inspirados.

**Regra de autoridade:** registrar de qual revisão, arquivo, função e evidência veio cada conclusão. BananaBread é a referência histórica do escopo original; Sour é uma continuação independente e mais recente. Quando divergirem, documentar a divergência e investigar a origem, sem promover automaticamente a versão mais nova a verdade histórica.

## Método de pesquisa

Adotar a disciplina que funcionou em StreetChavesRust:

1. Fixar commits/revisões de BananaBread, Sour e upstream Cube 2; inventariar diretórios, subsistemas, entry points, ferramentas e dependências.
2. Construir uma matriz comparativa por subsistema: comportamento observado, fonte exata, diferenças entre referências, confiança e perguntas abertas.
3. Separar fatos observados, hipóteses, decisões de implementação Rust e limitações ainda não verificadas.
4. Criar fixtures pequenas e reproduzíveis antes de ampliar o escopo; testar determinismo e registrar divergências em vez de ajustar resultados esperados para fazer testes passar.
5. Auditar licenças e proveniência por componente e por asset. O código do BananaBread declara zlib; Sour preserva licenças dos projetos incorporados e licencia seu glue code/modificações sob MIT. Arte pode ter CC-BY ou CC-BY-SA. Confirmar cada arquivo e diretório antes de reutilizar ou redistribuir.

## Arquitetura-alvo

- **Rust game core:** estado, regras e simulação independentes de plataforma.
- **Tick determinístico:** simulação em passos explícitos; relógio de parede, input físico e apresentação não podem alterar a lógica de um passo.
- **Renderização desacoplada:** core produz snapshots/eventos neutros; adaptadores nativos e browser fazem a apresentação.
- **Áudio e input desacoplados:** eventos semânticos de áudio e ações lógicas atravessam contratos Rust, sem tipos de browser/SDL vazarem para o core.
- **Adaptadores por alvo:** build nativo e WASM compartilham o mesmo core. Só a camada de plataforma e apresentação varia.
- **Assets auditáveis:** inventário, conversão e carregamento documentados, sem presumir que o pipeline desktop funciona no browser.

A frequência de 60 Hz do P1/P2 é um contrato provisório do primeiro teste, não a frequência observada na física de referência. A comparação P3 encontrou um passo nominal de física de 5 ms (200 Hz) nas fontes fixadas, sujeito a time scaling e subdivisões de colisão. Ver [movement-reference.md](movement-reference.md).

## Prioridades

- [ ] **P0 — Inventário completo das referências:** mapear diretórios, subsistemas, entry points, build, runtime, render, física, áudio, input, AI, assets, licenças e uma revisão standalone de upstream Cube 2.
- [x] **P1 — Primeiro comportamento verificável:** contrato mínimo de movimento cardinal/diagonal em plano vazio, com ticks fixos e fixture numérica. Ver [gameplay-contract.md](gameplay-contract.md). Isso não é paridade de física.
- [x] **P2 — Core Rust headless e determinístico:** workspace Cargo e crate bananabread-core sem dependência gráfica, usando aritmética inteira, input explícito e snapshots. Ver [rust-architecture.md](rust-architecture.md).
- [x] **P3 — Pesquisa comparativa de movimento:** mapear estado físico, velocidade, gravidade, salto, água, chão, colisões e agendamento; registrar divergências e testar transcrições de fórmulas em um oracle isolado. Ver [movement-reference.md](movement-reference.md). **Não** implementa a física de produção nem afirma paridade.
- [x] **P4 — Decisão inicial de renderer:** Bevy 0.20.1 escolhido após comparar wgpu 30 direto e Fyrox 1.0; spike de integração com core independente e jobs de CI para native, WASM/WebGL2 e WASM/WebGPU. Ver [renderer-evaluation.md](renderer-evaluation.md). A execução real em browser e benchmark continuam pendentes.
- [ ] **P5 — Primeiro vertical slice validado:** entidade física core-owned controlada no Bevy e builds native/WASM. O PR #7 implementa o primeiro caminho com chão plano e câmera de acompanhamento; falta a conclusão dos checks native/WebGL2/WebGPU e a execução visual no browser. Não há asset real nem carregador de mapas neste slice.
- [x] **P5-performance — Protótipo espacial e cache adaptativo medidos:** PR #6 mergeou os índices, o cache adaptativo e os testes diferenciais; PR #7 mede também a API real do `AdaptiveDynEntCache`, verifica a ordem dos candidatos antes de cronometrar e registra counters. Os resultados de CI são diagnósticos, não speedup do jogo completo. Benchmark de movers intra-frame continua como refinamento pendente. Ver [performance-strategy.md](performance-strategy.md).
- [ ] **P6 — Física de produção e paridade progressiva:** implementar movimento, colisões, animação, AI, mapas e ferramentas em fatias testáveis, comparando com as referências.
- [ ] **P7 — Rede e servidor:** estudar separadamente o modelo multiplayer/servidor/cliente de Sour; só integrar recursos após definir protocolo, autoridade, sincronização e limites de segurança.
- [ ] **P8 — Distribuição:** builds reproduzíveis, documentação de assets/licenças, CI nativa e WASM, exemplos e critérios de release.

## Critérios de integridade

- Não chamar uma demo de port completo nem um build WASM de prova de paridade.
- Não confundir o jogo C++ compilado com Emscripten com uma codebase Rust compartilhada.
- Não copiar a arquitetura de Sour sem distinguir cliente web, servidor Go, jogo C++ e scripts de assets.
- Não converter fórmulas float de origem em constantes inteiras sem justificar a escala, arredondamento e margem de erro.
- Não inventar semântica ausente nas fontes; marcar desconhecidos e criar experimentos para resolvê-los.
- Não incorporar assets ou código antes de revisar licença, autoria e obrigações de atribuição/share-alike.
- Manter commits pequenos, testes reproduzíveis e documentação sincronizada com o estado real.

## Relação com StreetChavesRust

StreetChavesRust demonstrou um método útil, não uma receita para copiar literalmente: Pascal/OpenStreetChaves é a fonte normativa do comportamento do jogo; C17/SDL3 é uma implementação comparativa; SMS é referência auxiliar para formatos e limitações. O projeto registra revisões, call sites, ordem de execução, diferenças e confiança, e só transforma evidência em contratos/testes Rust quando existe suporte concreto.

BananaBreadRust deve aplicar a mesma separação entre **fonte normativa por assunto**, **referências comparativas**, **evidência observada** e **decisões próprias de Rust**. Não existe equivalência automática entre as fontes de ambos os jogos: a autoridade de cada repositório precisa ser estabelecida pela história e pelo código deste projeto.

## Trabalho de desempenho

O primeiro candidato é o cache espacial de entidades dinâmicas observado em `checkdynentcache()` na revisão Sour fixada. Os protótipos Rust incluem buckets esparsos ordenados, grid denso CSR, endereço direto com gerações e a política adaptativa de runtime. O benchmark chama a API real do cache adaptativo, compara a ordem dos candidatos com o cache de referência antes de medir e registra hits/misses/builds. Os índices continuam fora do loop do jogador P5: não há ainda cenário de colisão com entidades dinâmicas nem benchmark cronometrado de movers intra-frame. Ver [performance-strategy.md](performance-strategy.md) para resultados, limites e protocolo.

## Próximos documentos

Criar conforme a pesquisa produzir evidência suficiente, sem preencher documentos com suposições:

- **source-inventory.md** — revisões, diretórios, entry points e dependências.
- **comparative-analysis.md** — BananaBread × Sour × upstream Cube 2, por subsistema além do primeiro corte P3.
- **evidence-and-open-questions.md** — fatos, hipóteses, divergências, confiança e validações pendentes.
- **asset-provenance-and-licenses.md** — origem e licença de código, mapas, modelos, texturas, áudio e fontes.

A arquitetura Rust e o estado atual do core estão descritos em [rust-architecture.md](rust-architecture.md). A decisão de renderer é acompanhada em [renderer-evaluation.md](renderer-evaluation.md); o spike executável fica em [crates/bananabread-render-spike/README.md](../crates/bananabread-render-spike/README.md).
