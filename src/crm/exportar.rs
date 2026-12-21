//! Exportação: uma planilha .xlsx (escrita à mão, com o zip que o app já usa)
//! e o pacote para o Power BI, tudo em Downloads\CORA CRM.

use std::io::Write;
use std::path::PathBuf;

use rusqlite::Connection;
use serde_json::Value;

use super::db;
use super::util;

fn pasta() -> Result<PathBuf, String> {
    let p = super::painel::pasta_downloads().join("CORA CRM");
    std::fs::create_dir_all(&p).map_err(|e| format!("Não consegui criar {}: {e}", p.display()))?;
    Ok(p)
}

/// As tabelas que vão para a planilha e para o Power BI.
const PLANILHAS: [(&str, &str); 8] = [
    (
        "Clientes",
        "SELECT c.codigo AS Codigo, c.nome AS Nome, c.telefone AS Telefone, c.email AS Email, c.empresa AS Empresa,
         c.cidade AS Cidade, c.uf AS UF, c.vendedor AS Vendedor,
         CASE c.status WHEN 'i' THEN 'Inativo' WHEN 'b' THEN 'Bloqueado' ELSE 'Ativo' END AS Status,
         CASE c.grupo WHEN 1 THEN 'Sim' ELSE 'Não' END AS Grupo,
         COALESCE((SELECT group_concat(cnpj, '; ') FROM cnpjs WHERE cliente=c.id),'') AS CNPJs,
         COALESCE((SELECT group_concat(codigo, '; ') FROM codigos WHERE cliente=c.id),'') AS Codigos_cliente,
         c.extras AS Campos_extras, date(c.criado,'unixepoch','-3 hours') AS Cliente_desde
         FROM clientes c ORDER BY c.nome",
    ),
    (
        "Funil",
        "SELECT f.nome AS Funil, e.nome AS Etapa, c.codigo AS Cliente_codigo, c.nome AS Cliente, k.valor AS Valor,
         k.boleto AS Boleto, k.vence AS Vencimento, date(k.desde,'unixepoch','-3 hours') AS Na_etapa_desde,
         CASE e.ganho WHEN 1 THEN 'Sim' ELSE 'Não' END AS Ganho
         FROM cartoes k JOIN funis f ON f.id=k.funil JOIN etapas e ON e.id=k.etapa JOIN clientes c ON c.id=k.cliente
         ORDER BY f.ordem, e.ordem",
    ),
    (
        "Pedidos",
        "SELECT p.numero AS Pedido, date(p.criado,'unixepoch','-3 hours') AS Data, c.codigo AS Cliente_codigo,
         c.nome AS Cliente, p.vendedor AS Vendedor, p.desconto AS Desconto_pct, p.frete AS Frete, p.total AS Total,
         p.pagamento AS Pagamento, p.validade AS Validade
         FROM pedidos p JOIN clientes c ON c.id=p.cliente ORDER BY p.numero",
    ),
    (
        "Itens",
        "SELECT p.numero AS Pedido, i.codigo AS Codigo, i.nome AS Produto, i.qtd AS Quantidade, i.unidade AS Unidade,
         i.preco AS Valor_unitario, i.qtd*i.preco AS Total
         FROM pedido_itens i JOIN pedidos p ON p.id=i.pedido ORDER BY p.numero",
    ),
    (
        "Produtos",
        "SELECT codigo AS Codigo, nome AS Produto, categoria AS Categoria, unidade AS Unidade, preco AS Preco,
         por_caixa AS Por_caixa, CASE ativo WHEN 1 THEN 'Sim' ELSE 'Não' END AS Ativo FROM produtos ORDER BY codigo",
    ),
    (
        "Ocorrencias",
        "SELECT date(o.criado,'unixepoch','-3 hours') AS Data, c.codigo AS Cliente_codigo, c.nome AS Cliente,
         o.motivo AS Motivo, o.prioridade AS Prioridade, o.obs AS Observacao,
         CASE o.aberta WHEN 1 THEN 'Aberta' ELSE 'Resolvida' END AS Situacao, o.autor AS Autor
         FROM ocorrencias o JOIN clientes c ON c.id=o.cliente ORDER BY o.criado",
    ),
    (
        "Mensagens_por_dia",
        "SELECT date(m.criado,'unixepoch','-3 hours') AS Dia, m.vendedor AS Vendedor,
         SUM(m.de_mim) AS Enviadas, SUM(1-m.de_mim) AS Recebidas, COUNT(DISTINCT m.jid) AS Conversas
         FROM mensagens m GROUP BY 1, 2 ORDER BY 1",
    ),
    (
        "Anotacoes",
        "SELECT date(a.criado,'unixepoch','-3 hours') AS Data, c.codigo AS Cliente_codigo, c.nome AS Cliente,
         a.texto AS Anotacao, a.autor AS Autor FROM anotacoes a JOIN clientes c ON c.id=a.cliente ORDER BY a.criado",
    ),
];

fn esc(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_control() || *c == '\n' || *c == '\t')
        .collect::<String>()
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn coluna(i: usize) -> String {
    let mut n = i + 1;
    let mut s = String::new();
    while n > 0 {
        let r = (n - 1) % 26;
        s.insert(0, (b'A' + r as u8) as char);
        n = (n - 1) / 26;
    }
    s
}

fn folha(nomes: &[String], linhas: &[Vec<Value>]) -> String {
    let mut x = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><sheetViews><sheetView workbookViewId=\"0\"><pane ySplit=\"1\" topLeftCell=\"A2\" activePane=\"bottomLeft\" state=\"frozen\"/></sheetView></sheetViews><cols>",
    );
    for i in 0..nomes.len() {
        x.push_str(&format!("<col min=\"{0}\" max=\"{0}\" width=\"18\" customWidth=\"1\"/>", i + 1));
    }
    x.push_str("</cols><sheetData><row r=\"1\">");
    for (i, n) in nomes.iter().enumerate() {
        x.push_str(&format!("<c r=\"{}1\" t=\"inlineStr\" s=\"1\"><is><t>{}</t></is></c>", coluna(i), esc(&n.replace('_', " "))));
    }
    x.push_str("</row>");
    for (r, linha) in linhas.iter().enumerate() {
        let rr = r + 2;
        x.push_str(&format!("<row r=\"{rr}\">"));
        for (i, v) in linha.iter().enumerate() {
            let cel = format!("{}{rr}", coluna(i));
            match v {
                Value::Number(n) => x.push_str(&format!("<c r=\"{cel}\"><v>{n}</v></c>")),
                Value::Null => {}
                other => {
                    let s = other.as_str().map(String::from).unwrap_or_else(|| other.to_string());
                    x.push_str(&format!("<c r=\"{cel}\" t=\"inlineStr\"><is><t xml:space=\"preserve\">{}</t></is></c>", esc(&s)));
                }
            }
        }
        x.push_str("</row>");
    }
    x.push_str("</sheetData>");
    if !nomes.is_empty() {
        x.push_str(&format!("<autoFilter ref=\"A1:{}{}\"/>", coluna(nomes.len() - 1), linhas.len() + 1));
    }
    x.push_str("</worksheet>");
    x
}

/// Escreve um .xlsx com uma aba por tabela.
fn escrever_xlsx(caminho: &PathBuf, c: &Connection) -> Result<(), String> {
    let arquivo = std::fs::File::create(caminho).map_err(|e| format!("Não consegui criar a planilha (está aberta no Excel?): {e}"))?;
    let mut z = zip::ZipWriter::new(arquivo);
    let op = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let escrever = |z: &mut zip::ZipWriter<std::fs::File>, nome: &str, conteudo: &str| -> Result<(), String> {
        z.start_file(nome, op).map_err(|e| e.to_string())?;
        z.write_all(conteudo.as_bytes()).map_err(|e| e.to_string())
    };
    let n = PLANILHAS.len();
    let mut tipos = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/xl/workbook.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml\"/><Override PartName=\"/xl/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml\"/>");
    for i in 1..=n {
        tipos.push_str(&format!("<Override PartName=\"/xl/worksheets/sheet{i}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/>"));
    }
    tipos.push_str("</Types>");
    escrever(&mut z, "[Content_Types].xml", &tipos)?;
    escrever(&mut z, "_rels/.rels", "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"xl/workbook.xml\"/></Relationships>")?;
    let mut wb = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"><sheets>");
    let mut rels = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">");
    for (i, (nome, _)) in PLANILHAS.iter().enumerate() {
        wb.push_str(&format!("<sheet name=\"{}\" sheetId=\"{}\" r:id=\"rId{}\"/>", esc(nome), i + 1, i + 1));
        rels.push_str(&format!("<Relationship Id=\"rId{}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\" Target=\"worksheets/sheet{}.xml\"/>", i + 1, i + 1));
    }
    wb.push_str("</sheets></workbook>");
    rels.push_str(&format!("<Relationship Id=\"rId{}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/></Relationships>", n + 1));
    escrever(&mut z, "xl/workbook.xml", &wb)?;
    escrever(&mut z, "xl/_rels/workbook.xml.rels", &rels)?;
    escrever(&mut z, "xl/styles.xml", "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<styleSheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><fonts count=\"2\"><font><sz val=\"11\"/><name val=\"Calibri\"/></font><font><b/><sz val=\"11\"/><color rgb=\"FFFFFFFF\"/><name val=\"Calibri\"/></font></fonts><fills count=\"3\"><fill><patternFill patternType=\"none\"/></fill><fill><patternFill patternType=\"gray125\"/></fill><fill><patternFill patternType=\"solid\"><fgColor rgb=\"FF0D1B3E\"/></patternFill></fill></fills><borders count=\"1\"><border/></borders><cellStyleXfs count=\"1\"><xf/></cellStyleXfs><cellXfs count=\"2\"><xf/><xf fontId=\"1\" fillId=\"2\" applyFont=\"1\" applyFill=\"1\"/></cellXfs></styleSheet>")?;
    for (i, (_, sql)) in PLANILHAS.iter().enumerate() {
        let (nomes, linhas) = db::tabela(c, sql);
        escrever(&mut z, &format!("xl/worksheets/sheet{}.xml", i + 1), &folha(&nomes, &linhas))?;
    }
    z.finish().map_err(|e| e.to_string())?;
    Ok(())
}

pub fn excel(c: &Connection) -> Result<PathBuf, String> {
    let caminho = pasta()?.join(format!("CORA CRM {}.xlsx", util::hoje_iso()));
    escrever_xlsx(&caminho, c)?;
    Ok(caminho)
}

const TUTORIAL: &str = "COMO LIGAR O CORA CRM NO EXCEL OU NO POWER BI
=============================================

Nesta pasta ficam:
  - CORA_dados.xlsx  : todas as tabelas do CRM (clientes, funil, pedidos, itens,
                        produtos, ocorrências, mensagens por dia e anotações).
                        É este arquivo que o Excel e o Power BI leem.
  - crm.sqlite       : cópia do banco original, para quem quiser usar ODBC.

Cada vez que você clicar em \"Banco + tutorial Power BI\" no CORA CRM, o
CORA_dados.xlsx é trocado pelo mais novo. Basta atualizar o relatório.

EXCEL (Power Query)
-------------------
1. Abra um Excel em branco.
2. Dados > Obter Dados > De Arquivo > Da Pasta de Trabalho.
3. Escolha CORA_dados.xlsx nesta pasta.
4. Marque \"Selecionar vários itens\" e escolha as tabelas (Clientes, Pedidos...).
5. Clique em Transformar Dados para conferir os tipos (Data, Número) e depois
   em Fechar e Carregar.
6. Para atualizar depois: Dados > Atualizar Tudo.

POWER BI DESKTOP
----------------
1. Página Inicial > Obter Dados > Excel.
2. Escolha CORA_dados.xlsx nesta pasta e marque as tabelas.
3. Em Modelagem, ligue as tabelas:
     Clientes[Codigo]  1 -> *  Pedidos[Cliente_codigo]
     Clientes[Codigo]  1 -> *  Funil[Cliente_codigo]
     Clientes[Codigo]  1 -> *  Ocorrencias[Cliente_codigo]
     Pedidos[Pedido]   1 -> *  Itens[Pedido]
4. Sugestões de visuais: Vendido por mês (Pedidos[Data] x Pedidos[Total]),
   Funil por etapa (Funil[Etapa] x Funil[Valor]), Ranking de vendedores,
   Clientes por status e Mensagens por dia.
5. Para atualizar: Página Inicial > Atualizar.

VÁRIOS VENDEDORES
-----------------
Cada vendedor exporta no próprio computador e manda o CORA_dados.xlsx para o
gestor (renomeie com o nome do vendedor, por exemplo CORA_dados_Ana.xlsx).
O gestor coloca todos numa pasta e, no Power BI, usa Obter Dados > Pasta
(Combinar e Transformar), que junta todos os arquivos numa tabela só.

Feito pela QG Digital - felqgdigital.com.br
";

pub fn power_bi(c: &Connection) -> Result<PathBuf, String> {
    let p = pasta()?;
    escrever_xlsx(&p.join("CORA_dados.xlsx"), c)?;
    let banco = crate::paths::AppDirs::discover().state.join("crm.sqlite");
    let _ = c.execute_batch("PRAGMA wal_checkpoint(FULL);");
    let _ = std::fs::copy(&banco, p.join("crm.sqlite"));
    std::fs::write(p.join("COMO LIGAR NO EXCEL E POWER BI.txt"), TUTORIAL.replace('\n', "\r\n"))
        .map_err(|e| e.to_string())?;
    Ok(p)
}
