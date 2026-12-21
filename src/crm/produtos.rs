//! Cadastro de produtos: código, nome, categoria, unidade de venda (un, m²,
//! caixa...), preço e descrição para o PDF. O pedido busca daqui.

use egui::{Color32, CornerRadius, Frame, Margin, RichText, Sense, Stroke, vec2};
use rusqlite::Connection;

use super::db::{self, Produto};
use super::kit;
use super::util;
use super::Crm;
use crate::app::App;
use crate::theme::{self, Icon, Palette};

#[derive(Default)]
pub struct Estado {
    pub recarregar: bool,
    lista: Vec<Produto>,
    busca: String,
    categoria: String,
    categorias: Vec<String>,
    unidades: Vec<String>,
    edit: Option<Edicao>,
    unidades_aberto: bool,
    nova_unidade: String,
    vendido: std::collections::HashMap<String, f64>,
}

#[derive(Clone, Default)]
struct Edicao {
    id: i64,
    codigo: String,
    nome: String,
    categoria: String,
    unidade: String,
    preco: String,
    por_caixa: String,
    descricao: String,
    ativo: bool,
}

impl Edicao {
    fn de(p: &Produto) -> Self {
        Self {
            id: p.id,
            codigo: p.codigo.clone(),
            nome: p.nome.clone(),
            categoria: p.categoria.clone(),
            unidade: p.unidade.clone(),
            preco: util::decimal(p.preco),
            por_caixa: p.por_caixa.clone(),
            descricao: p.descricao.clone(),
            ativo: p.ativo,
        }
    }
}

impl Crm {
    pub fn produtos_quadro(&mut self, app: &mut App, ui: &mut egui::Ui) {
        let p = app.palette;
        let Some(db) = self.db.take() else {
            kit::texto(ui, self.erro_db.clone().unwrap_or_default(), 13.0, p.danger);
            return;
        };
        self.produtos_desenhar(&db, ui, &p);
        self.db = Some(db);
    }

    fn produtos_carregar(&mut self, c: &Connection) {
        let e = &mut self.produtos;
        e.lista = db::produtos(c, &e.busca, &e.categoria, false);
        e.categorias = db::categorias(c);
        e.unidades = db::unidades(c);
        e.vendido = e.lista.iter().map(|p| (p.codigo.clone(), db::vendido_30d(c, &p.codigo))).collect();
        e.recarregar = false;
    }

    fn produtos_desenhar(&mut self, c: &Connection, ui: &mut egui::Ui, p: &Palette) {
        if self.produtos.recarregar {
            self.produtos_carregar(c);
        }
        let mut recarregar = false;
        let total = self.produtos.lista.len();
        let ncat = self.produtos.categorias.len();
        kit::cabecalho(ui, p, Icon::Tag, "Produtos", |ui| {
            kit::texto(ui, format!("{total} cadastrados em {ncat} categorias"), 12.0, p.secondary);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if kit::botao(ui, p, Some(Icon::Plus), "Novo produto", true).clicked() {
                    self.produtos.edit = Some(Edicao { unidade: "un".into(), ativo: true, preco: "0,00".into(), ..Default::default() });
                }
                if kit::botao(ui, p, None, "Unidades", false).clicked() {
                    self.produtos.unidades_aberto = true;
                }
                if kit::botao(ui, p, Some(Icon::Download), "Importar planilha", false).on_hover_text("CSV com: código; nome; categoria; unidade; preço").clicked() {
                    match importar_csv(c) {
                        Ok(n) => self.dizer(format!("{n} produtos importados."), false, ui.ctx()),
                        Err(e) if e.is_empty() => {}
                        Err(e) => self.dizer(e, true, ui.ctx()),
                    }
                    recarregar = true;
                }
                let cat = if self.produtos.categoria.is_empty() { "Todas as categorias".to_string() } else { self.produtos.categoria.clone() };
                egui::ComboBox::from_id_salt("cora-prod-cat").selected_text(cat).width(170.0).show_ui(ui, |ui| {
                    if ui.selectable_label(self.produtos.categoria.is_empty(), "Todas as categorias").clicked() {
                        self.produtos.categoria.clear();
                        recarregar = true;
                    }
                    for cat in self.produtos.categorias.clone() {
                        if ui.selectable_label(self.produtos.categoria == cat, &cat).clicked() {
                            self.produtos.categoria = cat;
                            recarregar = true;
                        }
                    }
                });
                if kit::entrada(ui, p, &mut self.produtos.busca, 240.0, "Código ou nome").changed() {
                    recarregar = true;
                }
            });
        });
        let largura_editor = if self.produtos.edit.is_some() { 340.0 } else { 0.0 };
        if self.produtos.edit.is_some() {
            egui::Panel::right(egui::Id::new("cora-prod-editor"))
                .exact_size(largura_editor)
                .resizable(false)
                .show_separator_line(false)
                .frame(Frame::new().fill(p.panel).inner_margin(Margin::symmetric(14, 12)))
                .show(ui, |ui| {
                    if self.produto_editor(c, ui, p) {
                        recarregar = true;
                    }
                });
        }
        egui::CentralPanel::default().frame(Frame::new().fill(p.panel).inner_margin(Margin::ZERO)).show(ui, |ui| {
            let w = ui.available_width();
            let col = [26.0, 90.0, (w - 26.0 - 90.0 - 150.0 - 70.0 - 110.0 - 100.0 - 80.0 - 50.0).max(160.0), 150.0, 70.0, 110.0, 100.0, 80.0, 50.0];
            kit::cabeca_tabela(ui, p, &[("", col[0]), ("Código", col[1]), ("Produto", col[2]), ("Categoria", col[3]), ("Unidade", col[4]), ("Preço", col[5]), ("Vendido 30d", col[6]), ("Atualizado", col[7]), ("Ativo", col[8])]);
            egui::ScrollArea::vertical().id_salt("cora-prod-lista").auto_shrink([false, false]).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let sel = self.produtos.edit.as_ref().map(|e| e.id);
                let mut abrir = None;
                let mut ligar = None;
                for (i, prod) in self.produtos.lista.iter().enumerate() {
                    let (linha, resp) = ui.allocate_exact_size(vec2(w, 30.0), Sense::click());
                    let fundo = if sel == Some(prod.id) {
                        p.surface_active
                    } else if resp.hovered() {
                        p.surface_hover
                    } else if i % 2 == 1 {
                        util::misturar(p.panel, p.surface, 0.35)
                    } else {
                        p.panel
                    };
                    ui.painter().rect_filled(linha, 0.0, fundo);
                    ui.painter().hline(linha.x_range(), linha.bottom(), Stroke::new(1.0, kit::linha_fina(p)));
                    let mut x = linha.left() + 8.0;
                    let y = linha.center().y;
                    let txt = |ui: &egui::Ui, x: f32, t: &str, f: egui::FontId, cor: Color32, max: f32| {
                        let g = ui.painter().layout(t.to_string(), f, cor, max);
                        ui.painter().galley(egui::pos2(x, y - g.size().y / 2.0), g, cor);
                    };
                    theme::paint_icon(ui, Icon::Ellipsis, egui::Rect::from_center_size(egui::pos2(x + 6.0, y), egui::Vec2::splat(12.0)), 11.0, p.dim);
                    x += col[0];
                    txt(ui, x, &prod.codigo, theme::semibold(12.0), p.text, col[1] - 6.0);
                    x += col[1];
                    txt(ui, x, &prod.nome, theme::regular(12.5), if prod.ativo { p.text } else { p.dim }, col[2] - 8.0);
                    x += col[2];
                    txt(ui, x, &prod.categoria, theme::regular(12.0), p.secondary, col[3] - 8.0);
                    x += col[3];
                    let g = ui.painter().layout_no_wrap(prod.unidade.clone(), theme::semibold(10.5), p.secondary);
                    let r = egui::Rect::from_min_size(egui::pos2(x, y - 8.0), g.size() + vec2(10.0, 4.0));
                    ui.painter().rect_filled(r, CornerRadius::same(3), p.surface);
                    ui.painter().galley(r.min + vec2(5.0, 2.0), g, p.secondary);
                    x += col[4];
                    txt(ui, x, &util::brl(prod.preco), theme::semibold(12.5), p.text, col[5]);
                    x += col[5];
                    let v = self.produtos.vendido.get(&prod.codigo).copied().unwrap_or(0.0);
                    txt(ui, x, &format!("{} {}", util::qtd(v), prod.unidade), theme::regular(12.0), p.secondary, col[6]);
                    x += col[6];
                    txt(ui, x, &util::dia_mes(prod.atualizado), theme::regular(12.0), p.dim, col[7]);
                    x += col[7];
                    let sw = egui::Rect::from_min_size(egui::pos2(x, y - 9.0), vec2(32.0, 18.0));
                    let swr = ui.interact(sw, ui.id().with(("cora-prod-ativo", prod.id)), Sense::click());
                    ui.painter().rect_filled(sw, CornerRadius::same(9), if prod.ativo { p.accent } else { p.outline });
                    ui.painter().circle_filled(egui::pos2(if prod.ativo { sw.right() - 9.0 } else { sw.left() + 9.0 }, y), 7.0, Color32::WHITE);
                    if swr.clicked() {
                        ligar = Some(prod.clone());
                    } else if resp.clicked() {
                        abrir = Some(Edicao::de(prod));
                    }
                }
                if self.produtos.lista.is_empty() {
                    ui.add_space(20.0);
                    ui.vertical_centered(|ui| {
                        kit::forte(ui, "Nenhum produto ainda", 14.0, p.text);
                        kit::texto(ui, "Cadastre em Novo produto ou importe uma planilha CSV (código; nome; categoria; unidade; preço).", 12.5, p.secondary);
                    });
                }
                if let Some(e) = abrir {
                    self.produtos.edit = Some(e);
                }
                if let Some(mut pr) = ligar {
                    pr.ativo = !pr.ativo;
                    db::salvar_produto(c, &mut pr);
                    recarregar = true;
                }
            });
        });
        if self.produtos.unidades_aberto {
            let mut aberto = true;
            egui::Window::new(RichText::new("Unidades de venda").font(theme::semibold(13.0)))
                .id(egui::Id::new("cora-unidades"))
                .open(&mut aberto)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
                .show(ui.ctx(), |ui| {
                    kit::texto(ui, "Como você vende: por unidade, metro quadrado, caixa, quilo, hora...", 12.0, p.secondary);
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        let mut tirar = None;
                        for u in &self.produtos.unidades {
                            if kit::chip(ui, p, u, None) {
                                tirar = Some(u.clone());
                            }
                        }
                        if let Some(u) = tirar {
                            db::remover_unidade(c, &u);
                            recarregar = true;
                        }
                    });
                    ui.horizontal(|ui| {
                        kit::entrada(ui, p, &mut self.produtos.nova_unidade, 160.0, "Nova unidade (ex.: rolo)");
                        if kit::botao(ui, p, Some(Icon::Plus), "Adicionar", true).clicked() && !self.produtos.nova_unidade.trim().is_empty() {
                            db::adicionar_unidade(c, self.produtos.nova_unidade.trim());
                            self.produtos.nova_unidade.clear();
                            recarregar = true;
                        }
                    });
                });
            self.produtos.unidades_aberto = aberto;
        }
        if recarregar {
            self.produtos_carregar(c);
        }
    }

    /// Devolve `true` quando gravou algo.
    fn produto_editor(&mut self, c: &Connection, ui: &mut egui::Ui, p: &Palette) -> bool {
        let unidades = self.produtos.unidades.clone();
        let categorias = self.produtos.categorias.clone();
        let Some(e) = self.produtos.edit.as_mut() else { return false };
        let mut gravou = false;
        let mut fechar = false;
        let w = ui.available_width();
        let meia = (w - 8.0) / 2.0;
        ui.horizontal(|ui| {
            kit::forte(ui, if e.id == 0 { "Novo produto" } else { "Editar produto" }, 14.0, p.text);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if kit::icone(ui, p, Icon::X, "Fechar", None).clicked() {
                    fechar = true;
                }
            });
        });
        ui.add_space(6.0);
        ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
        ui.horizontal(|ui| {
            kit::campo(ui, p, "Código", &mut e.codigo, meia, "PE-15");
            kit::campo(ui, p, "Categoria", &mut e.categoria, meia, "Placas evaporativas");
        });
        if !categorias.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                for cat in categorias.iter().take(8) {
                    if ui.add(egui::Button::new(RichText::new(cat).font(theme::regular(11.0)).color(p.secondary)).fill(p.surface).small()).clicked() {
                        e.categoria = cat.clone();
                    }
                }
            });
        }
        kit::campo(ui, p, "Nome", &mut e.nome, w, "Nome que aparece no pedido");
        kit::rotulo(ui, p, "Vende por");
        let ops: Vec<(&str, Option<Color32>)> = unidades.iter().map(|u| (u.as_str(), None)).collect();
        let sel = unidades.iter().position(|u| *u == e.unidade).unwrap_or(usize::MAX);
        if let Some(i) = kit::segmentos(ui, p, &ops, sel, w) {
            e.unidade = unidades[i].clone();
        }
        ui.horizontal(|ui| {
            kit::campo(ui, p, &format!("Preço por {}", if e.unidade.is_empty() { "unidade" } else { &e.unidade }), &mut e.preco, meia, "0,00");
            let rot = if e.unidade == "caixa" { "Itens ou m² por caixa" } else { "Embalagem (opcional)" };
            kit::campo(ui, p, rot, &mut e.por_caixa, meia, if e.unidade == "caixa" { "6 placas, 9 m²" } else { "" });
        });
        if e.unidade == "caixa" {
            let m2 = e.por_caixa.split_whitespace().find_map(|t| {
                let n = util::numero(t);
                (n > 0.0 && e.por_caixa.contains("m²")).then_some(n)
            });
            if let Some(m2) = m2 {
                kit::texto(ui, format!("Equivale a {} por m²", util::brl(util::numero(&e.preco) / m2)), 11.5, p.secondary);
            }
        }
        kit::rotulo(ui, p, "Descrição no PDF");
        kit::multilinha(ui, p, &mut e.descricao, w, 3, "Detalhes técnicos que o cliente vai ler");
        ui.horizontal(|ui| {
            kit::interruptor(ui, p, &mut e.ativo);
            kit::texto(ui, if e.ativo { "Ativo: aparece na busca do pedido" } else { "Inativo: some da busca do pedido" }, 12.0, p.secondary);
        });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            let bw = (w - 16.0) / 3.0;
            if kit::botao_largo(ui, p, Some(Icon::Check), "Salvar", true, bw).clicked() {
                if e.nome.trim().is_empty() {
                    return;
                }
                let mut pr = Produto {
                    id: e.id,
                    codigo: e.codigo.trim().to_string(),
                    nome: e.nome.trim().to_string(),
                    categoria: e.categoria.trim().to_string(),
                    unidade: if e.unidade.is_empty() { "un".into() } else { e.unidade.clone() },
                    preco: util::numero(&e.preco),
                    por_caixa: e.por_caixa.trim().to_string(),
                    descricao: e.descricao.trim().to_string(),
                    ativo: e.ativo,
                    atualizado: 0,
                };
                db::salvar_produto(c, &mut pr);
                e.id = pr.id;
                gravou = true;
            }
            if kit::botao_largo(ui, p, Some(Icon::Copy), "Duplicar", false, bw).clicked() {
                e.id = 0;
                e.codigo = format!("{}-2", e.codigo);
            }
            if e.id != 0 && kit::botao_largo(ui, p, Some(Icon::Trash), "Excluir", false, bw).clicked() {
                db::remover_produto(c, e.id);
                fechar = true;
                gravou = true;
            }
        });
        if fechar {
            self.produtos.edit = None;
        }
        gravou
    }
}

/// Importa produtos de um CSV (vírgula ou ponto e vírgula).
fn importar_csv(c: &Connection) -> Result<usize, String> {
    let Some(caminho) = rfd::FileDialog::new().add_filter("Planilha CSV", &["csv", "txt"]).set_title("Importar produtos").pick_file() else {
        return Err(String::new());
    };
    let bytes = std::fs::read(&caminho).map_err(|e| e.to_string())?;
    let texto = String::from_utf8(bytes.clone()).unwrap_or_else(|_| bytes.iter().map(|b| *b as char).collect());
    let sep = if texto.lines().next().is_some_and(|l| l.matches(';').count() >= l.matches(',').count()) { ';' } else { ',' };
    let mut n = 0;
    for (i, linha) in texto.lines().enumerate() {
        let partes: Vec<String> = linha.split(sep).map(|s| s.trim().trim_matches('"').to_string()).collect();
        if partes.len() < 2 {
            continue;
        }
        if i == 0 && partes[0].to_lowercase().contains("c\u{f3}d") || partes[0].to_lowercase() == "codigo" {
            continue;
        }
        let mut pr = Produto {
            codigo: partes[0].clone(),
            nome: partes[1].clone(),
            categoria: partes.get(2).cloned().unwrap_or_default(),
            unidade: partes.get(3).filter(|u| !u.is_empty()).cloned().unwrap_or_else(|| "un".into()),
            preco: partes.get(4).map(|p| util::numero(p)).unwrap_or(0.0),
            ativo: true,
            ..Default::default()
        };
        if pr.nome.is_empty() {
            continue;
        }
        db::adicionar_unidade(c, &pr.unidade);
        db::salvar_produto(c, &mut pr);
        n += 1;
    }
    Ok(n)
}
