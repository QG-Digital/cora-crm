//! CORA CRM: o CRM de vendas da QG Digital dentro do WhatsApp nativo.
//!
//! O módulo mexe o mínimo possível no resto do app. A interface chama:
//! - [`show`] uma vez por quadro, para o painel do cliente à direita da conversa;
//! - [`pagina`] para as telas cheias (Funil, Produtos, Doar, Personalizar);
//! - [`rail_botoes`] para os botões da barra da esquerda;
//! - [`envio_bloqueado`] no campo de mensagem, que trava com cliente bloqueado;
//! - [`sobreposicao`] para a abertura e as boas-vindas.
//!
//! O estado fica numa `thread_local` e o banco num SQLite local (`crm.sqlite`).

mod db;
mod doacao;
mod exportar;
mod funil;
mod painel;
mod pdf;
mod personalizar;
mod produtos;
mod util;

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use egui::{Color32, CornerRadius, Frame, Margin, Rect, RichText, Sense, Stroke, Vec2, pos2, vec2};
use rusqlite::Connection;
use serde_json::{Value, json};

use crate::app::App;
use crate::model::{ChatKind, Page};
use crate::theme::{self, Palette};

pub use util::brl;

const ICONE_QG: &[u8] = include_bytes!("../assets/qg/qg_icon_512.png");

/// O que o CRM mostra no lugar da conversa.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pagina {
    Nenhuma,
    Funil,
    Produtos,
    Doar,
    Personalizar,
}

/// Resultado de tarefas em segundo plano.
pub(crate) enum Evento {
    Cnpj { id: i64, razao: String, situacao: String, cidade: String, uf: String, erro: Option<String> },
    Pix(Result<doacao::PixGerado, String>),
    PixPago(String),
    Aviso(String, bool),
}

pub(crate) type Caixa = Arc<Mutex<Vec<Evento>>>;

/// Um botão do painel (Ocorrências, Anotações...). Os quatro primeiros são do
/// sistema; os outros são do usuário e guardam entradas de texto.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct Botao {
    pub id: String,
    pub nome: String,
    pub painel: bool,
    pub cartao: bool,
}

/// Um campo a mais no cadastro do cliente.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct Campo {
    pub nome: String,
    /// texto, numero, valor, data, lista ou simnao.
    pub tipo: String,
    pub opcoes: String,
    pub obrig: bool,
}

/// O que dá para ligar e desligar na interface.
#[derive(Clone, Debug)]
pub(crate) struct Preferencias {
    pub vendedor: String,
    pub empresa: String,
    pub cor_a: Color32,
    pub cor_i: Color32,
    pub cor_b: Color32,
    pub cor_g: Color32,
    pub botoes: Vec<Botao>,
    pub campos: Vec<Campo>,
    pub abas: Vec<(String, bool)>,
    pub motivos: Vec<String>,
    /// O que o cartão do funil mostra.
    pub no_cartao: Vec<(String, bool)>,
}

impl Preferencias {
    fn ler(c: &Connection) -> Self {
        let cor = |k: &str, padrao: u32| {
            db::config_ler(c, k)
                .and_then(|s| util::cor(&s))
                .unwrap_or(Color32::from_rgb((padrao >> 16) as u8, (padrao >> 8) as u8, padrao as u8))
        };
        let botoes = db::config_ler(c, "botoes")
            .and_then(|s| serde_json::from_str::<Vec<Botao>>(&s).ok())
            .filter(|b| !b.is_empty())
            .unwrap_or_else(|| {
                [
                    ("ocorrencias", "Ocorrências", true, true),
                    ("anotacoes", "Anotações", true, true),
                    ("historico", "Histórico", true, true),
                    ("agenda", "Agenda", true, false),
                ]
                .into_iter()
                .map(|(id, nome, painel, cartao)| Botao { id: id.into(), nome: nome.into(), painel, cartao })
                .collect()
            });
        let campos = db::config_ler(c, "campos")
            .and_then(|s| serde_json::from_str::<Vec<Campo>>(&s).ok())
            .unwrap_or_else(|| {
                vec![Campo {
                    nome: "Segmento".into(),
                    tipo: "lista".into(),
                    opcoes: "Indústria;Comércio;Bares e restaurantes;Serviços;Agro".into(),
                    obrig: false,
                }]
            });
        let lista = |k: &str, padrao: &[&str]| -> Vec<(String, bool)> {
            let salvos: Option<Vec<(String, bool)>> =
                db::config_ler(c, k).and_then(|s| serde_json::from_str(&s).ok());
            let mut v = salvos.unwrap_or_default();
            for p in padrao {
                if !v.iter().any(|(n, _)| n == p) {
                    v.push((p.to_string(), true));
                }
            }
            v
        };
        Self {
            vendedor: db::config_ler(c, "vendedor").unwrap_or_default(),
            empresa: db::config_ler(c, "empresa").unwrap_or_default(),
            cor_a: cor("cor_a", 0x34c77b),
            cor_i: cor("cor_i", 0xf2b705),
            cor_b: cor("cor_b", 0xef4b4b),
            cor_g: cor("cor_g", 0x6d7fa6),
            botoes,
            campos,
            abas: lista("abas", &["Cliente", "Pedido", "Arquivos", "Relatório"]),
            motivos: db::config_ler(c, "motivos")
                .unwrap_or_default()
                .split(';')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(String::from)
                .collect(),
            no_cartao: lista("no_cartao", &["CNPJ", "Código", "Cidade", "Dias na etapa"]),
        }
    }

    fn gravar(&self, c: &Connection) {
        db::config_gravar(c, "vendedor", self.vendedor.trim());
        db::config_gravar(c, "empresa", self.empresa.trim());
        db::config_gravar(c, "cor_a", &util::hex(self.cor_a));
        db::config_gravar(c, "cor_i", &util::hex(self.cor_i));
        db::config_gravar(c, "cor_b", &util::hex(self.cor_b));
        db::config_gravar(c, "cor_g", &util::hex(self.cor_g));
        db::config_gravar(c, "botoes", &serde_json::to_string(&self.botoes).unwrap_or_default());
        db::config_gravar(c, "campos", &serde_json::to_string(&self.campos).unwrap_or_default());
        db::config_gravar(c, "abas", &serde_json::to_string(&self.abas).unwrap_or_default());
        db::config_gravar(c, "no_cartao", &serde_json::to_string(&self.no_cartao).unwrap_or_default());
        db::config_gravar(c, "motivos", &self.motivos.join(";"));
    }

    pub fn cor_status(&self, s: &str) -> Color32 {
        match s {
            "i" => self.cor_i,
            "b" => self.cor_b,
            "g" => self.cor_g,
            _ => self.cor_a,
        }
    }

    pub fn mostra(&self, lista: &[(String, bool)], nome: &str) -> bool {
        lista.iter().find(|(n, _)| n == nome).is_none_or(|(_, v)| *v)
    }
}

pub(crate) fn nome_status(s: &str) -> &'static str {
    match s {
        "i" => "Inativo",
        "b" => "Bloqueado",
        "g" => "Grupo",
        _ => "Ativo",
    }
}

pub(crate) struct Crm {
    pub db: Option<Connection>,
    pub pasta: PathBuf,
    pub erro_db: Option<String>,
    pub pagina: Pagina,
    pub painel_aberto: bool,
    pub prefs: Preferencias,
    pub status: HashMap<String, String>,
    pub caixa: Caixa,
    pub aviso: Option<(String, bool, f64)>,
    pub painel: painel::Estado,
    pub funil: funil::Estado,
    pub produtos: produtos::Estado,
    pub personalizar: personalizar::Estado,
    pub doacao: doacao::Estado,
    pub logo: Option<egui::TextureHandle>,
    pub inicio: Option<f64>,
    pub boas_vindas: bool,
    pub varredura: f64,
    /// Abre um cliente do funil na conversa, no próximo quadro com o app.
    pub abrir_jid: Option<String>,
}

thread_local! {
    static ESTADO: RefCell<Option<Crm>> = const { RefCell::new(None) };
}

fn com<R>(f: impl FnOnce(&mut Crm) -> R) -> R {
    ESTADO.with(|cell| {
        let mut guarda = cell.borrow_mut();
        let crm = guarda.get_or_insert_with(Crm::novo);
        f(crm)
    })
}

impl Crm {
    fn novo() -> Self {
        let dirs = crate::paths::AppDirs::discover();
        let db_path = dirs.state.join("crm.sqlite");
        let pasta = dirs.state.join("crm");
        let (db, erro_db) = match db::abrir(&db_path) {
            Ok(c) => (Some(c), None),
            Err(e) => (None, Some(format!("Não consegui abrir o banco do CRM: {e}"))),
        };
        let prefs = db.as_ref().map_or_else(
            || Preferencias::ler(&Connection::open_in_memory().expect("sqlite em memória")),
            Preferencias::ler,
        );
        let status = db.as_ref().map(db::status_de_todos).unwrap_or_default();
        let boas_vindas = db.as_ref().is_some_and(|c| db::config_ler(c, "boas_vindas").is_none());
        let mut crm = Crm {
            db,
            pasta,
            erro_db,
            pagina: Pagina::Nenhuma,
            painel_aberto: true,
            prefs,
            status,
            caixa: Arc::new(Mutex::new(Vec::new())),
            aviso: None,
            painel: painel::Estado::default(),
            funil: funil::Estado::default(),
            produtos: produtos::Estado::default(),
            personalizar: personalizar::Estado::default(),
            doacao: doacao::Estado::default(),
            logo: None,
            inicio: None,
            boas_vindas,
            varredura: -100.0,
            abrir_jid: None,
        };
        crm.painel.limpar_pedido();
        // Para prints de teste: CORA_PAGINA=funil|produtos|doar|personalizar e CORA_SEM_ABERTURA=1.
        if let Ok(p) = std::env::var("CORA_PAGINA") {
            crm.pagina = match p.as_str() {
                "funil" => Pagina::Funil,
                "produtos" => Pagina::Produtos,
                "doar" => Pagina::Doar,
                "personalizar" => Pagina::Personalizar,
                _ => Pagina::Nenhuma,
            };
            crm.funil.recarregar = true;
            crm.produtos.recarregar = true;
            if let Ok(a) = std::env::var("CORA_ABA") {
                crm.personalizar.aba = a.parse().unwrap_or(0);
                crm.painel.aba = match a.as_str() {
                    "pedido" => painel::Aba::Pedido,
                    "arquivos" => painel::Aba::Arquivos,
                    "relatorio" => painel::Aba::Relatorio,
                    _ => painel::Aba::Cliente,
                };
            }
        }
        if std::env::var_os("CORA_SEM_ABERTURA").is_some() {
            crm.inicio = Some(-100.0);
        }
        crm
    }

    pub fn dizer(&mut self, msg: impl Into<String>, erro: bool, ctx: &egui::Context) {
        self.aviso = Some((msg.into(), erro, ctx.input(|i| i.time)));
    }

    pub fn recarregar_status(&mut self) {
        if let Some(c) = &self.db {
            self.status = db::status_de_todos(c);
        }
    }

    pub fn logo(&mut self, ctx: &egui::Context) -> egui::TextureHandle {
        self.logo
            .get_or_insert_with(|| {
                let img = image::load_from_memory(ICONE_QG)
                    .map(|i| i.to_rgba8())
                    .unwrap_or_else(|_| image::RgbaImage::new(1, 1));
                let tamanho = [img.width() as usize, img.height() as usize];
                let cor = egui::ColorImage::from_rgba_unmultiplied(tamanho, img.as_raw());
                ctx.load_texture("cora-logo", cor, egui::TextureOptions::LINEAR)
            })
            .clone()
    }

    fn receber(&mut self, ctx: &egui::Context) {
        let eventos: Vec<Evento> = self.caixa.lock().map(|mut v| std::mem::take(&mut *v)).unwrap_or_default();
        for e in eventos {
            match e {
                Evento::Cnpj { id, razao, situacao, cidade, uf, erro } => {
                    if let Some(erro) = erro {
                        self.dizer(erro, true, ctx);
                        continue;
                    }
                    if let Some(c) = &self.db {
                        db::atualizar_cnpj(c, id, &razao, &situacao);
                    }
                    let f = &mut self.painel.form;
                    if f.empresa.trim().is_empty() {
                        f.empresa = razao.clone();
                    }
                    if f.cidade.trim().is_empty() && !cidade.is_empty() {
                        f.cidade = cidade;
                    }
                    if f.uf.trim().is_empty() && !uf.is_empty() {
                        f.uf = uf;
                    }
                    self.painel.sujo = true;
                    self.dizer(format!("CNPJ encontrado: {razao}"), false, ctx);
                }
                Evento::Pix(r) => self.doacao.receber_pix(r, ctx),
                Evento::PixPago(id) => {
                    if let Some(c) = &self.db {
                        self.doacao.confirmar(c, &id);
                    }
                    self.dizer("Doação recebida! Muito obrigado por apoiar a QG Digital.", false, ctx);
                }
                Evento::Aviso(m, erro) => self.dizer(m, erro, ctx),
            }
        }
    }

    /// Guarda as mensagens carregadas para o relatório, a cada 30 segundos.
    fn varrer_mensagens(&mut self, app: &App, agora: f64) {
        if agora - self.varredura < 30.0 {
            return;
        }
        self.varredura = agora;
        let Some(c) = &self.db else { return };
        let vendedor = self.prefs.vendedor.clone();
        let limite = util::agora() - 95 * 86_400;
        let _ = c.execute_batch("BEGIN");
        for (jid, conversa) in &app.conversations {
            for m in conversa.messages.iter().rev().take(400) {
                if m.timestamp < limite {
                    break;
                }
                db::anotar_mensagem(c, &format!("{jid}/{}", m.id), jid, m.from_me, &vendedor, m.timestamp);
            }
        }
        let _ = c.execute_batch("COMMIT");
    }
}

// ---------------------------------------------------------------------------
// Pontos de entrada chamados pela interface
// ---------------------------------------------------------------------------

/// O painel do cliente à direita da conversa. Chamado uma vez por quadro.
pub fn show(app: &mut App, ui: &mut egui::Ui) {
    let agora = ui.ctx().input(|i| i.time);
    com(|crm| {
        crm.receber(ui.ctx());
        crm.varrer_mensagens(app, agora);
        if let Some(jid) = crm.abrir_jid.take() {
            app.actions.push(crate::model::Action::Open(Page::Chats));
            app.actions.push(crate::model::Action::OpenChat(jid));
        }
        if app.page != Page::Chats || crm.pagina != Pagina::Nenhuma {
            return;
        }
        let chat = app.current_chat().map(|c| {
            (c.id.clone(), c.name.clone(), !matches!(c.kind, ChatKind::Direct), c.participants.len())
        });
        if ui.ctx().input(|i| i.modifiers.command && i.modifiers.shift && i.key_pressed(egui::Key::K)) {
            crm.painel_aberto = !crm.painel_aberto;
        }
        crm.painel_quadro(app, ui, chat);
    });
}

/// As telas cheias do CRM. Devolve `true` quando desenhou uma (e a conversa
/// não deve aparecer).
pub fn pagina(app: &mut App, ui: &mut egui::Ui) -> bool {
    com(|crm| {
        if crm.pagina == Pagina::Nenhuma {
            return false;
        }
        if matches!(app.page, Page::Settings | Page::Wallpaper) {
            crm.pagina = Pagina::Nenhuma;
            return false;
        }
        let paleta = app.palette;
        egui::CentralPanel::default()
            .frame(Frame::new().fill(paleta.chat).inner_margin(Margin::ZERO))
            .show(ui, |ui| match crm.pagina {
                Pagina::Funil => crm.funil_quadro(app, ui),
                Pagina::Produtos => crm.produtos_quadro(app, ui),
                Pagina::Doar => crm.doacao_quadro(app, ui),
                Pagina::Personalizar => crm.personalizar_quadro(app, ui),
                Pagina::Nenhuma => {}
            });
        crm.aviso_quadro(ui.ctx(), &paleta);
        true
    })
}

/// A página do CRM aberta agora.
pub fn pagina_atual() -> Pagina {
    com(|crm| crm.pagina)
}

pub fn abrir_pagina(p: Pagina) {
    com(|crm| {
        crm.pagina = p;
        if p == Pagina::Funil {
            crm.funil.recarregar = true;
        }
        if p == Pagina::Produtos {
            crm.produtos.recarregar = true;
        }
    });
}

/// Voltar às conversas (o botão Conversas e Chamadas da barra).
pub fn fechar_pagina() {
    com(|crm| crm.pagina = Pagina::Nenhuma);
}

/// O botão CRM: abre e fecha o painel do cliente.
pub fn alternar_painel() {
    com(|crm| {
        if crm.pagina != Pagina::Nenhuma {
            crm.pagina = Pagina::Nenhuma;
            crm.painel_aberto = true;
        } else {
            crm.painel_aberto = !crm.painel_aberto;
        }
    });
}

pub fn painel_aberto() -> bool {
    com(|crm| crm.painel_aberto && crm.pagina == Pagina::Nenhuma)
}

/// Cliente bloqueado: o campo de mensagem não envia.
pub fn envio_bloqueado(jid: &str) -> bool {
    com(|crm| crm.status.get(jid).is_some_and(|s| s == "b"))
}

/// A cor do status do cliente da conversa, para pintar a interface.
pub fn cor_da_conversa(jid: &str) -> Option<Color32> {
    com(|crm| crm.status.get(jid).map(|s| crm.prefs.cor_status(s)))
}

/// O status para a lista de conversas: nome e cor.
pub fn status_da_conversa(jid: &str) -> Option<(&'static str, Color32)> {
    com(|crm| crm.status.get(jid).map(|s| (nome_status(s), crm.prefs.cor_status(s))))
}

/// A faixa vermelha no lugar do campo de mensagem.
pub fn faixa_bloqueado(ui: &mut egui::Ui, paleta: &Palette) {
    let cor = com(|crm| crm.prefs.cor_b);
    Frame::new()
        .fill(util::misturar(paleta.panel, cor, 0.14))
        .stroke(Stroke::new(1.5, cor))
        .corner_radius(CornerRadius::same(22))
        .inner_margin(Margin::symmetric(16, 12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                theme::icon(ui, theme::Icon::Lock, 18.0, cor);
                ui.label(
                    RichText::new("Cliente bloqueado: o envio está travado. Mude o status no painel do CRM para liberar.")
                        .font(theme::medium(13.0))
                        .color(cor),
                );
            });
        });
}

/// Pinta a borda da conversa com a cor do status.
pub fn pintar_borda(ui: &egui::Ui, rect: Rect, jid: Option<&str>) {
    let Some(jid) = jid else { return };
    if !painel_aberto() {
        return;
    }
    if let Some(cor) = cor_da_conversa(jid) {
        ui.painter().rect_filled(
            Rect::from_min_max(rect.left_top(), pos2(rect.left() + 3.0, rect.bottom())),
            0.0,
            cor,
        );
    }
}

/// Abertura (primeiros instantes) e boas-vindas (primeira vez).
pub fn sobreposicao(app: &mut App, ctx: &egui::Context) {
    com(|crm| crm.sobreposicao_quadro(app, ctx));
}

/// Abre o CRM direto na tela de personalizar.
pub fn abrir_personalizar() {
    com(|crm| {
        crm.pagina = Pagina::Personalizar;
        crm.personalizar.recarregar = true;
    });
}

// ---------------------------------------------------------------------------
// Componentes visuais (densos, sem cara de cartão genérico)
// ---------------------------------------------------------------------------

pub(crate) mod kit {
    use super::*;

    pub fn campo_fundo(p: &Palette) -> Color32 {
        if p.dark { util::misturar(p.window, p.panel, 0.35) } else { Color32::from_rgb(0xf6, 0xf8, 0xfc) }
    }

    pub fn rotulo(ui: &mut egui::Ui, p: &Palette, t: &str) {
        ui.label(RichText::new(t).font(theme::regular(11.0)).color(p.secondary));
    }

    pub fn texto(ui: &mut egui::Ui, t: impl Into<String>, tam: f32, cor: Color32) -> egui::Response {
        ui.label(RichText::new(t.into()).font(theme::regular(tam)).color(cor))
    }

    pub fn forte(ui: &mut egui::Ui, t: impl Into<String>, tam: f32, cor: Color32) -> egui::Response {
        ui.label(RichText::new(t.into()).font(theme::semibold(tam)).color(cor))
    }

    /// Campo de texto de uma linha com rótulo em cima.
    pub fn campo(ui: &mut egui::Ui, p: &Palette, rot: &str, v: &mut String, largura: f32, dica: &str) -> egui::Response {
        let mut r = None;
        ui.allocate_ui_with_layout(vec2(largura, 44.0), egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            rotulo(ui, p, rot);
            r = Some(entrada(ui, p, v, largura, dica));
        });
        r.expect("campo desenhado")
    }

    pub fn entrada(ui: &mut egui::Ui, p: &Palette, v: &mut String, largura: f32, dica: &str) -> egui::Response {
        ui.add(
            egui::TextEdit::singleline(v)
                .desired_width(largura - 18.0)
                .font(theme::regular(12.5))
                .margin(vec2(7.0, 5.0))
                .background_color(campo_fundo(p))
                .hint_text(RichText::new(dica).color(p.dim)),
        )
    }

    pub fn multilinha(ui: &mut egui::Ui, p: &Palette, v: &mut String, largura: f32, linhas: usize, dica: &str) -> egui::Response {
        ui.add(
            egui::TextEdit::multiline(v)
                .desired_width(largura - 18.0)
                .desired_rows(linhas)
                .font(theme::regular(12.5))
                .margin(vec2(7.0, 5.0))
                .background_color(campo_fundo(p))
                .hint_text(RichText::new(dica).color(p.dim)),
        )
    }

    /// Botão retangular de cantos curtos.
    pub fn botao(ui: &mut egui::Ui, p: &Palette, icone: Option<theme::Icon>, t: &str, primario: bool) -> egui::Response {
        botao_cor(ui, p, icone, t, if primario { Some(p.accent) } else { None }, 0.0)
    }

    pub fn botao_largo(ui: &mut egui::Ui, p: &Palette, icone: Option<theme::Icon>, t: &str, primario: bool, largura: f32) -> egui::Response {
        botao_cor(ui, p, icone, t, if primario { Some(p.accent) } else { None }, largura)
    }

    pub fn botao_cor(
        ui: &mut egui::Ui,
        p: &Palette,
        icone: Option<theme::Icon>,
        t: &str,
        fundo: Option<Color32>,
        largura: f32,
    ) -> egui::Response {
        let (fill, cor, borda) = match fundo {
            Some(f) => (f, util::sobre(f), f),
            None => (p.surface, p.text, p.outline),
        };
        let galeria = ui.painter().layout_no_wrap(t.to_string(), theme::medium(12.0), cor);
        let w = (galeria.size().x + if icone.is_some() { 22.0 } else { 0.0 } + 20.0).max(largura);
        let (rect, resp) = ui.allocate_exact_size(vec2(w, 28.0), Sense::click());
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        if ui.is_rect_visible(rect) {
            let fill = if resp.hovered() { util::misturar(fill, p.text, 0.08) } else { fill };
            ui.painter().rect(rect, CornerRadius::same(5), fill, Stroke::new(1.0, borda), egui::StrokeKind::Inside);
            let largura_conteudo = galeria.size().x + if icone.is_some() { 22.0 } else { 0.0 };
            let mut x = rect.center().x - largura_conteudo / 2.0;
            if let Some(i) = icone {
                theme::paint_icon(ui, i, Rect::from_center_size(pos2(x + 8.0, rect.center().y), Vec2::splat(16.0)), 15.0, cor);
                x += 22.0;
            }
            ui.painter().galley(pos2(x, rect.center().y - galeria.size().y / 2.0), galeria, cor);
        }
        resp
    }

    /// Botão só com ícone.
    pub fn icone(ui: &mut egui::Ui, p: &Palette, i: theme::Icon, dica: &str, cor: Option<Color32>) -> egui::Response {
        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::click());
        let resp = resp.on_hover_text(dica).on_hover_cursor(egui::CursorIcon::PointingHand);
        if resp.hovered() {
            ui.painter().rect_filled(rect, CornerRadius::same(4), p.surface_hover);
        }
        theme::paint_icon(ui, i, rect, 15.0, cor.unwrap_or(p.secondary));
        resp
    }

    /// Etiqueta com x. Devolve `true` quando o x foi clicado.
    pub fn chip(ui: &mut egui::Ui, p: &Palette, t: &str, destaque: Option<Color32>) -> bool {
        let galeria = ui.painter().layout_no_wrap(t.to_string(), theme::medium(11.5), p.text);
        let w = galeria.size().x + 30.0;
        let (rect, resp) = ui.allocate_exact_size(vec2(w, 22.0), Sense::click());
        let fill = match destaque {
            Some(c) => util::misturar(p.surface, c, 0.22),
            None => p.surface,
        };
        let borda = destaque.map_or(p.outline, |c| util::misturar(p.outline, c, 0.5));
        ui.painter().rect(rect, CornerRadius::same(4), fill, Stroke::new(1.0, borda), egui::StrokeKind::Inside);
        ui.painter().galley(pos2(rect.left() + 8.0, rect.center().y - galeria.size().y / 2.0), galeria, p.text);
        let x = Rect::from_center_size(pos2(rect.right() - 10.0, rect.center().y), Vec2::splat(12.0));
        let sobre_x = resp.hover_pos().is_some_and(|h| x.expand(3.0).contains(h));
        theme::paint_icon(ui, theme::Icon::X, x, 11.0, if sobre_x { p.danger } else { p.dim });
        resp.clicked() && sobre_x
    }

    /// Etiqueta pequena colorida (Pago, Boleto vencido...).
    pub fn tag(ui: &mut egui::Ui, p: &Palette, t: &str, cor: Option<Color32>) {
        let c = cor.unwrap_or(p.secondary);
        let galeria = ui.painter().layout_no_wrap(t.to_string(), theme::semibold(10.0), c);
        let (rect, _) = ui.allocate_exact_size(galeria.size() + vec2(10.0, 4.0), Sense::hover());
        let fill = if cor.is_some() { util::misturar(p.panel, c, 0.16) } else { p.surface };
        ui.painter().rect_filled(rect, CornerRadius::same(3), fill);
        ui.painter().galley(rect.min + vec2(5.0, 2.0), galeria, c);
    }

    /// Título de seção com linha fina até a borda e uma ação opcional.
    pub fn secao(ui: &mut egui::Ui, p: &Palette, icone: theme::Icon, t: &str, acao: Option<&str>) -> bool {
        ui.add_space(8.0);
        let mut clicou = false;
        ui.horizontal(|ui| {
            theme::icon(ui, icone, 14.0, p.secondary);
            ui.label(RichText::new(t).font(theme::semibold(11.5)).color(p.secondary));
            let resto = ui.available_rect_before_wrap();
            let acao_w = acao.map_or(0.0, |a| a.chars().count() as f32 * 6.5 + 18.0);
            let y = resto.center().y;
            ui.painter().hline(
                resto.left() + 4.0..=resto.right() - acao_w - 4.0,
                y,
                Stroke::new(1.0, linha_fina(p)),
            );
            if let Some(a) = acao {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let r = ui.add(
                        egui::Label::new(RichText::new(format!("+ {a}")).font(theme::medium(11.5)).color(p.accent))
                            .sense(Sense::click()),
                    );
                    clicou = r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked();
                });
            }
        });
        ui.add_space(3.0);
        clicou
    }

    pub fn linha_fina(p: &Palette) -> Color32 {
        util::misturar(p.outline, p.panel, 0.45)
    }

    /// Segmentos de mesma largura (Ativo | Inativo | Bloqueado).
    pub fn segmentos(ui: &mut egui::Ui, p: &Palette, opcoes: &[(&str, Option<Color32>)], sel: usize, largura: f32) -> Option<usize> {
        let n = opcoes.len().max(1) as f32;
        let (rect, _) = ui.allocate_exact_size(vec2(largura, 28.0), Sense::hover());
        ui.painter().rect(rect, CornerRadius::same(5), Color32::TRANSPARENT, Stroke::new(1.0, p.outline), egui::StrokeKind::Inside);
        let w = rect.width() / n;
        let mut clicado = None;
        for (i, (t, cor)) in opcoes.iter().enumerate() {
            let r = Rect::from_min_size(pos2(rect.left() + w * i as f32, rect.top()), vec2(w, rect.height()));
            let resp = ui.interact(r, ui.id().with(("seg", t, i)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            let ligado = i == sel;
            let fundo = if ligado { cor.unwrap_or(p.accent) } else if resp.hovered() { p.surface_hover } else { Color32::TRANSPARENT };
            let cr = CornerRadius {
                nw: if i == 0 { 5 } else { 0 },
                sw: if i == 0 { 5 } else { 0 },
                ne: if i + 1 == opcoes.len() { 5 } else { 0 },
                se: if i + 1 == opcoes.len() { 5 } else { 0 },
            };
            ui.painter().rect_filled(r.shrink(1.0), cr, fundo);
            if i > 0 {
                ui.painter().vline(r.left(), r.y_range(), Stroke::new(1.0, p.outline));
            }
            let txt = if ligado { util::sobre(fundo) } else { p.secondary };
            let mut x_texto = r.center().x;
            if let Some(c) = cor {
                let g = ui.painter().layout_no_wrap(t.to_string(), theme::semibold(12.0), txt);
                let total = g.size().x + 14.0;
                let x0 = r.center().x - total / 2.0;
                ui.painter().circle_filled(pos2(x0 + 4.0, r.center().y), 4.0, if ligado { Color32::WHITE } else { *c });
                x_texto = x0 + 14.0 + g.size().x / 2.0;
            }
            ui.painter().text(
                pos2(x_texto, r.center().y),
                egui::Align2::CENTER_CENTER,
                *t,
                if ligado { theme::semibold(12.0) } else { theme::medium(12.0) },
                txt,
            );
            if resp.clicked() {
                clicado = Some(i);
            }
        }
        clicado
    }

    /// Interruptor pequeno.
    pub fn interruptor(ui: &mut egui::Ui, p: &Palette, v: &mut bool) -> bool {
        let (rect, resp) = ui.allocate_exact_size(vec2(32.0, 18.0), Sense::click());
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        if resp.clicked() {
            *v = !*v;
        }
        ui.painter().rect_filled(rect, CornerRadius::same(9), if *v { p.accent } else { p.outline });
        let x = if *v { rect.right() - 9.0 } else { rect.left() + 9.0 };
        ui.painter().circle_filled(pos2(x, rect.center().y), 7.0, Color32::WHITE);
        resp.clicked()
    }

    /// Avatar redondo com iniciais.
    pub fn avatar(ui: &mut egui::Ui, nome: &str, d: f32, anel: Option<Color32>) {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(d), Sense::hover());
        let c = rect.center();
        if let Some(a) = anel {
            ui.painter().circle_stroke(c, d / 2.0 + 1.0, Stroke::new(2.0, a));
        }
        ui.painter().circle_filled(c, d / 2.0 - 1.0, util::cor_do_nome(nome));
        ui.painter().text(c, egui::Align2::CENTER_CENTER, util::iniciais(nome), theme::semibold(d * 0.36), Color32::WHITE);
    }

    /// Bloco com borda fina e título (para as telas cheias).
    pub fn bloco<R>(ui: &mut egui::Ui, p: &Palette, titulo: &str, dica: &str, conteudo: impl FnOnce(&mut egui::Ui) -> R) -> R {
        Frame::new()
            .fill(p.panel)
            .stroke(Stroke::new(1.0, p.outline))
            .corner_radius(CornerRadius::same(6))
            .show(ui, |ui| {
                ui.set_width(ui.available_width() - 2.0);
                Frame::new().inner_margin(Margin::symmetric(12, 8)).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        forte(ui, titulo, 12.5, p.text);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            texto(ui, dica, 11.5, p.dim);
                        });
                    });
                });
                let r = ui.max_rect();
                ui.painter().hline(r.x_range(), ui.cursor().top(), Stroke::new(1.0, linha_fina(p)));
                Frame::new().inner_margin(Margin::symmetric(12, 10)).show(ui, conteudo).inner
            })
            .inner
    }

    /// Cabeçalho das telas cheias.
    pub fn cabecalho(ui: &mut egui::Ui, p: &Palette, icone: theme::Icon, titulo: &str, resto: impl FnOnce(&mut egui::Ui)) {
        Frame::new()
            .fill(p.panel)
            .inner_margin(Margin { left: 16, right: 14, top: 10, bottom: 10 })
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    theme::icon(ui, icone, 20.0, p.accent);
                    ui.label(RichText::new(titulo).font(theme::bold(17.0)).color(p.text));
                    ui.add_space(8.0);
                    resto(ui);
                });
            });
        let r = ui.max_rect();
        ui.painter().hline(r.x_range(), ui.cursor().top(), Stroke::new(1.0, p.outline));
    }

    /// Linha de tabela com fundo alternado.
    pub fn celula(ui: &mut egui::Ui, p: &Palette, t: impl Into<String>, largura: f32, forte_: bool, cor: Option<Color32>) {
        let t = t.into();
        let f = if forte_ { theme::semibold(12.5) } else { theme::regular(12.5) };
        ui.allocate_ui_with_layout(vec2(largura, 22.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.set_width(largura);
            ui.add(egui::Label::new(RichText::new(t).font(f).color(cor.unwrap_or(p.text))).truncate());
        });
    }

    pub fn cabeca_tabela(ui: &mut egui::Ui, p: &Palette, colunas: &[(&str, f32)]) {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
        ui.painter().rect_filled(rect, 0.0, p.surface);
        let mut x = rect.left() + 8.0;
        for (t, w) in colunas {
            ui.painter().text(pos2(x, rect.center().y), egui::Align2::LEFT_CENTER, *t, theme::semibold(11.0), p.secondary);
            x += w;
        }
        ui.painter().hline(rect.x_range(), rect.bottom(), Stroke::new(1.0, p.outline));
    }
}

impl Crm {
    /// A mensagem curta do momento (canto de baixo).
    pub fn aviso_quadro(&mut self, ctx: &egui::Context, p: &Palette) {
        let Some((msg, erro, t)) = self.aviso.clone() else { return };
        let agora = ctx.input(|i| i.time);
        if agora - t > 4.5 {
            self.aviso = None;
            return;
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(300));
        egui::Area::new(egui::Id::new("cora-aviso"))
            .anchor(egui::Align2::CENTER_BOTTOM, vec2(0.0, -70.0))
            .order(egui::Order::Tooltip)
            .show(ctx, |ui| {
                Frame::new()
                    .fill(if erro { p.danger } else { p.text })
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::symmetric(14, 8))
                    .show(ui, |ui| {
                        ui.label(RichText::new(msg).font(theme::medium(12.5)).color(if erro { Color32::WHITE } else { p.panel }));
                    });
            });
    }
}

/// Chave de configuração genérica (também usada pela doação).
pub(crate) fn json_lista(v: &Value) -> Vec<Value> {
    v.as_array().cloned().unwrap_or_default()
}

#[allow(dead_code)]
fn _json(v: Value) -> Value {
    json!(v)
}
