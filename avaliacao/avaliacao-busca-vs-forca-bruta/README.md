# Busca exata contra força bruta

Experimento de 2026-11-11, estendido em 2026-11-12 de 9 para 16 tomadas. Refaz a conferência citada no artigo (Seção "Solver Embarcado"), cujo
programa original, de 2026-10-27, não foi guardado.

## Para que serve

Responde a uma pergunta: **a busca do firmware encontra mesmo o ótimo do modelo?** Para isso, compara
o `Z` que ela devolve com o menor `Z` entre todas as `3^n` atribuições de estados (OFF, STD ou ON
para cada tomada).

## Como foi feito

- `src/main.rs` inclui por `#[path]`, sem cópia, a busca exata do firmware
  (`firmware/src/solver/solver.rs`, sha256 `bcf06819045012f3...`). Commit do repositório: `ac03a05`.
- A força bruta não reaproveita nada do solver. Ela aplica as restrições e a função objetivo como
  estão escritas no artigo: R2 (teto, com `max(P_max - L, 0)`), R3b (STD só ociosa, ON só em uso),
  R4 (`F_i` proíbe STD), e as penalidades `beta` (R3, OFF em uso) e `gamma` (R5, ON fora do horário).
- 4.810 instâncias, de 2 a 16 tomadas: 500 para cada tamanho de 2 a 9, 200 de 10 a 12, 100 com 13,
  50 com 14 e 30 com 15 e com 16. Os tamanhos grandes levam menos porque a enumeração cresce com
  `3^n`: com 16 tomadas são 43.046.721 atribuições por instância. No total, 2.288.736.990
  atribuições enumeradas.
- As 4.000 instâncias de 2 a 9 tomadas são as mesmas da primeira versão (mesma semente, mesma
  ordem) e deram as mesmas linhas.
- Cada tomada sorteia potência e espera de um catálogo dos Cenários 1 a 6 (um quarto delas com um
  desvio, para não ficar só em valores redondos), em uso com 65% de chance, `F_i` com 20%, fora do
  horário com 10%, e peso entre 1, 3, 10, 100, 3.000 e `M = 10^9`.
- Teto: em 75% das instâncias fica entre 5% e 94% da demanda, o que obriga a busca a rodar. O resto
  se divide entre teto folgado, teto igual à demanda, teto zero e carga fixa `L` sorteada.
- Semente fixa (splitmix64, `20261111`).

Três conferências por instância:

1. a solução do firmware respeita as restrições do artigo;
2. o `Z` que o firmware informa é o `Z` da solução que ele devolveu;
3. esse `Z` é o mínimo da enumeração (diferença relativa de até `10^-9`).

## Resultado

| Tomadas | Instâncias | Com teto ativo | Z diferente | Solução inviável | Z inconsistente |
|---|---|---|---|---|---|
| 2 | 500 | 417 | 0 | 0 | 0 |
| 3 | 500 | 405 | 0 | 0 | 0 |
| 4 | 500 | 416 | 0 | 0 | 0 |
| 5 | 500 | 399 | 0 | 0 | 0 |
| 6 | 500 | 416 | 0 | 0 | 0 |
| 7 | 500 | 422 | 0 | 0 | 0 |
| 8 | 500 | 414 | 0 | 0 | 0 |
| 9 | 500 | 414 | 0 | 0 | 0 |
| 10 | 200 | 163 | 0 | 0 | 0 |
| 11 | 200 | 173 | 0 | 0 | 0 |
| 12 | 200 | 173 | 0 | 0 | 0 |
| 13 | 100 | 86 | 0 | 0 | 0 |
| 14 | 50 | 39 | 0 | 0 | 0 |
| 15 | 30 | 28 | 0 | 0 | 0 |
| 16 | 30 | 30 | 0 | 0 | 0 |
| Total | 4.810 | 3.995 | 0 | 0 | 0 |

A busca obteve o mesmo `Z` da força bruta nas 4.810 instâncias, 3.995 delas com o teto abaixo da
demanda. A maior diferença relativa foi zero até 15 tomadas e `1,6 x 10^-16` com 16, que é
arredondamento de ponto flutuante na soma (a tolerância é `10^-9`).

## O teste pega um solver errado?

Sim. Com uma cópia do `solver.rs` em que a busca foi desligada (fica só a partida gulosa), o mesmo
programa acusou 34 instâncias com `Z` acima do mínimo e saiu com código 1. A cópia alterada ficou
fora do repositório. Essa contraprova foi feita na versão de 2 a 9 tomadas e não foi repetida
depois da extensão.

## Limites

- Confere o valor ótimo `Z`, não o desempate entre soluções de mesmo `Z`.
- Vai até 16 tomadas, que é até onde o artigo afirma otimalidade. Acima disso a busca pode parar no
  limite de 200 mil nós.
- De 14 a 16 tomadas são poucas instâncias (50, 30 e 30), pelo custo da enumeração.

## Como repetir

```
cd avaliacao/avaliacao-busca-vs-forca-bruta
cargo run --release
```

Leva cerca de 1 minuto (58 s no PC do dono). Grava `saida.txt` e `resultados.csv` e sai com código 1 se alguma conferência
falhar.
