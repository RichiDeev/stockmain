// src/i18n.rs
//! Catálogo central de textos. Toda cadena visible de la interfaz vive acá:
//! las vistas sólo piden `lang.t(Key::...)` y nunca comparan idiomas.
//!
//! Para agregar un texto: sumá una línea `Nombre => "español", "english";`.
//! Los marcadores `{0}`, `{1}` se reemplazan con `lang.tf(Key::..., &[...])`.

pub use crate::domain::settings::Lang;

macro_rules! define_keys {
    ($($name:ident => $es:expr, $en:expr;)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Key { $($name,)* }

        impl Key {
            #[cfg(test)]
            pub const ALL: &'static [Key] = &[$(Key::$name,)*];

            fn pair(self) -> (&'static str, &'static str) {
                match self { $(Key::$name => ($es, $en),)* }
            }
        }
    };
}

define_keys! {
    // --- General
    AppName => "StockMain", "StockMain";
    BtnDismiss => "Cerrar", "Dismiss";
    BtnConfirm => "Confirmar", "Confirm";
    BtnCancel => "Cancelar", "Cancel";
    BtnEdit => "Editar", "Edit";
    BtnDelete => "Eliminar", "Delete";
    BtnSave => "Guardar", "Save";

    // --- Navegación
    NavHome => "Inicio", "Home";
    NavSettings => "Configuración", "Settings";
    SidebarCollapse => "Plegar menú", "Collapse menu";
    SidebarExpand => "Desplegar menú", "Expand menu";

    // --- Dashboard y secciones
    HomeTitle => "Panel principal", "Dashboard";
    HomeSubtitle => "Elegí un apartado para trabajar.", "Choose a section to work on.";
    SecStock => "Stock", "Stock";
    SecProducts => "Productos", "Products";
    SecFinance => "Gastos y Ganancias", "Expenses & Profit";
    SecOrders => "Pedidos", "Orders";
    SecCalculator => "Calculadora / Simulador", "Calculator / Simulator";
    SecSuppliers => "Proveedores", "Suppliers";
    DescStock => "Existencias, entradas, salidas y mermas.", "Inventory, entries, exits and losses.";
    DescProducts => "Productos, insumos y sus costos.", "Products, supplies and their costs.";
    DescFinance => "Egresos, ingresos y resultado.", "Expenses, income and results.";
    DescOrders => "Pedidos de clientes y a proveedores.", "Customer and supplier orders.";
    DescCalculator => "Estimá costos y precios de venta.", "Estimate costs and sale prices.";
    DescSuppliers => "Contactos y precios de proveedores.", "Supplier contacts and prices.";
    HomeCountStock => "Elementos: {0}", "Items: {0}";
    HomeCountProducts => "Productos: {0}", "Products: {0}";

    // --- Stock
    StockSearchHint => "Buscar por nombre o descripción…", "Search by name or description…";
    StockClearSearch => "Borrar búsqueda", "Clear search";
    StockNew => "Nuevo elemento", "New item";
    StockFormNew => "Nuevo elemento", "New item";
    StockFormEdit => "Editar elemento", "Edit item";
    StockColNumber => "Nro elemento", "Item no.";
    StockColName => "Nombre", "Name";
    StockColDescription => "Descripción / característica", "Description / features";
    StockColQuantity => "Cantidad disponible", "Available quantity";
    StockColPrice => "Precio unitario o de costo", "Unit price or cost";
    StockColMin => "Stock mínimo", "Minimum stock";
    StockColActions => "Acciones", "Actions";
    StockCount => "Mostrando {0} de {1} elementos", "Showing {0} of {1} items";
    StockEmpty => "Todavía no hay elementos. Usá «Nuevo elemento» para cargar el primero.",
        "There are no items yet. Use “New item” to add the first one.";
    StockNoResults => "Ningún elemento coincide con la búsqueda.", "No items match the search.";
    StockDeleteConfirm => "¿Eliminar {0}? Esta acción no se puede deshacer desde la aplicación (sí desde un respaldo).",
        "Delete {0}? This cannot be undone from the app (only from a backup).";
    ErrNumber => "El número de elemento debe ser un entero mayor a 0.",
        "The item number must be a whole number greater than 0.";
    ErrNumberTaken => "Ya existe otro elemento con ese número.", "Another item already has that number.";
    ErrName => "El nombre es obligatorio.", "The name is required.";
    ErrQuantity => "La cantidad debe ser un número igual o mayor a 0.",
        "The quantity must be a number equal to or greater than 0.";
    ErrPrice => "El precio debe ser un número igual o mayor a 0.",
        "The price must be a number equal to or greater than 0.";
    ErrMinStock => "El stock mínimo debe ser un número igual o mayor a 0.",
        "The minimum stock must be a number equal to or greater than 0.";

    // --- Productos
    ProdSearchHint => "Buscar por nombre o descripción…", "Search by name or description…";
    ProdNew => "Nuevo producto", "New product";
    ProdFormNew => "Nuevo producto", "New product";
    ProdFormEdit => "Editar producto", "Edit product";
    ProdColNumber => "Nro producto", "Product no.";
    ProdColName => "Nombre", "Name";
    ProdColDescription => "Descripción", "Description";
    ProdColSupplies => "Insumos", "Supplies";
    ProdColCost => "Costo de insumos", "Supplies cost";
    ProdColPrice => "Precio de venta", "Sale price";
    ProdColMargin => "Margen", "Margin";
    ProdCount => "Mostrando {0} de {1} productos", "Showing {0} of {1} products";
    ProdEmpty => "Todavía no hay productos. Usá «Nuevo producto» para cargar el primero.",
        "There are no products yet. Use “New product” to add the first one.";
    ProdNoResults => "Ningún producto coincide con la búsqueda.", "No products match the search.";
    ProdDeleteConfirm => "¿Eliminar {0}? Esta acción no se puede deshacer desde la aplicación (sí desde un respaldo).",
        "Delete {0}? This cannot be undone from the app (only from a backup).";
    ProdSuppliesTitle => "Insumos de cada unidad del producto", "Supplies used per product unit";
    ProdAddSupply => "Agregar insumo desde Stock…", "Add supply from Stock…";
    ProdPickerFilter => "Filtrar insumos…", "Filter supplies…";
    ProdNoStock => "No hay elementos en Stock. Cargá insumos en el módulo Stock para usarlos acá.",
        "There are no items in Stock. Add supplies in the Stock module to use them here.";
    ProdAllUsed => "Ya agregaste todos los insumos disponibles.", "You already added every available supply.";
    ProdNoMatches => "Ningún insumo coincide con el filtro.", "No supplies match the filter.";
    ProdNoSuppliesYet => "Todavía no agregaste insumos. El costo de insumos es 0.",
        "No supplies added yet. The supplies cost is 0.";
    ProdSupplyName => "Insumo", "Supply";
    ProdSupplyQty => "Cantidad usada", "Quantity used";
    ProdSupplyUnitPrice => "Precio unitario", "Unit price";
    ProdSupplySubtotal => "Subtotal", "Subtotal";
    ProdSupplyRemove => "Quitar insumo", "Remove supply";
    ProdSupplyDeleted => "Insumo eliminado de Stock (#{0})", "Supply deleted from Stock (#{0})";
    ProdCostTotal => "Costo de insumos", "Supplies cost";
    ProdMissingWarn => "Faltan insumos eliminados de Stock: el costo es parcial.",
        "Some supplies were deleted from Stock: the cost is partial.";
    ProdSalePrice => "Precio de venta", "Sale price";
    ProdMargin => "Margen sobre costo (%)", "Margin over cost (%)";
    ProdProfit => "Ganancia por unidad", "Profit per unit";
    ProdPricingHint => "Editá el precio o el margen: el otro se calcula solo.",
        "Edit the price or the margin: the other one is calculated automatically.";
    ErrProdNumber => "El número de producto debe ser un entero mayor a 0.",
        "The product number must be a whole number greater than 0.";
    ErrProdNumberTaken => "Ya existe otro producto con ese número.", "Another product already has that number.";
    ErrMargin => "El margen debe ser un número igual o mayor a 0.",
        "The margin must be a number equal to or greater than 0.";
    ErrSupplyQuantity => "La cantidad de cada insumo debe ser un número mayor a 0.",
        "Each supply quantity must be a number greater than 0.";
    ErrSupplyMissing => "Hay insumos que ya no existen en Stock: quitalos para guardar.",
        "Some supplies no longer exist in Stock: remove them to save.";

    // --- Vistas y fotos de carátula
    ViewLabel => "Vista", "View";
    ViewDetail => "Detalle", "Details";
    ViewTiles => "Mosaicos", "Tiles";
    ImgColPhoto => "Foto", "Photo";
    ImgTitle => "Foto de carátula", "Cover photo";
    ImgNone => "Sin foto.", "No photo.";
    ImgChoose => "Elegir foto…", "Choose photo…";
    ImgChange => "Cambiar foto…", "Change photo…";
    ImgRemove => "Quitar foto", "Remove photo";
    ImgDialogTitle => "Elegir foto de carátula", "Choose cover photo";
    ImgFilterName => "Imágenes", "Images";
    ImgMissing => "No se encuentra el archivo de la foto.", "The photo file was not found.";
    ImgHint => "Se guarda una copia reducida dentro de la carpeta de datos.",
        "A reduced copy is stored inside the data folder.";
    ErrImgUnsupported => "Formato no admitido. Usá PNG, JPG, WEBP, BMP o GIF.",
        "Unsupported format. Use PNG, JPG, WEBP, BMP or GIF.";
    ErrImgTooLarge => "La imagen es demasiado grande (máximo 25 MB y 16000 px por lado).",
        "The image is too large (max 25 MB and 16000 px per side).";
    ErrImgDecode => "El archivo no es una imagen válida.", "The file is not a valid image.";
    ErrImgIo => "No se pudo leer o guardar la imagen.", "The image could not be read or saved.";

    // --- Pedidos
    HomeCountOrders => "Pedidos: {0}", "Orders: {0}";
    OrdSearchHint => "Buscar por cliente, producto o número…", "Search by customer, product or number…";
    OrdNew => "Nuevo pedido", "New order";
    OrdFilterStatus => "Estado", "Status";
    OrdAllStatuses => "Todos", "All";
    OrdColumns => "Columnas…", "Columns…";
    OrdColNumber => "Nro pedido", "Order no.";
    OrdColCustomer => "Nombre del cliente", "Customer name";
    OrdColDate => "Fecha", "Date";
    OrdColProducts => "Productos", "Products";
    OrdColTotal => "Total", "Total";
    OrdColStatus => "Estado", "Status";
    OrdColQuantity => "Cantidad", "Quantity";
    OrdColUnitPrice => "Precio unitario", "Unit price";
    OrdColFinalPrice => "Precio final", "Final price";
    OrdStPending => "Pendiente", "Pending";
    OrdStAwaiting => "A espera de confirmación", "Awaiting confirmation";
    OrdStDeposit => "Señado", "Deposit paid";
    OrdStCompleted => "Completado", "Completed";
    OrdStCancelled => "Cancelado", "Cancelled";
    OrdCount => "Mostrando {0} de {1} pedidos", "Showing {0} of {1} orders";
    OrdEmpty => "Todavía no hay pedidos. Usá «Nuevo pedido» para cargar el primero.",
        "There are no orders yet. Use “New order” to add the first one.";
    OrdNoResults => "Ningún pedido coincide con la búsqueda o el filtro.", "No orders match the search or filter.";
    OrdEditHint => "En la vista Detalle, hacé clic en una celda para editarla (Enter confirma, Esc cancela). Para editar los productos usá el ícono de editar.",
        "In Details view, click a cell to edit it (Enter confirms, Esc cancels). To edit the products use the edit icon.";
    OrdDeleteConfirm => "¿Eliminar el pedido {0}? Esta acción no se puede deshacer desde la aplicación (sí desde un respaldo).",
        "Delete order {0}? This cannot be undone from the app (only from a backup).";
    OrdTotal => "Total (sin cancelados)", "Total (excluding cancelled)";
    OrdCollected => "Cobrado", "Collected";
    OrdBalance => "Saldo pendiente", "Outstanding balance";
    OrdFormNew => "Nuevo pedido", "New order";
    OrdFormEdit => "Editar pedido", "Edit order";
    OrdDateHint => "dd/mm/aaaa", "dd/mm/yyyy";
    OrdLinesTitle => "Productos del pedido", "Order products";
    OrdAddProduct => "Agregar producto…", "Add product…";
    OrdPickerFilter => "Filtrar productos…", "Filter products…";
    OrdNoProducts => "No hay productos creados. Cargalos en el módulo Productos para usarlos acá.",
        "There are no products yet. Add them in the Products module to use them here.";
    OrdAllUsed => "Ya agregaste todos los productos disponibles.", "You already added every available product.";
    OrdNoMatches => "Ningún producto coincide con el filtro.", "No products match the filter.";
    OrdNoLines => "Todavía no agregaste productos al pedido.", "You have not added products to the order yet.";
    OrdLineProduct => "Producto", "Product";
    OrdLineRemove => "Quitar producto", "Remove product";
    OrdMoreLines => "+{0} más", "+{0} more";
    OrdAdjustment => "Ajuste (+ recargo / − descuento)", "Adjustment (+ surcharge / − discount)";
    OrdDeposit => "Seña recibida", "Deposit received";
    OrdSubtotal => "Subtotal", "Subtotal";
    OrdOrderTotal => "Total del pedido", "Order total";
    OrdFinalAutoTip => "Se calcula: cantidad × precio unitario. Escribí otro valor para fijarlo.",
        "Calculated: quantity × unit price. Type another value to fix it.";
    OrdFinalManualTip => "Precio final fijado a mano. Vaciá el campo para volver a calcularlo.",
        "Final price set by hand. Clear the field to calculate it again.";
    OrdPricingHint => "El precio unitario se toma del producto al agregarlo y queda fijo en el pedido. El descuento por cantidad se aplica solo según las reglas del producto. Podés cambiar el precio unitario o fijar el precio final de cada línea.",
        "The unit price is taken from the product when added and stays fixed in the order. The quantity discount is applied automatically from the product rules. You can change the unit price or fix each line's final price.";
    OrdColumnsTitle => "Columnas de la planilla", "Sheet columns";
    OrdColumnsIntro => "Nro, cliente, estado y acciones siempre se muestran. Elegí las demás y agregá las tuyas (también aparecen en el formulario).",
        "Number, customer, status and actions are always shown. Choose the others and add your own (they also appear in the form).";
    OrdCustomColumns => "Columnas personalizadas", "Custom columns";
    OrdNoCustom => "Todavía no agregaste columnas personalizadas.", "You have not added custom columns yet.";
    OrdColName => "Nombre de la columna", "Column name";
    OrdTypeText => "Texto", "Text";
    OrdTypeNumber => "Número", "Number";
    OrdAddColumn => "Agregar columna", "Add column";
    OrdRemoveColumn => "Quitar columna", "Remove column";
    OrdRemoveColumnConfirm => "¿Quitar la columna «{0}»? Se borran sus valores en todos los pedidos.",
        "Remove the column “{0}”? Its values are deleted from every order.";
    ErrOrdNumber => "El número de pedido debe ser un entero mayor a 0.",
        "The order number must be a whole number greater than 0.";
    ErrOrdNumberTaken => "Ya existe otro pedido con ese número.", "Another order already has that number.";
    ErrOrdCustomer => "El nombre del cliente es obligatorio.", "The customer name is required.";
    ErrOrdDate => "La fecha no es válida (usá dd/mm/aaaa).", "The date is not valid (use dd/mm/yyyy).";
    ErrOrdNoLines => "Agregá al menos un producto.", "Add at least one product.";
    ErrOrdLineQty => "La cantidad de cada producto debe ser un número mayor a 0.",
        "Each product quantity must be a number greater than 0.";
    ErrOrdLineAmount => "Los precios deben ser números iguales o mayores a 0.",
        "Prices must be numbers equal to or greater than 0.";
    ErrOrdAdjustment => "El ajuste debe ser un número (puede ser negativo).", "The adjustment must be a number (it can be negative).";
    ErrOrdDeposit => "La seña debe ser un número igual o mayor a 0.", "The deposit must be a number equal to or greater than 0.";
    ErrOrdExtra => "Revisá las columnas personalizadas de tipo número.", "Check the number-type custom columns.";
    ErrOrdAmount => "Valor inválido: usá un número igual o mayor a 0.", "Invalid value: use a number equal to or greater than 0.";
    ErrOrdColumn => "Esa columna ya no existe.", "That column no longer exists.";
    ErrOrdColName => "El nombre de la columna es obligatorio.", "The column name is required.";
    ErrOrdColTaken => "Ya existe una columna con ese nombre.", "A column with that name already exists.";
    ErrOrdColMax => "Alcanzaste el máximo de 12 columnas personalizadas.", "You reached the maximum of 12 custom columns.";

    // --- Gastos y ganancias
    HomeFinanceMonth => "Neto del mes: {0}", "Net this month: {0}";
    FinPeriod => "Período", "Period";
    FinPeriodAll => "Todo el historial", "All history";
    FinPeriodYear => "Año", "Year";
    FinPeriodMonth => "Mes", "Month";
    FinPeriodDay => "Día", "Day";
    FinDayHint => "dd/mm/aaaa", "dd/mm/yyyy";
    FinDayInvalid => "Fecha no válida: se muestra la última fecha válida.", "Invalid date: the last valid date is shown.";
    FinMonth1 => "Enero", "January";
    FinMonth2 => "Febrero", "February";
    FinMonth3 => "Marzo", "March";
    FinMonth4 => "Abril", "April";
    FinMonth5 => "Mayo", "May";
    FinMonth6 => "Junio", "June";
    FinMonth7 => "Julio", "July";
    FinMonth8 => "Agosto", "August";
    FinMonth9 => "Septiembre", "September";
    FinMonth10 => "Octubre", "October";
    FinMonth11 => "Noviembre", "November";
    FinMonth12 => "Diciembre", "December";
    FinNew => "Nuevo registro", "New entry";
    FinFormNew => "Nuevo registro", "New entry";
    FinFormEdit => "Editar registro", "Edit entry";
    FinCatSales => "Venta manual", "Manual sale";
    FinCatOtherIncome => "Ingreso manual / inyección de dinero", "Manual income / cash injection";
    FinCatStockPurchase => "Reposición de stock", "Stock replenishment";
    FinCatOperating => "Gasto fijo", "Fixed expense";
    FinCatOther => "Gasto vario / retiro", "Miscellaneous expense / withdrawal";
    FinStockPurchases => "Reposición de stock", "Stock replenishment";
    FinOperating => "Gastos fijos", "Fixed expenses";
    FinOtherExpenses => "Gastos varios / retiros", "Miscellaneous expenses / withdrawals";
    FinTotalExpenses => "Total de gastos", "Total expenses";
    FinOrdersCollected => "Pedidos cobrados ({0})", "Orders collected ({0})";
    FinManualSales => "Ventas manuales", "Manual sales";
    FinOtherIncome => "Ingresos manuales / inyección", "Manual income / cash injection";
    FinGross => "Ganancia bruta", "Gross profit";
    FinNet => "Ganancia neta", "Net profit";
    FinMargin => "Margen neto", "Net margin";
    FinGrossNote => "Bruta = total de ingresos cobrados (pedidos completados, señas, ventas e ingresos manuales).",
        "Gross = total income collected (completed orders, deposits, sales and manual income).";
    FinNetNote => "Neta = bruta − gastos (reposición de stock, gastos fijos y varios / retiros).",
        "Net = gross − expenses (stock replenishment, fixed and miscellaneous expenses / withdrawals).";
    FinCashBalance => "Saldo del período", "Period balance";
    FinReceivable => "Faltante a cobrar", "Outstanding to collect";
    FinCashNote => "Los pedidos se cuentan por su fecha: «Completado» suma el total y «Señado» suma la seña. Los cancelados no cuentan.",
        "Orders are counted by their date: “Completed” adds the total and “Deposit paid” adds the deposit. Cancelled orders are ignored.";
    FinNoData => "Sin movimientos en este período.", "No activity in this period.";
    FinMonthly => "Resumen por mes", "Monthly summary";
    FinColMonth => "Mes", "Month";
    FinColIncome => "Ingresos", "Income";
    FinColExpenses => "Gastos", "Expenses";
    FinColGross => "Bruta", "Gross";
    FinColNet => "Neta", "Net";
    FinEntries => "Registros manuales", "Manual entries";
    FinSearchHint => "Buscar por descripción o fecha…", "Search by description or date…";
    FinKindAll => "Todos", "All";
    FinKindIncome => "Ingresos", "Income";
    FinKindExpense => "Gastos", "Expenses";
    FinColDate => "Fecha", "Date";
    FinColCategory => "Categoría", "Category";
    FinColDescription => "Descripción", "Description";
    FinColAmount => "Monto", "Amount";
    FinCount => "Mostrando {0} de {1} registros", "Showing {0} of {1} entries";
    FinEmpty => "Todavía no hay registros manuales. Usá «Nuevo registro» para cargar una compra, un gasto o una venta.",
        "There are no manual entries yet. Use “New entry” to add a purchase, an expense or a sale.";
    FinNoResults => "Ningún registro coincide con la búsqueda o el filtro.", "No entries match the search or filter.";
    FinDeleteConfirm => "¿Eliminar el registro {0}? Esta acción no se puede deshacer desde la aplicación (sí desde un respaldo).",
        "Delete entry {0}? This cannot be undone from the app (only from a backup).";
    ErrFinDate => "La fecha no es válida (usá dd/mm/aaaa).", "The date is not valid (use dd/mm/yyyy).";
    ErrFinAmount => "El monto debe ser un número mayor a 0.", "The amount must be a number greater than 0.";

    // --- Proveedores
    HomeCountSuppliers => "Proveedores: {0}", "Suppliers: {0}";
    SupSearchHint => "Buscar por nombre, descripción o contacto…", "Search by name, description or contact…";
    SupNew => "Nuevo proveedor", "New supplier";
    SupFormNew => "Nuevo proveedor", "New supplier";
    SupFormEdit => "Editar proveedor", "Edit supplier";
    SupColName => "Nombre", "Name";
    SupColLink => "Link de página", "Page link";
    SupColDescription => "Descripción corta", "Short description";
    SupColContact => "Teléfono o correo", "Phone or email";
    SupUrlHint => "https://ejemplo.com", "https://example.com";
    SupOpenLink => "Abrir la página en el navegador", "Open the page in the browser";
    SupCount => "Mostrando {0} de {1} proveedores", "Showing {0} of {1} suppliers";
    SupEmpty => "Todavía no hay proveedores. Usá «Nuevo proveedor» para cargar el primero.",
        "There are no suppliers yet. Use “New supplier” to add the first one.";
    SupNoResults => "Ningún proveedor coincide con la búsqueda.", "No suppliers match the search.";
    SupDeleteConfirm => "¿Eliminar {0}? Esta acción no se puede deshacer desde la aplicación (sí desde un respaldo).",
        "Delete {0}? This cannot be undone from the app (only from a backup).";
    ErrSupName => "El nombre es obligatorio.", "The name is required.";
    ErrSupUrl => "El link no es válido (ejemplo: https://sitio.com).", "The link is not valid (example: https://site.com).";

    // --- Calculadora / simulador
    HomeCountScenarios => "Escenarios: {0}", "Scenarios: {0}";
    CalcIntro => "Estimá el costo, sumá gastos y recargos, y obtené el precio de venta y la ganancia esperada.",
        "Estimate the cost, add expenses and surcharges, and get the sale price and expected profit.";
    CalcCostsTitle => "Costos base", "Base costs";
    CalcLineLabel => "Concepto", "Item";
    CalcLineQty => "Cantidad", "Quantity";
    CalcLineUnit => "Costo unitario", "Unit cost";
    CalcLineSubtotal => "Subtotal", "Subtotal";
    CalcAddLine => "Agregar línea", "Add line";
    CalcFromStock => "Tomar de Stock…", "Take from Stock…";
    CalcFromProduct => "Tomar de un producto…", "Take from a product…";
    CalcPickerFilter => "Filtrar…", "Filter…";
    CalcNoStock => "No hay elementos en Stock.", "There are no items in Stock.";
    CalcNoProducts => "No hay productos creados.", "There are no products yet.";
    CalcNoMatches => "Nada coincide con el filtro.", "Nothing matches the filter.";
    CalcNoLines => "Todavía no agregaste costos. Podés escribirlos o tomarlos de Stock o de un producto.",
        "You have not added costs yet. You can type them or take them from Stock or a product.";
    CalcLineRemove => "Quitar línea", "Remove line";
    CalcUnits => "Unidades que rinde este costo", "Units this cost yields";
    CalcUnitsHint => "Si los costos son de un lote, indicá cuántas unidades salen de él.",
        "If the costs are for a batch, enter how many units it yields.";
    CalcExtrasTitle => "Gastos y recargos estimados", "Estimated expenses and surcharges";
    CalcAddExtra => "Agregar gasto o recargo", "Add expense or surcharge";
    CalcExtraLabel => "Concepto", "Item";
    CalcExtraKind => "Tipo", "Type";
    CalcKindFixed => "Monto fijo", "Fixed amount";
    CalcKindPctCost => "% sobre el costo", "% of cost";
    CalcKindPctPrice => "% sobre el precio", "% of price";
    CalcExtraValue => "Valor", "Value";
    CalcNoExtras => "Sin gastos ni recargos adicionales.", "No additional expenses or surcharges.";
    CalcExtraHint => "Los % sobre el precio (comisiones, impuestos) se descuentan de lo que cobrás.",
        "Percentages of the price (fees, taxes) are deducted from what you collect.";
    CalcExtraRemove => "Quitar gasto o recargo", "Remove expense or surcharge";
    CalcPricingTitle => "Precio de venta", "Sale price";
    CalcModeMarkup => "Margen sobre costo", "Margin over cost";
    CalcModeMargin => "Margen sobre precio", "Margin over price";
    CalcModePrice => "Precio fijo", "Fixed price";
    CalcValueMarkup => "Margen deseado sobre el costo (%)", "Desired margin over cost (%)";
    CalcValueMargin => "Margen deseado sobre el precio (%)", "Desired margin over price (%)";
    CalcValuePrice => "Precio de venta por unidad", "Sale price per unit";
    CalcResults => "Resultado", "Result";
    CalcBaseCost => "Costo base", "Base cost";
    CalcFixedExtras => "Gastos fijos", "Fixed expenses";
    CalcPctCostExtras => "Recargos sobre el costo", "Cost surcharges";
    CalcTotalCost => "Costo total", "Total cost";
    CalcUnitCost => "Costo por unidad", "Cost per unit";
    CalcPriceSuggested => "Precio sugerido por unidad", "Suggested price per unit";
    CalcPriceFixed => "Precio de venta por unidad", "Sale price per unit";
    CalcPriceFees => "Comisiones / impuestos por unidad", "Fees / taxes per unit";
    CalcProfitUnit => "Ganancia por unidad", "Profit per unit";
    CalcProfitTotal => "Ganancia esperada total", "Total expected profit";
    CalcRevenue => "Ingresos totales", "Total revenue";
    CalcMarkup => "Margen sobre costo", "Margin over cost";
    CalcMargin => "Margen sobre precio", "Margin over price";
    CalcBreakEven => "Precio de equilibrio", "Break-even price";
    CalcImpossible => "No se puede calcular: las unidades deben ser mayores a 0 y el margen deseado más los % sobre el precio deben sumar menos de 100 %.",
        "Cannot calculate: units must be greater than 0 and the desired margin plus the price percentages must add up to less than 100%.";
    CalcScenarios => "Escenarios guardados", "Saved scenarios";
    CalcScenarioName => "Nombre del escenario", "Scenario name";
    CalcSave => "Guardar escenario", "Save scenario";
    CalcSaveHint => "Si el nombre ya existe, se actualiza ese escenario.", "If the name already exists, that scenario is updated.";
    CalcNoScenarios => "Todavía no guardaste escenarios.", "You have not saved scenarios yet.";
    CalcLoad => "Cargar", "Load";
    CalcClear => "Limpiar todo", "Clear all";
    CalcDeleteConfirm => "¿Eliminar el escenario {0}? Esta acción no se puede deshacer desde la aplicación (sí desde un respaldo).",
        "Delete the scenario {0}? This cannot be undone from the app (only from a backup).";
    ErrCalcUnits => "Las unidades deben ser un número mayor a 0.", "Units must be a number greater than 0.";
    ErrCalcLineQty => "Revisá las cantidades de los costos: deben ser números iguales o mayores a 0.",
        "Check the cost quantities: they must be numbers equal to or greater than 0.";
    ErrCalcLineCost => "Revisá los costos unitarios: deben ser números iguales o mayores a 0.",
        "Check the unit costs: they must be numbers equal to or greater than 0.";
    ErrCalcExtra => "Revisá los valores de gastos y recargos.", "Check the expense and surcharge values.";
    ErrCalcValue => "Revisá el valor del margen o del precio.", "Check the margin or price value.";
    ErrCalcName => "Poné un nombre al escenario para guardarlo.", "Give the scenario a name to save it.";
    ErrCalcFix => "Corregí los errores para poder guardar.", "Fix the errors to be able to save.";
    ErrCalcMax => "Alcanzaste el máximo de escenarios guardados.", "You reached the maximum number of saved scenarios.";

    // --- Descuentos por cantidad (Productos)
    ProdDiscountsTitle => "Descuentos por cantidad", "Quantity discounts";
    ProdDiscountsHint => "Si la cantidad del pedido es mayor o igual al umbral, se aplica ese % de descuento. Si cumple varias reglas, se usa la de mayor umbral.",
        "If the order quantity is greater than or equal to the threshold, that discount % applies. If several rules match, the one with the highest threshold is used.";
    ProdNoDiscounts => "Sin descuentos por cantidad.", "No quantity discounts.";
    ProdDiscountMin => "Cantidad desde (≥)", "Quantity from (≥)";
    ProdDiscountPercent => "Descuento (%)", "Discount (%)";
    ProdDiscountAdd => "Agregar regla de descuento", "Add discount rule";
    ProdDiscountRemove => "Quitar regla", "Remove rule";
    ErrProdDiscountQty => "El umbral de cada descuento debe ser un número mayor a 0.", "Each discount threshold must be a number greater than 0.";
    ErrProdDiscountPct => "El descuento debe ser un número mayor a 0 y hasta 100.", "The discount must be a number greater than 0 and up to 100.";
    ErrProdDiscountDup => "Hay dos descuentos con el mismo umbral de cantidad.", "Two discounts share the same quantity threshold.";

    // --- Reposición de stock
    StockReplenish => "Reponer elemento", "Replenish item";
    RepTitle => "Reponer elemento", "Replenish item";
    RepSearchHint => "Buscar por Nro o nombre…", "Search by no. or name…";
    RepPick => "Elegí el elemento a reponer:", "Choose the item to replenish:";
    RepNoMatches => "Ningún elemento coincide.", "No items match.";
    RepChange => "Cambiar elemento", "Change item";
    RepCurrentQty => "Cantidad actual: {0}", "Current quantity: {0}";
    RepAddQty => "Cantidad a sumar", "Quantity to add";
    RepUnitPrice => "Nuevo precio unitario", "New unit price";
    RepExpense => "Gasto de reposición", "Replenishment expense";
    RepExpenseHint => "Se calcula como cantidad × precio unitario. Escribí otro monto para fijarlo; con 0 no se registra gasto.",
        "Calculated as quantity × unit price. Type another amount to fix it; with 0 no expense is recorded.";
    RepDate => "Fecha", "Date";
    RepConfirm => "Reponer", "Replenish";
    RepDescription => "Reposición: {0} ×{1}", "Replenishment: {0} ×{1}";
    ErrRepItem => "Elegí un elemento de la lista.", "Choose an item from the list.";
    ErrRepQty => "La cantidad a sumar debe ser un número mayor a 0.", "The quantity to add must be a number greater than 0.";
    ErrRepPrice => "El precio unitario debe ser un número igual o mayor a 0.", "The unit price must be a number equal to or greater than 0.";
    ErrRepExpense => "El gasto debe ser un número igual o mayor a 0.", "The expense must be a number equal to or greater than 0.";

    // --- Pedidos: descuentos, stock y cancelaciones
    OrdColSubtotal => "Subtotal", "Subtotal";
    OrdDiscount => "Descuento", "Discount";
    OrdLineDiscount => "Descuento", "Discount";
    OrdRefCost => "Costo de insumos (referencia)", "Supplies cost (reference)";
    OrdRefCostNote => "Sólo referencia: el gasto de los insumos se registra al reponer el stock y no se vuelve a restar en caja.",
        "Reference only: the supplies expense is recorded when replenishing stock and is not deducted again in cash.";
    OrdStockNote => "Al guardar, los insumos del pedido se descuentan del stock.", "When saved, the order's supplies are deducted from stock.";
    OrdStockWarn => "Stock insuficiente de {0}: faltan {1}.", "Not enough stock of {0}: {1} short.";
    OrdCancelTitle => "Pedido {0} cancelado: ¿se recuperó el stock?", "Order {0} cancelled: was the stock recovered?";
    OrdCancelRecovered => "Sí, devolver los insumos al stock", "Yes, return the supplies to stock";
    OrdCancelKept => "No, quedó hecho (no se devuelve)", "No, it was already made (not returned)";
    OrdCancelAbort => "No cancelar", "Do not cancel";
    OrdFormStockRecovered => "Stock recuperado (devolver insumos)", "Stock recovered (return supplies)";
    OrdFormStockKept => "Quedó hecho (no se devuelve)", "Already made (not returned)";
    OrdBadgeRecovered => "Stock devuelto", "Stock returned";
    OrdBadgeKept => "Quedó hecho · stock no devuelto", "Already made · stock not returned";
    OrdResell => "Registrar venta posterior", "Record later sale";
    OrdResellTitle => "Venta de un pedido cancelado que quedó hecho", "Sale of a cancelled order that was already made";
    OrdResellAmount => "Importe cobrado", "Amount collected";
    OrdResellDate => "Fecha de venta", "Sale date";
    OrdResellConfirm => "Registrar ingreso", "Record income";
    OrdResold => "Venta posterior registrada", "Later sale recorded";
    OrdResellDescription => "Venta posterior del pedido #{0} (cancelado)", "Later sale of order #{0} (cancelled)";
    ErrOrdResellAmount => "El importe debe ser un número mayor a 0.", "The amount must be a number greater than 0.";

    // --- Gastos y ganancias: resumen, gráficos y cierre de caja
    FinGrossShort => "Todo lo cobrado", "Everything collected";
    FinColType => "Tipo", "Type";
    FinCashButton => "Cierre de caja", "Cash close";
    FinBack => "Volver al resumen", "Back to summary";
    FinPieIncome => "Ingresos por origen", "Income by source";
    FinPieExpense => "Gastos por tipo", "Expenses by type";
    FinLineTitle => "Ingresos y gastos", "Income and expenses";
    FinLineByMonth => "por mes", "by month";
    FinLineByDay => "por día", "by day";
    FinNoChart => "Elegí «Todo», un año o un mes para ver la evolución.", "Choose “All”, a year or a month to see the trend.";
    FinNoChartData => "Sin datos para graficar.", "No data to plot.";
    FinLegendIncome => "Ingresos (línea continua)", "Income (solid line)";
    FinLegendExpense => "Gastos (línea punteada)", "Expenses (dashed line)";
    FinRefCost => "Costo de insumos de pedidos (referencia, no se resta)", "Orders' supplies cost (reference, not deducted)";
    FinCashDetail => "Cierre de caja: detalle de movimientos", "Cash close: movement details";
    FinCashEntries => "Entradas", "Cash in";
    FinCashExits => "Salidas", "Cash out";
    FinColOrigin => "Origen", "Source";
    FinOriginOrder => "Pedido #{0}", "Order #{0}";
    FinOriginDeposit => "Seña del pedido #{0}", "Deposit of order #{0}";
    FinNoMovements => "Sin movimientos en este período.", "No movements in this period.";
    FinTotalIn => "Total de entradas", "Total cash in";
    FinTotalOut => "Total de salidas", "Total cash out";

    // --- Pestañas de configuración
    SettingsTitle => "Configuración", "Settings";
    TabRegional => "Moneda y formato", "Currency & format";
    TabAppearance => "Apariencia", "Appearance";
    TabColumns => "Columnas", "Columns";
    TabData => "Datos y respaldos", "Data & backups";

    // --- Regional
    Language => "Idioma", "Language";
    LangEs => "Español", "Spanish";
    LangEn => "English", "English";
    CurrencyCode => "Código de moneda", "Currency code";
    CurrencySymbol => "Símbolo", "Symbol";
    SymbolPosition => "Posición del símbolo", "Symbol position";
    PosBefore => "Antes del importe", "Before amount";
    PosAfter => "Después del importe", "After amount";
    MoneyDecimals => "Decimales de importes", "Amount decimals";
    QuantityDecimals => "Decimales de cantidades", "Quantity decimals";
    DecimalSeparator => "Separador decimal", "Decimal separator";
    ThousandsSeparator => "Separador de miles", "Thousands separator";
    SepComma => "Coma (,)", "Comma (,)";
    SepDot => "Punto (.)", "Dot (.)";
    SepSpace => "Espacio", "Space";
    SepApostrophe => "Apóstrofo (')", "Apostrophe (')";
    SepNone => "Ninguno", "None";
    SepHint => "El separador de miles se ajusta solo si coincide con el decimal.",
        "The thousands separator adjusts itself if it matches the decimal one.";
    Preview => "Vista previa", "Preview";

    // --- Apariencia
    Theme => "Tema", "Theme";
    ThemeLight => "Claro", "Light";
    ThemeDark => "Oscuro", "Dark";
    Density => "Densidad", "Density";
    DensityCompact => "Compacta", "Compact";
    DensitySpacious => "Espaciosa", "Spacious";

    // --- Columnas
    ColumnsIntro => "Elegí qué columnas mostrar en las tablas según tu rubro. Nombre y Stock siempre están visibles.",
        "Choose which table columns to show for your line of business. Name and Stock are always visible.";
    ColName => "Nombre", "Name";
    ColCode => "Código", "Code";
    ColCategory => "Categoría", "Category";
    ColUnit => "Unidad", "Unit";
    ColStock => "Stock", "Stock";
    ColMinStock => "Stock mínimo", "Min. stock";
    ColPrice => "Precio de referencia", "Reference price";
    ColUnitCost => "Costo unitario", "Unit cost";
    ColSuppliesCost => "Costo de insumos", "Supplies cost";
    ColExpiry => "Vencimiento", "Expiry";
    PreviewSampleNote => "Datos de ejemplo para ver cómo quedan las tablas.",
        "Sample data to preview how tables will look.";

    // --- Datos de ejemplo (vista previa)
    SampleName1 => "Harina 000", "All-purpose flour";
    SampleName2 => "Pan lactal", "Sliced bread";
    SampleName3 => "Aceite de girasol", "Sunflower oil";
    SampleCat1 => "Insumo", "Supply";
    SampleCat2 => "Producto", "Product";
    UnitKg => "kg", "kg";
    UnitUnit => "u", "pcs";
    UnitL => "l", "l";

    // --- Datos y respaldos
    DataFolder => "Carpeta de datos", "Data folder";
    DataSafetyNote => "Cada guardado es atómico (archivo temporal + reemplazo) y deja una copia previa en data.json.bak. Además se conservan los últimos {0} respaldos con fecha.",
        "Every save is atomic (temp file + replace) and leaves the previous copy in data.json.bak. The last {0} dated backups are also kept.";
    BtnOpenFolder => "Abrir carpeta", "Open folder";
    BtnBackupNow => "Crear respaldo ahora", "Create backup now";
    BackupList => "Respaldos disponibles", "Available backups";
    NoBackups => "Todavía no hay respaldos.", "There are no backups yet.";
    BtnRestore => "Restaurar", "Restore";
    RestoreConfirm => "¿Restaurar {0}? Los datos actuales se guardan antes como respaldo.",
        "Restore {0}? Current data is saved as a backup first.";

    // --- Estado y mensajes
    StatusSaved => "Guardado a las {0}", "Saved at {0}";
    StatusPending => "Guardando cambios…", "Saving changes…";
    StatusError => "Error al guardar", "Save error";
    StatusReady => "Listo", "Ready";
    NoticeFresh => "Primer inicio: se creó un archivo de datos nuevo.",
        "First run: a new data file was created.";
    NoticeRecovered => "El archivo de datos estaba dañado. Se recuperó desde {0}. La copia dañada se conservó en {1}.",
        "The data file was damaged. It was recovered from {0}. The damaged copy was kept at {1}.";
    NoticeRecoveredMissing => "No se encontró el archivo de datos. Se recuperó desde {0}.",
        "The data file was not found. It was recovered from {0}.";
    NoticeUnrecoverable => "El archivo de datos estaba dañado y no hay un respaldo válido. Se inició con datos vacíos. La copia dañada se conservó en {0}.",
        "The data file was damaged and no valid backup exists. Starting with empty data. The damaged copy was kept at {0}.";
    NoticeUnrecoverableNoCopy => "No se pudo leer el archivo de datos y no hay un respaldo válido. Se inició con datos vacíos; el archivo original no se modificó.",
        "The data file could not be read and no valid backup exists. Starting with empty data; the original file was not modified.";
    MsgSaveError => "No se pudieron guardar los datos: {0}", "Could not save data: {0}";
    MsgBackupCreated => "Respaldo creado: {0}", "Backup created: {0}";
    MsgBackupError => "No se pudo crear el respaldo: {0}", "Could not create backup: {0}";
    MsgRestored => "Datos restaurados desde {0}", "Data restored from {0}";
    MsgRestoreError => "No se pudo restaurar: {0}", "Could not restore: {0}";
    MsgOpenFolderError => "No se pudo abrir la carpeta: {0}", "Could not open folder: {0}";
}

impl Lang {
    pub fn t(self, key: Key) -> &'static str {
        let (es, en) = key.pair();
        match self {
            Lang::Es => es,
            Lang::En => en,
        }
    }

    /// Texto con marcadores `{0}`, `{1}`... reemplazados por `args`.
    pub fn tf(self, key: Key, args: &[&str]) -> String {
        let mut s = self.t(key).to_owned();
        for (i, a) in args.iter().enumerate() {
            s = s.replace(&format!("{{{i}}}"), a);
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn placeholders(s: &str) -> Vec<String> {
        let mut v: Vec<String> = (0..4)
            .map(|i| format!("{{{i}}}"))
            .filter(|p| s.contains(p.as_str()))
            .collect();
        v.sort();
        v
    }

    #[test]
    fn no_empty_texts() {
        for &k in Key::ALL {
            let (es, en) = k.pair();
            assert!(!es.trim().is_empty(), "{k:?} vacío en ES");
            assert!(!en.trim().is_empty(), "{k:?} vacío en EN");
        }
    }

    #[test]
    fn placeholders_match_between_languages() {
        for &k in Key::ALL {
            let (es, en) = k.pair();
            assert_eq!(
                placeholders(es),
                placeholders(en),
                "{k:?}: marcadores distintos"
            );
        }
    }

    #[test]
    fn tf_replaces() {
        assert_eq!(
            Lang::Es.tf(Key::MsgBackupCreated, &["data_1.json"]),
            "Respaldo creado: data_1.json"
        );
        assert_eq!(
            Lang::En.tf(Key::MsgBackupCreated, &["data_1.json"]),
            "Backup created: data_1.json"
        );
    }
}
