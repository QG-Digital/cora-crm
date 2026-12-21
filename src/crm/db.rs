//! Banco do CORA CRM: um SQLite local (`crm.sqlite`, na pasta de estado do
//! app). Tudo que o CRM guarda passa por aqui.

use std::path::Path;
use std::time::Duration;

use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Map, Value};

use super::util::{agora, so_digitos};

#[derive(Clone, Debug, Default)]
pub struct Cliente {
    pub id: i64,
    pub jid: String,
    pub codigo: String,
    pub nome: String,
    pub telefone: String,
    pub email: String,
    pub empresa: String,
    pub cidade: String,
    pub uf: String,
    pub vendedor: String,
    /// "a" ativo, "i" inativo, "b" bloqueado.
    pub status: String,
    pub grupo: bool,
    pub extras: Map<String, Value>,
    pub criado: i64,
    pub status_desde: i64,
}

#[derive(Clone, Debug, Default)]
pub struct Cnpj {
    pub id: i64,
    pub cnpj: String,
    pub razao: String,
    pub situacao: String,
}

#[derive(Clone, Debug, Default)]
pub struct Ocorrencia {
    pub id: i64,
    pub motivo: String,
    pub prioridade: String,
    pub obs: String,
    pub aberta: bool,
    pub autor: String,
    pub criado: i64,
}

#[derive(Clone, Debug, Default)]
pub struct Nota {
    pub id: i64,
    pub texto: String,
    pub autor: String,
    pub criado: i64,
}

#[derive(Clone, Debug, Default)]
pub struct Agenda {
    pub id: i64,
    pub titulo: String,
    pub quando: String,
    pub feito: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Funil {
    pub id: i64,
    pub nome: String,
}

#[derive(Clone, Debug, Default)]
pub struct Etapa {
    pub id: i64,
    pub funil: i64,
    pub nome: String,
    pub cor: String,
    pub ordem: i64,
    pub ganho: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Cartao {
    pub id: i64,
    pub funil: i64,
    pub etapa: i64,
    pub cliente: i64,
    pub valor: f64,
    /// "", "aberto", "vencido" ou "pago".
    pub boleto: String,
    pub vence: String,
    pub desde: i64,
    // Do cliente, para desenhar o cartão sem outra consulta.
    pub nome: String,
    pub jid: String,
    pub status: String,
    pub cidade: String,
    pub cnpj: String,
    pub codigos: String,
    pub ocorrencias: i64,
    pub notas: i64,
    pub pedido: i64,
}

#[derive(Clone, Debug, Default)]
pub struct Produto {
    pub id: i64,
    pub codigo: String,
    pub nome: String,
    pub categoria: String,
    pub unidade: String,
    pub preco: f64,
    pub por_caixa: String,
    pub descricao: String,
    pub ativo: bool,
    pub atualizado: i64,
}

#[derive(Clone, Debug, Default)]
pub struct Item {
    pub codigo: String,
    pub nome: String,
    pub qtd: f64,
    pub unidade: String,
    pub preco: f64,
}

#[derive(Clone, Debug, Default)]
pub struct Pedido {
    pub id: i64,
    pub numero: i64,
    pub cliente: i64,
    pub desconto: f64,
    pub frete: f64,
    pub validade: String,
    pub pagamento: String,
    pub total: f64,
    pub criado: i64,
    pub arquivo: String,
}

#[derive(Clone, Debug, Default)]
pub struct Arquivo {
    pub id: i64,
    pub nome: String,
    pub caminho: String,
    pub tipo: String,
    pub criado: i64,
    pub tamanho: i64,
}

#[derive(Clone, Debug, Default)]
pub struct Evento {
    pub texto: String,
    pub criado: i64,
}

pub fn abrir(caminho: &Path) -> rusqlite::Result<Connection> {
    if let Some(pasta) = caminho.parent() {
        let _ = std::fs::create_dir_all(pasta);
    }
    let c = Connection::open(caminho)?;
    c.busy_timeout(Duration::from_secs(5))?;
    c.execute_batch(
        "PRAGMA journal_mode=WAL;
         CREATE TABLE IF NOT EXISTS config(k TEXT PRIMARY KEY, v TEXT NOT NULL);
         CREATE TABLE IF NOT EXISTS clientes(
            id INTEGER PRIMARY KEY AUTOINCREMENT, jid TEXT UNIQUE, codigo TEXT NOT NULL DEFAULT '',
            nome TEXT NOT NULL DEFAULT '', telefone TEXT NOT NULL DEFAULT '', email TEXT NOT NULL DEFAULT '',
            empresa TEXT NOT NULL DEFAULT '', cidade TEXT NOT NULL DEFAULT '', uf TEXT NOT NULL DEFAULT '',
            vendedor TEXT NOT NULL DEFAULT '', status TEXT NOT NULL DEFAULT 'a', grupo INTEGER NOT NULL DEFAULT 0,
            extras TEXT NOT NULL DEFAULT '{}', criado INTEGER NOT NULL DEFAULT 0,
            status_desde INTEGER NOT NULL DEFAULT 0, atualizado INTEGER NOT NULL DEFAULT 0);
         CREATE TABLE IF NOT EXISTS cnpjs(id INTEGER PRIMARY KEY AUTOINCREMENT, cliente INTEGER NOT NULL,
            cnpj TEXT NOT NULL, razao TEXT NOT NULL DEFAULT '', situacao TEXT NOT NULL DEFAULT '');
         CREATE TABLE IF NOT EXISTS codigos(id INTEGER PRIMARY KEY AUTOINCREMENT, cliente INTEGER NOT NULL,
            codigo TEXT NOT NULL);
         CREATE TABLE IF NOT EXISTS ocorrencias(id INTEGER PRIMARY KEY AUTOINCREMENT, cliente INTEGER NOT NULL,
            motivo TEXT NOT NULL DEFAULT '', prioridade TEXT NOT NULL DEFAULT 'Normal', obs TEXT NOT NULL DEFAULT '',
            aberta INTEGER NOT NULL DEFAULT 1, autor TEXT NOT NULL DEFAULT '', criado INTEGER NOT NULL DEFAULT 0);
         CREATE TABLE IF NOT EXISTS anotacoes(id INTEGER PRIMARY KEY AUTOINCREMENT, cliente INTEGER NOT NULL,
            texto TEXT NOT NULL, autor TEXT NOT NULL DEFAULT '', criado INTEGER NOT NULL DEFAULT 0);
         CREATE TABLE IF NOT EXISTS agenda(id INTEGER PRIMARY KEY AUTOINCREMENT, cliente INTEGER NOT NULL,
            titulo TEXT NOT NULL, quando TEXT NOT NULL DEFAULT '', feito INTEGER NOT NULL DEFAULT 0,
            criado INTEGER NOT NULL DEFAULT 0);
         CREATE TABLE IF NOT EXISTS entradas(id INTEGER PRIMARY KEY AUTOINCREMENT, cliente INTEGER NOT NULL,
            botao TEXT NOT NULL, texto TEXT NOT NULL, autor TEXT NOT NULL DEFAULT '', criado INTEGER NOT NULL DEFAULT 0);
         CREATE TABLE IF NOT EXISTS historico(id INTEGER PRIMARY KEY AUTOINCREMENT, cliente INTEGER NOT NULL,
            texto TEXT NOT NULL, criado INTEGER NOT NULL DEFAULT 0);
         CREATE TABLE IF NOT EXISTS funis(id INTEGER PRIMARY KEY AUTOINCREMENT, nome TEXT NOT NULL,
            ordem INTEGER NOT NULL DEFAULT 0);
         CREATE TABLE IF NOT EXISTS etapas(id INTEGER PRIMARY KEY AUTOINCREMENT, funil INTEGER NOT NULL,
            nome TEXT NOT NULL, cor TEXT NOT NULL DEFAULT '#7c89a6', ordem INTEGER NOT NULL DEFAULT 0,
            ganho INTEGER NOT NULL DEFAULT 0);
         CREATE TABLE IF NOT EXISTS cartoes(id INTEGER PRIMARY KEY AUTOINCREMENT, funil INTEGER NOT NULL,
            etapa INTEGER NOT NULL, cliente INTEGER NOT NULL, valor REAL NOT NULL DEFAULT 0,
            boleto TEXT NOT NULL DEFAULT '', vence TEXT NOT NULL DEFAULT '', ordem INTEGER NOT NULL DEFAULT 0,
            desde INTEGER NOT NULL DEFAULT 0, UNIQUE(funil, cliente));
         CREATE TABLE IF NOT EXISTS produtos(id INTEGER PRIMARY KEY AUTOINCREMENT, codigo TEXT NOT NULL DEFAULT '',
            nome TEXT NOT NULL, categoria TEXT NOT NULL DEFAULT '', unidade TEXT NOT NULL DEFAULT 'un',
            preco REAL NOT NULL DEFAULT 0, por_caixa TEXT NOT NULL DEFAULT '', descricao TEXT NOT NULL DEFAULT '',
            ativo INTEGER NOT NULL DEFAULT 1, atualizado INTEGER NOT NULL DEFAULT 0);
         CREATE TABLE IF NOT EXISTS unidades(sigla TEXT PRIMARY KEY, ordem INTEGER NOT NULL DEFAULT 0);
         CREATE TABLE IF NOT EXISTS pedidos(id INTEGER PRIMARY KEY AUTOINCREMENT, numero INTEGER NOT NULL,
            cliente INTEGER NOT NULL, desconto REAL NOT NULL DEFAULT 0, frete REAL NOT NULL DEFAULT 0,
            validade TEXT NOT NULL DEFAULT '', pagamento TEXT NOT NULL DEFAULT '', total REAL NOT NULL DEFAULT 0,
            vendedor TEXT NOT NULL DEFAULT '', criado INTEGER NOT NULL DEFAULT 0, arquivo TEXT NOT NULL DEFAULT '');
         CREATE TABLE IF NOT EXISTS pedido_itens(id INTEGER PRIMARY KEY AUTOINCREMENT, pedido INTEGER NOT NULL,
            codigo TEXT NOT NULL DEFAULT '', nome TEXT NOT NULL, qtd REAL NOT NULL DEFAULT 1,
            unidade TEXT NOT NULL DEFAULT 'un', preco REAL NOT NULL DEFAULT 0);
         CREATE TABLE IF NOT EXISTS arquivos(id INTEGER PRIMARY KEY AUTOINCREMENT, cliente INTEGER NOT NULL,
            nome TEXT NOT NULL, caminho TEXT NOT NULL, tipo TEXT NOT NULL DEFAULT 'Conversa',
            criado INTEGER NOT NULL DEFAULT 0, tamanho INTEGER NOT NULL DEFAULT 0);
         CREATE TABLE IF NOT EXISTS mensagens(id TEXT PRIMARY KEY, jid TEXT NOT NULL, de_mim INTEGER NOT NULL,
            vendedor TEXT NOT NULL DEFAULT '', criado INTEGER NOT NULL);
         CREATE INDEX IF NOT EXISTS mensagens_criado ON mensagens(criado);
         CREATE INDEX IF NOT EXISTS cnpjs_cliente ON cnpjs(cliente);
         CREATE INDEX IF NOT EXISTS codigos_cliente ON codigos(cliente);
         CREATE INDEX IF NOT EXISTS ocorrencias_cliente ON ocorrencias(cliente);
         CREATE INDEX IF NOT EXISTS anotacoes_cliente ON anotacoes(cliente);",
    )?;
    semear(&c);
    migrar_antigo(&c);
    Ok(c)
}

pub fn config_ler(c: &Connection, k: &str) -> Option<String> {
    c.query_row("SELECT v FROM config WHERE k=?1", [k], |r| r.get(0))
        .optional()
        .ok()
        .flatten()
}

pub fn config_gravar(c: &Connection, k: &str, v: &str) {
    let _ = c.execute(
        "INSERT INTO config(k,v) VALUES(?1,?2) ON CONFLICT(k) DO UPDATE SET v=excluded.v",
        params![k, v],
    );
}

/// Funis, unidades e motivos de começo, só na primeira vez.
fn semear(c: &Connection) {
    if config_ler(c, "semeado").is_some() {
        return;
    }
    let funis: [(&str, &[(&str, &str, bool)]); 4] = [
        (
            "Vendas",
            &[
                ("Novo", "#7c89a6", false),
                ("Em contato", "#3b8fe0", false),
                ("Orçamento", "#e0a400", false),
                ("Negociação", "#fa8700", false),
                ("Ganho", "#1fae63", true),
            ],
        ),
        (
            "Pós-venda",
            &[
                ("Entrega", "#3b8fe0", false),
                ("Acompanhamento", "#e0a400", false),
                ("Satisfeito", "#1fae63", true),
            ],
        ),
        (
            "Cobrança",
            &[
                ("A vencer", "#7c89a6", false),
                ("Vencida", "#ef4b4b", false),
                ("Negociando", "#fa8700", false),
                ("Paga", "#1fae63", true),
            ],
        ),
        (
            "Perdido",
            &[
                ("Sem resposta", "#7c89a6", false),
                ("Preço", "#e0a400", false),
                ("Concorrente", "#ef4b4b", false),
            ],
        ),
    ];
    for (i, (nome, etapas)) in funis.iter().enumerate() {
        if c
            .execute("INSERT INTO funis(nome,ordem) VALUES(?1,?2)", params![nome, i as i64])
            .is_err()
        {
            continue;
        }
        let f = c.last_insert_rowid();
        for (j, (e, cor, ganho)) in etapas.iter().enumerate() {
            let _ = c.execute(
                "INSERT INTO etapas(funil,nome,cor,ordem,ganho) VALUES(?1,?2,?3,?4,?5)",
                params![f, e, cor, j as i64, *ganho as i64],
            );
        }
    }
    for (i, u) in ["un", "m²", "m", "caixa", "kg", "hora", "serv"].iter().enumerate() {
        let _ = c.execute(
            "INSERT OR IGNORE INTO unidades(sigla,ordem) VALUES(?1,?2)",
            params![u, i as i64],
        );
    }
    config_gravar(
        c,
        "motivos",
        "Reclamação;Atraso na entrega;Produto com defeito;Cobrança;Garantia;Visita técnica;Outro",
    );
    config_gravar(c, "semeado", "1");
}

/// Traz os contatos e registros do CRM da versão anterior (tabelas
/// `contatos` e `registros`), uma vez.
fn migrar_antigo(c: &Connection) {
    if config_ler(c, "migrado_v1").is_some() {
        return;
    }
    config_gravar(c, "migrado_v1", "1");
    let existe: bool = c
        .query_row(
            "SELECT count(*) FROM sqlite_master WHERE type='table' AND name='contatos'",
            [],
            |r| r.get::<_, i64>(0),
        )
        .map(|n| n > 0)
        .unwrap_or(false);
    if !existe {
        return;
    }
    let Ok(mut st) = c.prepare(
        "SELECT jid,codigo,nome,telefone,email,empresa,cnpj,cidade,uf,etapa,criado FROM contatos",
    ) else {
        return;
    };
    let linhas: Vec<(String, String, String, String, String, String, String, String, String, String, i64)> = st
        .query_map([], |r| {
            Ok((
                r.get(0)?,
                r.get::<_, Option<String>>(1)?.unwrap_or_default(),
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
                r.get(7)?,
                r.get(8)?,
                r.get(9)?,
                r.get(10)?,
            ))
        })
        .map(|it| it.flatten().collect())
        .unwrap_or_default();
    let vendas = funil_por_nome(c, "Vendas");
    for (jid, codigo, nome, tel, email, empresa, cnpj, cidade, uf, etapa, criado) in linhas {
        let mut cl = Cliente {
            jid: jid.clone(),
            codigo,
            nome,
            telefone: tel,
            email,
            empresa,
            cidade,
            uf,
            status: "a".into(),
            criado,
            ..Default::default()
        };
        if salvar_cliente(c, &mut cl).is_err() {
            continue;
        }
        for doc in cnpj.split([';', ',']).map(str::trim).filter(|d| !d.is_empty()) {
            adicionar_cnpj(c, cl.id, doc, "", "");
        }
        if let Some(f) = vendas
            && let Some(e) = etapas(c, f).into_iter().find(|e| e.nome == etapa)
        {
            mover_cartao(c, f, cl.id, e.id);
        }
    }
    if let Ok(mut st) = c.prepare("SELECT tipo,jid,titulo,corpo,criado FROM registros") {
        let regs: Vec<(String, String, String, String, i64)> = st
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))
            .map(|it| it.flatten().collect())
            .unwrap_or_default();
        for (tipo, jid, titulo, corpo, criado) in regs {
            let Some(cl) = cliente_por_jid(c, &jid) else { continue };
            match tipo.as_str() {
                "nota" => {
                    let _ = c.execute(
                        "INSERT INTO anotacoes(cliente,texto,criado) VALUES(?1,?2,?3)",
                        params![cl.id, if corpo.is_empty() { &titulo } else { &corpo }, criado],
                    );
                }
                "chamado" => {
                    let _ = c.execute(
                        "INSERT INTO ocorrencias(cliente,motivo,obs,criado) VALUES(?1,?2,?3,?4)",
                        params![cl.id, titulo, corpo, criado],
                    );
                }
                _ => {}
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Clientes
// ---------------------------------------------------------------------------

const COLS: &str =
    "id,jid,codigo,nome,telefone,email,empresa,cidade,uf,vendedor,status,grupo,extras,criado,status_desde";

fn cliente_da_linha(r: &rusqlite::Row) -> rusqlite::Result<Cliente> {
    let extras: String = r.get(12)?;
    Ok(Cliente {
        id: r.get(0)?,
        jid: r.get::<_, Option<String>>(1)?.unwrap_or_default(),
        codigo: r.get(2)?,
        nome: r.get(3)?,
        telefone: r.get(4)?,
        email: r.get(5)?,
        empresa: r.get(6)?,
        cidade: r.get(7)?,
        uf: r.get(8)?,
        vendedor: r.get(9)?,
        status: r.get(10)?,
        grupo: r.get::<_, i64>(11)? != 0,
        extras: serde_json::from_str::<Map<String, Value>>(&extras).unwrap_or_default(),
        criado: r.get(13)?,
        status_desde: r.get(14)?,
    })
}

pub fn cliente_por_jid(c: &Connection, jid: &str) -> Option<Cliente> {
    c.query_row(&format!("SELECT {COLS} FROM clientes WHERE jid=?1"), [jid], cliente_da_linha)
        .optional()
        .ok()
        .flatten()
}

pub fn cliente_por_id(c: &Connection, id: i64) -> Option<Cliente> {
    c.query_row(&format!("SELECT {COLS} FROM clientes WHERE id=?1"), [id], cliente_da_linha)
        .optional()
        .ok()
        .flatten()
}

fn proximo_codigo(c: &Connection) -> String {
    let n: i64 = c
        .query_row("SELECT COALESCE(MAX(id),0)+1 FROM clientes", [], |r| r.get(0))
        .unwrap_or(1);
    format!("CLI-{n:04}")
}

pub fn salvar_cliente(c: &Connection, cl: &mut Cliente) -> rusqlite::Result<()> {
    let t = agora();
    let extras = Value::Object(cl.extras.clone()).to_string();
    if cl.id == 0 {
        if cl.codigo.is_empty() {
            cl.codigo = proximo_codigo(c);
        }
        if cl.criado == 0 {
            cl.criado = t;
        }
        if cl.status.is_empty() {
            cl.status = "a".into();
        }
        cl.status_desde = t;
        c.execute(
            "INSERT INTO clientes(jid,codigo,nome,telefone,email,empresa,cidade,uf,vendedor,status,grupo,extras,criado,status_desde,atualizado)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15)",
            params![
                if cl.jid.is_empty() { None } else { Some(&cl.jid) },
                cl.codigo, cl.nome, cl.telefone, cl.email, cl.empresa, cl.cidade, cl.uf, cl.vendedor,
                cl.status, cl.grupo as i64, extras, cl.criado, cl.status_desde, t
            ],
        )?;
        cl.id = c.last_insert_rowid();
    } else {
        c.execute(
            "UPDATE clientes SET nome=?2,telefone=?3,email=?4,empresa=?5,cidade=?6,uf=?7,vendedor=?8,
             status=?9,grupo=?10,extras=?11,status_desde=?12,atualizado=?13 WHERE id=?1",
            params![
                cl.id, cl.nome, cl.telefone, cl.email, cl.empresa, cl.cidade, cl.uf, cl.vendedor,
                cl.status, cl.grupo as i64, extras, cl.status_desde, t
            ],
        )?;
    }
    Ok(())
}

/// O cliente da conversa, criado na hora para conversas diretas. Grupos só
/// viram cliente quando alguém os ativa.
pub fn garantir_cliente(c: &Connection, jid: &str, nome: &str, grupo: bool, vendedor: &str) -> Option<Cliente> {
    if let Some(cl) = cliente_por_jid(c, jid) {
        return Some(cl);
    }
    if grupo {
        return None;
    }
    let mut cl = Cliente {
        jid: jid.into(),
        nome: nome.into(),
        telefone: telefone_do_jid(jid),
        vendedor: vendedor.into(),
        status: "a".into(),
        ..Default::default()
    };
    salvar_cliente(c, &mut cl).ok()?;
    Some(cl)
}

pub fn ativar_grupo(c: &Connection, jid: &str, nome: &str, vendedor: &str) -> Option<Cliente> {
    let mut cl = Cliente {
        jid: jid.into(),
        nome: nome.into(),
        vendedor: vendedor.into(),
        status: "a".into(),
        grupo: true,
        ..Default::default()
    };
    salvar_cliente(c, &mut cl).ok()?;
    registrar(c, cl.id, "Grupo ativado como cliente");
    Some(cl)
}

pub fn telefone_do_jid(jid: &str) -> String {
    match jid.split_once('@') {
        Some((n, "s.whatsapp.net")) => {
            let d = so_digitos(n);
            // 55 43 99999-8888
            if d.len() == 13 && d.starts_with("55") {
                format!("+{} {} {}-{}", &d[..2], &d[2..4], &d[4..9], &d[9..])
            } else if d.len() == 12 && d.starts_with("55") {
                format!("+{} {} {}-{}", &d[..2], &d[2..4], &d[4..8], &d[8..])
            } else {
                format!("+{d}")
            }
        }
        _ => String::new(),
    }
}

pub fn todos_clientes(c: &Connection) -> Vec<Cliente> {
    let Ok(mut st) = c.prepare(&format!("SELECT {COLS} FROM clientes ORDER BY nome COLLATE NOCASE")) else {
        return Vec::new();
    };
    st.query_map([], cliente_da_linha)
        .map(|it| it.flatten().collect())
        .unwrap_or_default()
}

pub fn status_de_todos(c: &Connection) -> std::collections::HashMap<String, String> {
    let mut m = std::collections::HashMap::new();
    if let Ok(mut st) = c.prepare("SELECT jid,status FROM clientes WHERE jid IS NOT NULL") {
        if let Ok(it) = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))) {
            for (j, s) in it.flatten() {
                m.insert(j, s);
            }
        }
    }
    m
}

// ---------------------------------------------------------------------------
// CNPJs, códigos, ocorrências, anotações, agenda e histórico
// ---------------------------------------------------------------------------

pub fn cnpjs(c: &Connection, cliente: i64) -> Vec<Cnpj> {
    let Ok(mut st) = c.prepare("SELECT id,cnpj,razao,situacao FROM cnpjs WHERE cliente=?1 ORDER BY id") else {
        return Vec::new();
    };
    st.query_map([cliente], |r| {
        Ok(Cnpj { id: r.get(0)?, cnpj: r.get(1)?, razao: r.get(2)?, situacao: r.get(3)? })
    })
    .map(|it| it.flatten().collect())
    .unwrap_or_default()
}

pub fn adicionar_cnpj(c: &Connection, cliente: i64, cnpj: &str, razao: &str, situacao: &str) {
    let _ = c.execute(
        "INSERT INTO cnpjs(cliente,cnpj,razao,situacao) VALUES(?1,?2,?3,?4)",
        params![cliente, cnpj, razao, situacao],
    );
}

pub fn atualizar_cnpj(c: &Connection, id: i64, razao: &str, situacao: &str) {
    let _ = c.execute(
        "UPDATE cnpjs SET razao=?2, situacao=?3 WHERE id=?1",
        params![id, razao, situacao],
    );
}

pub fn remover_cnpj(c: &Connection, id: i64) {
    let _ = c.execute("DELETE FROM cnpjs WHERE id=?1", [id]);
}

pub fn codigos(c: &Connection, cliente: i64) -> Vec<(i64, String)> {
    let Ok(mut st) = c.prepare("SELECT id,codigo FROM codigos WHERE cliente=?1 ORDER BY id") else {
        return Vec::new();
    };
    st.query_map([cliente], |r| Ok((r.get(0)?, r.get(1)?)))
        .map(|it| it.flatten().collect())
        .unwrap_or_default()
}

pub fn adicionar_codigo(c: &Connection, cliente: i64, codigo: &str) {
    let _ = c.execute(
        "INSERT INTO codigos(cliente,codigo) SELECT ?1,?2 WHERE NOT EXISTS
         (SELECT 1 FROM codigos WHERE cliente=?1 AND codigo=?2)",
        params![cliente, codigo],
    );
}

pub fn remover_codigo(c: &Connection, id: i64) {
    let _ = c.execute("DELETE FROM codigos WHERE id=?1", [id]);
}

pub fn ocorrencias(c: &Connection, cliente: i64) -> Vec<Ocorrencia> {
    let Ok(mut st) = c.prepare(
        "SELECT id,motivo,prioridade,obs,aberta,autor,criado FROM ocorrencias WHERE cliente=?1 ORDER BY criado DESC, id DESC",
    ) else {
        return Vec::new();
    };
    st.query_map([cliente], |r| {
        Ok(Ocorrencia {
            id: r.get(0)?,
            motivo: r.get(1)?,
            prioridade: r.get(2)?,
            obs: r.get(3)?,
            aberta: r.get::<_, i64>(4)? != 0,
            autor: r.get(5)?,
            criado: r.get(6)?,
        })
    })
    .map(|it| it.flatten().collect())
    .unwrap_or_default()
}

pub fn nova_ocorrencia(c: &Connection, cliente: i64, motivo: &str, prioridade: &str, obs: &str, autor: &str) {
    let _ = c.execute(
        "INSERT INTO ocorrencias(cliente,motivo,prioridade,obs,autor,criado) VALUES(?1,?2,?3,?4,?5,?6)",
        params![cliente, motivo, prioridade, obs, autor, agora()],
    );
    registrar(c, cliente, &format!("Ocorrência registrada: {motivo}"));
}

pub fn alternar_ocorrencia(c: &Connection, id: i64) {
    let _ = c.execute("UPDATE ocorrencias SET aberta = 1 - aberta WHERE id=?1", [id]);
}

pub fn notas(c: &Connection, cliente: i64) -> Vec<Nota> {
    let Ok(mut st) = c.prepare(
        "SELECT id,texto,autor,criado FROM anotacoes WHERE cliente=?1 ORDER BY criado DESC, id DESC",
    ) else {
        return Vec::new();
    };
    st.query_map([cliente], |r| {
        Ok(Nota { id: r.get(0)?, texto: r.get(1)?, autor: r.get(2)?, criado: r.get(3)? })
    })
    .map(|it| it.flatten().collect())
    .unwrap_or_default()
}

pub fn nova_nota(c: &Connection, cliente: i64, texto: &str, autor: &str) {
    let _ = c.execute(
        "INSERT INTO anotacoes(cliente,texto,autor,criado) VALUES(?1,?2,?3,?4)",
        params![cliente, texto, autor, agora()],
    );
}

pub fn remover_nota(c: &Connection, id: i64) {
    let _ = c.execute("DELETE FROM anotacoes WHERE id=?1", [id]);
}

/// Registros dos botões criados pelo usuário.
pub fn entradas(c: &Connection, cliente: i64, botao: &str) -> Vec<Nota> {
    let Ok(mut st) = c.prepare(
        "SELECT id,texto,autor,criado FROM entradas WHERE cliente=?1 AND botao=?2 ORDER BY criado DESC, id DESC",
    ) else {
        return Vec::new();
    };
    st.query_map(params![cliente, botao], |r| {
        Ok(Nota { id: r.get(0)?, texto: r.get(1)?, autor: r.get(2)?, criado: r.get(3)? })
    })
    .map(|it| it.flatten().collect())
    .unwrap_or_default()
}

pub fn nova_entrada(c: &Connection, cliente: i64, botao: &str, texto: &str, autor: &str) {
    let _ = c.execute(
        "INSERT INTO entradas(cliente,botao,texto,autor,criado) VALUES(?1,?2,?3,?4,?5)",
        params![cliente, botao, texto, autor, agora()],
    );
}

pub fn agenda(c: &Connection, cliente: i64) -> Vec<Agenda> {
    let Ok(mut st) = c.prepare(
        "SELECT id,titulo,quando,feito FROM agenda WHERE cliente=?1 ORDER BY feito, quando",
    ) else {
        return Vec::new();
    };
    st.query_map([cliente], |r| {
        Ok(Agenda { id: r.get(0)?, titulo: r.get(1)?, quando: r.get(2)?, feito: r.get::<_, i64>(3)? != 0 })
    })
    .map(|it| it.flatten().collect())
    .unwrap_or_default()
}

pub fn novo_compromisso(c: &Connection, cliente: i64, titulo: &str, quando: &str) {
    let _ = c.execute(
        "INSERT INTO agenda(cliente,titulo,quando,criado) VALUES(?1,?2,?3,?4)",
        params![cliente, titulo, quando, agora()],
    );
}

pub fn alternar_compromisso(c: &Connection, id: i64) {
    let _ = c.execute("UPDATE agenda SET feito = 1 - feito WHERE id=?1", [id]);
}

pub fn registrar(c: &Connection, cliente: i64, texto: &str) {
    let _ = c.execute(
        "INSERT INTO historico(cliente,texto,criado) VALUES(?1,?2,?3)",
        params![cliente, texto, agora()],
    );
}

pub fn historico(c: &Connection, cliente: i64, limite: i64) -> Vec<Evento> {
    let Ok(mut st) = c.prepare(
        "SELECT texto,criado FROM historico WHERE cliente=?1 ORDER BY criado DESC, id DESC LIMIT ?2",
    ) else {
        return Vec::new();
    };
    st.query_map(params![cliente, limite], |r| Ok(Evento { texto: r.get(0)?, criado: r.get(1)? }))
        .map(|it| it.flatten().collect())
        .unwrap_or_default()
}

pub fn contar(c: &Connection, tabela: &str, cliente: i64, extra: &str) -> i64 {
    c.query_row(
        &format!("SELECT count(*) FROM {tabela} WHERE cliente=?1 {extra}"),
        [cliente],
        |r| r.get(0),
    )
    .unwrap_or(0)
}

// ---------------------------------------------------------------------------
// Funis
// ---------------------------------------------------------------------------

pub fn funis(c: &Connection) -> Vec<Funil> {
    let Ok(mut st) = c.prepare("SELECT id,nome FROM funis ORDER BY ordem,id") else {
        return Vec::new();
    };
    st.query_map([], |r| Ok(Funil { id: r.get(0)?, nome: r.get(1)? }))
        .map(|it| it.flatten().collect())
        .unwrap_or_default()
}

pub fn funil_por_nome(c: &Connection, nome: &str) -> Option<i64> {
    c.query_row("SELECT id FROM funis WHERE nome=?1", [nome], |r| r.get(0))
        .optional()
        .ok()
        .flatten()
}

pub fn etapas(c: &Connection, funil: i64) -> Vec<Etapa> {
    let Ok(mut st) = c.prepare("SELECT id,funil,nome,cor,ordem,ganho FROM etapas WHERE funil=?1 ORDER BY ordem,id")
    else {
        return Vec::new();
    };
    st.query_map([funil], |r| {
        Ok(Etapa {
            id: r.get(0)?,
            funil: r.get(1)?,
            nome: r.get(2)?,
            cor: r.get(3)?,
            ordem: r.get(4)?,
            ganho: r.get::<_, i64>(5)? != 0,
        })
    })
    .map(|it| it.flatten().collect())
    .unwrap_or_default()
}

/// Grava o funil editado: nome, etapas (novas têm id 0) e as removidas, cujos
/// cartões vão para a etapa anterior.
pub fn salvar_funil(c: &Connection, funil: i64, nome: &str, lista: &[Etapa]) {
    let _ = c.execute("UPDATE funis SET nome=?2 WHERE id=?1", params![funil, nome]);
    let antes = etapas(c, funil);
    let mut ids = Vec::new();
    for (i, e) in lista.iter().enumerate() {
        if e.id == 0 {
            let _ = c.execute(
                "INSERT INTO etapas(funil,nome,cor,ordem,ganho) VALUES(?1,?2,?3,?4,?5)",
                params![funil, e.nome, e.cor, i as i64, e.ganho as i64],
            );
            ids.push(c.last_insert_rowid());
        } else {
            let _ = c.execute(
                "UPDATE etapas SET nome=?2,cor=?3,ordem=?4,ganho=?5 WHERE id=?1",
                params![e.id, e.nome, e.cor, i as i64, e.ganho as i64],
            );
            ids.push(e.id);
        }
    }
    let destino = ids.first().copied();
    for velha in antes.iter().filter(|e| !ids.contains(&e.id)) {
        if let Some(d) = destino {
            let _ = c.execute("UPDATE cartoes SET etapa=?2 WHERE etapa=?1", params![velha.id, d]);
        } else {
            let _ = c.execute("DELETE FROM cartoes WHERE etapa=?1", [velha.id]);
        }
        let _ = c.execute("DELETE FROM etapas WHERE id=?1", [velha.id]);
    }
}

pub fn novo_funil(c: &Connection, nome: &str) -> i64 {
    let ordem: i64 = c.query_row("SELECT COALESCE(MAX(ordem),0)+1 FROM funis", [], |r| r.get(0)).unwrap_or(0);
    let _ = c.execute("INSERT INTO funis(nome,ordem) VALUES(?1,?2)", params![nome, ordem]);
    let f = c.last_insert_rowid();
    for (i, (e, cor)) in [("Novo", "#7c89a6"), ("Em andamento", "#fa8700"), ("Concluído", "#1fae63")]
        .iter()
        .enumerate()
    {
        let _ = c.execute(
            "INSERT INTO etapas(funil,nome,cor,ordem,ganho) VALUES(?1,?2,?3,?4,?5)",
            params![f, e, cor, i as i64, (i == 2) as i64],
        );
    }
    f
}

pub fn excluir_funil(c: &Connection, funil: i64) {
    let _ = c.execute("DELETE FROM cartoes WHERE funil=?1", [funil]);
    let _ = c.execute("DELETE FROM etapas WHERE funil=?1", [funil]);
    let _ = c.execute("DELETE FROM funis WHERE id=?1", [funil]);
}

pub fn cartoes(c: &Connection, funil: i64) -> Vec<Cartao> {
    let Ok(mut st) = c.prepare(
        "SELECT k.id,k.funil,k.etapa,k.cliente,k.valor,k.boleto,k.vence,k.desde,
                c.nome,COALESCE(c.jid,''),c.status,c.cidade,
                COALESCE((SELECT cnpj FROM cnpjs WHERE cliente=c.id ORDER BY id LIMIT 1),''),
                COALESCE((SELECT group_concat(codigo, ', ') FROM codigos WHERE cliente=c.id),''),
                (SELECT count(*) FROM ocorrencias WHERE cliente=c.id AND aberta=1),
                (SELECT count(*) FROM anotacoes WHERE cliente=c.id),
                COALESCE((SELECT MAX(numero) FROM pedidos WHERE cliente=c.id),0)
         FROM cartoes k JOIN clientes c ON c.id=k.cliente WHERE k.funil=?1 ORDER BY k.ordem, k.desde DESC",
    ) else {
        return Vec::new();
    };
    st.query_map([funil], |r| {
        Ok(Cartao {
            id: r.get(0)?,
            funil: r.get(1)?,
            etapa: r.get(2)?,
            cliente: r.get(3)?,
            valor: r.get(4)?,
            boleto: r.get(5)?,
            vence: r.get(6)?,
            desde: r.get(7)?,
            nome: r.get(8)?,
            jid: r.get(9)?,
            status: r.get(10)?,
            cidade: r.get(11)?,
            cnpj: r.get(12)?,
            codigos: r.get(13)?,
            ocorrencias: r.get(14)?,
            notas: r.get(15)?,
            pedido: r.get(16)?,
        })
    })
    .map(|it| it.flatten().collect())
    .unwrap_or_default()
}

/// Põe o cliente na etapa (cria o cartão se ainda não existe nesse funil).
pub fn mover_cartao(c: &Connection, funil: i64, cliente: i64, etapa: i64) {
    let atual: Option<i64> = c
        .query_row(
            "SELECT etapa FROM cartoes WHERE funil=?1 AND cliente=?2",
            params![funil, cliente],
            |r| r.get(0),
        )
        .optional()
        .ok()
        .flatten();
    let nome_etapa: String = c
        .query_row("SELECT nome FROM etapas WHERE id=?1", [etapa], |r| r.get(0))
        .unwrap_or_default();
    let nome_funil: String = c
        .query_row("SELECT nome FROM funis WHERE id=?1", [funil], |r| r.get(0))
        .unwrap_or_default();
    match atual {
        Some(e) if e == etapa => {}
        Some(_) => {
            let _ = c.execute(
                "UPDATE cartoes SET etapa=?3, desde=?4 WHERE funil=?1 AND cliente=?2",
                params![funil, cliente, etapa, agora()],
            );
            registrar(c, cliente, &format!("Funil {nome_funil}: movido para {nome_etapa}"));
        }
        None => {
            let _ = c.execute(
                "INSERT INTO cartoes(funil,etapa,cliente,desde) VALUES(?1,?2,?3,?4)",
                params![funil, etapa, cliente, agora()],
            );
            registrar(c, cliente, &format!("Funil {nome_funil}: entrou em {nome_etapa}"));
        }
    }
}

pub fn atualizar_cartao(c: &Connection, id: i64, valor: f64, boleto: &str, vence: &str) {
    let _ = c.execute(
        "UPDATE cartoes SET valor=?2, boleto=?3, vence=?4 WHERE id=?1",
        params![id, valor, boleto, vence],
    );
}

pub fn remover_cartao(c: &Connection, id: i64) {
    let _ = c.execute("DELETE FROM cartoes WHERE id=?1", [id]);
}

/// O cartão do cliente no primeiro funil onde ele está.
pub fn cartao_do_cliente(c: &Connection, cliente: i64) -> Option<(String, String, f64, i64, i64)> {
    c.query_row(
        "SELECT f.nome, e.nome, k.valor, k.desde, k.id FROM cartoes k JOIN funis f ON f.id=k.funil
         JOIN etapas e ON e.id=k.etapa WHERE k.cliente=?1 ORDER BY f.ordem LIMIT 1",
        [cliente],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
    )
    .optional()
    .ok()
    .flatten()
}

// ---------------------------------------------------------------------------
// Produtos e unidades
// ---------------------------------------------------------------------------

pub fn produtos(c: &Connection, busca: &str, categoria: &str, so_ativos: bool) -> Vec<Produto> {
    let q = format!("%{}%", busca.trim());
    let Ok(mut st) = c.prepare(
        "SELECT id,codigo,nome,categoria,unidade,preco,por_caixa,descricao,ativo,atualizado FROM produtos
         WHERE (codigo LIKE ?1 OR nome LIKE ?1) AND (?2='' OR categoria=?2) AND (?3=0 OR ativo=1)
         ORDER BY categoria COLLATE NOCASE, codigo COLLATE NOCASE LIMIT 500",
    ) else {
        return Vec::new();
    };
    st.query_map(params![q, categoria, so_ativos as i64], |r| {
        Ok(Produto {
            id: r.get(0)?,
            codigo: r.get(1)?,
            nome: r.get(2)?,
            categoria: r.get(3)?,
            unidade: r.get(4)?,
            preco: r.get(5)?,
            por_caixa: r.get(6)?,
            descricao: r.get(7)?,
            ativo: r.get::<_, i64>(8)? != 0,
            atualizado: r.get(9)?,
        })
    })
    .map(|it| it.flatten().collect())
    .unwrap_or_default()
}

pub fn salvar_produto(c: &Connection, p: &mut Produto) {
    let t = agora();
    if p.id == 0 {
        let _ = c.execute(
            "INSERT INTO produtos(codigo,nome,categoria,unidade,preco,por_caixa,descricao,ativo,atualizado)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",
            params![p.codigo, p.nome, p.categoria, p.unidade, p.preco, p.por_caixa, p.descricao, p.ativo as i64, t],
        );
        p.id = c.last_insert_rowid();
    } else {
        let _ = c.execute(
            "UPDATE produtos SET codigo=?2,nome=?3,categoria=?4,unidade=?5,preco=?6,por_caixa=?7,descricao=?8,ativo=?9,atualizado=?10 WHERE id=?1",
            params![p.id, p.codigo, p.nome, p.categoria, p.unidade, p.preco, p.por_caixa, p.descricao, p.ativo as i64, t],
        );
    }
    p.atualizado = t;
}

pub fn remover_produto(c: &Connection, id: i64) {
    let _ = c.execute("DELETE FROM produtos WHERE id=?1", [id]);
}

pub fn categorias(c: &Connection) -> Vec<String> {
    let Ok(mut st) = c.prepare("SELECT DISTINCT categoria FROM produtos WHERE categoria<>'' ORDER BY 1") else {
        return Vec::new();
    };
    st.query_map([], |r| r.get(0)).map(|it| it.flatten().collect()).unwrap_or_default()
}

pub fn unidades(c: &Connection) -> Vec<String> {
    let Ok(mut st) = c.prepare("SELECT sigla FROM unidades ORDER BY ordem, sigla") else {
        return Vec::new();
    };
    st.query_map([], |r| r.get(0)).map(|it| it.flatten().collect()).unwrap_or_default()
}

pub fn adicionar_unidade(c: &Connection, sigla: &str) {
    let ordem: i64 = c.query_row("SELECT COALESCE(MAX(ordem),0)+1 FROM unidades", [], |r| r.get(0)).unwrap_or(0);
    let _ = c.execute("INSERT OR IGNORE INTO unidades(sigla,ordem) VALUES(?1,?2)", params![sigla, ordem]);
}

pub fn remover_unidade(c: &Connection, sigla: &str) {
    let _ = c.execute("DELETE FROM unidades WHERE sigla=?1", [sigla]);
}

pub fn vendido_30d(c: &Connection, codigo: &str) -> f64 {
    c.query_row(
        "SELECT COALESCE(SUM(i.qtd),0) FROM pedido_itens i JOIN pedidos p ON p.id=i.pedido
         WHERE i.codigo=?1 AND p.criado>=?2",
        params![codigo, agora() - 30 * 86_400],
        |r| r.get(0),
    )
    .unwrap_or(0.0)
}

// ---------------------------------------------------------------------------
// Pedidos e arquivos
// ---------------------------------------------------------------------------

pub fn proximo_pedido(c: &Connection) -> i64 {
    c.query_row("SELECT COALESCE(MAX(numero),0)+1 FROM pedidos", [], |r| r.get(0)).unwrap_or(1)
}

pub fn salvar_pedido(c: &Connection, p: &mut Pedido, itens: &[Item], vendedor: &str) {
    p.criado = agora();
    let _ = c.execute(
        "INSERT INTO pedidos(numero,cliente,desconto,frete,validade,pagamento,total,vendedor,criado,arquivo)
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
        params![p.numero, p.cliente, p.desconto, p.frete, p.validade, p.pagamento, p.total, vendedor, p.criado, p.arquivo],
    );
    p.id = c.last_insert_rowid();
    for i in itens {
        let _ = c.execute(
            "INSERT INTO pedido_itens(pedido,codigo,nome,qtd,unidade,preco) VALUES(?1,?2,?3,?4,?5,?6)",
            params![p.id, i.codigo, i.nome, i.qtd, i.unidade, i.preco],
        );
    }
    registrar(c, p.cliente, &format!("Pedido {:04} gerado: {}", p.numero, super::util::brl(p.total)));
}

pub fn pedidos(c: &Connection, cliente: i64) -> Vec<Pedido> {
    let Ok(mut st) = c.prepare(
        "SELECT id,numero,cliente,desconto,frete,validade,pagamento,total,criado,arquivo FROM pedidos
         WHERE cliente=?1 ORDER BY numero DESC",
    ) else {
        return Vec::new();
    };
    st.query_map([cliente], |r| {
        Ok(Pedido {
            id: r.get(0)?,
            numero: r.get(1)?,
            cliente: r.get(2)?,
            desconto: r.get(3)?,
            frete: r.get(4)?,
            validade: r.get(5)?,
            pagamento: r.get(6)?,
            total: r.get(7)?,
            criado: r.get(8)?,
            arquivo: r.get(9)?,
        })
    })
    .map(|it| it.flatten().collect())
    .unwrap_or_default()
}

pub fn arquivos(c: &Connection, cliente: i64) -> Vec<Arquivo> {
    let Ok(mut st) = c.prepare(
        "SELECT id,nome,caminho,tipo,criado,tamanho FROM arquivos WHERE cliente=?1 ORDER BY criado DESC, id DESC",
    ) else {
        return Vec::new();
    };
    st.query_map([cliente], |r| {
        Ok(Arquivo {
            id: r.get(0)?,
            nome: r.get(1)?,
            caminho: r.get(2)?,
            tipo: r.get(3)?,
            criado: r.get(4)?,
            tamanho: r.get(5)?,
        })
    })
    .map(|it| it.flatten().collect())
    .unwrap_or_default()
}

pub fn novo_arquivo(c: &Connection, cliente: i64, nome: &str, caminho: &str, tipo: &str, tamanho: i64) {
    let _ = c.execute(
        "INSERT INTO arquivos(cliente,nome,caminho,tipo,criado,tamanho) VALUES(?1,?2,?3,?4,?5,?6)",
        params![cliente, nome, caminho, tipo, agora(), tamanho],
    );
}

pub fn remover_arquivo(c: &Connection, id: i64) {
    let _ = c.execute("DELETE FROM arquivos WHERE id=?1", [id]);
}

// ---------------------------------------------------------------------------
// Mensagens (para o relatório)
// ---------------------------------------------------------------------------

pub fn anotar_mensagem(c: &Connection, id: &str, jid: &str, de_mim: bool, vendedor: &str, criado: i64) {
    let _ = c.execute(
        "INSERT OR IGNORE INTO mensagens(id,jid,de_mim,vendedor,criado) VALUES(?1,?2,?3,?4,?5)",
        params![id, jid, de_mim as i64, vendedor, criado],
    );
}

#[derive(Clone, Debug, Default)]
pub struct Linha {
    pub vendedor: String,
    pub enviadas: i64,
    pub recebidas: i64,
    pub clientes: i64,
    pub pedidos: i64,
    pub vendido: f64,
}

/// Números do relatório desde `desde`, por vendedor e no total (primeira linha).
pub fn relatorio(c: &Connection, desde: i64) -> Vec<Linha> {
    let mut linhas: Vec<Linha> = Vec::new();
    fn por(linhas: &mut Vec<Linha>, v: &str) -> usize {
        if let Some(i) = linhas.iter().position(|l| l.vendedor == v) {
            i
        } else {
            linhas.push(Linha { vendedor: v.to_string(), ..Default::default() });
            linhas.len() - 1
        }
    }
    let mut vend_msgs: Vec<(String, i64, i64, i64)> = Vec::new();
    if let Ok(mut st) = c.prepare(
        "SELECT m.vendedor, SUM(m.de_mim), SUM(1-m.de_mim),
                COUNT(DISTINCT CASE WHEN c.id IS NOT NULL THEN m.jid END)
         FROM mensagens m LEFT JOIN clientes c ON c.jid=m.jid WHERE m.criado>=?1 GROUP BY m.vendedor",
    ) && let Ok(it) = st.query_map([desde], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
    {
        vend_msgs = it.flatten().collect();
    }
    for (v, e, r, cl) in vend_msgs {
        let i = por(&mut linhas, &v);
        linhas[i].enviadas += e;
        linhas[i].recebidas += r;
        linhas[i].clientes += cl;
    }
    let mut vend_ped: Vec<(String, i64, f64)> = Vec::new();
    if let Ok(mut st) =
        c.prepare("SELECT vendedor, count(*), COALESCE(SUM(total),0) FROM pedidos WHERE criado>=?1 GROUP BY vendedor")
        && let Ok(it) = st.query_map([desde], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
    {
        vend_ped = it.flatten().collect();
    }
    for (v, n, t) in vend_ped {
        let i = por(&mut linhas, &v);
        linhas[i].pedidos += n;
        linhas[i].vendido += t;
    }
    let mut total = Linha { vendedor: "Todos".into(), ..Default::default() };
    for l in &linhas {
        total.enviadas += l.enviadas;
        total.recebidas += l.recebidas;
        total.clientes += l.clientes;
        total.pedidos += l.pedidos;
        total.vendido += l.vendido;
    }
    linhas.sort_by(|a, b| b.vendido.total_cmp(&a.vendido));
    let mut saida = vec![total];
    saida.extend(linhas);
    saida
}

/// Vendido por dia (do mais antigo ao mais novo), para o gráfico.
pub fn vendas_por_dia(c: &Connection, dias: i64) -> Vec<f64> {
    let hoje = (agora() + super::util::FUSO).div_euclid(86_400);
    let mut v = vec![0.0; dias as usize];
    if let Ok(mut st) = c.prepare("SELECT criado, total FROM pedidos WHERE criado>=?1")
        && let Ok(it) = st.query_map([agora() - dias * 86_400], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, f64>(1)?)))
    {
        for (t, total) in it.flatten() {
            let d = (t + super::util::FUSO).div_euclid(86_400);
            let i = dias - 1 - (hoje - d);
            if (0..dias).contains(&i) {
                v[i as usize] += total;
            }
        }
    }
    v
}

/// Linhas de uma consulta como texto, para a exportação.
pub fn tabela(c: &Connection, sql: &str) -> (Vec<String>, Vec<Vec<Value>>) {
    let Ok(mut st) = c.prepare(sql) else {
        return (Vec::new(), Vec::new());
    };
    let nomes: Vec<String> = st.column_names().iter().map(|s| s.to_string()).collect();
    let n = nomes.len();
    let linhas = st
        .query_map([], |r| {
            let mut v = Vec::with_capacity(n);
            for i in 0..n {
                let x = match r.get_ref(i)? {
                    rusqlite::types::ValueRef::Null => Value::Null,
                    rusqlite::types::ValueRef::Integer(i) => Value::from(i),
                    rusqlite::types::ValueRef::Real(f) => Value::from(f),
                    rusqlite::types::ValueRef::Text(t) => Value::from(String::from_utf8_lossy(t).to_string()),
                    rusqlite::types::ValueRef::Blob(_) => Value::Null,
                };
                v.push(x);
            }
            Ok(v)
        })
        .map(|it| it.flatten().collect())
        .unwrap_or_default();
    (nomes, linhas)
}
