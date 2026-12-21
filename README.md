<p align="center">
  <img src="docs/logo.png" width="96" alt="">
</p>

<h1 align="center">CORA CRM</h1>

<p align="center">
  <b>O WhatsApp do computador com um CRM de vendas do lado de cada conversa.</b><br>
  Cliente, funil, produtos, pedido em PDF e relatório, sem sair da conversa. Grátis.
</p>

<p align="center">
  <a href="../../releases/latest/download/CORA-CRM-windows.zip"><b>⬇ Baixar para Windows</b></a>
  &nbsp;·&nbsp;
  <a href="https://felqgdigital.com.br/cora-crm.html">Página do CORA CRM</a>
  &nbsp;·&nbsp;
  <a href="#como-instalar">Como instalar</a>
  &nbsp;·&nbsp;
  <a href="COMO-COMPILAR.md">Como compilar</a>
</p>

![Conversa aberta com o painel do cliente à direita](docs/prints/painel-cliente.webp)

## Para quem é

Para quem vende pelo WhatsApp e hoje anota cliente em caderno, planilha ou na cabeça. O CORA CRM é um programa de Windows que abre o seu WhatsApp (como o WhatsApp Web, mas nativo e leve) e coloca ao lado de cada conversa a ficha daquele cliente.

Tudo fica guardado **no seu computador**. Não tem mensalidade, cadastro nem servidor de terceiros guardando os seus clientes.

## O que ele faz

| | |
|---|---|
| **Ficha do cliente** | Nome, empresa, cidade, vendedor, vários CNPJs (com busca automática na Receita) e os códigos que o cliente tem no seu sistema. |
| **Status que pinta a tela** | Ativo (verde), Inativo (amarelo) ou Bloqueado (vermelho). Cliente bloqueado trava o envio de mensagem, pra ninguém vender pra quem não pode. |
| **Ocorrências, anotações, agenda e histórico** | Um clique pra registrar uma reclamação, lembrar de ligar na sexta ou ver tudo o que aconteceu com o cliente. Dá pra criar seus próprios botões. |
| **Funil de vendas** | Quadro com as etapas (Novo, Em contato, Orçamento, Negociação, Ganho). Arraste o cartão do cliente de uma etapa pra outra. Crie funis de Pós-venda, Cobrança, o que precisar. |
| **Cadastro de produtos** | Código, nome, preço e unidade: por unidade, m², metro, caixa, kg, hora. Importa de planilha. |
| **Pedido em PDF** | Monte o pedido buscando nos produtos, com desconto, frete e validade. O PDF sai com a sua cara e vai **direto na conversa**. |
| **Arquivos do cliente** | Boletos, contratos e fotos ficam guardados na ficha. Arraste do Windows ou da conversa. |
| **Relatório** | Mensagens, clientes e vendas dos últimos 7, 30 ou 90 dias, por vendedor. Exporta para **Excel** e **Power BI**. |
| **Do seu jeito** | Modo escuro, claro ou com as suas cores. Escolha quais botões, campos e abas aparecem. |

<table>
  <tr>
    <td><img src="docs/prints/funil.webp" alt="Funil de vendas com cartões arrastáveis"></td>
    <td><img src="docs/prints/modo-claro.webp" alt="O app no modo claro"></td>
  </tr>
  <tr>
    <td align="center">Funil de vendas</td>
    <td align="center">Modo claro</td>
  </tr>
  <tr>
    <td><img src="docs/prints/pedido-arquivos-relatorio.webp" alt="Abas Pedido, Arquivos e Relatório"></td>
    <td><img src="docs/prints/personalizar.webp" alt="Tela de personalizar cores, botões e campos"></td>
  </tr>
  <tr>
    <td align="center">Pedido, arquivos e relatório</td>
    <td align="center">Personalizar</td>
  </tr>
</table>

## Como instalar

Não precisa instalar nada além do próprio programa. Leva uns 3 minutos.

1. **Baixe** o arquivo [CORA-CRM-windows.zip](../../releases/latest/download/CORA-CRM-windows.zip). Ele vai para a pasta **Downloads**.
2. **Extraia.** Na pasta Downloads, clique com o **botão direito** no arquivo e escolha **Extrair tudo** e depois **Extrair**. Vai aparecer a pasta **CORA-CRM-windows**.
3. **Abra.** Dentro da pasta, dê dois cliques em **CORA-CRM.exe**.
   - Se aparecer a tela azul **"O Windows protegeu o computador"**, clique em **Mais informações** e depois em **Executar assim mesmo**. Ela aparece porque o programa é novo e gratuito (não tem assinatura paga da Microsoft), não porque tem algo errado.
4. **Conecte o WhatsApp.** Vai aparecer um QR code. No celular, abra o WhatsApp, toque em **⋮** (ou **Configurações** no iPhone), depois **Aparelhos conectados** e **Conectar um aparelho**, e aponte a câmera para o QR code.
5. **Pronto.** Na primeira vez, o CORA CRM pergunta se você quer o modo escuro ou claro e o seu nome de vendedor. Abra uma conversa: a ficha do cliente aparece à direita.

> **Dica:** quer um atalho na área de trabalho? Clique com o botão direito em **CORA-CRM.exe**, escolha **Mostrar mais opções** › **Enviar para** › **Área de trabalho (criar atalho)**.

**Precisa de:** Windows 10 ou 11 (64 bits) e um celular com WhatsApp. O celular não precisa ficar ligado depois de conectar.

### Perguntas rápidas

**Meus clientes vão para algum servidor?** Não. A ficha, o funil, os produtos e os pedidos ficam num arquivo no seu computador. As mensagens vão direto entre o seu computador e o WhatsApp, como no WhatsApp Web.

**Posso usar no WhatsApp Business?** Pode. Ele entra como um aparelho conectado, igual ao WhatsApp Web.

**Como atualizo?** Baixe o zip novo aqui e substitua o `CORA-CRM.exe`. Seus dados e o login continuam.

**Onde ficam os dados?** Em `%LOCALAPPDATA%\paolino\zapfast`. Para levar pra outro computador, copie essa pasta.

## Como compilar

Quer gerar o `.exe` a partir do código? Tem um passo a passo com um arquivo que instala tudo sozinho: **[COMO-COMPILAR.md](COMO-COMPILAR.md)**.

## Aviso

O CORA CRM é um cliente de WhatsApp **não oficial**, sem ligação com o WhatsApp ou a Meta. Usar clientes não oficiais pode violar os termos do WhatsApp e, em casos raros, levar ao bloqueio do número. Use por sua conta.

## Créditos e licença

Feito pela **[QG Digital](https://felqgdigital.com.br/)**, de Londrina (PR). Dúvidas e sugestões: [WhatsApp](https://wa.me/554396975141) ou [abra uma issue](../../issues).

O CORA CRM é baseado no **[ZapFast](https://github.com/crmne/zapfast)**, de Carmine Paolino. O código é aberto sob a licença **MIT** ([LICENSE](LICENSE)). O README original do ZapFast está em [README-ZapFast-original.md](README-ZapFast-original.md).

Se o programa te ajudou, dá pra apoiar a QG pelo botão **Doar** dentro do app.
