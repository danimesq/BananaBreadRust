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

## Correção de contexto descoberta no P3

Os 60 Hz e os 100 mm por tick acima são valores escolhidos para o teste P1/P2. Eles **não** foram extraídos do BananaBread/Sour e não devem ser usados como constantes de uma física compatível.

Nas revisões comparadas, PHYSFRAMETIME é nominalmente 5 ms (200 Hz), ajustado por time scaling e limitado a 1–5 ms. O movimento do jogador ainda subdivide o deslocamento em passos de colisão. O maxspeed padrão de physent é 100 unidades do mundo por segundo, não 6 m/s. Veja [movement-reference.md](movement-reference.md) para fórmulas, call sites e diferenças entre fontes.

O P1/P2 permanece válido como teste isolado de input → tick → posição; a física de referência será um contrato separado, com escala de mundo, orientação, estado vertical, tempo e colisão próprios.

## Próxima etapa

A comparação P3 está documentada e possui testes-oracle das constantes/fórmulas copiadas para o repositório. O próximo trabalho de física deve construir fixtures de trajetória e colisão a partir de cenários reproduzíveis, sem chamar o oracle de paridade completa nem substituir este contrato provisório silenciosamente.
