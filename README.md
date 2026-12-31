![Kariri Programming Language](docs/assets/kariri.svg)

# Kariri

A compiled, high-performance, open source programming language made in Cariri, Ceará, Brazil.

> **Status: pre-alpha.** The project is just getting started. `kariri check` finds errors in syntax, names and types today, and `kariri run` and `kariri build` compile programs made of functions, numbers, text, records, variants, lists, `if`, `match` and loops.

## Goals

- Compile to native binaries, with performance close to C, Rust and Go
- Support back ends, server functions and, later on, front ends through WebAssembly
- Offer simple, fault-tolerant concurrency inspired by Erlang
- Provide clear error messages

## Try it

You need [Rust](https://www.rust-lang.org/tools/install) and, to run programs, [clang](https://releases.llvm.org/).

```sh
git clone https://github.com/felipe1181/kariri.git
cd kariri
cargo run -- run examples/primes.kri
cargo run -- check examples/tickets.kri
```

Kariri source files use the `.kri` extension. Learn the language in one page with `kariri guide` or [docs/guide.md](docs/guide.md). The grammar is in [docs/syntax.md](docs/syntax.md).

## Roadmap

- [x] Foundation of the `kariri` command
- [x] First version of the syntax
- [x] Lexer and parser
- [x] Type checking
- [x] Variables, functions, `if`, loops and `print`
- [ ] Native binary generation
- [ ] Concurrency
- [ ] WebAssembly
- [ ] Second version of the compiler, written in Kariri itself

## Get involved

- Want to know more? Start with the [documentation](docs/README.md).
- Want to build something? Choose an activity in the [development plan](docs/plan.md) and read [CONTRIBUTING.md](CONTRIBUTING.md).
- Need help? See [SUPPORT.md](SUPPORT.md).
- Found a security issue? Follow [SECURITY.md](SECURITY.md).

## About the name

Kariri is the name of Indigenous peoples of Northeastern Brazil and the origin of the name of the Cariri region. The project uses the name with respect, does not speak on behalf of these peoples, and is open to hearing from Kariri communities about its use.

## License

[MIT](LICENSE)
