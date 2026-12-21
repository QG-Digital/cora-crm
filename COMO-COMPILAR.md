# Como compilar o CORA CRM

Só quer usar o programa? Não precisa compilar: [baixe o pronto aqui](../../releases/latest/download/CORA-CRM-windows.zip) e veja [Como instalar](README.md#como-instalar).

Compilar é transformar o código deste repositório no arquivo `CORA-CRM.exe`. Serve para quem quer mudar alguma coisa no programa ou conferir que o `.exe` vem mesmo deste código.

## Jeito fácil (Windows, um clique)

Você vai precisar de **Windows 10 ou 11**, **internet** e uns **10 GB livres**. Na primeira vez leva perto de uma hora, quase tudo esperando.

1. **Baixe o código.** No topo desta página, clique no botão verde **Code** e depois em **Download ZIP**.
2. **Extraia.** Na pasta Downloads, clique com o botão direito em **cora-crm-main.zip** › **Extrair tudo** › **Extrair**.
   > Extraia numa pasta com caminho curto, como `C:\cora` ou `D:\cora`. Caminhos muito longos atrapalham a compilação.
3. **Rode o COMPILAR.bat.** Dentro da pasta extraída, dê dois cliques em **COMPILAR.bat**.
   - Se aparecer **"O Windows protegeu o computador"**, clique em **Mais informações** › **Executar assim mesmo**.
   - Ele instala sozinho o que faltar: o **Rust** (a linguagem do programa), as **Build Tools** da Microsoft (o compilador C++) e o **Perl**. Quando o Windows perguntar se pode fazer alterações, clique em **Sim**.
4. **Espere.** Vai passar muito texto na tela, inclusive linhas amarelas com `warning`. É normal. Só se preocupe se a janela parar com a palavra `error`.
5. **Pronto.** No fim, abre a pasta **pronto** com o **CORA-CRM.exe** dentro.

Da segunda vez em diante, o `COMPILAR.bat` pula as instalações e a compilação leva poucos minutos.

### Deu errado?

| O que aparece | O que fazer |
|---|---|
| `Nao achei o "winget"` | Abra a **Microsoft Store**, procure **Instalador de Aplicativo** e clique em **Atualizar**. Rode de novo. |
| `nao ficou disponivel` | Feche a janela e dê dois cliques no `COMPILAR.bat` outra vez (o Windows só enxerga o programa novo numa janela nova). |
| `O compilador C++ nao foi instalado` | Reinicie o computador e rode de novo. |
| `error: linker link.exe not found` | As Build Tools não terminaram de instalar. Reinicie e rode de novo. |
| Erro com `perl` ou `openssl` | Confira se existe a pasta `C:\Strawberry`. Se não, instale o Perl em [strawberryperl.com](https://strawberryperl.com/) e rode de novo. |
| Erro com caminho muito longo | Mova a pasta para `C:\cora` e rode de novo. |

Se ainda assim não for, [abra uma issue](../../issues) colando as últimas linhas da janela.

## Jeito manual (para quem já programa)

Requisitos: Rust (a versão fica em `rust-toolchain.toml`; o rustup baixa sozinho), MSVC (Build Tools com "Desenvolvimento para desktop com C++") e Perl no PATH (o OpenSSL embutido do SQLCipher precisa dele).

```
cargo build --release
```

O resultado sai em `target\release\zapfast.exe` (o nome interno do pacote continua `zapfast`).

No Linux, veja as dependências de sistema em [README-ZapFast-original.md](README-ZapFast-original.md) e [PACKAGING.md](PACKAGING.md).

### Testar o CRM sem WhatsApp

```
cargo run --features demo -- --demo-page chat
```

Abre o app com conversas de exemplo. Variáveis úteis: `CORA_SEM_ABERTURA=1` (pula a abertura) e `CORA_PAGINA=funil|produtos|doar|personalizar` (abre direto numa tela).

### Onde está o quê

| Arquivo | O que tem |
|---|---|
| `src/crm.rs` | Estado do CRM, ligação com o app e os componentes visuais |
| `src/crm/db.rs` | Banco SQLite (clientes, funis, produtos, pedidos, arquivos) |
| `src/crm/painel.rs` | Ficha do cliente e as abas Cliente, Pedido, Arquivos e Relatório |
| `src/crm/funil.rs` | Funil de vendas e edição das etapas |
| `src/crm/produtos.rs` | Cadastro de produtos e unidades |
| `src/crm/personalizar.rs` | Cores, botões, campos e abas |
| `src/crm/pdf.rs` | Pedido em PDF |
| `src/crm/exportar.rs` | Planilha `.xlsx` e o pacote do Power BI |
| `src/crm/doacao.rs` | Doação, abertura e boas-vindas |
| `src/ui/` | Interface herdada do ZapFast (barra lateral, conversas, configurações) |
