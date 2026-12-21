//! Pedido em PDF, escrito à mão (sem bibliotecas novas): A4, Helvetica com
//! acentos (WinAnsi), logo, itens, totais, validade e pagamento.

use std::fmt::Write as _;

use super::db::Item;
use super::util;

pub struct DadosPedido<'a> {
    pub empresa: &'a str,
    pub vendedor: &'a str,
    pub numero: i64,
    pub cliente: &'a str,
    pub cliente_empresa: &'a str,
    pub cnpj: &'a str,
    pub cidade: &'a str,
    pub telefone: &'a str,
    pub itens: &'a [Item],
    pub desconto: f64,
    pub frete: f64,
    pub validade: &'a str,
    pub pagamento: &'a str,
    pub logo: &'a [u8],
}

/// Texto para WinAnsi (cp1252), com parênteses e barras escapados.
fn win(s: &str) -> String {
    let mut out = String::new();
    for ch in s.chars() {
        let b: u32 = match ch {
            '€' => 0x80,
            '‚' => 0x82,
            '“' => 0x93,
            '”' => 0x94,
            '‘' => 0x91,
            '’' => 0x92,
            '–' => 0x96,
            '—' => 0x97,
            '•' => 0x95,
            '…' => 0x85,
            c if (c as u32) < 256 => c as u32,
            _ => '?' as u32,
        };
        match b {
            0x28 => out.push_str("\\("),
            0x29 => out.push_str("\\)"),
            0x5c => out.push_str("\\\\"),
            0x20..=0x7e => out.push(char::from_u32(b).unwrap_or('?')),
            _ => {
                let _ = write!(out, "\\{b:03o}");
            }
        }
    }
    out
}

/// Largura aproximada em Helvetica (pontos).
fn largura(s: &str, tam: f32, negrito: bool) -> f32 {
    let mut w = 0.0;
    for ch in s.chars() {
        w += match ch {
            '0'..='9' => 556.0,
            ' ' | ',' | '.' | ':' | ';' | '!' | '|' | 'i' | 'l' | 'j' | '\'' => 278.0,
            'f' | 't' | 'I' | '(' | ')' | '/' | '-' | 'r' => 333.0,
            'm' | 'M' | 'W' => 833.0,
            'w' => 722.0,
            c if c.is_uppercase() => 667.0,
            _ => 556.0,
        };
    }
    w * tam / 1000.0 * if negrito { 1.05 } else { 1.0 }
}

struct Pagina {
    s: String,
}

impl Pagina {
    fn texto(&mut self, x: f32, y: f32, tam: f32, negrito: bool, cor: (f32, f32, f32), t: &str) {
        let _ = writeln!(
            self.s,
            "BT /{} {tam} Tf {} {} {} rg {x:.2} {y:.2} Td ({}) Tj ET",
            if negrito { "F2" } else { "F1" },
            cor.0,
            cor.1,
            cor.2,
            win(t)
        );
    }
    fn direita(&mut self, x: f32, y: f32, tam: f32, negrito: bool, cor: (f32, f32, f32), t: &str) {
        let w = largura(t, tam, negrito);
        self.texto(x - w, y, tam, negrito, cor, t);
    }
    fn retangulo(&mut self, x: f32, y: f32, w: f32, h: f32, cor: (f32, f32, f32)) {
        let _ = writeln!(self.s, "{} {} {} rg {x:.2} {y:.2} {w:.2} {h:.2} re f", cor.0, cor.1, cor.2);
    }
    fn linha(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, cor: (f32, f32, f32), esp: f32) {
        let _ = writeln!(self.s, "{} {} {} RG {esp} w {x1:.2} {y1:.2} m {x2:.2} {y2:.2} l S", cor.0, cor.1, cor.2);
    }
}

/// Corta o texto para caber na largura.
fn caber(t: &str, max: f32, tam: f32) -> String {
    if largura(t, tam, false) <= max {
        return t.to_string();
    }
    let mut s = String::new();
    for ch in t.chars() {
        if largura(&format!("{s}{ch}…"), tam, false) > max {
            break;
        }
        s.push(ch);
    }
    format!("{s}…")
}

pub fn pedido(d: &DadosPedido) -> Vec<u8> {
    const AZUL: (f32, f32, f32) = (0.051, 0.106, 0.243);
    const LARANJA: (f32, f32, f32) = (0.98, 0.53, 0.0);
    const CINZA: (f32, f32, f32) = (0.36, 0.40, 0.48);
    const LINHA: (f32, f32, f32) = (0.84, 0.87, 0.92);
    const CLARO: (f32, f32, f32) = (0.95, 0.96, 0.98);
    let mut pg = Pagina { s: String::new() };
    let (w, h) = (595.0_f32, 842.0_f32);
    let m = 42.0;
    // Faixa do topo
    pg.retangulo(0.0, h - 108.0, w, 108.0, AZUL);
    pg.retangulo(0.0, h - 112.0, w, 4.0, LARANJA);
    let _ = writeln!(pg.s, "q 64 0 0 64 {m} {} cm /Im1 Do Q", h - 90.0);
    pg.texto(m + 78.0, h - 50.0, 17.0, true, (1.0, 1.0, 1.0), d.empresa);
    pg.texto(m + 78.0, h - 68.0, 10.0, false, (0.82, 0.86, 0.93), &format!("Vendedor: {}", if d.vendedor.is_empty() { "—" } else { d.vendedor }));
    pg.direita(w - m, h - 50.0, 20.0, true, LARANJA, &format!("Pedido {:04}", d.numero));
    pg.direita(w - m, h - 68.0, 10.0, false, (0.82, 0.86, 0.93), &format!("Emitido em {}", util::data(util::agora())));
    // Cliente
    let mut y = h - 146.0;
    pg.texto(m, y, 9.0, true, CINZA, "CLIENTE");
    y -= 16.0;
    pg.texto(m, y, 13.0, true, AZUL, d.cliente);
    y -= 15.0;
    let mut linha2 = Vec::new();
    if !d.cliente_empresa.is_empty() {
        linha2.push(d.cliente_empresa.to_string());
    }
    if !d.cnpj.is_empty() {
        linha2.push(format!("CNPJ {}", d.cnpj));
    }
    if !linha2.is_empty() {
        pg.texto(m, y, 10.0, false, CINZA, &linha2.join("   "));
        y -= 13.0;
    }
    let mut linha3 = Vec::new();
    if !d.cidade.trim().is_empty() {
        linha3.push(d.cidade.to_string());
    }
    if !d.telefone.is_empty() {
        linha3.push(d.telefone.to_string());
    }
    if !linha3.is_empty() {
        pg.texto(m, y, 10.0, false, CINZA, &linha3.join("   "));
        y -= 13.0;
    }
    // Tabela de itens
    y -= 14.0;
    let cols = [m, m + 62.0, w - m - 200.0, w - m - 150.0, w - m - 80.0];
    pg.retangulo(m, y - 6.0, w - 2.0 * m, 20.0, CLARO);
    pg.texto(cols[0] + 6.0, y, 9.0, true, CINZA, "CÓDIGO");
    pg.texto(cols[1], y, 9.0, true, CINZA, "PRODUTO");
    pg.direita(cols[3] - 8.0, y, 9.0, true, CINZA, "QTD");
    pg.direita(cols[4] - 8.0, y, 9.0, true, CINZA, "VALOR UN.");
    pg.direita(w - m - 6.0, y, 9.0, true, CINZA, "TOTAL");
    y -= 22.0;
    let mut sub = 0.0;
    for it in d.itens {
        if y < 170.0 {
            pg.texto(m, y, 9.0, false, CINZA, "… itens continuam no sistema");
            break;
        }
        let total = it.qtd * it.preco;
        sub += total;
        pg.texto(cols[0] + 6.0, y, 10.0, false, CINZA, &caber(&it.codigo, 54.0, 10.0));
        pg.texto(cols[1], y, 10.0, false, AZUL, &caber(&it.nome, cols[2] - cols[1] + 30.0, 10.0));
        pg.direita(cols[3] - 8.0, y, 10.0, false, AZUL, &format!("{} {}", util::qtd(it.qtd), it.unidade));
        pg.direita(cols[4] - 8.0, y, 10.0, false, AZUL, &util::decimal(it.preco));
        pg.direita(w - m - 6.0, y, 10.0, true, AZUL, &util::decimal(total));
        pg.linha(m, y - 7.0, w - m, y - 7.0, LINHA, 0.6);
        y -= 20.0;
    }
    // Totais
    let desc = sub * d.desconto / 100.0;
    let total = (sub - desc + d.frete).max(0.0);
    y -= 6.0;
    let xr = w - m - 6.0;
    let xl = w - m - 210.0;
    for (k, v) in [
        ("Subtotal", util::brl(sub)),
        (&*format!("Desconto ({}%)", util::qtd(d.desconto)), format!("- {}", util::brl(desc))),
        ("Frete", util::brl(d.frete)),
    ] {
        pg.texto(xl, y, 10.0, false, CINZA, k);
        pg.direita(xr, y, 10.0, false, AZUL, &v);
        y -= 16.0;
    }
    pg.retangulo(xl - 10.0, y - 10.0, w - m - xl + 10.0, 28.0, AZUL);
    pg.texto(xl, y, 12.0, true, (1.0, 1.0, 1.0), "TOTAL");
    pg.direita(xr, y, 14.0, true, LARANJA, &util::brl(total));
    // Condições
    let mut yc = y + 32.0;
    if !d.pagamento.is_empty() {
        pg.texto(m, yc, 9.0, true, CINZA, "PAGAMENTO");
        pg.texto(m, yc - 14.0, 11.0, false, AZUL, d.pagamento);
        yc -= 36.0;
    }
    if !d.validade.is_empty() {
        pg.texto(m, yc, 9.0, true, CINZA, "VALIDADE DA PROPOSTA");
        pg.texto(m, yc - 14.0, 11.0, false, AZUL, d.validade);
    }
    // Rodapé
    pg.linha(m, 60.0, w - m, 60.0, LINHA, 0.6);
    pg.texto(m, 44.0, 8.5, false, CINZA, "Documento gerado pelo CORA CRM, da QG Digital. Valores sujeitos a confirmação.");
    pg.direita(w - m, 44.0, 8.5, false, CINZA, "felqgdigital.com.br");

    // Logo como imagem RGB sem compressão, sobre branco.
    let (lw, lh, rgb) = match image::load_from_memory(d.logo) {
        Ok(img) => {
            let img = img.resize_exact(160, 160, image::imageops::FilterType::Triangle).to_rgba8();
            let mut v = Vec::with_capacity(160 * 160 * 3);
            for px in img.pixels() {
                let a = px[3] as f32 / 255.0;
                for k in 0..3 {
                    // Fundo azul da faixa, para o canto arredondado sumir.
                    let fundo = [13.0, 27.0, 62.0][k];
                    v.push((px[k] as f32 * a + fundo * (1.0 - a)).round() as u8);
                }
            }
            (160, 160, v)
        }
        Err(_) => (1, 1, vec![13, 27, 62]),
    };
    montar(&pg.s, w, h, lw, lh, &rgb)
}

fn montar(conteudo: &str, w: f32, h: f32, lw: u32, lh: u32, rgb: &[u8]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    let mut offs: Vec<usize> = Vec::new();
    out.extend_from_slice(b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n");
    let mut obj = |out: &mut Vec<u8>, corpo: &[u8]| {
        offs.push(out.len());
        let n = offs.len();
        out.extend_from_slice(format!("{n} 0 obj\n").as_bytes());
        out.extend_from_slice(corpo);
        out.extend_from_slice(b"\nendobj\n");
    };
    obj(&mut out, b"<< /Type /Catalog /Pages 2 0 R >>");
    obj(&mut out, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>");
    obj(
        &mut out,
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w} {h}] /Contents 4 0 R /Resources << /Font << /F1 5 0 R /F2 6 0 R >> /XObject << /Im1 7 0 R >> >> >>"
        )
        .as_bytes(),
    );
    let mut c = format!("<< /Length {} >>\nstream\n", conteudo.len()).into_bytes();
    c.extend_from_slice(conteudo.as_bytes());
    c.extend_from_slice(b"\nendstream");
    obj(&mut out, &c);
    obj(&mut out, b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>");
    obj(&mut out, b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>");
    let mut im = format!(
        "<< /Type /XObject /Subtype /Image /Width {lw} /Height {lh} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Length {} >>\nstream\n",
        rgb.len()
    )
    .into_bytes();
    im.extend_from_slice(rgb);
    im.extend_from_slice(b"\nendstream");
    obj(&mut out, &im);
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", offs.len() + 1).as_bytes());
    for o in &offs {
        out.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", offs.len() + 1).as_bytes());
    out
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn gera_um_pdf_valido_com_acentos() {
        let itens = vec![Item { codigo: "EX-40".into(), nome: "Exaustor axial 40cm (instalação)".into(), qtd: 2.0, unidade: "un".into(), preco: 1450.0 }];
        let b = pedido(&DadosPedido {
            empresa: "WRS Exaustão e Climatização",
            vendedor: "Felipe",
            numero: 43,
            cliente: "Marcos Silva",
            cliente_empresa: "Galpão Silva Ltda",
            cnpj: "12.345.678/0001-90",
            cidade: "Londrina - PR",
            telefone: "+55 43 99999-8888",
            itens: &itens,
            desconto: 5.0,
            frete: 120.0,
            validade: "7 dias",
            pagamento: "Boleto 2x",
            logo: super::super::ICONE_QG,
        });
        assert!(b.starts_with(b"%PDF-1.4"));
        assert!(b.ends_with(b"%%EOF\n"));
        let t = String::from_utf8_lossy(&b);
        assert!(t.contains("\\(instala\\347\\343o\\)"));
    }
}
