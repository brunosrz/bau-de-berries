# Cobertura do backend

Os testes nativos cobrem a lógica compartilhada do Worker com a feature
`api/worker-coverage`. Ela permite compilar os handlers no host para testar
funções puras. Bindings JavaScript e D1 exigem o teste de integração do Worker
com Wrangler.

```sh
rustup component add llvm-tools-preview
cargo install cargo-llvm-cov --locked
cargo llvm-cov --manifest-path backend/Cargo.toml --workspace \
  --features api/worker-coverage --json --output-path /tmp/backend-coverage.json
python3 backend/scripts/check-rust-coverage.py /tmp/backend-coverage.json
pnpm cf:test:local
python3 -m unittest discover -s backend/scripts -p 'test_check_rust_coverage.py'
```

O verificador exige 100% das linhas instrumentadas e rejeita arquivos Rust
ausentes. A cobertura nativa não mede a execução do Worker WebAssembly.
Os testes Wrangler validam o comportamento no runtime, sem agregar suas
linhas ao relatório LLVM. O resultado atual ainda está abaixo de 100%.
