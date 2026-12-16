//! Busca exata do firmware contra a forca bruta: enumeracao das 3^n atribuicoes de estados.
//! O solver entra por `#[path]`, sem copia. A forca bruta NAO reaproveita nada dele: aplica
//! as restricoes R1 a R5 e a funcao objetivo como estao escritas no artigo. Ver README.md.

#[allow(dead_code, unused_imports)]
mod solver {
    #[path = "../../../../firmware/src/solver/modelo.rs"]
    pub mod modelo;
    #[path = "../../../../firmware/src/solver/solver.rs"]
    pub mod solver;
    #[path = "../../../../firmware/src/solver/tipos.rs"]
    pub mod tipos;
}

use solver::tipos::{Estado, Pesos, SolverInput, TomadaInput};
use std::fmt::Write as _;

const N_MAX: usize = 16; // ate onde o artigo afirma otimalidade
const SEMENTE: u64 = 20_261_111;
const M: f64 = 1.0e9;
const ESTADOS: [Estado; 3] = [Estado::Off, Estado::Std, Estado::On];

/// (potencia em uso, espera), dos arquivos de caso dos Cenarios 1 a 6.
const CATALOGO: [(f64, f64); 12] = [
    (1500.0, 0.5),
    (1400.0, 0.8),
    (1000.0, 0.0),
    (1000.0, 0.5),
    (600.0, 0.5),
    (300.0, 2.0),
    (150.0, 5.0),
    (80.0, 0.3),
    (60.0, 0.8),
    (45.0, 3.0),
    (25.0, 0.5),
    (11.0, 4.8),
];
const PESOS: [f64; 7] = [1.0, 3.0, 10.0, 10.0, 100.0, 3000.0, M];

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
    fn chance(&mut self, pct: usize) -> bool {
        self.ate(100) < pct
    }
}

fn instancia(r: &mut R, n: usize) -> SolverInput {
    let mut tomadas = Vec::with_capacity(n);
    for _ in 0..n {
        let (on, std) = CATALOGO[r.ate(CATALOGO.len())];
        // Um quarto das potencias leva um desvio, para nao ficar so em valores redondos.
        let on = if r.chance(25) { on + r.ate(200) as f64 * 0.37 } else { on };
        tomadas.push(TomadaInput {
            c_std: std,
            c_on: on,
            u_i: r.chance(65),
            f_i: r.chance(20),
            w_i: PESOS[r.ate(PESOS.len())],
            a_it: !r.chance(10),
        });
    }
    let demanda: f64 = tomadas.iter().map(|t| if t.u_i { t.c_on } else { t.c_std }).sum();
    // 75% com o teto abaixo da demanda (a busca roda); o resto folgado, nulo ou com carga fixa.
    let (p_max, carga_fixa) = match r.ate(20) {
        0..=14 => (demanda * (5 + r.ate(90)) as f64 / 100.0, 0.0),
        15..=16 => (demanda + 1.0 + r.ate(500) as f64, 0.0),
        17 => (2540.0, r.ate(3000) as f64),
        18 => (0.0, 0.0),
        _ => (demanda, 0.0), // teto exatamente igual a demanda
    };
    SolverInput { p_max, hora: 12, pesos: Pesos::default(), carga_fixa, tomadas }
}

/// Custo e potencia de uma tomada num estado, ou `None` se o estado viola restricao rigida.
/// R3b: STD so ociosa, ON so em uso. R4: `F_i` proibe STD. R3 e R5 entram como penalidade.
fn custo_estado(t: &TomadaInput, s: Estado, p: &Pesos) -> Option<(f64, f64)> {
    match s {
        Estado::Off => Some((p.alpha * t.w_i + if t.u_i { p.beta } else { 0.0 }, 0.0)),
        Estado::Std => (!t.u_i && !t.f_i).then_some((t.c_std, t.c_std)),
        Estado::On => t.u_i.then_some((t.c_on + if t.a_it { 0.0 } else { p.gamma }, t.c_on)),
    }
}

/// Custo total e potencia de uma atribuicao, ou `None` se inviavel (R3b, R4 ou R2).
fn avaliar(e: &SolverInput, estados: &[Estado]) -> Option<(f64, f64)> {
    let teto = (e.p_max - e.carga_fixa).max(0.0);
    let (mut z, mut pot) = (0.0, 0.0);
    for (t, &s) in e.tomadas.iter().zip(estados) {
        let (c, p) = custo_estado(t, s, &e.pesos)?;
        z += c;
        pot += p;
    }
    (pot <= teto + 1e-9).then_some((z, pot))
}

/// Menor Z entre as 3^n atribuicoes e quantas delas sao viaveis.
fn forca_bruta(e: &SolverInput) -> (f64, u32) {
    let n = e.tomadas.len();
    let mut estados = vec![Estado::Off; n];
    let (mut melhor, mut viaveis) = (f64::INFINITY, 0u32);
    for codigo in 0..3usize.pow(n as u32) {
        let mut c = codigo;
        for s in estados.iter_mut() {
            *s = ESTADOS[c % 3];
            c /= 3;
        }
        if let Some((z, _)) = avaliar(e, &estados) {
            viaveis += 1;
            melhor = melhor.min(z);
        }
    }
    (melhor, viaveis)
}

/// Instancias por tamanho. A enumeracao cresce com 3^n, entao os tamanhos grandes levam menos.
/// De 2 a 9 sao as mesmas 4.000 instancias da primeira versao (mesma semente, mesma ordem).
fn por_tamanho(n: usize) -> usize {
    match n {
        0..=9 => 500,
        10..=12 => 200,
        13 => 100,
        14 => 50,
        _ => 30,
    }
}

fn main() {
    let mut r = R(SEMENTE);
    let mut saida = String::new();
    let mut csv = String::from("n,instancias,teto_ativo,z_diferente,solucao_inviavel,z_inconsistente,maior_dif_relativa\n");
    let (mut total, mut total_ativo, mut falhas) = (0u32, 0u32, 0u32);
    let mut atribuicoes: u64 = 0;

    for n in 2..=N_MAX {
        let (mut ativo, mut dif, mut inviavel, mut incons) = (0u32, 0u32, 0u32, 0u32);
        let mut maior_rel: f64 = 0.0;
        let por_tamanho = por_tamanho(n);
        for _ in 0..por_tamanho {
            let e = instancia(&mut r, n);
            let demanda: f64 = e.tomadas.iter().map(|t| if t.u_i { t.c_on } else { t.c_std }).sum();
            if demanda > (e.p_max - e.carga_fixa).max(0.0) {
                ativo += 1;
            }
            let (z_bruta, _) = forca_bruta(&e);
            atribuicoes += 3u64.pow(n as u32);
            let out = solver::solver::resolver(&e);

            // 1. A solucao do firmware e viavel pelas restricoes do artigo?
            match avaliar(&e, &out.estados) {
                None => inviavel += 1,
                // 2. O Z que o firmware informa e o Z da propria solucao?
                Some((z, _)) => {
                    if (z - out.z).abs() > 1e-6 * z.abs().max(1.0) {
                        incons += 1;
                    }
                }
            }
            // 3. O Z do firmware e o minimo da enumeracao?
            let rel = (out.z - z_bruta).abs() / z_bruta.abs().max(1.0);
            maior_rel = maior_rel.max(rel);
            if rel > 1e-9 {
                dif += 1;
                if dif <= 3 {
                    let _ = writeln!(saida, "DIFERENCA n={n}: firmware Z={} bruta Z={} entrada={:?}", out.z, z_bruta, e);
                }
            }
        }
        total += por_tamanho as u32;
        total_ativo += ativo;
        falhas += dif + inviavel + incons;
        let _ = writeln!(csv, "{n},{por_tamanho},{ativo},{dif},{inviavel},{incons},{maior_rel:.3e}");
        let _ = writeln!(
            saida,
            "n={n}: {por_tamanho} instancias, {ativo} com teto ativo | Z diferente {dif} | inviavel {inviavel} | Z inconsistente {incons} | maior diferenca relativa {maior_rel:.3e}"
        );
    }
    let _ = writeln!(
        saida,
        "TOTAL: {total} instancias ({total_ativo} com teto ativo), {atribuicoes} atribuicoes enumeradas, {falhas} falhas"
    );
    print!("{saida}");
    std::fs::write("resultados.csv", csv).expect("gravar resultados.csv");
    std::fs::write("saida.txt", &saida).expect("gravar saida.txt");
    if falhas > 0 {
        std::process::exit(1);
    }
}
