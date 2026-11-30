# BananaBreadRust

Uma reimplementação independente em Rust, orientada por evidências, dos comportamentos de jogo associados ao BananaBread / Cube 2: Sauerbraten. A meta inicial é compartilhar o mesmo core de gameplay entre builds nativos e WebAssembly, mantendo apresentação e plataforma fora da lógica.

**Estado em 30/11/2026:** o primeiro slice P1/P2 está implementado: movimento horizontal em arena plana e vazia, simulado por um core Rust headless, com tick fixo e aritmética inteira. Isso é um contrato inicial de teste, não um port de física nem uma alegação de paridade com Sauerbraten.

## Por onde começar

- [Plano, referências e estado do projeto](docs/README.md)
- [Contrato do primeiro comportamento verificável](docs/gameplay-contract.md)
- [Arquitetura do core Rust headless](docs/rust-architecture.md)
- [Avaliação do renderer 3D e das alternativas Rust](docs/renderer-evaluation.md)

## Referências

- [BananaBread original](https://github.com/kripken/BananaBread)
- [Sour](https://github.com/cfoust/sour)
- [Cube 2: Sauerbraten](https://github.com/kripken/BananaBread/tree/master/cube2)

O Sour é uma referência comparativa moderna, não uma especificação normativa automática. O inventário precisa registrar revisões e evidências por arquivo/função; divergências entre as fontes permanecem explícitas.

## Workspace

- **crates/bananabread-core**: estado mínimo do jogador, entrada lógica, tick de 60 Hz e movimento determinístico.
- **crates/bananabread-core/examples/headless_demo.rs**: demonstração sem janela ou renderer.
- **.github/workflows/ci.yml**: formatação, testes, Clippy e compilação do core para WASM.

## Verificação

Execute os comandos abaixo no checkout local:

- **Formatação:** cargo fmt --all -- --check
- **Testes:** cargo test --workspace --all-targets
- **Clippy:** cargo clippy --workspace --all-targets -- -D warnings
- **WASM:** rustup target add wasm32-unknown-unknown e depois cargo check --workspace --target wasm32-unknown-unknown
- **Demo headless:** cargo run -p bananabread-core --example headless_demo

O core não depende de Bevy, SDL, wgpu, browser ou qualquer runtime gráfico. A escolha da camada 3D permanece aberta e está documentada em [renderer-evaluation.md](docs/renderer-evaluation.md).
