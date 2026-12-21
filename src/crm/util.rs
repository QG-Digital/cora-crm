//! Pequenas funções do CORA CRM: datas no fuso de Brasília, dinheiro, cores.

use std::time::{SystemTime, UNIX_EPOCH};

use egui::Color32;

/// Brasília, sem horário de verão.
pub const FUSO: i64 = -3 * 3600;

pub fn agora() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Data civil a partir de dias desde 1970 (algoritmo de Howard Hinnant).
pub fn civil(dias: i64) -> (i64, i64, i64) {
    let z = dias + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (y + i64::from(m <= 2), m, d)
}

/// "20/12 14:25"
pub fn data_hora(ts: i64) -> String {
    if ts <= 0 {
        return "—".into();
    }
    let t = ts + FUSO;
    let (_, m, d) = civil(t.div_euclid(86_400));
    let s = t.rem_euclid(86_400);
    format!("{d:02}/{m:02} {:02}:{:02}", s / 3600, (s % 3600) / 60)
}

/// "20/12/2026"
pub fn data(ts: i64) -> String {
    if ts <= 0 {
        return "—".into();
    }
    let (a, m, d) = civil((ts + FUSO).div_euclid(86_400));
    format!("{d:02}/{m:02}/{a}")
}

/// "20/12"
pub fn dia_mes(ts: i64) -> String {
    if ts <= 0 {
        return "—".into();
    }
    let (_, m, d) = civil((ts + FUSO).div_euclid(86_400));
    format!("{d:02}/{m:02}")
}

/// "mar/2024"
pub fn mes_ano(ts: i64) -> String {
    const M: [&str; 12] = ["jan", "fev", "mar", "abr", "mai", "jun", "jul", "ago", "set", "out", "nov", "dez"];
    if ts <= 0 {
        return "—".into();
    }
    let (a, m, _) = civil((ts + FUSO).div_euclid(86_400));
    format!("{}/{a}", M[(m - 1) as usize])
}

/// "3 dias", "hoje", "ontem"
pub fn ha_quanto(ts: i64) -> String {
    if ts <= 0 {
        return String::new();
    }
    let hoje = (agora() + FUSO).div_euclid(86_400);
    let d = hoje - (ts + FUSO).div_euclid(86_400);
    match d {
        i64::MIN..=0 => "hoje".into(),
        1 => "ontem".into(),
        n => format!("{n} dias"),
    }
}

pub fn dias_desde(ts: i64) -> i64 {
    if ts <= 0 {
        return 0;
    }
    ((agora() + FUSO).div_euclid(86_400) - (ts + FUSO).div_euclid(86_400)).max(0)
}

pub fn hoje_iso() -> String {
    let (a, m, d) = civil((agora() + FUSO).div_euclid(86_400));
    format!("{a:04}-{m:02}-{d:02}")
}

pub fn brl(v: f64) -> String {
    let centavos = (v * 100.0).round() as i64;
    let sinal = if centavos < 0 { "-" } else { "" };
    let c = centavos.abs();
    format!("{sinal}R$ {},{:02}", milhar(c / 100), c % 100)
}

/// "1.234" (sem centavos)
pub fn milhar(n: i64) -> String {
    let s = n.abs().to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(ch);
    }
    if n < 0 { format!("-{out}") } else { out }
}

/// "1.234,56" sem o "R$".
pub fn decimal(v: f64) -> String {
    brl(v).trim_start_matches("R$ ").replace("-R$ ", "-")
}

/// Quantidade sem zeros sobrando: "2", "1,5".
pub fn qtd(v: f64) -> String {
    if (v - v.round()).abs() < 1e-9 {
        format!("{}", v.round() as i64)
    } else {
        format!("{v:.2}").trim_end_matches('0').replace('.', ",")
    }
}

/// Lê "1.234,56", "1234,56" ou "1234.56".
pub fn numero(s: &str) -> f64 {
    let t = s.trim().replace("R$", "").replace(['%', ' '], "");
    let t = if t.contains(',') { t.replace('.', "").replace(',', ".") } else { t };
    t.parse::<f64>().unwrap_or(0.0)
}

pub fn so_digitos(s: &str) -> String {
    s.chars().filter(char::is_ascii_digit).collect()
}

/// "12.345.678/0001-90" a partir de dígitos.
pub fn formatar_cnpj(s: &str) -> String {
    let d = so_digitos(s);
    if d.len() == 14 {
        format!("{}.{}.{}/{}-{}", &d[..2], &d[2..5], &d[5..8], &d[8..12], &d[12..])
    } else {
        s.trim().to_string()
    }
}

pub fn hex(c: Color32) -> String {
    format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b())
}

pub fn cor(s: &str) -> Option<Color32> {
    let t = s.trim().trim_start_matches('#');
    if t.len() != 6 {
        return None;
    }
    let v = u32::from_str_radix(t, 16).ok()?;
    Some(Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8))
}

/// Mistura `a` com `b` (0 = a, 1 = b).
pub fn misturar(a: Color32, b: Color32, t: f32) -> Color32 {
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}

/// Texto legível sobre um fundo.
pub fn sobre(fundo: Color32) -> Color32 {
    let l = 0.299 * fundo.r() as f32 + 0.587 * fundo.g() as f32 + 0.114 * fundo.b() as f32;
    if l > 150.0 { Color32::from_rgb(0x0d, 0x1b, 0x3e) } else { Color32::WHITE }
}

pub fn iniciais(nome: &str) -> String {
    nome.split_whitespace()
        .filter_map(|p| p.chars().find(|c| c.is_alphanumeric()))
        .take(2)
        .flat_map(char::to_uppercase)
        .collect()
}

/// Uma cor estável por nome, para os avatares.
pub fn cor_do_nome(nome: &str) -> Color32 {
    const C: [u32; 10] = [
        0x7a3fb0, 0x2f7d6d, 0xb2453b, 0x3a5fb0, 0xa8742a, 0x5a6f2f, 0x9c3f7a, 0x2d6f9c, 0x6b4fb0, 0x3f8f5a,
    ];
    let h = nome.bytes().fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32));
    let v = C[(h % 10) as usize];
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

pub fn tamanho(bytes: i64) -> String {
    if bytes >= 1_048_576 {
        format!("{:.1} MB", bytes as f64 / 1_048_576.0).replace('.', ",")
    } else {
        format!("{} KB", (bytes / 1024).max(1))
    }
}

/// O tipo sugerido pelo nome do arquivo.
pub fn tipo_do_nome(nome: &str) -> &'static str {
    let n = nome.to_lowercase();
    if n.contains("boleto") {
        "Boleto"
    } else if n.starts_with("pedido") {
        "Pedido"
    } else if n.contains("contrato") {
        "Contrato"
    } else if n.contains("nota") || n.contains("nf") {
        "Nota fiscal"
    } else {
        "Conversa"
    }
}

/// Nome de arquivo seguro no Windows.
pub fn nome_seguro(s: &str) -> String {
    let t: String = s
        .chars()
        .map(|c| if c.is_alphanumeric() || " ._-".contains(c) { c } else { '_' })
        .collect();
    let t = t.trim().trim_matches('.').to_string();
    if t.is_empty() { "arquivo".into() } else { t }
}
