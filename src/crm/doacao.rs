//! Doação para a QG Digital (o mesmo Pix do Pesquisa Receita e do Extrator:
//! gerado na hora pelo Worker do Asaas e confirmado sozinho), a abertura e a
//! tela de boas-vindas.

use std::time::Duration;

use egui::{Color32, CornerRadius, Frame, Margin, RichText, Sense, Stroke, vec2};
use rusqlite::Connection;
use serde_json::{Value, json};

use super::db;
use super::kit;
use super::util;
use super::{Crm, Evento, Pagina};
use crate::app::App;
use crate::model::Action;
use crate::settings::ThemeChoice;
use crate::theme::{self, Icon, Palette};

const URL_PIX: &str = "https://asaas-localinsta.qgdigital.workers.dev/gerar";
const URL_VERIFICAR: &str = "https://asaas-localinsta.qgdigital.workers.dev/verificar/";
const LINK_QG: &str = "https://felqgdigital.com.br/";
const MINIMO: f64 = 10.0;
const VALORES: [(f64, &str); 5] = [(10.0, "mínimo"), (20.0, "ajuda muito"), (50.0, "apoiador"), (100.0, "super apoio"), (200.0, "patrocinador")];

pub struct PixGerado {
    pub id: String,
    pub png: Vec<u8>,
    pub codigo: String,
    pub valor: f64,
}

#[derive(Default)]
pub struct Estado {
    valor: f64,
    outro: String,
    gerando: bool,
    pix: Option<PixGerado>,
    qr: Option<egui::TextureHandle>,
    desde: f64,
    ultima_checagem: f64,
    historico: Vec<Value>,
    lido: bool,
    // Boas-vindas
    passo: usize,
    nome: String,
    empresa: String,
    claro: bool,
}

impl Estado {
    pub fn receber_pix(&mut self, r: Result<PixGerado, String>, _ctx: &egui::Context) {
        self.gerando = false;
        if let Ok(p) = r {
            self.qr = None;
            self.pix = Some(p);
            self.desde = 0.0;
        }
    }

    pub fn confirmar(&mut self, c: &Connection, id: &str) {
        let mut h: Vec<Value> = db::config_ler(c, "doacoes").and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        if !h.iter().any(|x| x.get("id").and_then(Value::as_str) == Some(id)) {
            let valor = self.pix.as_ref().map_or(0.0, |p| p.valor);
            h.push(json!({"id": id, "valor": valor, "forma": "Pix", "data": util::agora()}));
            db::config_gravar(c, "doacoes", &Value::Array(h.clone()).to_string());
        }
        self.historico = h;
        self.pix = None;
        self.qr = None;
    }
}

impl Crm {
    pub fn doacao_quadro(&mut self, app: &mut App, ui: &mut egui::Ui) {
        let p = app.palette;
        let ctx = ui.ctx().clone();
        if self.doacao.valor == 0.0 {
            self.doacao.valor = 20.0;
        }
        if !self.doacao.lido {
            if let Some(c) = &self.db {
                self.doacao.historico = db::config_ler(c, "doacoes").and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
            }
            self.doacao.lido = true;
        }
        let logo = self.logo(&ctx);
        egui::ScrollArea::vertical().id_salt("cora-doar").auto_shrink([false, false]).show(ui, |ui| {
            Frame::new().inner_margin(Margin { left: 32, right: 32, top: 22, bottom: 22 }).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 14.0;
                // Faixa azul
                Frame::new().fill(Color32::from_rgb(0x0d, 0x1b, 0x3e)).stroke(Stroke::new(1.0, Color32::from_rgb(0x22, 0x39, 0x6e))).corner_radius(CornerRadius::same(8)).inner_margin(Margin::symmetric(24, 20)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.add(egui::Image::new(&logo).fit_to_exact_size(vec2(84.0, 84.0)).corner_radius(12));
                        ui.add_space(14.0);
                        ui.vertical(|ui| {
                            ui.label(RichText::new("O CORA CRM é gratuito. Quer ajudar?").font(theme::bold(22.0)).color(Color32::WHITE));
                            ui.add(
                                egui::Label::new(
                                    RichText::new("Se ele te ajuda a vender, você pode apoiar com uma doação. Ela paga os servidores, a manutenção e os próximos aplicativos da QG Digital. O código continua aberto para todo mundo.")
                                        .font(theme::regular(13.5))
                                        .color(Color32::from_rgb(0xd3, 0xdc, 0xee)),
                                )
                                .wrap(),
                            );
                        });
                    });
                });
                kit::bloco(ui, &p, "Escolha um valor", "pagamento único", |ui| {
                    let w = (ui.available_width() - 4.0 * 10.0) / 5.0;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        for (v, rot) in VALORES {
                            let ligado = (self.doacao.valor - v).abs() < 0.01 && self.doacao.outro.is_empty();
                            let (r, resp) = ui.allocate_exact_size(vec2(w, 62.0), Sense::click());
                            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                            let fundo = if ligado { util::misturar(p.panel, p.accent, 0.16) } else { kit::campo_fundo(&p) };
                            ui.painter().rect(r, CornerRadius::same(6), fundo, Stroke::new(if ligado { 2.0 } else { 1.0 }, if ligado { p.accent } else { p.outline }), egui::StrokeKind::Inside);
                            ui.painter().text(r.min + vec2(14.0, 22.0), egui::Align2::LEFT_CENTER, format!("R$ {}", v as i64), theme::bold(20.0), if ligado { p.accent } else { p.text });
                            ui.painter().text(r.min + vec2(14.0, 44.0), egui::Align2::LEFT_CENTER, rot, theme::regular(12.0), p.secondary);
                            if resp.clicked() {
                                self.doacao.valor = v;
                                self.doacao.outro.clear();
                            }
                        }
                    });
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        kit::texto(ui, "Outro valor, a partir de R$ 10", 12.0, p.secondary);
                        if kit::entrada(ui, &p, &mut self.doacao.outro, 130.0, "Ex.: 35").changed() {
                            let v = util::numero(&self.doacao.outro);
                            self.doacao.valor = if v > 0.0 { v } else { 20.0 };
                        }
                        if !self.doacao.outro.is_empty() && self.doacao.valor < MINIMO {
                            kit::texto(ui, "O mínimo é R$ 10,00", 12.0, p.danger);
                        }
                    });
                    ui.add_space(10.0);
                    ui.painter().hline(ui.max_rect().x_range(), ui.cursor().top(), Stroke::new(1.0, kit::linha_fina(&p)));
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            kit::texto(ui, "Sua doação", 12.0, p.secondary);
                            ui.label(RichText::new(util::brl(self.doacao.valor)).font(theme::bold(24.0)).color(p.text));
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if kit::botao_cor(ui, &p, Some(Icon::ExternalLink), "Doar com cartão", Some(Color32::from_rgb(0x1d, 0x4e, 0xd8)), 160.0).on_hover_text("Abre a página da QG Digital").clicked() {
                                let _ = open::that(LINK_QG);
                            }
                            let rot = if self.doacao.gerando { "Gerando o Pix…" } else { "Doar com Pix" };
                            if kit::botao_cor(ui, &p, Some(Icon::QrCode), rot, Some(p.accent), 150.0).clicked() && !self.doacao.gerando {
                                if self.doacao.valor < MINIMO {
                                    self.dizer("O valor mínimo da doação é R$ 10,00.", true, &ctx);
                                } else {
                                    self.doacao.gerando = true;
                                    gerar_pix(self.caixa.clone(), self.doacao.valor, ctx.clone());
                                }
                            }
                        });
                    });
                });
                // Pix gerado
                if self.doacao.pix.is_some() {
                    self.quadro_pix(ui, &p, &ctx);
                }
                if !self.doacao.historico.is_empty() {
                    kit::bloco(ui, &p, "Suas doações. Obrigado!", "", |ui| {
                        kit::cabeca_tabela(ui, &p, &[("Data", 180.0), ("Valor", 140.0), ("Forma", 120.0), ("Situação", 120.0)]);
                        for h in self.doacao.historico.iter().rev() {
                            ui.horizontal(|ui| {
                                ui.add_space(8.0);
                                kit::celula(ui, &p, util::data_hora(h.get("data").and_then(Value::as_i64).unwrap_or(0)), 172.0, false, None);
                                kit::celula(ui, &p, util::brl(h.get("valor").and_then(Value::as_f64).unwrap_or(0.0)), 140.0, false, None);
                                kit::celula(ui, &p, h.get("forma").and_then(Value::as_str).unwrap_or("Pix"), 120.0, false, None);
                                kit::tag(ui, &p, "Confirmada", Some(self.prefs.cor_a));
                            });
                        }
                    });
                }
                ui.horizontal(|ui| {
                    ui.add(egui::Image::new(&logo).fit_to_exact_size(vec2(28.0, 28.0)).corner_radius(6));
                    kit::texto(ui, "Feito pela", 12.5, p.secondary);
                    kit::forte(ui, "QG Digital.", 12.5, p.text);
                    if ui.link(RichText::new("felqgdigital.com.br").font(theme::regular(12.5)).color(p.accent)).clicked() {
                        let _ = open::that(LINK_QG);
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        kit::texto(ui, "O Pix é gerado na hora e confirmado sozinho.", 12.0, p.dim);
                    });
                });
            });
        });
    }

    fn quadro_pix(&mut self, ui: &mut egui::Ui, p: &Palette, ctx: &egui::Context) {
        let agora = ctx.input(|i| i.time);
        if self.doacao.desde == 0.0 {
            self.doacao.desde = agora;
            self.doacao.ultima_checagem = agora;
        }
        let restante = 600.0 - (agora - self.doacao.desde);
        if restante <= 0.0 {
            self.doacao.pix = None;
            self.dizer("O Pix expirou. Gere outro se quiser.", true, ctx);
            return;
        }
        if agora - self.doacao.ultima_checagem > 6.0
            && let Some(px) = &self.doacao.pix
        {
            self.doacao.ultima_checagem = agora;
            verificar_pix(self.caixa.clone(), px.id.clone(), ctx.clone());
        }
        ctx.request_repaint_after(Duration::from_secs(1));
        if self.doacao.qr.is_none()
            && let Some(px) = &self.doacao.pix
            && let Ok(img) = image::load_from_memory(&px.png)
        {
            let img = img.to_rgba8();
            let cor = egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
            self.doacao.qr = Some(ctx.load_texture("cora-pix", cor, egui::TextureOptions::NEAREST));
        }
        let Some(px) = &self.doacao.pix else { return };
        let codigo = px.codigo.clone();
        let valor = px.valor;
        let qr = self.doacao.qr.clone();
        kit::bloco(ui, p, "Doação via Pix", &format!("expira em {:02}:{:02}", restante as i64 / 60, restante as i64 % 60), |ui| {
            ui.horizontal(|ui| {
                Frame::new().fill(Color32::WHITE).corner_radius(CornerRadius::same(6)).inner_margin(Margin::same(8)).show(ui, |ui| {
                    if let Some(t) = &qr {
                        ui.add(egui::Image::new(t).fit_to_exact_size(vec2(180.0, 180.0)));
                    }
                });
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    ui.label(RichText::new(util::brl(valor)).font(theme::bold(22.0)).color(p.text));
                    kit::texto(ui, "Aponte a câmera do app do banco ou copie o código.", 12.5, p.secondary);
                    kit::texto(ui, "Aguardando o pagamento… a confirmação é automática.", 12.0, p.dim);
                    ui.add_space(6.0);
                    let mut c = codigo.clone();
                    ui.add(egui::TextEdit::singleline(&mut c).desired_width(420.0).font(theme::regular(11.0)));
                    if kit::botao(ui, p, Some(Icon::Copy), "Copiar código Pix", true).clicked() {
                        ui.ctx().copy_text(codigo.clone());
                        self.aviso = Some(("Código Pix copiado.".into(), false, agora));
                    }
                });
            });
        });
    }

    /// A abertura (logo nos primeiros instantes) e as boas-vindas.
    pub fn sobreposicao_quadro(&mut self, app: &mut App, ctx: &egui::Context) {
        let agora = ctx.input(|i| i.time);
        let inicio = *self.inicio.get_or_insert(agora);
        let logo = self.logo(ctx);
        // Abertura: 1,6 s, some aos poucos.
        let t = agora - inicio;
        if t < 2.0 {
            let alfa = if t < 1.6 { 1.0 } else { (1.0 - (t - 1.6) / 0.4) as f32 };
            ctx.request_repaint();
            let tela = ctx.content_rect();
            egui::Area::new(egui::Id::new("cora-abertura")).order(egui::Order::Foreground).fixed_pos(tela.min).show(ctx, |ui| {
                let fundo = Color32::from_rgb(0x0d, 0x1b, 0x3e).gamma_multiply(alfa);
                let (r, _) = ui.allocate_exact_size(tela.size(), Sense::click());
                ui.painter().rect_filled(r, 0.0, fundo);
                let c = r.center() - vec2(0.0, 50.0);
                let lr = egui::Rect::from_center_size(c, vec2(120.0, 120.0));
                egui::Image::new(&logo).corner_radius(28).tint(Color32::WHITE.gamma_multiply(alfa)).paint_at(ui, lr);
                let branco = Color32::WHITE.gamma_multiply(alfa);
                ui.painter().text(c + vec2(-6.0, 100.0), egui::Align2::RIGHT_CENTER, "CORA", theme::bold(38.0), branco);
                ui.painter().text(c + vec2(6.0, 100.0), egui::Align2::LEFT_CENTER, "CRM", theme::regular(38.0), Color32::from_rgb(0xfa, 0x87, 0x00).gamma_multiply(alfa));
                ui.painter().text(c + vec2(0.0, 132.0), egui::Align2::CENTER_CENTER, "Atendimento e vendas pelo WhatsApp", theme::regular(14.0), Color32::from_rgb(0x9f, 0xb0, 0xd0).gamma_multiply(alfa));
                let barra = egui::Rect::from_center_size(c + vec2(0.0, 166.0), vec2(220.0, 3.0));
                ui.painter().rect_filled(barra, 0.0, Color32::from_rgb(0x22, 0x39, 0x6e).gamma_multiply(alfa));
                let progresso = (t / 1.6).min(1.0) as f32;
                ui.painter().rect_filled(egui::Rect::from_min_size(barra.min, vec2(220.0 * progresso, 3.0)), 0.0, Color32::from_rgb(0xfa, 0x87, 0x00).gamma_multiply(alfa));
                ui.painter().text(r.center_bottom() - vec2(0.0, 22.0), egui::Align2::CENTER_CENTER, "Versão 1.0, QG Digital", theme::regular(11.5), Color32::from_rgb(0x56, 0x66, 0x8e).gamma_multiply(alfa));
            });
            return;
        }
        if !self.boas_vindas {
            return;
        }
        let p = app.palette;
        if self.doacao.nome.is_empty() && self.doacao.passo == 0 {
            self.doacao.nome = self.prefs.vendedor.clone();
            self.doacao.empresa = self.prefs.empresa.clone();
        }
        let tela = ctx.content_rect();
        egui::Area::new(egui::Id::new("cora-boas-vindas")).order(egui::Order::Foreground).fixed_pos(tela.min).show(ctx, |ui| {
            let (r, _) = ui.allocate_exact_size(tela.size(), Sense::click());
            ui.painter().rect_filled(r, 0.0, p.chat);
            let esquerda = egui::Rect::from_min_size(r.min, vec2(440.0_f32.min(r.width() * 0.4), r.height()));
            ui.painter().rect_filled(esquerda, 0.0, Color32::from_rgb(0x0d, 0x1b, 0x3e));
            let mut ui_e = ui.new_child(egui::UiBuilder::new().max_rect(esquerda.shrink2(vec2(40.0, 44.0))));
            ui_e.add(egui::Image::new(&logo).fit_to_exact_size(vec2(64.0, 64.0)).corner_radius(15));
            ui_e.add_space(24.0);
            ui_e.label(RichText::new("Bem-vindo ao CORA CRM").font(theme::bold(30.0)).color(Color32::WHITE));
            ui_e.add_space(8.0);
            ui_e.add(egui::Label::new(RichText::new("Seu WhatsApp no computador com um CRM de vendas do lado de cada conversa. Tudo fica no seu PC.").font(theme::regular(14.0)).color(Color32::from_rgb(0xc8, 0xd2, 0xe8))).wrap());
            ui_e.add_space(20.0);
            for (i, t) in ["Cada conversa vira um cliente, com status, CNPJs e códigos.", "O Funil mostra vendas, pós-venda e cobrança em quadros.", "Pedidos em PDF vão direto na conversa.", "Relatórios saem para o Excel e o Power BI."].iter().enumerate() {
                ui_e.horizontal(|ui| {
                    ui.label(RichText::new(format!("{}", i + 1)).font(theme::bold(13.0)).color(Color32::from_rgb(0xfa, 0x87, 0x00)));
                    ui.add(egui::Label::new(RichText::new(*t).font(theme::regular(13.0)).color(Color32::from_rgb(0xd5, 0xdc, 0xec))).wrap());
                });
                ui_e.add_space(4.0);
            }
            let rodape = egui::Rect::from_min_max(egui::pos2(esquerda.left() + 40.0, esquerda.bottom() - 100.0), egui::pos2(esquerda.right() - 40.0, esquerda.bottom() - 30.0));
            let mut ui_r = ui.new_child(egui::UiBuilder::new().max_rect(rodape));
            ui_r.painter().hline(rodape.x_range(), rodape.top(), Stroke::new(1.0, Color32::from_rgb(0x22, 0x39, 0x6e)));
            ui_r.add_space(14.0);
            ui_r.horizontal(|ui| {
                theme::icon(ui, Icon::Heart, 20.0, Color32::from_rgb(0xff, 0x9a, 0x22));
                ui.add(egui::Label::new(RichText::new("É gratuito e de código aberto. Se ajudar nas suas vendas, apoie a QG Digital pelo botão Doar, acima da engrenagem.").font(theme::regular(12.5)).color(Color32::from_rgb(0xc8, 0xd2, 0xe8))).wrap());
            });
            // Lado direito: o formulário.
            let direita = egui::Rect::from_min_max(egui::pos2(esquerda.right() + 56.0, r.top() + 44.0), egui::pos2(r.right() - 56.0, r.bottom() - 40.0));
            let mut ui_d = ui.new_child(egui::UiBuilder::new().max_rect(direita));
            ui_d.set_max_width(640.0);
            let w = ui_d.available_width().min(640.0);
            kit::texto(&mut ui_d, "Antes de começar", 12.5, p.secondary);
            ui_d.label(RichText::new("Como você quer trabalhar?").font(theme::bold(22.0)).color(p.text));
            kit::texto(&mut ui_d, "Dá para mudar tudo depois em Personalizar.", 12.5, p.secondary);
            ui_d.add_space(20.0);
            ui_d.horizontal(|ui| {
                let bw = (w - 12.0) / 2.0;
                for (claro, nome, dica) in [(false, "Modo escuro", "Azul QG, o padrão"), (true, "Modo claro", "Fundo branco suave")] {
                    let (cr, resp) = ui.allocate_exact_size(vec2(bw, 120.0), Sense::click());
                    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                    let ligado = self.doacao.claro == claro;
                    ui.painter().rect(cr, CornerRadius::same(6), p.panel, Stroke::new(if ligado { 2.0 } else { 1.0 }, if ligado { p.accent } else { p.outline }), egui::StrokeKind::Inside);
                    let mini = egui::Rect::from_min_size(cr.min + vec2(8.0, 8.0), vec2(cr.width() - 16.0, 70.0));
                    let (f1, f2, f3) = if claro {
                        (Color32::from_rgb(0xee, 0xf2, 0xf8), Color32::WHITE, Color32::WHITE)
                    } else {
                        (Color32::from_rgb(0x0d, 0x1b, 0x3e), Color32::from_rgb(0x0a, 0x14, 0x31), Color32::from_rgb(0x0f, 0x1f, 0x47))
                    };
                    ui.painter().rect_filled(mini, CornerRadius::same(3), f1);
                    ui.painter().rect_filled(egui::Rect::from_min_size(mini.min + vec2(4.0, 4.0), vec2(14.0, 62.0)), 2.0, Color32::from_rgb(0x0b, 0x17, 0x33));
                    ui.painter().rect_filled(egui::Rect::from_min_size(mini.min + vec2(22.0, 4.0), vec2(mini.width() - 70.0, 62.0)), 2.0, f2);
                    ui.painter().rect_filled(egui::Rect::from_min_size(mini.min + vec2(22.0, 4.0), vec2(3.0, 62.0)), 0.0, Color32::from_rgb(0x34, 0xc7, 0x7b));
                    ui.painter().rect_filled(egui::Rect::from_min_size(egui::pos2(mini.right() - 44.0, mini.top() + 4.0), vec2(40.0, 62.0)), 2.0, f3);
                    ui.painter().rect_filled(egui::Rect::from_min_size(egui::pos2(mini.right() - 44.0, mini.top() + 4.0), vec2(40.0, 3.0)), 0.0, Color32::from_rgb(0x34, 0xc7, 0x7b));
                    ui.painter().text(cr.min + vec2(10.0, 92.0), egui::Align2::LEFT_CENTER, nome, theme::semibold(13.0), p.text);
                    ui.painter().text(cr.min + vec2(10.0, 108.0), egui::Align2::LEFT_CENTER, dica, theme::regular(11.5), p.secondary);
                    if resp.clicked() {
                        self.doacao.claro = claro;
                        app.actions.push(Action::SetTheme(if claro { ThemeChoice::Light } else { ThemeChoice::Dark }));
                    }
                }
            });
            ui_d.add_space(18.0);
            kit::campo(&mut ui_d, &p, "Seu nome de vendedor", &mut self.doacao.nome, w, "Felipe");
            ui_d.add_space(6.0);
            kit::campo(&mut ui_d, &p, "Nome da empresa no pedido em PDF", &mut self.doacao.empresa, w, "WRS Exaustão e Climatização");
            ui_d.add_space(6.0);
            kit::rotulo(&mut ui_d, &p, "Funil inicial");
            kit::texto(&mut ui_d, "Vendas: Novo, Em contato, Orçamento, Negociação, Ganho. Também Pós-venda, Cobrança e Perdido. Tudo editável.", 12.5, p.text);
            ui_d.add_space(22.0);
            ui_d.horizontal(|ui| {
                if kit::botao_largo(ui, &p, Some(Icon::Check), "Começar", true, 160.0).clicked() {
                    self.prefs.vendedor = self.doacao.nome.trim().to_string();
                    self.prefs.empresa = self.doacao.empresa.trim().to_string();
                    if !self.doacao.claro {
                        app.actions.push(Action::SetTheme(ThemeChoice::Dark));
                    }
                    if let Some(c) = &self.db {
                        self.prefs.gravar(c);
                        db::config_gravar(c, "boas_vindas", "1");
                    }
                    self.boas_vindas = false;
                }
                if kit::botao(ui, &p, None, "Pular", false).clicked() {
                    if let Some(c) = &self.db {
                        db::config_gravar(c, "boas_vindas", "1");
                    }
                    self.boas_vindas = false;
                }
                if kit::botao(ui, &p, Some(Icon::Heart), "Ver como apoiar", false).clicked() {
                    if let Some(c) = &self.db {
                        db::config_gravar(c, "boas_vindas", "1");
                    }
                    self.boas_vindas = false;
                    self.pagina = Pagina::Doar;
                }
            });
        });
    }
}

fn gerar_pix(caixa: super::Caixa, valor: f64, ctx: egui::Context) {
    std::thread::spawn(move || {
        let r = (|| -> Result<PixGerado, String> {
            let cli = reqwest::blocking::Client::builder().timeout(Duration::from_secs(25)).user_agent("CORA-CRM/1.0").build().map_err(|e| e.to_string())?;
            let corpo = json!({
                "transaction_amount": (valor * 100.0).round() / 100.0,
                "description": "Doacao_QG_Digital_CORA_CRM",
                "email": format!("doacao_{:08x}@localinsta.com", util::agora() as u64 ^ 0x5a5a_5a5a),
            });
            let resp = cli
                .post(URL_PIX)
                .header("Content-Type", "application/json")
                .body(corpo.to_string())
                .send()
                .map_err(|_| "Sem conexão com o servidor de pagamento.".to_string())?;
            let ok = resp.status().is_success();
            let v: Value = serde_json::from_str(&resp.text().unwrap_or_default()).unwrap_or(Value::Null);
            let t = v.pointer("/point_of_interaction/transaction_data").cloned().unwrap_or(Value::Null);
            let b64 = t.get("qr_code_base64").and_then(Value::as_str).unwrap_or("");
            let id = v.get("id").map(|x| x.as_str().map(String::from).unwrap_or_else(|| x.to_string())).unwrap_or_default();
            if !ok || b64.is_empty() || id.is_empty() {
                return Err(v.get("message").or_else(|| v.get("error")).and_then(Value::as_str).unwrap_or("Não foi possível gerar o Pix.").to_string());
            }
            use base64::Engine as _;
            let png = base64::engine::general_purpose::STANDARD.decode(b64).map_err(|e| e.to_string())?;
            Ok(PixGerado { id, png, codigo: t.get("qr_code").and_then(Value::as_str).unwrap_or("").to_string(), valor })
        })();
        if let Ok(mut v) = caixa.lock() {
            if let Err(e) = &r {
                v.push(Evento::Aviso(e.clone(), true));
            }
            v.push(Evento::Pix(r));
        }
        ctx.request_repaint();
    });
}

fn verificar_pix(caixa: super::Caixa, id: String, ctx: egui::Context) {
    std::thread::spawn(move || {
        let Ok(cli) = reqwest::blocking::Client::builder().timeout(Duration::from_secs(15)).build() else { return };
        let Ok(resp) = cli.get(format!("{URL_VERIFICAR}{id}")).send() else { return };
        let v: Value = serde_json::from_str(&resp.text().unwrap_or_default()).unwrap_or(Value::Null);
        if v.get("status").and_then(Value::as_str) == Some("approved") {
            if let Ok(mut c) = caixa.lock() {
                c.push(Evento::PixPago(id));
            }
            ctx.request_repaint();
        }
    });
}
