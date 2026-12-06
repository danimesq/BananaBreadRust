# Comparação do caminho de movimento: BananaBread × Sour

**Status P3/P5:** a pesquisa comparativa e o oracle de fórmulas permanecem concluídos; P5 adiciona um primeiro runtime de jogador físico no core, restrito a um chão plano. Não há paridade integral de movimento ou colisão.

Este documento registra a evidência disponível nas duas revisões fixadas. Ele não trata Sour como autoridade histórica automática e não afirma paridade de trajetória.

## Revisões fixadas

| Projeto | Revisão | Arquivo principal |
| --- | --- | --- |
| Sour | 2ed2b492d5491dfaf41fb883e6646c666e0f6035 | game/src/engine/physics.cpp |
| BananaBread | 455191d2e289f6d67f22c9ec44477ff0814d9aa3 | cube2/src/engine/physics.cpp |

Pontos de entrada:

- [Sour: physent e estado físico](https://github.com/cfoust/sour/blob/2ed2b492d5491dfaf41fb883e6646c666e0f6035/game/src/shared/ents.h)
- [Sour: physics.cpp](https://github.com/cfoust/sour/blob/2ed2b492d5491dfaf41fb883e6646c666e0f6035/game/src/engine/physics.cpp)
- [Sour: updateworld](https://github.com/cfoust/sour/blob/2ed2b492d5491dfaf41fb883e6646c666e0f6035/game/src/fpsgame/fps.cpp)
- [BananaBread: physics.cpp vendorizado em cube2](https://github.com/kripken/BananaBread/blob/455191d2e289f6d67f22c9ec44477ff0814d9aa3/cube2/src/engine/physics.cpp)
- [BananaBread: updateworld](https://github.com/kripken/BananaBread/blob/455191d2e289f6d67f22c9ec44477ff0814d9aa3/cube2/src/fpsgame/fps.cpp)

A revisão BananaBread acima contém a linhagem Cube 2 incorporada ao repositório. Uma análise independente de uma revisão standalone do upstream Cube 2 permanece dentro de P0.

## Estado do jogador

O physent da Sour contém, entre outros campos:

- o: posição;
- vel: velocidade controlada por input;
- falling: componente separada de gravidade/queda;
- yaw, pitch, roll: orientação;
- maxspeed: velocidade máxima em unidades do mundo por segundo, padrão 100 no construtor base;
- floor: normal da superfície sob o jogador;
- timeinair, inwater, jumping, move, strafe;
- physstate, com estados PHYS_FLOAT, PHYS_FALL, PHYS_SLIDE, PHYS_SLOPE, PHYS_FLOOR, PHYS_STEP_UP, PHYS_STEP_DOWN e PHYS_BOUNCE.

Isso é muito mais estado do que o contrato P1/P2 atual, que só possui posição horizontal e contador de tick.

## Constantes observadas

Na revisão Sour fixada, physics.cpp declara:

| Constante | Valor | Papel |
| --- | ---: | --- |
| PHYSFRAMETIME | 5 ms | passo físico nominal |
| JUMPVEL | 125 | alvo mínimo de velocidade vertical após salto |
| GRAVITY | 200 | magnitude usada pelo termo gravitacional |
| FLOORZ | 0,867 | limiar de normal para chão |
| SLOPEZ | 0,5 | limiar de rampa/estado inclinado |
| WALLZ | 0,2 | limiar de classificação de parede |
| STAIRHEIGHT | 4,1 | altura usada no algoritmo de degraus |

O physent base define maxspeed=100. Isso é uma unidade do mundo do Cube 2 por segundo. Não converter diretamente para metros, micrômetros ou a escala arbitrária do teste P1/P2 sem uma decisão explícita de unidade e escala do mapa.

## Caminho de atualização

### updateworld

game/src/fpsgame/fps.cpp coordena o mundo. A chamada physicsframe() agenda o trabalho físico antes da sequência de updates de gameplay. O jogador local é movido mais adiante com moveplayer(player1, 10, true).

O argumento moveres=10 é a precisão de resolução de colisão usada dentro do deslocamento. Não significa 10 ticks de gameplay nem 10 frames por segundo.

### physicsframe

O caminho observado usa PHYSFRAMETIME=5 ms nominalmente. O tempo escalado é limitado a 1–5 ms e o scheduler pode produzir zero ou múltiplos passos entre frames de apresentação, atualizando physsteps e lastphysframe. Sour obtém a escala por game::scaletime; BananaBread usa gamespeed diretamente.

Portanto, o passo nominal é 200 Hz em escala normal, não 60 Hz. A frequência efetiva pode variar com o time scaling, limitada pelo código a 1–5 ms.

### moveplayer

O fluxo, em ambas as revisões, é estruturalmente semelhante:

1. Consultar o material na região do corpo e identificar água/líquido.
2. Identificar o estado de movimento livre (editor/espectador).
3. Aplicar gravidade via modifygravity, salvo no modo de movimento livre.
4. Atualizar a velocidade desejada e o estado de salto via modifyvelocity.
5. Calcular o deslocamento a partir de velocidade e queda, multiplicado pelo tempo em segundos.
6. Em água, reduzir pela metade o vetor inteiro de velocidade antes de somar o vetor falling; a componente de queda não recebe esse fator de 0,5.
7. Em movimento livre, aplicar o deslocamento diretamente; em jogo normal, dividir o deslocamento em subpassos de colisão e tentar resolver obstáculos/sliding.
8. Atualizar cache de entidades e transições de água; processar saída/entrada em líquido e materiais de morte.

## Velocidade, atrito e aceleração efetiva

modifyvelocity constrói um vetor desejado a partir de yaw/pitch e dos eixos move/strafe, normaliza a direção e multiplica por maxspeed.

Para jogadores fora da água e fora do modo livre, a velocidade desejada recebe multiplicadores:

- 1,3 quando há movimento longitudinal (para frente ou para trás, `move != 0`) sem strafe (`strafe == 0`);
- outro 1,3 quando physstate < PHYS_SLOPE.

Assim, o alvo pode ser 1,69 × maxspeed em estado PHYS_FALL com movimento longitudinal sem strafe, mas somente 1,3 × maxspeed em chão plano. O bônus também se aplica ao movimento para trás; movimento diagonal não recebe o primeiro multiplicador.

A velocidade atual não salta instantaneamente para esse alvo. O código usa interpolação exponencial:

v_next = target + (v_current - target) × (1 - 1/friction)^(curtime/20)

A variável friction vale 30 em estado normal, 6 em slope/floating e 20 em água. Isso produz uma aproximação progressiva do alvo, não uma aceleração constante em unidades por segundo ao quadrado.

## Gravidade, salto, água e chão

- modifygravity adiciona gravidade vertical quando o estado é PHYS_FALL. Em rampas, projeta a direção descendente no plano da superfície.
- A queda é guardada separadamente em falling, podendo receber dissipação em água e em rampas/chão inclinado.
- O salto usa vel.z = max(vel.z, JUMPVEL) quando a condição de estado permite o salto.
- Na entrada em água, a velocidade existente é dividida por 8; a contribuição de velocidade para o deslocamento é reduzida pela metade.
- Em água, a dissipação do vetor de queda usa fric=2; em slope, usa fric=6 ponderado pela normal do chão.
- A consulta de material e a atualização de inwater ocorrem no próprio moveplayer, e sons/eventos são disparados nas transições.

Essas regras dependem do estado anterior, da normal de chão, do input permitido, dos materiais e da posição. Não são adequadamente representadas por um único gravity e um vetor velocity.

## Colisões e degraus

A física não testa somente uma caixa simples. O caminho passa por collide, percorrendo geometria octree e objetos do mapa, além de colisões com jogadores/entidades. A resolução utiliza normais de contato, sliding, projeção de velocidade/queda no obstáculo, detecção do chão e transições de physstate.

findfloor, landing, falling, slideagainst, switchfloor, trystepup e trystepdown formam parte do caminho. STAIRHEIGHT e os limiares FLOORZ, SLOPEZ e WALLZ participam da classificação e da tentativa de subir/descer degraus.

Dentro de moveplayer, o deslocamento é dividido por moveres. Quando uma tentativa colide, o código pode repetir uma parte do loop até o limite de colisões previsto. Isso é resolução espacial em um passo temporal, não um scheduler alternativo.

## Diferenças observadas entre as revisões

| Área | BananaBread fixado | Sour fixado |
| --- | --- | --- |
| Movimento e gravidade | Fórmulas de modifyvelocity, modifygravity e moveplayer presentes | Fórmulas equivalentes no caminho principal |
| Salto | O trecho comparado não verifica game::allowmove(pl) dentro das duas condições de salto | O salto verifica game::allowmove(pl) |
| Tempo no ar | Soma curtime sem o limite encontrado na Sour | Limita timeinair a 1000 ms |
| Time scaling no scheduler | Usa gamespeed | Usa game::scaletime(PHYSFRAMETIME) |
| Agendamento e interpolação | Passos físicos e interpolação entre posições | Estrutura correspondente, com a escala de tempo da camada Sour |

Essas diferenças são evidência das revisões comparadas, não uma conclusão sobre toda a história do Cube 2 ou sobre todas as configurações de jogo.

## O que P3 colocou no Rust

crates/bananabread-core/tests/source_physics_oracle.rs contém valores e fórmulas de referência transcritos:

- constantes de passo, gravidade, salto e limites de piso/rampa/parede;
- multiplicadores de velocidade desejada;
- fator exponencial de interpolação da velocidade;
- atualização de velocidade vertical por salto;
- contribuição de gravidade por passo;
- dissipação e redução de velocidade ao entrar/estar em água;
- relação entre o passo temporal e a subdivisão espacial de colisão.

O oracle é deliberadamente pequeno e isolado em testes. Ele valida que a transcrição documentada permanece estável; não executa C++, não cria fixtures binárias de trajetória e não prova paridade numérica ou de colisão.


## Implementação inicial P5 no core

`crates/bananabread-core/src/physics.rs` adiciona um `PhysicsWorld`
headless com um jogador que tem posição 3D, velocidade `vel`, vetor
`falling`, yaw, estado grounded/falling e tempo no ar. O jogador inicia
apoiado num plano de teste e usa as dimensões base do `physent` fixado
(radius 4,1; eyeheight 14; aboveeye 1).

O caminho de cada passo de 5 ms segue a ordem estrutural observada em
`moveplayer`: atualiza gravidade, modifica velocidade por input, calcula
deslocamento somando `vel + falling` e subdivide o movimento em dez tentativas.
O protótipo inclui a interpolação exponencial de velocidade, o multiplicador
de movimento longitudinal sem strafe, a gravidade e o impulso de salto. A única colisão é um plano
horizontal infinito que impede os pés de atravessarem z=0.

O host passa elapsed time em microssegundos ao acumulador do core. Ele roda
zero ou mais passos completos de 5 ms por frame de apresentação e guarda o
restante. Testes repetem um mesmo trace de um segundo com 30, 60 e 144 FPS e
comparam o snapshot final; isso valida independência da partição de render,
não identidade do scheduler original.

O controle Q/E aplica 90 graus/s como taxa local do protótipo; não é uma
constante identificada no physent de origem. A escala 0,1 usada para desenhar
Cube units em metros Bevy também é somente visual.

**Não portado:** colisão com geometria octree, paredes, rampas, degraus,
água/material, clip planes, MPR/ellipse, colisões entre players/entidades,
eventos de gameplay, callbacks, som e interpolação visual original. O
acumulador ainda não reproduz `game::scaletime`, o clamp de 1–5 ms e a
interpolação do scheduler Sour. As dez subdivisões não são dez physics ticks.

## Próximas perguntas e trabalho pendente

- Fixar e comparar uma revisão standalone de upstream Cube 2.
- Descobrir a escala real das unidades de mapa e os valores de maxspeed para as classes de personagem nos modos relevantes.
- Criar cenários de referência com mapa vazio, chão plano, rampa, parede, degrau, água e colisão entre entidades.
- Obter snapshots reproduzíveis da implementação de origem ou uma harness de comparação que permita validar trajetórias.
- Portar as funções de movimento para Rust em etapas, definindo primeiro o modelo de tempo, as unidades, a aritmética e as regras de arredondamento.
- Só então promover os testes de transcrição a fixtures de compatibilidade e declarar o nível de paridade alcançado.

**Conclusão P3:** o caminho do código foi mapeado e as principais constantes/fórmulas já possuem um oracle de regressão. A física jogável, a escala do mundo, a comparação de trajetórias e a paridade de colisões continuam pendentes.
