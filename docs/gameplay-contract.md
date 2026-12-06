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


## Extensão P5: jogador físico em passo fixo

P5 acrescenta um segundo contrato, sem alterar o contrato integer-only acima:
`bananabread_core::physics::PhysicsWorld`. Esse mundo possui uma entidade de
jogador com posição 3D, velocidade controlada, velocidade de queda separada,
yaw, estado no chão/ar e tempo no ar. A origem física segue a convenção do
`physent` de Sour: posição na altura dos olhos, com os pés em
`z = position.z - eyeheight`.

| Regra | Primeiro slice P5 |
| --- | --- |
| Passo físico nominal | 5.000 µs (200 Hz) |
| Dimensões base | radius 4,1; eyeheight 14; aboveeye 1 |
| Velocidade base | maxspeed 100 unidades de mundo/s |
| Aceleração de movimento | interpolação exponencial da velocidade com fricção 6 no chão e 30 no ar |
| Movimento longitudinal sem strafe (frente/trás) | multiplicador 1,3 no chão; 1,69 no ar |
| Gravidade | 200 unidades/s², armazenada no vetor falling |
| Salto | velocidade vertical mínima de 125 |
| Resolução espacial | 10 subdivisões por passo, somente contra o plano de chão |
| Relógio | acumulador de elapsed µs; resto inferior a 5 ms é preservado |

O adaptador Bevy fornece o tempo decorrido de cada frame de apresentação. O
core executa zero ou mais passos completos de 5 ms e retém o restante. Um mesmo
trace de um segundo é testado em partições de 30, 60 e 144 FPS e deve produzir
o mesmo snapshot de 200 ticks. O input é amostrado na borda do frame e aplicado
a todos os passos que esse frame liberar.

O rate de rotação por teclado de 90 graus/s é uma conveniência do protótipo
P5, não uma constante atribuída à física de Sour. A conversão de Cube units
para metros da malha Bevy também é apenas escala de apresentação.


### Validação do adapter e da cena

O adapter Bevy 0.20.1 cria o jogador visual a partir do snapshot do core e
carrega o chão como um glTF de teste autoral (WorldAsset/WorldAssetRoot). Esse
asset verifica o pipeline de importação e instanciação, mas não é um mapa
BananaBread/Sour e não fornece colisão; o único chão físico neste slice ainda
é o plano analítico em z=0 do PhysicsWorld.

O smoke test automatizado usa Playwright + Chromium com WebGL2/SwiftShader. Ele
verifica que o canvas Bevy tem drawing buffer, que o asset glTF foi buscado e
instanciado, e que pressionar W no canvas altera a posição reportada pelo
snapshot do core. A telemetria DOM existe somente no adapter WASM quando a
feature opcional browser-smoke está habilitada; bananabread-core não usa DOM
nem web-sys. O perfil WASM/WebGPU é compilado separadamente na CI; o teste
interativo atual cobre WebGL2, não execução WebGPU.


**Resultado verificado na CI:** o run [#137](https://github.com/danimesq/BananaBreadRust/actions/runs/47669659972) passou em native, WASM/WebGL2, Playwright/Chromium e WASM/WebGPU. O smoke confirmou o canvas, o carregamento e a instanciação do glTF e a alteração da posição do jogador ao pressionar W. Bevy também consulta um sidecar opcional `p5_ground.gltf.meta`; a ausência dele usa metadados padrão e é tolerada somente depois de o glTF principal responder 200 e a cena instanciar.
### Limites e divergências ainda abertas

O P5 atual usa um plano infinito em z=0. Ainda não implementa octree, clip
planes, paredes, rampas, degraus, água, MPR/ellipse, colisões entre entidades,
callbacks de gameplay, efeitos sonoros ou a interpolação visual do scheduler
original. O acumulador usa passos fixos de 5 ms em escala normal; ainda não
reproduz o time scaling do scheduler de Sour nem o comportamento de
arredondamento/interpolação entre frames.

As fórmulas copiadas são baseadas na revisão Sour pinada em
`movement-reference.md`. A implementação Rust é um primeiro caminho jogável
reduzido, não uma prova de paridade de trajetória ou colisão com o C++.

## Correção de contexto descoberta no P3

Os 60 Hz e os 100 mm por tick acima são valores escolhidos para o teste P1/P2. Eles **não** foram extraídos do BananaBread/Sour e não devem ser usados como constantes de uma física compatível.

Nas revisões comparadas, PHYSFRAMETIME é nominalmente 5 ms (200 Hz), ajustado por time scaling e limitado a 1–5 ms. O movimento do jogador ainda subdivide o deslocamento em passos de colisão. O maxspeed padrão de physent é 100 unidades do mundo por segundo, não 6 m/s. Veja [movement-reference.md](movement-reference.md) para fórmulas, call sites e diferenças entre fontes.

O P1/P2 permanece válido como teste isolado de input → tick → posição; a física de referência será um contrato separado, com escala de mundo, orientação, estado vertical, tempo e colisão próprios.

## Próxima etapa

A comparação P3 está documentada e possui testes-oracle das constantes/fórmulas copiadas para o repositório. O próximo trabalho de física deve construir fixtures de trajetória e colisão a partir de cenários reproduzíveis, sem chamar o oracle de paridade completa nem substituir este contrato provisório silenciosamente.
