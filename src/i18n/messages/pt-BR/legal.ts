import type en from "../en/legal"
import type { Translation } from "../../types"

export default {
  notice: {
    title: "Antes de começar",
    intro: "O VILauncher é um gerenciador de projetos. Ele reúne projetos da comunidade em um só lugar e os baixa, compila e inicia, para que você não precise fazer isso manualmente. É só isso que ele faz.",
    points: {
      game: "<b>Você precisa fornecer o jogo.</b> O VILauncher não inclui, baixa, hospeda nem distribui nenhum jogo, compilação de jogo, executável de jogo, arquivo de jogo ou outro conteúdo de jogo protegido por direitos autorais. Ele funciona apenas com uma cópia de um jogo que você possui e fornece por conta própria, a partir de uma pasta no seu PC. Sem ela, não pode executar nenhum projeto que precise desse jogo.",
      responsibility: "<b>Você é responsável pelo que acontecer.</b> Os projetos que ele gerencia são software de terceiros, feito por outras pessoas. O VILauncher obtém o código-fonte deles de onde os autores o publicam, compila e executa no seu PC a seu pedido. Ele não revisa, certifica nem garante nenhum projeto. Só você decide o que adiciona, instala, compila e executa, e você é o único responsável por isso e por quaisquer consequências, inclusive para o seu PC, seus dados, suas contas e os direitos de outras pessoas. Isso inclui ter o direito de usar os arquivos de jogo que você fornece e seguir as leis, licenças e termos que se aplicam a você.",
      code: "<b>Execução de código.</b> Compilar um projeto executa os scripts de compilação dele e compila seu código. Executar um projeto executa o programa dele. Ambos podem ler e alterar arquivos aos quais você tem acesso, usar a rede e usar o seu hardware. O VILauncher mostra estes avisos antes da primeira importação de um repositório ou ZIP, antes de uma atualização e antes que um agente de IA possa agir. Aceitar um aviso é decisão e responsabilidade sua.",
      warranty: "<b>Sem garantia.</b> O VILauncher é software livre, fornecido \"como está\", sem garantia de nenhum tipo, expressa ou implícita, conforme as seções 15 e 16 da Licença Pública Geral GNU, versão 3. Seus autores e colaboradores não respondem por nenhum dano ou perda decorrente do uso dele, ou do uso de qualquer projeto que ele gerencie.",
      affiliation: "<b>Sem vínculo.</b> O VILauncher e a equipe VIPortLive não são afiliados, endossados nem ligados à Rockstar Games, à Take-Two Interactive ou a qualquer outra distribuidora ou desenvolvedora de jogos, inclusive a distribuidora do jogo a que estes projetos da comunidade se destinam. Títulos, nomes e marcas de jogos pertencem a seus donos. Nomes e descrições de projetos pertencem a seus autores.",
      licence: "<b>Licença e forks.</b> O VILauncher é licenciado sob a Licença Pública Geral GNU, versão 3 ou posterior (veja LICENSE). Você pode fazer fork, alterar e redistribuir sob essa licença. Toda versão que você distribuir deve permanecer sob a GPL, incluir o código-fonte, manter os avisos de direitos autorais e de licença, dar crédito aos autores e dizer o que você alterou. Ele é um fork do Mandyhub, e os direitos autorais e créditos do Mandyhub são mantidos.",
      takedowns: "<b>Projetos retirados.</b> Quando um projeto é retirado, o VIPortLive o marca, e o VILauncher o oculta por padrão. O jogador pode mostrá-lo, mas ele passa a abrir a página do VIPortLive e não pode ser instalado nem atualizado pelo launcher. Uma cópia que o jogador já instalou fica no PC dele: continua na lista e ainda pode ser jogada, e o launcher deixa de procurar atualizações no repositório ou de baixar dele. O VILauncher não hospeda o código de nenhum projeto; por isso, pedidos de retirada devem ser enviados ao serviço onde o código está hospedado e, quanto à lista, ao VIPortLive.",
      data: "<b>Seus dados.</b> Configurações, saves e projetos ficam guardados no seu PC, nas pastas listadas no README. O VILauncher não envia dados pessoais para lugar nenhum. O botão de relatar problema monta o texto no seu PC e abre para você uma página de issue do GitHub; você escolhe se envia, e pode ler antes. Nomes e suas pastas são removidos dos relatórios antes que você os veja.",
    },
    closing: "Ao usar o VILauncher, você confirma que leu este aviso e concorda com ele.",
    translationNote: "Esta tradução é apenas para sua conveniência. Se houver diferença em relação ao aviso em inglês, vale o aviso em inglês.",
    agree: "Entendo e concordo",
    quit: "Sair",
  },
  responsibility: {
    risks: "O que pode acontecer",
    accept: "Entendo e assumo a responsabilidade pelo que isto fizer no meu PC.",
    importRepo: {
      title: "Antes de importar este projeto",
      body: "Importar um repositório baixa o código dele e o executa neste PC. Os scripts de compilação e os programas que ele gera podem ler e alterar arquivos aos quais você tem acesso, usar a rede e usar a sua placa de vídeo. O VILauncher verifica os arquivos de jogo do repositório e a lista de projetos verificados, mas não pode tornar seguro um código desconhecido. Importe apenas repositórios em que você confia e, se puder, leia o código.",
      risks: {
        build: "Executa scripts de compilação e compila o código.",
        download: "Pode baixar mais código e ferramentas.",
        write: "Pode gravar em pastas nas quais a sua conta de usuário pode gravar.",
        saves: "Os saves que o VILauncher guarda são separados e uma importação não mexe neles, mas o próprio código do projeto poderia mexer.",
      },
    },
    agentAccess: {
      title: "Permitir que agentes de IA ajudem nas compilações?",
      body: "Ativar isto permite que agentes de IA (por exemplo, Claude Code ou opencode) leiam os logs e os projetos deste launcher e, quando você confirmar cada etapa, apliquem um patch ao código-fonte de um projeto e executem a compilação dele. Um agente pode errar, e o patch dele roda neste PC.",
      risks: {
        read: "Os agentes leem logs e nomes de pastas. O seu nome de usuário é removido do que é mostrado.",
        scope: "Os patches só mexem na pasta do código-fonte do próprio projeto.",
        confirm: "Toda alteração precisa da sua confirmação. Nenhum commit ou push é feito.",
        off: "Você pode desativar isto a qualquer momento.",
      },
    },
    devMode: {
      title: "Ativar o modo desenvolvedor?",
      body: "O modo desenvolvedor é para quem compila, testa e depura projetos. Ele muda como as compilações são feitas e registradas, e permite instalar ferramentas de desenvolvimento e conectar agentes de IA. Não é necessário para jogar, e o que ele faz pode quebrar uma compilação.",
      risks: {
        builds: "Diagnósticos e compilações detalhadas são mais lentos, usam mais disco e podem se comportar de forma diferente do que os jogadores recebem.",
        logs: "Os logs ficam bem mais longos. Nomes e pastas são removidos deles, mas leia um log antes de compartilhar.",
        tools: "As ferramentas instaladas daqui são instaladas para toda a sua conta, pelos próprios instaladores.",
        agents: "Os agentes que você conecta agem neste PC. Eles podem errar, e o que alteram é responsabilidade sua.",
      },
    },
    agentPatch: {
      title: "Aplicar este patch?",
      body: "Este patch vai alterar o código-fonte do projeto e executar a compilação dele neste PC. Os saves não são alterados. O patch foi escrito por um agente e não foi revisado pelos autores do projeto.",
    },
    agentAutoApprove: {
      title: "Aprovar todas as etapas automaticamente?",
      body: "O executor de agentes vai deixar de perguntar a você antes de o agente aplicar um patch, recompilar, rodar testes ou iniciar uma compilação. Cada etapa roda assim que o agente pedir.",
      risks: {
        unasked: "O agente pode alterar o código-fonte de um projeto e rodar compilações e testes sem perguntar a você.",
        wrong: "Ele pode entender mal a tarefa e quebrar uma compilação.",
        logged: "Cada etapa continua registrada em logs/agent-actions.log e na transcrição da execução.",
        off: "Você pode desativar isto a qualquer momento, e Parar encerra uma execução na hora.",
      },
    },
  },
} satisfies Translation<typeof en>
