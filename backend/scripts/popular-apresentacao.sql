-- Casa de apresentacao: zera o banco (menos `usuarios`) e cria 12 tomadas de tipos
-- diferentes com 7 dias de medicoes a cada 10 min, terminando AGORA.
--
--   "C:\Program Files\MySQL\MySQL Server 8.0\bin\mysql.exe" -u tcc_app -p tcc < backend/scripts/popular-apresentacao.sql
--
-- O dashboard so mostra "Sistema online" se a ultima medicao tem menos de 10 min:
-- rode de novo logo antes de apresentar. Precisa de um usuario ja cadastrado (o login
-- continua o mesmo); a casa vai para o primeiro deles. Horarios em UTC-3 (Brasilia).
-- Tomadas reais ja provisionadas somem: a placa precisa de claim-code novo.

SET NAMES utf8mb4;
SET time_zone = '+00:00';
SET SESSION cte_max_recursion_depth = 20000;

SET FOREIGN_KEY_CHECKS = 0;
TRUNCATE TABLE medicoes;
TRUNCATE TABLE eventos;
TRUNCATE TABLE device_credentials;
TRUNCATE TABLE provisioning_claims;
TRUNCATE TABLE residencia_secrets;
TRUNCATE TABLE tomadas;
TRUNCATE TABLE residencias;
SET FOREIGN_KEY_CHECKS = 1;

SET @dono := COALESCE((SELECT id FROM usuarios WHERE email = 'demo@teste.com'),
                      (SELECT id FROM usuarios ORDER BY criado_em LIMIT 1));
SET @res := UUID();
SET @pmax := 1500;
INSERT INTO residencias (id, owner_id, nome, p_max, criado_em)
VALUES (@res, @dono, 'Casa de Demonstracao', @pmax, NOW());
INSERT INTO residencia_secrets (residencia_id, residencia_key, criado_em)
VALUES (@res, SHA2(UUID(), 256), NOW());

-- Catalogo: chave, nome, critica, w_i, t_limite, limiar, cstd, con, fp em uso, fp em standby
DROP TEMPORARY TABLE IF EXISTS cat;
CREATE TEMPORARY TABLE cat (
  n INT, k VARCHAR(20), id CHAR(36), nome VARCHAR(60), critica BOOL, w_i INT,
  t_limite INT, limiar FLOAT, cstd FLOAT, con FLOAT, fp_on FLOAT, fp_std FLOAT
);
INSERT INTO cat VALUES
 ( 1, 'geladeira',   UUID(), 'Geladeira',              TRUE,  1000, 1800,  60, 2.0,  120, 0.85, 0.42),
 ( 2, 'roteador',    UUID(), 'Roteador Wi-Fi',         TRUE,  1000, 3600,   4, 9.0,    9, 0.60, 0.60),
 ( 3, 'tv',          UUID(), 'TV da Sala',             FALSE,   10,  600,  40, 8.0,   90, 0.95, 0.38),
 ( 4, 'som',         UUID(), 'Soundbar',               FALSE,    5,  600,  15, 6.0,   35, 0.70, 0.35),
 ( 5, 'console',     UUID(), 'Videogame',              FALSE,    8,  600,  50, 12.0, 150, 0.95, 0.45),
 ( 6, 'microondas',  UUID(), 'Micro-ondas',            FALSE,   20,  300, 200, 3.0, 1200, 0.98, 0.30),
 ( 7, 'cafeteira',   UUID(), 'Cafeteira',              FALSE,    3,  300, 100, 1.5,  800, 1.00, 0.30),
 ( 8, 'pc',          UUID(), 'Computador do Escritorio', FALSE, 30,  900,  60, 5.0,  180, 0.97, 0.40),
 ( 9, 'carregadores',UUID(), 'Carregadores',           FALSE,    1,  600,   8, 2.5,   18, 0.55, 0.31),
 (10, 'ar',          UUID(), 'Ar-condicionado do Quarto', FALSE, 50, 1800, 300, 4.0, 1000, 0.92, 0.35),
 (11, 'lavar',       UUID(), 'Maquina de Lavar',       FALSE,   15, 1800, 100, 2.0,  500, 0.80, 0.33),
 (12, 'abajur',      UUID(), 'Abajur',                 FALSE,    2,  600,   5, 0.3,   40, 0.50, 0.30);

-- Grade de 10 min, 7 dias, ultima amostra = agora. h/m/dow em hora local (UTC-3).
SET @fim := UNIX_TIMESTAMP();
DROP TEMPORARY TABLE IF EXISTS g;
CREATE TEMPORARY TABLE g AS
WITH RECURSIVE n(k) AS (SELECT 0 UNION ALL SELECT k+1 FROM n WHERE k < 1007)
SELECT k, @fim - k*600 AS ts,
       HOUR(FROM_UNIXTIME(@fim - k*600 - 10800)) AS h,
       ((@fim - k*600 - 10800) % 86400) DIV 60 AS m,
       DAYOFWEEK(FROM_UNIXTIME(@fim - k*600 - 10800)) AS dow,  -- 1 = domingo
       (@fim - k*600 - 10800) DIV 86400 AS dia
FROM n;

-- uso: aparelho ligado de verdade. corte: MILP (ou o dono) abriu o rele.
DROP TEMPORARY TABLE IF EXISTS s;
CREATE TEMPORARY TABLE s AS
SELECT c.*, g.ts, g.k AS gk, RAND(g.k*31 + c.n) AS r,
  CASE c.k
    WHEN 'geladeira'    THEN (g.ts DIV 600) % 5 < 2
    WHEN 'roteador'     THEN TRUE
    WHEN 'tv'           THEN g.h IN (12,13) OR g.h BETWEEN 19 AND 22
    WHEN 'som'          THEN g.h BETWEEN 20 AND 22
    WHEN 'console'      THEN (g.dow IN (1,7) AND g.h BETWEEN 14 AND 17)
                             OR (g.h BETWEEN 21 AND 22 AND g.dia % 2 = 0)
    WHEN 'microondas'   THEN g.m BETWEEN 420 AND 429 OR g.m BETWEEN 730 AND 739
                             OR g.m BETWEEN 1170 AND 1179
    WHEN 'cafeteira'    THEN (g.dow BETWEEN 2 AND 6 AND g.m BETWEEN 400 AND 409)
                             OR (g.dow IN (1,7) AND g.m BETWEEN 480 AND 489)
    WHEN 'pc'           THEN g.dow BETWEEN 2 AND 6 AND g.h BETWEEN 9 AND 17 AND g.h <> 12
    WHEN 'carregadores' THEN g.h >= 22 OR g.h < 6
    WHEN 'ar'           THEN g.h >= 22 OR g.h < 6
    WHEN 'lavar'        THEN g.dia % 3 = 0 AND g.h = 10
    WHEN 'abajur'       THEN g.h BETWEEN 18 AND 23
  END AS uso,
  CASE c.k
    WHEN 'tv'           THEN g.h BETWEEN 1 AND 6
    WHEN 'som'          THEN g.h BETWEEN 0 AND 7
    WHEN 'console'      THEN g.h BETWEEN 1 AND 8 OR g.ts > @fim - 7200  -- dono cortou ha 2 h
    WHEN 'microondas'   THEN g.h BETWEEN 0 AND 5
    WHEN 'cafeteira'    THEN g.h >= 9 OR g.h < 6
    WHEN 'pc'           THEN g.h BETWEEN 0 AND 7
    WHEN 'carregadores' THEN g.h BETWEEN 9 AND 17
    WHEN 'ar'           THEN g.h BETWEEN 8 AND 17
    WHEN 'lavar'        THEN g.h NOT BETWEEN 8 AND 12
    ELSE FALSE
  END AS corte
FROM cat c CROSS JOIN g;
UPDATE s SET uso = FALSE WHERE corte AND k = 'console';

INSERT INTO tomadas (id, residencia_id, mac, nome, estado, rele_aberto, cstd, con,
                     p_medida_atual, ultimo_uso_ativo_ts, config, config_version, criado_em)
SELECT id, @res, CONCAT('AA:BB:CC:DD:EE:', LPAD(HEX(n), 2, '0')), nome, 'OFF',
       IF(k = 'console', 1, NULL), cstd, con, 0, 0,
       JSON_OBJECT('is_critical', critica, 'w_i', w_i, 't_limite', t_limite,
                   'p_limiar_detectado_auto', limiar,
                   'schedule', JSON_ARRAY(true,true,true,true,true,true,true,true,true,true,true,true,
                                          true,true,true,true,true,true,true,true,true,true,true,true)),
       1, FROM_UNIXTIME(@fim - 7*86400)
FROM cat;

INSERT INTO device_credentials (tomada_id, secret_hash, criado_em)
SELECT id, SHA2(CONCAT('seed-', id), 256), NOW() FROM cat;

INSERT INTO medicoes (tomada_id, timestamp, p_medida, fator_potencia, estado, rele_aberto, criado_em)
SELECT id, ts,
       CASE WHEN corte THEN 0
            WHEN uso   THEN con  * (0.92 + 0.16*r)
            ELSE            cstd * (0.85 + 0.30*r) END,
       CASE WHEN corte THEN NULL WHEN uso THEN fp_on ELSE fp_std END,
       CASE WHEN corte THEN 'OFF' WHEN uso THEN 'ON' ELSE 'STD' END,
       corte, NOW()
FROM s;

-- Estado atual da tomada = ultima medicao.
UPDATE tomadas t
JOIN medicoes m ON m.tomada_id = t.id AND m.timestamp = @fim
SET t.estado = m.estado, t.p_medida_atual = m.p_medida;
UPDATE tomadas t
JOIN (SELECT tomada_id, MAX(timestamp) ts FROM medicoes WHERE estado = 'ON' GROUP BY tomada_id) u
  ON u.tomada_id = t.id
SET t.ultimo_uso_ativo_ts = u.ts;

-- Eventos: boot, config, cortes/religamentos do MILP, teto apertando e alguns avulsos.
INSERT INTO eventos (tomada_id, timestamp, tipo, severidade, titulo, detalhes, criado_em)
SELECT id, @fim - 7*86400 + n*60, 'cold_start', 'info', 'Boot da tomada',
       CONCAT(nome, ': boot, LittleFS montado, SNTP sincronizado'), NOW() FROM cat;
INSERT INTO eventos (tomada_id, timestamp, tipo, severidade, titulo, detalhes, criado_em)
SELECT id, @fim - 7*86400 + n*60 + 30, 'config', 'info', 'Config adotada (v1)',
       CONCAT(nome, ': is_critical=', IF(critica,'true','false'), ', w_i=', w_i), NOW() FROM cat;

INSERT INTO eventos (tomada_id, timestamp, tipo, severidade, titulo, detalhes, criado_em)
SELECT tomada_id, timestamp, 'chaveamento', IF(estado = 'OFF', 'warn', 'info'),
       CONCAT(anterior, ' -> ', estado),
       IF(estado = 'OFF',
          CONCAT('MILP cortou o standby: ', ROUND(p_ant,1), ' W economizados por ciclo'),
          CONCAT('Rele religado (', estado, '), p_medida=', ROUND(p_medida,1), ' W')),
       NOW()
FROM (
  SELECT m.*, LAG(m.estado) OVER w AS anterior, LAG(m.p_medida) OVER w AS p_ant
  FROM medicoes m WINDOW w AS (PARTITION BY m.tomada_id ORDER BY m.timestamp)
) x
WHERE anterior IS NOT NULL AND anterior <> estado AND (anterior = 'OFF' OR estado = 'OFF');

INSERT INTO eventos (tomada_id, timestamp, tipo, severidade, titulo, detalhes, criado_em)
SELECT tomada_id, timestamp, 'inviabilidade', 'warn',
       CONCAT('Teto P_max apertou (', ROUND(soma), ' W)'),
       CONCAT('Soma da casa ', ROUND(soma,1), ' W > P_max ', @pmax,
              ' W; MILP rebaixou as nao-criticas de menor W_i'), NOW()
FROM (
  SELECT m.*, SUM(m.p_medida) OVER (PARTITION BY m.timestamp) AS soma,
         ROW_NUMBER() OVER (PARTITION BY m.timestamp ORDER BY m.p_medida DESC) AS rk
  FROM medicoes m
) x
WHERE soma > @pmax AND rk = 1;

INSERT INTO eventos (tomada_id, timestamp, tipo, severidade, titulo, detalhes, criado_em)
SELECT id, @fim - 7200, 'comando', 'info', 'Dono cortou a tomada',
       'Videogame: rele_aberto=true pelo dashboard', NOW() FROM cat WHERE k = 'console';
INSERT INTO eventos (tomada_id, timestamp, tipo, severidade, titulo, detalhes, criado_em)
SELECT id, @fim - 3*86400, 'sync_error', 'warn', 'Falha ao enviar telemetria',
       'POST /telemetria timeout; 6 medicoes bufferizadas e enviadas no ciclo seguinte', NOW()
FROM cat WHERE k = 'tv';

SELECT t.nome, t.estado, ROUND(t.p_medida_atual,1) AS p_agora, COUNT(m.id) AS medicoes,
       ROUND(SUM(m.p_medida) * 600 / 3600 / 1000, 2) AS kwh_7d
FROM tomadas t JOIN medicoes m ON m.tomada_id = t.id GROUP BY t.id ORDER BY t.mac;
SELECT tipo, COUNT(*) AS n FROM eventos GROUP BY tipo;
