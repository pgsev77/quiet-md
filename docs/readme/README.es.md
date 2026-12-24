<h1 align="center">Quiet</h1>

<p align="center">
  <b>Quiet: notas locales bonitas, ligeras y de alto rendimiento, hechas en Rust.</b><br>
  <b>Hecha para que personas y agentes trabajen juntos.</b><br>
  Tus notas son archivos normales en tu propio ordenador. Nativa, hecha con Rust + GPUI; sincroniza con Quiet o con un servidor propio, y los agentes de IA leen y escriben tus notas con el comando <code>quiet</code>. Gratis y de código abierto.
</p>

<p align="center">
  <b>Sincroniza gratis con tu propia cuenta de Cloudflare</b>: sin tarjeta de crédito, y la web también se conecta. <a href="../../cloud/selfhost/README.md">Alójalo tú mismo en un clic →</a>
</p>

<p align="center">
  <a href="../../README.md">English</a> · <a href="../../README.zh-CN.md">简体中文</a> · <a href="README.zh-TW.md">繁體中文</a> · <a href="README.ja.md">日本語</a> · <a href="README.ko.md">한국어</a> · Español · <a href="README.fr.md">Français</a>
</p>

<p align="center">
  <a href="https://github.com/s1dashu/quiet-md/releases/latest"><img src="https://img.shields.io/github/v/release/s1dashu/quiet-md?label=release&color=2f6feb" alt="Última versión"></a>
  <a href="https://github.com/s1dashu/quiet-md/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/s1dashu/quiet-md/ci.yml?branch=main&event=schedule&label=CI" alt="Estado de CI"></a>
  <img src="https://img.shields.io/badge/platform-macOS%20%7C%20Windows%20%7C%20Linux-lightgrey" alt="macOS, Windows y Linux">
  <img src="https://img.shields.io/badge/built%20with-Rust%20%2B%20GPUI-dea584?logo=rust" alt="Hecha con Rust y GPUI">
  <a href="../../LICENSE"><img src="https://img.shields.io/github/license/s1dashu/quiet-md?color=green" alt="Licencia MIT"></a>
  <img src="https://img.shields.io/badge/status-beta-orange" alt="Beta">
</p>

<p align="center">
  <a href="https://download.quiet.md/latest/quiet-md-macos-arm64.dmg"><img src="../../docs/images/download-macos.svg" height="56" alt="Descargar para macOS"></a>
  &nbsp;
  <a href="https://download.quiet.md/latest/quiet-md-windows-x64-setup.exe"><img src="../../docs/images/download-windows.svg" height="56" alt="Descargar para Windows"></a>
  &nbsp;
  <a href="https://download.quiet.md/latest/quiet-md-x86_64.AppImage"><img src="../../docs/images/download-linux.svg" height="56" alt="Descargar para Linux"></a>
</p>

<p align="center">
  <a href="https://quiet.md/?lang=en"><b>Sitio web</b></a> ·
  <a href="#descarga"><b>Descarga</b></a> ·
  <a href="#funciones">Funciones</a> ·
  <a href="#rendimiento">Rendimiento</a> ·
  <a href="../../CONTRIBUTING.md">Contribuir</a>
</p>

<p align="center">
  <img src="../../docs/images/readme-home.webp" width="100%" alt="Quiet sobre una pradera en pixel art: la barra lateral muestra las carpetas y la página de la carpeta principal presenta cada carpeta como una pila de tarjetas de notas con imágenes.">
</p>

> [!NOTE]
> Quiet está en **beta** y cambia rápido. Si encuentras un error o tienes una idea, [abre un issue](https://github.com/s1dashu/quiet-md/issues). Por ahora preferimos issues antes que pull requests: tenemos poco tiempo para revisar PR.

## Por qué Quiet

**📁 Tus notas son archivos, sin más.** No necesitas cuenta: si no activas la sincronización, por defecto nada sale a la red (salvo la comprobación opcional de actualizaciones, los recuentos de uso anónimos que la app y la herramienta de línea de comandos `quiet` envían una vez al día —solo recuentos, como cuántas veces se abrió la app, enviados con la versión, el sistema operativo, la arquitectura de CPU y un id aleatorio; se desactivan en Ajustes › Red y privacidad › Estadísticas de uso anónimas—, un informe de fallo la próxima vez que Quiet se abre tras cerrarse por un error —solo dónde falló, la versión y el sistema, nunca tus documentos; se desactiva en Ajustes › Red y privacidad › Enviar informes de fallos— y las fuentes que tú provocas: la manuscrita para chino, japonés y coreano la primera vez que una pizarra la necesita, y una fuente de documento descargable cuando la eliges). Cada carpeta de la barra lateral es una carpeta real de tu disco, y cada nota es un archivo con el nombre de su título: `.md` para Markdown y `.xml` para documentos enriquecidos. Sincronízalas con iCloud, Git o lo que prefieras. Si algún día dejas Quiet, tus archivos siguen exactamente donde estaban.

**⚡ Nativa, y rápida.** Toda la interfaz la dibujan en la GPU Rust y [GPUI](https://www.gpui.rs/). Sin Electron, sin WebView. En una nota de un millón de caracteres, escribir cuesta unos 5 ms por fotograma, y una pantalla de 120 Hz da 8,3.

**✍️ Escribe y dibuja en el mismo sitio.** Teclea `#`, `-`, `[]` o `>` y el Markdown se formatea solo. Cuando las palabras no bastan, pon una pizarra dentro de la nota. Las notas enriquecidas se guardan en el formato DocxXML de Feishu (Lark), así que al pegar desde Feishu o desde una página web se conserva la estructura.

## Funciones

### Escribir

<p align="center">
  <img src="../../docs/images/readme-write.webp" width="100%" alt="Una nota larga abierta en Quiet, con encabezados, fórmulas en línea y una tabla de concentraciones de iones.">
</p>

Encabezados, listas, tareas, citas, avisos destacados, columnas, tablas con celdas combinadas, código con resaltado de sintaxis, fórmulas LaTeX, imágenes, archivos y portadas. Los atajos de Markdown funcionan mientras escribes y el menú `/` tiene todo lo demás. Menciona otra nota para enlazarla; esa nota mostrará sus referencias inversas. Las bases de datos guardan registros con campos de selección, fecha, número, fórmula, búsqueda y relación, en vistas que filtras, ordenas y agrupas; cada celda de una columna Notas es una nota de verdad. El menú … tiene Modo concentración y Modo máquina de escribir, ⌘⇧F activa Enfoque de párrafo, y Visualización › Acercar agranda solo el texto.

### Dibujar

<p align="center">
  <img src="../../docs/images/readme-board.webp" width="100%" alt="Una pizarra en Quiet: imágenes y mapas dispuestos con etiquetas manuscritas, cajas y flechas que los unen.">
</p>

Las pizarras son un tablero portado de Excalidraw: formas, flechas que siguen unidas, trazo libre, texto, notas adhesivas, marcos e imágenes. Ponla dentro de una nota o guárdala como archivo `.excalidraw`, que excalidraw.com abre directamente. Haz zoom pellizcando en el trackpad; una pizarra con 10.000 formas sigue fluida.

### Organiza en carpetas de verdad

La barra lateral agrupa tus carpetas de primer nivel; al abrir una, su página muestra las subcarpetas como pilas de sus páginas y la vista de lista ordena por cualquier columna. Añade cualquier carpeta del ordenador con **Añadir carpeta** y se usa donde está. Mantén una nota sobre una carpeta y se abrirá sola; las carpetas pueden ir dentro de otras carpetas, las páginas y carpetas pasan de una carpeta de primer nivel a otra, y cada movimiento se puede deshacer. Fija notas arriba en la barra lateral, busca en todos los títulos y líneas desde el icono de búsqueda o con `⌘ J`, y busca y reemplaza dentro de una nota, también con expresiones regulares. Las notas eliminadas esperan en la papelera los días que elijas. Un archivo Markdown abierto por separado se abre en una pestaña nueva y se edita donde está.

### Trae tus notas

Importar desde otra app… (en el menú Archivo) busca en el ordenador tus bibliotecas de Obsidian, Logseq, iA Writer y Typora y tus espacios de trabajo de SiYuan, y los copia sin tocar los originales. Los `[[enlaces wiki]]` de Obsidian siguen funcionando: haz clic en uno para abrir la nota a la que apunta. Más adelante, arrastra archivos y carpetas Markdown a la página de una carpeta o directamente a una carpeta de la barra lateral. Las notas vuelven a salir como Markdown o PDF, o directas a la impresora.

### Y además

- **Historial de versiones**: cada nota guarda instantáneas al guardarse (20 por defecto, hasta 30). Abre una para ver en su sitio qué cambió, restáurala con un clic o ponle nombre.
- **Notas rápidas**: en macOS, un atajo global (`⌥ Espacio` por defecto) abre una pequeña ventana de nota sobre cualquier app.
- **Tu aspecto**: cuatro estilos integrados —Craft, Feishu, Notion y Obsidian—, cada uno con variante oscura, o tu propio CSS ([docs/THEMES.md](../../docs/THEMES.md)). Elige la fuente de la interfaz y la de los documentos.
- **Tus teclas**: pulsa `⌘ /` para ver todos los atajos y reasignar o borrar cualquiera. En Windows y Linux, Ctrl sustituye a ⌘ y Alt a ⌥.
- **Línea de comandos y agentes**: la herramienta `quiet`, incluida en la app, permite que agentes de IA como Claude Code o Codex lean y editen tu biblioteca con el mismo motor que la app. Ajustes › Agentes te da una línea para pegarle a tu agente, que se instala solo; en macOS instala la herramienta con un clic. Más detalles en el [README en inglés](../../README.md#work-with-agents).
- **Quiet en Codex y Claude**: con el plugin de Quiet (`codex plugin marketplace add s1dashu/quiet-md`; en Claude Code, `claude plugin marketplace add s1dashu/quiet-md`), Quiet se abre en el panel lateral de la conversación de Codex y edita los mismos archivos que la app de escritorio: documentos, tablas de datos y pizarras. Selecciona un pasaje, filas de una tabla o formas de una pizarra y pulsa «Preguntar a Codex» para citarlos en el mensaje, con su ubicación. Más en [integrations/codex](../../integrations/codex/README.md).
- **Tu idioma**: inglés, chino simplificado, chino tradicional, japonés, coreano, español, francés, árabe y turco. El árabe une sus letras y se escribe de derecha a izquierda.
- **Limpieza**: El menú ⋯ de cada carpeta en Ajustes › Sincronización encuentra las imágenes y archivos que ya no usa ninguna nota y los retira cuando lo confirmas.
- **Actualizaciones**: las versiones nuevas se instalan desde la propia app tras verificar su firma. Las comprobaciones automáticas se pueden desactivar.

## Hoja de ruta

- [x] Documentos enriquecidos: encabezados, listas, avisos destacados, tablas, columnas, código, fórmulas, imágenes y archivos
- [x] Archivos Markdown, abiertos y editados donde están
- [x] Pizarras: diagramas y bocetos a mano alzada, dentro de las notas o por separado
- [x] Abre cualquier carpeta donde está, una junto a otra en la barra lateral
- [x] Importa desde Obsidian, Logseq, SiYuan (sus bases de datos como tablas de datos), Typora, iA Writer y cualquier carpeta de Markdown
- [x] Modos de escritura: concentración, máquina de escribir y enfoque de párrafo
- [x] Temas, modo oscuro y nueve idiomas
- [x] Una CLI `quiet` y una skill para agentes de IA
- [ ] Bases de datos (en curso)
- [ ] Diagramas Mermaid (en curso)
- [ ] Móviles: iPhone, iPad y Android (en curso)
- [ ] Sincronización entre dispositivos (en curso)
- [x] Propiedades de documento
- [ ] Recortes web

## Descarga

<p align="center">
  <a href="https://download.quiet.md/latest/quiet-md-macos-arm64.dmg"><img src="../../docs/images/download-macos.svg" height="56" alt="Descargar para macOS"></a>
  &nbsp;
  <a href="https://download.quiet.md/latest/quiet-md-windows-x64-setup.exe"><img src="../../docs/images/download-windows.svg" height="56" alt="Descargar para Windows"></a>
  &nbsp;
  <a href="https://download.quiet.md/latest/quiet-md-x86_64.AppImage"><img src="../../docs/images/download-linux.svg" height="56" alt="Descargar para Linux"></a>
</p>

| Plataforma | Paquete | Requisitos |
|---|---|---|
| **macOS** (Apple Silicon) | [quiet-md-macos-arm64.dmg](https://download.quiet.md/latest/quiet-md-macos-arm64.dmg) | macOS 13 o posterior |
| **Windows** (x64) | [quiet-md-windows-x64-setup.exe](https://download.quiet.md/latest/quiet-md-windows-x64-setup.exe) | Windows 10 versión 1809 o posterior |
| **Windows** (x64, portable) | [quiet-md-windows-x64-portable.zip](https://download.quiet.md/latest/quiet-md-windows-x64-portable.zip) | Windows 10 versión 1809 o posterior |
| **Linux** (x86_64, experimental) | [quiet-md-x86_64.AppImage](https://download.quiet.md/latest/quiet-md-x86_64.AppImage) | glibc 2.35 o posterior (Ubuntu 22.04 o más reciente) |
| **Linux** (x86_64, experimental) | [quiet-md_amd64.deb](https://download.quiet.md/latest/quiet-md_amd64.deb) | Debian/Ubuntu x86_64 |
| **macOS** (Intel) | [quiet-md-macos-x86_64.dmg](https://download.quiet.md/latest/quiet-md-macos-x86_64.dmg) | macOS 13 o posterior |

- **macOS**: abre el `.dmg`, arrastra Quiet al acceso directo de Aplicaciones que hay al lado y ábrela desde Aplicaciones. La app y la imagen de disco están firmadas y notarizadas por Apple. El `.zip` de la página de Releases contiene la misma app; es lo que descargan las actualizaciones integradas. También puedes instalarla con Homebrew: `brew install --cask quiet-md` (también pone `quiet` en tu PATH).
- **Windows**: ejecuta el instalador. Por defecto se instala solo para el usuario actual, y desinstalarla nunca borra tus notas. Si aparece SmartScreen en el primer arranque, haz clic en **Más información → Ejecutar de todas formas**.
- **Windows portable**: descomprime el ZIP y ejecútala, sin instalar nada. Los ajustes, los registros, las cachés y tu sesión de sincronización se guardan en una carpeta `data` junto al programa, así que puedes llevar la carpeta entera en un USB o a otro ordenador (tu sesión va con ella: ciérrala antes de dársela a otra persona); tu biblioteca sigue en la carpeta que elegiste. No se actualiza sola: descomprime un ZIP más reciente encima.
- **Linux** (experimental): `chmod +x quiet-md-*.AppImage` y ejecútala; sin FUSE, añade `--appimage-extract-and-run`. La AppImage admite actualizaciones desde la app a partir de la 0.1.10; las versiones de Linux anteriores necesitan una instalación manual una sola vez. Por ahora solo se ha probado a mano en Omarchy con Wayland; consulta las [notas para Linux](../../CONTRIBUTING.md#linux-experimental).
- **Linux .deb** (Debian, Ubuntu): `sudo apt install ./quiet-md_*_amd64.deb`; incluye la herramienta de línea de comandos `quiet`. El .deb no se actualiza desde la app: instala un .deb más reciente encima, o usa la AppImage para las actualizaciones desde la app.
- **Arch Linux**: descarga `quiet-md-bin-*-x86_64.pkg.tar.zst` de la [última versión](https://github.com/s1dashu/quiet-md/releases/latest) y ejecuta `sudo pacman -U ./quiet-md-bin-*-x86_64.pkg.tar.zst`; incluye la herramienta de línea de comandos `quiet`. No se actualiza desde la app: instala el paquete de la siguiente versión de la misma forma. El `quiet-md-bin` del AUR está desactualizado hasta que podamos hacernos cargo de él (el registro en el AUR está en pausa).

También puedes descargarla desde [quiet.md](https://quiet.md/?lang=en). Todas las versiones y sus sumas SHA-256 están en [GitHub Releases](https://github.com/s1dashu/quiet-md/releases).

En el primer arranque, Quiet abre directamente una carpeta **Quiet Notes** en tus Documentos (o la carpeta `Quiet.md` que creó una versión anterior) con la guía **Getting started**: un recorrido de diez minutos por las funciones principales. Nunca sobrescribe las notas que ya tengas. Añade otras carpetas o trae notas de otras apps cuando quieras, desde el menú Archivo.

## Sincroniza a través de tu propio servidor

¿Prefieres no usar una cuenta de Quiet? Pon el servicio de sincronización de Quiet en tu propia cuenta de Cloudflare. El plan gratuito basta, no hace falta cuenta de Quiet ni inicio de sesión con Google, y tus archivos solo pasan por tu cuenta.

1. En Quiet, en un ordenador, abre Ajustes › Sincronización › **Tu propio servidor** › Desplegar en Cloudflare. **Abrir Cloudflare** crea un token de API con los permisos ya puestos. Pégalo y elige **Desplegar**. Tarda unos 20 segundos y el ordenador queda conectado.
2. En otro ordenador, elige **Añadir dispositivo** en este y pega en la misma página el enlace que da.

En China continental, `workers.dev` no es accesible: al desplegar, indica un nombre de host de un dominio que tengas en Cloudflare. Desde la línea de comandos: `quiet sync deploy --token-stdin < token.txt` y luego `quiet sync pair`. También hay un botón [Deploy to Cloudflare](https://deploy.workers.cloudflare.com/?url=https://github.com/s1dashu/quiet-md/tree/main/cloud/selfhost), y los detalles están en [cloud/selfhost](../../cloud/selfhost/README.md).

## Rendimiento

Tiempo de procesamiento por fotograma a lo largo de 100 operaciones seguidas en un documento mixto de **1 millón de caracteres** y 549 capítulos:

| Operación | P50 | P95 |
|---|---:|---:|
| ⌨️ Escribir | **5.06 ms** | 5.78 ms |
| ⌫ Retroceso | **4.99 ms** | 5.55 ms |
| 🖱️ Desplazarse | **2.08 ms** | 4.14 ms |

Una pantalla de 120 Hz da 8.3 ms a cada fotograma. Incluso en el P95 de un documento de un millón de caracteres sobra margen.

| | |
|---|---|
| Descarga para macOS | ~18 MB |
| Instalador para Windows | ~14 MB |
| En ejecución | Sin WebView, sin Electron, sin servicios en segundo plano |

<sub>Apple M5 Pro / 48 GiB, macOS 26.5, compilación release. Metodología y scripts para reproducirlo: [docs/PERFORMANCE.md](../../docs/PERFORMANCE.md).</sub>

## Colaboradores

Gracias a todas las personas que han ayudado a construir Quiet. Los issues son bienvenidos; por ahora los preferimos a los pull requests. Cómo compilar, probar y las convenciones de código están en [CONTRIBUTING.md](../../CONTRIBUTING.md).

[![Colaboradores](https://raw.githubusercontent.com/s1dashu/quiet-md/contributors-assets/docs/images/contributors.svg?v=1)](https://github.com/s1dashu/quiet-md/graphs/contributors)

## Novedades recientes

- **0.2.17** (25 dic) En el escritorio, elige Tres columnas en Ajustes → Apariencia → Diseño de la ventana para ver las carpetas, la lista de notas y el texto a la vez. Mejoras al pegar imágenes web, reproducir GIF, actualizar imágenes en la pizarra, guardar tablas Markdown, importar enlaces y el orden de los subdocumentos de SiYuan y exportar enlaces PDF en Linux.
- **0.2.16** (22 dic) Los archivos grandes se abren antes, la escritura es más fluida y las notas se abren en pestañas nuevas por defecto.
- **0.2.15** (21 dic): una imagen copiada sola se pega como imagen en otras aplicaciones, también fotos grandes e imágenes de la web; las cuentas atrás con aviso envían una notificación del sistema al terminar; un salto de línea en una celda ya no se superpone; chino en el texto de las pizarras en Windows; vuelve la animación al pasar sobre las tarjetas de carpetas.
- **0.2.14** (20 dic): vista previa de archivos .html; inserta otra página y edítala ahí mismo; copiar formato; las imágenes junto a su página, en una carpeta «nombre.assets»; varios cursores; subida de imágenes con PicGo; escribir sigue siendo rápido en páginas de un millón de caracteres; PDF e impresión en Linux; la sincronización pasa del cifrado de extremo a extremo a la autenticación por cuenta, sin afectar a las versiones anteriores.
- **0.2.13** (18 dic): bloquea documentos y carpetas; escribir es casi el doble de rápido y los paquetes ocupan un tercio menos; las carpetas se exportan como zip; la sincronización ya no pierde un cambio sin avisar; con la búsqueda de actualizaciones desactivada, Quiet no se conecta a internet (#771); `quiet window` y `quiet render`.
- **0.2.12** (14 dic): una línea [TOC] muestra el índice; marca por dónde lees y vuelve a abrir donde lo dejaste; el texto de derecha a izquierda se ve bien; sumas, cursor suave y números de página opcionales.
- **0.2.11** (13 dic): abrir una pizarra ya no cierra Quiet en macOS 26 y 27; recordatorios en Windows y Linux; corrector ortográfico desactivado por defecto; las actualizaciones reinician en un instante; también se pueden fijar carpetas.
- **0.2.10** (11 dic): cifrar una biblioteca grande ya no vuelve a empezar; botón de orden con Carpetas primero; pegar desde chats de IA ya no añade líneas en blanco de más.
- **0.2.9** (11 dic): corrección urgente de la 0.2.8: las carpetas cuyo paso al cifrado se interrumpió vuelven a sincronizarse; los gráficos de la pizarra en el borde de un marco ya no se recortan.
- **0.2.8** (11 dic): sincronización gratis con tu propia cuenta de Cloudflare; plugins para Codex y Claude; pizarras a la par de Excalidraw; plantillas; un .deb para Linux y una versión portable para Windows.
- **0.2.7** (11 dic): bandeja del sistema en Windows y Linux; emoji Fluent 3D en todos los escritorios; un nombre y una imagen propios; las novedades en Ajustes.
- **0.2.6** (10 dic): una vista de tabla para carpetas; etiquetas, alias y fechas en las propiedades; los bloques HTML y los .mdx se conservan tal cual; filas y columnas de tabla que se arrastran.
- **0.2.5** (9 dic): Ajustes › Sincronización más sencillo; conflictos que se resuelven en un solo sitio; historial de versiones con quién hizo cada cambio; sincronización más rápida.
- **0.2.4** (9 dic): pestañas y paneles divididos; comentarios; corrector ortográfico; una vista en mosaico para las imágenes; una primera sincronización mucho más rápida; una beta para Android.
- **0.2.3** (5 dic): corrige el inicio de sesión con Google para la sincronización en el escritorio, que fallaba en 0.2.2.
- **0.2.2** (5 dic): sincronización entre dispositivos (beta); modo Vim; búsqueda por pinyin; casi nada de CPU en reposo; Markdown conservado con mucha más fidelidad.
- **0.2.1** (1 dic): la app pasa a llamarse Quiet; las bibliotecas grandes usan mucha menos memoria; correcciones de lo que se reportó tras la 0.2.0.
- **0.2.0** (28 nov): las carpetas pasan a ser el nivel superior; bases de datos para todos; modos Concentración, Máquina de escribir y Enfoque de párrafo; la línea de comandos `quiet`; una interfaz nueva basada en shadcn/ui.
- **0.1.14** (22 nov): buscar y reemplazar con expresiones regulares; los `[[enlaces wiki]]` de Obsidian abren su nota; interfaces en turco y en árabe de derecha a izquierda; elige las fuentes de la interfaz y de los documentos; limpia imágenes y archivos sin usar; búsqueda y borrado masivo más rápidos en bibliotecas grandes.
- **0.1.13** (17 nov): pizarras, portadas de Excalidraw, dentro de una nota o como archivo `.excalidraw`; historial de versiones en cada nota; interfaces en francés y árabe; Copiar como Markdown; las imágenes pegadas desde la web se guardan en la biblioteca.
- **0.1.12** (14 nov): arrastra archivos desde el Finder directamente a las carpetas de la barra lateral; tarjetas de Inicio con esquinas continuas; Abrir en el Finder; un ancho mínimo de ventana que deja sitio a la nota.
- **0.1.11** (13 nov): la biblioteca pasa a ser carpetas reales con archivos nombrados por su título, migrada automáticamente con copia de seguridad; un nuevo primer arranque con importación desde Obsidian; interfaces en japonés, español y coreano; fórmulas en bloque en Markdown; arranque más rápido y menos memoria.
- **0.1.10** (10 nov): elige un tipo de documento en el menú Nuevo; las tablas anchas se desplazan en horizontal; Markdown conserva la alineación de columnas.
- **0.1.9** (8 nov): correcciones para Cmd+Q en macOS, los botones de ventana en Windows y las selecciones ocultas por los resaltados.
- **0.1.8** (9 nov): edita archivos Markdown locales en su sitio; carpetas anidadas con arrastre y deshacer; menos memoria para imágenes; un AppImage experimental para Linux.
- **0.1.7** (6 nov): guardado en varias ventanas y recuperación de conflictos más seguros; las exportaciones a Markdown conservan los adjuntos en línea.
- **0.1.6** (6 nov): escritura y cambio de ventana más fluidos, tablas más anchas, ⌥ Space para notas rápidas en macOS; pegar imágenes, exportar a PDF e imprimir en Windows.
- **0.1.5** (5 nov): pasa a llamarse Quiet.md; gestiona varios documentos a la vez; vacía la Papelera de una vez.
- **0.1.4** (5 nov): actualizaciones desde la app, verificadas por firma; modo oscuro en todos los temas.
- **0.1.3** (4 nov): texto de la barra lateral legible cuando macOS está en modo oscuro.
- **0.1.2** (4 nov): los menús y atajos estándar de macOS; el icono del Dock vuelve a abrir una ventana.
- **0.1.1** (3 nov): primera versión para Windows x64.

Las notas completas de cada versión están en [Releases](https://github.com/s1dashu/quiet-md/releases).

## Licencia

El código se publica bajo la licencia [MIT](../../LICENSE). El código, las fuentes y los recursos de terceros se enumeran en [THIRD_PARTY.md](../../THIRD_PARTY.md).

Lo siguiente no está cubierto por la licencia MIT y debe sustituirse en los forks:

- Los iconos de Nucleo de `assets/icons/` (82) y `assets/editor-icons/` (24) están bajo una licencia comercial de Nucleo. No los extraigas ni los redistribuyas por separado.
- El nombre “Quiet” y el icono de la app.

## Star History

<a href="https://www.star-history.com/#s1dashu/quiet-md&type=date">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/svg?repos=s1dashu/quiet-md&type=date&theme=dark" />
    <img alt="Star History Chart" src="https://api.star-history.com/svg?repos=s1dashu/quiet-md&type=date" />
  </picture>
</a>
