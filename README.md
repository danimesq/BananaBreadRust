# BananaBreadRust

Uma reimplementação independente em Rust, orientada por evidências, dos comportamentos de jogo associados ao BananaBread / Cube 2: Sauerbraten. A meta é compartilhar o core de gameplay entre builds nativos e WebAssembly, mantendo apresentação e plataforma fora da lógica.

**Estado em 06/12/2026:** P1/P2 mantêm o contrato headless integer-only; P3 documentou o movimento de referência; P4 foi mergeado com Bevy 0.20.1. P5-performance (índices espaciais, cache adaptativo e testes diferenciais) foi mergeado no PR #6. O PR #7, ainda draft, reúne a extensão do benchmark de runtime e o primeiro jogador físico core-owned no Bevy, com passo de 5 ms para native/WASM. A física ainda se limita a um chão plano: não há colisão de mapa, paridade integral nem alegação de speedup do jogo completo.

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
- **crates/bananabread-core/benches/spatial_broadphase.rs**: benchmark sintético que compara o cache estilo Sour, os índices esparso/denso CSR/com geração e o `AdaptiveDynEntCache` de runtime, incluindo o custo de rebuild e counters de cache.
- **crates/bananabread-render-spike**: adaptador Bevy 0.20.1, cena 3D mínima e perfis de build native/WASM.
- **crates/bananabread-core/examples/headless_demo.rs**: demonstração sem janela ou renderer.
- **crates/bananabread-core/tests/source_physics_oracle.rs**: testes de transcrição das constantes e fórmulas observadas nas fontes P3; não são a física de produção.
- **.github/workflows/ci.yml**: formatação, testes, Clippy, WASM do core e compilação native/WASM do spike.

## Verificação

Execute os comandos abaixo no checkout local:

- **Formatação:** cargo fmt --all -- --check
- **Testes do core headless:** cargo test -p bananabread-core --all-targets
- **Clippy do core headless:** cargo clippy -p bananabread-core --lib --tests -- -D warnings
- **WASM do core:** rustup target add wasm32-unknown-unknown e depois cargo check -p bananabread-core --target wasm32-unknown-unknown
- **Demo headless:** cargo run -p bananabread-core --example headless_demo
- **Benchmark de broad phase (release):** cargo bench -p bananabread-core --bench spatial_broadphase
- **Cena Bevy:** cargo run -p bananabread-render-spike

O core de gameplay continua sem Bevy, SDL, wgpu, browser ou runtime gráfico. Bevy consome seus snapshots através de um crate separado. A decisão de renderer e a rota futura para passes customizados/wgpu direto estão em [renderer-evaluation.md](docs/renderer-evaluation.md).
