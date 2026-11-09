# Busca exata contra regra de prioridade

Experimento de 2026-11-09, pedido na análise da banca do TCC.

## Para que serve

O artigo já mostra que, no Cenário 6, o MILP e a regra de prioridade ficam próximos. Mas o Cenário 6
tem só cinco tomadas e quase sempre um corte por conflito. Este teste responde: **quando o teto obriga
a cortar algo, com que frequência a busca exata decide diferente da regra de prioridade, e quanto isso
muda o resultado?**

## Como foi feito

- `src/main.rs` inclui por `#[path]`, sem cópia, a busca exata do firmware
  (`firmware/src/solver/solver.rs`, sha256 `bcf06819045012f3...`) e a regra de prioridade do simulador
  (`simulador/src/regras.rs`, sha256 `cf2da5194895b9e1...`). Commit do repositório: `2790814`.
- Cada instância é uma decisão isolada, sem sequência no tempo. Tem uma geladeira e um roteador
  essenciais e as demais tomadas sorteadas do catálogo de aparelhos dos Cenários 1 a 6. Cada uma dessas
  está em uso com probabilidade de 60%.
- Tetos de 2.540 W (circuito de 20 A) e 5.080 W (disjuntor de 40 A); 4, 6, 8, 10 e 13 tomadas.
- Só entram instâncias em que a demanda passa do teto. Alvo de 20.000 por configuração, em até 3 milhões
  de tentativas. Com 4 tomadas e teto de 5.080 W não há instância possível.
- Três conjuntos de pesos: todos 10 (padrão), 3 ou 10 sorteados (como no Cenário 6) e 300, 1.500 ou 3.000
  sorteados (prioridade na escala de watts).
- Semente fixa (splitmix64, `20261109` mais o índice da configuração).
- Em cada instância, o programa confere que as duas decisões cabem no teto e que a busca nunca é pior
  que a regra na função objetivo. Nenhuma conferência falhou.

"Difere" compara o que foi cortado (potência e peso). Trocar um aparelho por um idêntico em outra
posição é desempate e não conta.

"Inversão" é haver um aparelho em uso cortado enquanto outro de peso menor continua ligado.

## Como repetir

```
cd avaliacao/avaliacao-busca-vs-regra
cargo +stable run --release
```

Grava `resultados.csv` (por configuração) e `resumo.csv` (por conjunto de pesos). Roda em cerca de 8 s.
`saida.txt` é a saída da última execução.

## Resultado

| Pesos | Instâncias | Decisões diferem | Busca corta menos | Regra corta menos | Cortes em uso, busca / regra | Uso mantido (W), busca / regra | Inversão, busca / regra |
|---|---|---|---|---|---|---|---|
| Todos 10 | 147.936 | 0,17% | 0,17% | 0% | 1,151 / 1,153 | 2.391 / 2.389 | 0% / 0% |
| 3 ou 10 | 147.907 | 25,27% | 2,15% | 0% | 1,150 / 1,175 | 2.391 / 2.487 | 36,07% / 12,20% |
| 300 a 3.000 | 147.820 | 6,95% | 2,90% | 0% | 1,150 / 1,185 | 2.481 / 2.528 | 25,22% / 19,64% |

Nenhuma carga essencial foi cortada. Com 13 tomadas e teto de 2.540 W, a busca corta menos em 0,41%,
5,97% e 8,09% das instâncias, nessa ordem de pesos.

## Leitura

- Com pesos iguais, as duas decisões são praticamente a mesma.
- Quando diferem, é porque a busca minimiza primeiro o número de aparelhos em uso cortados. Com pesos
  diferentes, ela pode cortar um aparelho de peso alto para poupar dois de peso baixo, e por isso tem
  mais inversões e mantém menos potência em uso.
- A exatidão reduz os cortes em poucos por cento dos casos, e essa vantagem é, por construção, o que
  ela minimiza. O teste não mostra que ela seja melhor para o morador.
- A equivalência entre o modelo com W = 3.000 e a regra, observada no Cenário 6, não vale em geral: em
  decisões com mais de um corte possível, elas diferem em cerca de 7% dos casos.

## Limites

Decisões sorteadas e isoladas, sem rotina nem coordenação entre tomadas: a busca recebe a visão completa
da casa. A probabilidade de uso e o catálogo são escolhas do teste. Só avalia situações de sobrecarga,
que não ocorreram nos Cenários 1 a 4 nem na base REFIT.
