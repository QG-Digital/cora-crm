//! O Funil em tela cheia: quadro Kanban com cartões arrastáveis, botões em
//! cada cartão (ocorrências, anotações, histórico, conversa) e edição das
//! etapas e dos funis.

use std::sync::Arc;

use egui::{Color32, CornerRadius, Frame, Margin, Rect, RichText, Sense, Stroke, Vec2, pos2, vec2};
use rusqlite::Connection;

use super::db::{self, Cartao, Etapa, Funil};
use super::kit;
use super::util;
use super::{Crm, Pagina};
use crate::app::App;
use crate::theme::{self, Icon, Palette};

#[derive(Default)]
pub struct Estado {
    pub recarregar: bool,
    funis: Vec<Funil>,
    atual: i64,
    etapas: Vec<Etapa>,
    cartoes: Vec<Cartao>,
    busca: String,
    /// Cartão com a janelinha aberta e qual aba dela.
    pop: Option<(i64, &'static str)>,
    pop_texto: String,
    editando: bool,
    rascunho: Vec<Etapa>,
    nome_funil: String,
    /// Adicionar cliente: a etapa de destino e a busca.
    novo: Option<i64>,
    novo_busca: String,
    clientes: Vec<db::Cliente>,
    /// Editar valor e boleto de um cartão.
    cartao_edit: Option<(i64, String, String, String)>,
    ganho_mes: f64,
}

impl Crm {
    pub fn funil_quadro(&mut self, app: &mut App, ui: &mut egui::Ui) {
        let p = app.palette;
        let Some(db) = self.db.take() else {
            kit::texto(ui, self.erro_db.clone().unwrap_or_default(), 13.0, p.danger);
            return;
        };
        self.funil_desenhar(&db, ui, &p);
        self.db = Some(db);
    }

    fn funil_carregar(&mut self, c: &Connection) {
        let e = &mut self.funil;
        e.funis = db::funis(c);
        if !e.funis.iter().any(|f| f.id == e.atual) {
            e.atual = e.funis.first().map_or(0, |f| f.id);
        }
        e.etapas = db::etapas(c, e.atual);
        e.cartoes = db::cartoes(c, e.atual);
        let inicio_mes = {
            let (a, m, _) = util::civil((util::agora() + util::FUSO).div_euclid(86_400));
            let dias = dias_ate(a, m);
            dias * 86_400 - util::FUSO
        };
        e.ganho_mes = c
            .query_row(
                "SELECT COALESCE(SUM(k.valor),0) FROM cartoes k JOIN etapas e ON e.id=k.etapa WHERE e.ganho=1 AND k.desde>=?1",
                [inicio_mes],
                |r| r.get(0),
            )
            .unwrap_or(0.0);
        e.recarregar = false;
    }

    fn funil_desenhar(&mut self, c: &Connection, ui: &mut egui::Ui, p: &Palette) {
        if self.funil.recarregar || self.funil.funis.is_empty() {
            self.funil_carregar(c);
        }
        let aberto: f64 = self
            .funil
            .cartoes
            .iter()
            .filter(|k| !self.funil.etapas.iter().any(|e| e.id == k.etapa && e.ganho))
            .map(|k| k.valor)
            .sum();
        let editando = self.funil.editando;
        let mut trocar = None;
        let mut criar_funil = false;
        kit::cabecalho(ui, p, Icon::ListChecks, if editando { "Editar funil" } else { "Funil" }, |ui| {
            // Abas dos funis
            ui.spacing_mut().item_spacing.x = 0.0;
            for f in &self.funil.funis {
                let n = if f.id == self.funil.atual { self.funil.cartoes.len() } else { 0 };
                let ligado = f.id == self.funil.atual;
                let rot = if ligado && n > 0 { format!("{}  {n}", f.nome) } else { f.nome.clone() };
                let r = ui.add(
                    egui::Button::new(RichText::new(rot).font(if ligado { theme::semibold(12.0) } else { theme::medium(12.0) }).color(if ligado { util::sobre(p.accent) } else { p.secondary }))
                        .fill(if ligado { p.accent } else { Color32::TRANSPARENT })
                        .stroke(Stroke::new(1.0, p.outline))
                        .corner_radius(CornerRadius::ZERO)
                        .min_size(vec2(0.0, 26.0)),
                );
                if r.clicked() && !ligado {
                    trocar = Some(f.id);
                }
            }
            if ui
                .add(egui::Button::new(RichText::new("+").font(theme::semibold(13.0)).color(p.secondary)).stroke(Stroke::new(1.0, p.outline)).fill(Color32::TRANSPARENT).corner_radius(CornerRadius::ZERO).min_size(vec2(26.0, 26.0)))
                .on_hover_text("Novo funil")
                .clicked()
            {
                criar_funil = true;
            }
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if editando {
                    if kit::botao(ui, p, Some(Icon::Check), "Salvar funil", true).clicked() {
                        db::salvar_funil(c, self.funil.atual, self.funil.nome_funil.trim(), &self.funil.rascunho);
                        self.funil.editando = false;
                        self.funil.recarregar = true;
                        self.dizer("Funil salvo.", false, ui.ctx());
                    }
                    if kit::botao(ui, p, None, "Cancelar", false).clicked() {
                        self.funil.editando = false;
                    }
                    if kit::botao(ui, p, Some(Icon::Trash), "Excluir funil", false).clicked() && self.funil.funis.len() > 1 {
                        db::excluir_funil(c, self.funil.atual);
                        self.funil.editando = false;
                        self.funil.atual = 0;
                        self.funil.recarregar = true;
                    }
                } else {
                    if kit::botao(ui, p, Some(Icon::Plus), "Novo cartão", true).clicked() {
                        self.funil.novo = self.funil.etapas.first().map(|e| e.id);
                        self.funil.clientes = db::todos_clientes(c);
                    }
                    if kit::botao(ui, p, Some(Icon::Pencil), "Editar funil", false).clicked() {
                        self.funil.editando = true;
                        self.funil.rascunho = self.funil.etapas.clone();
                        self.funil.nome_funil = self.funil.funis.iter().find(|f| f.id == self.funil.atual).map(|f| f.nome.clone()).unwrap_or_default();
                    }
                    kit::entrada(ui, p, &mut self.funil.busca, 180.0, "Nome, CNPJ ou código");
                    ui.add_space(6.0);
                    ui.label(RichText::new(util::brl(self.funil.ganho_mes)).font(theme::bold(13.5)).color(self.prefs.cor_a));
                    kit::texto(ui, "Ganho no mês", 11.5, p.secondary);
                    ui.add_space(6.0);
                    ui.label(RichText::new(util::brl(aberto)).font(theme::bold(13.5)).color(p.accent));
                    kit::texto(ui, "Em aberto", 11.5, p.secondary);
                }
            });
        });
        if let Some(id) = trocar {
            self.funil.atual = id;
            self.funil.editando = false;
            self.funil.pop = None;
            self.funil.recarregar = true;
        }
        if criar_funil {
            self.funil.atual = db::novo_funil(c, "Novo funil");
            self.funil.recarregar = true;
            self.funil_carregar(c);
            self.funil.editando = true;
            self.funil.rascunho = self.funil.etapas.clone();
            self.funil.nome_funil = "Novo funil".into();
        }
        if editando {
            self.funil_edicao(ui, p);
        } else {
            self.funil_quadro_kanban(c, ui, p);
        }
        self.funil_janelas(c, ui.ctx(), p);
    }

    fn funil_quadro_kanban(&mut self, c: &Connection, ui: &mut egui::Ui, p: &Palette) {
        let q = self.funil.busca.trim().to_lowercase();
        let area = ui.available_rect_before_wrap().shrink2(vec2(12.0, 10.0));
        let n = self.funil.etapas.len().max(1) as f32;
        let gap = 8.0;
        let cw = ((area.width() - gap * (n - 1.0) - 24.0) / n - 12.0).max(190.0);
        let mut mover: Option<(i64, i64)> = None;
        let mut abrir_conversa = None;
        let etapas = self.funil.etapas.clone();
        egui::ScrollArea::horizontal().id_salt("cora-kanban").auto_shrink([false, false]).show(ui, |ui| {
            ui.add_space(10.0);
            ui.horizontal_top(|ui| {
                ui.add_space(12.0);
                ui.spacing_mut().item_spacing.x = gap;
                for etapa in &etapas {
                    let cor_etapa = util::cor(&etapa.cor).unwrap_or(p.secondary);
                    let cards: Vec<Cartao> = self
                        .funil
                        .cartoes
                        .iter()
                        .filter(|k| k.etapa == etapa.id)
                        .filter(|k| q.is_empty() || format!("{} {} {}", k.nome, k.cnpj, k.codigos).to_lowercase().contains(&q) || util::so_digitos(&k.cnpj).contains(&util::so_digitos(&q)) && !util::so_digitos(&q).is_empty())
                        .cloned()
                        .collect();
                    let total: f64 = cards.iter().map(|k| k.valor).sum();
                    let fundo_col = if p.dark { util::misturar(p.panel, p.chat, 0.3) } else { Color32::from_rgb(0xf6, 0xf8, 0xfc) };
                    let (_, solto) = ui.dnd_drop_zone::<i64, ()>(
                        Frame::new().fill(fundo_col).stroke(Stroke::new(1.0, kit::linha_fina(p))).corner_radius(CornerRadius::same(6)).inner_margin(Margin::ZERO),
                        |ui| { ui.vertical(|ui| {
                            ui.set_width(cw);
                            ui.set_min_height(area.height() - 12.0);
                            // Cabeçalho da coluna
                            let topo = ui.max_rect();
                            ui.painter().rect_filled(
                                Rect::from_min_size(topo.min, vec2(cw, 3.0)),
                                CornerRadius { nw: 6, ne: 6, sw: 0, se: 0 },
                                cor_etapa,
                            );
                            Frame::new().inner_margin(Margin { left: 9, right: 9, top: 8, bottom: 6 }).show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    kit::forte(ui, &etapa.nome, 12.5, p.text);
                                    kit::texto(ui, cards.len().to_string(), 11.0, p.dim);
                                    if etapa.ganho {
                                        kit::tag(ui, p, "ganho", Some(self.prefs.cor_a));
                                    }
                                });
                                ui.horizontal(|ui| {
                                    kit::texto(ui, "Total", 11.0, p.secondary);
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        kit::forte(ui, util::brl(total), 11.5, p.text);
                                    });
                                });
                            });
                            ui.painter().hline(ui.max_rect().x_range(), ui.cursor().top(), Stroke::new(1.0, kit::linha_fina(p)));
                            egui::ScrollArea::vertical().id_salt(("cora-col", etapa.id)).auto_shrink([false, false]).max_height(area.height() - 100.0).show(ui, |ui| {
                                Frame::new().inner_margin(Margin::same(7)).show(ui, |ui| {
                                    ui.spacing_mut().item_spacing.y = 6.0;
                                    for k in &cards {
                                        let id = egui::Id::new(("cora-cartao", k.id));
                                        let acao = ui.dnd_drag_source(id, k.id, |ui| self.desenhar_cartao(ui, p, k, cw - 14.0)).inner;
                                        match acao {
                                            Some(AcaoCartao::Conversa) => abrir_conversa = Some(k.jid.clone()),
                                            Some(AcaoCartao::Pop(aba)) => {
                                                self.funil.pop = if self.funil.pop == Some((k.id, aba)) { None } else { Some((k.id, aba)) };
                                                self.funil.pop_texto.clear();
                                            }
                                            Some(AcaoCartao::Editar) => {
                                                self.funil.cartao_edit = Some((k.id, util::decimal(k.valor), k.boleto.clone(), k.vence.clone()));
                                            }
                                            None => {}
                                        }
                                    }
                                    if cards.is_empty() {
                                        ui.add_space(6.0);
                                        ui.vertical_centered(|ui| kit::texto(ui, "Arraste um cartão para cá", 11.5, p.dim));
                                    }
                                });
                            });
                            ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                                ui.add_space(6.0);
                                ui.horizontal(|ui| {
                                    ui.add_space(9.0);
                                    if ui.add(egui::Label::new(RichText::new("+ Adicionar cliente").font(theme::medium(11.5)).color(p.dim)).sense(Sense::click())).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                        self.funil.novo = Some(etapa.id);
                                        self.funil.clientes = db::todos_clientes(c);
                                    }
                                });
                            });
                        }); },
                    );
                    if let Some(cartao) = solto {
                        mover = Some((*Arc::as_ref(&cartao), etapa.id));
                    }
                }
            });
        });
        if let Some((cartao, etapa)) = mover
            && let Some(k) = self.funil.cartoes.iter().find(|k| k.id == cartao).cloned()
            && k.etapa != etapa
        {
            db::mover_cartao(c, k.funil, k.cliente, etapa);
            self.funil.recarregar = true;
        }
        if let Some(jid) = abrir_conversa
            && !jid.is_empty()
        {
            self.abrir_jid = Some(jid);
            self.pagina = Pagina::Nenhuma;
            self.painel_aberto = true;
        }
    }

    fn desenhar_cartao(&self, ui: &mut egui::Ui, p: &Palette, k: &Cartao, w: f32) -> Option<AcaoCartao> {
        let mut acao = None;
        let cor = self.prefs.cor_status(&k.status);
        let resp = Frame::new()
            .fill(p.panel)
            .stroke(Stroke::new(1.0, p.outline))
            .corner_radius(CornerRadius::same(4))
            .inner_margin(Margin { left: 10, right: 8, top: 7, bottom: 0 })
            .show(ui, |ui| {
                ui.set_width(w - 18.0);
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.horizontal(|ui| {
                    let r = ui.add(egui::Label::new(RichText::new(&k.nome).font(theme::semibold(12.5)).color(p.text)).truncate().sense(Sense::click()));
                    if r.on_hover_text("Abrir a conversa").on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        acao = Some(AcaoCartao::Conversa);
                    }
                    if self.prefs.mostra(&self.prefs.no_cartao, "Dias na etapa") {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            kit::texto(ui, util::ha_quanto(k.desde), 10.5, p.dim);
                        });
                    }
                });
                let mut linha = Vec::new();
                if self.prefs.mostra(&self.prefs.no_cartao, "CNPJ") {
                    linha.push(if k.cnpj.is_empty() { "Sem CNPJ".to_string() } else { k.cnpj.clone() });
                }
                if self.prefs.mostra(&self.prefs.no_cartao, "Cidade") && !k.cidade.is_empty() {
                    linha.push(k.cidade.clone());
                }
                if !linha.is_empty() {
                    ui.add(egui::Label::new(RichText::new(linha.join(" · ")).font(theme::regular(11.0)).color(p.secondary)).truncate());
                }
                if self.prefs.mostra(&self.prefs.no_cartao, "Código") {
                    ui.add(egui::Label::new(RichText::new(if k.codigos.is_empty() { "Sem código".into() } else { format!("Cód. {}", k.codigos) }).font(theme::regular(11.0)).color(p.secondary)).truncate());
                }
                let tem_tag = k.pedido > 0 || !k.boleto.is_empty() || util::dias_desde(k.desde) >= 7;
                if tem_tag {
                    ui.add_space(3.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(3.0, 3.0);
                        if k.pedido > 0 {
                            kit::tag(ui, p, &format!("Pedido {:04}", k.pedido), None);
                        }
                        match k.boleto.as_str() {
                            "vencido" => kit::tag(ui, p, "Boleto vencido", Some(self.prefs.cor_b)),
                            "pago" => kit::tag(ui, p, "Pago", Some(self.prefs.cor_a)),
                            "aberto" => kit::tag(ui, p, &if k.vence.is_empty() { "Boleto".to_string() } else { format!("Boleto {}", k.vence) }, Some(self.prefs.cor_i)),
                            _ => {}
                        }
                        let dias = util::dias_desde(k.desde);
                        if dias >= 7 {
                            kit::tag(ui, p, &format!("Parado {dias} dias"), Some(self.prefs.cor_b));
                        }
                    });
                }
                ui.add_space(3.0);
                ui.label(RichText::new(if k.valor > 0.0 { util::brl(k.valor) } else { "Sem valor".into() }).font(theme::bold(13.0)).color(if k.valor > 0.0 { p.accent } else { p.dim }));
                ui.add_space(4.0);
                // Botões do cartão
                let botoes: Vec<&super::Botao> = self.prefs.botoes.iter().filter(|b| b.cartao).collect();
                let n = botoes.len() + 2;
                let (faixa, _) = ui.allocate_exact_size(vec2(w - 2.0, 24.0), Sense::hover());
                let faixa = Rect::from_min_max(pos2(faixa.left() - 10.0, faixa.top()), pos2(faixa.right() + 6.0, faixa.bottom()));
                ui.painter().hline(faixa.x_range(), faixa.top(), Stroke::new(1.0, kit::linha_fina(p)));
                let bw = faixa.width() / n as f32;
                let mut i = 0;
                let mut celula = |ui: &mut egui::Ui, icone: Icon, num: Option<i64>, quente: bool, ligado: bool, dica: &str| -> bool {
                    let r = Rect::from_min_size(pos2(faixa.left() + bw * i as f32, faixa.top()), vec2(bw, faixa.height()));
                    if i > 0 {
                        ui.painter().vline(r.left(), r.y_range(), Stroke::new(1.0, kit::linha_fina(p)));
                    }
                    i += 1;
                    let resp = ui.interact(r, ui.id().with(("cora-kb", k.id, dica)), Sense::click()).on_hover_text(dica).on_hover_cursor(egui::CursorIcon::PointingHand);
                    if ligado {
                        ui.painter().rect_filled(r.shrink(1.0), 0.0, util::misturar(p.panel, p.accent, 0.15));
                    } else if resp.hovered() {
                        ui.painter().rect_filled(r.shrink(1.0), 0.0, p.surface_hover);
                    }
                    let cor_i = if quente { self.prefs.cor_b } else if ligado { p.accent } else { p.dim };
                    let largura_num = if num.is_some() { 10.0 } else { 0.0 };
                    let cx = r.center().x - largura_num / 2.0;
                    theme::paint_icon(ui, icone, Rect::from_center_size(pos2(cx, r.center().y), Vec2::splat(14.0)), 13.0, cor_i);
                    if let Some(n) = num {
                        ui.painter().text(pos2(cx + 9.0, r.center().y), egui::Align2::LEFT_CENTER, n.to_string(), theme::semibold(10.5), cor_i);
                    }
                    resp.clicked()
                };
                for b in &botoes {
                    let (icone, num, quente, aba): (Icon, Option<i64>, bool, &'static str) = match b.id.as_str() {
                        "ocorrencias" => (Icon::CircleAlert, Some(k.ocorrencias), k.ocorrencias > 0, "ocorrencias"),
                        "anotacoes" => (Icon::SquarePen, Some(k.notas), false, "anotacoes"),
                        "historico" => (Icon::Clock, None, false, "historico"),
                        "agenda" => (Icon::Calendar, None, false, "agenda"),
                        _ => (Icon::ListChecks, None, false, "historico"),
                    };
                    let ligado = self.funil.pop.is_some_and(|(id, a)| id == k.id && a == aba);
                    if celula(ui, icone, num, quente, ligado, &b.nome) {
                        acao = Some(AcaoCartao::Pop(aba));
                    }
                }
                if celula(ui, Icon::MessageCircle, None, false, false, "Abrir a conversa") {
                    acao = Some(AcaoCartao::Conversa);
                }
                if celula(ui, Icon::Ellipsis, None, false, false, "Valor, boleto e mais") {
                    acao = Some(AcaoCartao::Editar);
                }
            })
            .response;
        ui.painter().rect_filled(Rect::from_min_size(resp.rect.min, vec2(3.0, resp.rect.height())), CornerRadius { nw: 4, sw: 4, ne: 0, se: 0 }, cor);
        acao
    }

    fn funil_edicao(&mut self, ui: &mut egui::Ui, p: &Palette) {
        Frame::new().inner_margin(Margin { left: 14, right: 14, top: 10, bottom: 4 }).show(ui, |ui| {
            ui.horizontal(|ui| {
                kit::campo(ui, p, "Nome do funil", &mut self.funil.nome_funil, 220.0, "");
                ui.add_space(14.0);
                ui.vertical(|ui| {
                    kit::rotulo(ui, p, "Mostrar no cartão");
                    ui.horizontal(|ui| {
                        let mut lista = self.prefs.no_cartao.clone();
                        for (nome, v) in lista.iter_mut() {
                            ui.checkbox(v, RichText::new(nome.as_str()).font(theme::regular(12.0)));
                        }
                        if lista != self.prefs.no_cartao {
                            self.prefs.no_cartao = lista;
                            if let Some(c) = &self.db {
                                self.prefs.gravar(c);
                            }
                        }
                    });
                });
                ui.add_space(14.0);
                ui.vertical(|ui| {
                    kit::rotulo(ui, p, "Botões nos cartões");
                    ui.horizontal(|ui| {
                        let mut botoes = self.prefs.botoes.clone();
                        for b in botoes.iter_mut() {
                            ui.checkbox(&mut b.cartao, RichText::new(b.nome.as_str()).font(theme::regular(12.0)));
                        }
                        let mudou = botoes.iter().zip(&self.prefs.botoes).any(|(a, b)| a.cartao != b.cartao);
                        if mudou {
                            self.prefs.botoes = botoes;
                            if let Some(c) = &self.db {
                                self.prefs.gravar(c);
                            }
                        }
                    });
                });
            });
            kit::texto(ui, "Mude nomes, cores e ordem. Excluir uma etapa move os cartões dela para a primeira. A etapa marcada como ganho conta no \"Ganho no mês\".", 11.5, p.dim);
        });
        let area = ui.available_rect_before_wrap();
        let n = self.funil.rascunho.len() as f32 + 1.0;
        let cw = ((area.width() - 24.0 - 8.0 * (n - 1.0)) / n).max(180.0);
        let mut remover = None;
        let mut trocar = None;
        egui::ScrollArea::horizontal().id_salt("cora-edit-funil").auto_shrink([false, false]).show(ui, |ui| {
            ui.add_space(8.0);
            ui.horizontal_top(|ui| {
                ui.add_space(12.0);
                let total = self.funil.rascunho.len();
                for (i, e) in self.funil.rascunho.iter_mut().enumerate() {
                    let cor = util::cor(&e.cor).unwrap_or(p.secondary);
                    Frame::new()
                        .stroke(Stroke::new(1.0, p.outline))
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(Margin::same(8))
                        .fill(p.panel)
                        .show(ui, |ui| {
                            ui.set_width(cw - 16.0);
                            let topo = ui.max_rect();
                            ui.painter().rect_filled(Rect::from_min_size(topo.min - vec2(8.0, 8.0), vec2(cw, 3.0)), CornerRadius { nw: 6, ne: 6, sw: 0, se: 0 }, cor);
                            ui.horizontal(|ui| {
                                let mut c32 = cor;
                                if egui::color_picker::color_edit_button_srgba(ui, &mut c32, egui::color_picker::Alpha::Opaque).changed() {
                                    e.cor = util::hex(c32);
                                }
                                ui.add(egui::TextEdit::singleline(&mut e.nome).desired_width(cw - 96.0).font(theme::semibold(12.5)).background_color(kit::campo_fundo(p)));
                                if kit::icone(ui, p, Icon::Trash, "Excluir etapa", Some(self.prefs.cor_b)).clicked() {
                                    remover = Some(i);
                                }
                            });
                            ui.horizontal(|ui| {
                                kit::interruptor(ui, p, &mut e.ganho);
                                kit::texto(ui, if e.ganho { "Conta como ganho" } else { "Etapa comum" }, 11.5, p.secondary);
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if i + 1 < total && kit::icone(ui, p, Icon::ChevronRight, "Mover para a direita", None).clicked() {
                                        trocar = Some((i, i + 1));
                                    }
                                    if i > 0 && kit::icone(ui, p, Icon::ChevronLeft, "Mover para a esquerda", None).clicked() {
                                        trocar = Some((i, i - 1));
                                    }
                                });
                            });
                            let n = self.funil.cartoes.iter().filter(|k| k.etapa == e.id && e.id != 0).count();
                            kit::texto(ui, format!("{n} cartões nesta etapa"), 11.0, p.dim);
                        });
                }
                let (r, resp) = ui.allocate_exact_size(vec2(cw * 0.7, 120.0), Sense::click());
                let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                ui.painter().rect(r, CornerRadius::same(6), if resp.hovered() { p.surface_hover } else { Color32::TRANSPARENT }, Stroke::new(1.0, p.outline), egui::StrokeKind::Inside);
                ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, "+  Nova etapa", theme::semibold(13.0), p.accent);
                if resp.clicked() {
                    self.funil.rascunho.push(Etapa { id: 0, funil: self.funil.atual, nome: "Nova etapa".into(), cor: "#3b8fe0".into(), ordem: 0, ganho: false });
                }
            });
        });
        if let Some(i) = remover
            && self.funil.rascunho.len() > 1
        {
            self.funil.rascunho.remove(i);
        }
        if let Some((a, b)) = trocar {
            self.funil.rascunho.swap(a, b);
        }
    }

    /// Janelinhas do funil: anotações/ocorrências de um cartão, adicionar
    /// cliente e editar valor/boleto.
    fn funil_janelas(&mut self, c: &Connection, ctx: &egui::Context, p: &Palette) {
        // Anotações, ocorrências e histórico de um cartão.
        if let Some((id, aba)) = self.funil.pop
            && let Some(k) = self.funil.cartoes.iter().find(|k| k.id == id).cloned()
        {
            let mut aberto = true;
            let mut nova_aba = None;
            egui::Window::new(RichText::new(&k.nome).font(theme::semibold(13.0)))
                .id(egui::Id::new("cora-pop"))
                .open(&mut aberto)
                .collapsible(false)
                .resizable(false)
                .default_width(340.0)
                .default_pos(ctx.input(|i| i.pointer.latest_pos()).unwrap_or(pos2(400.0, 200.0)) + vec2(-170.0, 16.0))
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        for (a, nome) in [("ocorrencias", "Ocorrências"), ("anotacoes", "Anotações"), ("historico", "Histórico"), ("agenda", "Agenda")] {
                            if ui.selectable_label(aba == a, RichText::new(nome).font(theme::medium(12.0))).clicked() {
                                nova_aba = Some(a);
                            }
                        }
                    });
                    ui.separator();
                    egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| match aba {
                        "ocorrencias" => {
                            for o in db::ocorrencias(c, k.cliente) {
                                ui.horizontal(|ui| {
                                    kit::texto(ui, util::dia_mes(o.criado), 11.0, p.dim);
                                    kit::forte(ui, &o.motivo, 12.0, p.text);
                                    kit::tag(ui, p, if o.aberta { "Aberta" } else { "Resolvida" }, Some(if o.aberta { self.prefs.cor_b } else { self.prefs.cor_a }));
                                });
                                if !o.obs.is_empty() {
                                    ui.add(egui::Label::new(RichText::new(&o.obs).font(theme::regular(12.0)).color(p.secondary)).wrap());
                                }
                                ui.add_space(4.0);
                            }
                        }
                        "anotacoes" => {
                            for n in db::notas(c, k.cliente) {
                                kit::texto(ui, format!("{}{}", if n.autor.is_empty() { String::new() } else { format!("{}, ", n.autor) }, util::data_hora(n.criado)), 10.5, p.dim);
                                ui.add(egui::Label::new(RichText::new(&n.texto).font(theme::regular(12.5)).color(p.text)).wrap());
                                ui.add_space(5.0);
                            }
                        }
                        "agenda" => {
                            for a in db::agenda(c, k.cliente) {
                                ui.horizontal(|ui| {
                                    kit::texto(ui, &a.quando, 11.0, p.dim);
                                    kit::texto(ui, &a.titulo, 12.5, if a.feito { p.dim } else { p.text });
                                });
                            }
                        }
                        _ => {
                            for h in db::historico(c, k.cliente, 40) {
                                ui.horizontal(|ui| {
                                    kit::texto(ui, util::data_hora(h.criado), 10.5, p.dim);
                                    ui.add(egui::Label::new(RichText::new(&h.texto).font(theme::regular(12.0)).color(p.text)).wrap());
                                });
                            }
                        }
                    });
                    if aba == "anotacoes" || aba == "ocorrencias" {
                        ui.separator();
                        ui.horizontal(|ui| {
                            let dica = if aba == "anotacoes" { "Escrever anotação…" } else { "Nova ocorrência (motivo: Outro)…" };
                            let r = kit::entrada(ui, p, &mut self.funil.pop_texto, 270.0, dica);
                            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                            if (kit::botao_cor(ui, p, Some(Icon::Send), "", Some(p.accent), 28.0).clicked() || enter) && !self.funil.pop_texto.trim().is_empty() {
                                if aba == "anotacoes" {
                                    db::nova_nota(c, k.cliente, self.funil.pop_texto.trim(), &self.prefs.vendedor);
                                } else {
                                    db::nova_ocorrencia(c, k.cliente, "Outro", "Normal", self.funil.pop_texto.trim(), &self.prefs.vendedor);
                                }
                                self.funil.pop_texto.clear();
                                self.funil.recarregar = true;
                            }
                        });
                    }
                });
            if let Some(a) = nova_aba {
                self.funil.pop = Some((id, a));
            }
            if !aberto {
                self.funil.pop = None;
            }
        }
        // Adicionar cliente ao funil
        if let Some(etapa) = self.funil.novo {
            let mut aberto = true;
            let mut escolhido = None;
            egui::Window::new(RichText::new("Adicionar cliente ao funil").font(theme::semibold(13.0)))
                .id(egui::Id::new("cora-novo-cartao"))
                .open(&mut aberto)
                .collapsible(false)
                .resizable(false)
                .default_width(360.0)
                .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        kit::rotulo(ui, p, "Etapa:");
                        let nome = self.funil.etapas.iter().find(|e| e.id == etapa).map(|e| e.nome.clone()).unwrap_or_default();
                        egui::ComboBox::from_id_salt("cora-novo-etapa").selected_text(nome).show_ui(ui, |ui| {
                            for e in &self.funil.etapas {
                                if ui.selectable_label(e.id == etapa, &e.nome).clicked() {
                                    self.funil.novo = Some(e.id);
                                }
                            }
                        });
                    });
                    kit::entrada(ui, p, &mut self.funil.novo_busca, 340.0, "Buscar cliente por nome, código ou empresa");
                    let q = self.funil.novo_busca.trim().to_lowercase();
                    let ja: Vec<i64> = self.funil.cartoes.iter().map(|k| k.cliente).collect();
                    egui::ScrollArea::vertical().max_height(280.0).show(ui, |ui| {
                        for cl in self.funil.clientes.iter().filter(|cl| !ja.contains(&cl.id)).filter(|cl| q.is_empty() || format!("{} {} {}", cl.nome, cl.codigo, cl.empresa).to_lowercase().contains(&q)).take(60) {
                            let r = ui
                                .horizontal(|ui| {
                                    kit::avatar(ui, &cl.nome, 24.0, Some(self.prefs.cor_status(&cl.status)));
                                    ui.vertical(|ui| {
                                        ui.spacing_mut().item_spacing.y = 0.0;
                                        kit::forte(ui, &cl.nome, 12.5, p.text);
                                        kit::texto(ui, format!("{} {}", cl.codigo, cl.empresa), 11.0, p.secondary);
                                    });
                                })
                                .response
                                .interact(Sense::click())
                                .on_hover_cursor(egui::CursorIcon::PointingHand);
                            if r.clicked() {
                                escolhido = Some(cl.id);
                            }
                        }
                        if self.funil.clientes.is_empty() {
                            kit::texto(ui, "Ainda não há clientes. Abra uma conversa e o cliente é criado sozinho.", 12.0, p.dim);
                        }
                    });
                });
            if let Some(cl) = escolhido {
                db::mover_cartao(c, self.funil.atual, cl, self.funil.novo.unwrap_or(etapa));
                self.funil.novo = None;
                self.funil.novo_busca.clear();
                self.funil.recarregar = true;
            }
            if !aberto {
                self.funil.novo = None;
            }
        }
        // Valor e boleto de um cartão
        if let Some((id, mut valor, mut boleto, mut vence)) = self.funil.cartao_edit.clone() {
            let mut aberto = true;
            let mut salvar = false;
            let mut tirar = false;
            egui::Window::new(RichText::new("Cartão").font(theme::semibold(13.0)))
                .id(egui::Id::new("cora-edit-cartao"))
                .open(&mut aberto)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
                .show(ctx, |ui| {
                    kit::campo(ui, p, "Valor a cobrar (R$)", &mut valor, 260.0, "0,00");
                    kit::rotulo(ui, p, "Boleto");
                    ui.horizontal(|ui| {
                        for (v, nome) in [("", "Sem boleto"), ("aberto", "Em aberto"), ("vencido", "Vencido"), ("pago", "Pago")] {
                            if ui.selectable_label(boleto == v, nome).clicked() {
                                boleto = v.into();
                            }
                        }
                    });
                    kit::campo(ui, p, "Vencimento (DD/MM)", &mut vence, 260.0, "28/12");
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if kit::botao(ui, p, Some(Icon::Check), "Salvar", true).clicked() {
                            salvar = true;
                        }
                        if kit::botao(ui, p, Some(Icon::Trash), "Tirar do funil", false).clicked() {
                            tirar = true;
                        }
                    });
                });
            if salvar {
                db::atualizar_cartao(c, id, util::numero(&valor), &boleto, vence.trim());
                self.funil.cartao_edit = None;
                self.funil.recarregar = true;
            } else if tirar {
                db::remover_cartao(c, id);
                self.funil.cartao_edit = None;
                self.funil.recarregar = true;
            } else if aberto {
                self.funil.cartao_edit = Some((id, valor, boleto, vence));
            } else {
                self.funil.cartao_edit = None;
            }
        }
    }
}

enum AcaoCartao {
    Conversa,
    Pop(&'static str),
    Editar,
}

/// Dias de 1970 até o dia 1º do mês.
fn dias_ate(ano: i64, mes: i64) -> i64 {
    // Inverso do civil(): algoritmo de Howard Hinnant.
    let y = if mes <= 2 { ano - 1 } else { ano };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (mes + 9) % 12;
    let doy = (153 * mp + 2) / 5;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}
