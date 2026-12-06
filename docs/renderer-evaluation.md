# Avaliação e decisão do renderer 3D

**Decisão P4 em 30/11/2026:** Bevy 0.20.1 é o renderer/engine inicial. wgpu 30 continua sendo a rota de controle de baixo nível, primeiro por meio de passes e recursos customizados dentro de Bevy. Fyrox 1.0 permanece como alternativa válida, mas não foi escolhido para a primeira integração.

A decisão é técnica e revisável. O gameplay core não depende de Bevy, Fyrox ou wgpu.

## Resultado do P4

O spike em `crates/bananabread-render-spike` prova o primeiro limite de integração:

1. Bevy coleta teclado e executa o schedule `FixedUpdate` em 60 Hz.
2. O tick chama `bananabread_core::World::step`; Bevy não mantém uma cópia autoritativa da posição.
3. A cena é feita com câmera, luz, plano e cubo gerados por primitivas.
4. Um adaptador lê o snapshot e converte as coordenadas de micrômetros do core para o transform visual.
5. A configuração de CI tenta compilar a mesma fonte para native, WASM/WebGL2 e WASM/WebGPU em jobs separados.

O spike não carrega mapas OGZ, não reproduz a física Sauerbraten, não implementa passes customizados e não mede desempenho. CI de compilação não comprova que o artefato foi executado em um navegador ou em hardware gráfico real; essa validação visual pertence ao P5.

## Estado atual das opções

| Opção | Situação em 30/11/2026 | Decisão |
|---|---|---|
| **Bevy 0.20.1** | Patch mais recente da série 0.20, publicado em 28 de outubro de 2026 (a série 0.20.0 começou em 8 de outubro); engine Rust com ECS, cenas, assets, câmera, PBR, renderer integrado e caminhos WASM/WebGL2/WebGPU. Seu renderer usa wgpu 30. | **Escolhido para a primeira integração.** Menor custo para obter uma engine completa sem transferir estado de gameplay para o renderer. |
| **wgpu 30 direto** | API gráfica Rust multiplataforma: Vulkan, Metal, D3D12 e OpenGL nativamente; WebGPU e WebGL2 no browser por WASM. Não oferece ECS, scene graph, editor, importação de assets ou sistemas de jogo. | **Não é a engine inicial.** Usar dentro de Bevy quando um passe ou recurso justificar controle extra; só considerar renderer autônomo após evidência de limite real. |
| **Fyrox 1.0.0** | Engine estável com editor e CLI de exportação para PC, Android e WASM. O backend gráfico do Fyrox 1.0 usa `fyrox-graphics-gl`, `glow`, glutin/winit no desktop e a rota GL no WASM. | **Alternativa real, não descartada.** Reabrir a comparação se o editor/scene graph reduzir mais trabalho do que a integração ECS/renderer de Bevy ou se WebGL/OpenGLES for suficiente como estratégia gráfica de longo prazo. |

## Por que Bevy venceu a primeira rodada

O objetivo do P4 não é encontrar o renderer com o maior número de recursos isolados. É escolher uma base que permita construir uma engine/jogo 3D enquanto a lógica de gameplay permanece reaproveitável em native e WASM.

Bevy oferece a combinação de ECS, assets, cenas, PBR, animação, câmera, janelas, input e renderer em uma única stack. Seu renderer usa wgpu, então o projeto não abre mão do caminho WebGPU ao começar com Bevy.

A escolha também permite um crescimento em três níveis:

1. **Bevy padrão:** câmera, cena, assets, materiais e renderer integrado.
2. **Bevy + recursos/passes customizados:** manter App/ECS/assets e introduzir pipelines, passes ou buffers especializados.
3. **Renderer próprio em wgpu:** extrair uma camada gráfica independente se o controle do pipeline, profiling ou compatibilidade justificar o custo de manter render graph, cache, culling, streaming, recursos, sincronização e ferramentas.

A terceira opção continua aberta; ela não precisa ser construída antes de o projeto ter uma cena real que exija isso.

## Bevy 0.20.1: detalhes que afetam o projeto

- Bevy 0.20.1 foi publicado em 28 de outubro de 2026; é o patch mais recente da série no momento da decisão.
- A feature `3d` é o perfil escolhido para o spike. Ela inclui o renderer 3D/PBR, câmera, meshes, assets e suporte de plataforma, incluindo a feature `webgl2`.
- `webgpu` é uma feature separada. Quando habilitada, ela prevalece sobre `webgl2`; portanto, o projeto deve manter builds de WASM separadas para baseline WebGL2 e perfil WebGPU.
- O pipeline de shaders do Bevy 0.20.1 adotou WESL. Custom shaders precisam acompanhar essa mudança, em vez de presumir que os dialetos internos antigos de WGSL permanecem compatíveis.
- Mesh shaders foram adicionados, mas não estão disponíveis em plataformas web. Conteúdo compartilhado entre native e browser não pode depender dessa capacidade.
- Bevy exige Rust 1.97.1 ou mais recente. O CI usa a toolchain stable atual.

## wgpu 30: quando sair da abstração

wgpu 30 consegue executar em native e em WASM, escolhendo WebGPU ou WebGL2 no browser. O backend WebGL2 possui limitações em relação a native e WebGPU.

A integração direta só deve ser promovida quando existir um requisito verificável, por exemplo:

- um formato, recurso, layout ou sincronização que o renderer Bevy não expõe;
- controle de streaming, alocação, renderização indireta, compute ou culling que melhore uma medição real;
- um render graph ou pipeline de passes específico que seja difícil de representar de maneira estável no Bevy;
- profiling que demonstre um gargalo atribuível à camada de abstração, e não à cena, aos assets ou ao hardware.

O primeiro passo deve ser um passe customizado em Bevy. Uma implementação totalmente independente é a alternativa posterior, não um objetivo obrigatório.

## Fyrox 1.0: por que continua no radar

Fyrox já não deve ser descrito como uma engine em fase experimental: a linha 1.0 está estável. O export CLI oficial aceita `--target-platform wasm` e `--build-target wasm32-unknown-unknown`; a documentação do release diz que os builds WASM foram testados nesse target.

Seu editor integrado, scene graph, ferramentas de animação e pipeline de exportação são vantagens reais. A diferença estratégica é gráfica: Fyrox 1.0 usa `fyrox-graphics-gl`, apoiado por `glow` e OpenGL/OpenGLES, em vez da API wgpu/WebGPU escolhida como rota de evolução neste projeto. Isso não o torna tecnicamente inferior; torna-o uma aposta diferente.

Reabrir Fyrox caso a produtividade do editor e o pipeline de produção de mapas/cenas superem a necessidade de construir a estratégia gráfica em torno de wgpu. O projeto ainda não fez um spike de gameplay em Fyrox, então não há benchmark direto de produtividade ou desempenho.

## Configuração efetiva do spike

`crates/bananabread-render-spike/Cargo.toml` fixa Bevy em `=0.20.1`, usa `default-features = false` e habilita `3d`. Isso evita habilitar áudio/UI não necessários para a primeira cena.

O profile WebGL2 usa a feature `3d` padrão do spike. O profile WebGPU adiciona `--features webgpu`. A core crate continua sendo uma dependência unidirecional: o renderer importa o core, nunca o contrário.

### Native

```bash
cargo run -p bananabread-render-spike
```

### WASM / WebGL2

```bash
rustup target add wasm32-unknown-unknown
cargo check -p bananabread-render-spike --target wasm32-unknown-unknown
cargo build --release -p bananabread-render-spike --target wasm32-unknown-unknown
```

### WASM / WebGPU

```bash
cargo check -p bananabread-render-spike --target wasm32-unknown-unknown --features webgpu
cargo build --release -p bananabread-render-spike --target wasm32-unknown-unknown --features webgpu
```

O HTML inicial encontra-se em `crates/bananabread-render-spike/web/index.html`. Para servir no browser, gerar os bindings com uma versão de `wasm-bindgen-cli` que corresponda à versão da crate resolvida pelo Cargo e servir o diretório resultante em HTTP local/HTTPS. WebGPU requer secure context e suporte no browser/GPU.

## Validação: o que foi e não foi provado

- [x] A arquitetura do core continua sem dependência gráfica.
- [x] A integração de input → tick do core → transform visual está implementada no spike.
- [x] A CI verifica compilação native, WASM/WebGL2 e WASM/WebGPU.
- [ ] Execução visual nativa em hardware real.
- [ ] Execução visual em browser com WebGL2.
- [ ] Execução visual em browser com WebGPU.
- [ ] Medição comparativa de tamanho WASM, startup, memória, frame time e draw calls.
- [ ] Teste de cena/asset de origem BananaBread ou Cube 2.

O P4 escolhe a base de engine e prova a fronteira de compilação. P5 deverá validar a execução visual, o carregamento de assets e a entidade controlada por snapshot nos alvos native e browser.

## Fontes oficiais

- [Bevy 0.20.1 release](https://github.com/bevyengine/bevy/releases/tag/v0.20.1): release, WESL, mesh shaders e outros recursos.
- [Bevy Cargo features 0.20](https://github.com/bevyengine/bevy/blob/v0.20.1/Cargo.toml): composição da feature `3d`, suporte WebGL2 e precedência da feature WebGPU.
- [Bevy examples, WebGL2/WebGPU](https://github.com/bevyengine/bevy/blob/v0.20.1/examples/README.md): build WASM, perfis de API e requisitos do browser.
- [wgpu 30 platform documentation](https://wgpu.rs/doc/wgpu/documentation/platforms/web/index.html): execução WebAssembly, WebGPU e WebGL2.
- [wgpu 30 API](https://docs.rs/wgpu/30.0.0/wgpu/): API gráfica multiplataforma.
- [Fyrox 1.0 release notes](https://fyrox.rs/blog/post/fyrox-game-engine-1-0-0/): release estável e export CLI, incluindo WASM.
- [Fyrox 1.0 graphics backend](https://github.com/FyroxEngine/Fyrox/tree/v1.0.0/fyrox-graphics-gl): backend `glow` OpenGL/OpenGLES.
