# BananaBreadRust

Uma reimplementação independente em Rust, orientada por evidências, dos comportamentos de jogo associados ao BananaBread / Cube 2: Sauerbraten. A meta é compartilhar o core de gameplay entre builds nativos e WebAssembly, mantendo apresentação e plataforma fora da lógica.

**Estado em 06/12/2026:** P1/P2 mantêm o contrato headless integer-only; P3 documentou o movimento de referência; P4 escolheu Bevy 0.20.1. P5 está implementado no PR #7: benchmarks do cache adaptativo com bounds estáticos e movers intra-frame; jogador físico core-owned com passo fixo de 5 ms; adaptador Bevy; cena glTF autoral; smoke test Playwright em Chromium/WebGL2. A CI #137 passou em native, WASM/WebGL2, browser smoke e WASM/WebGPU. O PR está pronto para revisão. O slice ainda usa chão plano analítico, sem carregador OGZ, colisão de mapa ou paridade integral com C++.

## Por onde começar

- [Plano, referências e estado do projeto](docs/README.md)
- [Anterioridade: projetos Rust relacionados](docs/prior-art.md)
- [Comparação de movimento BananaBread × Sour](docs/movement-reference.md)
- [Contrato do primeiro comportamento verificável](docs/gameplay-contract.md)
- [Arquitetura do core Rust headless](docs/rust-architecture.md)
- [Avaliação e decisão do renderer 3D](docs/renderer-evaluation.md)
- [Estratégia de desempenho e experimentos de hot path](docs/performance-strategy.md)
- [Como executar o spike Bevy](crates/bananabread-render-spike/README.md)

## Referências

- [BananaBread original](https://github.com/kripken/BananaBread)
- [Sour](https://github.com/cfoust/sour)
- [Cube 2: Sauerbraten](https://github.com/kripken/BananaBread/tree/master/cube2)

O Sour é uma referência comparativa moderna, não uma especificação normativa automática. Revisões, arquivos, funções, diferenças e grau de confiança devem acompanhar cada conclusão.

## Workspace

- **crates/bananabread-core**: contrato P1/P2 integer-only de 60 Hz e módulo P5 de física de jogador com passo de 5 ms, velocidade, queda, yaw, salto e chão plano.
- **crates/bananabread-core/src/spatial.rs**: protótipo experimental de índice esparso 2D com buckets contíguos, ainda fora do gameplay.
- **crates/bananabread-core/src/spatial_dense.rs**: protótipo experimental de grid denso CSR para mapas de tamanho conhecido, fora do gameplay.
- **crates/bananabread-core/src/spatial_stamped.rs**: protótipo experimental de buckets com endereço direto e geração, sem varrer células vazias a cada frame.
- **crates/bananabread-core/benches/spatial_broadphase.rs**: benchmark de cache estático que compara o cache estilo Sour, os índices esparso/denso CSR/com geração e o `AdaptiveDynEntCache` real.
- **crates/bananabread-core/benches/spatial_movers.rs**: benchmark de movers intra-frame com comparação exata dos candidatos ordenados antes da medição.
- **crates/bananabread-render-spike**: adaptador Bevy 0.20.1, jogador físico core-owned, cena glTF de teste autoral, smoke test Chromium/WebGL2 e perfis WASM WebGL2/WebGPU.
- **crates/bananabread-render-spike/web/smoke-test.mjs**: Playwright valida canvas WebGL2, instanciação do glTF e movimento do jogador via teclado.
- **crates/bananabread-core/examples/headless_demo.rs**: demonstração sem janela ou renderer.
- **crates/bananabread-core/tests/source_physics_oracle.rs**: testes de transcrição das constantes e fórmulas observadas nas fontes P3; não são a física de produção.
- **.github/workflows/ci.yml**: formatação, testes, Clippy, os dois benchmarks, WASM do core, Bevy native/WASM, smoke test Chromium/WebGL2 e compilação WASM/WebGPU.

## Verificação

Execute os comandos abaixo no checkout local:

- **Formatação:** cargo fmt --all -- --check
- **Testes do core headless:** cargo test -p bananabread-core --all-targets
- **Clippy do core headless:** cargo clippy -p bananabread-core --lib --tests -- -D warnings
- **WASM do core:** rustup target add wasm32-unknown-unknown e depois cargo check -p bananabread-core --target wasm32-unknown-unknown
- **Demo headless:** cargo run -p bananabread-core --example headless_demo
- **Benchmark de broad phase estático:** cargo bench -p bananabread-core --bench spatial_broadphase
- **Benchmark de movers intra-frame:** cargo bench -p bananabread-core --bench spatial_movers
- **Cena Bevy:** cargo run -p bananabread-render-spike

O core de gameplay continua sem Bevy, SDL, wgpu, browser ou runtime gráfico. Bevy consome seus snapshots através de um crate separado. A decisão de renderer e a rota futura para passes customizados/wgpu direto estão em [renderer-evaluation.md](docs/renderer-evaluation.md).


## Sour reference audit

A source-pinned, documentation-only inventory of Sour's browser client, WASM bridge, server architecture, multiplayer protocol, asset pipeline, build dependencies, provenance and Rust-port implications is preserved in the [Sour audit index](docs/README.md#sour-reference-audit-static-research). The audit is comparative research, not a claim that BananaBreadRust implements Sour's systems.
