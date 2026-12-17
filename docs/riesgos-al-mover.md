# Qué se rompe al mover

Catálogo de riesgos: cómo se detectan, qué hace la app y cómo se comprueba.

## Norma general

Para cada elemento que se quiere mover, la app llega a una de estas conclusiones:

| Resultado | Significa | Qué ve el usuario |
|---|---|---|
| **Libre** | Nada depende de él | Se mueve sin más |
| **Reparable** | Algo depende de él y se sabe arreglar y comprobar | Los cambios exactos, antes de aceptar |
| **Con pasos a mano** | Se puede mover, pero un programa necesitará que le indiques la nueva ruta | Las instrucciones |
| **Bloqueado** | Se rompería, o no se puede saber | El motivo, también en «No se pudieron mover» |

Un reparador solo existe si cumple las cinco condiciones:

1. Guarda una copia del archivo que va a modificar.
2. Enseña los cambios antes de hacerlos.
3. Escribe en un archivo nuevo y sustituye el original de una vez.
4. Comprueba después que **todas** las referencias que resolvían antes siguen resolviendo.
5. Se deshace junto con el movimiento.

Hay dos preguntas distintas y hacen falta las dos: **¿quién apunta a esto?** (mover un audio
rompe el proyecto que lo usa) y **¿a qué apunta esto?** (mover un proyecto rompe sus rutas relativas).

## Catálogo

### Proyectos de REAPER

- **Dónde guarda rutas:** en las líneas `FILE`, en otras como la carpeta de exportación y
  **dentro del estado de los plugins**, codificado en base64. Un sampler, por ejemplo, puede
  guardar ahí la ruta de cada sonido.
- **El error típico:** buscar y reemplazar texto. No ve las rutas en base64 y deja el proyecto
  roto sin ningún aviso.
- **Detectar:** analizar el proyecto completo y descodificar los bloques.
- **Reparar:** las líneas de texto, siempre. Los bloques de plugins, solo con formatos conocidos
  y probados, porque llevan longitudes y cabeceras que deben cuadrar. Un bloque desconocido que
  contiene la ruta afectada **bloquea** el movimiento.
- **Copias `.rpp-bak`:** no se modifican. Se avisa de cuáles quedarán con la ruta antigua.
- **Audios sin usar:** un audio sobra si no aparece en ningún proyecto, ni en sus plugins, ni en
  las copias. Los archivos auxiliares, como `.reapeaks`, siguen a su audio.

### Entornos de Python

- **Detectar:** `pyvenv.cfg`.
- **Qué pasa:** los scripts llevan escrita la ruta absoluta, así que un entorno movido no funciona.
- **Reparar:** no se mueve, se recrea en el destino con la misma versión y los mismos paquetes si
  Python está disponible. El antiguo va a revisión cuando el nuevo funciona. Si no hay Python, bloqueado.

### Repositorios y worktrees de git

- **Detectar:** carpeta `.git`, o archivo `.git` en un worktree.
- **Qué pasa:** un repositorio normal se mueve sin problema; los worktrees guardan rutas
  absolutas en los dos sentidos.
- **Reparar:** `git worktree repair` y comprobar con `git worktree list` y `git status`. Sin git
  instalado, los repositorios con worktrees quedan bloqueados.
- **Aviso reforzado:** cambios sin guardar, commits sin subir o *stashes*.

### Listas de proyectos de otros programas

GitHub Desktop, Unity Hub, editores de código y similares recuerdan dónde está cada proyecto.
**Con pasos a mano:** la app no edita los datos de otros programas. Explica cómo volver a
localizar el proyecto en cada uno.

### Accesos directos

- **Detectar:** índice de los destinos de los `.lnk` del Escritorio, el menú Inicio, la barra de
  tareas y las carpetas escaneadas.
- **Reparar:** reescribir destino, carpeta de inicio e icono con la API de Windows.

### Programas portables

- **Detectar:** un ejecutable con sus librerías al lado que no figura entre los programas
  instalados.
- **Reparar:** mover la carpeta completa, corregir sus accesos directos y crear uno si no había.
- **Bloqueado si** está abierto o si alguna de sus configuraciones contiene la ruta antigua.

### Proyectos de vídeo, foto, juegos y emuladores

Editores de vídeo, catálogos de fotos, motores de juegos y emuladores guardan rutas en formatos
muy distintos. Hasta tener un reparador probado para cada uno, se **detectan y bloquean**. Los
proyectos de Unity y Godot usan rutas relativas por dentro y se mueven enteros, con pasos a mano
para su lanzador.

### Carpetas que esperan los programas

Las que crean los programas en Documentos, y los datos de aplicaciones. **Intocables.** Se
reconocen por una lista y por los programas instalados.

### Carpetas sincronizadas

OneDrive, Google Drive y similares. **Intocables:** moverlas o vaciarlas aquí también afecta a
la nube y a otros dispositivos. Los archivos «solo en línea» no se abren ni para leerlos, porque
eso los descargaría.

### Rutas escritas en configuraciones

Red de seguridad para lo que no está en este catálogo. Antes de mover una carpeta o un programa
se busca su ruta en los archivos de texto cercanos (`.json`, `.ini`, `.xml`, `.bat`…), en sus
variantes con `\`, `\\` y `/`. Si aparece, se enseña dónde y el movimiento queda **bloqueado**.

## Prioridad

| Fase | Entra |
|---|---|
| 3 (MVP) | Detectar todo lo anterior. Solo se mueve lo **libre** |
| 5 | Reparar accesos directos, REAPER, git, programas portables y entornos de Python, en ese orden |
| 9 | Reparadores para programas concretos, según se necesiten |
