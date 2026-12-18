# Arquitectura

Cómo está construido SwipeSort. El qué está en [especificacion.md](especificacion.md).

**En una frase:** un motor en Rust que decide y toca el disco, una interfaz en Svelte que solo
enseña cartas, y Tauri 2 uniendo las dos en un único ejecutable de Windows.

## Vista general

```
┌──────────────────────────── Interfaz (Svelte 5 + TypeScript) ───────────────────────────┐
│  baraja · vista previa · resumen del lote · revisión · historial · ajustes              │
└───────────────▲─────────────────────────────────────────────────────────┬──────────────-┘
        eventos │                                                         │ órdenes
┌───────────────┴──────────────── desktop (Tauri 2) ──────────────────────▼───────────────┐
│  traduce órdenes a los casos de uso de swipesort-app · sin lógica propia                │
└───────────────┬──────────────┬──────────────┬──────────────┬──────────────┬─────────────┘
                ▼              ▼              ▼              ▼              ▼
              scan           preview         risk           ops           store
           recorre el     miniaturas y   detecta y       planifica,     SQLite
             disco        radiografía     repara        ejecuta y
                                                         deshace
                └──────────────┴───────┬──────┴──────────────┴──────────────┘
                                       ▼
                                     domain
                  tipos, reglas, cola y sugerencias · sin disco ni Windows
```

Las flechas son dependencias y solo van hacia abajo. `domain` no depende de nadie, así que
toda la lógica de decisión se prueba en milisegundos y sin tocar un disco.

## Módulos

| Crate | Responsabilidad | No hace |
|---|---|---|
| `swipesort-domain` | Tipos, estados de una carta, orden de la cola, agrupación, zonas intocables, sugerencias y aprendizaje | Entrada/salida |
| `swipesort-scan` | Recorrer carpetas en paralelo, detectar proyectos, leer y escribir CSV de WinDirStat | Decidir |
| `swipesort-windows` | Llamadas a Windows envueltas en funciones seguras: discos, carpetas conocidas, renombrar sin reemplazar, archivos en uso. Es el único con `unsafe` | Decidir |
| `swipesort-store` | Esquema SQLite, migraciones y consultas | Reglas de negocio |
| `swipesort-ops` | Plan, diario, ejecución, verificación, revisión y deshacer. Es el único que cambia el disco | Elegir qué mover |
| `swipesort-risk` | Detectores y reparadores de referencias | Mover archivos |
| `swipesort-preview` | Metadatos, miniaturas, texto y radiografía | Ejecutar contenido |
| `swipesort-app` | Casos de uso de la ventana: sesión, baraja, lote, revisión, historial y ajustes | Saber de Tauri |
| `swipesort-cli` | Simulación por consola: lee una carpeta y cuenta lo que se podría hacer | Cambiar nada |
| `swipesort-fixtures` | Discos de prueba inventados, con los casos difíciles | Usarse fuera de las pruebas |
| `desktop` | Ventana, órdenes y eventos de Tauri, e interfaz en Svelte | Lógica |

```
SwipeSort/
  crates/            los módulos del motor
  desktop/
    src/             interfaz en Svelte
    src-tauri/       aplicación Tauri
  branding/          logo e identidad
  docs/              documentación
  scripts/           comprobaciones del repositorio
```

### Fronteras

Todo cambio en el disco pasa por el *trait* `Disk` de `ops`, que enumera lo único que se puede
pedir: crear o quitar una carpeta vacía, renombrar sin reemplazar nunca, y escribir o quitar el
inventario de la revisión. No existe ninguna función para borrar un archivo del usuario. Además,
`clippy.toml` prohíbe en todo el proyecto las funciones de `std::fs` que modifican el disco; solo
la implementación real de `Disk` y las pruebas pueden saltarse la prohibición, con su motivo.

En las pruebas, `Disk` envuelve el disco real de una carpeta temporal y puede fallar o cortar el
proceso antes o después de cualquier llamada. Se descartó un disco en memoria: no reproduciría las
rarezas de NTFS que más importan (rutas largas, nombres que no son Unicode, enlaces, archivos en
uso). `Trash`, `Clock` y `Hasher` llegarán con la fase que los use, cuando haya dos usos reales.

## Recorrido de una decisión

1. La interfaz envía `decide(card_id, Move { destination })`. Nunca envía rutas sueltas.
2. `domain` valida la transición y `store` la guarda. El disco sigue intacto.
3. Al llegar a 100 decisiones, `ops` construye un **plan** y lo contrasta con el disco real:
   si existe, si tamaño y fecha coinciden, si está en uso, si cabe y si hay riesgos.
4. El usuario revisa el plan, lo corrige y lo confirma.
5. `ops` anota cada operación en el diario, la ejecuta, la verifica y la cierra.
6. Lo que no se pudo hacer va a «No se pudieron mover», con su motivo.

### El diario

Cada operación pasa por `planned → started → done → verified`, o termina en `failed` o
`undone`. La fila `started` se guarda en disco **antes** de tocar el archivo. Si se va la luz, al
arrancar se revisan las operaciones a medias comparando origen y destino, y se terminan o se
revierten. Deshacer es una operación nueva con su propia entrada, no un borrado del historial.

Al revisar una operación a medias se mira primero el origen: si lo que hay allí es lo que se
anotó, no llegó a moverse y vuelve a quedar pendiente. Si está en el destino, se da por hecha. Si
el disco no coincide con ninguno de los dos extremos, se marca como dudosa y no se toca. Si el
disco no está conectado, la operación espera a que vuelva. Lo pendiente nunca se reanuda solo:
el usuario elige seguir o deshacer el lote.

### Mover y apartar

| Caso | Cómo |
|---|---|
| Mismo disco | Renombrado. Instantáneo y atómico. |
| Otro disco | Copiar a un nombre temporal, vaciar a disco, comparar SHA-256, renombrar y apartar el original. |
| Descartar | Renombrado a `SwipeSort-Revisión\<AAAA-MM-DD HH.MM.SS>\` en la raíz del mismo disco, sin subcarpetas. Si un nombre se repite, el segundo pasa a `nombre (2).ext`. Al cerrar el lote se escribe `inventario.txt` con el origen de cada elemento, para poder devolverlo a mano sin SwipeSort. |
| De revisión a la Papelera | `IFileOperation` de Windows, exigiendo que vaya a la Papelera. Si no es posible, se detiene y pregunta. |

Los enlaces simbólicos y las *junctions* se tratan como un elemento: no se recorren, y al
moverlos o apartarlos se actúa sobre el enlace y no sobre su destino.

## Datos

SQLite en modo WAL con un único escritor. Tablas principales:

| Tabla | Guarda |
|---|---|
| `volumes` | Discos por número de serie, no por letra: un USB puede cambiar de `E:` a `F:` |
| `items` | Lo escaneado: ruta, tamaño, fechas, tipo, proyecto al que pertenece y hash si se calculó |
| `sessions` | Carpeta, filtros, meta y progreso |
| `decisions` | Cada decisión con su fecha y hora. Solo se añaden filas |
| `batches`, `operations` | Lotes y diario. Cada operación guarda el sello (tipo, tamaño y fechas) de lo que mueve |
| `references` | Quién usa a quién: proyectos, accesos directos, configuraciones |
| `learned` | Contadores del aprendizaje, por origen |

En la fase 2 existen `decisions`, `batches` y `operations`; un *trigger* impide editar o borrar
decisiones. Las demás tablas llegan con la fase que las usa. Las rutas se guardan relativas a la
raíz de su disco, como texto o, si el nombre no es Unicode válido, tal cual en binario.

Junto al ejecutable, en `data\`: `swipesort.db`, `config.toml` y `logs\`. Si esa carpeta no
admite escritura, la app lo dice y pide otra; no elige una a escondidas.

## Sugerencias y aprendizaje

Primero, **reglas** escritas en un archivo legible. Después, **aprendizaje**: contadores de
cuántas veces cada señal (formato, palabras del nombre, web de origen, carpeta, antigüedad)
terminó en cada destino. Con ellos se calcula una puntuación por destino.

- **Explicable:** se puede decir qué señales pesaron. Por eso contadores y no una red neuronal.
- **Prudente:** con pocos datos o resultados igualados, no sugiere nada.
- **Se suma entre PCs:** los contadores se guardan por PC de origen. Importar sustituye los de
  ese origen y conserva los demás, así que repetir la importación no cuenta doble.

El archivo exportado contiene palabras de nombres reales. Es **personal** y nunca va al repositorio.

## Interfaz

- Svelte 5 y TypeScript estricto, compilados a archivos estáticos. Sin servidor.
- Los tipos de órdenes y eventos se generan desde Rust con `ts-rs`, para que no puedan
  desincronizarse. La CI falla si los de `desktop/src/lib/bindings` no son los generados.
- Hay tres cartas en la mesa. La de arriba sale volando en cuanto se decide, y la respuesta del
  motor llega después: la animación nunca espera al disco. Las peticiones van de una en una.
- Los archivos llegan a la ventana por el protocolo `swipesort`, que solo sirve las cartas
  activas, identificadas por número, y admite rangos para el audio y el vídeo. Los PDF llegan
  como bytes y los dibuja pdf.js, sin ejecutar nada del archivo. La interfaz nunca envía rutas:
  los diálogos de carpetas y el Explorador se abren desde Rust.
- Cuando el escáner encuentra cartas nuevas, avisa con el evento `deck-news`, como mucho una vez
  cada 150 ms.
- Los textos están en `desktop/src/lib/i18n`: el inglés define la forma y el español la cumple,
  así que falta una traducción y no compila.

## Seguridad

| Amenaza | Defensa |
|---|---|
| Un archivo malicioso en la vista previa | Contenido solo mostrado, CSP estricta sin scripts externos, HTML y SVG como texto o imagen plana, límites de tamaño y tiempo al analizar |
| Un comprimido con rutas `..\` | Solo se lista; no se extrae nada |
| Que el archivo cambie entre decidir y aplicar | Se comprueba otra vez justo antes de actuar |
| Un fallo de la interfaz que pida algo peligroso | El motor valida zonas, estados y plan por su cuenta |
| Salida de datos | Ninguna conexión, salvo la consulta de nueva versión en GitHub, que no envía datos del usuario y se puede desactivar |

## Rendimiento

- Recorrido con `FindFirstFileExW` en bloques grandes y varios hilos. La lectura directa de la
  tabla maestra de NTFS es más rápida, pero exige permisos de administrador: se estudiará como
  opción, nunca como requisito.
- Inserciones en SQLite por lotes de miles de filas.
- Hash solo de archivos con el mismo tamaño: primero los extremos y, si coinciden, completo.
- Los hilos de escaneo y hash bajan de prioridad mientras el usuario decide.

## Pruebas

| Nivel | Qué cubre |
|---|---|
| Unitarias | `domain` entero, formatos y casos límite |
| De propiedades | «Aplicar y deshacer deja el disco idéntico», con árboles de archivos y decisiones aleatorios |
| De fallo | La prueba se relanza como otro proceso que muere antes y después de cada llamada al disco, y también en momentos al azar. Después se recupera y se sigue o se deshace, y el disco tiene que quedar como debe. También se cortan el deshacer y la propia recuperación |
| De errores | Cada llamada al disco falla una vez; nada se pierde y deshacer deja el disco como estaba |
| De reparación | Mover, reparar, comprobar que cada referencia resuelve y deshacer |
| De interfaz | Recorridos completos con el teclado |

Los datos de prueba se **generan**. Nunca se copian archivos reales de nadie.

## Preparado para Android

Tauri 2 también compila para Android, así que la versión futura comparte interfaz y `domain`.
Lo que cambia queda detrás de los *traits*: acceso a archivos, papelera y miniaturas. Allí no hay
letras de unidad ni accesos directos, y el sistema exige permiso para ver los archivos. Por eso
`domain` no contiene rutas de Windows ni supone que haya teclado.

## Distribución

Al subir una etiqueta como `v0.1.0`, GitHub Actions compila el `.exe` portable y deja un
borrador de versión con él y su suma SHA-256 ([`release.yml`](../.github/workflows/release.yml)).
Nada es público hasta que una persona revisa el borrador y lo publica.

Windows 11 ya incluye WebView2, así que no hay que instalar nada. Sin firma digital, Windows
mostrará un aviso la primera vez; con la versión 0.1, el README explicará cómo comprobar la
descarga con su suma SHA-256.
