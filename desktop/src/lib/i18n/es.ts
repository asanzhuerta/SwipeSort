// Las palabras de la ventana en español, con la misma forma que `en.ts`.
import type { Category } from "../bindings/Category";
import type { Caution } from "../bindings/Caution";
import type { Confidence } from "../bindings/Confidence";
import type { Counts } from "../bindings/Counts";
import type { Failure } from "../bindings/Failure";
import type { Hint } from "../bindings/Hint";
import type { Lock } from "../bindings/Lock";
import type { Reason } from "../bindings/Reason";
import type { Status } from "../bindings/Status";
import type { ZoneName } from "../bindings/ZoneName";
import { elapsed, formatBytes, formatCount, formatDate } from "../format";
import type { ParsedProblem, PlainProblem } from "../problems";
import type { Words } from "./en";

const LOCALE: string = "es-ES";
const size = (bytes: number) => formatBytes(bytes, LOCALE);
const count = (number: number) => formatCount(number, LOCALE);
const plural = (number: number, one: string, many: string) =>
  `${count(number)} ${number === 1 ? one : many}`;

/** «hoy», «hace 3 días», «hace 1 año y 2 meses». */
const ago = (from: number, now: number): string => {
  const { years, months, days } = elapsed(from, now);
  if (days === 0) return "hoy";
  if (days === 1) return "ayer";
  if (days < 14) return `hace ${count(days)} días`;
  if (years === 0 && months === 0)
    return `hace ${plural(Math.floor(days / 7), "semana", "semanas")}`;
  if (years === 0) return `hace ${plural(months, "mes", "meses")}`;
  const yearText = plural(years, "año", "años");
  return months === 0
    ? `hace ${yearText}`
    : `hace ${yearText} y ${plural(months, "mes", "meses")}`;
};

/** «hoy», o «el 3 de marzo de 2024 (hace 9 meses)». */
const on = (at: number, now: number): string => {
  const near = elapsed(at, now).days < 2;
  return near ? ago(at, now) : `el ${formatDate(at, LOCALE)} (${ago(at, now)})`;
};

const zones: Record<ZoneName, string> = {
  windows: "Windows",
  programs: "programas instalados",
  programData: "datos de programas",
  programDocuments: "carpeta de un programa en Documentos",
  cloud: "sincronizado con la nube",
  userFolder: "carpeta principal",
  diskSystem: "sistema del disco",
  review: "carpeta de revisión",
  userChoice: "lo protegiste tú",
};

const problems: Record<PlainProblem, string> = {
  missing: "ya no está",
  changed: "ha cambiado desde que se decidió",
  in_use: "está abierto en otro programa",
  access_denied: "Windows no deja cambiarlo",
  unreadable: "hay partes que no se pueden leer",
  name_taken: "ya hay algo con ese nombre",
  already_there: "ya está ahí",
  into_itself: "el destino está dentro de sí mismo",
  destination_leaving: "el destino también se va",
  contains_kept: "tiene dentro algo que quieres conservar",
  contains_blocked: "tiene dentro algo que no ha podido salir",
  disk_missing: "su disco no está conectado",
  through_link: "se llega a él a través de un enlace",
  risk_not_checked: "moverlo podría romper algo",
  origin_moved: "su carpeta de origen se ha movido",
  unclear: "el disco no coincide con lo esperado",
  disk_full: "el disco está lleno",
};

const categories: Record<Category, string> = {
  image: "Imágenes",
  video: "Vídeos",
  audio: "Audio",
  document: "Documentos",
  text: "Texto",
  archive: "Comprimidos",
  installer: "Instaladores",
  code: "Código",
  tab: "Tablaturas",
  other: "Otros",
};

/** Lo que es un archivo, para contarlos: «7 audios más». */
const many: Record<Category, string> = {
  image: "imágenes",
  video: "vídeos",
  audio: "audios",
  document: "documentos",
  text: "textos",
  archive: "comprimidos",
  installer: "instaladores",
  code: "archivos de código",
  tab: "tablaturas",
  other: "archivos",
};

const category: Record<Category, string> = {
  image: "Imagen",
  video: "Vídeo",
  audio: "Audio",
  document: "Documento",
  text: "Texto",
  archive: "Comprimido",
  installer: "Instalador",
  code: "Código",
  tab: "Tablatura",
  other: "Archivo",
};

const lockText = (lock: Lock): string => {
  switch (lock.kind) {
    case "risky":
      return "Aún no se puede mover: moverlo podría romper algo";
    case "otherDisk":
      return "La propuesta está en otro disco; mover entre discos llegará más adelante";
    case "alreadyThere":
      return "En esa carpeta ya hay una copia idéntica";
    case "holdsProtected":
      return `Tiene dentro algo protegido: ${zones[lock.reason]}`;
    case "unreadable":
      return "Hay partes que no se pueden leer";
  }
};

export const es: Words = {
  locale: LOCALE,
  spanish: true,

  nav: {
    start: "Inicio",
    review: "Revisión",
    history: "Historial",
    settings: "Ajustes",
  },
  languages: { auto: "El de Windows", es: "Español", en: "English" },
  choice: { keep: "Se queda", out: "Fuera", move: "Mover", later: "Luego" },
  choiceMeans: {
    keep: "No se toca",
    out: "A la carpeta de revisión",
    move: "A otra carpeta",
    later: "Vuelve en la próxima sesión",
  },
  close: "Cerrar",
  cancel: "Cancelar",
  working: "Un momento…",

  opening: "Abriendo SwipeSort…",
  brokenTitle: "SwipeSort no ha podido abrir sus datos",
  brokenText:
    "No se ha cambiado nada en el disco. Esto es lo que ha dicho Windows:",

  start: {
    title: "¿Qué ordenamos hoy?",
    text: "Elige un sitio. Nada cambia en el disco hasta que apliques un lote, y nada sale de la carpeta de revisión sin preguntarte dos veces.",
    place: "Sitio",
    places: {
      downloads: "Descargas",
      desktop: "Escritorio",
      documents: "Documentos",
      pictures: "Imágenes",
      music: "Música",
      videos: "Vídeos",
      disk: "Disco",
      folder: "Carpeta",
    },
    otherFolder: "Otra carpeta…",
    chooseFolder: "Elige una carpeta para ordenar",
    show: "Qué enseñar",
    allTypes: "Todos los tipos",
    folders: "También carpetas y proyectos",
    formats: "Solo estos formatos",
    formatsHint: "pdf, wav, jpg…",
    minSize: "Como mínimo (MB)",
    goal: "Meta",
    goals: {
      none: "Sin meta",
      minutes: (minutes: number) => `${count(minutes)} minutos`,
      cards: (cards: number) => `${count(cards)} cartas`,
      space: (bytes: number) => `Liberar ${size(bytes)}`,
    },
    mode: "Modo",
    modes: { sort: "Lo nuevo", revisit: "Lo que conservé o dejé para luego" },
    go: "Empezar",
    resumeTitle: "Seguir donde lo dejaste",
    resumeText: (folder: string, decided: number) =>
      `${folder}: ${plural(decided, "carta decidida", "cartas decididas")} hasta ahora.`,
    resume: "Seguir",
    cutTitle: "Un lote se cortó a medias",
    cutText: (waiting: number, unreachable: number) =>
      `${plural(waiting, "paso no se llegó", "pasos no se llegaron")} a dar` +
      (unreachable > 0
        ? `; ${count(unreachable)} están en un disco que no está conectado.`
        : "."),
    finish: "Terminarlo",
    undoIt: "Deshacerlo",
    pending: (decided: number) =>
      `${plural(decided, "decisión espera", "decisiones esperan")} a que apliques el lote.`,
    seeBatch: "Ver el lote",
    inReview: (bytes: number) =>
      `En revisión: ${size(bytes)}. Ese espacio aún no está libre.`,
    freed: (bytes: number) => `Liberado de verdad: ${size(bytes)}.`,
    remind:
      "Hay algo en revisión desde hace más de 30 días. Échale un vistazo cuando puedas.",
    openReview: "Abrir la revisión",
    warnings: "Algunos ajustes no eran válidos; se usan los de fábrica:",
    diskTitle: "Es un disco entero",
    diskText:
      "Ordenar un disco entero lleva mucho y lo mezcla todo. Es más fácil terminar una carpeta principal:",
    diskGo: "Ordenar el disco entero",
  },

  deck: {
    cards: "Cartas",
    batch: "Lote",
    inReview: "En revisión",
    scanning: "Todavía leyendo la carpeta…",
    end: "Terminar la sesión",
    filters: "Filtros",
    applyFilters: "Enseñar",
    up: "Volver arriba",
    emptyTitle: "Aquí ya no queda nada",
    emptyText: "Todas las cartas de este sitio están decididas.",
    waitingText: "Buscando más cartas…",
    hidden: (hidden: number) =>
      `${plural(hidden, "cosa ya estaba decidida", "cosas ya estaban decididas")} y no vuelven a salir.`,
    applyNow: (decided: number) => `Aplicar el lote (${count(decided)})`,
    undo: "Deshacer",
    choose: "Elegir carpeta",
    info: "Información",
    open: "Abrir",
    explorer: "Ver en el Explorador",
    enter: "Entrar",
    play: "Reproducir",
    rename: "Renombrar",
    goalReached: "Meta cumplida. Sigue, o termina la sesión.",
    nothingToUndo:
      "No hay nada que deshacer en esta sesión. Las decisiones anteriores están en el historial.",
    taken: "Deshecho.",
    noProposal: "Sin propuesta: elige una carpeta.",
    willBeCalled: (name: string) => `Se llamará «${name}»`,
    outTitle: "¿Apartar este proyecto?",
    outText:
      "Va a la carpeta de revisión con todo lo que tiene dentro. No se borra nada.",
    renameTitle: "Ese nombre está ocupado",
    renameText: (name: string) =>
      `En esa carpeta hay otro archivo distinto con este nombre. Este se llamará «${name}».`,
    renameGo: "Moverlo con ese nombre",
    renameAny:
      "En esa carpeta hay otro archivo distinto con este nombre. Este llevará un número detrás.",
    newNameTitle: "Un nombre nuevo",
    newNameLabel: "Nombre",
    newNameText:
      "Se queda en su carpeta. El nombre cambia al aplicar el lote, y se puede deshacer.",
    newNameGo: "Renombrar",
    renameGroup: "Un grupo no se puede renombrar entero.",
    cannotPlay: (open: string) =>
      `Este formato no se puede reproducir aquí: «${open}» lo reproduce con su programa.`,
    keyNames: {
      ArrowRight: "→",
      ArrowLeft: "←",
      ArrowUp: "↑",
      ArrowDown: "↓",
      " ": "Espacio",
      Enter: "Intro",
    } as Record<string, string>,
  },

  card: {
    category: (value: Category | null) => (value ? category[value] : "Archivo"),
    folder: "Carpeta",
    link: "Acceso directo",
    projects: {
      git: "Repositorio de Git",
      git_worktree: "Copia de trabajo de Git",
      python_environment: "Entorno de Python",
      reaper: "Proyecto de REAPER",
      music: "Proyecto de música",
      game: "Juego",
      media: "Biblioteca multimedia",
      code: "Proyecto de código",
      portable_program: "Programa portable",
    } as Record<string, string>,
    group: (total: number, month: string) =>
      `${count(total)} capturas de ${month}`,
    groupKind: "Grupo",
    files: (files: number) => plural(files, "archivo", "archivos"),
    in: (folder: string) => `en ${folder}`,
    top: "en la carpeta principal",
    modified: (date: string) => `modificado el ${date}`,
    changed: (date: string) => `último cambio el ${date}`,
  },

  hint: (hint: Hint, now: number = Date.now()): string => {
    switch (hint.kind) {
      case "downloaded":
        return `Descargado de ${hint.from ?? "internet"} ${on(hint.at, now)}`;
      case "arrived":
        return `Está en este PC desde ${on(hint.at, now)}`;
      case "extractedNextTo":
        return `Al lado hay una carpeta llamada «${hint.folder}»: parece ya descomprimido`;
      case "oldInstaller":
        return `Un instalador que no cambia desde ${ago(hint.since, now)}`;
      case "untouched":
        return `Sin cambios desde ${ago(hint.since, now)}`;
      case "recent":
        return `Editado ${ago(hint.since, now)}`;
      case "inUse":
        return "Está abierto ahora mismo en otro programa";
      case "neighbours":
        return `En esta carpeta hay ${count(hint.count)} ${many[hint.category]} más`;
      case "decisions":
        return `De ${count(hint.total)} como este, conservaste ${count(hint.kept)}, apartaste ${count(hint.out)}, moviste ${count(hint.moved)} y dejaste ${count(hint.later)} para luego`;
      case "projects":
        return `Tiene dentro ${plural(hint.count, "proyecto", "proyectos")}`;
      case "unreadable":
        return `Hay ${plural(hint.count, "cosa", "cosas")} dentro que no se pueden leer`;
      case "link":
        return "Es un acceso directo: apunta a otro sitio";
    }
  },

  caution: (caution: Caution): string => {
    switch (caution.kind) {
      case "big":
        return `Es grande: ${size(caution.bytes)} en ${plural(caution.files, "archivo", "archivos")}`;
      case "musicProject":
        return "Es un proyecto de música: comprueba que tienes copia";
      case "repository":
        return "Es un repositorio de código: comprueba que está todo subido";
      case "holdsProjects":
        return `Tiene dentro ${plural(caution.count, "proyecto", "proyectos")}`;
    }
  },

  lock: lockText,

  reason: (reason: Reason): string => {
    switch (reason.kind) {
      case "habit":
        return `Moviste aquí ${count(reason.times)} de ${count(reason.of)} como este`;
      case "screenshot":
        return "Es una captura de pantalla";
      case "photo":
        return reason.from === "inside"
          ? `Una foto hecha en ${reason.year}`
          : reason.from === "name"
            ? `Una foto de ${reason.year}, por su nombre`
            : `Una foto de ${reason.year}, por cuándo cambió`;
      case "document":
        return "Es un documento";
      case "recording":
        return "Es una grabación";
      case "tab":
        return "Es una tablatura";
      case "musicProject":
        return "Es un proyecto de música";
      case "project":
        return "Es un proyecto";
      case "portable":
        return "Es un programa portable";
    }
  },

  confidence: { low: "una idea", medium: "probable", high: "seguro" } as Record<
    Confidence,
    string
  >,

  zone: (zone: ZoneName) => zones[zone],

  problem: (problem: ParsedProblem): string => {
    switch (problem.kind) {
      case "plain":
        return problems[problem.name];
      case "protected":
        return `protegido: ${zones[problem.zone]}`;
      case "containsProtected":
        return `tiene dentro algo protegido: ${zones[problem.zone]}`;
      case "system":
        return `error ${problem.code} de Windows`;
      case "unknown":
        return problem.text;
    }
  },

  failure: (failure: Failure): string => {
    switch (failure.code) {
      case "noSession":
        return "No hay ninguna sesión abierta.";
      case "unknownCard":
        return "Esa carta ya no está en la mesa.";
      case "unknownPlace":
        return "Ese sitio no está en la lista.";
      case "protected":
        return failure.zone
          ? `Esa carpeta está protegida: ${zones[failure.zone]}.`
          : "Esa carpeta está protegida.";
      case "invalidDestination":
        return "Ese destino no es válido.";
      case "locked":
        return failure.lock ? lockText(failure.lock) : failure.detail;
      case "needsConfirmation":
        return "Antes hay que confirmarlo.";
      case "setting":
        return `El ajuste ${failure.setting ?? ""} no es válido.`;
      case "emptyBatch":
        return "El lote está vacío.";
      case "invalidName":
        return 'Windows no acepta ese nombre: no puede estar vacío, acabar en punto ni llevar \\ / : * ? " < > |.';
      case "nameTaken":
        return "En esa carpeta ya hay algo con ese nombre.";
      case "sameName":
        return "Es el mismo nombre. Cambiar solo mayúsculas y minúsculas aún no se puede.";
      case "store":
        return `Ha fallado la base de datos: ${failure.detail}`;
      default:
        return failure.detail;
    }
  },

  info: {
    title: "Información",
    where: "Carpeta",
    created: "Creado",
    modified: "Modificado",
    changed: "Último cambio real",
    size: "Tamaño",
    holds: (files: number, folders: number) =>
      `${plural(files, "archivo", "archivos")} en ${plural(folders, "carpeta", "carpetas")}`,
    kinds: "Qué tiene dentro",
    biggest: "Lo más grande",
    partial:
      "Es demasiado grande para contarlo todo: esto es lo primero que se ha visto.",
    proposal: "Propuesta",
    sure: (confidence: string) => `Seguridad: ${confidence}`,
    bytes: (bytes: number) => `${count(bytes)} bytes`,
  },

  picker: {
    title: "¿Adónde va?",
    search: "Buscar una carpeta",
    help: "1–9 para los favoritos, Intro para la primera.",
    created: "se creará",
    none: "Ninguna carpeta coincide.",
    proposal: "Propuesta",
    name: "Nombre allí",
  },

  summary: {
    title: "Resumen del lote",
    text: "Nada ha cambiado todavía en el disco. Repasa las decisiones, corrige lo que quieras y aplícalas juntas.",
    toReview: (bytes: number) => `A revisión: ${size(bytes)}`,
    toMove: (bytes: number) => `A mover: ${size(bytes)}`,
    change: "Cambiar",
    renamed: "Nombre nuevo",
    withdraw: "Sacarla del lote",
    blocked: (reason: string) => `No se hará: ${reason}`,
    apply: (decisions: number) =>
      `Aplicar ${plural(decisions, "decisión", "decisiones")}`,
    back: "Volver a las cartas",
    empty: "El lote está vacío.",
    careTitle: "Algunas piden cuidado",
    careText: "Revísalas antes de aplicar:",
    careGo: "Aplicar",
  },

  applied: {
    title: "Lote aplicado",
    text: (out: number, bytes: number, moved: number) => {
      const parts = [];
      if (out > 0)
        parts.push(
          `${plural(out, "cosa", "cosas")} a revisión (${size(bytes)})`,
        );
      if (moved > 0) parts.push(plural(moved, "cosa movida", "cosas movidas"));
      return parts.length > 0
        ? `${parts.join(" y ")}.`
        : "No hacía falta cambiar nada en el disco.";
    },
    review: "Lo que fue a revisión sigue ocupando hasta que la vacíes.",
    failedTitle: "No se pudieron mover",
    failedText: "Se quedan donde estaban, y sus cartas volverán a salir.",
    save: "Guardar la lista",
    saveTitle: "Guardar la lista de lo que no se pudo mover",
    saved: "Lista guardada.",
    undo: "Deshacer este lote",
    undoTitle: "¿Deshacer este lote?",
    undoText: "Todo lo que movió vuelve a donde estaba.",
    carryOn: "Seguir",
    inventory: (reason: string) =>
      `No se pudo escribir la nota dentro de la carpeta de revisión: ${reason}. El historial lo guarda todo.`,
  },

  review: {
    title: "Carpeta de revisión",
    text: "Lo que apartas espera aquí, en su mismo disco, con una nota de dónde estaba.",
    totals: (items: number, bytes: number) =>
      `${plural(items, "cosa", "cosas")}, ${size(bytes)}. Ese espacio aún no está libre.`,
    freed: (bytes: number) => `Liberado hasta ahora: ${size(bytes)}.`,
    from: (folder: string) => `de ${folder}`,
    all: "Seleccionar todo",
    none: "Quitar la selección",
    send: (items: number) => `Enviar ${count(items)} a la Papelera`,
    sendTitle: "¿Enviar a la Papelera?",
    sendText: (items: number, bytes: number) =>
      `${plural(items, "cosa sale", "cosas salen")} de la carpeta de revisión (${size(bytes)}) hacia la Papelera de Windows, desde donde aún se ${items === 1 ? "puede" : "pueden"} recuperar.`,
    sendGo: "Enviar a la Papelera",
    forGoodTitle: "Esto se borraría para siempre",
    forGoodText:
      "La Papelera de su disco no las admite. Si sigues, se borran y no se pueden recuperar.",
    forGoodGo: "Borrarlas para siempre",
    keep: "Dejarlas en revisión",
    recycled: (items: number) =>
      `${plural(items, "cosa enviada", "cosas enviadas")} a la Papelera.`,
    deleted: (items: number) =>
      `${plural(items, "cosa borrada", "cosas borradas")} para siempre.`,
    stayed: (items: number) =>
      `${plural(items, "cosa sigue", "cosas siguen")} en revisión.`,
    empty: "No hay nada en revisión.",
  },

  history: {
    title: "Historial",
    text: "Cada decisión, la más reciente primero. Deshacer devuelve las cosas a donde estaban.",
    status: {
      pending: "Esperando en el lote",
      applied: "Hecho",
      failed: "No se pudo",
      undone: "Deshecho",
      withdrawal: "Retirada",
      trashed: "En la Papelera",
      nothingToDo: "Nada que hacer",
    } as Record<Status, string>,
    undo: "Deshacer",
    undoBatch: "Deshacer su lote",
    export: "Exportar a CSV",
    exportTitle: "Exportar el historial",
    exported: "Historial guardado.",
    more: "Ver más",
    empty: "Todavía no hay decisiones.",
    undone: (done: number) =>
      `${plural(done, "paso deshecho", "pasos deshechos")}.`,
    to: (folder: string) => `a ${folder}`,
  },

  settings: {
    title: "Ajustes",
    text: "Se guardan en config.toml, junto al programa, que también se puede editar a mano.",
    language: "Idioma",
    batchSize: "Decisiones por lote",
    batchSizeHelp: "Entre 10 y 1000.",
    root: "Carpeta de destinos",
    rootHelp: "Donde están las carpetas de cada tema.",
    documents: "Documentos",
    useDocuments: "Usar Documentos",
    change: "Cambiar…",
    chooseRoot: "Elige la carpeta de destinos",
    protected: "Carpetas protegidas",
    protectedHelp:
      "SwipeSort no las toca nunca, además de las de Windows y los programas.",
    add: "Añadir…",
    chooseProtected: "Elige una carpeta para protegerla",
    remove: "Quitar",
    nothingProtected: "Ninguna todavía.",
    keys: "Teclas",
    pressKey: "Pulsa una tecla…",
    keyTaken: (action: string) => `Esa tecla ya se usa para ${action}.`,
    actions: {
      keep: "Se queda",
      out: "Fuera",
      move: "Mover",
      later: "Luego",
      choose: "Elegir carpeta",
      undo: "Deshacer",
      info: "Información",
      open: "Abrir",
      explorer: "Ver en el Explorador",
      enter: "Entrar",
      play: "Reproducir",
      rename: "Renombrar",
    },
    themes: "Carpetas de cada tema",
    themeNames: {
      screenshots: "Capturas",
      photos: "Fotos y vídeos",
      documents: "Documentos",
      recordings: "Grabaciones",
      tabs: "Tablaturas",
      musicProjects: "Proyectos de música",
      projects: "Proyectos",
      portable: "Programas portables",
    },
    save: "Guardar",
    saved: "Ajustes guardados.",
  },

  ended: {
    title: "Sesión terminada",
    text: (counts: Counts) =>
      `Has decidido ${plural(counts.kept + counts.out + counts.moved + counts.later, "carta", "cartas")}: ${count(counts.kept)} se quedan, ${count(counts.out)} fuera (${size(counts.outBytes)}), ${count(counts.moved)} movidas y ${count(counts.later)} para luego.`,
    pending:
      "Lo que aún no se ha aplicado espera en el lote para la próxima vez.",
    home: "Volver al inicio",
  },

  categories,
};
