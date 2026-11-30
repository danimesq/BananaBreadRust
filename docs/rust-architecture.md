# Arquitetura Rust

**Status:** o core headless P2 existe; P3 adicionou pesquisa comparativa e um oracle de fórmulas em testes. Adaptadores de plataforma e camada 3D ainda não foram escolhidos.

## Estrutura atual

- Cargo.toml
- crates/bananabread-core/Cargo.toml
- crates/bananabread-core/src/lib.rs
- crates/bananabread-core/examples/headless_demo.rs
- crates/bananabread-core/tests/source_physics_oracle.rs
- docs/

### bananabread-core

Responsabilidades atuais:

- manter o contador de ticks e a posição horizontal do jogador;
- receber input lógico explícito por tick;
- resolver controles opostos e movimento diagonal;
- calcular o próximo estado com aritmética inteira;
- expor snapshots para testes, replay e futuros adaptadores.

O crate de produção não importa Bevy, wgpu, SDL, APIs do navegador, relógio de parede, áudio ou rede. Não há alocação necessária para executar um tick.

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

- Um chamado a World::step representa exatamente um tick P1/P2.
- A frequência de 60 Hz pertence ao contrato provisório P1/P2; não é uma afirmação sobre o scheduler original.
- Coordenadas desse primeiro contrato são inteiros em micrômetros.
- A simulação mínima não usa ponto flutuante, números aleatórios, threads ou estado global.
- A mesma sequência ordenada de inputs a partir do mesmo estado deve produzir o mesmo snapshot.
- Overflow é retornado como erro antes de qualquer mutação, preservando o estado anterior.

O P3 encontrou um scheduler de física nominalmente de 5 ms (200 Hz) no BananaBread/Sour, sujeito a time scaling e limitado a 1–5 ms. Há ainda subdivisões espaciais de colisão dentro de um passo de física. Logo, o futuro host deverá separar claramente:

1. **tempo de simulação:** acumulador e passos explícitos de física;
2. **subpassos de colisão:** resolução espacial dentro do passo;
3. **apresentação:** renderização e interpolação entre estados;
4. **captura de input:** eventos físicos convertidos para input lógico por passo.

Não ajustar TICKS_PER_SECOND para 200 de maneira cosmética. Antes, definir a unidade temporal do core e reproduzir o time scaling, a ordem e as fixtures com precisão suficiente. O scheduler de 60 Hz pode continuar como contrato de teste até essa migração ser justificada.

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

O core será a fonte do estado de gameplay. O renderer consome snapshots e dados de apresentação; ele não passa a ser autoridade sobre movimento, colisões ou estado de jogo. Da mesma forma, o host coleta teclado/gamepad/toque e converte esses eventos para input lógico, sem levar tipos específicos de plataforma para o core.

## Próximos contratos

Antes de aumentar o número de crates, definir somente quando a evidência exigir:

- orientação e input relativo a yaw;
- vetor de velocidade, aceleração interpolada, componente de queda e unidades;
- gravidade, salto, estado de chão, rampas, água e transições de material;
- colisão octree, mapmodels, entidades/jogadores e resolução por subpassos;
- mapa/entidades e carregamento de assets;
- snapshots de renderização e eventos de áudio;
- protocolo de replay e, futuramente, sincronização de rede.

A seleção de matemática vetorial, física, ECS ou renderer deve ser justificada por medições e compatibilidade, não adicionada preventivamente ao core mínimo.

## Regra de dependência

Bevy, Fyrox e wgpu pertencem à camada de apresentação/plataforma. É aceitável que um aplicativo use Bevy e, no futuro, adicione passes customizados ou substitua a camada de render por wgpu direto; nenhuma dessas decisões deve obrigar o core de gameplay a depender da engine gráfica.
