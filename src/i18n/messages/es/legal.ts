import type en from "../en/legal"
import type { Translation } from "../../types"

export default {
  notice: {
    title: "Antes de empezar",
    intro: "VILauncher es un gestor de proyectos. Reúne proyectos de la comunidad en un solo lugar y los descarga, compila e inicia para que no tengas que hacerlo a mano. Eso es todo lo que hace.",
    points: {
      game: "<b>Debes aportar el juego.</b> VILauncher no incluye, descarga, aloja ni distribuye ningún juego, compilación de juego, ejecutable de juego, archivos de juego ni otro contenido protegido por derechos de autor. Solo funciona con una copia de un juego que ya poseas y proporciones tú mismo, desde una carpeta en tu propio PC. Sin ella, no puede ejecutar ningún proyecto que necesite ese juego.",
      responsibility: "<b>Eres responsable de lo que ocurra.</b> Los proyectos que gestiona son software de terceros hecho por otras personas. VILauncher obtiene su código fuente desde donde lo publican sus autores, lo compila y lo ejecuta en tu PC a petición tuya. No revisa, certifica ni garantiza ningún proyecto. Tú solo decides qué añades, instalas, compilas y ejecutas, y eres el único responsable de hacerlo y de cualquier consecuencia, incluidas las que afecten a tu PC, tus datos, tus cuentas y los derechos de terceros. Eso incluye tener derecho a usar los archivos del juego que proporcionas y cumplir las leyes, licencias y condiciones aplicables.",
      code: "<b>Ejecución de código.</b> Compilar un proyecto ejecuta sus scripts de compilación y compila su código. Ejecutar un proyecto ejecuta su programa. Ambos pueden leer y modificar archivos a los que tengas acceso, usar la red y usar tu hardware. VILauncher muestra estas advertencias antes de la primera importación de un repo o ZIP, antes de actualizar y antes de que un agente IA pueda actuar. Aceptar una advertencia es tu decisión y tu responsabilidad.",
      warranty: "<b>Sin garantía.</b> VILauncher es software libre, proporcionado «tal cual», sin garantía de ningún tipo, expresa o implícita, tal como establecen las secciones 15 y 16 de la Licencia Pública General GNU versión 3. Sus autores y colaboradores no son responsables de ningún daño o pérdida derivada de su uso ni del uso de cualquier proyecto que gestione.",
      affiliation: "<b>Sin afiliación.</b> VILauncher y el equipo de VIPortLive no están afiliados, respaldados ni vinculados con Rockstar Games, Take-Two Interactive ni con ningún otro editor o desarrollador de videojuegos, incluido el editor del juego al que apuntan estos proyectos de la comunidad. Los títulos, nombres y marcas de los juegos pertenecen a sus propietarios. Los nombres y descripciones de los proyectos pertenecen a sus autores.",
      licence: "<b>Licencia y bifurcaciones.</b> VILauncher está licenciado bajo la Licencia Pública General GNU versión 3 o posterior (véase LICENSE). Puedes hacer un fork, modificarlo y redistribuirlo bajo esa licencia. Cualquier versión que distribuyas debe mantenerse bajo la GPL, incluir su código fuente, conservar los avisos de derechos de autor y licencia, dar crédito a los autores e indicar qué cambiaste. Es un fork de Mandyhub, y se conservan los derechos de autor y créditos de Mandyhub.",
      takedowns: "<b>Retiradas.</b> Cuando un proyecto es retirado, VIPortLive lo marca y VILauncher lo oculta por defecto. El jugador puede mostrarlo, pero entonces abre la página de VIPortLive y no puede instalarse ni actualizarse desde el lanzador. Una copia que ya hayas instalado permanece en tu PC: sigue listada y se puede seguir jugando, y el lanzador deja de buscar actualizaciones o descargar desde su repo. VILauncher no aloja el código de ningún proyecto, por lo que las solicitudes de retirada deben enviarse al servicio donde viva el código y a VIPortLive para la lista.",
      data: "<b>Tus datos.</b> La configuración, las partidas guardadas y los proyectos se almacenan en tu PC en las carpetas indicadas en el README. VILauncher no envía datos personales a ninguna parte. Su botón de reportar problema genera un texto en tu PC y abre una página de issue en GitHub para ti; tú decides si enviarlo y puedes leerlo antes. Los nombres y tus carpetas se eliminan de los reportes antes de que los veas.",
    },
    closing: "Al usar VILauncher confirmas que has leído y aceptas este aviso.",
    translationNote: "Esta traducción es solo por comodidad. Si difiere del aviso en inglés, prevalece el aviso en inglés.",
    agree: "Entiendo y acepto",
    quit: "Salir",
  },
  responsibility: {
    risks: "Qué podría pasar",
    accept: "Entiendo y asumo la responsabilidad de lo que esto haga en mi PC.",
    importRepo: {
      title: "Antes de importar este proyecto",
      body: "Importar un repo descarga su código y lo ejecuta en este PC. Sus scripts de compilación y los programas que compila pueden leer y modificar archivos a los que tengas acceso, usar la red y usar tu tarjeta gráfica. VILauncher comprueba los archivos del juego del repo y la lista de proyectos verificados, pero no puede hacer seguro un código desconocido. Importa solo repos en los que confíes y lee el código si puedes.",
      risks: {
        build: "Ejecuta scripts de compilación y compila el código.",
        download: "Puede descargar más código y herramientas.",
        write: "Puede escribir en carpetas donde tu cuenta de usuario tenga permiso.",
        saves: "Las partidas que guarda VILauncher están separadas y una importación no las toca, pero el código del proyecto podría hacerlo.",
      },
    },
    agentAccess: {
      title: "¿Permitir que agentes IA ayuden con las compilaciones?",
      body: "Activar esto permite que agentes IA (por ejemplo Claude Code u opencode) lean los registros y proyectos de este lanzador y, cuando confirmes cada paso, apliquen un parche al código fuente de un proyecto y ejecuten su compilación. Un agente puede cometer errores y su parche se ejecuta en este PC.",
      risks: {
        read: "Los agentes leen registros y nombres de carpetas. Tu nombre de usuario se elimina de lo que se muestra.",
        scope: "Los parches solo tocan la carpeta de código fuente del propio proyecto.",
        confirm: "Cada cambio requiere tu confirmación. No se hace commit ni push.",
        off: "Puedes desactivar esto en cualquier momento.",
      },
    },
    devMode: {
      title: "¿Activar el modo desarrollador?",
      body: "El modo desarrollador es para quienes compilan, prueban y depuran proyectos. Cambia cómo se hacen y registran las compilaciones, y te permite instalar herramientas de desarrollo y conectar agentes IA. No hace falta para jugar, y lo que hace puede romper una compilación.",
      risks: {
        builds: "Los diagnósticos y las compilaciones detalladas son más lentos, usan más disco y pueden comportarse de forma distinta a lo que reciben los jugadores.",
        logs: "Los registros se alargan mucho. Se quitan de ellos nombres y carpetas, pero lee un registro antes de compartirlo.",
        tools: "Las herramientas que instalas desde aquí se instalan para toda tu cuenta, con sus propios instaladores.",
        agents: "Los agentes que conectas actúan en este PC. Pueden equivocarse, y lo que cambian es tu responsabilidad.",
      },
    },
    agentPatch: {
      title: "¿Aplicar este parche?",
      body: "Este parche modificará el código fuente del proyecto y ejecutará su compilación en este PC. Las partidas guardadas no se tocan. El parche ha sido escrito por un agente y no ha sido revisado por los autores del proyecto.",
    },
    agentAutoApprove: {
      title: "¿Aprobar cada paso automáticamente?",
      body: "El ejecutor de agentes dejará de preguntarte antes de que el agente aplique un parche, recompile, ejecute pruebas o inicie una compilación. Cada paso se ejecuta en cuanto el agente lo pide.",
      risks: {
        unasked: "El agente puede cambiar el código fuente de un proyecto y ejecutar compilaciones y pruebas sin preguntarte.",
        wrong: "Puede entender mal la tarea y romper una compilación.",
        logged: "Cada paso se sigue registrando en logs/agent-actions.log y en la transcripción de la ejecución.",
        off: "Puedes desactivarlo en cualquier momento, y Detener termina una ejecución al instante.",
      },
    },
  },
} satisfies Translation<typeof en>
