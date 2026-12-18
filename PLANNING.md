# Planning

Fases de SwipeSort, qué entrega cada una y cuándo se da por terminada. Los códigos `RF-xx`
remiten a la [especificación](docs/especificacion.md).

| Fase | Qué se consigue | Estado |
|---|---|---|
| 0. Requisitos | Saber qué hay que construir | Terminada |
| 1. Diseño | Especificación, arquitectura, identidad y maqueta | Terminada |
| 2. Motor | Escanear, decidir, apartar y deshacer, sin interfaz | Terminada |
| 3. MVP | **Vaciar Descargas con soltura.** Versión 0.1 portable | En curso |
| 4. Organizar a fondo | Duplicados, todas las vistas previas, varios discos | Pendiente |
| 5. Mover sin romper | Reparar lo que hoy se bloquea | Pendiente |
| 6. Motivación y parecidos | Mapa del disco, rachas, fotos parecidas | Pendiente |
| 7. Empaquetado | Instalación y actualización cómodas, probadas en un PC limpio | Pendiente |
| 8. Versión 1.0 | Publicación con documentación de usuario | Pendiente |
| 9. Iteraciones | Lo que pida el uso real | Pendiente |
| 10. Android | La misma baraja para ordenar el móvil | Futuro |

No se empieza una fase sin cumplir la salida de la anterior.

## Reglas que no se negocian

1. Nada se borra sin permiso explícito, elemento a elemento o lote a lote.
2. Se comprueba el disco real antes de actuar.
3. Todo se puede deshacer mientras no se haya borrado de verdad.
4. Ante la duda, no se mueve y se explica por qué.
5. Nada sale del PC, y en el repositorio no hay datos de nadie.

## Fase 0. Requisitos

- [x] Entrevista con el usuario.
- [x] Catálogo inicial de lo que se rompe al mover.
- [x] Prioridad de la primera versión: vaciar Descargas.

## Fase 1. Diseño

- [x] [Especificación](docs/especificacion.md), [arquitectura](docs/arquitectura.md),
      [riesgos al mover](docs/riesgos-al-mover.md) y [decisiones](docs/decisiones.md).
- [x] Logo e [identidad visual](branding/README.md).
- [x] [Maqueta](docs/maqueta/index.html) de la pantalla principal.
- [x] Visto bueno del usuario a la especificación y a la maqueta.
- [ ] Opiniones de otras personas sobre la maqueta. Pueden llegar durante la fase 2: afectan a la
      interfaz, no al motor.

**Salida:** el usuario aprueba las dos.

## Fase 2. Motor

- [x] Esqueleto del proyecto, con formato, análisis y pruebas automáticas en GitHub desde el primer día.
- [x] Generador de discos de prueba con casos difíciles: rutas largas, enlaces, permisos, archivos en uso.
- [x] Escáner con detección de proyectos y zonas intocables (RF-16, RF-20).
- [x] Base de datos de decisiones (RF-06, RF-111).
- [x] Plan, diario, carpeta de revisión y deshacer (RF-70).
- [x] Modo simulación: calcula y enseña sin tocar nada (`swipesort-cli simular <carpeta>`).
- [x] Las pruebas cortan el proceso en cada paso y el disco siempre se recupera.
- [x] El usuario reconoce como correcto el resumen de una carpeta real. Sobre Descargas, las
      cifras coinciden al número con un recuento hecho por otra vía.

**Salida:** las pruebas cortan el proceso en cada paso y el disco siempre se recupera. La
simulación sobre una carpeta real da un resumen que el usuario reconoce como correcto.

## Fase 3. MVP

- [x] Casos de uso en `swipesort-app`, sin ventana, y la capa fina de Tauri en `desktop`.
- [x] Pantalla de inicio con carpeta, filtros y meta (RF-10 a RF-15).
- [x] Baraja con teclado, botones, arrastre y animación (RF-01 a RF-07).
- [x] Cartas de archivo, grupo, carpeta y proyecto (RF-16 a RF-19).
- [x] Vistas previas de imagen, texto, PDF, audio y vídeo; pistas básicas (RF-30, RF-31, RF-33).
- [x] Destinos por reglas, con la plantilla de temas (RF-40, RF-42, RF-43, RF-45).
- [x] Resumen del lote, revisión y «No se pudieron mover» (RF-04, RF-49, RF-71 a RF-75).
- [x] **Solo se mueve lo que no tiene ningún riesgo.** El resto se muestra bloqueado y con su motivo.
- [x] Español e inglés (RF-100) y ajustes (RF-110).
- [x] Recorrido completo en carpetas inventadas: decidir, corregir el lote, aplicarlo y deshacerlo.
- [x] `.exe` portable publicado como versión 0.1.
- [x] Ajustes de la 0.1.1 tras la primera prueba: reproducir desde la carta, renombrar (RF-09)
  y fechas, origen y propuestas más precisas en la carta.

**Salida:** una sesión real en Descargas, aplicada y deshecha entera, en los dos PCs.

## Fase 4. Organizar a fondo

- Pantalla A/B de duplicados y comprimidos ya extraídos (RF-60 a RF-63).
- Word, Excel, comprimidos, Guitar Pro, REAPER y radiografía (RF-31, RF-32).
- Mover entre discos con verificación (RF-47).
- «Haz lo mismo con los parecidos», mejores nombres, fotos por evento (RF-08, RF-41, RF-44).
- CSV con formato de WinDirStat y preparación de reglas a partir de ellos (RF-114).

**Salida:** un disco secundario ordenado de principio a fin.

## Fase 5. Mover sin romper

- Reparadores de accesos directos, REAPER, git, programas portables y entornos de Python, en
  ese orden (RF-48, RF-80 a RF-83).
- Aprendizaje que se lleva de un PC a otro (RF-112).

**Salida:** por cada reparador, una prueba que mueve, repara, comprueba y deshace, y un caso
real confirmado por el usuario.

## Fase 6. Motivación y parecidos

- Mapa del disco, rachas y logros (RF-92, RF-93).
- Fotos parecidas, versiones de documentos y carpetas repetidas (RF-64).
- Informe de `AppData` (RF-22).

**Salida:** el usuario termina una carpeta grande en varias sesiones sin abandonarla.

## Fase 7. Empaquetado

- Aviso de versión nueva, que instala el usuario cuando quiere.
- Prueba en un Windows 11 recién instalado y sin herramientas de desarrollo.
- Valorar la firma digital para evitar el aviso de Windows.

**Salida:** descargar, abrir y completar una sesión sin ayuda.

## Fase 8. Versión 1.0

- Guía de usuario en español e inglés.
- Revisión de seguridad y de rendimiento frente a los objetivos.
- Página del proyecto con capturas reales hechas con datos inventados.

**Salida:** versión 1.0 publicada.

## Fase 9. Iteraciones

Candidatas: IA opcional para casos dudosos (RF-50), reparadores de más programas, discos de
red y otros idiomas. Se eligen según el uso real.

## Fase 10. Android

- Prueba de viabilidad: qué archivos deja ver y mover Android, y con qué permisos.
- Baraja con gestos para cámara, capturas, descargas y mensajería (RF-120 a RF-123).
- Lo aprendido se lleva entre el PC y el móvil.

**Salida:** un teléfono real ordenado con las mismas garantías que en el PC.

## Riesgos del proyecto

| Riesgo | Cómo se controla |
|---|---|
| Perder datos por un fallo | Diario previo, revisión antes de la Papelera y pruebas que cortan a mitad |
| Romper un proyecto sin que se note | Verificar cada referencia tras mover; bloquear lo que no se entiende |
| Que decidir canse | Lo fácil primero, grupos, sesiones cortas con meta |
| Que Windows avise por ejecutable sin firmar | Explicarlo y publicar la suma SHA-256 |
| Filtrar datos personales en el repositorio | `.gitignore` estricto, datos inventados y comprobación automática |
| Que el alcance crezca sin fin | Salida por fase; lo nuevo va a la fase 9 salvo que desplace a otra cosa |
