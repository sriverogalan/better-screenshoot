# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Users

Persona en macOS que captura una región o la pantalla, anota y comparte en segundos desde la barra de menú o un atajo global. No hay un oficio concreto: el trabajo es el de cualquiera que necesita una captura lista para pegar o guardar sin salir de lo que estaba haciendo.

Raycast, la CLI y el esquema de URL son capacidades para quien ya las usa. No definen al usuario principal.

## Product Purpose

Zashot toma capturas en macOS, las muestra en una miniatura flotante o en un editor integrado y las deja copiadas o guardadas. Vive en la barra de menú para estar disponible sin ser una ventana de trabajo: solo sale en el Dock mientras la biblioteca o el editor están abiertos.

Éxito: de un atajo o del icono de la barra a una imagen anotada, copiada o guardada, en pocos segundos. El historial solo muestra lo que la persona guardó desde el editor.

## Positioning

Captura de región o pantalla, editor integrado, historial local en carpetas por fecha (`YYYY-MM-DD`) y atajos globales. Puede convivir con las capturas de macOS o sustituirlas (⌘⇧3 / ⌘⇧4), con copia de seguridad para restaurarlas.

Gratis, con el código público bajo la licencia PolyForm Shield: nadie más puede venderla ni ofrecer un producto que compita con ella. No es código abierto. No hay planes de pago ni claves de licencia. Raycast, la CLI y el esquema `betterscreenshoot://` pueden disparar capturas si el control externo está permitido.

Todo lo construido está disponible para todos: OCR local (Vision de macOS), captura de ventana desde un selector propio, captura con scroll, grabación de GIF corta y fijar una imagen en pantalla.

Local primero: las capturas no salen del Mac y no hay telemetría. No hay nube, cuentas ni enlaces para compartir. El producto no debe presentar funciones que no estén construidas.

## Operating Context

App de barra de menú en macOS 12 o posterior, solo Apple Silicon. La interfaz corre en un webview de Tauri. Hay varias ventanas: principal (historial y ajustes), menú de la barra, overlay de selección, editor y onboarding.

Permiso real de macOS: Grabación de pantalla para capturar. Los atajos globales no necesitan el permiso de Accesibilidad. Varios monitores y el escritorio de cada ventana forman parte del uso normal. Los archivos van a una carpeta elegida por la persona, en subcarpetas por fecha. Idiomas de la interfaz: inglés, español, francés, alemán, portugués e italiano. Apariencia clara, oscura o automática.

## Capabilities and Constraints

Construido y en uso:

- Captura de región (en macOS, el selector nativo del sistema para capturas puntuales; selector propio cuando hace falta la región para scroll o GIF) y de pantalla completa.
- Retardo de captura: 0, 3, 5 o 10 segundos con un contador que desaparece justo antes de la toma, para capturar menús y estados hover.
- Opción de ocultar los iconos del escritorio durante la captura. Solo macOS, y avisa en los ajustes de que reinicia Finder; el estado original se restaura siempre.
- Captura de ventana: selector con las ventanas abiertas, ordenadas por app; trae al frente la ventana si vive en otro escritorio.
- Editor: seleccionar, flecha, rectángulo, texto, resaltado, lápiz, pixelado o desenfoque, y pasos numerados. Trazos, texto y pasos tienen cuatro tamaños (S, M, L y XL) y se pueden ajustar con − y +; la app recuerda los últimos. La captura se ve al ancho completo, entera o al 50, 100 o 200 %. Recorte preciso con deshacer. Deshacer, rehacer y zoom. Acciones: Copiar (deja el editor abierto), Guardar (guarda en el historial y cierra el editor), Guardar como…, Borrar, Seleccionar texto (OCR) y Fijar en pantalla. Las ediciones de una captura de la biblioteca se guardan como una captura nueva; el archivo original no cambia.
- OCR local con Vision de macOS: Seleccionar texto lee lo que se ve en el editor y resalta lo que encuentra. Se arrastra para elegir palabras, con ⌘ se añaden otros trozos, y se copia lo elegido o todo, en orden de lectura y columna a columna. Mientras tanto no se puede editar; Esc o Listo vuelven a la edición.
- Repetir la última región (solo con un atajo, que viene desactivado y se pone en Ajustes > Atajos; no sale en el panel, la biblioteca ni Raycast): captura otra vez el mismo sitio sin seleccionar. Solo se conoce la región si se eligió con el selector propio, así que la primera vez, o si la última se eligió con el de macOS, se abre el propio. En Ajustes > Captura se puede usar el propio para todas las capturas de región; el de macOS sigue siendo el predeterminado. La región se olvida al cerrar la app, o si su pantalla ya no está o cambia de tamaño.
- Copiar texto o código QR de una región (⌘⇧⌥T): se elige con el selector de macOS y se copia sin guardar la captura ni abrir el editor. Un aviso breve en la parte baja de la pantalla enseña lo copiado, o dice que no había texto. Si un QR ocupa buena parte de la región se copia el QR; si no, el texto. El enlace de un QR nunca se abre solo.
- Captura con scroll: se elige una ventana con un clic o se arrastra una zona. De una ventana se guarda solo la parte que se desplaza, sin pestañas ni barra de direcciones. El usuario desplaza la página a su ritmo, hacia abajo o hacia arriba, mientras la app une los fotogramas (hasta 60 por segundo) hasta que pulsa Listo. Si la página salta más de lo que se ve de una vez, la app avisa y pide volver atrás hasta reencontrarla; nunca une por encima de un hueco que ha detectado. Se puede empezar por arriba y bajar, empezar por abajo y subir, o desde el medio hacia los dos lados. Si la página rebota al llegar a un extremo, el hueco vacío que enseña no sale en la imagen.
- Grabación de GIF: un fotograma cada 80 ms, hasta 60 segundos y hasta 1280 px de lado, en bucle infinito, guardada junto al resto de capturas.
- Miniatura flotante (activada por defecto; en Ajustes > Captura se puede elegir abrir el editor, o no mostrar nada: la captura solo se copia y se guarda, y un aviso breve lo confirma): la captura aparece en la esquina inferior derecha de la pantalla en uso, sin quitar el foco, en todos los escritorios, y sigue al ratón si pasa a otra pantalla. Se arrastra a otras apps, se copia, se guarda si no lo estaba, se edita o se fija. Desaparece a los 6 segundos, salvo que el ratón esté encima o que la captura no esté ni guardada ni copiada. Si falla el copiado o el guardado automático, se abre el editor.
- Fijar en pantalla: la imagen sale en una ventana flotante siempre encima, arrastrable, que sigue en su sitio al cambiar de escritorio. Se amplía o se hace más pequeña desde los bordes y las esquinas, con los botones − y +, con un pellizco o con las teclas +, − y 0, sin perder la proporción. Se cierra con su botón, siempre a la vista, o con Esc (después de un clic en ella si estabas en otra app).
- Historial de capturas guardadas, reabrir en el editor, borrar, copiar, fijar, mostrar en el Finder. Búsqueda por nombre, fecha o etiqueta, filtro de favoritos y etiquetas editables por captura.
- Panel de la barra de menú: capturar región, pantalla, ventana, scroll y GIF, copiar texto, recientes, historial, ajustes, salir.
- Ajustes: idioma, apariencia, carpeta de guardado, copiar al portapapeles, guardar en disco, selector de región (macOS o propio), atajos globales (región, repetir región, pantalla, ventana, scroll, GIF, copiar texto, historial) y del editor (herramientas, edición, acciones y zoom), modo de captura del sistema (propio o sustituir los de macOS), control externo, actualizaciones (comprobación automática al arrancar y una vez al día, desactivable), repetir el asistente.
- Onboarding: idioma, permiso de grabación, arranque al iniciar sesión, copia y guardado automáticos.
- Aviso si la captura está lista pero el editor no se abrió.
- Actualizaciones firmadas en builds de release, con copia de seguridad del historial y los ajustes antes de cada actualización.
- Nombre del producto: Zashot. La grafía es la del producto.

Restricciones:

- Solo macOS para captura, atajos de sistema y permisos.
- No inventar pantallas ni controles para funciones que no existen (planes de pago, nube, enlaces).
- El rediseño sustituye el aspecto. Conserva comportamiento, textos de producto y affordances nativos (barra de menú, atajos, permisos, Finder, Ajustes del Sistema).

Decisión abierta: no hay un estándar de accesibilidad exigido más allá de lo que la interfaz ya expone (nombres accesibles en controles puntuales).

## Brand Commitments

Nombre Zashot. Voz directa, en segunda persona, práctica, sin eslóganes dentro de la app. Icono en `docs/assets/icon.png`. No hay paleta, tipografía ni referencias visuales fijadas como compromiso de marca.

## Evidence on Hand

- README raíz: instalación con Homebrew, flujo de uso, atajos por defecto (⌘⇧X región, ⌘⇧⌥S pantalla, ⌘⇧H historial), requisitos macOS 12 y permiso de Grabación de pantalla.
- Textos de producto en `apps/desktop/src/locales/en.json` (y es, fr, de, pt, it).
- Capturas y demo actuales (0.13.0, con contenido ficticio) en `docs/assets/` (`demo.mp4` (el README muestra una copia subida a GitHub, porque solo así sale con reproductor), `screenshot-history.png`, `screenshot-editor.png`, `screenshot-settings.png`, `feature-*.webp`).
- No hay testimonios, casos ni métricas que se puedan citar.
