import type en from "../en/overlay"
import type { Translation } from "../../types"

export default {
  bar: {
    label: "Barra no jogo",
    justStarted: "Acabou de começar",
    minutes: "{minutes} min",
    hours: "{hours} h {minutes} min",
    showLauncher: "Mostrar o launcher",
    stop: "Parar",
    stopping: "Parando…",
    hint: "Ctrl+Shift+H oculta ou mostra esta barra.",
    hintNoKey: "Outro programa está usando Ctrl+Shift+H, então não dá para ocultar a barra com esse atalho agora.",
  },
  settings: {
    label: "Barra no jogo",
    hint: "Uma barra fina no topo da tela enquanto você joga: a build, o tempo de jogo, Mostrar o launcher e Parar. Ela só aparece quando o jogo está em primeiro plano, e Ctrl+Shift+H a oculta.",
  },
  quitKey: {
    label: "Atalho para sair",
    hint: "Pressionadas no jogo, essas teclas o fecham como Parar, então os shaders compilados são mantidos e a próxima inicialização é mais rápida. Clique e pressione as teclas: Esc mantém as atuais, Backspace desativa.",
    press: "Pressione as teclas…",
    addModifier: "Adicione Ctrl ou Alt…",
    off: "Desativado",
    reset: "Padrão",
    ctrl: "Ctrl",
    alt: "Alt",
    shift: "Shift",
  },
} satisfies Translation<typeof en>
