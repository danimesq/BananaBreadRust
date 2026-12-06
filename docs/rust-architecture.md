# Arquitetura Rust

**Status em 06/12/2026:** `World` continua como contrato P1/P2 integer-only; `physics::PhysicsWorld` é o slice P5 de jogador físico com passo de 5 ms, acumulador de elapsed time e snapshots. Bevy 0.20.1 consome os snapshots no adapter native/WASM. A CI #137 validou native, WASM/WebGL2, smoke real em Chromium e compilação WASM/WebGPU. Os índices espaciais seguem experimentais e não estão conectados à colisão do jogador P5.

## Estrutura atual

- Cargo.toml
- crates/bananabread-core/Cargo.toml
- crates/bananabread-core/src/lib.rs
- crates/bananabread-core/src/physics.rs (jogador físico P5, acumulador fixo de 5 ms, input lógico e snapshots)
- crates/bananabread-core/src/spatial.rs (índice esparso experimental, fora do loop de gameplay)
- crates/bananabread-core/src/spatial_dense.rs (grid denso CSR experimental, fora do loop de gameplay)
- crates/bananabread-core/src/spatial_stamped.rs (buckets de endereço direto com geração, experimental e fora do loop de gameplay)
- crates/bananabread-core/benches/spatial_broadphase.rs (benchmark sintético do cache de referência, esparso, denso CSR, geração e `AdaptiveDynEntCache` real)
- crates/bananabread-core/benches/spatial_movers.rs (benchmark de movimentação intra-frame contra cache de referência)
- crates/bananabread-core/examples/headless_demo.rs
- crates/bananabread-core/tests/source_physics_oracle.rs
- docs/

### bananabread-core

Há dois contratos independentes no core:

- `World` / `PlayerInput`: contrato P1/P2 integer-only de 60 Hz, posição horizontal em micrômetros, útil como fixture determinística mínima.
- `physics::PhysicsWorld` / `PhysicsInput`: slice P5 source-shaped de jogador 3D, velocidade e falling separados, yaw, salto, estado grounded/falling e snapshots para renderização.

`PhysicsWorld::step_fixed()` avança exatamente um passo nominal de 5 ms. `advance_elapsed_us()` recebe tempo decorrido do host em microssegundos, executa todos os passos completos e preserva o resto inferior a 5 ms. O core não lê relógio de parede nem importa Bevy, wgpu, SDL, APIs do navegador, áudio ou rede. O modelo P5 usa `f64` para transcrever as fórmulas de movimento em ponto flutuante das fontes; isso não altera o contrato inteiro P1/P2.

### Protótipo de broad phase espacial

`src/spatial.rs` implementa um índice 2D de snapshot com AABBs half-open, IDs inteiros estáveis e buckets contíguos ordenados. O rebuild gera e ordena as associações célula/entidade; a consulta localiza o bucket por busca binária. Testes comparam os candidatos contra uma varredura linear.

Ele **não** está ligado a `World::step`. O caminho Sour atualiza cache entries incrementalmente depois que entidades se movem no mesmo frame; um snapshot imutável não reproduz essa semântica. Antes da integração, precisamos de um overlay incremental ou buckets mutáveis, além de testes diferenciais que provem que nenhum collider possível desaparece.

`benches/spatial_broadphase.rs` mede rebuild + queries contra o cache lazy de referência e também a API real do `AdaptiveDynEntCache`, incluindo caminho lazy, construção do índice e counters. Antes de aceitar os tempos, o benchmark exige igualdade dos candidatos ordenados e do checksum por workload. A matriz cronometrada usa bounds estáticos por frame; os testes diferenciais cobrem mutações intra-frame. É um benchmark sintético, não resultado do jogo inteiro. `benches/spatial_movers.rs` complementa a matriz com oito movers em caminhos fechados e comparação de cada lista ordenada antes de cronometrar, preservando cache hits antigos e append tardio após movimento. Detalhes e amostras dos runners em [performance-strategy.md](performance-strategy.md).

### Oracle de fontes P3

tests/source_physics_oracle.rs é um teste de integração, não um módulo de runtime. Ele registra algumas constantes e transcreve fórmulas pequenas observadas nos C++ fixados. Seu objetivo é alertar quando a documentação ou a transcrição divergir dos valores conhecidos.

O oracle **não**:

- executa o C++ original;
- invoca funções de BananaBread/Sour;
- simula octree, materiais, entidades ou colisões;
- prova equivalência numérica em trajetórias;
- fornece física para o jogo.

A análise e os links exatos estão em [movement-reference.md](movement-reference.md).

## Determinismo e relógios

- Um chamado a `World::step()` representa exatamente um tick do contrato P1/P2 de 60 Hz; coordenadas continuam inteiras em micrômetros.
- Um chamado a `PhysicsWorld::step_fixed()` representa um passo P5 de 5.000 µs, isto é, 200 passos/s em escala nominal.
- `PhysicsWorld::advance_elapsed_us()` acumula tempo fornecido pelo host, roda zero ou mais passos completos e retém o restante. O mesmo trace de input por um segundo foi comparado em partições de 30, 60 e 144 FPS.
- O input de P5 é amostrado na borda do frame de apresentação e mantido durante todos os passos liberados por aquele frame.
- O core não consulta relógio de parede. A apresentação pode variar sem alterar a sequência de passos quando o elapsed time total e os inputs amostrados são iguais.
- O P5 usa ponto flutuante para refletir as fórmulas fonte; não promete igualdade bit a bit entre todas as arquiteturas ou runtimes.

A física P5 usa o passo fixo nominal de 5 ms, mas ainda não replica o scheduler original inteiro: `game::scaletime`, clamp temporal de 1–5 ms, eventual time scaling, acumulação/arredondamento e interpolação visual entre `newpos`/`deltapos` permanecem pendentes. As dez subdivisões do movimento do jogador são resolução espacial dentro de cada passo, não dez physics ticks.

Separar explicitamente:

1. **tempo de simulação:** acumulador e passos fixos de 5 ms;
2. **subpassos de colisão:** até dez subdivisões espaciais neste slice, com apenas o plano de chão implementado;
3. **apresentação:** Bevy consome snapshots e acompanha o jogador; interpolação entre snapshots ainda não está implementada;
4. **captura de input:** Bevy transforma teclas em `PhysicsInput`; o core não conhece tipos de input físicos.

## Fronteiras planejadas

Input / Host
- teclado / gamepad / toque
- amostragem e agendamento explícitos
- bananabread-core (headless, determinístico)
- snapshots + eventos semânticos
- Platform / Game Adapter
  - janela nativa + áudio
  - browser / WASM host
  - adaptador de renderer 3D

O core é a fonte do estado de gameplay. O adapter Bevy P5 amostra WASD/setas, Q/E e Space, converte para `PhysicsInput`, envia o elapsed time ao `PhysicsWorld` e aplica `PhysicsSnapshot` ao transform visual. A cena de teste é importada como WorldAsset/WorldAssetRoot via glTF autoral; ela não é um mapa BananaBread nem fornece colisão ao core. O recurso opcional browser-smoke publica telemetria read-only no DOM apenas no adapter WASM para que Playwright valide canvas WebGL2, asset carregado/instanciado e deslocamento via W. O renderer não é autoridade sobre movimento ou estado físico. O core e o adapter compilam para native e `wasm32-unknown-unknown`; execução WebGPU é validada em build, enquanto o smoke interativo cobre WebGL2.

## Próximos contratos

Antes de aumentar o número de crates, definir somente quando a evidência exigir:

- fixtures comparativas de trajetória contra C++ para movimento, aceleração, gravidade e salto;
- estado completo de physent e input: pitch/roll, flags e condições de `game::allowmove`;
- scheduler original, time scaling e interpolação de apresentação;
- rampas, água e transições de material;
- colisão octree, clip planes, MPR/ellipse, mapmodels, entidades/jogadores e resolução por subpassos;
- integração do broad phase adaptativo no caminho de colisão somente depois de preservar o comportamento incremental de `updatedynentcache()`;
- mapa/entidades e carregamento de assets;
- snapshots de renderização e eventos de áudio;
- protocolo de replay e, futuramente, sincronização de rede.

A seleção de matemática vetorial, física, ECS ou renderer deve ser justificada por medições e compatibilidade, não adicionada preventivamente ao core mínimo.

## Regra de dependência

Bevy, Fyrox e wgpu pertencem à camada de apresentação/plataforma. É aceitável que um aplicativo use Bevy e, no futuro, adicione passes customizados ou substitua a camada de render por wgpu direto; nenhuma dessas decisões deve obrigar o core de gameplay a depender da engine gráfica.
