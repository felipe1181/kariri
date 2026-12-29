# Kariri

A compiled, high-performance, open source programming language made in Cariri, Ceará, Brazil.

> **Status: pre-alpha.** The project is just getting started. Only the foundation of the `kariri` command exists today; the compiler has not been implemented yet.

## Goals

- Compile to native binaries, with performance close to C, Rust and Go
- Support back ends, server functions and, later on, front ends through WebAssembly
- Offer simple, fault-tolerant concurrency inspired by Erlang
- Provide clear error messages

## Try it

You need [Rust](https://www.rust-lang.org/tools/install).

```sh
git clone https://github.com/felipe1181/kariri.git
cd kariri
cargo run -- --help
```

Kariri source files use the `.kri` extension.

## Roadmap

- [x] Foundation of the `kariri` command
- [ ] Syntax definition
- [ ] Lexer and parser
- [ ] Type checking
- [ ] Variables, functions, `if`, loops and `print`
- [ ] Native binary generation
- [ ] Concurrency
- [ ] WebAssembly

## Get involved

- Want to contribute? Read [CONTRIBUTING.md](CONTRIBUTING.md).
- Need help? See [SUPPORT.md](SUPPORT.md).
- Found a security issue? Follow [SECURITY.md](SECURITY.md).

## About the name

Kariri is the name of Indigenous peoples of Northeastern Brazil and the origin of the name of the Cariri region. The project uses the name with respect, does not speak on behalf of these peoples, and is open to hearing from Kariri communities about its use.

## License

[MIT](LICENSE)
