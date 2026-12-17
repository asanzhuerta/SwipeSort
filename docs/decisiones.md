# Decisiones

Las que condicionan el proyecto, con su motivo. Si una cambia, se añade otra que la sustituye;
no se borra la anterior.

| N.º | Decisión | Por qué | A cambio de |
|---|---|---|---|
| 1 | **Rust y Tauri 2** para la aplicación | Motor nativo y sin pausas, arranque inmediato, ejecutable pequeño y errores de memoria descartados al compilar, que importa en un programa que mueve archivos | Integrar funciones de Windows cuesta más que en C# |
| 2 | **Svelte 5 y TypeScript** para la interfaz | Poco código, animaciones fluidas y sin biblioteca en tiempo de ejecución apreciable | Menos componentes hechos que en React |
| 3 | **SQLite** para decisiones e historial | Un solo archivo, transacciones reales y aguanta cortes de luz | Un único escritor a la vez, suficiente aquí |
| 4 | **Lotes de 100** con resumen, en lugar de aplicar al momento | Mantiene el ritmo sin renunciar a revisar antes de tocar el disco | Lo decidido no se ve en el Explorador hasta aplicar |
| 5 | **Revisión propia antes de la Papelera** | Conserva la ruta original y separa decidir de borrar | No libera espacio hasta el final, y la app lo dice |
| 6 | **Contadores explicables** para aprender, no una red neuronal | Funcionan sin internet, explican cada sugerencia y se suman entre PCs | Entienden el nombre y el contexto, no el significado del contenido |
| 7 | **Bloquear lo que no se entiende** | Un «no» con motivo molesta menos que un proyecto roto | Algunas cosas seguras quedarán bloqueadas al principio |
| 8 | **Sin editar datos de otros programas** | Cambian de formato sin avisar | El usuario tiene que volver a localizar algunos proyectos |
| 9 | **Estructura por temas**, no por tipos de archivo | Es como el usuario busca sus cosas | Necesita aprender más que una regla por extensión |
| 10 | **Portable, con los datos al lado** | Se copia o se elimina entero, sin restos | No funciona desde una carpeta sin permiso de escritura |
| 11 | **Licencia MIT y repositorio público** | Sencilla y conocida | Cualquiera puede hacer una versión cerrada |
| 12 | **Solo Windows 11** en la primera versión | Es donde se va a usar y permite aprovechar sus funciones | Otros sistemas tendrán que esperar |
| 13 | **Android como siguiente plataforma** | Un móvil también hay que ordenarlo, y Tauri permite compartir interfaz y lógica | La lógica no puede apoyarse en nada propio de Windows |
