# Umbral

Navegador académico de escritorio con código de aplicación en Rust, el logo aportado por el usuario y conexión real a la red Tor mediante Arti. Incluye un modo de aula para explicar la actividad **Pasando la cebolla**.

Umbral es un navegador propio que utiliza Tor. No es una versión oficial de Tor Browser ni una implementación desde cero de su motor web o de la criptografía de Tor.

## Inicio rápido en Windows

Si recibiste el paquete `umbral-windows-x64.zip`:

1. Extrae **toda** la carpeta del ZIP; no ejecutes el programa desde dentro del archivo comprimido.
2. Conserva `umbral.exe` y `WebView2Loader.dll` juntos.
3. Necesitas Windows 10/11 de 64 bits y [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/). En muchos equipos ya está instalado.
4. Abre `umbral.exe`. Espera a que aparezca **Tor conectado**. La primera conexión puede tardar varios minutos.
5. Pulsa **Verificar en Tor Project**. La página debe indicar que el navegador está configurado para utilizar Tor. La advertencia de que no es Tor Browser es esperable: Umbral es otra aplicación.
6. Escribe una dirección o una búsqueda en la barra superior y pulsa Enter o **Ir**.

El ejecutable conserva una consola para mostrar errores de inicio. Si la ventana se cierra inmediatamente, abre PowerShell en la carpeta y ejecuta `./umbral.exe` para leer el error.

## Compilar en Windows

Instala [Rust](https://www.rust-lang.org/tools/install), Visual Studio Build Tools con **Desarrollo para el escritorio con C++** y WebView2 Runtime. El código propio es Rust, pero varias bibliotecas y el motor web requieren herramientas nativas para compilar o ejecutarse.

En PowerShell, desde la carpeta que contiene `Cargo.toml`:

```powershell
rustup toolchain install stable-x86_64-pc-windows-msvc
cargo +stable-x86_64-pc-windows-msvc build --locked --release
./target/release/umbral.exe
```

Usa un Rust estable reciente. La versión verificada en este desarrollo fue Rust 1.99.1. `Cargo.lock` fija las versiones de las dependencias. La primera compilación descarga y construye muchas bibliotecas; reserva varios GB de espacio.

También es posible compilar con Rust GNU y MinGW-w64, como el ejecutable distribuido. En ese caso WebView2 requiere `WebView2Loader.dll` junto al ejecutable. Cargo proporciona su ubicación al ejecutar con `cargo run`, pero un ejecutable abierto directamente necesita la copia. La DLL x64 se encuentra en la dependencia `webview2-com-sys`, dentro de su carpeta `x64`, y en el directorio de compilación `target/release/build/webview2-com-sys-*/out/x64`. No la descargues de sitios de DLL de terceros.

## Compilar en Linux

Destino previsto: Linux de escritorio de 64 bits, con **X11 o XWayland**, GTK 3 y WebKitGTK 4.1. Wayland puro sin XWayland no está soportado por esta integración de ventanas. El programa comprueba `DISPLAY` y fuerza el backend X11 de GTK; eframe se compila con X11.

En Ubuntu 24.04 o una distribución compatible:

```bash
sudo apt update
sudo apt install build-essential pkg-config libgtk-3-dev libwebkit2gtk-4.1-dev libx11-dev libxkbcommon-dev libgl1-mesa-dev
```

Instala Rust desde su sitio oficial y, en la carpeta del proyecto:

```bash
cargo build --locked --release
./target/release/umbral
```

En escritorios Wayland, instala o habilita XWayland con el mecanismo de tu distribución, o entra en una sesión Xorg. El binario Linux utiliza las bibliotecas del sistema; no es un AppImage autónomo.

La compilación y la prueba interactiva local se realizaron en Windows. El soporte Linux tiene código específico y un flujo de CI, pero no debe considerarse verificado hasta ejecutar ese flujo o compilar y probarlo en Linux. La existencia del archivo de CI no significa que ya se haya ejecutado.

## Controles

| Control | Función |
| --- | --- |
| Barra de direcciones | Abre HTTP/HTTPS; si escribes palabras, busca con DuckDuckGo |
| Atrás y Adelante | Recorren el historial de la vista web |
| Inicio | Muestra la bienvenida sin cerrar la página actual |
| Navegador | Vuelve a la última página abierta |
| Recargar | Recarga la página actual |
| Menos y más, abajo | Ajustan el zoom web entre 50 % y 200 % |
| Comprobar conexión Tor | Consulta la API de Tor Project por el mismo proxy local |
| Ver saltos reales | Muestra las rutas que Arti informa para la última conexión abierta |
| Aula | Ejecuta los pasos de la dinámica de sobres sin enviar el mensaje a Internet |

Es un navegador de una sola vista. Los enlaces que solicitan una ventana nueva se abren en esa misma vista. No incluye pestañas múltiples, extensiones, descargas, gestor de contraseñas ni marcadores. Las solicitudes de cámara, micrófono, ubicación y otros permisos se deniegan. JavaScript de los sitios está habilitado para permitir páginas modernas; la interfaz de Umbral no está escrita en JavaScript.

## Cómo funciona

```text
Interfaz nativa en Rust (egui)
              |
Motor web: WebView2 en Windows / WebKitGTK en Linux
              |
SOCKS5 local: 127.0.0.1, puerto libre asignado al iniciar
              |
Arti: cliente Tor integrado en el mismo programa Rust
              |
Relé de entrada -> relé intermedio -> relé de salida
              |
Sitio web público
```

La interfaz corre en el hilo principal. Un hilo con Tokio inicia Arti, descarga la información de directorio y prepara los circuitos. Cuando termina esa preparación se habilita la navegación. El motor web entrega las conexiones al proxy SOCKS5 local; este valida la solicitud y abre un flujo con `TorClient::connect`. Después copia los bytes en ambas direcciones.

Los nombres de los destinos se entregan a Arti sin resolverlos con el DNS local. La comprobación de conexión utiliza `socks5h`. El proxy admite CONNECT TCP, rechaza UDP/BIND y no implementa una conexión directa de respaldo si Tor falla. Su puerto solo escucha en la interfaz local, con un máximo de 64 conexiones simultáneas.

Arti se encarga del protocolo Tor, de elegir los relés y del cifrado por capas. El código del proyecto no inventa una criptografía propia. HTTPS añade su cifrado entre el motor web y el sitio: el nodo de salida no puede leer el contenido HTTPS por el simple hecho de retirar las capas de Tor.

**Saltos reales:** se obtienen del túnel asociado al flujo de Arti. La vista muestra la última conexión, que puede corresponder a una imagen, otro recurso o la consulta de comprobación, y puede incluir más de una ruta. No se inventan países, nombres ni direcciones. El diagrama de tres nodos es un modelo para sitios públicos; los servicios `.onion` tienen una arquitectura diferente y no utilizan un nodo de salida hacia la web pública.

**Verificación:** una respuesta `IsTor: true` acredita que esa petición salió por un relé reconocido. No demuestra que el navegador tenga todas las protecciones de Tor Browser ni certifica la ausencia de cualquier fuga del motor web.

## Qué significa todo en Rust

Todos los archivos de implementación propios son `.rs`: interfaz, navegación, proxy, coordinación de Arti y actividad didáctica. No hay una aplicación Electron, un frontend HTML/JavaScript propio ni un proceso `tor.exe` externo.

El motor que interpreta HTML, CSS y JavaScript es WebView2 o WebKitGTK, y algunas dependencias usan bibliotecas nativas como SQLite y compresión. Por tanto, **no es una pila completa de navegador escrita exclusivamente en Rust**. Reescribir también el motor y todas las bibliotecas sería un proyecto de otra magnitud. La arquitectura adoptada reutiliza motores funcionales para mostrar páginas completas.

## Archivos del proyecto

| Archivo | Responsabilidad |
| --- | --- |
| `src/main.rs` | Inicio de la ventana y comando de verificación |
| `src/ui.rs` | Diseño nativo, controles, estados y actividad del aula |
| `src/browser.rs` | Motor web, proxy y eventos de navegación |
| `src/network.rs` | Arti, progreso, flujos, rutas reales y comprobación Tor |
| `src/socks.rs` | Negociación SOCKS5 CONNECT |
| `src/address.rs` | Validación de destinos y búsquedas |
| `assets/logo.png` | Imagen original aportada, incrustada al compilar |
| `.github/workflows/build.yml` | Compilación, pruebas y artefactos Windows/Linux |

## Datos locales y límites

Arti conserva caché de directorio y estado de sus relés de entrada. Esto permite reconectar más rápido y es parte de su funcionamiento normal. La aplicación usa la carpeta de datos de Umbral determinada por el sistema operativo. Puedes cambiarla antes de iniciar:

```powershell
$env:UMBRAL_DATA_DIR = "$PWD/datos-umbral"
./umbral.exe
```

```bash
UMBRAL_DATA_DIR="$PWD/datos-umbral" ./target/release/umbral
```

La vista web se solicita en modo incógnito y se crea un directorio de perfil temporal. No se guarda un historial propio de navegación. No se promete borrado forense de datos: un cierre abrupto o procesos del motor aún abiertos pueden dejar archivos temporales. Las direcciones mostradas en pantalla pueden revelar la sesión a quien vea la ventana.

Umbral no reproduce el aislamiento entre sitios, la uniformidad de huella digital, los parches del navegador ni todas las defensas de Tor Browser. WebView2 recibe opciones para desactivar QUIC, limitar WebRTC y evitar resolución DNS de destinos; WebKitGTK desactiva WebRTC y precarga DNS. Estas medidas no sustituyen una auditoría del motor. Para privacidad sensible, utiliza el Tor Browser oficial.

## Relación con la actividad y la indicación de clase

| Requisito | Cobertura |
| --- | --- |
| Comprender el enrutamiento de cebolla | Aula, esquema de tres saltos y explicación |
| Origen, tres nodos y destino | Ana, Nodo 1, Nodo 2, Nodo 3 y Carla en el aula |
| Encapsular desde dentro hacia fuera | Preparación y secuencia de sobres |
| Retirar una capa por nodo | Pasos interactivos con contenido oculto hasta el Nodo 3 |
| Discusión sobre información visible | Preguntas y explicación de cada rol y HTTPS |
| Ejemplo Ana → Carla | Mensaje del documento y posibilidad de cambiarlo |
| Investigar y usar Tor Browser, apartado 6 | Cobertura parcial: Umbral usa Tor mediante Arti, pero no es el programa Tor Browser solicitado literalmente |
| Crear un navegador propio, según la indicación verbal | Interfaz propia, motor integrado y transporte Tor real |
| Sobres físicos y participación del grupo | La aplicación los representa; la dinámica presencial debe realizarla el grupo si la profesora la exige |
| Bibliografía y sustentación | Fuentes y guion incluidos; la exposición corresponde al grupo |

**Conclusión:** cubre la dinámica digital y una interpretación práctica de “navegador propio que usa Tor”. No permite afirmar un cumplimiento literal del 100 % del documento: el apartado 6 nombra Tor Browser y hay componentes presenciales. Si la profesora exige programar desde cero los nodos, la criptografía o el motor HTML, este proyecto tampoco equivale a ese alcance.

## Guion para exponer

1. Explica la diferencia entre Tor, Arti, Tor Browser y Umbral.
2. Abre Aula, escribe el mensaje del grupo y pulsa Encapsular / reiniciar.
3. Asigna los cinco roles y avanza cada paso; pide que cada nodo explique qué información conoce.
4. Vuelve al navegador y espera la conexión Tor.
5. Abre la página de comprobación y muestra que reconoce la salida Tor.
6. Expande Ver saltos reales y explica que son datos de una conexión, no toda la actividad del navegador.
7. Abre una página HTTPS y explica la diferencia entre cifrado de Tor y cifrado HTTPS.
8. Presenta los límites y, si se exige literalmente el apartado 6, complementa con una demostración del Tor Browser oficial.

## Pruebas reproducibles

```bash
cargo fmt --check
cargo test --locked --all-targets
cargo clippy --locked --all-targets -- -D warnings
cargo run --locked -- --check-tor
```

El último comando requiere Internet y puede tardar hasta seis minutos. Escribe el progreso en stderr, el resultado JSON en stdout y retorna un código distinto de cero si falla o si `IsTor` es falso. Las pruebas unitarias no necesitan conectarse a Tor.

En Windows MSVC añade `+stable-x86_64-pc-windows-msvc` después de `cargo`. El flujo de GitHub Actions debe situarse en la raíz de un repositorio cuyo `Cargo.toml` sea el de este proyecto. No ejecuta pruebas reales de red automáticamente para evitar depender de la disponibilidad de Tor.

## Problemas frecuentes

- **No conecta:** revisa Internet, fecha/hora del equipo y si tu red permite Tor. La preparación termina con un error tras cuatro minutos; reinicia para reintentar. No hay cambio automático a conexión directa.
- **Falta WebView2:** instala el runtime oficial; instalar solo Edge o Rust no garantiza que el runtime necesario esté disponible.
- **Falta WebView2Loader.dll:** extrae todo el paquete o copia la DLL correcta al lado del ejecutable GNU.
- **Linux no encuentra GTK/WebKitGTK:** instala los paquetes de desarrollo indicados; el nombre relevante es `libwebkit2gtk-4.1-dev`, no la variante 4.0.
- **Linux sin DISPLAY:** usa X11 o XWayland.
- **Un sitio bloquea Tor o presenta CAPTCHA:** es una decisión del sitio. El programa no elude sus restricciones.
- **Una página no termina de cargar:** recarga o abre otra. El tiempo de conexión de un flujo está limitado; la carga total depende de los recursos y del sitio.
- **Faltan funciones de un navegador grande:** esta versión es de una sola vista y tiene el alcance descrito en Controles; no es una sustitución completa de Firefox o Chrome.

## Fuentes

- [Tor Project](https://www.torproject.org/)
- [Qué es Tor](https://support.torproject.org/about-tor/introduction/what-is-tor/)
- [Arti y TorClient](https://docs.rs/arti-client/0.48.0/arti_client/struct.TorClient.html)
- [Wry y motores web](https://docs.rs/wry/0.58.2/wry/)
- [egui y eframe](https://docs.rs/eframe/0.33.3/eframe/)
- Documento aportado: Actividad-final-grupal.docx, actividad Pasando la Cebolla.
- Videos del documento, conservados como referencias de clase, no utilizados como evidencia de pruebas: [video 1](https://youtu.be/mqPf4ML0UBM) y [video 2](https://youtu.be/COw62EQrmWk).

La imagen de marca fue proporcionada por el usuario. Su inclusión no atribuye al proyecto una afiliación con Tor Project ni con las personas o marcas representadas en la imagen. Las dependencias conservan sus propias licencias; consúltalas antes de redistribuir el proyecto públicamente.
