<div align="center">

# StockMain

**Control de stock, pedidos y caja para negocios. Aplicación de escritorio 100 % nativa, hecha en Rust.**

[![CI](https://github.com/TU_USUARIO/stockmain/actions/workflows/ci.yml/badge.svg)](https://github.com/TU_USUARIO/stockmain/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/TU_USUARIO/stockmain?color=555555)](https://github.com/TU_USUARIO/stockmain/releases/latest)
[![Licencia: MIT](https://img.shields.io/badge/licencia-MIT-555555.svg)](LICENSE)
![Rust](https://img.shields.io/badge/Rust-2024-555555?logo=rust)
![Plataforma](https://img.shields.io/badge/plataforma-Windows-555555)

[**Descargar**](https://github.com/TU_USUARIO/stockmain/releases/latest) ·
[Funciones](#funciones) ·
[Compilar](#compilar-desde-el-código)

</div>

![Pedidos](docs/screenshots/pedidos.png)

## Funciones

- **Stock**: elementos con foto, cantidad, precio unitario y stock mínimo; búsqueda rápida y botón **Reponer elemento** que suma cantidad, actualiza el precio y registra el gasto.
- **Productos**: se arman con insumos del stock, calculan costo, precio y margen, y admiten **descuentos por cantidad** (`cantidad ≥ umbral → % de descuento`).
- **Pedidos**: planilla editable o mosaicos, varios productos por pedido, estados (pendiente, a espera de confirmación, señado, completado, cancelado), Subtotal / Descuento / Precio final, descuento automático de insumos y manejo de cancelaciones (stock devuelto o «quedó hecho» con venta posterior).
- **Gastos y Ganancias**: ganancia bruta y neta sin doble gasto, tortas por origen de ingreso y tipo de gasto, líneas por mes o por día, y **Cierre de caja** con el detalle de cada entrada y salida.
- **Calculadora / Simulador** y **Proveedores**.
- **Personalización**: tema claro u oscuro en escala de grises, densidad compacta o amplia, columnas visibles según tu rubro, moneda y formato numérico, español e inglés.
- **Datos seguros**: un único `data.json` con guardado atómico (archivo temporal + reemplazo), copia `.bak` previa, 10 respaldos rotativos y recuperación ante archivos dañados.

| Productos | Gastos y Ganancias (tema oscuro) |
|---|---|
| ![Productos](docs/screenshots/productos.png) | ![Gastos y Ganancias](docs/screenshots/finanzas.png) |

## Instalación (Windows)

1. Entrá a la página de [**Releases**](https://github.com/TU_USUARIO/stockmain/releases/latest).
2. Descargá `StockMain-Setup-X.Y.Z.exe` y ejecutalo (no requiere permisos de administrador).
3. Si preferís no instalar, descargá `StockMain-X.Y.Z-windows-portable.zip`, descomprimilo y abrí `StockMain.exe`.

> Windows puede mostrar el aviso «SmartScreen» porque el programa no está firmado digitalmente. Elegí **Más información → Ejecutar de todas formas**.

## Dónde se guardan los datos

`%APPDATA%\StockMain\`

| Archivo | Contenido |
|---|---|
| `data.json` | Datos y configuración vigentes |
| `data.json.bak` | Copia inmediata anterior a cada guardado |
| `backups\data_AAAAMMDD_HHMMSS.json` | Respaldos rotativos (los últimos 10) |
| `backups\corrupt_*.json` | Copias de archivos dañados detectados |

Desinstalar la aplicación **no borra** tus datos. Para usar otra carpeta, definí la variable de entorno `STOCKMAIN_DATA_DIR`.

## Compilar desde el código

Requisitos: [Rust](https://rustup.rs) 1.95 o superior y, en Windows, las *Build Tools de Visual Studio* con la carga «Desarrollo para el escritorio con C++».

```powershell
git clone https://github.com/TU_USUARIO/stockmain.git
cd stockmain
cargo run --release     # ejecutar
cargo test              # pruebas
```

Para generar el instalador localmente hace falta [Inno Setup 6](https://jrsoftware.org/isinfo.php):

```powershell
cargo build --release
& "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe" /DMyAppVersion=1.0.0 installer\stockmain.iss
```

## Estructura

```
src/
  main.rs        arranque y ventana
  app.rs         estado de la aplicación y bucle eframe
  i18n.rs        catálogo único de textos (ES/EN)
  storage.rs     guardado atómico, respaldos y recuperación
  domain/        modelos y reglas de negocio (sin UI ni disco)
  ui/            capa visual con egui (un archivo por panel)
installer/       script de Inno Setup
.github/         integración continua y publicación de releases
```

## Publicar una versión nueva

1. Subí `version` en `Cargo.toml` (por ejemplo `1.1.0`) y hacé commit.
2. Creá y subí la etiqueta: `git tag v1.1.0` y `git push origin v1.1.0`.
3. GitHub Actions compila, genera el instalador y crea el release automáticamente.

## Licencia

[MIT](LICENSE)
