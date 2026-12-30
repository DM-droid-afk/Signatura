# Signatura

**Taller de libros _local-first_ para escribir, organizar, maquetar y exportar libros completos.**
Novelas, ensayos, memorias, manuales técnicos o tesis: todo vive en una carpeta portátil en tu disco, sin cuentas, sin nube y sin suscripciones.

> 🌐 Web oficial y descargas: **<https://signatura.site.je/>**
> Las actualizaciones se publican allí; este repositorio sólo sirve para desarrollar el proyecto y comprobar si hay una versión nueva.

---

## ✨ Qué hace

- **Estructura editorial de verdad**: partes, capítulos, escenas y notas en un árbol con recuento de palabras por nodo.
- **Editor enriquecido** (TipTap): formato limpio, títulos, citas, tablas e imágenes incrustadas, con tipografía de libro y modo zen sin distracciones.
- **Panel del libro**: metadatos (título, subtítulo, autoría, editorial, año), progreso de escritura y referencias.
- **Diseño y portada**: paletas editoriales, capas de portada personalizables, imagen de fondo subida o arrastrada, vista previa real de la portada y ajustes de página, tipografía, encabezados y pies.
- **Composición real con Typst**: la vista previa y el PDF final se generan con un motor tipográfico de verdad, no con un procesador de texto disfrazado.
- **Exportación**: PDF del libro, portada en PDF o PNG y respaldos locales.
- **Inicio con estantería**: tus libros recientes con su portada real, extracto y estadísticas, además de plantillas para empezar en un clic.
- **Ajustes finos**: temas claro, oscuro y AMOLED, atajos de teclado, autocorrección tipográfica (comillas, puntos suspensivos, rayas) y recorrido guiado.
- **Comprobación de actualizaciones**: la app consulta la última release de este repositorio y, si hay una nueva, te redirige a la web oficial para descargarla.

## 🧠 Curiosidades

- **¿Por qué «Signatura»?** En encuadernación, la signatura es la marca que identifica cada pliego de un libro antes de coserse. Aquí cada capítulo y escena es un pliego que se ordena solo antes de llegar a la imprenta.
- **Todo es una carpeta.** Un libro de Signatura es un directorio que puedes copiar a un USB, sincronizar o meter en Git. Si el programa desapareciera mañana, tus textos seguirían siendo legibles.
- **Typst en lugar de LaTeX.** El núcleo compila el libro con [Typst](https://typst.app/), un sistema de composición moderno y rapidísimo, embebido directamente en Rust: sin instalaciones externas ni dependencias del sistema.
- **Rust hasta el tuétano.** El frontend sólo habla con el núcleo mediante comandos Tauri; las reglas de negocio, el disco y la maquetación viven en `signatura-core`, que se prueba de forma independiente y compila para cualquier sistema.
- **Guardado atómico.** Cada guardado escribe a un archivo temporal y lo renombra: un corte de luz a mitad de escribir no corrompe tu capítulo.
- **Interfaz sin ruido.** Sin barras de desplazamiento visibles, con pestañas laterales que nunca se esconden y modo AMOLED para que el negro sea negro.

## 🧱 Stack

| Capa | Tecnología |
|---|---|
| Escritorio | Tauri v2 |
| Núcleo y maquetación | Rust + Typst 0.15 |
| Interfaz | React 19 + TypeScript + Vite |
| Editor | TipTap 3 |
| Iconos | Lucide |
| Almacenamiento | Archivos abiertos y portables en disco |

## 📦 Descargas

Los instaladores para Windows (`.msi` y `.exe`) se publican en la web oficial:

**<https://signatura.site.je/>**

## 🛠️ Desarrollo

Requisitos: Node.js 20+, Rust estable y las dependencias de [Tauri v2](https://v2.tauri.app/start/prerequisites/).

```bash
npm install            # dependencias de la interfaz
npm run tauri dev      # abrir la app en modo desarrollo
npm run build          # comprobar TypeScript y compilar la interfaz
cargo test -p signatura-core   # pruebas del núcleo de libros y Typst
cargo check -p signatura       # comprobar la app de escritorio
npm run tauri build    # generar instaladores MSI/NSIS
```

### Organización del proyecto

```
crates/signatura-core/   Núcleo: modelo, proyecto, árbol, assets, render Typst y exportación
src-tauri/               Aplicación Tauri y comandos que exponen el núcleo
src/                     Interfaz React (componentes, estilos y puente api.ts)
```

### Actualizaciones

- La web oficial de descargas es <https://signatura.site.je/>.
- La app consulta `https://api.github.com/repos/DM-droid-afk/Signatura/releases/latest`: si la última release tiene una versión mayor que la instalada, muestra el aviso y el botón para ir a la web oficial.
- Para publicar una versión nueva basta con crear una release en GitHub con la etiqueta `vX.Y.Z`; la app la detectará sin necesidad de tocar el código.
- Los enlaces externos se abren con el navegador del sistema mediante el plugin `opener` de Tauri.

## 📄 Licencia

MIT © 2026 cort_null. Consulta [LICENSE](LICENSE).
