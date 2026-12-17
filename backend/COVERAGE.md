# Cobertura do backend

A medição combina as linhas LLVM dos testes Rust nativos e do Worker
WebAssembly executado no `workerd` local. O relatório reúne cada linha por
arquivo e número. O verificador exige 100% das linhas instrumentadas e rejeita
arquivos Rust ausentes.

## Executar

Instale a toolchain Rust do projeto, o alvo WebAssembly e o
`cargo-llvm-cov`. Disponibilize `llvm-cov` e `llvm-profdata` da mesma
versão LLVM usada por `rustc -vV` no PATH. A versão do formato de perfil
WebAssembly é validada pelo coletor em `scripts/wasm-coverage.rs`.

```sh
rustup target add wasm32-unknown-unknown
rustup component add llvm-tools-preview
cargo install cargo-llvm-cov --locked
export PATH="$(rustc --print sysroot)/lib/rustlib/$(rustc -vV | sed -n 's/^host: //p')/bin:$PATH"
pnpm test:backend:coverage
python3 -m unittest discover -s backend/scripts -p 'test*coverage.py'
```

O comando executa o Worker local com D1 e R2 temporários, testa os contratos,
extrai perfis periodicamente para acompanhar trocas de instância e roda os
testes nativos com e sem a feature do Worker. Os relatórios ficam em
`backend/target/coverage/`. O comando termina com erro se faltarem linhas ou
arquivos. O endpoint de extração existe apenas na compilação com a feature
`wasm-coverage` e exige o ambiente local. Os builds normais não a habilitam.

A cobertura é de linhas. Testes de contratos, autorização e efeitos persistidos
continuam necessários para demonstrar comportamento correto.
