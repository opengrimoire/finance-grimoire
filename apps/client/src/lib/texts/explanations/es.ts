import type { Texts } from "../en";

/** The same explanations as in English, with the accounting words of Mexican companies. */
export const explanations: Texts["explanations"] = {
  measures: {
    revenue: {
      what: "Lo que la empresa obtuvo por vender sus bienes y servicios, antes de restar cualquier costo.",
      beware:
        "Los ingresos se registran cuando la empresa entrega el bien o el servicio, así que el cliente puede pagar antes o después.",
    },
    cost_of_revenue: {
      what: "El costo directo de los bienes y servicios que la empresa vendió.",
      beware: "Cada empresa decide qué incluye aquí, y algunas muestran la depreciación en otra línea.",
    },
    gross_profit: {
      what: "Lo que queda de los ingresos después del costo de ventas.",
      beware:
        "Dos empresas solo se pueden comparar aquí si incluyen los mismos costos en el costo de ventas.",
    },
    research_and_development: {
      what: "Lo que la empresa gastó en buscar conocimientos nuevos y en crear o mejorar productos.",
      beware:
        "La mayor parte cuenta como gasto de inmediato, aunque los productos den ingresos años después.",
    },
    selling_general_and_administrative: {
      what: "Lo que cuesta vender, como la publicidad, y dirigir la empresa, como las oficinas y los directivos.",
      beware: "Una empresa puede incluir aquí un gasto que otra muestra en una línea distinta.",
    },
    other_operating_expenses: {
      what: "Los gastos de operación que no tienen una línea propia en esta tabla.",
      beware:
        "Es lo que las otras líneas dejan fuera, así que puede mezclar gastos habituales con gastos no recurrentes.",
    },
    operating_income: {
      what: "Lo que la empresa ganó con su negocio, antes de intereses e impuestos a la utilidad.",
      beware: "Las normas contables no exigen esta línea, así que algunas empresas no la reportan.",
    },
    interest_expense: {
      what: "Lo que costó la deuda de la empresa en el periodo.",
      beware: "Normalmente no incluye los intereses que se sumaron al costo de un edificio o de una máquina.",
    },
    other_non_operating_income: {
      what: "Lo que la empresa ganó o perdió fuera de su negocio, por ejemplo con inversiones.",
      beware:
        "Es lo que las otras líneas dejan fuera, así que mezcla cosas distintas, como los intereses recibidos.",
    },
    income_before_tax: {
      what: "Lo que la empresa ganó después de todos los gastos, excepto los impuestos a la utilidad.",
      beware: "Incluye ganancias y pérdidas que ocurren una sola vez, como la venta de un edificio.",
    },
    income_tax: {
      what: "Los impuestos que corresponden a la utilidad del periodo.",
      beware:
        "No son los impuestos que la empresa pagó en efectivo, porque una parte puede pagarse en otros años.",
    },
    other_income_after_tax: {
      what: "Utilidad que la empresa suma después de sus impuestos, como su parte en las ganancias de una empresa de la que es dueña en parte.",
      beware: "Es lo que las otras líneas dejan fuera, y en la mayoría de las empresas es cero.",
    },
    income_from_continuing_operations: {
      what: "Lo que la empresa ganó, después de impuestos, con los negocios que conserva.",
      beware:
        "Cuando una empresa deja un negocio grande, los reportes posteriores también lo quitan de los años pasados.",
    },
    income_from_discontinued_operations: {
      what: "Lo que la empresa ganó o perdió, después de impuestos, con un negocio grande que dejó o que está por vender.",
      beware: "Incluye la ganancia o la pérdida de la venta, así que puede cambiar mucho de un año a otro.",
    },
    net_income: {
      what: "Lo que queda después de todos los gastos e impuestos.",
      beware: "No es efectivo, e incluye la parte de otros dueños de las empresas del grupo.",
    },
    income_of_minority_owners: {
      what: "La parte de la utilidad neta que es de los otros dueños de empresas que el grupo controla sin ser el único dueño.",
      beware: "Un número negativo significa que esos dueños asumen una parte de una pérdida.",
    },
    net_income_to_parent: {
      what: "La parte de la utilidad neta que es de los accionistas de la empresa controladora.",
      beware: "Muchos reportes llaman “utilidad neta” a esta línea, sin la parte de los otros dueños.",
    },
    preferred_dividends: {
      what: "Lo que se resta de la utilidad neta antes de la parte de las acciones comunes, sobre todo dividendos preferentes.",
      beware: "Cuenta lo que corresponde al periodo, y la empresa puede pagarlo en otro.",
    },
    net_income_to_common: {
      what: "La parte de la utilidad neta que es de las acciones comunes.",
      beware: "La utilidad por acción parte de este número, que puede ser menor que la utilidad neta.",
    },
    ebit: {
      what: "Lo que la empresa ganó antes del costo de su deuda y de los impuestos a la utilidad.",
      beware: "Incluye ingresos fuera del negocio, así que puede ser distinta de la utilidad de operación.",
    },
    ebitda: {
      what: "Lo que la empresa ganó antes de intereses, impuestos a la utilidad, depreciación y amortización.",
      beware:
        "No es efectivo, y muchas empresas publican un “EBITDA ajustado” que también excluye otros gastos.",
    },
    earnings_per_share: {
      what: "La parte de la utilidad que corresponde a una acción común.",
      beware: "También cambia cuando cambia el número de acciones, por ejemplo después de una recompra.",
    },
    diluted_earnings_per_share: {
      what: "La utilidad por acción como si las opciones, las acciones para empleados y otros derechos ya fueran acciones.",
      beware:
        "En un periodo con pérdida suele ser igual a la básica, porque las normas dejan fuera esos derechos.",
    },
    average_shares: {
      what: "El número promedio de acciones comunes durante el periodo.",
      beware:
        "Después de una división de acciones (split), la aplicación convierte las anteriores, así que un número pasado puede diferir del de su reporte.",
    },
    diluted_average_shares: {
      what: "El número promedio de acciones comunes, más las que pueden sumar las opciones y otros derechos.",
      beware: "Deja fuera los derechos que harían mayor la utilidad por acción.",
    },
    dividends_per_share: {
      what: "Los dividendos de una acción común en el periodo.",
      beware:
        "Unos reportes dan los dividendos decretados y otros los pagados, muchas veces en otro periodo.",
    },
    cash: {
      what: "Dinero en el banco e inversiones muy seguras que se vuelven efectivo en unos tres meses.",
      beware: "Es el monto de un solo día, y puede ser muy distinto unos días antes o después.",
    },
    short_term_investments: {
      what: "Valores y depósitos que la empresa puede convertir en efectivo en alrededor de un año.",
      beware: "Algunas empresas tienen muchos más valores en las inversiones a largo plazo.",
    },
    receivables: {
      what: "Lo que los clientes todavía deben por bienes y servicios que ya recibieron.",
      beware: "La empresa resta lo que no espera cobrar, y esa parte es una estimación.",
    },
    inventories: {
      what: "Mercancía para vender, productos en proceso y materiales.",
      beware:
        "Hay distintos métodos para valuar los inventarios, así que los mismos bienes pueden tener montos distintos.",
    },
    other_current_assets: {
      what: "Los activos circulantes que no tienen una línea propia en esta tabla, como los pagos anticipados.",
      beware: "Es lo que las otras líneas dejan fuera, así que su contenido cambia de una empresa a otra.",
    },
    current_assets: {
      what: "El efectivo y lo que la empresa espera usar o convertir en efectivo en un año.",
      beware: "El límite es mayor que un año si la empresa necesita más tiempo para producir y vender.",
    },
    property_plant_and_equipment: {
      what: "Terrenos, edificios, máquinas y otros bienes físicos que la empresa usa, después de la depreciación.",
      beware: "Parte de lo que la empresa pagó en el pasado, y no del precio de hoy.",
    },
    long_term_investments: {
      what: "Valores y partes de otras empresas que la empresa piensa conservar más de un año.",
      beware: "Unos cuentan a su precio de mercado y otros a su costo.",
    },
    goodwill: {
      what: "Lo que la empresa pagó por otras empresas por encima del valor de sus activos identificados menos sus pasivos.",
      beware:
        "Solo viene de adquisiciones, así que el prestigio que una empresa creó por sí misma no está aquí.",
    },
    intangible_assets: {
      what: "Activos sin forma física, como patentes, marcas y listas de clientes, después de la amortización.",
      beware: "Casi nunca incluye las marcas y los conocimientos que la propia empresa creó.",
    },
    other_non_current_assets: {
      what: "Los activos a largo plazo que no tienen una línea propia aquí, como bienes arrendados e impuestos diferidos.",
      beware: "Es lo que las otras líneas dejan fuera, así que su contenido cambia de una empresa a otra.",
    },
    assets: {
      what: "Todo lo que la empresa tiene y está registrado en sus libros.",
      beware:
        "Muchos montos parten de un costo pasado, así que el total no es lo que se obtendría al vender los activos.",
    },
    payables: {
      what: "Lo que la empresa debe a sus proveedores por bienes y servicios que ya recibió.",
      beware: "Algunas empresas solo lo reportan junto con otros montos que deben.",
    },
    short_term_debt: {
      what: "Dinero prestado que la empresa tiene que devolver en un año o menos.",
      beware:
        "Incluye la parte de la deuda a largo plazo que vence pronto y, en algunas empresas, también arrendamientos.",
    },
    other_current_liabilities: {
      what: "Los pasivos circulantes que no tienen una línea propia en esta tabla, como sueldos e impuestos por pagar.",
      beware: "Es lo que las otras líneas dejan fuera, así que su contenido cambia de una empresa a otra.",
    },
    current_liabilities: {
      what: "Lo que la empresa tiene que pagar o entregar en un año o menos.",
      beware: "Incluye los anticipos de clientes, que la empresa liquida con bienes o servicios.",
    },
    long_term_debt: {
      what: "Dinero prestado que la empresa tiene que devolver después de más de un año.",
      beware: "Algunas empresas incluyen los arrendamientos en esta línea, y otras los muestran en otra.",
    },
    other_non_current_liabilities: {
      what: "Los pasivos a largo plazo sin una línea propia aquí, como arrendamientos, pensiones e impuestos diferidos.",
      beware: "Es lo que las otras líneas dejan fuera, así que su contenido cambia de una empresa a otra.",
    },
    liabilities: {
      what: "Todo lo que la empresa debe a otros, o que todavía tiene que entregarles.",
      beware:
        "Un pago que solo es posible, como el de un juicio, no se registra aquí, pero las notas pueden describirlo.",
    },
    temporary_equity: {
      what: "Acciones que sus dueños podrían devolver a la empresa a cambio de dinero.",
      beware: "Está entre la deuda y el capital, así que el capital contable total no lo incluye.",
    },
    equity_of_parent: {
      what: "La parte del capital contable que es de los accionistas de la empresa controladora.",
      beware: "Puede ser negativa, por ejemplo después de grandes pérdidas o recompras de acciones.",
    },
    equity_of_minority_owners: {
      what: "La parte del capital contable que es de los otros dueños de empresas que el grupo controla sin ser el único dueño.",
      beware: "Es un monto de los libros, y no el precio de esa parte.",
    },
    total_equity: {
      what: "Lo que queda para los dueños al restar los pasivos de los activos.",
      beware: "Es un monto de los libros, y el valor de mercado de las acciones puede ser muy distinto.",
    },
    liabilities_and_equity: {
      what: "De dónde vino el dinero de los activos: lo que la empresa debe y lo que es de sus dueños.",
      beware: "Siempre es igual al activo total, así que no aporta un dato nuevo.",
    },
    total_debt: {
      what: "El dinero prestado que la empresa todavía tiene que devolver, a corto y a largo plazo.",
      beware: "Deja fuera los arrendamientos operativos, que otras fuentes a veces incluyen.",
    },
    net_debt: {
      what: "La deuda que quedaría si el efectivo y las inversiones a corto plazo pagaran una parte de ella.",
      beware:
        "No resta las inversiones a largo plazo, y es negativa si el efectivo y las inversiones a corto plazo superan la deuda.",
    },
    invested_capital: {
      what: "El dinero de acreedores y dueños que está invertido en el negocio, sin contar su efectivo.",
      beware: "Usa los montos de los libros, y otras fuentes pueden calcularlo de otra manera.",
    },
    preferred_equity: {
      what: "Acciones que reciben sus dividendos antes que las acciones comunes.",
      beware:
        "Algunos estados de situación financiera solo muestran un pequeño valor nominal, y no lo que pagaron los dueños.",
    },
    shares_outstanding: {
      what: "El número de acciones comunes que tienen los accionistas.",
      beware:
        "Viene de la portada del reporte, así que suele ser unas semanas más reciente que el fin del periodo.",
    },
    depreciation_and_amortization: {
      what: "El costo de máquinas, edificios, patentes y otros activos de larga duración, repartido entre sus años de uso.",
      beware: "Este costo no es un pago, porque el dinero de los activos sale cuando la empresa los paga.",
    },
    share_based_compensation: {
      what: "La parte del pago a los empleados que se hace con acciones o con derechos a recibirlas.",
      beware:
        "No usa efectivo, pero las acciones nuevas reducen la parte de cada uno de los demás accionistas.",
    },
    other_operating_cash_flow: {
      what: "Las otras diferencias entre la utilidad neta y el efectivo del negocio, como las cuentas que aún no se pagan.",
      beware: "Es lo que las otras líneas dejan fuera, así que mezcla muchas cosas distintas.",
    },
    operating_cash_flow: {
      what: "El efectivo que generó el negocio, menos el efectivo que usó.",
      beware: "Puede subir por un tiempo solo porque la empresa paga más tarde a sus proveedores.",
    },
    capital_expenditure: {
      what: "El efectivo que la empresa pagó por terrenos, edificios, máquinas y activos similares.",
      beware: "La tabla muestra un pago como número positivo, aunque el dinero salió de la empresa.",
    },
    acquisitions: {
      what: "El efectivo que la empresa pagó para comprar otras empresas, menos el efectivo que ellas tenían.",
      beware: "No incluye una compra que la empresa pagó con sus propias acciones.",
    },
    other_investing_cash_flow: {
      what: "El resto del efectivo que entró o salió por inversiones, como los valores que la empresa compró o vendió.",
      beware: "Es lo que las otras líneas dejan fuera, y un número negativo significa que salió dinero.",
    },
    investing_cash_flow: {
      what: "El efectivo por vender activos e inversiones, menos el que se pagó por los nuevos.",
      beware:
        "Un número negativo no es una pérdida: significa que la empresa pagó por activos más de lo que recibió.",
    },
    dividends_paid: {
      what: "El efectivo que la empresa pagó a sus accionistas como dividendos.",
      beware: "Puede incluir dividendos de acciones preferentes y de otros dueños del grupo.",
    },
    preferred_dividends_paid: {
      what: "La parte de los dividendos que es de los dueños de acciones preferentes.",
      beware: "Puede venir de las notas, que a veces cuentan dividendos decretados que aún no se pagan.",
    },
    share_repurchases: {
      what: "El efectivo que la empresa pagó para comprar sus propias acciones.",
      beware:
        "El número de acciones no siempre baja, porque los empleados pueden recibir acciones nuevas al mismo tiempo.",
    },
    net_borrowing: {
      what: "El dinero que la empresa pidió prestado, menos la deuda que pagó.",
      beware: "Un número negativo significa que pagó más de lo que pidió prestado.",
    },
    other_financing_cash_flow: {
      what: "El resto del efectivo que entró o salió con acreedores y dueños, como el dinero por acciones nuevas.",
      beware: "Es lo que las otras líneas dejan fuera, y un número negativo significa que salió dinero.",
    },
    financing_cash_flow: {
      what: "El efectivo que vino de acreedores y dueños, menos el que se les pagó.",
      beware:
        "Pagar deuda, dar dividendos y recomprar acciones lo hacen negativo, y son decisiones distintas.",
    },
    exchange_effect: {
      what: "Cuánto ganó o perdió el efectivo en otras monedas al medirlo en la moneda del reporte.",
      beware: "No se movió dinero: solo cambió el tipo de cambio.",
    },
    other_change_in_cash: {
      what: "Cambios en el efectivo fuera de las otras líneas, como el efectivo de un negocio que está por venderse.",
      beware: "Es lo que las otras líneas dejan fuera, y en la mayoría de los periodos es cero.",
    },
    change_in_cash: {
      what: "El efectivo al final del periodo, menos el efectivo al inicio.",
      beware:
        "Puede incluir efectivo restringido, así que puede ser distinto del cambio que muestra el estado de situación financiera.",
    },
    free_cash_flow: {
      what: "Lo que queda del flujo de efectivo de operación después de pagar edificios, máquinas y activos similares.",
      beware: "Las normas contables no lo definen, así que otras fuentes pueden dar otro número.",
    },
    market_value: {
      what: "El precio de todas las acciones comunes juntas.",
      beware: "Usa el precio de un día, y otro día da otro valor.",
    },
  },
  ratios: {
    current_ratio: {
      what: "Cuántas veces el activo circulante cubre lo que la empresa tiene que pagar o entregar en un año o menos.",
      beware: "Los inventarios cuentan completos, aunque tarden mucho en venderse.",
    },
    quick_ratio: {
      what: "Cuántas veces el efectivo, las inversiones a corto plazo y las cuentas por cobrar cubren el pasivo circulante.",
      beware:
        "Los anticipos de clientes cuentan como algo por pagar, aunque la empresa los liquida con bienes o servicios.",
    },
    cash_ratio: {
      what: "Cuántas veces el efectivo y las inversiones a corto plazo cubren el pasivo circulante.",
      beware: "Deja fuera el efectivo que el negocio genera durante ese año.",
    },
    days_of_inventory: {
      what: "Cuántos días, aproximadamente, pasan los bienes en la empresa antes de venderse.",
      beware:
        "Usa el promedio de dos fechas separadas por un año, así que quizá no se note una temporada con más mercancía.",
    },
    days_of_receivables: {
      what: "Cuántos días, aproximadamente, pasan hasta que los clientes pagan.",
      beware: "También cuentan las ventas de contado, así que los clientes con crédito tardan más que esto.",
    },
    days_of_payables: {
      what: "Cuántos días, aproximadamente, tarda la empresa en pagar a sus proveedores.",
      beware:
        "Compara todas las cuentas por pagar con el costo de ventas, aunque algunas son de otros gastos.",
    },
    cash_conversion_cycle: {
      what: "Cuántos días, aproximadamente, pasan entre el pago a los proveedores y el pago de los clientes.",
      beware:
        "Un número negativo significa que los clientes pagan antes de que la empresa pague a sus proveedores.",
    },
    asset_turnover: {
      what: "Cuántas veces los ingresos de 12 meses cubren el activo promedio.",
      beware: "Los activos viejos tienen un monto bajo en los libros, y eso basta para subir el número.",
    },
    gross_margin: {
      what: "La parte de los ingresos que queda después del costo de ventas.",
      beware:
        "Dos empresas solo se pueden comparar aquí si incluyen los mismos costos en el costo de ventas.",
    },
    operating_margin: {
      what: "La parte de los ingresos que queda después de todos los gastos de operación.",
      beware: "Incluye gastos que ocurren una sola vez, como cerrar una fábrica.",
    },
    net_margin: {
      what: "La parte de los ingresos que queda como utilidad neta.",
      beware: "Una ganancia no recurrente o un cambio de impuestos lo mueve, aunque el negocio sea el mismo.",
    },
    return_on_assets: {
      what: "La utilidad neta de 12 meses, como proporción del activo promedio.",
      beware:
        "La utilidad neta ya descuenta los intereses, así que la razón también depende de cuánta deuda hay.",
    },
    return_on_equity: {
      what: "La utilidad neta de 12 meses, como proporción del capital contable promedio de los accionistas.",
      beware:
        "Las pérdidas pasadas y las recompras reducen el capital contable, y eso sube la razón sin más utilidad.",
    },
    return_on_invested_capital: {
      what: "El EBIT de 12 meses después de impuestos, como proporción del dinero promedio de acreedores y dueños en el negocio, sin efectivo.",
      beware: "No hay una definición única, así que otras fuentes pueden dar otro número.",
    },
    debt_to_equity: {
      what: "A cuántas veces el capital contable equivale la deuda.",
      beware:
        "Las pérdidas y las recompras reducen el capital contable, y eso sube la razón sin deuda nueva.",
    },
    debt_to_assets: {
      what: "El tamaño de la deuda, como proporción de todos los activos.",
      beware: "No incluye otros pasivos, como los arrendamientos operativos y las cuentas por pagar.",
    },
    net_debt_to_ebitda: {
      what: "A cuántos años de EBITDA equivale la deuda neta.",
      beware:
        "El EBITDA no puede ir completo a la deuda, porque los intereses, los impuestos y los activos nuevos también usan dinero.",
    },
    interest_coverage: {
      what: "Cuántas veces el EBIT cubre los intereses de 12 meses.",
      beware: "No cuenta la deuda misma, que la empresa también tiene que devolver.",
    },
    operating_leverage: {
      what: "Cuánto cambió el EBIT, en porcentaje, por cada 1% que cambiaron los ingresos.",
      beware: "Compara solo dos años, así que los hechos no recurrentes también lo cambian.",
    },
    financial_leverage: {
      what: "Cuánto cambió la utilidad neta de las acciones comunes, en porcentaje, por cada 1% que cambió el EBIT.",
      beware: "Compara solo dos años, así que un cambio de impuestos también lo mueve, y no solo la deuda.",
    },
    total_leverage: {
      what: "Cuánto cambió la utilidad neta de las acciones comunes, en porcentaje, por cada 1% que cambiaron los ingresos.",
      beware: "Describe dos años pasados, y el próximo cambio puede ser muy distinto.",
    },
    market_value: {
      what: "El precio de todas las acciones comunes juntas.",
      beware: "Usa el precio de un día, y otro día da otro valor.",
    },
    enterprise_value: {
      what: "El precio de las acciones más la deuda neta y las partes de otros dueños, así que mide todo el negocio.",
      beware:
        "Solo las acciones comunes cuentan a su precio de mercado, y las otras partes son montos de los libros.",
    },
    price_to_earnings: {
      what: "Cuántas veces cabe la utilidad neta de 12 meses en el precio de todas las acciones comunes.",
      beware: "Una ganancia o una pérdida no recurrente la cambia, y no tiene significado con una pérdida.",
    },
    price_to_sales: {
      what: "Cuántas veces caben los ingresos de 12 meses en el precio de todas las acciones comunes.",
      beware: "No cuenta gastos ni deuda, así que es difícil comparar empresas con márgenes distintos.",
    },
    price_to_book: {
      what: "Cuántas veces cabe el capital contable en el precio de todas las acciones comunes.",
      beware: "Las marcas y los conocimientos que la propia empresa creó casi nunca están en los libros.",
    },
    enterprise_value_to_ebitda: {
      what: "Cuántas veces cabe el EBITDA de 12 meses en el valor empresa.",
      beware:
        "El EBITDA deja fuera el costo de los activos de larga duración, que en algunas industrias es mucho mayor.",
    },
    free_cash_flow_yield: {
      what: "El flujo libre de efectivo de 12 meses, como proporción del precio de todas las acciones comunes.",
      beware: "Un año con muchos o pocos activos nuevos, fuera de lo normal, lo cambia mucho.",
    },
    dividend_yield: {
      what: "Los dividendos de 12 meses, como proporción del precio de todas las acciones comunes.",
      beware: "Usa dividendos pasados, y también sube cuando baja el precio de las acciones.",
    },
  },
  methods: {
    last_year: {
      what: "El pronóstico más simple: cada trimestre repite el mismo trimestre del año anterior.",
      beware: "No espera ni crecimiento ni caída.",
    },
    last_year_with_change: {
      what: "El mismo trimestre del año anterior, con el cambio porcentual promedio de los últimos cuatro trimestres.",
      beware: "Un trimestre inusual en el último año cambia todos los pronósticos.",
    },
    holt_winters: {
      what: "Un pronóstico que sigue el nivel de los ingresos, su tendencia y su estacionalidad.",
      beware:
        "Continúa lo que muestran los trimestres pasados, así que reacciona tarde cuando la tendencia cambia.",
    },
    theta: {
      what: "Un pronóstico que parte del nivel más reciente, suma una parte de la tendencia larga y repite la estacionalidad.",
      beware:
        "Aparte de la estacionalidad, suma cantidades iguales, así que no sigue un crecimiento que se acelera o se frena.",
    },
  },
  words: {
    error: {
      what: "Qué tan lejos quedaron en promedio los pronósticos pasados de las cifras reales, en porcentaje de estas.",
      beware: "Un error pequeño en el pasado no promete un error pequeño en el futuro.",
    },
    range: {
      what: "Los números alrededor del pronóstico, en un rango que abarca al menos el 80% de los errores pasados más recientes.",
      beware:
        "La cifra real puede quedar fuera del rango, y el próximo error puede ser mayor que todos los pasados.",
    },
    annual_report: {
      what: "El reporte que una empresa presenta a la SEC una vez al año, con estados auditados y una descripción de su negocio y sus riesgos.",
      beware:
        "La auditoría dice si los estados siguen las normas contables, y no promete resultados futuros.",
    },
    quarterly_report: {
      what: "El reporte que una empresa presenta a la SEC después de cada uno de los primeros tres trimestres de su año fiscal.",
      beware: "Normalmente sus estados no están auditados, y el cuarto trimestre no tiene un reporte así.",
    },
    amended_report: {
      what: "Un reporte posterior que corrige o completa uno anterior.",
      beware: "Puede tener solo las partes que cambiaron, y no el reporte completo.",
    },
    cnbv_quarterly_report: {
      what: "El reporte que una empresa listada en México presenta a la CNBV después de cada trimestre, con estados bajo NIIF.",
      beware:
        "Sus estados no están auditados. El cuarto trimestre tiene un segundo reporte después de la auditoría.",
    },
    cnbv_audited_report: {
      what: "El reporte del cuarto trimestre que una empresa presenta de nuevo a la CNBV, después de la auditoría de su año.",
      beware:
        "Llega meses después del primer reporte de ese trimestre, y algunos de sus números pueden cambiar.",
    },
    data_file: {
      what: "El reporte para la CNBV es un archivo de datos, y no una página. La etiqueta dice qué es el número, y el hecho es su marca en el archivo.",
      beware: "La aplicación no tiene un enlace que abra el archivo en la CNBV.",
    },
    ifrs: {
      what: "Las Normas Internacionales de Información Financiera (IFRS en inglés), las normas contables de México y de la mayoría de los países.",
      beware:
        "Las empresas de Estados Unidos siguen otras normas, US GAAP. Algunas líneas cambian, así que sus números no se comparan directamente.",
    },
    us_gaap: {
      what: "Las normas contables que siguen las empresas de Estados Unidos.",
      beware:
        "La mayoría de los otros países sigue las NIIF. Algunas líneas cambian, así que sus números no se comparan directamente.",
    },
    second_reading: {
      what: "La SEC publica los números que leyó de cada reporte. Los números de esta empresa se compararon con ellos, y entre sí.",
      beware: "Esto encuentra errores de lectura. No dice si la empresa reportó los números correctos.",
    },
    annual_reading: {
      what: "La empresa también envía su reporte anual a la SEC. Sus números anuales se compararon con los que la SEC leyó de ese reporte.",
      beware:
        "Los dos reportes pueden dar otro número para la misma línea. Los trimestres se compararon solo entre sí.",
    },
    own_numbers: {
      what: "No hay una segunda lectura pública de estos reportes. Los números se compararon entre sí: totales con líneas, y años con trimestres.",
      beware: "Esto encuentra menos errores de lectura que una comparación con una segunda lectura.",
    },
    period: {
      what: "El último día del trimestre o del año del que trata el reporte.",
      beware:
        "Los años fiscales terminan en meses distintos, así que el mismo trimestre puede ser otra parte del año en dos empresas.",
    },
    filed: {
      what: "El día en que la empresa entregó el reporte al regulador, que lo hace público.",
      beware: "Muchas empresas anuncian sus resultados principales unos días o semanas antes.",
    },
    standard: {
      what: "Las mismas líneas para todas las empresas, para que se puedan comparar.",
      beware:
        "Algunas líneas se calculan, así que sus nombres y montos pueden ser distintos a los del reporte.",
    },
    reported: {
      what: "Las líneas de un solo reporte, con los nombres y el orden que eligió la empresa.",
      beware: "El mismo nombre puede significar cosas distintas en dos empresas.",
    },
  },
  sections: {
    business: {
      what: "Qué hace la empresa, qué vende y dónde compite.",
      beware: "Aquí la empresa se describe a sí misma.",
    },
    risk_factors: {
      what: "Lo que podría dañar a la empresa o a sus acciones, según la propia empresa.",
      beware: "Normalmente no dice qué tan probable es cada riesgo.",
    },
    discussion: {
      what: "Cómo explican los directivos los resultados, el efectivo y la deuda de la empresa.",
      beware: "Es la opinión de la empresa, y no es parte de los estados auditados.",
    },
    market_risk: {
      what: "Cómo podrían afectar a la empresa los cambios en tasas de interés, tipos de cambio y otros precios.",
      beware: "Los montos vienen de supuestos de la empresa, como un cambio de un punto porcentual.",
    },
    statements: {
      what: "Los estados financieros, con notas que explican cómo registra la empresa sus operaciones.",
      beware: "Algunas empresas ponen los estados en otra parte del reporte.",
    },
    controls: {
      what: "Cómo revisa la empresa que sus reportes estén correctos y completos.",
      beware: "Esas revisiones hacen menos probables los errores, pero no los descartan.",
    },
    legal: {
      what: "Juicios y procesos similares que pueden ser importantes para la empresa.",
      beware:
        "Muchas veces faltan los casos pequeños, y el resultado de un caso no se conoce antes de que termine.",
    },
  },
};
