//! Busca exata (firmware) contra regra de prioridade (simulador) em decisoes isoladas.
//! Os dois resolvedores entram por `#[path]`, sem copia. Ver README.md.

#[allow(dead_code, unused_imports)]
mod solver {
    #[path = "../../../../firmware/src/solver/modelo.rs"]
    pub mod modelo;
    #[path = "../../../../firmware/src/solver/solver.rs"]
    pub mod solver;
    #[path = "../../../../firmware/src/solver/tipos.rs"]
    pub mod tipos;
}
#[allow(dead_code, unused_imports)]
#[path = "../../../simulador/src/regras.rs"]
mod regras;

use solver::tipos::{Estado, Pesos, SolverInput, TomadaInput};
use std::fmt::Write as _;

const N_ALVO: u32 = 20_000;
const TENTATIVAS: u64 = 3_000_000;
const SEMENTE: u64 = 20_261_109;
const M: f64 = 1.0e9;

/// (potencia em uso, espera), dos arquivos de caso dos Cenarios 1 a 6.
const CATALOGO: [(f64, f64); 15] = [
    (1500.0, 0.5), // air fryer
    (1400.0, 0.8), // micro-ondas
    (1000.0, 0.0), // ferro
    (600.0, 0.5),  // cafeteira
    (300.0, 2.0),  // impressora
    (150.0, 5.0),  // computador
    (150.0, 2.0),  // console
    (80.0, 0.3),   // TV
    (67.0, 0.3),   // TV da sala
    (60.0, 0.8),   // home theater
    (46.0, 0.3),   // TV
    (45.0, 3.0),   // notebook
    (30.0, 2.0),   // soundbar
    (25.0, 0.5),   // monitor
    (18.0, 0.1),   // carregador
];

struct R(u64);
impl R {
    fn prox(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn ate(&mut self, n: usize) -> usize {
        (self.prox() % n as u64) as usize
    }
}

fn instancia(r: &mut R, n: usize, teto: f64, pesos: &[f64]) -> SolverInput {
    let mut t = vec![
        TomadaInput { c_std: 0.0, c_on: 55.6, u_i: true, f_i: false, w_i: M, a_it: true }, // geladeira
        TomadaInput { c_std: 10.0, c_on: 10.0, u_i: false, f_i: false, w_i: M, a_it: true }, // roteador
    ];
    for _ in 2..n {
        let (on, std) = CATALOGO[r.ate(CATALOGO.len())];
        t.push(TomadaInput {
            c_std: std,
            c_on: on,
            u_i: r.ate(10) < 6,
            f_i: false,
            w_i: pesos[r.ate(pesos.len())],
            a_it: true,
        });
    }
    SolverInput { p_max: teto, hora: 12, pesos: Pesos::default(), carga_fixa: 0.0, tomadas: t }
}

fn demanda(e: &SolverInput) -> f64 {
    e.tomadas.iter().map(|t| if t.u_i { t.c_on } else { t.c_std }).sum()
}

fn z(e: &SolverInput, s: &[Estado]) -> f64 {
    s.iter()
        .zip(&e.tomadas)
        .map(|(s, t)| match s {
            Estado::On => t.c_on,
            Estado::Std => t.c_std,
            Estado::Off => e.pesos.alpha * t.w_i + if t.u_i { e.pesos.beta } else { 0.0 },
        })
        .sum()
}

fn consumo(e: &SolverInput, s: &[Estado]) -> f64 {
    s.iter()
        .zip(&e.tomadas)
        .map(|(s, t)| match s {
            Estado::On => t.c_on,
            Estado::Std => t.c_std,
            Estado::Off => 0.0,
        })
        .sum()
}

#[derive(Default, Clone, Copy)]
struct Soma {
    n: u64,
    difere: u64,
    exata_menos: u64,
    regra_menos: u64,
    cortes_e: u64,
    cortes_r: u64,
    uso_e: f64,
    uso_r: f64,
    inv_e: u64,
    inv_r: u64,
    crit_e: u64,
    crit_r: u64,
}

impl Soma {
    fn junta(&mut self, o: &Soma) {
        self.n += o.n;
        self.difere += o.difere;
        self.exata_menos += o.exata_menos;
        self.regra_menos += o.regra_menos;
        self.cortes_e += o.cortes_e;
        self.cortes_r += o.cortes_r;
        self.uso_e += o.uso_e;
        self.uso_r += o.uso_r;
        self.inv_e += o.inv_e;
        self.inv_r += o.inv_r;
        self.crit_e += o.crit_e;
        self.crit_r += o.crit_r;
    }
    fn linha(&self, rotulo: &str) -> String {
        let n = self.n as f64;
        let p = |x: u64| 100.0 * x as f64 / n;
        format!(
            "{rotulo},{},{:.2},{:.2},{:.2},{:.3},{:.3},{:.1},{:.1},{:.2},{:.2},{},{}\n",
            self.n,
            p(self.difere),
            p(self.exata_menos),
            p(self.regra_menos),
            self.cortes_e as f64 / n,
            self.cortes_r as f64 / n,
            self.uso_e / n,
            self.uso_r / n,
            p(self.inv_e),
            p(self.inv_r),
            self.crit_e,
            self.crit_r
        )
    }
}

fn cortes(e: &SolverInput, s: &[Estado]) -> (u64, f64, bool, u64) {
    let t = &e.tomadas;
    let (mut c, mut uso, mut inv, mut crit) = (0, 0.0, false, 0);
    for i in 0..t.len() {
        if t[i].u_i && s[i] == Estado::Off {
            c += 1;
        }
        if t[i].u_i && s[i] == Estado::On {
            uso += t[i].c_on;
        }
        crit += (t[i].w_i >= M && s[i] == Estado::Off) as u64;
        for j in 0..t.len() {
            inv |= t[i].u_i && t[j].u_i && t[i].w_i < M && t[i].w_i > t[j].w_i && s[i] == Estado::Off && s[j] == Estado::On;
        }
    }
    (c, uso, inv, crit)
}

fn roda(r: &mut R, n: usize, teto: f64, pesos: &[f64]) -> Soma {
    let mut s = Soma::default();
    let mut tent = 0u64;
    while s.n < N_ALVO as u64 && tent < TENTATIVAS {
        tent += 1;
        let e = instancia(r, n, teto, pesos);
        if demanda(&e) <= teto {
            continue;
        }
        let ex = solver::solver::resolver(&e);
        let re = regras::resolver(&e);
        // Conferencias: as duas cabem no teto, e a exata nunca e pior na funcao objetivo.
        assert!(consumo(&e, &ex.estados) <= teto + 1e-6);
        assert!(consumo(&e, &re.estados) <= teto + 1e-6);
        assert!(z(&e, &ex.estados) <= z(&e, &re.estados) + 1e-3);
        let (ce, ue, ie, ke) = cortes(&e, &ex.estados);
        let (cr, ur, ir, kr) = cortes(&e, &re.estados);
        // Compara O QUE foi cortado (potencia e peso): trocar um aparelho por um identico
        // em outra posicao e so desempate, nao e decisao diferente.
        let cortados = |s: &[Estado]| {
            let mut v: Vec<(i64, i64)> = e
                .tomadas
                .iter()
                .zip(s)
                .filter(|(t, s)| t.u_i && **s == Estado::Off)
                .map(|(t, _)| ((t.c_on * 10.0) as i64, t.w_i as i64))
                .collect();
            v.sort();
            v
        };
        let dif = cortados(&ex.estados) != cortados(&re.estados);
        s.n += 1;
        s.difere += dif as u64;
        s.exata_menos += (ce < cr) as u64;
        s.regra_menos += (cr < ce) as u64;
        s.cortes_e += ce;
        s.cortes_r += cr;
        s.uso_e += ue;
        s.uso_r += ur;
        s.inv_e += ie as u64;
        s.inv_r += ir as u64;
        s.crit_e += ke;
        s.crit_r += kr;
    }
    s
}

fn main() {
    regras::definir(regras::Modo::Prioridade);
    let cab = "pesos,teto_w,tomadas,instancias,difere_pct,exata_corta_menos_pct,regra_corta_menos_pct,cortes_exata,cortes_regra,uso_mantido_exata_w,uso_mantido_regra_w,inversao_exata_pct,inversao_regra_pct,criticas_cortadas_exata,criticas_cortadas_regra\n";
    let mut csv = String::from(cab);
    let mut resumo = String::from("pesos,instancias,difere_pct,exata_corta_menos_pct,regra_corta_menos_pct,cortes_exata,cortes_regra,uso_mantido_exata_w,uso_mantido_regra_w,inversao_exata_pct,inversao_regra_pct,criticas_cortadas_exata,criticas_cortadas_regra\n");
    let conj: [(&str, &[f64]); 3] = [
        ("padrao_10", &[10.0]),
        ("c6_3_e_10", &[3.0, 10.0]),
        ("watts_300_1500_3000", &[300.0, 1500.0, 3000.0]),
    ];
    for (ip, (nome, w)) in conj.iter().enumerate() {
        let mut total = Soma::default();
        for (it, teto) in [2540.0, 5080.0].iter().enumerate() {
            for (in_, n) in [4usize, 6, 8, 10, 13].iter().enumerate() {
                let mut r = R(SEMENTE + (ip * 100 + it * 10 + in_) as u64);
                let s = roda(&mut r, *n, *teto, w);
                if s.n > 0 {
                    csv.push_str(&s.linha(&format!("{nome},{teto:.0},{n}")));
                    total.junta(&s);
                } else {
                    let _ = writeln!(csv, "{nome},{teto:.0},{n},0,,,,,,,,,,,");
                }
            }
        }
        resumo.push_str(&total.linha(nome));
    }
    std::fs::write("resultados.csv", &csv).unwrap();
    std::fs::write("resumo.csv", &resumo).unwrap();
    print!("{csv}\n{resumo}");
}
