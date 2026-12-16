// Caixa do prototipo da tomada inteligente (OpenSCAD).
// Ajuste as medidas abaixo, F6 (render) e File > Export > STL.
// Imprima base e tampa separadas: peca = "base" e depois peca = "tampa".
peca = "ambas"; // "base" | "tampa" | "ambas"

// Medidas INTERNAS em mm. Confira com os modulos na mao antes de imprimir.
int_c = 145;   // comprimento
int_l = 100;   // largura
int_a = 45;    // altura util da base
parede = 2.4;
fundo = 2;
tampa_e = 2.4;

// Divisoria entre a zona de 127 V (rele, ZMPT101B, fonte, SCT, tomada) e a de
// baixa tensao (ESP32 + divisor de bias do SCT). Zona de 127 V fica a esquerda.
div_x = 80;               // da parede esquerda ate a divisoria
div_passagem = [20, 10];  // rasgo no alto da divisoria para os fios (larg, alt)

// Furos
cabo_d = 12.5;            // entrada do cabo de forca, parede esquerda (PG7 = 12,5)
usb = [12, 7];            // rasgo do USB do ESP32, parede direita (larg, alt)
usb_y = int_l / 2;        // centro do USB ao longo da parede
usb_z = 8;                // centro do USB acima do fundo interno
tomada = [23, 38];        // recorte do modulo de tomada na tampa (MEDIR o seu)
tomada_pos = [40, 50];    // centro do recorte (x, y internos), sobre a zona de 127 V
parafuso = 3;             // M3 autoatarraxante

$fn = 40;
ext = [int_c + 2 * parede, int_l + 2 * parede];
boss = 7;
furos = [[boss / 2, boss / 2], [int_c - boss / 2, boss / 2],
         [boss / 2, int_l - boss / 2], [int_c - boss / 2, int_l - boss / 2]];

module base() {
  difference() {
    union() {
      difference() {
        translate([-parede, -parede, -fundo]) cube([ext[0], ext[1], int_a + fundo]);
        cube([int_c, int_l, int_a + 1]);
      }
      for (p = furos) translate([p[0] - boss / 2, p[1] - boss / 2, 0]) cube([boss, boss, int_a]);
      translate([div_x, 0, 0]) cube([2, int_l, int_a]);
    }
    // furo-piloto dos parafusos da tampa
    for (p = furos) translate([p[0], p[1], int_a - 12]) cylinder(d = parafuso - 0.4, h = 13);
    // passagem dos fios na divisoria
    translate([div_x - 1, (int_l - div_passagem[0]) / 2, int_a - div_passagem[1]])
      cube([4, div_passagem[0], div_passagem[1] + 1]);
    // cabo de forca
    translate([-parede - 1, int_l / 2, int_a / 2]) rotate([0, 90, 0]) cylinder(d = cabo_d, h = parede + 2);
    // USB do ESP32
    translate([int_c - 1, usb_y - usb[0] / 2, usb_z - usb[1] / 2]) cube([parede + 2, usb[0], usb[1]]);
    // ventilacao: rasgos de 2 mm (nao passa dedo) nas paredes longas
    for (x = [12 : 6 : int_c - 12], y = [-parede - 1, int_l - 1])
      translate([x, y, int_a - 16]) cube([2, parede + 2, 10]);
  }
}

module tampa() {
  difference() {
    translate([-parede, -parede, 0]) cube([ext[0], ext[1], tampa_e]);
    for (p = furos) translate([p[0], p[1], -1]) cylinder(d = parafuso + 0.4, h = tampa_e + 2);
    translate([tomada_pos[0] - tomada[0] / 2, tomada_pos[1] - tomada[1] / 2, -1])
      cube([tomada[0], tomada[1], tampa_e + 2]);
  }
}

if (peca == "base" || peca == "ambas") base();
if (peca == "tampa") tampa();
if (peca == "ambas") translate([0, ext[1] + 10, -fundo]) tampa();
