# Avaliação do renderer 3D

**Status:** decisão em aberto. Nenhum renderer foi adicionado ao workspace.

O BananaBreadRust pretende compartilhar gameplay Rust entre nativo e WebAssembly. Por isso, escolher o renderer apenas pela qualidade visual em desktop seria um erro: o primeiro teste visual precisa provar o mesmo contrato de cena nos dois alvos, com WebGL2 como baseline web e WebGPU como opção avançada.

## A relação entre Bevy e wgpu

Bevy e wgpu não são concorrentes no mesmo nível:

- **Bevy** é a engine/framework: aplicativo, ECS, mundo de renderização, câmera, assets, materiais, pipeline e integração de sistemas.
- **wgpu** é a API gráfica multiplataforma: recursos de GPU, pipelines, shaders, command encoders, render passes e apresentação.
- **Bevy usa wgpu na camada de renderização.** Começar com Bevy, portanto, já começa sobre wgpu, mas através das abstrações e da arquitetura de render do Bevy.

Isso cria três rotas possíveis, não apenas duas:

1. **Bevy padrão:** aproveitar o renderer e as ferramentas integradas, mantendo o core de gameplay independente.
2. **Bevy + wgpu customizado:** manter Bevy como host/ECS/gestor de cena e introduzir render passes, pipelines ou recursos especializados onde o renderer padrão não oferecer controle suficiente.
3. **Renderer próprio em wgpu:** manter um contrato de apresentação independente e controlar diretamente o pipeline gráfico. Se necessário, substituir a camada de renderização sem reescrever o core de gameplay.

A terceira rota é a opção de um dia buscar controle extraordinário: layouts de GPU, recursos, sincronização, passes, buffers, streaming, visibilidade, pipelines e shaders sob responsabilidade direta do projeto. Isso dá liberdade, mas também transfere para nós o custo de construir e manter muita infraestrutura que uma engine já entrega.

## Candidatos

| Candidato | Vantagens | Custos e riscos | Papel na avaliação |
| --- | --- | --- | --- |
| Bevy 0.20 | Engine Rust completa, ECS, assets, cenas, animação, PBR, renderer e ecossistema de plugins. Seu renderer usa wgpu. O release 0.20 inclui caminho WASM e recursos WebGL2/WebGPU. | Mais opinião/arquitetura para integrar; versões e plugins precisam acompanhar o core; algumas features avançadas não existem na Web. Mesh shaders, por exemplo, não são suportados nas plataformas web. | Primeiro candidato a protótipo de engine completa; não deve ser dependência do gameplay core. |
| wgpu 30 direto | API gráfica Rust segura e multiplataforma. Executa em Vulkan, Metal, D3D12 e OpenGL nativamente, e em WebGPU ou WebGL2 via WASM. Dá controle direto sobre render passes, recursos e shaders. | Não é engine: cena, ECS, materiais de alto nível, importação, animação, culling, editor, streaming e ferramentas precisam ser construídos ou integrados separadamente. | Rota de controle máximo; alternativa futura ou protótipo especializado, não decisão antecipada. |
| Bevy + passes próprios | Preserva App/ECS/assets/câmeras e permite assumir partes críticas do pipeline sem abandonar o ecossistema inteiro. | A integração precisa respeitar RenderApp, recursos, sincronização e ciclo de vida do renderer Bevy; não equivale a possuir toda a stack wgpu. | Rota híbrida preferida para aumentar o controle incrementalmente. |
| Fyrox | Engine Rust com editor integrado, renderer PBR, física, animação, scene graph e suporte declarado a WebAssembly. Usa OpenGL 3.3 em desktop e OpenGL ES 3.0 em WASM. | Arquitetura mais centrada em scene graph/framework; validar pipeline, integração e limites de plugins no alvo web. Hot reload de plugins não é suportado em WebAssembly. | Comparador de engine completa, especialmente se editor integrado reduzir bastante o custo de produção de mapas/cenas. |

## WASM: o que está confirmado

- wgpu 30 possui caminho para WebAssembly no browser usando WebGPU ou WebGL2. O backend WebGL2 não oferece todos os recursos disponíveis em plataformas nativas ou em WebGPU.
- Bevy oferece features web webgl2 e webgpu. Na configuração documentada do Bevy 0.20, habilitar webgpu prevalece sobre webgl2; não devemos presumir que uma única build contenha fallback automático entre ambos.
- Tratar WebGL2 e WebGPU como perfis de build distintos até o spike demonstrar outra estratégia. WebGL2 é baseline de compatibilidade; WebGPU é o perfil de recursos mais novos, condicionado ao browser, ao contexto seguro e ao hardware.
- O core de gameplay permanece o mesmo. O host web e o renderer podem variar sem transportar tipos do browser para bananabread-core.

## Fontes oficiais para a avaliação

- [Bevy 0.20 release](https://bevy.org/news/bevy-0-20/): versão de referência desta avaliação e mudanças do renderer.
- [Bevy renderer API](https://docs.rs/bevy_render/0.20.0/bevy_render/): camada de renderização do Bevy.
- [Bevy Cargo features 0.20](https://docs.rs/crate/bevy/0.20.0/source/docs/cargo_features.md): features webgl2, webgpu e o comportamento de precedência entre elas.
- [Bevy WebGL2 examples](https://bevy.org/examples/): exemplos oficiais executados no browser com WASM + WebGL.
- [wgpu 30 platform documentation](https://wgpu.rs/doc/wgpu/): plataformas nativas e WebAssembly, WebGPU/WebGL2 e limitações do backend WebGL2.
- [wgpu API 30](https://docs.rs/wgpu/30.0.0/wgpu/): API gráfica de baixo nível usada pela rota direta e pela camada de render do Bevy.
- [Fyrox features](https://fyrox.rs/): engine/editor, PBR, física e alvos anunciados.
- [Fyrox FAQ: APIs gráficas](https://fyrox-book.github.io/introduction/faq.html): OpenGL 3.3 no desktop e OpenGL ES 3.0 no WebAssembly.

## Hipótese inicial

**Começar o spike por Bevy 0.20; desenhar os contratos de forma que passes customizados e, futuramente, um renderer wgpu independente continuem possíveis.** Fyrox permanece o comparador de produtividade. Isso é uma ordem de experimentação, não uma escolha irreversível.

A separação deve ficar assim:

- bananabread-core: estado e regras do jogo, sem engine gráfica.
- game/app layer: input, janela, ciclo de vida, assets, scene orchestration e integração de plataforma.
- render adapter: contrato de câmera/visibilidade/recursos de apresentação, sem autoridade de gameplay.
- renderer backend: Bevy padrão inicialmente; custom passes depois; wgpu direto se o projeto justificar o custo.

Não usar Bevy ECS como estado normativo do jogo só por adotá-lo como renderer. Da mesma forma, não acoplar snapshots de gameplay a tipos wgpu/Bevy.

## Quando migrar parte ou todo o renderer para wgpu direto

A migração deve ser motivada por evidência concreta, por exemplo:

- o renderer Bevy não permite configurar um formato, layout, recurso ou sincronização necessário;
- a estrutura de passes padrão impede uma técnica gráfica central ao projeto;
- precisamos de controle rigoroso de streaming, alocação, renderização indireta, compute, culling ou lifetime de recursos;
- perfis mostram custo de abstração ou cópias relevantes que um caminho customizado pode eliminar;
- os requisitos de compatibilidade web/native são melhor atendidos por um pipeline específico.

Antes de migrar, medir o custo adicional. Um renderer próprio também passa a responder por gerenciamento de recursos, pipelines, shaders, cache, draw/dispatch scheduling, culling, render graph, resize, recuperação de device loss, sincronização, profiling e compatibilidade entre backends. Controle extraordinário vem com responsabilidade extraordinária.

A preferência é **migração progressiva**: testar primeiro um passe ou subsistema customizado dentro de Bevy; extrair uma interface de renderer independente só quando a experiência mostrar que a abstração atual se tornou limite. Manter o core intacto em qualquer cenário.

## Protocolo do spike

Construir a mesma cena mínima nos candidatos que sobreviverem à leitura técnica:

1. Câmera livre e uma cena estática com geometria, textura, material PBR, iluminação e neblina.
2. Carregamento de glTF e ao menos um asset convertido da linhagem BananaBread, depois de conferir formato, pipeline e licença.
3. Uma entidade controlada por snapshot do core, sem duplicar a autoridade de gameplay dentro do renderer.
4. Build nativo e build WASM no mesmo commit; WebGL2 como baseline obrigatório e WebGPU como perfil separado quando disponível.
5. Um passe customizado em Bevy para medir a rota híbrida.
6. Resize, foco/retorno de aba, input, carregamento de assets e recuperação de falhas de GPU.
7. Medir tamanho do WASM, tempo de inicialização, memória, tempo de frame, draw calls, uso de GPU, uploads, render passes e limitações de shader.

Registrar versões exatas de crates, features Cargo, browser, backend gráfico, GPU e comandos de build. Comparar qualidade e capacidade funcional com o mesmo conteúdo e os mesmos critérios.

## Critérios para decidir

- O mesmo contrato de gameplay continua funcionando em builds nativos e WASM.
- WebGL2 não exige uma implementação paralela do jogo.
- Recursos necessários para Cube 2/Sour podem ser expressos sem hacks frágeis.
- A importação de modelos, mapas, materiais e animações é reproduzível.
- O custo de integrar ferramentas e depurar o renderer é aceitável.
- A rota escolhida permite crescer de Bevy padrão para passes customizados e, se necessário, wgpu direto.
- Features avançadas específicas de desktop não se tornam pressupostos do conteúdo do jogo.

Nenhum candidato vence por popularidade ou por uma demo bonita. A escolha final depende do spike e deve ser registrada aqui com evidências e trade-offs.
