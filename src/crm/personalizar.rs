//! Personalizar o CORA CRM: modo claro/escuro/paleta própria (inclusive as
//! cores de Ativo, Inativo e Bloqueado), botões, campos, abas, motivos de
//! ocorrência e seus dados (vendedor e empresa do PDF).

use egui::{Color32, CornerRadius, Frame, Margin, RichText, Sense, Stroke, vec2};

use super::kit;
use super::util;
use super::{Botao, Campo, Crm, Pagina};
use crate::app::App;
use crate::model::Action;
use crate::settings::ThemeChoice;
use crate::theme::{self, Icon, Palette};

/// As cores da interface que dá para trocar, com a chave do arquivo de tema.
const CORES: [(&str, &str); 10] = [
    ("chat", "Fundo da conversa"),
    ("window", "Fundo da janela"),
    ("panel", "Lista e painéis"),
    ("surface", "Campos e botões"),
    ("outline", "Linhas"),
    ("text", "Texto"),
    ("secondary", "Texto secundário"),
    ("accent", "Destaque"),
    ("bubble_out", "Mensagem enviada"),
    ("bubble_in", "Mensagem recebida"),
];

pub const ARQUIVO_TEMA: &str = "CORA personalizado.json";

#[derive(Default)]
pub struct Estado {
    pub recarregar: bool,
    pub aba: usize,
    rascunho: Vec<(String, Color32)>,
    base_escura: bool,
    novo_botao: String,
    novo_motivo: String,
    novo_campo: String,
}

fn cor_da_paleta(p: &Palette, k: &str) -> Color32 {
    match k {
        "chat" => p.chat,
        "window" => p.window,
        "panel" => p.panel,
        "surface" => p.surface,
        "outline" => p.outline,
        "text" => p.text,
        "secondary" => p.secondary,
        "accent" => p.accent,
        "bubble_out" => p.bubble_out,
        _ => p.bubble_in,
    }
}

impl Crm {
    pub fn personalizar_quadro(&mut self, app: &mut App, ui: &mut egui::Ui) {
        let p = app.palette;
        if self.personalizar.recarregar || self.personalizar.rascunho.is_empty() {
            self.personalizar.rascunho = CORES.iter().map(|(k, _)| (k.to_string(), cor_da_paleta(&p, k))).collect();
            self.personalizar.base_escura = p.dark;
            self.personalizar.recarregar = false;
        }
        kit::cabecalho(ui, &p, Icon::Settings, "Personalizar o CORA CRM", |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for (i, nome) in ["Cores e modo", "Campos e botões", "Seus dados"].iter().enumerate() {
                let ligado = self.personalizar.aba == i;
                if ui
                    .add(
                        egui::Button::new(RichText::new(*nome).font(if ligado { theme::semibold(12.0) } else { theme::medium(12.0) }).color(if ligado { util::sobre(p.accent) } else { p.secondary }))
                            .fill(if ligado { p.accent } else { Color32::TRANSPARENT })
                            .stroke(Stroke::new(1.0, p.outline))
                            .corner_radius(CornerRadius::ZERO)
                            .min_size(vec2(0.0, 26.0)),
                    )
                    .clicked()
                {
                    self.personalizar.aba = i;
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if kit::botao(ui, &p, Some(Icon::ArrowLeft), "Voltar às conversas", false).clicked() {
                    self.pagina = Pagina::Nenhuma;
                }
            });
        });
        egui::ScrollArea::vertical().id_salt("cora-pers").auto_shrink([false, false]).show(ui, |ui| {
            Frame::new().inner_margin(Margin { left: 22, right: 22, top: 16, bottom: 22 }).show(ui, |ui| {
                ui.set_max_width(1100.0);
                match self.personalizar.aba {
                    0 => self.aba_cores(app, ui, &p),
                    1 => self.aba_campos(ui, &p),
                    _ => self.aba_dados(ui, &p),
                }
            });
        });
        self.aviso_quadro(ui.ctx(), &p);
    }

    fn aba_cores(&mut self, app: &mut App, ui: &mut egui::Ui, p: &Palette) {
        kit::forte(ui, "Cores e modo", 18.0, p.text);
        kit::texto(ui, "Escolha um modo pronto ou monte a sua paleta. Clique num quadrado para trocar a cor.", 12.5, p.secondary);
        ui.add_space(10.0);
        let personalizado = app.settings.custom_theme.as_deref() == Some(ARQUIVO_TEMA);
        let atual = if personalizado {
            2
        } else if app.settings.custom_theme.is_none() && app.settings.theme == ThemeChoice::Light {
            1
        } else if app.settings.custom_theme.is_none() && app.settings.theme == ThemeChoice::Dark {
            0
        } else {
            3
        };
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let w = (ui.available_width() - 16.0) / 3.0;
            for (i, (nome, dica, fundo, ponto)) in [
                ("Escuro", "Azul QG, o padrão", Color32::from_rgb(0x0d, 0x1b, 0x3e), Color32::from_rgb(0xfa, 0x87, 0x00)),
                ("Claro", "Fundo branco suave", Color32::from_rgb(0xee, 0xf2, 0xf8), Color32::from_rgb(0x0d, 0x1b, 0x3e)),
                ("Personalizado", "A sua paleta", self.personalizar.rascunho.iter().find(|c| c.0 == "panel").map_or(p.panel, |c| c.1), self.personalizar.rascunho.iter().find(|c| c.0 == "accent").map_or(p.accent, |c| c.1)),
            ]
            .into_iter()
            .enumerate()
            {
                let (r, resp) = ui.allocate_exact_size(vec2(w, 56.0), Sense::click());
                let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                let ligado = atual == i;
                ui.painter().rect(r, CornerRadius::same(6), p.panel, Stroke::new(if ligado { 2.0 } else { 1.0 }, if ligado { p.accent } else { p.outline }), egui::StrokeKind::Inside);
                let mini = egui::Rect::from_min_size(r.min + vec2(10.0, 12.0), vec2(48.0, 32.0));
                ui.painter().rect(mini, CornerRadius::same(4), fundo, Stroke::new(1.0, p.outline), egui::StrokeKind::Inside);
                ui.painter().rect_filled(egui::Rect::from_min_size(mini.right_bottom() - vec2(16.0, 16.0), vec2(12.0, 12.0)), CornerRadius::same(2), ponto);
                ui.painter().text(r.min + vec2(70.0, 18.0), egui::Align2::LEFT_CENTER, nome, theme::semibold(13.0), p.text);
                ui.painter().text(r.min + vec2(70.0, 37.0), egui::Align2::LEFT_CENTER, dica, theme::regular(11.5), p.secondary);
                if ligado {
                    theme::paint_icon(ui, Icon::CircleCheck, egui::Rect::from_center_size(egui::pos2(r.right() - 18.0, r.center().y), egui::Vec2::splat(18.0)), 18.0, p.accent);
                }
                if resp.clicked() {
                    match i {
                        0 => app.actions.push(Action::SetTheme(ThemeChoice::Dark)),
                        1 => app.actions.push(Action::SetTheme(ThemeChoice::Light)),
                        _ => self.aplicar_paleta(app, ui.ctx()),
                    }
                }
            }
        });
        ui.add_space(14.0);
        let rascunho = &mut self.personalizar.rascunho;
        kit::bloco(ui, p, "Interface", "10 cores, base escura ou clara", |ui| {
            ui.horizontal(|ui| {
                kit::rotulo(ui, p, "Base:");
                let mut escura = self.personalizar.base_escura;
                if ui.radio_value(&mut escura, true, "Escura").clicked() | ui.radio_value(&mut escura, false, "Clara").clicked() {
                    self.personalizar.base_escura = escura;
                    let base = if escura { Palette::dark() } else { Palette::light() };
                    for (k, c) in rascunho.iter_mut() {
                        *c = cor_da_paleta(&base, k);
                    }
                }
            });
            ui.add_space(6.0);
            grade_cores(ui, p, rascunho.iter_mut().map(|(k, c)| (CORES.iter().find(|x| x.0 == k).map_or("", |x| x.1), c)).collect());
        });
        ui.add_space(10.0);
        let mut cores_status = [
            ("Ativo", self.prefs.cor_a),
            ("Inativo", self.prefs.cor_i),
            ("Bloqueado", self.prefs.cor_b),
            ("Grupo", self.prefs.cor_g),
        ];
        let antes = cores_status;
        kit::bloco(ui, p, "Status do cliente", "pintam a conversa, o painel, a lista e os cartões", |ui| {
            grade_cores(ui, p, cores_status.iter_mut().map(|(n, c)| (*n, c)).collect());
        });
        if cores_status.iter().zip(antes.iter()).any(|(a, b)| a.1 != b.1) {
            self.prefs.cor_a = cores_status[0].1;
            self.prefs.cor_i = cores_status[1].1;
            self.prefs.cor_b = cores_status[2].1;
            self.prefs.cor_g = cores_status[3].1;
            if let Some(c) = &self.db {
                self.prefs.gravar(c);
            }
        }
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if kit::botao(ui, p, Some(Icon::RotateLeft), "Voltar ao padrão QG", false).clicked() {
                self.prefs.cor_a = Color32::from_rgb(0x34, 0xc7, 0x7b);
                self.prefs.cor_i = Color32::from_rgb(0xf2, 0xb7, 0x05);
                self.prefs.cor_b = Color32::from_rgb(0xef, 0x4b, 0x4b);
                self.prefs.cor_g = Color32::from_rgb(0x6d, 0x7f, 0xa6);
                if let Some(c) = &self.db {
                    self.prefs.gravar(c);
                }
                let base = Palette::dark();
                for (k, c) in self.personalizar.rascunho.iter_mut() {
                    *c = cor_da_paleta(&base, k);
                }
                self.personalizar.base_escura = true;
                app.actions.push(Action::SetTheme(ThemeChoice::Dark));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if kit::botao(ui, p, Some(Icon::Check), "Aplicar minha paleta", true).clicked() {
                    self.aplicar_paleta(app, ui.ctx());
                }
            });
        });
    }

    /// Grava a paleta como tema do app e liga.
    fn aplicar_paleta(&mut self, app: &mut App, ctx: &egui::Context) {
        let mut cores = serde_json::Map::new();
        let pegar = |k: &str| self.personalizar.rascunho.iter().find(|c| c.0 == k).map(|c| c.1);
        for (k, c) in &self.personalizar.rascunho {
            cores.insert(k.clone(), serde_json::Value::from(util::hex(*c)));
        }
        if let (Some(s), Some(t)) = (pegar("surface"), pegar("text")) {
            cores.insert("surface_hover".into(), util::hex(util::misturar(s, t, 0.08)).into());
            cores.insert("surface_active".into(), util::hex(util::misturar(s, t, 0.16)).into());
        }
        if let (Some(t), Some(a)) = (pegar("secondary"), pegar("accent")) {
            cores.insert("dim".into(), util::hex(t).into());
            cores.insert("accent_hover".into(), util::hex(util::misturar(a, Color32::WHITE, 0.2)).into());
            cores.insert("on_accent".into(), util::hex(util::sobre(a)).into());
            cores.insert("link".into(), util::hex(a).into());
        }
        let json = serde_json::json!({ "base": if self.personalizar.base_escura { "dark" } else { "light" }, "colors": cores });
        let pasta = app.dirs.config.join("themes");
        let _ = std::fs::create_dir_all(&pasta);
        match std::fs::write(pasta.join(ARQUIVO_TEMA), serde_json::to_string_pretty(&json).unwrap_or_default()) {
            Ok(()) => {
                match fastframe_theme::parse_palette::<Palette>(&json.to_string()) {
                    Ok(paleta) => {
                        app.settings.custom_theme_cache = Some(theme::CustomTheme { filename: ARQUIVO_TEMA.into(), palette: paleta });
                        app.settings.custom_theme = Some(ARQUIVO_TEMA.into());
                        app.load_custom_themes();
                        app.crm_tema_mudou();
                        self.dizer("Paleta aplicada.", false, ctx);
                    }
                    Err(e) => self.dizer(format!("Paleta inválida: {e}"), true, ctx),
                }
            }
            Err(e) => self.dizer(format!("Não consegui gravar a paleta: {e}"), true, ctx),
        }
    }

    fn aba_campos(&mut self, ui: &mut egui::Ui, p: &Palette) {
        kit::forte(ui, "Campos e botões do cliente", 18.0, p.text);
        kit::texto(ui, "Escolha o que aparece no painel do CRM e nos cartões do funil. As setas mudam a ordem.", 12.5, p.secondary);
        ui.add_space(10.0);
        let mut mudou = false;
        let largura = ui.available_width();
        ui.horizontal_top(|ui| {
            let w1 = (largura - 14.0) * 0.52;
            let w2 = largura - 14.0 - w1;
            ui.vertical(|ui| {
                ui.set_width(w1);
                // Botões
                kit::bloco(ui, p, "Botões do painel", "aparecem acima das abas", |ui| {
                    let col = [40.0, 150.0, w1 - 40.0 - 150.0 - 70.0 - 70.0 - 60.0, 70.0, 70.0];
                    kit::cabeca_tabela(ui, p, &[("", col[0]), ("Botão", col[1]), ("O que guarda", col[2]), ("No painel", col[3]), ("No cartão", col[4])]);
                    let mut subir = None;
                    let mut tirar = None;
                    let n = self.prefs.botoes.len();
                    for (i, b) in self.prefs.botoes.iter_mut().enumerate() {
                        ui.horizontal(|ui| {
                            ui.allocate_ui(vec2(col[0], 24.0), |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 0.0;
                                    if i > 0 && kit::icone(ui, p, Icon::ChevronUp, "Subir", None).clicked() {
                                        subir = Some(i);
                                    }
                                });
                            });
                            let sistema = ["ocorrencias", "anotacoes", "historico", "agenda"].contains(&b.id.as_str());
                            if sistema {
                                kit::celula(ui, p, &b.nome, col[1], true, None);
                            } else {
                                mudou |= ui.add(egui::TextEdit::singleline(&mut b.nome).desired_width(col[1] - 20.0).font(theme::semibold(12.0))).changed();
                            }
                            let desc = match b.id.as_str() {
                                "ocorrencias" => "Motivo, prioridade e observação",
                                "anotacoes" => "Texto livre com autor e data",
                                "historico" => "Status, funil, pedidos e mudanças",
                                "agenda" => "Retornos e visitas",
                                _ => "Registros de texto deste botão",
                            };
                            kit::celula(ui, p, desc, col[2], false, Some(p.secondary));
                            ui.allocate_ui(vec2(col[3], 24.0), |ui| mudou |= kit::interruptor(ui, p, &mut b.painel));
                            ui.allocate_ui(vec2(col[4], 24.0), |ui| mudou |= kit::interruptor(ui, p, &mut b.cartao));
                            if !sistema && kit::icone(ui, p, Icon::Trash, "Excluir botão", None).clicked() {
                                tirar = Some(i);
                            }
                        });
                    }
                    let _ = n;
                    if let Some(i) = subir {
                        self.prefs.botoes.swap(i, i - 1);
                        mudou = true;
                    }
                    if let Some(i) = tirar {
                        self.prefs.botoes.remove(i);
                        mudou = true;
                    }
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        kit::entrada(ui, p, &mut self.personalizar.novo_botao, 220.0, "Nome do botão novo (ex.: Assistência)");
                        if kit::botao(ui, p, Some(Icon::Plus), "Novo botão", false).clicked() && !self.personalizar.novo_botao.trim().is_empty() {
                            let nome = self.personalizar.novo_botao.trim().to_string();
                            let id = format!("b{}", util::agora());
                            self.prefs.botoes.push(Botao { id, nome, painel: true, cartao: false });
                            self.personalizar.novo_botao.clear();
                            mudou = true;
                        }
                    });
                });
                ui.add_space(10.0);
                kit::bloco(ui, p, "Motivos de ocorrência", "aparecem na lista ao registrar", |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                        let mut tirar = None;
                        for (i, m) in self.prefs.motivos.iter().enumerate() {
                            if kit::chip(ui, p, m, None) {
                                tirar = Some(i);
                            }
                        }
                        if let Some(i) = tirar {
                            self.prefs.motivos.remove(i);
                            mudou = true;
                        }
                    });
                    ui.horizontal(|ui| {
                        let r = kit::entrada(ui, p, &mut self.personalizar.novo_motivo, 220.0, "Motivo novo");
                        let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        if (kit::botao(ui, p, Some(Icon::Plus), "Motivo", false).clicked() || enter) && !self.personalizar.novo_motivo.trim().is_empty() {
                            self.prefs.motivos.push(self.personalizar.novo_motivo.trim().to_string());
                            self.personalizar.novo_motivo.clear();
                            mudou = true;
                        }
                    });
                });
            });
            ui.vertical(|ui| {
                ui.set_width(w2);
                kit::bloco(ui, p, "Campos do cliente", "além de nome, telefone, CNPJs e códigos", |ui| {
                    let col = [150.0, 90.0, w2 - 150.0 - 90.0 - 60.0 - 50.0, 60.0];
                    kit::cabeca_tabela(ui, p, &[("Campo", col[0]), ("Tipo", col[1]), ("Opções (lista)", col[2]), ("Obrig.", col[3])]);
                    let mut tirar = None;
                    for (i, f) in self.prefs.campos.iter_mut().enumerate() {
                        ui.horizontal(|ui| {
                            mudou |= ui.add(egui::TextEdit::singleline(&mut f.nome).desired_width(col[0] - 20.0).font(theme::semibold(12.0))).changed();
                            egui::ComboBox::from_id_salt(("cora-campo-tipo", i)).selected_text(nome_tipo(&f.tipo)).width(col[1] - 8.0).show_ui(ui, |ui| {
                                for t in ["texto", "numero", "valor", "data", "lista", "simnao"] {
                                    mudou |= ui.selectable_value(&mut f.tipo, t.to_string(), nome_tipo(t)).changed();
                                }
                            });
                            ui.add_enabled_ui(f.tipo == "lista", |ui| {
                                mudou |= ui.add(egui::TextEdit::singleline(&mut f.opcoes).desired_width(col[2] - 20.0).hint_text("A;B;C").font(theme::regular(12.0))).changed();
                            });
                            ui.allocate_ui(vec2(col[3], 24.0), |ui| mudou |= kit::interruptor(ui, p, &mut f.obrig));
                            if kit::icone(ui, p, Icon::Trash, "Excluir campo", None).clicked() {
                                tirar = Some(i);
                            }
                        });
                    }
                    if let Some(i) = tirar {
                        self.prefs.campos.remove(i);
                        mudou = true;
                    }
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        kit::entrada(ui, p, &mut self.personalizar.novo_campo, 200.0, "Nome do campo (ex.: Aniversário)");
                        if kit::botao(ui, p, Some(Icon::Plus), "Novo campo", false).clicked() && !self.personalizar.novo_campo.trim().is_empty() {
                            self.prefs.campos.push(Campo { nome: self.personalizar.novo_campo.trim().to_string(), tipo: "texto".into(), opcoes: String::new(), obrig: false });
                            self.personalizar.novo_campo.clear();
                            mudou = true;
                        }
                    });
                    kit::texto(ui, "Tipos: texto, número, valor, data, lista e sim/não.", 11.0, p.dim);
                });
                ui.add_space(10.0);
                kit::bloco(ui, p, "Abas do painel", "", |ui| {
                    let mut subir = None;
                    for (i, (nome, ligado)) in self.prefs.abas.iter_mut().enumerate() {
                        ui.horizontal(|ui| {
                            if i > 0 && kit::icone(ui, p, Icon::ChevronUp, "Subir", None).clicked() {
                                subir = Some(i);
                            }
                            kit::celula(ui, p, nome.as_str(), 160.0, true, None);
                            mudou |= kit::interruptor(ui, p, ligado);
                        });
                    }
                    if let Some(i) = subir {
                        self.prefs.abas.swap(i, i - 1);
                        mudou = true;
                    }
                });
                ui.add_space(10.0);
                kit::bloco(ui, p, "Cartões do funil mostram", "", |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for (nome, v) in self.prefs.no_cartao.iter_mut() {
                            mudou |= ui.checkbox(v, RichText::new(nome.as_str()).font(theme::regular(12.5))).changed();
                        }
                    });
                });
            });
        });
        if mudou && let Some(c) = &self.db {
            self.prefs.gravar(c);
        }
    }

    fn aba_dados(&mut self, ui: &mut egui::Ui, p: &Palette) {
        kit::forte(ui, "Seus dados", 18.0, p.text);
        kit::texto(ui, "Aparecem no pedido em PDF e nos relatórios. Cada vendedor coloca o próprio nome no computador dele.", 12.5, p.secondary);
        ui.add_space(12.0);
        let mut mudou = false;
        ui.set_max_width(520.0);
        mudou |= kit::campo(ui, p, "Seu nome de vendedor", &mut self.prefs.vendedor, 500.0, "Felipe").changed();
        ui.add_space(4.0);
        mudou |= kit::campo(ui, p, "Nome da empresa no pedido em PDF", &mut self.prefs.empresa, 500.0, "WRS Exaustão e Climatização").changed();
        ui.add_space(12.0);
        kit::bloco(ui, p, "Dados e exportação", "", |ui| {
            kit::texto(ui, "O banco do CRM fica no seu computador (crm.sqlite). A exportação para Excel e o pacote do Power BI vão para Downloads\\CORA CRM, com o passo a passo.", 12.0, p.secondary);
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if kit::botao(ui, p, Some(Icon::Download), "Exportar Excel agora", false).clicked()
                    && let Some(c) = &self.db
                {
                    match super::exportar::excel(c) {
                        Ok(f) => {
                            let _ = open::that(f.parent().unwrap_or(&f));
                        }
                        Err(e) => self.aviso = Some((e, true, ui.ctx().input(|i| i.time))),
                    }
                }
                if kit::botao(ui, p, Some(Icon::ExternalLink), "Abrir pasta dos arquivos dos clientes", false).clicked() {
                    let _ = std::fs::create_dir_all(&self.pasta);
                    let _ = open::that(&self.pasta);
                }
            });
        });
        if mudou && let Some(c) = &self.db {
            self.prefs.gravar(c);
        }
    }
}

fn nome_tipo(t: &str) -> &'static str {
    match t {
        "numero" => "Número",
        "valor" => "Valor",
        "data" => "Data",
        "lista" => "Lista",
        "simnao" => "Sim/não",
        _ => "Texto",
    }
}

/// Quadrados de cor com nome e hex, cinco por linha.
fn grade_cores(ui: &mut egui::Ui, p: &Palette, itens: Vec<(&str, &mut Color32)>) {
    let w = (ui.available_width() - 4.0 * 8.0) / 5.0;
    let mut itens = itens;
    for linha in itens.chunks_mut(5) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            for (nome, cor) in linha.iter_mut() {
                Frame::new().stroke(Stroke::new(1.0, p.outline)).corner_radius(CornerRadius::same(5)).fill(kit::campo_fundo(p)).show(ui, |ui| {
                    ui.set_width(w - 2.0);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        let antes = **cor;
                        ui.scope(|ui| {
                            ui.spacing_mut().interact_size = vec2(w - 2.0, 30.0);
                            egui::color_picker::color_edit_button_srgba(ui, cor, egui::color_picker::Alpha::Opaque);
                        });
                        let _ = antes;
                        Frame::new().inner_margin(Margin::symmetric(6, 3)).show(ui, |ui| {
                            ui.label(RichText::new(*nome).font(theme::semibold(11.0)).color(p.text));
                            ui.label(RichText::new(util::hex(**cor)).font(theme::regular(10.5)).color(p.dim));
                        });
                    });
                });
            }
        });
        ui.add_space(8.0);
    }
}
