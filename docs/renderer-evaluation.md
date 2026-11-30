# Avaliação do renderer 3D

**Status:** decisão em aberto. Nenhum renderer foi adicionado ao workspace.

O BananaBreadRust pretende compartilhar gameplay Rust entre nativo e WebAssembly. Por isso, escolher o renderer apenas pela qualidade visual em desktop seria um erro: o primeiro teste visual precisa provar o mesmo contrato de cena nos dois alvos, com WebGL2 como baseline web compatível com a linhagem histórica do Sour.

## Candidatos

| Candidato | Vantagens | Custos e riscos | Papel na avaliação |
| --- | --- | --- | --- |
| Bevy 0.20 | Engine Rust completa, ECS, assets, cenas, animação, PBR, pipeline de renderização e ecossistema de plugins. O release 0.20 separa features de API 3D e renderer; há exemplos oficiais WebGL2 e suporte WASM. | Mais opinião/arquitetura para integrar; versões e plugins precisam acompanhar o core; algumas features avançadas não existem na Web. Mesh shaders, por exemplo, não são suportados nas plataformas web. WebGPU deve ser testado separadamente do baseline WebGL2. | Primeiro candidato a protótipo de engine completa; não deve ser dependência do gameplay core. |
| wgpu 30 | API gráfica Rust segura e multiplataforma. Executa em Vulkan, Metal, D3D12 e OpenGL nativamente, e em WebGPU ou WebGL2 via WASM. Dá controle direto sobre render passes, recursos e shaders. | Não é engine: cena, ECS, materiais de alto nível, importação, animação, culling, editor e ferramentas precisam ser construídos ou integrados separadamente. | Plano B se Bevy limitar controle do renderer ou se um pipeline especializado justificar o custo. |
| Fyrox | Engine Rust com editor integrado, renderer PBR, física, animação, scene graph e suporte declarado a WebAssembly. Usa OpenGL 3.3 em desktop e OpenGL ES 3.0 em WASM. | Arquitetura mais centrada em scene graph/framework; validar pipeline, integração e limites de plugins no alvo web. Hot reload de plugins não é suportado em WebAssembly. | Comparador de engine completa, especialmente se editor integrado reduzir bastante o custo de produção de mapas/cenas. |

## Fontes oficiais para a avaliação

- [Bevy 0.20 release](https://bevy.org/news/bevy-0-20/): recursos de renderer, PBR, shaders e limitações web.
- [Bevy WebGL2 examples](https://bevy.org/examples/): demonstrações de cenas 3D executadas no browser com WASM + WebGL.
- [Bevy Cargo features](https://docs.rs/crate/bevy/latest/source/docs/cargo_features.md): coleções 3D, renderer, webgl2 e webgpu em features separadas.
- [wgpu: execução na Web](https://wgpu.rs/doc/wgpu/documentation/platforms/web/index.html): WebAssembly com WebGPU ou WebGL2; o backend WebGL2 tem recursos ausentes em relação a native/WebGPU.
- [Fyrox features](https://fyrox.rs/): engine/editor, PBR, física e alvos anunciados.
- [Fyrox FAQ: APIs gráficas](https://fyrox-book.github.io/introduction/faq.html): OpenGL 3.3 no desktop e OpenGL ES 3.0 no WebAssembly.

## Hipótese inicial

**Começar o spike por Bevy 0.20, mantendo wgpu direto como alternativa de controle e Fyrox como comparador de produtividade.** Isso é uma ordem de experimentação, não uma decisão irreversível de arquitetura.

Bevy é o candidato inicial mais equilibrado para um jogo 3D com ECS, assets, cena, animação e renderer integrados. A decisão muda se o teste mostrar incompatibilidade web importante, custo excessivo de integração ou falta de controle sobre o pipeline necessário para reproduzir os recursos de Cube 2.

Não usar Bevy ECS como estado normativo do jogo só por adotá-lo como renderer. O crate bananabread-core deve continuar compilando e testando sem engine.

## Protocolo do spike

Construir a mesma cena mínima nos candidatos que sobreviverem à leitura técnica:

1. Câmera livre e uma cena estática com geometria, textura, material PBR, iluminação e neblina.
2. Carregamento de glTF e ao menos um asset convertido da linhagem BananaBread, depois de conferir formato, pipeline e licença.
3. Uma entidade controlada por snapshot do core, sem duplicar a autoridade de gameplay dentro do renderer.
4. Build nativo e build WASM no mesmo commit; WebGL2 como baseline obrigatório e WebGPU como segundo backend quando disponível.
5. Resize, foco/retorno de aba, input, carregamento de assets e recuperação de falhas de GPU.
6. Medir tamanho do WASM, tempo de inicialização, memória, tempo de frame, draw calls, uso de GPU e limitações de shader.

Registrar versões exatas de crates, features Cargo, browser, backend gráfico, GPU e comandos de build. Comparar qualidade e capacidade funcional com o mesmo conteúdo e os mesmos critérios.

## Critérios para decidir

- O mesmo contrato de gameplay continua funcionando em builds nativos e WASM.
- WebGL2 não exige uma implementação paralela do jogo.
- Recursos necessários para Cube 2/Sour podem ser expressos sem hacks frágeis.
- A importação de modelos, mapas, materiais e animações é reproduzível.
- O custo de integrar ferramentas e depurar o renderer é aceitável.
- Features avançadas específicas de desktop não se tornam pressupostos do conteúdo do jogo.

Nenhum candidato vence por popularidade ou por uma demo bonita. A escolha final depende do spike e deve ser registrada aqui com evidências e trade-offs.
