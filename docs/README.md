# BananaBreadRust: plano e estado

**Status em 30/11/2026:** P1 e P2 possuem um primeiro slice executável em Rust. Ainda não há renderer, física completa, carregador de mapas, multiplayer ou port funcional.

BananaBreadRust pretende investigar e construir uma reimplementação independente em **Rust**, preservando uma codebase de gameplay compartilhada entre builds nativos e WebAssembly. O objetivo não é traduzir mecanicamente cada arquivo C++, mas recuperar comportamentos e contratos verificáveis das referências e implementá-los em Rust.

## Referências e papéis

- [BananaBread original](https://github.com/kripken/BananaBread) — referência histórica primária para o port web original de Cube 2/Sauerbraten, sua integração Emscripten/WebGL e as adaptações feitas para o navegador.
- [Sour](https://github.com/cfoust/sour) — continuação moderna do esforço web: atualiza o código de jogo baseado em Cube 2, usa WebGL2 e acrescenta servidor, cliente web, transporte WebSocket e pipeline de assets. É referência comparativa e de engenharia web, não uma implementação Rust nem uma especificação normativa automática.
- [Cube 2: Sauerbraten](https://github.com/kripken/BananaBread/tree/master/cube2) — código-base e comportamento do jogo/engine herdados pelo BananaBread; mapear a revisão exata e a proveniência antes de atribuir qualquer comportamento ao upstream.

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
- **Tick determinístico:** simulação em passos explícitos; relógio de parede, input físico e apresentação não podem alterar a lógica de um tick.
- **Renderização desacoplada:** core produz snapshots/eventos neutros; adaptadores nativos e browser fazem a apresentação.
- **Áudio e input desacoplados:** eventos semânticos de áudio e ações lógicas atravessam contratos Rust, sem tipos de browser/SDL vazarem para o core.
- **Adaptadores por alvo:** build nativo e WASM compartilham o mesmo core. Só a camada de plataforma e apresentação varia.
- **Assets auditáveis:** inventário, conversão e carregamento documentados, sem presumir que o pipeline desktop funciona no browser.

A seleção de crates e backends ainda é hipótese. O renderer 3D não deve contaminar o core.

## Prioridades

- [ ] **P0 — Reconhecimento das referências:** fixar revisões de BananaBread, Sour e Cube 2; mapear arquitetura, build, runtime, render, física, áudio, input, AI, assets e licenças.
- [x] **P1 — Primeiro comportamento verificável:** contrato mínimo de movimento cardinal/diagonal em plano vazio, com ticks fixos e fixture numérica. Ver [gameplay-contract.md](gameplay-contract.md). Isso não é paridade de física.
- [x] **P2 — Core Rust headless e determinístico:** workspace Cargo e crate bananabread-core sem dependência gráfica, usando aritmética inteira, input explícito e snapshots. Ver [rust-architecture.md](rust-architecture.md).
- [ ] **P3 — Comparação de movimento com Sour e BananaBread:** seguir moveplayer, modifyvelocity, modifygravity, physicsframe e updateworld; reconstruir aceleração, atrito, salto, gravidade, água, chão e colisões com evidência e fixtures.
- [ ] **P4 — Decisão de renderer 3D:** avaliar Bevy, wgpu direto e Fyrox; escolher apenas após spike nativo + WASM, com WebGL2 como baseline web. Ver [renderer-evaluation.md](renderer-evaluation.md).
- [ ] **P5 — Primeiro vertical slice 3D:** carregar uma cena/asset, controlar uma entidade pelo snapshot do core e renderizar o mesmo comportamento em um alvo nativo e no browser.
- [ ] **P6 — Paridade e expansão:** acrescentar física, colisões, animação, AI, mapas e ferramentas em fatias testáveis, comparando com as referências.
- [ ] **P7 — Rede e servidor:** estudar separadamente o modelo multiplayer/servidor/cliente de Sour; só integrar recursos após definir protocolo, autoridade, sincronização e limites de segurança.
- [ ] **P8 — Distribuição:** builds reproduzíveis, documentação de assets/licenças, CI nativa e WASM, exemplos e critérios de release.

## Critérios de integridade

- Não chamar uma demo de port completo nem um build WASM de prova de paridade.
- Não confundir o jogo C++ compilado com Emscripten com uma codebase Rust compartilhada.
- Não copiar a arquitetura de Sour sem distinguir cliente web, servidor Go, jogo C++ e scripts de assets.
- Não inventar semântica ausente nas fontes; marcar desconhecidos e criar experimentos para resolvê-los.
- Não incorporar assets ou código antes de revisar licença, autoria e obrigações de atribuição/share-alike.
- Manter commits pequenos, testes reproduzíveis e documentação sincronizada com o estado real.

## Relação com StreetChavesRust

StreetChavesRust demonstrou um método útil, não uma receita para copiar literalmente: Pascal/OpenStreetChaves é a fonte normativa do comportamento do jogo; C17/SDL3 é uma implementação comparativa; SMS é referência auxiliar para formatos e limitações. O projeto registra revisões, call sites, ordem de execução, diferenças e confiança, e só transforma evidência em contratos/testes Rust quando existe suporte concreto.

BananaBreadRust deve aplicar a mesma separação entre **fonte normativa por assunto**, **referências comparativas**, **evidência observada** e **decisões próprias de Rust**. Não existe equivalência automática entre as fontes de ambos os jogos: a autoridade de cada repositório precisa ser estabelecida pela história e pelo código deste projeto.

## Próximos documentos

Criar conforme a pesquisa produzir evidência suficiente, sem preencher documentos com suposições:

- **source-inventory.md** — revisões, diretórios, entry points e dependências.
- **comparative-analysis.md** — BananaBread × Sour × upstream Cube 2, por subsistema.
- **evidence-and-open-questions.md** — fatos, hipóteses, divergências, confiança e validações pendentes.
- **asset-provenance-and-licenses.md** — origem e licença de código, mapas, modelos, texturas, áudio e fontes.

A arquitetura Rust e o estado atual do core estão descritos em [rust-architecture.md](rust-architecture.md). A decisão de renderer é acompanhada separadamente em [renderer-evaluation.md](renderer-evaluation.md).
