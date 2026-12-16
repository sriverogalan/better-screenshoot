# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Users

Persona en macOS que captura una región o la pantalla, anota y comparte en segundos desde la barra de menú o un atajo global. No hay un oficio concreto: el trabajo es el de cualquiera que necesita una captura lista para pegar o guardar sin salir de lo que estaba haciendo.

Raycast, la CLI y el esquema de URL son capacidades para quien ya las usa. No definen al usuario principal.

## Product Purpose

Better Screenshoot toma capturas en macOS, las abre en un editor integrado y las deja copiadas o guardadas. Vive en la barra de menú para estar disponible sin ser una ventana de trabajo.

Éxito: de un atajo o del icono de la barra a una imagen anotada, copiada o guardada, en pocos segundos. El historial solo muestra lo que la persona guardó desde el editor.

## Positioning

Captura de región o pantalla, editor integrado, historial local en carpetas por fecha (`YYYY-MM-DD`) y atajos globales. Puede convivir con las capturas de macOS o sustituirlas (⌘⇧3 / ⌘⇧4), con copia de seguridad para restaurarlas.

Núcleo abierto: Community es gratis. Pro, Cloud y Team se activan con una clave. Raycast, la CLI y el esquema `betterscreenshoot://` pueden disparar capturas si el control externo está permitido.

Son funciones de Community, ya construidas: OCR local (Vision de macOS), captura de ventana desde un selector propio, captura con scroll, grabación de GIF corta y fijar una imagen en pantalla.

La lista de funciones de Pro, Cloud y Team (temas, enlaces, almacenamiento, dominio, SSO, panel de admin) es texto de licencia. Esas funciones no están construidas. El producto no debe presentarlas como disponibles.

## Operating Context

App de barra de menú en macOS 12 o posterior. La interfaz corre en un webview de Tauri. Hay varias ventanas: principal (historial y ajustes), menú de la barra, overlay de selección, editor y onboarding.

Permisos reales de macOS: Grabación de pantalla para capturar, Accesibilidad para los atajos globales. Varios monitores y el escritorio de cada ventana forman parte del uso normal. Los archivos van a una carpeta elegida por la persona, en subcarpetas por fecha. Idiomas de la interfaz: inglés, español, francés, alemán, portugués e italiano. Apariencia clara, oscura o automática.

## Capabilities and Constraints

Construido y en uso:

- Captura de región (en macOS, el selector nativo del sistema para capturas puntuales; selector propio cuando hace falta la región para scroll o GIF) y de pantalla completa.
- Retardo de captura: 0, 3, 5 o 10 segundos con un contador que desaparece justo antes de la toma, para capturar menús y estados hover.
- Opción de ocultar los iconos del escritorio durante la captura. Solo macOS, y avisa en los ajustes de que reinicia Finder; el estado original se restaura siempre.
- Captura de ventana: selector con las ventanas abiertas, ordenadas por app; trae al frente la ventana si vive en otro escritorio.
- Editor: seleccionar, flecha, rectángulo, texto, resaltado, lápiz, pixelado o desenfoque, y pasos numerados. Recorte preciso con deshacer. Deshacer, rehacer, comprimir a JPEG o exportar PNG. Acciones: copiar y descartar, copiar y guardar, copiar el texto (OCR) y fijar en pantalla.
- OCR local con Vision de macOS: extrae el texto del compositado final y lo copia al portapapeles en orden de lectura.
- Captura con scroll: el usuario desplaza la página mientras la app une los fotogramas hasta que deja de haber contenido nuevo.
- Grabación de GIF: región corta, 10 fps, bucle infinito, guardada junto al resto de capturas.
- Fijar en pantalla: la imagen sale en una ventana flotante siempre encima, arrastrable, que se cierra con Esc.
- Historial de capturas guardadas, reabrir en el editor, borrar, copiar, fijar, mostrar en el Finder. Búsqueda por nombre, fecha o etiqueta, filtro de favoritos y etiquetas editables por captura.
- Panel de la barra de menú: capturar región, pantalla, ventana, scroll y GIF, recientes, historial, ajustes, salir.
- Ajustes: idioma, apariencia, carpeta de guardado, copiar al portapapeles, guardar en disco, atajos (región, pantalla, ventana, scroll, GIF, historial), modo de captura del sistema (propio o sustituir los de macOS), control externo, licencia, actualizaciones, repetir el asistente.
- Onboarding: idioma, permiso de grabación, arranque al iniciar sesión, copia y guardado automáticos.
- Aviso si la captura está lista pero el editor no se abrió.
- Actualizaciones firmadas en builds de release.
- Nombre del producto: Better Screenshoot. La grafía es la del producto.

Restricciones:

- Solo macOS para captura, atajos de sistema y permisos.
- No inventar pantallas ni controles para funciones de licencia que no existen.
- El rediseño sustituye el aspecto. Conserva comportamiento, textos de producto y affordances nativos (barra de menú, atajos, permisos, Finder, Ajustes del Sistema).

Decisión abierta: no hay un estándar de accesibilidad exigido más allá de lo que la interfaz ya expone (nombres accesibles en controles puntuales).

## Brand Commitments

Nombre Better Screenshoot. Voz directa, en segunda persona, práctica, sin eslóganes dentro de la app. Icono en `docs/assets/icon.png`. No hay paleta, tipografía ni referencias visuales fijadas como compromiso de marca.

## Evidence on Hand

- README raíz: instalación con Homebrew, flujo de uso, atajos por defecto (⌘⇧X región, ⌘⇧⌥S pantalla, ⌘⇧H historial), requisitos macOS 12 y permiso de Grabación de pantalla.
- Textos de producto en `apps/desktop/src/locales/en.json` (y es, fr, de, pt, it).
- Definición de planes en esos mismos textos y en `@better-screenshoot/licensing`.
- Capturas y demo actuales (Talonario carbon, 0.8.x) en `docs/assets/` (`hero.png`, `demo.gif`, `demo.mp4`, `screenshot-menubar.png`, `screenshot-history.png`, `screenshot-editor.png`, `screenshot-settings.png`).
- No hay testimonios, precios publicados, casos ni métricas que se puedan citar.
