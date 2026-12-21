//! O painel do cliente à direita da conversa: status que pinta a interface,
//! números rápidos, botões (ocorrências, anotações...), e as abas Cliente,
//! Pedido, Arquivos e Relatório.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use egui::{Color32, CornerRadius, Frame, Margin, Rect, RichText, Sense, Stroke, Vec2, pos2, vec2};
use rusqlite::Connection;

use super::db::{self, Cliente};
use super::kit;
use super::util;
use super::{Crm, Evento, Pagina};
use crate::app::App;
use crate::theme::{self, Icon, Palette};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Aba {
    #[default]
    Cliente,
    Pedido,
    Arquivos,
    Relatorio,
}

impl Aba {
    fn nome(self) -> &'static str {
        match self {
            Aba::Cliente => "Cliente",
            Aba::Pedido => "Pedido",
            Aba::Arquivos => "Arquivos",
            Aba::Relatorio => "Relatório",
        }
    }
    fn icone(self) -> Icon {
        match self {
            Aba::Cliente => Icon::User,
            Aba::Pedido => Icon::FileText,
            Aba::Arquivos => Icon::Paperclip,
            Aba::Relatorio => Icon::ListChecks,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Form {
    pub nome: String,
    pub telefone: String,
    pub email: String,
    pub empresa: String,
    pub cidade: String,
    pub uf: String,
    pub vendedor: String,
    pub extras: HashMap<String, String>,
}

#[derive(Clone, Debug, Default)]
pub struct ItemForm {
    pub codigo: String,
    pub nome: String,
    pub qtd: String,
    pub unidade: String,
    pub preco: String,
}

#[derive(Default)]
pub struct Estado {
    pub jid: Option<String>,
    pub nome_chat: String,
    pub grupo: bool,
    pub participantes: usize,
    pub cliente: Option<Cliente>,
    pub form: Form,
    pub sujo: bool,
    cnpjs: Vec<db::Cnpj>,
    codigos: Vec<(i64, String)>,
    novo_cnpj: String,
    novo_codigo: String,
    notas: Vec<db::Nota>,
    ocorrencias: Vec<db::Ocorrencia>,
    agenda: Vec<db::Agenda>,
    historico: Vec<db::Evento>,
    entradas: Vec<db::Nota>,
    kpi: [(String, String); 4],
    pub aba: Aba,
    pub gaveta: Option<String>,
    oc_motivo: String,
    oc_prio: String,
    oc_obs: String,
    nota: String,
    ag_titulo: String,
    ag_quando: String,
    // Pedido
    pub itens: Vec<ItemForm>,
    busca: String,
    desconto: String,
    frete: String,
    validade: String,
    pagamento: String,
    pedidos: Vec<db::Pedido>,
    pdf_ok: Option<String>,
    // Arquivos
    arquivos: Vec<db::Arquivo>,
    filtro: String,
    // Relatório
    periodo: i64,
    rel: Vec<db::Linha>,
    rel_dias: Vec<f64>,
    rel_vendedor: usize,
    rel_lido: f64,
    pub rect: Option<Rect>,
}

impl Estado {
    pub fn limpar_pedido(&mut self) {
        self.itens.clear();
        self.busca.clear();
        self.desconto = "0".into();
        self.frete = "0,00".into();
        self.validade = "7 dias".into();
        self.pagamento = "À vista".into();
        self.pdf_ok = None;
        if self.periodo == 0 {
            self.periodo = 30;
        }
        if self.oc_prio.is_empty() {
            self.oc_prio = "Normal".into();
        }
    }

    fn total(&self) -> (f64, f64, f64, f64) {
        let sub: f64 = self.itens.iter().map(|i| util::numero(&i.qtd) * util::numero(&i.preco)).sum();
        let desc = sub * util::numero(&self.desconto) / 100.0;
        let frete = util::numero(&self.frete);
        (sub, desc, frete, (sub - desc + frete).max(0.0))
    }
}

impl Crm {
    pub fn painel_quadro(&mut self, app: &mut App, ui: &mut egui::Ui, chat: Option<(String, String, bool, usize)>) {
        let p = app.palette;
        let ctx = ui.ctx().clone();
        let jid = chat.as_ref().map(|c| c.0.clone());
        if jid != self.painel.jid {
            self.painel.jid = jid.clone();
            if let Some((_, nome, grupo, n)) = &chat {
                self.painel.nome_chat = nome.clone();
                self.painel.grupo = *grupo;
                self.painel.participantes = *n;
            }
            self.painel.gaveta = None;
            self.painel.limpar_pedido();
            self.painel_recarregar();
        }
        if !self.painel_aberto || jid.is_none() || ui.available_width() < 640.0 {
            self.painel.rect = None;
            self.aviso_quadro(&ctx, &p);
            return;
        }
        let Some(db) = self.db.take() else {
            self.aviso_quadro(&ctx, &p);
            return;
        };
        let resposta = egui::Panel::right(egui::Id::new("cora-painel"))
            .resizable(false)
            .exact_size(392.0)
            .show_separator_line(false)
            .frame(Frame::new().fill(p.panel).inner_margin(Margin::ZERO))
            .show(ui, |ui| self.painel_conteudo(&db, app, ui));
        let r = resposta.response.rect;
        self.painel.rect = Some(r);
        ui.painter().vline(r.left(), r.y_range(), Stroke::new(1.0, p.outline));
        self.receber_arquivos_soltos(&db, &ctx);
        self.db = Some(db);
        self.aviso_quadro(&ctx, &p);
    }

    pub fn painel_recarregar(&mut self) {
        let Some(c) = &self.db else { return };
        let e = &mut self.painel;
        e.cliente = e.jid.as_deref().and_then(|j| {
            if e.grupo {
                db::cliente_por_jid(c, j)
            } else {
                db::garantir_cliente(c, j, &e.nome_chat, false, &self.prefs.vendedor)
            }
        });
        let Some(cl) = e.cliente.clone() else {
            e.cnpjs.clear();
            e.codigos.clear();
            return;
        };
        if !self.status.contains_key(&cl.jid) {
            self.status.insert(cl.jid.clone(), cl.status.clone());
        }
        e.form = Form {
            nome: cl.nome.clone(),
            telefone: cl.telefone.clone(),
            email: cl.email.clone(),
            empresa: cl.empresa.clone(),
            cidade: cl.cidade.clone(),
            uf: cl.uf.clone(),
            vendedor: cl.vendedor.clone(),
            extras: cl
                .extras
                .iter()
                .map(|(k, v)| (k.clone(), v.as_str().map(String::from).unwrap_or_else(|| v.to_string())))
                .collect(),
        };
        e.sujo = false;
        e.cnpjs = db::cnpjs(c, cl.id);
        e.codigos = db::codigos(c, cl.id);
        e.notas = db::notas(c, cl.id);
        e.ocorrencias = db::ocorrencias(c, cl.id);
        e.agenda = db::agenda(c, cl.id);
        e.historico = db::historico(c, cl.id, 60);
        e.pedidos = db::pedidos(c, cl.id);
        e.arquivos = db::arquivos(c, cl.id);
        let cartao = db::cartao_do_cliente(c, cl.id);
        let aberto: f64 = cartao.as_ref().map_or(0.0, |k| k.2);
        e.kpi = [
            ("Etapa".into(), cartao.as_ref().map_or("Fora do funil".into(), |k| k.1.clone())),
            ("Em aberto".into(), if aberto > 0.0 { util::brl(aberto) } else { "—".into() }),
            ("Último pedido".into(), e.pedidos.first().map_or("—".into(), |p| util::dia_mes(p.criado))),
            ("Cliente desde".into(), util::mes_ano(cl.criado)),
        ];
    }

    fn painel_conteudo(&mut self, c: &Connection, app: &mut App, ui: &mut egui::Ui) {
        let p = app.palette;
        let Some(cl) = self.painel.cliente.clone() else {
            if self.painel.grupo {
                self.grupo_desligado(c, app, ui, &p);
            }
            return;
        };
        let cor = self.prefs.cor_status(&cl.status);
        let topo = ui.max_rect();
        ui.painter().rect_filled(Rect::from_min_size(topo.min, vec2(topo.width(), 4.0)), 0.0, cor);
        ui.add_space(4.0);
        // Cabeçalho
        Frame::new().inner_margin(Margin { left: 12, right: 8, top: 8, bottom: 8 }).show(ui, |ui| {
            ui.horizontal(|ui| {
                kit::avatar(ui, &cl.nome, 38.0, None);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    ui.add(egui::Label::new(RichText::new(&cl.nome).font(theme::semibold(14.0)).color(p.text)).truncate());
                    let sub = if cl.status == "b" && cl.status_desde > 0 {
                        format!("{}, bloqueado desde {}", cl.codigo, util::dia_mes(cl.status_desde))
                    } else if cl.empresa.is_empty() {
                        cl.codigo.clone()
                    } else {
                        format!("{}, {}", cl.codigo, cl.empresa)
                    };
                    ui.add(egui::Label::new(RichText::new(sub).font(theme::regular(11.0)).color(p.secondary)).truncate());
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if kit::icone(ui, &p, Icon::X, "Fechar o CRM (Ctrl+Shift+K)", None).clicked() {
                        self.painel_aberto = false;
                    }
                    if kit::icone(ui, &p, Icon::ExternalLink, "Ver no funil", None).clicked() {
                        self.pagina = Pagina::Funil;
                        self.funil.recarregar = true;
                    }
                });
            });
        });
        let w = ui.available_width() - 24.0;
        // Status
        ui.horizontal(|ui| {
            ui.add_space(12.0);
            let sel = match cl.status.as_str() {
                "i" => 1,
                "b" => 2,
                _ => 0,
            };
            let ops = [
                ("Ativo", Some(self.prefs.cor_a)),
                ("Inativo", Some(self.prefs.cor_i)),
                ("Bloqueado", Some(self.prefs.cor_b)),
            ];
            if let Some(i) = kit::segmentos(ui, &p, &ops, sel, w)
                && i != sel
            {
                let novo = ["a", "i", "b"][i];
                if let Some(cl) = self.painel.cliente.as_mut() {
                    cl.status = novo.into();
                    cl.status_desde = util::agora();
                    let _ = db::salvar_cliente(c, cl);
                    db::registrar(c, cl.id, &format!("Status alterado para {}", super::nome_status(novo)));
                    self.status.insert(cl.jid.clone(), novo.into());
                }
                self.painel_recarregar_com(c);
            }
        });
        // Números rápidos
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.add_space(12.0);
            let (rect, _) = ui.allocate_exact_size(vec2(w, 38.0), Sense::hover());
            let linha = kit::linha_fina(&p);
            ui.painter().hline(rect.x_range(), rect.top(), Stroke::new(1.0, linha));
            ui.painter().hline(rect.x_range(), rect.bottom(), Stroke::new(1.0, linha));
            let col = rect.width() / 4.0;
            for (i, (rot, val)) in self.painel.kpi.iter().enumerate() {
                let x = rect.left() + col * i as f32 + if i == 0 { 0.0 } else { 8.0 };
                if i > 0 {
                    ui.painter().vline(rect.left() + col * i as f32, rect.y_range().shrink(0.0), Stroke::new(1.0, linha));
                }
                ui.painter().text(pos2(x, rect.top() + 11.0), egui::Align2::LEFT_CENTER, rot, theme::regular(10.5), p.dim);
                let cor_v = if i == 1 && val != "—" { if cl.status == "b" { self.prefs.cor_b } else { p.accent } } else { p.text };
                let galeria = ui.painter().layout(val.clone(), theme::semibold(12.5), cor_v, col - 10.0);
                ui.painter().galley(pos2(x, rect.top() + 18.0), galeria, cor_v);
            }
        });
        // Botões personalizáveis
        ui.add_space(8.0);
        let botoes: Vec<super::Botao> = self.prefs.botoes.iter().filter(|b| b.painel).cloned().collect();
        if !botoes.is_empty() {
            ui.horizontal(|ui| {
                ui.add_space(12.0);
                let n = botoes.len().min(5);
                let bw = (w - 5.0 * (n as f32 - 1.0)) / n as f32;
                ui.spacing_mut().item_spacing.x = 5.0;
                for b in botoes.iter().take(5) {
                    let (contagem, alerta) = match b.id.as_str() {
                        "ocorrencias" => {
                            let n = self.painel.ocorrencias.iter().filter(|o| o.aberta).count();
                            (Some(n), n > 0)
                        }
                        "anotacoes" => (Some(self.painel.notas.len()), false),
                        "agenda" => (Some(self.painel.agenda.iter().filter(|a| !a.feito).count()), false),
                        "historico" => (None, false),
                        _ => (Some(db::contar(c, "entradas", cl.id, &format!("AND botao='{}'", b.id.replace('\'', "")))as usize), false),
                    };
                    let ligado = self.painel.gaveta.as_deref() == Some(b.id.as_str());
                    if botao_acao(ui, &p, b, contagem, alerta, ligado, bw, self.prefs.cor_b).clicked() {
                        self.painel.gaveta = if ligado { None } else { Some(b.id.clone()) };
                        if !ligado && b.id != "ocorrencias" && b.id != "anotacoes" && b.id != "agenda" && b.id != "historico" {
                            self.painel.entradas = db::entradas(c, cl.id, &b.id);
                        }
                    }
                }
            });
        }
        // Abas
        ui.add_space(6.0);
        let abas: Vec<Aba> = [Aba::Cliente, Aba::Pedido, Aba::Arquivos, Aba::Relatorio]
            .into_iter()
            .filter(|a| self.prefs.mostra(&self.prefs.abas, a.nome()))
            .collect();
        if !abas.contains(&self.painel.aba) {
            self.painel.aba = abas.first().copied().unwrap_or(Aba::Cliente);
        }
        ui.horizontal(|ui| {
            ui.add_space(6.0);
            ui.spacing_mut().item_spacing.x = 0.0;
            for a in &abas {
                let ligado = self.painel.aba == *a && self.painel.gaveta.is_none();
                if aba_botao(ui, &p, a.icone(), a.nome(), ligado).clicked() {
                    self.painel.aba = *a;
                    self.painel.gaveta = None;
                    if *a == Aba::Relatorio {
                        self.painel.rel_lido = -100.0;
                    }
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(8.0);
                if kit::icone(ui, &p, Icon::Settings, "Personalizar abas, botões e campos", None).clicked() {
                    self.pagina = Pagina::Personalizar;
                    self.personalizar.aba = 1;
                    self.personalizar.recarregar = true;
                }
            });
        });
        let r = ui.cursor();
        ui.painter().hline(ui.max_rect().x_range(), r.top(), Stroke::new(1.0, p.outline));
        ui.add_space(2.0);
        // Corpo
        Frame::new().inner_margin(Margin { left: 12, right: 12, top: 6, bottom: 10 }).show(ui, |ui| {
            let w = ui.available_width();
            if let Some(g) = self.painel.gaveta.clone() {
                self.gaveta(c, app, ui, &p, &g, w);
                return;
            }
            match self.painel.aba {
                Aba::Cliente => self.aba_cliente(c, ui, &p, w),
                Aba::Pedido => self.aba_pedido(c, app, ui, &p, w),
                Aba::Arquivos => self.aba_arquivos(c, app, ui, &p, w),
                Aba::Relatorio => self.aba_relatorio(c, ui, &p, w),
            }
        });
    }

    fn painel_recarregar_com(&mut self, c: &Connection) {
        // A recarga lê de self.db, que está emprestado: põe de volta por um instante.
        let tmp = Connection::open_in_memory().ok();
        let _ = tmp;
        let jid = self.painel.jid.clone();
        if let Some(j) = jid
            && let Some(cl) = db::cliente_por_jid(c, &j)
        {
            self.painel.cliente = Some(cl.clone());
            self.painel.cnpjs = db::cnpjs(c, cl.id);
            self.painel.codigos = db::codigos(c, cl.id);
            self.painel.notas = db::notas(c, cl.id);
            self.painel.ocorrencias = db::ocorrencias(c, cl.id);
            self.painel.agenda = db::agenda(c, cl.id);
            self.painel.historico = db::historico(c, cl.id, 60);
            self.painel.pedidos = db::pedidos(c, cl.id);
            self.painel.arquivos = db::arquivos(c, cl.id);
            let cartao = db::cartao_do_cliente(c, cl.id);
            let aberto: f64 = cartao.as_ref().map_or(0.0, |k| k.2);
            self.painel.kpi = [
                ("Etapa".into(), cartao.as_ref().map_or("Fora do funil".into(), |k| k.1.clone())),
                ("Em aberto".into(), if aberto > 0.0 { util::brl(aberto) } else { "—".into() }),
                ("Último pedido".into(), self.painel.pedidos.first().map_or("—".into(), |p| util::dia_mes(p.criado))),
                ("Cliente desde".into(), util::mes_ano(cl.criado)),
            ];
        }
    }

    // ------------------------------------------------------------------
    // Grupo
    // ------------------------------------------------------------------

    fn grupo_desligado(&mut self, c: &Connection, _app: &mut App, ui: &mut egui::Ui, p: &Palette) {
        let topo = ui.max_rect();
        ui.painter().rect_filled(Rect::from_min_size(topo.min, vec2(topo.width(), 4.0)), 0.0, self.prefs.cor_g);
        Frame::new().inner_margin(Margin::same(14)).show(ui, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                kit::avatar(ui, &self.painel.nome_chat, 38.0, None);
                ui.vertical(|ui| {
                    ui.add(egui::Label::new(RichText::new(&self.painel.nome_chat).font(theme::semibold(14.0)).color(p.text)).truncate());
                    kit::texto(ui, format!("Grupo com {} participantes", self.painel.participantes), 11.0, p.secondary);
                });
            });
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                theme::icon(ui, Icon::Users, 24.0, p.secondary);
                ui.vertical(|ui| {
                    kit::forte(ui, "O CRM está desligado neste grupo", 13.5, p.text);
                    ui.add(
                        egui::Label::new(
                            RichText::new("Grupos não viram clientes sozinhos. Se este grupo for uma empresa que compra de você, ative e ele passa a ter códigos, CNPJs, funil, pedidos e arquivos como um cliente.")
                                .font(theme::regular(12.5))
                                .color(p.secondary),
                        )
                        .wrap(),
                    );
                });
            });
            ui.add_space(12.0);
            if kit::botao(ui, p, Some(Icon::UserPlus), "Ativar como cliente", true).clicked()
                && let Some(j) = self.painel.jid.clone()
            {
                if let Some(cl) = db::ativar_grupo(c, &j, &self.painel.nome_chat, &self.prefs.vendedor) {
                    self.status.insert(cl.jid.clone(), cl.status.clone());
                }
                self.painel_recarregar_com(c);
            }
            kit::secao(ui, p, Icon::Info, "Depois de ativar", None);
            for (k, v) in [
                ("Códigos", "vários, um por loja ou comprador"),
                ("CNPJs", "vários, com matriz e filiais"),
                ("Relatório", "as mensagens do grupo contam para o vendedor"),
            ] {
                linha_info(ui, p, k, v, None);
            }
        });
    }

    // ------------------------------------------------------------------
    // Aba Cliente
    // ------------------------------------------------------------------

    fn aba_cliente(&mut self, c: &Connection, ui: &mut egui::Ui, p: &Palette, w: f32) {
        let meia = (w - 8.0) / 2.0;
        egui::ScrollArea::vertical().id_salt("cora-cliente").auto_shrink([false, false]).max_height(ui.available_height() - 40.0).show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
            let f = &mut self.painel.form;
            let mut mudou = false;
            mudou |= kit::campo(ui, p, "Nome", &mut f.nome, w, "Nome do cliente").changed();
            ui.horizontal(|ui| {
                mudou |= kit::campo(ui, p, "Telefone", &mut f.telefone, meia, "").changed();
                mudou |= kit::campo(ui, p, "E-mail", &mut f.email, meia, "nome@empresa.com").changed();
            });
            ui.horizontal(|ui| {
                mudou |= kit::campo(ui, p, "Empresa", &mut f.empresa, meia, "Razão social ou fantasia").changed();
                mudou |= kit::campo(ui, p, "Vendedor", &mut f.vendedor, meia, "").changed();
            });
            ui.horizontal(|ui| {
                mudou |= kit::campo(ui, p, "Cidade", &mut f.cidade, w - 70.0, "").changed();
                mudou |= kit::campo(ui, p, "UF", &mut f.uf, 62.0, "").changed();
            });
            // Campos personalizados, dois por linha.
            let campos = self.prefs.campos.clone();
            for par in campos.chunks(2) {
                ui.horizontal(|ui| {
                    for campo in par {
                        let largura = if par.len() == 1 { w } else { meia };
                        mudou |= campo_extra(ui, p, campo, f.extras.entry(campo.nome.clone()).or_default(), largura);
                    }
                });
            }
            if mudou {
                self.painel.sujo = true;
            }
            // CNPJs
            let cl_id = self.painel.cliente.as_ref().map_or(0, |c| c.id);
            kit::secao(ui, p, Icon::FileText, "CNPJs", None);
            ui.horizontal(|ui| {
                let r = kit::entrada(ui, p, &mut self.painel.novo_cnpj, w - 72.0, "00.000.000/0000-00");
                let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                let buscar = kit::icone(ui, p, Icon::Search, "Adicionar e buscar na Receita (BrasilAPI)", None).clicked();
                let mais = kit::botao_cor(ui, p, Some(Icon::Plus), "", Some(p.accent), 28.0).on_hover_text("Adicionar CNPJ").clicked();
                if (enter || buscar || mais) && !self.painel.novo_cnpj.trim().is_empty() {
                    let doc = util::formatar_cnpj(&self.painel.novo_cnpj);
                    db::adicionar_cnpj(c, cl_id, &doc, "", "");
                    let id = c.last_insert_rowid();
                    if util::so_digitos(&doc).len() == 14 {
                        buscar_cnpj(self.caixa.clone(), id, util::so_digitos(&doc), ui.ctx().clone());
                    }
                    self.painel.novo_cnpj.clear();
                    self.painel.cnpjs = db::cnpjs(c, cl_id);
                }
            });
            let mut remover = None;
            for k in &self.painel.cnpjs {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&k.cnpj).font(theme::semibold(12.0)).color(p.text));
                    let resto = (ui.available_width() - 90.0).max(40.0);
                    ui.add_sized(
                        vec2(resto, 18.0),
                        egui::Label::new(RichText::new(if k.razao.is_empty() { "buscando na Receita…" } else { &k.razao }).font(theme::regular(11.5)).color(p.secondary)).truncate(),
                    );
                    if !k.situacao.is_empty() {
                        let ok = k.situacao.to_lowercase().contains("ativa");
                        kit::tag(ui, p, &k.situacao, Some(if ok { self.prefs.cor_a } else { self.prefs.cor_b }));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if kit::icone(ui, p, Icon::Trash, "Remover CNPJ", None).clicked() {
                            remover = Some(k.id);
                        }
                    });
                });
            }
            if let Some(id) = remover {
                db::remover_cnpj(c, id);
                self.painel.cnpjs = db::cnpjs(c, cl_id);
            }
            // Códigos
            kit::secao(ui, p, Icon::Tag, "Códigos do cliente", None);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                let mut tirar = None;
                for (id, cod) in &self.painel.codigos {
                    if kit::chip(ui, p, cod, None) {
                        tirar = Some(*id);
                    }
                }
                if let Some(id) = tirar {
                    db::remover_codigo(c, id);
                    self.painel.codigos = db::codigos(c, cl_id);
                }
            });
            ui.horizontal(|ui| {
                let r = kit::entrada(ui, p, &mut self.painel.novo_codigo, w - 36.0, "Digite o código e aperte + ou Enter");
                let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                let mais = kit::botao_cor(ui, p, Some(Icon::Plus), "", Some(p.accent), 28.0).on_hover_text("Adicionar código").clicked();
                if (enter || mais) && !self.painel.novo_codigo.trim().is_empty() {
                    for cod in self.painel.novo_codigo.split([';', ',']).map(str::trim).filter(|s| !s.is_empty()) {
                        db::adicionar_codigo(c, cl_id, cod);
                    }
                    self.painel.novo_codigo.clear();
                    self.painel.codigos = db::codigos(c, cl_id);
                    if enter {
                        r.request_focus();
                    }
                }
            });
            // Última anotação
            if let Some(n) = self.painel.notas.first() {
                kit::secao(ui, p, Icon::SquarePen, "Última anotação", None);
                nota(ui, p, n);
            }
        });
        // Rodapé
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let bw = (w - 6.0) / 2.0;
            let rotulo = if self.painel.sujo { "Salvar cliente •" } else { "Salvar cliente" };
            if kit::botao_largo(ui, p, Some(Icon::Check), rotulo, true, bw).clicked() {
                self.salvar_form(c, ui.ctx());
            }
            if kit::botao_largo(ui, p, Some(Icon::CircleAlert), "Registrar ocorrência", false, bw).clicked() {
                self.painel.gaveta = Some("ocorrencias".into());
            }
        });
    }

    fn salvar_form(&mut self, c: &Connection, ctx: &egui::Context) {
        let faltando: Vec<String> = self
            .prefs
            .campos
            .iter()
            .filter(|f| f.obrig && self.painel.form.extras.get(&f.nome).is_none_or(|v| v.trim().is_empty()))
            .map(|f| f.nome.clone())
            .collect();
        if !faltando.is_empty() {
            self.dizer(format!("Preencha: {}", faltando.join(", ")), true, ctx);
            return;
        }
        if let Some(cl) = self.painel.cliente.as_mut() {
            let f = &self.painel.form;
            cl.nome = f.nome.trim().to_string();
            cl.telefone = f.telefone.trim().to_string();
            cl.email = f.email.trim().to_string();
            cl.empresa = f.empresa.trim().to_string();
            cl.cidade = f.cidade.trim().to_string();
            cl.uf = f.uf.trim().to_uppercase();
            cl.vendedor = f.vendedor.trim().to_string();
            cl.extras = f
                .extras
                .iter()
                .filter(|(_, v)| !v.trim().is_empty())
                .map(|(k, v)| (k.clone(), serde_json::Value::from(v.trim())))
                .collect();
            match db::salvar_cliente(c, cl) {
                Ok(()) => {
                    self.painel.sujo = false;
                    self.dizer("Cliente salvo.", false, ctx);
                }
                Err(e) => self.dizer(format!("Não consegui salvar: {e}"), true, ctx),
            }
        }
    }

    // ------------------------------------------------------------------
    // Gaveta: ocorrências, anotações, histórico, agenda e botões novos
    // ------------------------------------------------------------------

    fn gaveta(&mut self, c: &Connection, _app: &mut App, ui: &mut egui::Ui, p: &Palette, id: &str, w: f32) {
        let Some(cl) = self.painel.cliente.clone() else { return };
        let nome = self.prefs.botoes.iter().find(|b| b.id == id).map_or(id.to_string(), |b| b.nome.clone());
        ui.horizontal(|ui| {
            kit::forte(ui, &nome, 13.5, p.text);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if kit::icone(ui, p, Icon::X, "Fechar", None).clicked() {
                    self.painel.gaveta = None;
                }
            });
        });
        ui.add_space(4.0);
        let autor = self.prefs.vendedor.clone();
        match id {
            "ocorrencias" => {
                let meia = (w - 8.0) / 2.0;
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        kit::rotulo(ui, p, "Motivo");
                        if self.painel.oc_motivo.is_empty() {
                            self.painel.oc_motivo = self.prefs.motivos.first().cloned().unwrap_or_else(|| "Outro".into());
                        }
                        egui::ComboBox::from_id_salt("cora-oc-motivo")
                            .selected_text(&self.painel.oc_motivo)
                            .width(meia - 22.0)
                            .show_ui(ui, |ui| {
                                for m in &self.prefs.motivos {
                                    ui.selectable_value(&mut self.painel.oc_motivo, m.clone(), m);
                                }
                            });
                    });
                    ui.vertical(|ui| {
                        kit::rotulo(ui, p, "Prioridade");
                        egui::ComboBox::from_id_salt("cora-oc-prio")
                            .selected_text(&self.painel.oc_prio)
                            .width(meia - 22.0)
                            .show_ui(ui, |ui| {
                                for m in ["Baixa", "Normal", "Alta"] {
                                    ui.selectable_value(&mut self.painel.oc_prio, m.to_string(), m);
                                }
                            });
                    });
                });
                kit::rotulo(ui, p, "Observação");
                kit::multilinha(ui, p, &mut self.painel.oc_obs, w, 2, "O que aconteceu?");
                ui.add_space(4.0);
                if kit::botao_largo(ui, p, Some(Icon::Plus), "Registrar ocorrência", true, w).clicked() {
                    db::nova_ocorrencia(c, cl.id, &self.painel.oc_motivo, &self.painel.oc_prio, self.painel.oc_obs.trim(), &autor);
                    self.painel.oc_obs.clear();
                    self.painel.ocorrencias = db::ocorrencias(c, cl.id);
                    self.dizer("Ocorrência registrada.", false, ui.ctx());
                }
                ui.add_space(6.0);
                kit::cabeca_tabela(ui, p, &[("Data", 54.0), ("Motivo", w - 140.0), ("Situação", 80.0)]);
                let mut alternar = None;
                egui::ScrollArea::vertical().id_salt("cora-ocs").auto_shrink([false, false]).show(ui, |ui| {
                    for o in &self.painel.ocorrencias {
                        ui.horizontal(|ui| {
                            kit::celula(ui, p, util::dia_mes(o.criado), 46.0, false, Some(p.secondary));
                            let texto = if o.obs.is_empty() { o.motivo.clone() } else { format!("{}: {}", o.motivo, o.obs) };
                            ui.allocate_ui_with_layout(vec2(w - 140.0, 22.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                ui.add(egui::Label::new(RichText::new(texto).font(theme::regular(12.0)).color(p.text)).truncate())
                                    .on_hover_text(format!("{} · {} · {}", o.prioridade, o.autor, util::data_hora(o.criado)));
                            });
                            let (t, cor) = if o.aberta { ("Aberta", self.prefs.cor_b) } else { ("Resolvida", self.prefs.cor_a) };
                            let r = ui.add(egui::Button::new(RichText::new(t).font(theme::semibold(10.5)).color(cor)).fill(util::misturar(p.panel, cor, 0.15)).small());
                            if r.on_hover_text("Clique para mudar").clicked() {
                                alternar = Some(o.id);
                            }
                        });
                    }
                    if self.painel.ocorrencias.is_empty() {
                        kit::texto(ui, "Nenhuma ocorrência. Bom sinal.", 12.0, p.dim);
                    }
                });
                if let Some(id) = alternar {
                    db::alternar_ocorrencia(c, id);
                    self.painel.ocorrencias = db::ocorrencias(c, cl.id);
                }
            }
            "anotacoes" => {
                kit::multilinha(ui, p, &mut self.painel.nota, w, 3, "Escreva uma anotação sobre este cliente");
                ui.add_space(4.0);
                if kit::botao_largo(ui, p, Some(Icon::Plus), "Adicionar anotação", true, w).clicked() && !self.painel.nota.trim().is_empty() {
                    db::nova_nota(c, cl.id, self.painel.nota.trim(), &autor);
                    self.painel.nota.clear();
                    self.painel.notas = db::notas(c, cl.id);
                }
                ui.add_space(6.0);
                let mut apagar = None;
                egui::ScrollArea::vertical().id_salt("cora-notas").auto_shrink([false, false]).show(ui, |ui| {
                    for n in &self.painel.notas {
                        ui.horizontal(|ui| {
                            ui.allocate_ui(vec2(w - 30.0, 0.0), |ui| nota(ui, p, n));
                            if kit::icone(ui, p, Icon::Trash, "Apagar anotação", None).clicked() {
                                apagar = Some(n.id);
                            }
                        });
                        ui.add_space(4.0);
                    }
                });
                if let Some(id) = apagar {
                    db::remover_nota(c, id);
                    self.painel.notas = db::notas(c, cl.id);
                }
            }
            "agenda" => {
                ui.horizontal(|ui| {
                    kit::campo(ui, p, "Retorno ou visita", &mut self.painel.ag_titulo, w - 120.0, "Ligar para confirmar entrega");
                    if self.painel.ag_quando.is_empty() {
                        self.painel.ag_quando = util::hoje_iso();
                    }
                    kit::campo(ui, p, "Quando (AAAA-MM-DD)", &mut self.painel.ag_quando, 112.0, "");
                });
                if kit::botao_largo(ui, p, Some(Icon::Calendar), "Agendar", true, w).clicked() && !self.painel.ag_titulo.trim().is_empty() {
                    db::novo_compromisso(c, cl.id, self.painel.ag_titulo.trim(), self.painel.ag_quando.trim());
                    self.painel.ag_titulo.clear();
                    self.painel.agenda = db::agenda(c, cl.id);
                }
                ui.add_space(6.0);
                let mut alternar = None;
                for a in &self.painel.agenda {
                    ui.horizontal(|ui| {
                        let mut feito = a.feito;
                        if ui.checkbox(&mut feito, "").changed() {
                            alternar = Some(a.id);
                        }
                        let cor = if a.feito { p.dim } else { p.text };
                        kit::texto(ui, &a.quando, 12.0, p.secondary);
                        ui.add(egui::Label::new(RichText::new(&a.titulo).font(theme::regular(12.5)).color(cor)).truncate());
                    });
                }
                if let Some(id) = alternar {
                    db::alternar_compromisso(c, id);
                    self.painel.agenda = db::agenda(c, cl.id);
                }
            }
            "historico" => {
                egui::ScrollArea::vertical().id_salt("cora-hist").auto_shrink([false, false]).show(ui, |ui| {
                    for h in &self.painel.historico {
                        ui.horizontal(|ui| {
                            kit::texto(ui, util::data_hora(h.criado), 11.0, p.dim);
                            ui.add(egui::Label::new(RichText::new(&h.texto).font(theme::regular(12.0)).color(p.text)).wrap());
                        });
                    }
                    if self.painel.historico.is_empty() {
                        kit::texto(ui, "O histórico aparece aqui: status, funil, pedidos e ocorrências.", 12.0, p.dim);
                    }
                });
            }
            outro => {
                kit::multilinha(ui, p, &mut self.painel.nota, w, 3, &format!("Novo registro em {nome}"));
                ui.add_space(4.0);
                if kit::botao_largo(ui, p, Some(Icon::Plus), "Registrar", true, w).clicked() && !self.painel.nota.trim().is_empty() {
                    db::nova_entrada(c, cl.id, outro, self.painel.nota.trim(), &autor);
                    db::registrar(c, cl.id, &format!("{nome}: registro novo"));
                    self.painel.nota.clear();
                    self.painel.entradas = db::entradas(c, cl.id, outro);
                }
                ui.add_space(6.0);
                for n in &self.painel.entradas {
                    nota(ui, p, n);
                    ui.add_space(4.0);
                }
            }
        }
    }

    // ------------------------------------------------------------------
    // Aba Pedido
    // ------------------------------------------------------------------

    fn aba_pedido(&mut self, c: &Connection, app: &mut App, ui: &mut egui::Ui, p: &Palette, w: f32) {
        let Some(cl) = self.painel.cliente.clone() else { return };
        egui::ScrollArea::vertical().id_salt("cora-pedido").auto_shrink([false, false]).max_height(ui.available_height() - 64.0).show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 5.0);
            let r = kit::entrada(ui, p, &mut self.painel.busca, w, "Buscar produto por código ou nome");
            if !self.painel.busca.trim().is_empty() {
                let achados = db::produtos(c, &self.painel.busca, "", true);
                Frame::new().fill(p.panel).stroke(Stroke::new(1.0, p.outline)).corner_radius(CornerRadius::same(5)).show(ui, |ui| {
                    ui.set_width(w - 2.0);
                    for prod in achados.iter().take(6) {
                        let resp = ui
                            .horizontal(|ui| {
                                ui.add_space(6.0);
                                kit::celula(ui, p, &prod.codigo, 56.0, true, None);
                                ui.add_sized(vec2(w - 190.0, 22.0), egui::Label::new(RichText::new(&prod.nome).font(theme::regular(12.0)).color(p.text)).truncate());
                                kit::tag(ui, p, &prod.unidade, None);
                                kit::forte(ui, util::brl(prod.preco), 12.0, p.text);
                            })
                            .response
                            .interact(Sense::click())
                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                        if resp.clicked() {
                            self.painel.itens.push(ItemForm {
                                codigo: prod.codigo.clone(),
                                nome: prod.nome.clone(),
                                qtd: "1".into(),
                                unidade: prod.unidade.clone(),
                                preco: util::decimal(prod.preco),
                            });
                            self.painel.busca.clear();
                        }
                    }
                    if achados.is_empty() {
                        ui.horizontal(|ui| {
                            ui.add_space(6.0);
                            kit::texto(ui, "Nada no cadastro com esse nome.", 12.0, p.dim);
                        });
                    }
                    ui.horizontal(|ui| {
                        ui.add_space(6.0);
                        if ui.link(RichText::new("+ Usar como item livre").font(theme::medium(11.5)).color(p.accent)).clicked() {
                            self.painel.itens.push(ItemForm {
                                nome: self.painel.busca.trim().to_string(),
                                qtd: "1".into(),
                                unidade: "un".into(),
                                preco: "0,00".into(),
                                ..Default::default()
                            });
                            self.painel.busca.clear();
                        }
                        if ui.link(RichText::new("Abrir cadastro de produtos").font(theme::medium(11.5)).color(p.secondary)).clicked() {
                            self.pagina = Pagina::Produtos;
                            self.produtos.recarregar = true;
                        }
                    });
                });
            }
            let _ = r;
            ui.add_space(4.0);
            let col = [44.0, w - 44.0 - 46.0 - 36.0 - 70.0 - 24.0 - 16.0, 46.0, 36.0, 70.0];
            kit::cabeca_tabela(ui, p, &[("Cód.", col[0]), ("Produto", col[1]), ("Qtd", col[2]), ("Un", col[3]), ("Valor un.", col[4])]);
            let mut tirar = None;
            for (i, it) in self.painel.itens.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    kit::celula(ui, p, &it.codigo, col[0], false, Some(p.secondary));
                    ui.add(egui::TextEdit::singleline(&mut it.nome).desired_width(col[1] - 14.0).font(theme::regular(12.0)).margin(vec2(4.0, 3.0)).background_color(kit::campo_fundo(p)));
                    ui.add(egui::TextEdit::singleline(&mut it.qtd).desired_width(col[2] - 14.0).font(theme::regular(12.0)).margin(vec2(4.0, 3.0)).background_color(kit::campo_fundo(p)));
                    kit::celula(ui, p, &it.unidade, col[3], false, Some(p.secondary));
                    ui.add(egui::TextEdit::singleline(&mut it.preco).desired_width(col[4] - 14.0).font(theme::regular(12.0)).margin(vec2(4.0, 3.0)).background_color(kit::campo_fundo(p)));
                    if kit::icone(ui, p, Icon::X, "Tirar item", None).clicked() {
                        tirar = Some(i);
                    }
                });
            }
            if let Some(i) = tirar {
                self.painel.itens.remove(i);
            }
            if self.painel.itens.is_empty() {
                kit::texto(ui, "Busque um produto acima para começar o pedido.", 12.0, p.dim);
            }
            let terco = (w - 12.0) / 3.0;
            ui.horizontal(|ui| {
                kit::campo(ui, p, "Desconto %", &mut self.painel.desconto, terco, "0");
                kit::campo(ui, p, "Frete R$", &mut self.painel.frete, terco, "0,00");
                kit::campo(ui, p, "Validade", &mut self.painel.validade, terco, "7 dias");
            });
            kit::campo(ui, p, "Pagamento", &mut self.painel.pagamento, w, "Boleto 2x, Pix, cartão...");
            let (sub, desc, frete, total) = self.painel.total();
            ui.add_space(4.0);
            ui.painter().hline(ui.max_rect().x_range(), ui.cursor().top(), Stroke::new(1.0, p.outline));
            ui.add_space(4.0);
            for (k, v) in [("Subtotal", util::brl(sub)), ("Desconto", format!("− {}", util::brl(desc))), ("Frete", util::brl(frete))] {
                ui.horizontal(|ui| {
                    kit::texto(ui, k, 12.0, p.secondary);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| kit::texto(ui, v, 12.0, p.secondary));
                });
            }
            ui.horizontal(|ui| {
                kit::forte(ui, "Total", 15.0, p.text);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| kit::forte(ui, util::brl(total), 15.0, self.prefs.cor_status(&cl.status)));
            });
            if !self.painel.pedidos.is_empty() {
                kit::secao(ui, p, Icon::FileText, "Pedidos anteriores", None);
                for pd in self.painel.pedidos.iter().take(8) {
                    ui.horizontal(|ui| {
                        kit::celula(ui, p, format!("{:04}", pd.numero), 44.0, true, None);
                        kit::celula(ui, p, util::data(pd.criado), 84.0, false, Some(p.secondary));
                        kit::celula(ui, p, util::brl(pd.total), 100.0, false, None);
                        if !pd.arquivo.is_empty() && kit::icone(ui, p, Icon::Eye, "Abrir o PDF", None).clicked() {
                            let _ = open::that(&pd.arquivo);
                        }
                    });
                }
            }
        });
        ui.add_space(6.0);
        if let Some(ok) = &self.painel.pdf_ok {
            ui.horizontal(|ui| {
                theme::icon(ui, Icon::CircleCheck, 13.0, self.prefs.cor_a);
                kit::texto(ui, ok, 11.5, self.prefs.cor_a);
            });
        }
        ui.horizontal(|ui| {
            let pronto = !self.painel.itens.is_empty();
            ui.add_enabled_ui(pronto, |ui| {
                if kit::botao_largo(ui, p, Some(Icon::Send), "Gerar PDF e enviar na conversa", true, w - 104.0).clicked() {
                    self.gerar_pedido(c, app, ui.ctx(), true);
                }
                if kit::botao_largo(ui, p, Some(Icon::FileText), "Só gerar", false, 98.0).clicked() {
                    self.gerar_pedido(c, app, ui.ctx(), false);
                }
            });
        });
    }

    fn gerar_pedido(&mut self, c: &Connection, app: &mut App, ctx: &egui::Context, enviar: bool) {
        let Some(cl) = self.painel.cliente.clone() else { return };
        if super::envio_bloqueado(&cl.jid) && enviar {
            self.dizer("Cliente bloqueado: o envio está travado.", true, ctx);
            return;
        }
        let itens: Vec<db::Item> = self
            .painel
            .itens
            .iter()
            .map(|i| db::Item {
                codigo: i.codigo.trim().to_string(),
                nome: i.nome.trim().to_string(),
                qtd: util::numero(&i.qtd),
                unidade: i.unidade.clone(),
                preco: util::numero(&i.preco),
            })
            .filter(|i| !i.nome.is_empty())
            .collect();
        let (_, _, _, total) = self.painel.total();
        let mut pedido = db::Pedido {
            numero: db::proximo_pedido(c),
            cliente: cl.id,
            desconto: util::numero(&self.painel.desconto),
            frete: util::numero(&self.painel.frete),
            validade: self.painel.validade.trim().to_string(),
            pagamento: self.painel.pagamento.trim().to_string(),
            total,
            ..Default::default()
        };
        let pasta = self.pasta.join(format!("cliente-{}", cl.id));
        let _ = std::fs::create_dir_all(&pasta);
        let nome = util::nome_seguro(&format!("Pedido-{:04} {}.pdf", pedido.numero, if cl.empresa.is_empty() { &cl.nome } else { &cl.empresa }));
        let caminho = pasta.join(&nome);
        let cnpj = self.painel.cnpjs.first().map(|k| k.cnpj.clone()).unwrap_or_default();
        let empresa = if self.prefs.empresa.trim().is_empty() { "QG Digital".to_string() } else { self.prefs.empresa.clone() };
        let bytes = super::pdf::pedido(&super::pdf::DadosPedido {
            empresa: &empresa,
            vendedor: &self.prefs.vendedor,
            numero: pedido.numero,
            cliente: &cl.nome,
            cliente_empresa: &cl.empresa,
            cnpj: &cnpj,
            cidade: &format!("{}{}{}", cl.cidade, if cl.uf.is_empty() { "" } else { " - " }, cl.uf),
            telefone: &cl.telefone,
            itens: &itens,
            desconto: pedido.desconto,
            frete: pedido.frete,
            validade: &pedido.validade,
            pagamento: &pedido.pagamento,
            logo: super::ICONE_QG,
        });
        if let Err(e) = std::fs::write(&caminho, bytes) {
            self.dizer(format!("Não consegui gravar o PDF: {e}"), true, ctx);
            return;
        }
        pedido.arquivo = caminho.to_string_lossy().to_string();
        let vendedor = self.prefs.vendedor.clone();
        db::salvar_pedido(c, &mut pedido, &itens, &vendedor);
        let tamanho = std::fs::metadata(&caminho).map(|m| m.len() as i64).unwrap_or(0);
        db::novo_arquivo(c, cl.id, &nome, &pedido.arquivo, "Pedido", tamanho);
        // O pedido entra no funil de Vendas, em Orçamento, com o valor.
        if let Some(f) = db::funil_por_nome(c, "Vendas") {
            let etapas = db::etapas(c, f);
            let ja = db::cartoes(c, f).into_iter().find(|k| k.cliente == cl.id);
            match ja {
                Some(k) => db::atualizar_cartao(c, k.id, total, &k.boleto, &k.vence),
                None => {
                    if let Some(e) = etapas.iter().find(|e| e.nome == "Orçamento").or(etapas.first()) {
                        db::mover_cartao(c, f, cl.id, e.id);
                        if let Some(k) = db::cartoes(c, f).into_iter().find(|k| k.cliente == cl.id) {
                            db::atualizar_cartao(c, k.id, total, "", "");
                        }
                    }
                }
            }
        }
        if enviar {
            app.crm_enviar_documento(caminho.clone());
            self.painel.pdf_ok = Some(format!("Pedido-{:04} enviado e guardado em Arquivos.", pedido.numero));
        } else {
            let _ = open::that(&caminho);
            self.painel.pdf_ok = Some(format!("Pedido-{:04} gerado e guardado em Arquivos.", pedido.numero));
        }
        self.painel.itens.clear();
        self.painel_recarregar_com(c);
    }

    // ------------------------------------------------------------------
    // Aba Arquivos
    // ------------------------------------------------------------------

    fn aba_arquivos(&mut self, c: &Connection, app: &mut App, ui: &mut egui::Ui, p: &Palette, w: f32) {
        let Some(cl) = self.painel.cliente.clone() else { return };
        // Área de soltar: aceita arquivos arrastados da lista da conversa logo abaixo.
        let carregando = egui::DragAndDrop::has_payload_of_type::<PathBuf>(ui.ctx());
        let soltar_cor = if carregando { self.prefs.cor_status(&cl.status) } else { p.outline };
        let (_, solto) = ui.dnd_drop_zone::<PathBuf, ()>(
            Frame::new()
                .stroke(Stroke::new(1.5, soltar_cor))
                .fill(if carregando { util::misturar(p.panel, soltar_cor, 0.12) } else { Color32::TRANSPARENT })
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::same(10)),
            |ui| {
                ui.set_width(w - 24.0);
                ui.vertical_centered(|ui| {
                    theme::icon(ui, Icon::Download, 18.0, soltar_cor);
                    kit::forte(ui, "Arraste para cá para guardar neste cliente", 12.5, p.text);
                    kit::texto(ui, "Da lista da conversa abaixo ou do Windows. O tipo vem do nome.", 11.0, p.dim);
                });
            },
        );
        if let Some(caminho) = solto {
            self.guardar_arquivo(c, &cl, &caminho, ui.ctx());
        }
        ui.add_space(6.0);
        // Filtros por tipo
        let mut tipos: Vec<(String, usize)> = vec![("Todos".into(), self.painel.arquivos.len())];
        for a in &self.painel.arquivos {
            match tipos.iter_mut().find(|(t, _)| *t == a.tipo) {
                Some(t) => t.1 += 1,
                None => tipos.push((a.tipo.clone(), 1)),
            }
        }
        if self.painel.filtro.is_empty() {
            self.painel.filtro = "Todos".into();
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
            for (t, n) in &tipos {
                let ligado = self.painel.filtro == *t;
                let r = ui.add(
                    egui::Button::new(RichText::new(format!("{t} {n}")).font(theme::medium(11.5)).color(if ligado { p.accent } else { p.secondary }))
                        .fill(if ligado { util::misturar(p.panel, p.accent, 0.12) } else { p.surface })
                        .stroke(Stroke::new(1.0, if ligado { p.accent } else { p.outline }))
                        .corner_radius(CornerRadius::same(4)),
                );
                if r.clicked() {
                    self.painel.filtro = t.clone();
                }
            }
        });
        ui.add_space(4.0);
        let mut apagar = None;
        egui::ScrollArea::vertical().id_salt("cora-arq").auto_shrink([false, false]).max_height((ui.available_height() - 40.0) * 0.55).show(ui, |ui| {
            for a in self.painel.arquivos.iter().filter(|a| self.painel.filtro == "Todos" || a.tipo == self.painel.filtro) {
                let resp = ui
                    .horizontal(|ui| {
                        let icone = if a.nome.to_lowercase().ends_with(".pdf") { Icon::FileText } else { Icon::Image };
                        theme::icon(ui, icone, 16.0, Color32::from_rgb(0xe8, 0x73, 0x0b));
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            ui.add_sized(vec2(w - 150.0, 16.0), egui::Label::new(RichText::new(&a.nome).font(theme::medium(12.0)).color(p.text)).truncate());
                            kit::texto(ui, format!("{}, {}", util::data_hora(a.criado), util::tamanho(a.tamanho)), 10.5, p.dim);
                        });
                        let cor_tipo = if a.tipo == "Boleto" { Some(self.prefs.cor_i) } else { None };
                        kit::tag(ui, p, &a.tipo, cor_tipo);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if kit::icone(ui, p, Icon::Trash, "Tirar da lista", None).clicked() {
                                apagar = Some(a.id);
                            }
                            if kit::icone(ui, p, Icon::Download, "Baixar para a pasta Downloads", None).clicked() {
                                let destino = pasta_downloads().join(&a.nome);
                                match std::fs::copy(&a.caminho, &destino) {
                                    Ok(_) => {
                                        let _ = c;
                                        self.aviso = Some((format!("Salvo em {}", destino.display()), false, ui.ctx().input(|i| i.time)));
                                    }
                                    Err(e) => self.aviso = Some((format!("Não consegui copiar: {e}"), true, ui.ctx().input(|i| i.time))),
                                }
                            }
                            if kit::icone(ui, p, Icon::Eye, "Abrir", None).clicked() {
                                let _ = open::that(&a.caminho);
                            }
                        });
                    })
                    .response
                    .interact(Sense::click());
                if resp.double_clicked() {
                    let _ = open::that(&a.caminho);
                }
                ui.painter().hline(ui.max_rect().x_range(), ui.cursor().top() - 2.0, Stroke::new(1.0, kit::linha_fina(p)));
            }
            if self.painel.arquivos.is_empty() {
                kit::texto(ui, "Nenhum arquivo guardado ainda. Boletos, pedidos e contratos ficam aqui.", 12.0, p.dim);
            }
        });
        if let Some(id) = apagar {
            db::remover_arquivo(c, id);
            self.painel.arquivos = db::arquivos(c, cl.id);
        }
        // Arquivos da conversa, para arrastar.
        kit::secao(ui, p, Icon::Paperclip, "Nesta conversa (arraste para cima)", None);
        let da_conversa = arquivos_da_conversa(app, &cl.jid);
        egui::ScrollArea::vertical().id_salt("cora-arq-conversa").auto_shrink([false, false]).max_height(ui.available_height() - 40.0).show(ui, |ui| {
            for (nome, caminho, quando) in da_conversa.iter().take(40) {
                let id = egui::Id::new(("cora-arrastar", caminho));
                let guardado = self.painel.arquivos.iter().any(|a| a.nome == *nome);
                ui.horizontal(|ui| {
                    ui.dnd_drag_source(id, caminho.clone(), |ui| {
                        ui.horizontal(|ui| {
                            theme::icon(ui, Icon::FileText, 14.0, p.secondary);
                            ui.add_sized(vec2(w - 120.0, 18.0), egui::Label::new(RichText::new(nome).font(theme::regular(12.0)).color(if guardado { p.dim } else { p.text })).truncate());
                        });
                    })
                    .response
                    .on_hover_cursor(egui::CursorIcon::Grab);
                    kit::texto(ui, util::dia_mes(*quando), 10.5, p.dim);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if !guardado && kit::icone(ui, p, Icon::Plus, "Guardar neste cliente", Some(p.accent)).clicked() {
                            self.guardar_arquivo(c, &cl, caminho, ui.ctx());
                        }
                    });
                });
            }
            if da_conversa.is_empty() {
                kit::texto(ui, "Documentos e fotos baixados nesta conversa aparecem aqui.", 12.0, p.dim);
            }
        });
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let bw = (w - 6.0) / 2.0;
            if kit::botao_largo(ui, p, Some(Icon::ExternalLink), "Abrir pasta do cliente", false, bw).clicked() {
                let pasta = self.pasta.join(format!("cliente-{}", cl.id));
                let _ = std::fs::create_dir_all(&pasta);
                let _ = open::that(&pasta);
            }
            if kit::botao_largo(ui, p, Some(Icon::Plus), "Escolher arquivo", false, bw).clicked()
                && let Some(caminho) = rfd::FileDialog::new().set_title("Guardar arquivo no cliente").pick_file()
            {
                self.guardar_arquivo(c, &cl, &caminho, ui.ctx());
            }
        });
    }

    pub fn guardar_arquivo(&mut self, c: &Connection, cl: &Cliente, origem: &Path, ctx: &egui::Context) {
        let nome = origem.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "arquivo".into());
        let pasta = self.pasta.join(format!("cliente-{}", cl.id));
        let _ = std::fs::create_dir_all(&pasta);
        let mut destino = pasta.join(util::nome_seguro(&nome));
        if destino.exists() && destino != origem {
            destino = pasta.join(format!("{}-{}", util::agora(), util::nome_seguro(&nome)));
        }
        match std::fs::copy(origem, &destino) {
            Ok(n) => {
                db::novo_arquivo(c, cl.id, &nome, &destino.to_string_lossy(), util::tipo_do_nome(&nome), n as i64);
                db::registrar(c, cl.id, &format!("Arquivo guardado: {nome}"));
                self.painel.arquivos = db::arquivos(c, cl.id);
                self.dizer(format!("{nome} guardado no cliente."), false, ctx);
            }
            Err(e) => self.dizer(format!("Não consegui guardar {nome}: {e}"), true, ctx),
        }
    }

    /// Arquivos soltos do Windows em cima do painel vão para o cliente.
    fn receber_arquivos_soltos(&mut self, c: &Connection, ctx: &egui::Context) {
        let Some(rect) = self.painel.rect else { return };
        let Some(cl) = self.painel.cliente.clone() else { return };
        let sobre = ctx.input(|i| i.pointer.latest_pos()).is_some_and(|pos| rect.contains(pos));
        if !sobre {
            return;
        }
        let soltos: Vec<PathBuf> = ctx.input_mut(|i| {
            if i.raw.dropped_files.is_empty() {
                Vec::new()
            } else {
                std::mem::take(&mut i.raw.dropped_files).into_iter().map(|f| f.path().to_path_buf()).collect()
            }
        });
        for s in soltos {
            self.guardar_arquivo(c, &cl, &s, ctx);
        }
        if !self.painel.arquivos.is_empty() && self.painel.aba != Aba::Arquivos && ctx.input(|i| !i.raw.hovered_files.is_empty()) {
            self.painel.aba = Aba::Arquivos;
        }
    }

    // ------------------------------------------------------------------
    // Aba Relatório
    // ------------------------------------------------------------------

    fn aba_relatorio(&mut self, c: &Connection, ui: &mut egui::Ui, p: &Palette, w: f32) {
        let agora = ui.ctx().input(|i| i.time);
        if agora - self.painel.rel_lido > 20.0 {
            self.painel.rel_lido = agora;
            self.painel.rel = db::relatorio(c, util::agora() - self.painel.periodo * 86_400);
            self.painel.rel_dias = db::vendas_por_dia(c, self.painel.periodo.min(60));
        }
        ui.horizontal(|ui| {
            let sel = match self.painel.periodo {
                7 => 0,
                90 => 2,
                _ => 1,
            };
            if let Some(i) = kit::segmentos(ui, p, &[("7 dias", None), ("30 dias", None), ("90 dias", None)], sel, w * 0.55) {
                self.painel.periodo = [7, 30, 90][i];
                self.painel.rel_lido = -100.0;
            }
            let nomes: Vec<String> = self.painel.rel.iter().map(|l| if l.vendedor.is_empty() { "Sem nome".into() } else { l.vendedor.clone() }).collect();
            if self.painel.rel_vendedor >= nomes.len() {
                self.painel.rel_vendedor = 0;
            }
            egui::ComboBox::from_id_salt("cora-rel-vend")
                .selected_text(nomes.get(self.painel.rel_vendedor).cloned().unwrap_or_else(|| "Todos".into()))
                .width(w * 0.45 - 30.0)
                .show_ui(ui, |ui| {
                    for (i, n) in nomes.iter().enumerate() {
                        ui.selectable_value(&mut self.painel.rel_vendedor, i, n);
                    }
                });
        });
        let l = self.painel.rel.get(self.painel.rel_vendedor).cloned().unwrap_or_default();
        ui.add_space(8.0);
        let (rect, _) = ui.allocate_exact_size(vec2(w, 40.0), Sense::hover());
        let linha = kit::linha_fina(p);
        ui.painter().hline(rect.x_range(), rect.top(), Stroke::new(1.0, linha));
        ui.painter().hline(rect.x_range(), rect.bottom(), Stroke::new(1.0, linha));
        let col = w / 4.0;
        for (i, (k, v)) in [("Enviadas", l.enviadas), ("Recebidas", l.recebidas), ("Clientes", l.clientes), ("Pedidos", l.pedidos)].iter().enumerate() {
            let x = rect.left() + col * i as f32 + if i == 0 { 0.0 } else { 8.0 };
            if i > 0 {
                ui.painter().vline(rect.left() + col * i as f32, rect.y_range(), Stroke::new(1.0, linha));
            }
            ui.painter().text(pos2(x, rect.top() + 11.0), egui::Align2::LEFT_CENTER, *k, theme::regular(10.5), p.dim);
            ui.painter().text(pos2(x, rect.top() + 28.0), egui::Align2::LEFT_CENTER, util::milhar(*v), theme::bold(15.0), p.text);
        }
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            kit::texto(ui, format!("Vendido em {} dias", self.painel.periodo), 11.5, p.dim);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(util::brl(l.vendido)).font(theme::bold(19.0)).color(self.prefs.cor_a));
            });
        });
        // Barras por dia
        let (r, _) = ui.allocate_exact_size(vec2(w, 50.0), Sense::hover());
        let maximo = self.painel.rel_dias.iter().copied().fold(0.0_f64, f64::max).max(1.0);
        let n = self.painel.rel_dias.len().max(1) as f32;
        let bw = r.width() / n;
        for (i, v) in self.painel.rel_dias.iter().enumerate() {
            let h = (*v / maximo) as f32 * (r.height() - 2.0);
            let b = Rect::from_min_max(pos2(r.left() + bw * i as f32 + 1.0, r.bottom() - h.max(1.0)), pos2(r.left() + bw * (i + 1) as f32 - 1.0, r.bottom()));
            ui.painter().rect_filled(b, 0.0, if *v > 0.0 { self.prefs.cor_a } else { p.outline });
        }
        ui.painter().hline(r.x_range(), r.bottom(), Stroke::new(1.0, p.outline));
        ui.add_space(8.0);
        let cw = [w - 4.0 * 44.0 - 86.0, 44.0, 44.0, 44.0, 44.0, 86.0];
        kit::cabeca_tabela(ui, p, &[("Vendedor", cw[0]), ("Env.", cw[1]), ("Rec.", cw[2]), ("Cli.", cw[3]), ("Ped.", cw[4]), ("Vendido", cw[5])]);
        egui::ScrollArea::vertical().id_salt("cora-rel").auto_shrink([false, false]).max_height(ui.available_height() - 80.0).show(ui, |ui| {
            for l in self.painel.rel.iter().skip(1) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    ui.add_space(8.0);
                    kit::celula(ui, p, if l.vendedor.is_empty() { "Sem nome" } else { &l.vendedor }, cw[0], true, None);
                    for (v, cwi) in [(l.enviadas, cw[1]), (l.recebidas, cw[2]), (l.clientes, cw[3]), (l.pedidos, cw[4])] {
                        kit::celula(ui, p, util::milhar(v), cwi, false, None);
                    }
                    kit::celula(ui, p, util::brl(l.vendido), cw[5], false, None);
                });
            }
            if self.painel.rel.len() <= 1 {
                kit::texto(ui, "Os números aparecem conforme as conversas e os pedidos chegam. Defina seu nome de vendedor em Personalizar.", 12.0, p.dim);
            }
        });
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let bw = (w - 6.0) / 2.0;
            if kit::botao_largo(ui, p, Some(Icon::Download), "Exportar Excel", false, bw).clicked() {
                match super::exportar::excel(c) {
                    Ok(caminho) => {
                        self.dizer(format!("Planilha salva em {}", caminho.display()), false, ui.ctx());
                        let _ = open::that(caminho.parent().unwrap_or(&caminho));
                    }
                    Err(e) => self.dizer(e, true, ui.ctx()),
                }
            }
            if kit::botao_largo(ui, p, Some(Icon::FileText), "Banco + tutorial Power BI", false, bw).clicked() {
                match super::exportar::power_bi(c) {
                    Ok(pasta) => {
                        self.dizer(format!("Banco e tutorial em {}", pasta.display()), false, ui.ctx());
                        let _ = open::that(&pasta);
                    }
                    Err(e) => self.dizer(e, true, ui.ctx()),
                }
            }
        });
        kit::texto(ui, "Tudo vai para Downloads\\CORA CRM.", 11.0, p.dim);
    }
}

// ----------------------------------------------------------------------
// Peças pequenas
// ----------------------------------------------------------------------

fn botao_acao(ui: &mut egui::Ui, p: &Palette, b: &super::Botao, n: Option<usize>, alerta: bool, ligado: bool, w: f32, vermelho: Color32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 40.0), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let cor = if alerta { vermelho } else if ligado { p.accent } else { p.text };
    let borda = if alerta { util::misturar(p.outline, vermelho, 0.6) } else if ligado { p.accent } else { p.outline };
    let fundo = if ligado { util::misturar(p.panel, p.accent, 0.1) } else if resp.hovered() { p.surface_hover } else { Color32::TRANSPARENT };
    ui.painter().rect(rect, CornerRadius::same(5), fundo, Stroke::new(1.0, borda), egui::StrokeKind::Inside);
    let icone = match b.id.as_str() {
        "ocorrencias" => Icon::CircleAlert,
        "anotacoes" => Icon::SquarePen,
        "historico" => Icon::Clock,
        "agenda" => Icon::Calendar,
        _ => Icon::ListChecks,
    };
    let topo = rect.top() + 13.0;
    let num = n.map(|n| n.to_string());
    let largura_num = if num.is_some() { 14.0 } else { 0.0 };
    let cx = rect.center().x - largura_num / 2.0;
    theme::paint_icon(ui, icone, Rect::from_center_size(pos2(cx, topo), Vec2::splat(16.0)), 15.0, cor);
    if let Some(t) = num {
        ui.painter().text(pos2(cx + 11.0, topo + 1.0), egui::Align2::LEFT_CENTER, t, theme::semibold(10.5), if alerta { vermelho } else { p.secondary });
    }
    let nome: String = b.nome.chars().take(13).collect();
    ui.painter().text(pos2(rect.center().x, rect.bottom() - 10.0), egui::Align2::CENTER_CENTER, nome, theme::medium(10.5), cor);
    resp.on_hover_text(&b.nome)
}

fn aba_botao(ui: &mut egui::Ui, p: &Palette, icone: Icon, t: &str, ligado: bool) -> egui::Response {
    let g = ui.painter().layout_no_wrap(t.to_string(), if ligado { theme::semibold(12.0) } else { theme::medium(12.0) }, p.text);
    let w = g.size().x + 34.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 32.0), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let cor = if ligado { p.text } else { p.secondary };
    theme::paint_icon(ui, icone, Rect::from_center_size(pos2(rect.left() + 14.0, rect.center().y), Vec2::splat(15.0)), 14.0, cor);
    ui.painter().text(pos2(rect.left() + 26.0, rect.center().y), egui::Align2::LEFT_CENTER, t, if ligado { theme::semibold(12.0) } else { theme::medium(12.0) }, cor);
    if ligado {
        ui.painter().rect_filled(Rect::from_min_max(pos2(rect.left() + 4.0, rect.bottom() - 2.0), pos2(rect.right() - 4.0, rect.bottom())), 0.0, p.accent);
    }
    resp
}

fn campo_extra(ui: &mut egui::Ui, p: &Palette, campo: &super::Campo, valor: &mut String, largura: f32) -> bool {
    let mut mudou = false;
    match campo.tipo.as_str() {
        "lista" => {
            ui.allocate_ui_with_layout(vec2(largura, 44.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                kit::rotulo(ui, p, &format!("{}{}", campo.nome, if campo.obrig { " *" } else { "" }));
                egui::ComboBox::from_id_salt(("cora-extra", &campo.nome))
                    .selected_text(if valor.is_empty() { "Escolher" } else { valor.as_str() })
                    .width(largura - 24.0)
                    .show_ui(ui, |ui| {
                        for o in campo.opcoes.split(';').map(str::trim).filter(|s| !s.is_empty()) {
                            mudou |= ui.selectable_value(valor, o.to_string(), o).changed();
                        }
                    });
            });
        }
        "simnao" => {
            ui.allocate_ui_with_layout(vec2(largura, 44.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                kit::rotulo(ui, p, &campo.nome);
                let mut sim = valor == "Sim";
                let rot = if sim { "Sim" } else { "Não" };
                if ui.checkbox(&mut sim, rot).changed() {
                    *valor = if sim { "Sim".into() } else { "Não".into() };
                    mudou = true;
                }
            });
        }
        _ => {
            let dica = match campo.tipo.as_str() {
                "data" => "DD/MM/AAAA",
                "valor" => "R$ 0,00",
                "numero" => "0",
                _ => "",
            };
            mudou |= kit::campo(ui, p, &format!("{}{}", campo.nome, if campo.obrig { " *" } else { "" }), valor, largura, dica).changed();
        }
    }
    mudou
}

fn nota(ui: &mut egui::Ui, p: &Palette, n: &db::Nota) {
    let topo = ui.cursor().top();
    ui.horizontal(|ui| {
        ui.add_space(10.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.add(egui::Label::new(RichText::new(&n.texto).font(theme::regular(12.5)).color(p.text)).wrap());
            let autor = if n.autor.is_empty() { String::new() } else { format!("{}, ", n.autor) };
            kit::texto(ui, format!("{autor}{}", util::data_hora(n.criado)), 10.5, p.dim);
        });
    });
    let fim = ui.cursor().top();
    let x = ui.max_rect().left() + 1.0;
    ui.painter().vline(x, topo..=fim - 4.0, Stroke::new(2.0, p.accent));
}

fn linha_info(ui: &mut egui::Ui, p: &Palette, k: &str, v: &str, tag: Option<(&str, Color32)>) {
    ui.horizontal(|ui| {
        kit::forte(ui, k, 12.0, p.text);
        ui.add(egui::Label::new(RichText::new(v).font(theme::regular(12.0)).color(p.secondary)).truncate());
        if let Some((t, c)) = tag {
            kit::tag(ui, p, t, Some(c));
        }
    });
}

fn arquivos_da_conversa(app: &App, jid: &str) -> Vec<(String, PathBuf, i64)> {
    let mut v = Vec::new();
    if let Some(conv) = app.conversations.get(jid) {
        for m in conv.messages.iter().rev() {
            let (nome, media) = match &m.content {
                crate::model::Content::Document { media, file_name, .. } => (file_name.clone(), media),
                crate::model::Content::Image { media, .. } => (format!("foto-{}.jpg", util::dia_mes(m.timestamp).replace('/', "-")), media),
                _ => continue,
            };
            if let Some(path) = &media.path
                && path.exists()
            {
                let nome = if matches!(m.content, crate::model::Content::Image { .. }) {
                    path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or(nome)
                } else {
                    nome
                };
                v.push((nome, path.clone(), m.timestamp));
            }
        }
    }
    v
}

pub fn pasta_downloads() -> PathBuf {
    let base = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    let d = base.join("Downloads");
    if d.exists() { d } else { base }
}

/// Consulta a BrasilAPI em segundo plano.
fn buscar_cnpj(caixa: super::Caixa, id: i64, cnpj: String, ctx: egui::Context) {
    std::thread::spawn(move || {
        let r = (|| -> Result<(String, String, String, String), String> {
            let cliente = reqwest::blocking::Client::builder()
                .timeout(std::time::Duration::from_secs(15))
                .user_agent("CORA-CRM/1.0")
                .build()
                .map_err(|e| e.to_string())?;
            let resp = cliente
                .get(format!("https://brasilapi.com.br/api/cnpj/v1/{cnpj}"))
                .send()
                .map_err(|_| "Sem conexão com a BrasilAPI.".to_string())?;
            if !resp.status().is_success() {
                return Err(format!("A Receita não achou o CNPJ {}.", util::formatar_cnpj(&cnpj)));
            }
            let txt = resp.text().map_err(|e| e.to_string())?;
            let v: serde_json::Value = serde_json::from_str(&txt).map_err(|e| e.to_string())?;
            let s = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
            let razao = if s("razao_social").is_empty() { s("nome_fantasia") } else { s("razao_social") };
            let situacao = s("descricao_situacao_cadastral");
            let situacao = if situacao.is_empty() { String::new() } else {
                let mut c = situacao.to_lowercase();
                if let Some(f) = c.get_mut(0..1) {
                    f.make_ascii_uppercase();
                }
                c
            };
            Ok((razao, situacao, titulo(&s("municipio")), s("uf")))
        })();
        let ev = match r {
            Ok((razao, situacao, cidade, uf)) => Evento::Cnpj { id, razao, situacao, cidade, uf, erro: None },
            Err(e) => Evento::Cnpj { id, razao: String::new(), situacao: String::new(), cidade: String::new(), uf: String::new(), erro: Some(e) },
        };
        if let Ok(mut v) = caixa.lock() {
            v.push(ev);
        }
        ctx.request_repaint();
    });
}

/// "LONDRINA" vira "Londrina".
fn titulo(s: &str) -> String {
    s.split_whitespace()
        .map(|p| {
            let p = p.to_lowercase();
            if ["de", "da", "do", "das", "dos", "e"].contains(&p.as_str()) {
                return p;
            }
            let mut c = p.chars();
            c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}
