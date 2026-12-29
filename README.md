# Kariri

Linguagem de programação compilada, performática e de código aberto, feita no Cariri cearense.

> **Status: pré-alfa.** O projeto está começando. Hoje existe só a base do comando `kariri`; o compilador ainda não foi implementado.

## Objetivos

- Compilar para binário nativo, com desempenho próximo de C, Rust e Go
- Servir para back-end, funções no servidor e, mais adiante, front-end via WebAssembly
- Oferecer concorrência simples e resistente a falhas, inspirada em Erlang
- Ter mensagens de erro claras

## Como experimentar

Você precisa do [Rust](https://www.rust-lang.org/tools/install).

```sh
git clone https://github.com/felipe1181/kariri.git
cd kariri
cargo run -- --help
```

Arquivos da linguagem usam a extensão `.kri`.

## Roteiro

- [x] Base do comando `kariri`
- [ ] Definição da sintaxe
- [ ] Analisador léxico e sintático
- [ ] Verificação de tipos
- [ ] Variáveis, funções, `if`, laços e `print`
- [ ] Geração de binário nativo
- [ ] Concorrência
- [ ] WebAssembly

## Participe

- Quer contribuir? Leia o [CONTRIBUTING.md](CONTRIBUTING.md).
- Precisa de ajuda? Veja o [SUPPORT.md](SUPPORT.md).
- Achou uma falha de segurança? Siga o [SECURITY.md](SECURITY.md).

## Sobre o nome

Kariri é o nome de povos indígenas do Nordeste e está na origem do nome da região do Cariri. O projeto usa o nome com respeito, não fala em nome desses povos e está aberto a ouvir as comunidades Kariri sobre esse uso.

## Licença

[MIT](LICENSE)
