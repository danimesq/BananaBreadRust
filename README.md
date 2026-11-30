# BananaBreadRust

Uma reimplementação independente em Rust, orientada por evidências, dos comportamentos de jogo associados ao BananaBread / Cube 2: Sauerbraten. A meta é compartilhar o core de gameplay entre builds nativos e WebAssembly, mantendo apresentação e plataforma fora da lógica.

**Estado em 30/11/2026:** P1/P2 têm um primeiro core headless executável; P3 concluiu a comparação inicial do caminho de movimento; P4 selecionou Bevy 0.20.1 e adicionou um spike de cena 3D que consome snapshots do core. Isso ainda não é um port jogável, física completa, carregador de mapas ou alegação de paridade.

## Por onde começar

- [Plano, referências e estado do projeto](docs/README.md)
- [Anterioridade: projetos Rust relacionados](docs/prior-art.md)
- [Comparação de movimento BananaBread × Sour](docs/movement-reference.md)
- [Contrato do primeiro comportamento verificável](docs/gameplay-contract.md)
- [Arquitetura do core Rust headless](docs/rust-architecture.md)
- [Avaliação e decisão do renderer 3D](docs/renderer-evaluation.md)
- [Como executar o spike Bevy](crates/bananabread-render-spike/README.md)

## Referências

- [BananaBread original](https://github.com/kripken/BananaBread)
- [Sour](https://github.com/cfoust/sour)
- [Cube 2: Sauerbraten](https://github.com/kripken/BananaBread/tree/master/cube2)

O Sour é uma referência comparativa moderna, não uma especificação normativa automática. Revisões, arquivos, funções, diferenças e grau de confiança devem acompanhar cada conclusão.

## Workspace

- **crates/bananabread-core**: estado mínimo do jogador, input lógico, tick provisório de 60 Hz e movimento determinístico.
- **crates/bananabread-render-spike**: adaptador Bevy 0.20.1, cena 3D mínima e perfis de build native/WASM.
- **crates/bananabread-core/examples/headless_demo.rs**: demonstração sem janela ou renderer.
- **crates/bananabread-core/tests/source_physics_oracle.rs**: testes de transcrição das constantes e fórmulas observadas nas fontes P3; não são a física de produção.
- **.github/workflows/ci.yml**: formatação, testes, Clippy, WASM do core e compilação native/WASM do spike.

## Verificação

Execute os comandos abaixo no checkout local:

- **Formatação:** cargo fmt --all -- --check
- **Testes do core headless:** cargo test -p bananabread-core --all-targets
- **Clippy do core headless:** cargo clippy -p bananabread-core --all-targets -- -D warnings
- **WASM do core:** rustup target add wasm32-unknown-unknown e depois cargo check -p bananabread-core --target wasm32-unknown-unknown
- **Demo headless:** cargo run -p bananabread-core --example headless_demo
- **Cena Bevy:** cargo run -p bananabread-render-spike

O core de gameplay continua sem Bevy, SDL, wgpu, browser ou runtime gráfico. Bevy consome seus snapshots através de um crate separado. A decisão de renderer e a rota futura para passes customizados/wgpu direto estão em [renderer-evaluation.md](docs/renderer-evaluation.md).
