# Arquitetura Rust

**Status:** o core headless P2 existe; os adaptadores de plataforma e a camada 3D ainda não foram escolhidos.

## Estrutura atual

\`\`\`text
.
├── Cargo.toml
├── crates/
│   └── bananabread-core/
│       ├── Cargo.toml
│       ├── src/lib.rs
│       └── examples/headless_demo.rs
└── docs/
\`\`\`

### bananabread-core

Responsabilidades atuais:

- manter o contador de ticks e a posição horizontal do jogador;
- receber input lógico explícito por tick;
- resolver controles opostos e movimento diagonal;
- calcular o próximo estado com aritmética inteira;
- expor snapshots para testes, replay e futuros adaptadores.

O crate não importa Bevy, wgpu, SDL, APIs do navegador, relógio de parede, áudio ou rede. Não há alocação necessária para executar um tick.

## Determinismo

- Um chamado a World::step representa exatamente um tick.
- A frequência de 60 Hz pertence ao contrato da simulação; o core não lê o relógio do sistema.
- Coordenadas são inteiros em micrômetros.
- A simulação não usa ponto flutuante, números aleatórios, threads ou estado global.
- A mesma sequência ordenada de inputs a partir do mesmo estado deve produzir o mesmo snapshot.
- Overflow é retornado como erro antes de qualquer mutação, preservando o estado anterior.

A taxa de apresentação poderá ser diferente da frequência de simulação. Um futuro host poderá executar zero, um ou vários ticks entre frames renderizados, mas não poderá alterar a semântica de um tick.

## Fronteiras planejadas

\`\`\`text
Input / Host
    │ PlayerInput por tick
    ▼
bananabread-core (headless, determinístico)
    │ snapshot + eventos semânticos (a definir)
    ▼
Platform / Game Adapter
    ├── Native window + input + audio
    └── Browser / WASM host
             │
             ▼
        3D Renderer adapter (a decidir)
\`\`\`

O core será a fonte do estado de gameplay. O renderer consome snapshots e dados de apresentação; ele não passa a ser autoridade sobre movimento, colisões ou estado de jogo. Da mesma forma, o host coleta teclado/gamepad/toque e converte esses eventos para input lógico, sem levar tipos específicos de plataforma para o core.

## Próximos contratos

Antes de aumentar o número de crates, definir somente quando a evidência exigir:

- orientação e input relativo a yaw;
- velocidade, aceleração, atrito e salto;
- gravidade, estado de chão, rampas, água e colisão;
- mapa/entidades e carregamento de assets;
- snapshots de renderização e eventos de áudio;
- protocolo de replay e, futuramente, sincronização de rede.

A seleção de matemática vetorial, física, ECS ou renderer deve ser justificada por medições e compatibilidade, não adicionada preventivamente ao core mínimo.
