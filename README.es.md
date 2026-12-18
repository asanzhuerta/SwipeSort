<p align="center">
  <img src="branding/logo.svg" alt="" width="112">
</p>

<h1 align="center">SwipeSort</h1>

<p align="center">
  <strong>Ordena tu disco como si fuera Tinder.</strong><br>
  Carta a carta: se queda, se mueve o se aparta, con las flechas del teclado.
</p>

<p align="center">
  <img alt="Estado: en desarrollo" src="https://img.shields.io/badge/estado-en_desarrollo-3ddbb0">
  <a href="LICENSE"><img alt="Licencia MIT" src="https://img.shields.io/badge/licencia-MIT-1d1a16"></a>
  <a href="README.md"><img alt="Read it in English" src="https://img.shields.io/badge/read_it_in-English-1d1a16"></a>
</p>

<p align="center">
  <img src="docs/capturas/carta-es.webp" alt="Maqueta: una carta con una foto, su tamaño y fecha, el aviso de que es la única copia y la carpeta a la que iría" width="880">
</p>

> [!NOTE]
> Ya está la versión 0.1: ordena una carpeta carta a carta y solo mueve lo que no tiene ningún
> riesgo. Reparar vínculos llegará después, y las imágenes son de una maqueta con archivos
> inventados.

## Qué hará

- **Repasar una carpeta desordenada carta a carta,** con una vista previa de verdad y el contexto
  necesario para decidir: de dónde salió, quién lo usa y si podrías recuperarlo.
- **Construir una estructura de carpetas con sentido,** por temas, aprendiendo de lo que decides.
- **Avisar antes de romper algo.** Mover un audio puede romper un proyecto de REAPER, y mover una
  carpeta, un acceso directo, un entorno de Python o un worktree de git. SwipeSort encuentra esos
  vínculos, repara los que puede comprobar y bloquea el resto explicando el motivo.
- **No borrar nunca a tus espaldas.** Lo que descartas espera en una carpeta de revisión y después
  va a la Papelera, y tú confirmas los dos pasos. Hasta entonces todo se puede deshacer.
- **Quedarse en tu ordenador.** Sin cuenta, sin telemetría y sin subir nada.

| ← | ↓ | ↑ | → |
|:---:|:---:|:---:|:---:|
| Fuera | Luego | Mover | Se queda |

<table>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/capturas/duplicado-es.webp" alt="Maqueta: dos PDF idénticos lado a lado, marcados como A y B">
      <strong>Duplicados, lado a lado.</strong> Comparados por contenido, no por nombre.
    </td>
    <td width="50%" valign="top">
      <img src="docs/capturas/proyecto-es.webp" alt="Maqueta: un proyecto de REAPER que no se puede mover, con el motivo">
      <strong>Un proyecto es una sola carta,</strong> y se bloquea si moverlo lo rompería.
    </td>
  </tr>
</table>

## Descarga

Descarga el `.exe` portable de la [última versión](https://github.com/asanzhuerta/SwipeSort/releases/latest).
No se instala en Windows 11 y guarda sus datos en una carpeta `datos` a su lado.

Todavía no tiene firma digital, así que Windows puede avisar la primera vez que lo abras: en
**Más información** está **Ejecutar de todas formas**. Para comprobar la descarga, compara su
suma con el archivo `.sha256` de la versión:

```powershell
Get-FileHash .\SwipeSort-*-portable.exe -Algorithm SHA256
```

## Prueba la maqueta

**[Ábrela en el navegador](https://asanzhuerta.netlify.app/projects/swipesort/maqueta.html?lang=es)**.
Funciona con las flechas, el ratón o el dedo, y no toca ningún archivo. Su código está en
[`docs/maqueta`](docs/maqueta/index.html), y las opiniones son bienvenidas como
[issues](https://github.com/asanzhuerta/SwipeSort/issues).

## Hacia dónde va

La primera versión, para Windows 11, se centra en vaciar la carpeta Descargas con comodidad.
Después vendrá reparar vínculos y, más adelante, Android. Está todo en el [planning](PLANNING.md)
y en la documentación:

- [Especificación](docs/especificacion.md): qué hace y cómo se comporta.
- [Arquitectura](docs/arquitectura.md): cómo está construido.
- [Qué se rompe al mover](docs/riesgos-al-mover.md): cómo se detecta y se repara.
- [Decisiones](docs/decisiones.md): qué se eligió y por qué.

Hecho con Rust, [Tauri 2](https://tauri.app), Svelte 5 y SQLite.

## Contribuir

Ideas y opiniones son bienvenidas en [Issues](https://github.com/asanzhuerta/SwipeSort/issues).
Las normas del código están en [CONTRIBUTING.md](CONTRIBUTING.md), en inglés. Por favor, no
adjuntes nunca escaneos, rutas ni nombres de archivos reales.

## Licencia

[MIT](LICENSE)
