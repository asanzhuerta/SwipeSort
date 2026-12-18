# Especificación

Qué hace SwipeSort y cómo se comporta. Sale de la entrevista de requisitos con el usuario.
El cómo está en [arquitectura.md](arquitectura.md) y lo que se rompe al mover, en
[riesgos-al-mover.md](riesgos-al-mover.md).

Cada requisito lleva un código (`RF-xx`) para citarlo en el código, las pruebas y los cambios.
La columna **Fase** remite a [PLANNING.md](../PLANNING.md).

## 1. Principios

| Código | Regla |
|---|---|
| RN-01 | Nada se borra sin permiso explícito, elemento a elemento o lote a lote. |
| RN-02 | Antes de actuar se comprueba el disco real. Un escaneo o un CSV solo sirven para proponer. |
| RN-03 | Toda decisión se puede deshacer mientras el archivo no se haya borrado de verdad. |
| RN-04 | Si la app no puede comprobar que mover algo es seguro, no lo mueve y explica por qué. |
| RN-05 | Nada sale del PC: ni nombres, ni contenido, ni estadísticas. |
| RN-06 | Solo actúa con la ventana abierta. No arranca con Windows ni trabaja en segundo plano. |
| RN-07 | Las zonas intocables las impone el motor, no la interfaz. |

## 2. La carta y sus decisiones

### Teclas

| Tecla | Acción | Qué ocurre |
|---|---|---|
| → | **Se queda** | No se toca. No vuelve a salir salvo que el archivo cambie. |
| ← | **Fuera** | Va a la carpeta de revisión. Nunca se borra en el momento. |
| ↑ | **Mover** | Acepta el destino que propone la carta. Si la propuesta es solo una idea, abre el selector con ella primero. |
| ↓ | **Luego** | Vuelve a salir en la próxima sesión. |
| `M` | Elegir destino | Selector con favoritos en `1`–`9`, búsqueda y, para un archivo, el nombre que tendrá allí. |
| `R` | Renombrar | Otro nombre en la misma carpeta. Va al lote como un movimiento y se puede deshacer. |
| `Intro` | Entrar | Abre el menú de una carpeta, un proyecto o un grupo. |
| `Espacio` | Reproducir | Audio y vídeo, también con el botón de la carta. Las cartas salen siempre en silencio. |
| `I` | Más información | Despliega el contexto completo. |
| `O` | Abrir | Con su programa habitual. |
| `E` | Ver en el Explorador | |
| `Z` | Deshacer | La última decisión; las anteriores, desde el historial. |

Todas las teclas se pueden cambiar (RF-03) y cada acción tiene su botón en pantalla (RF-02).

### Requisitos

| Código | Requisito | Fase |
|---|---|---|
| RF-01 | Cuatro decisiones con las flechas: se queda, fuera, mover y luego. | 3 |
| RF-02 | Botones en pantalla para todas las acciones, además del teclado. | 3 |
| RF-03 | Teclas configurables. | 3 |
| RF-04 | Las decisiones se acumulan y se aplican **por lotes de 100**, tras un resumen que se puede corregir. El tamaño del lote es configurable y se puede aplicar antes. | 3 |
| RF-05 | Deshacer cualquier decisión, aunque sea de otra sesión, mientras el archivo siga en el disco o en revisión. | 3 |
| RF-06 | Base de datos con cada decisión: fecha, hora, qué se decidió, origen, destino y resultado. | 2 |
| RF-07 | Modo **repaso**: una sesión solo con cartas ya vistas, para cambiar de opinión. | 3 |
| RF-08 | «Haz lo mismo con los parecidos»: enseña la lista, permite quitar elementos y vale para conservar, mover o dejar para luego. **No está disponible para borrar.** | 4 |
| RF-09 | Renombrar a mano, en su carpeta o al moverlo. Windows debe aceptar el nombre y no puede estar ocupado. | 3 |

## 3. Qué sale en la baraja

### Antes de empezar

La pantalla de inicio pide tres cosas: **dónde**, **qué** y **cuánto**.

| Código | Requisito | Fase |
|---|---|---|
| RF-10 | Elegir cualquier carpeta o disco: Descargas, Documentos, Escritorio, discos internos, externos y USB. | 3 |
| RF-11 | Aviso destacado al elegir la raíz de un disco, con alternativas más concretas. | 3 |
| RF-12 | Filtrar por **tipo** (imágenes, documentos, audio…) y por **formato** (`.pdf`, `.wav`…), y también por tamaño y fecha. El filtro se puede cambiar a mitad de la sesión. | 3 |
| RF-13 | Sesiones con meta: minutos, número de cartas o espacio liberado. | 3 |
| RF-14 | Retomar la sesión donde se dejó. | 3 |
| RF-15 | Empezar a decidir mientras el escaneo sigue por detrás. | 3 |

### Tipos de carta

| Carta | Cuándo | ← hace | Intro hace |
|---|---|---|---|
| **Archivo** | Un archivo suelto | Lo lleva a revisión | Más información |
| **Grupo** | Archivos claramente relacionados, como capturas del mismo mes | Lleva **todo el grupo** a revisión; el resumen del lote los lista uno a uno | Abre el grupo, archivo a archivo |
| **Carpeta** | Una carpeta normal | Lleva la carpeta entera a revisión | Entra y sigue carta a carta |
| **Proyecto** | Repositorio, proyecto de REAPER o Unity, programa portable… | Con doble confirmación | Entra, avisando de que se puede romper por dentro |
| **Duplicados A/B** | Dos copias iguales o parecidas | Ver [apartado 6](#6-duplicados-y-parecidos) | Compara en detalle |

| Código | Requisito | Fase |
|---|---|---|
| RF-16 | Un proyecto es **una sola carta**, no miles de archivos. | 2 |
| RF-17 | Menú especial para carpetas: decidir sobre la carpeta entera o entrar en ella. | 3 |
| RF-18 | Orden: primero lo fácil (duplicados, comprimidos ya extraídos, instaladores viejos) y después de mayor a menor tamaño. | 3 |
| RF-19 | Agrupar solo cuando la relación es evidente y se puede explicar en una frase. | 3 |

### Zonas intocables

Bloqueadas siempre: Windows, programas instalados, datos de programas (`AppData`), carpetas
que crean los programas en Documentos, carpetas sincronizadas con la nube y las que añada el
usuario.

| Código | Requisito | Fase |
|---|---|---|
| RF-20 | El motor rechaza cualquier operación dentro de una zona intocable, venga de donde venga. | 2 |
| RF-21 | Lista editable de carpetas protegidas. | 3 |
| RF-22 | Informe de lo que más ocupa en `AppData`, solo para consultar. | 6 |

## 4. Qué se ve en la carta

Siempre visible: nombre, tipo, tamaño, carpeta y fechas.

| Pista | Ejemplo |
|---|---|
| Origen | «Descargado de ejemplo.org el 3 de marzo de 2023» |
| Motivo | «Ya está descomprimido al lado» |
| Quién lo usa | «Lo usan 2 proyectos de REAPER» |
| Vecinos | Qué más hay en su carpeta |
| **¿Se puede recuperar?** | Hay otra copia, está en git o se puede volver a descargar. Si es único, sale destacado |
| Actividad | Cuánto hace que no se toca, si se abrió hace poco y si está en uso ahora |
| Versiones | «Hay un v2 y un v3 más nuevos» |
| Tus decisiones | «De 12 como este, descartaste 11» |

| Código | Requisito | Fase |
|---|---|---|
| RF-30 | Mostrar las pistas anteriores. Cada una aparece cuando se sabe, sin retrasar la carta. | 3–6 |
| RF-31 | Vista previa de imágenes, texto, PDF, Word, Excel, audio, vídeo, contenido de comprimidos, Guitar Pro y proyectos de REAPER. | 3–4 |
| RF-32 | **Radiografía** para el resto: qué es, qué programa lo abre o lo creó y una muestra de su contenido. En una base de datos, sus tablas y unas filas. | 4 |
| RF-33 | Carta de carpeta con mosaico de miniaturas, reparto por tipos, archivos más grandes y fecha del último cambio real de su contenido. | 3 |
| RF-34 | Los archivos se muestran, nunca se ejecutan: ni macros, ni scripts, ni HTML activo. | 3 |

## 5. Dónde va cada cosa

### Estructura de partida

Por **temas**, no por tipos. Es una plantilla que crece: la app propone carpetas nuevas cuando
ve varios archivos que encajan, y el usuario las acepta o no.

```
Universidad\
  Grado\<Asignatura>\
  Máster\<Asignatura>\
Música\
  Proyectos\   Samples\   Tablaturas\   Grabaciones\
Proyectos\
Personal\
  Fotos y vídeos\<Año>\<Evento o viaje>\
  Capturas\
  Memes\
  Documentos\
Programas portables\
```

| Código | Requisito | Fase |
|---|---|---|
| RF-40 | Plantilla inicial editable con esos temas. | 3 |
| RF-41 | Fotos y vídeos por año y, dentro, por evento o viaje. Las capturas sin evento van a Capturas y los memes que se guardan, a Memes. | 4 |
| RF-42 | El año sale de la fecha guardada dentro del archivo; si no hay, del nombre; si tampoco, de la modificación. | 3 |
| RF-43 | Las sugerencias parten de reglas y **aprenden de cada decisión**. Cada una explica su motivo y su seguridad. | 3–5 |
| RF-44 | Después de aceptar un movimiento, si hay un nombre mejor, se propone en otra ventana. Nunca se renombra sin preguntar. | 4 |
| RF-45 | Si el nombre ya existe en el destino: mismo contenido, se trata como duplicado; distinto, se pregunta. | 3 |
| RF-46 | Al mover algo desde el Escritorio se deja un acceso directo en su lugar. En el resto de sitios, no. | 4 |
| RF-47 | Mover entre discos copia, comprueba que la copia es idéntica y solo entonces lleva el original a revisión. | 4 |
| RF-48 | Los programas portables se reúnen en una carpeta, con un acceso directo para abrirlos y los que ya existían corregidos. Solo si no están en uso. | 5 |
| RF-49 | Pantalla **«No se pudieron mover»**: qué, por qué y qué se puede hacer. Se puede exportar. | 3 |

### IA opcional

Las reglas funcionan sin internet y sin IA. Más adelante se podrá activar un modelo para los
casos dudosos, local o en la nube (RF-50, fase 9). Viene **desactivado**, enseña qué datos
enviaría antes de hacerlo y solo sugiere: decide siempre el usuario.

## 6. Duplicados y parecidos

| Código | Requisito | Fase |
|---|---|---|
| RF-60 | Copias exactas, comprobadas por contenido (SHA-256), no por nombre. | 4 |
| RF-61 | Pantalla **A/B**: las dos copias lado a lado con sus diferencias. ← conserva A, → conserva B, ↑ conserva las dos, ↓ luego. | 4 |
| RF-62 | Propone conservar la mejor colocada: la que está en una carpeta ordenada o la que usa un proyecto. | 4 |
| RF-63 | Comprimidos ya extraídos al lado, comparando su contenido. | 4 |
| RF-64 | Versiones de un mismo documento, carpetas repetidas y fotos parecidas. | 6 |
| RF-65 | Nunca se propone descartar la última copia. | 4 |

## 7. Descartar

```
← en la carta  →  carpeta de revisión  →  Papelera de Windows  →  se vacía desde Windows
   (confirmas        (confirmas con la
    el lote)          lista delante)
```

| Código | Requisito | Fase |
|---|---|---|
| RF-70 | Lo descartado se aparta en una carpeta de revisión **en su mismo disco**, con su ruta original anotada. | 2 |
| RF-71 | Dos confirmaciones: al aplicar el lote y al sacarlo de revisión. | 3 |
| RF-72 | De revisión va a la Papelera de Windows. Si el disco no tiene Papelera o el archivo no cabe, se avisa de que sería definitivo y se vuelve a preguntar. | 3 |
| RF-73 | Nada se vacía solo. A los 30 días hay un recordatorio. | 3 |
| RF-74 | Se dice siempre cuánto ocupa la revisión y que ese espacio **aún no está libre**. | 3 |
| RF-75 | Aviso reforzado con código sin subir, proyectos de música, fotos y vídeos sin copia, y carpetas de más de 5 GB o 1.000 archivos. | 3–5 |

## 8. REAPER

| Código | Requisito | Fase |
|---|---|---|
| RF-80 | Al mover un audio, actualizar las rutas de los proyectos que lo usan, también las guardadas dentro de los plugins. | 5 |
| RF-81 | Si un audio lo usa un solo proyecto, proponer llevarlo a su carpeta. Si lo usan varios, proponer una carpeta común. | 5 |
| RF-82 | Dentro de un proyecto, sugerir los audios que ya no se usan. Antes se comprueban los demás proyectos y las copias `.rpp-bak`. | 5 |
| RF-83 | Las copias `.rpp-bak` no se modifican. Si alguna usa el audio que se mueve, se avisa. | 5 |

## 9. Motivación

| Código | Requisito | Fase |
|---|---|---|
| RF-90 | Contador con dos cifras separadas: espacio en revisión y espacio liberado de verdad. | 3 |
| RF-91 | Progreso de la carpeta y resumen al acabar la sesión. | 3 |
| RF-92 | Mapa del disco que pasa de gris a color según se ordena, con el antes y el después. | 6 |
| RF-93 | Rachas y logros. Nunca premian borrar más, sino terminar lo empezado. | 6 |
| RF-94 | Sonidos cortos por decisión, con opción de silenciarlos. | 4 |

## 10. Aspecto

Cartas animadas: una grande en el centro que se inclina y sale volando hacia el lado de la
decisión, con la siguiente asomando por detrás. Fondo oscuro cálido, texto crema y color de
marca menta. Cada decisión tiene su color **y su icono**, para no depender solo del color.

| Código | Requisito | Fase |
|---|---|---|
| RF-100 | Interfaz completa en español e inglés, con cambio de idioma en los ajustes. | 3 |
| RF-101 | Todo se puede hacer con el teclado y con el lector de pantalla. | 3 |
| RF-102 | Si Windows tiene las animaciones desactivadas, las cartas cambian sin moverse. | 3 |

## 11. Ajustes y datos

| Código | Requisito | Fase |
|---|---|---|
| RF-110 | Pantalla de ajustes y, detrás, un archivo `config.toml` comentado que se puede editar a mano. Un valor no válido no impide arrancar: se avisa y se usa el de fábrica. | 3 |
| RF-111 | Base de datos, ajustes e historial en una carpeta junto al programa. | 2 |
| RF-112 | Exportar e importar **lo aprendido**. El otro PC conserva lo importado y suma lo suyo. | 5 |
| RF-113 | Exportar el historial a CSV. | 3 |
| RF-114 | Exportar el escaneo en un CSV con el formato de WinDirStat, e importar los de WinDirStat para preparar reglas. | 4 |

## 12. Rendimiento

Son objetivos. Se miden en cada fase y se publican los resultados reales.

| Qué | Objetivo |
|---|---|
| Primera carta tras pulsar «Empezar» | menos de 2 s |
| De una decisión a la carta siguiente | menos de 50 ms |
| Animación de las cartas | 60 imágenes por segundo |
| Memoria con 2 millones de archivos | menos de 500 MB |
| Arranque de la app | menos de 1 s |

## 13. Futuro: Android

Las cartas nacieron en el móvil, y un teléfono también acumula capturas, descargas y vídeos.

| Código | Requisito | Fase |
|---|---|---|
| RF-120 | Versión para Android con la misma baraja, decidiendo con el dedo. | 10 |
| RF-121 | Ordenar el propio teléfono: cámara, capturas, descargas y archivos de mensajería. | 10 |
| RF-122 | Usar en el móvil lo aprendido en el PC, y al revés, con el mismo archivo de RF-112. | 10 |
| RF-123 | Las mismas garantías: revisión antes de borrar, lotes, deshacer y nada fuera del dispositivo. | 10 |

Para no cerrar esa puerta, desde la primera versión la lógica no depende de Windows y todos los
gestos funcionan también con el dedo.

## 14. Fuera de la primera versión

Android, Mac y Linux, varios usuarios a la vez, sincronización automática entre PCs, discos de red,
desinstalar programas, limpiar el registro y cualquier acción sin el usuario delante.
