# Primeiro contrato verificável de gameplay

**Status:** P1 definido e coberto por testes no primeiro core Rust.  
**Escopo:** um jogador, plano horizontal vazio, sem colisões.

Este contrato existe para provar que BananaBreadRust consegue transformar input lógico em estado de gameplay reproduzível. Ele não declara paridade com a física do BananaBread, Sour ou Cube 2.

## Comportamento

A simulação recebe um quadro de input por tick. O mundo começa na origem e avança a uma taxa fixa de 60 ticks por segundo.

| Regra | Contrato inicial |
| --- | --- |
| Eixos | X/Y horizontais; Z vertical ainda não participa |
| Forward / backward | +Y / -Y |
| Right / left | +X / -X |
| Velocidade cardinal | 6 m/s |
| Distância por tick cardinal | 100.000 µm |
| Movimento diagonal | 70.710 µm por eixo e por tick |
| Teclas opostas | Cancelam-se no mesmo eixo |
| Input neutro | Não altera a posição, mas o tick avança |
| Precisão | Inteiros em micrômetros; sem float ou relógio de parede |
| Frequência | 60 ticks/s, independente do FPS de apresentação |

A distância diagonal por eixo é uma aproximação inteira de 1/√2. A velocidade diagonal total fica abaixo da cardinal por menos de 0,003%, evitando que a diagonal seja mais rápida devido à soma dos eixos.

## Fixture normativa

Com o jogador na origem:

1. Aplicar forward durante 60 ticks.
2. O estado esperado é tick 60 e posição X=0 µm, Y=6.000.000 µm.
3. Reiniciar o mundo e aplicar forward+right durante 60 ticks.
4. O estado esperado é X=4.242.600 µm e Y=4.242.600 µm.

Os testes em crates/bananabread-core/src/lib.rs cobrem esse resultado, cancelamento de controles opostos e repetibilidade de uma mesma sequência de inputs.

## Limites explícitos

Este primeiro slice **não** implementa:

- yaw/câmera e transformação de input relativo à orientação;
- aceleração, atrito, inércia ou velocidade herdada;
- gravidade, queda, salto, chão, rampas ou água;
- colisão com mundo, entidades ou jogadores;
- animação, armas, combate, rede ou renderização.

A ausência desses elementos é intencional. O comportamento atual é uma prova verificável do ciclo input → tick → estado, não uma simulação completa de personagem FPS.

## Próxima comparação com Sour

A revisão de Sour fixada para a pesquisa inicial é [2ed2b492d5491dfaf41fb883e6646c666e0f6035](https://github.com/cfoust/sour/tree/2ed2b492d5491dfaf41fb883e6646c666e0f6035).

Arquivos e pontos de entrada já identificados:

- [game/src/shared/ents.h](https://github.com/cfoust/sour/blob/2ed2b492d5491dfaf41fb883e6646c666e0f6035/game/src/shared/ents.h): physent possui posição, velocidade, componente de queda, dimensões, estado físico, estado de input e estado de chão.
- [game/src/engine/physics.cpp](https://github.com/cfoust/sour/blob/2ed2b492d5491dfaf41fb883e6646c666e0f6035/game/src/engine/physics.cpp): modifyvelocity calcula movimento desejado e aplica interpolação/atrito; modifygravity trata gravidade e dissipação; moveplayer integra velocidade e queda, executa subpassos de colisão e trata água/estado físico; physicsframe agenda os passos da simulação.
- [game/src/fpsgame/fps.cpp](https://github.com/cfoust/sour/blob/2ed2b492d5491dfaf41fb883e6646c666e0f6035/game/src/fpsgame/fps.cpp): updateworld coordena física, input indireto, entidades, armas e atualização de jogadores.

Antes de substituir o contrato mínimo por uma simulação compatível, comparar também a revisão histórica do BananaBread e o upstream Cube 2. Cada regra extraída deve apontar para revisão, arquivo, função e fixture; não inferir gravidade, velocidade ou ordem de atualização a partir de nomes isolados.

## Critério de conclusão do próximo slice

O próximo marco de movimento só será considerado concluído quando houver:

- evidência comparativa documentada para velocidade, aceleração/atrito, salto, gravidade e estado de chão;
- fixtures pequenas com resultados reproduzíveis;
- testes que detectem divergências, sem adaptar o esperado para esconder diferenças;
- distinção explícita entre comportamento documentado na fonte e simplificações próprias.
