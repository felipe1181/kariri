# Como contribuir

Toda ajuda é bem-vinda: código, documentação, testes, ideias e relatos de bugs. Issues e pull requests podem ser em português ou inglês.

## Antes de começar

- Para correções pequenas, abra o pull request direto.
- Para mudanças na sintaxe ou no comportamento da linguagem, abra antes uma issue de proposta.

## Passo a passo

1. Faça um fork e crie uma branch.
2. Faça a mudança e inclua testes quando ela alterar o comportamento.
3. Rode as verificações:

   ```sh
   cargo fmt --check
   cargo clippy --all-targets -- -D warnings
   cargo test
   ```

4. Abra o pull request explicando o que mudou e por quê.

Ao contribuir, você concorda em licenciar sua contribuição sob a [licença MIT](LICENSE) e em seguir o [código de conduta](CODE_OF_CONDUCT.md).
