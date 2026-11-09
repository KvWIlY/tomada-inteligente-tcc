"""Robustez do Cenario 6 (teto disputado entre tomadas gerenciadas), 2026-11-08.

Tres grupos de rodadas, cada um com as quatro formas de decisao (milp, centralizado, regra e
prioridade), a partir do c6-milp.toml usado no artigo:

  ref      rotina original: tem que reproduzir a tabela do artigo (4.680 / 32 / 2 / 122 passos)
  retry    o morador tenta de novo: cada uso que o modelo nega no c6 comeca quando volta a caber
  sorteio  rotinas sorteadas, sementes 1-30, com o mesmo sorteio dos Cenarios 1-4: inicio +-30 min
           (micro-ondas +-15) e duracao +-30% (micro-ondas +-50%)

Uso: python robustez.py ref|retry|sorteio|resumir
Guarda uma linha por rodada em resultados.csv e apaga bases e rastros (a semente reproduz).
Disjuntor e uso negado medidos como no teto.py e no disjuntor.py do artigo.
"""
import csv
import json
import re
import statistics
import subprocess
import sys
import tomllib
from pathlib import Path

AQUI = Path(__file__).resolve().parent
SIM = AQUI.parents[1] / "simulador/target/release/simulador.exe"
FONTE = AQUI.parent / "avaliacao-busca-exata/c6-milp.toml"
DISJUNTOR = 2540
DECISOES = ["milp", "centralizado", "regra", "prioridade"]
ALTA = {"air-fryer", "microondas"}  # W = 10, os que o morador prioriza
RETRY = {  # primeiro instante em que o uso negado volta a caber
    "air-fryer": '["12:20-12:40", "19:00-19:30"]',
    "microondas": '["07:10-07:13", "12:15-12:18", "19:30-19:33"]',
}
CAMPOS = ["caso", "grupo", "decisao", "semente", "digest", "conflitos_base", "passos_base", "passos_acima",
          "episodios", "maior_s", "pico_in", "neg_min_alta", "neg_usos_alta", "neg_min_baixa", "neg_usos_baixa",
          "afetados", "usos", "critica_off", "botoes_dia"]
T29 = 2.045


def escreve_caso(nome, decisao, base, semente=None, janelas=None):
    blocos = FONTE.read_text(encoding="utf-8").split("[[grupo]]")
    for i, b in enumerate(blocos):
        if i and 'perfil = "janelas"' in b:
            g = re.search(r'nome = "([^"]+)"', b).group(1)
            if janelas and g in janelas:
                b = re.sub(r"janelas = .*", f"janelas = {janelas[g]}", b)
            if semente is not None:
                mo = g == "microondas"
                b = b.rstrip("\n") + f"\nvariacao_min = {15 if mo else 30}\nvariacao_duracao = {0.5 if mo else 0.3}\n"
            blocos[i] = b
    t = "[[grupo]]".join(blocos)
    t = t.replace('nome = "c6-milp"', f'nome = "{nome}"', 1).replace('decisao = "milp"', f'decisao = "{decisao}"')
    t = t.replace('arquivo = "c6-cozinha.csv"', f'arquivo = "{base}"')
    if semente is not None:
        t = t.replace("passo_s = 10\n[casa]", f"passo_s = 10\nsemente = {semente}\n[casa]")
    (AQUI / f"{nome}.toml").write_text(t, encoding="utf-8", newline="\n")
    return tomllib.loads(t)


def sim(*args):
    subprocess.run([str(SIM), *args], cwd=AQUI, check=True, capture_output=True)


def analisa(pasta, caso):
    lim = {g["nome"]: g.get("limiar_uso_w", 15) for g in caso["grupo"]}
    ligadas, todas, em_uso = {}, {}, {}
    neg = {True: [0.0, 0], False: [0.0, 0]}
    usos = afetados = critica = 0
    with open(pasta / "rastro.csv", encoding="utf-8") as f:
        for l in csv.DictReader(f):
            n, b, off, k = l["tomada"], float(l["base_w"]), l["estado"] == "OFF", int(l["passo"])
            ligadas[k] = ligadas.get(k, 0.0) + (0.0 if off else b)
            todas[k] = todas.get(k, 0.0) + b
            critica += off and n == "geladeira"
            if b > lim.get(n, 15):
                if n not in em_uso:
                    em_uso[n] = [0, 0]
                    usos += 1
                em_uso[n][0] += 1
                em_uso[n][1] += off
                if off:
                    neg[n in ALTA][0] += 10 / 60
            elif n in em_uso:
                p, o = em_uso.pop(n)
                afetados += o > 0
                neg[n in ALTA][1] += o == p

    def eps(serie):
        out, d, pico = [], 0, 0.0
        for k in sorted(serie) + [None]:
            v = serie[k] if k is not None else 0.0
            if v > DISJUNTOR + 1e-6:
                d, pico = d + 10, max(pico, v / DISJUNTOR)
            elif d:
                out.append((d, pico))
                d, pico = 0, 0.0
        return out

    e, b = eps(ligadas), eps(todas)
    with open(pasta / "tomadas.csv", encoding="utf-8") as f:
        botoes = sum(int(t["botoes_usar_agora"]) for t in csv.DictReader(f))
    return dict(conflitos_base=len(b), passos_base=sum(d for d, _ in b) // 10,
                passos_acima=sum(d for d, _ in e) // 10, episodios=len(e),
                maior_s=max((d for d, _ in e), default=0), pico_in=round(max((p for _, p in e), default=0.0), 3),
                neg_min_alta=round(neg[True][0]), neg_usos_alta=neg[True][1],
                neg_min_baixa=round(neg[False][0]), neg_usos_baixa=neg[False][1],
                afetados=afetados, usos=usos, critica_off=critica, botoes_dia=round(botoes / 30, 2))


def rodar(grupo, sufixo, semente=None, janelas=None):
    base = f"{grupo}{sufixo}.csv"
    linhas = []
    for i, d in enumerate(DECISOES):
        nome = f"{grupo}{sufixo}-{d}"
        caso = escreve_caso(nome, d, base, semente, janelas)
        if i == 0:
            sim("gerar-base", "--forcar", f"{nome}.toml")
        sim("rodar", "--realimentar", "--rastro", f"{nome}.toml")
        pasta = sorted((AQUI / "rodadas" / nome).glob("2*"))[-1]
        r = json.loads((pasta / "resumo.json").read_text(encoding="utf-8"))
        linhas.append(dict(caso=nome, grupo=grupo, decisao=d, semente=semente if semente is not None else "",
                           digest=r.get("digest", "")[7:19], **analisa(pasta, caso)))
        for arq in ("rastro.csv", "passos.csv", "eventos.csv"):
            (pasta / arq).unlink(missing_ok=True)
    (AQUI / base).unlink(missing_ok=True)
    return linhas


def grava(linhas):
    saida = AQUI / "resultados.csv"
    novo = not saida.exists()
    with open(saida, "a", encoding="utf-8", newline="") as f:
        w = csv.DictWriter(f, fieldnames=CAMPOS)
        if novo:
            w.writeheader()
        w.writerows(linhas)
    for l in linhas:
        print(l["caso"], "acima", l["passos_acima"], "maior", l["maior_s"], "pico", l["pico_in"],
              "neg alta", l["neg_min_alta"], "neg baixa", l["neg_min_baixa"], "conflitos", l["conflitos_base"], flush=True)


def resumir():
    with open(AQUI / "resultados.csv", encoding="utf-8") as f:
        ls = list(csv.DictReader(f))
    for l in ls:
        if l["grupo"] != "sorteio":
            print({k: l[k] for k in CAMPOS if k not in ("semente", "caso")})
    so = [l for l in ls if l["grupo"] == "sorteio"]
    for d in DECISOES:
        g = [l for l in so if l["decisao"] == d]
        if not g:
            continue
        print(f"\nsorteio {d} ({len(g)} sementes)")
        for k in CAMPOS[5:]:
            v = [float(l[k]) for l in g]
            ic = T29 * statistics.stdev(v) / len(v) ** 0.5 if len(v) == 30 else float("nan")
            print(f"  {k:15} media {statistics.mean(v):9.2f} IC95 +-{ic:7.2f}  min {min(v):9.2f}  max {max(v):9.2f}")
    # comparacao semente a semente
    por = {}
    for l in so:
        por.setdefault(l["semente"], {})[l["decisao"]] = l
    completas = [p for p in por.values() if len(p) == 4]
    if completas:
        for nome, chave in (("milp < regra em passos acima", lambda p: float(p["milp"]["passos_acima"]) < float(p["regra"]["passos_acima"])),
                            ("milp <= prioridade em passos acima", lambda p: float(p["milp"]["passos_acima"]) <= float(p["prioridade"]["passos_acima"])),
                            ("milp mesmo uso negado do centralizado", lambda p: p["milp"]["neg_min_alta"] == p["centralizado"]["neg_min_alta"] and p["milp"]["neg_min_baixa"] == p["centralizado"]["neg_min_baixa"])):
            print(f"\n{nome}: {sum(map(chave, completas))} de {len(completas)} sementes", end="")
        print()


if __name__ == "__main__":
    modo = sys.argv[1]
    if modo == "ref":
        grava(rodar("ref", ""))
    elif modo == "retry":
        grava(rodar("retry", "", janelas=RETRY))
    elif modo == "sorteio":
        for s in range(1, 31):
            grava(rodar("sorteio", f"-s{s}", semente=s))
    resumir()
